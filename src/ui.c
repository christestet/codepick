#include <gtk/gtk.h>
#include "i18n.h"
#include <json-glib/json-glib.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

extern uint64_t cp_score(const char *, size_t, const char *, size_t,
                         const char *, size_t, uint64_t);
typedef struct {
  const char *name, *path, *editor, *kind;
  char *title, *location;
  guint order;
  uint64_t score;
  gboolean pin;
  char *ide, *note, *own_path, *own_name;
  int state;
  gint64 updated, opened, active, tried;
  char *seen, *level, *label, *headline;
  gboolean stale, found;
} Project;
static GtkWidget *count_label, *window, *entry, *list, *footer, *scroll;
static GPtrArray *all, *hits;
static JsonParser *parser;
static char *helper;

static char *fold(const char *s) {
  g_autofree char *f = g_utf8_casefold(s, -1);
  return g_utf8_normalize(f, -1, G_NORMALIZE_ALL_COMPOSE);
}
static const char *tool_name(const char *kind, const char *id);
static Project *find_project(const char *path);
static gboolean launch_terminal(const char *path, const char *agent,
                                const char *session, GError **err);
static gboolean launch_program(const char *path, char **program, GError **err);
static char *setting(const char *key);
static char *with_keys(const char *text, int act);
static void index_project(Project *p);
static gboolean load(void);
static void refresh(const char *path);
#include "catalog.h"
static void release(gpointer data) {
  Project *p = data;
  g_free(p->ide);
  g_free(p->seen);
  g_free(p->level);
  g_free(p->label);
  g_free(p->headline);
  g_free(p->note);
  g_free(p->own_name);
  g_free(p->own_path);
  g_free(p->title);
  g_free(p->location);
  g_free(p);
}
static gboolean load(void) {
  char *args[] = {helper, "list", "--limit", "100", NULL};
  g_autofree char *out = NULL;
  int status;
  if (!g_spawn_sync(NULL, args, NULL, 0, NULL, NULL, &out, NULL, &status,
                    NULL) ||
      status != 0)
    return FALSE;
  g_ptr_array_set_size(all, 0);
  if (!json_parser_load_from_data(parser, out, -1, NULL))
    return FALSE;
  JsonObject *root = json_node_get_object(json_parser_get_root(parser));
  for (int k = 0; k < 2; k++) {
    JsonArray *a = json_object_get_array_member(root, k ? "recent" : "pinned");
    for (guint i = 0; i < json_array_get_length(a); i++) {
      JsonObject *o = json_array_get_object_element(a, i);
      const char *path =
          json_object_get_string_member_with_default(o, "path", "");
      if (!g_path_is_absolute(path) || !g_file_test(path, G_FILE_TEST_EXISTS))
        continue;
      Project *p = g_new0(Project, 1);
      p->path = path;
      p->name = json_object_get_string_member(o, "name");
      p->editor = json_object_get_string_member(o, "editor");
      p->kind = json_object_get_string_member(o, "kind");
      p->title = fold(p->name);

      p->pin = k == 0;
      p->order = all->len;
      g_ptr_array_add(all, p);
    }
  }
  if (!metadata())
    g_warning("No local metadata");
  for (guint i = 0; i < all->len; i++)
    index_project(all->pdata[i]);
  return TRUE;
}
static gint compare(gconstpointer x, gconstpointer y) {
  const Project *a = *(Project *const *)x, *b = *(Project *const *)y;
  if (a->score != b->score)
    return a->score > b->score ? -1 : 1;
  if (!a->pin && !b->pin && a->opened != b->opened)
    return a->opened > b->opened ? -1 : 1;
  return (int)a->order - (int)b->order;
}
static void search(const char *text) {
  g_autofree char *q = fold(text);
  g_ptr_array_set_size(hits, 0);
  for (guint i = 0; i < all->len; i++) {
    Project *p = all->pdata[i];
    p->score = cp_score(p->title, strlen(p->title), p->location,
                        strlen(p->location), q, strlen(q), p->pin);
    if (p->score)
      g_ptr_array_add(hits, p);
  }
  g_ptr_array_sort(hits, compare);
}
static GtkWidget *label(const char *text, const char *css) {
  GtkWidget *w = gtk_label_new(text);
  gtk_label_set_xalign(GTK_LABEL(w), 0);
  gtk_label_set_single_line_mode(GTK_LABEL(w), TRUE);
  gtk_label_set_ellipsize(GTK_LABEL(w), PANGO_ELLIPSIZE_MIDDLE);
  gtk_style_context_add_class(gtk_widget_get_style_context(w), css);
  return w;
}
static char *short_path(const char *path) {
  const char *home = g_get_home_dir();
  return g_str_has_prefix(path, home) && path[strlen(home)] == '/'
             ? g_strconcat("~", path + strlen(home), NULL)
             : g_strdup(path);
}
static void pack(GtkWidget *box, GtkWidget *child, gboolean expand) {
  gtk_box_pack_start(GTK_BOX(box), child, expand, TRUE, 0);
}
static void destroy_row(GtkWidget *row, gpointer data) {
  gtk_widget_destroy(row);
}
static GtkWidget *placeholder, *empty_title, *empty_hint, *story, *open_btn, *actions_btn, *plus_btn,
    *prefs_btn;
static int selected(void) {
  GtkListBoxRow *r = gtk_list_box_get_selected_row(GTK_LIST_BOX(list));
  return r ? gtk_list_box_row_get_index(r) : -1;
}
static void style(GtkWidget *w, const char *name) {
  gtk_style_context_add_class(gtk_widget_get_style_context(w), name);
}
// Long text must not widen the window: ask for nothing, take what is there.
static void yield(GtkWidget *w) {
  gtk_label_set_ellipsize(GTK_LABEL(w), PANGO_ELLIPSIZE_END);
  gtk_label_set_max_width_chars(GTK_LABEL(w), 1);
}
static GtkWidget *keycap(const char *s) {
  GtkWidget *cap = label(s, "key");
  gtk_widget_set_valign(cap, GTK_ALIGN_CENTER);
  gtk_label_set_xalign(GTK_LABEL(cap), .5);
  return cap;
}
static void select_at(int i) {
  GtkListBoxRow *r = gtk_list_box_get_row_at_index(GTK_LIST_BOX(list), i);
  if (!r)
    return;
  gtk_list_box_select_row(GTK_LIST_BOX(list), r);
  GtkAllocation a;
  gtk_widget_get_allocation(GTK_WIDGET(r), &a);
  gtk_adjustment_clamp_page(
      gtk_scrolled_window_get_vadjustment(GTK_SCROLLED_WINDOW(scroll)),
      i ? a.y : 0, // with the heading above the first row
      a.y + a.height);
}
#include "keys.h"
#include "agent.h"
#include "resume.h"
static GtkWidget *new_row(guint i) {
  GtkWidget *row = gtk_list_box_row_new(),
            *box = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 13);
  GtkWidget *v = gtk_box_new(GTK_ORIENTATION_VERTICAL, 3);
  GtkWidget *icon = gtk_image_new();
  gtk_widget_set_valign(icon, GTK_ALIGN_CENTER);
  style(icon, "badge");
  pack(box, icon, FALSE);
  GtkWidget *name = label("", "project"), *path = label("", "detail"),
            *ide = label("", "detail"),
            *top = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 9);
  gtk_label_set_max_width_chars(GTK_LABEL(ide), 16);
  gtk_widget_set_valign(ide, GTK_ALIGN_CENTER);
  gtk_widget_set_valign(v, GTK_ALIGN_CENTER);
  gtk_label_set_ellipsize(GTK_LABEL(name), PANGO_ELLIPSIZE_END);
  // The name keeps its width; the path gives way first.
  gtk_label_set_max_width_chars(GTK_LABEL(name), 34);
  yield(path);
  gtk_widget_set_valign(path, GTK_ALIGN_BASELINE);
  gtk_widget_set_valign(name, GTK_ALIGN_BASELINE);
  pack(top, name, FALSE);
  pack(top, path, TRUE);
  pack(v, top, FALSE);
  GtkWidget *note = label("", "memo");
  yield(note);
  pack(v, note, FALSE);
  g_object_set_data(G_OBJECT(row), "memo", note);
  g_object_set_data(G_OBJECT(row), "ide", ide);
  pack(box, v, TRUE);
  pack(box, ide, FALSE);
  if (i < 9) {
    GtkWidget *keys = caps(DIGIT, '1' + i);
    pack(box, keys, FALSE);
  }
  gtk_container_add(GTK_CONTAINER(row), box);
  g_object_set_data(G_OBJECT(row), "name", name);
  g_object_set_data(G_OBJECT(row), "path", path);
  g_object_set_data(G_OBJECT(row), "icon", icon);
  gtk_container_add(GTK_CONTAINER(list), row);
  gtk_widget_show_all(row);
  return row;
}
// Pinned, then known, then merely found.
static int section(const Project *p) { return p->pin ? 0 : p->found ? 2 : 1; }
// Room for whole rows only, so the last one is never cut in half.
static void fit_list(void) {
  int height = 56 * MIN(7u, MAX(4u, all->len)), before = -1;
  for (guint i = 0; i < hits->len && i < 7; i++) {
    if (section(hits->pdata[i]) != before)
      height += 35;
    before = section(hits->pdata[i]);
  }
  // Never let the minimum exceed the maximum on the way.
  gtk_scrolled_window_set_max_content_height(GTK_SCROLLED_WINDOW(scroll), -1);
  gtk_scrolled_window_set_min_content_height(GTK_SCROLLED_WINDOW(scroll),
                                             MAX(height, 259));
  gtk_scrolled_window_set_max_content_height(GTK_SCROLLED_WINDOW(scroll),
                                             MAX(height, 259));
}
static void render(void) {
  const char *q = gtk_entry_get_text(GTK_ENTRY(entry));
  gtk_widget_set_visible(placeholder, !*q);
  search(q);
  g_autofree char *count = g_strdup_printf(
      ngettext("%u project", "%u projects", hits->len), hits->len);
  gtk_label_set_text(GTK_LABEL(count_label), count);
  gtk_label_set_text(GTK_LABEL(footer), "");
  gtk_label_set_text(GTK_LABEL(empty_title),
                     all->len ? _("No matches") : _("No projects yet"));
  gtk_label_set_text(GTK_LABEL(empty_hint),
                     all->len ? _("Try a shorter name or part of the path.")
                              : _("Add a folder with + or let the settings search for projects."));
  // Hidden but still there, so that the window keeps its size.
  gtk_widget_set_opacity(story, hits->len ? 1 : 0);
  gtk_widget_set_sensitive(agent_btn, hits->len > 0);
  gtk_widget_set_sensitive(brief_btn, hits->len > 0);
  gtk_widget_set_sensitive(open_btn, hits->len > 0);
  gtk_widget_set_sensitive(actions_btn, hits->len > 0);
  for (guint i = 0; i < all->len; i++) {
    GtkListBoxRow *r = gtk_list_box_get_row_at_index(GTK_LIST_BOX(list), i);
    if (i >= hits->len) {
      if (!r)
        break;
      gtk_widget_hide(GTK_WIDGET(r));
      continue;
    }
    if (!r)
      r = GTK_LIST_BOX_ROW(new_row(i));
    Project *p = hits->pdata[i];
    GtkWidget *icon = g_object_get_data(G_OBJECT(r), "icon");
    gtk_style_context_remove_class(gtk_widget_get_style_context(icon),
                                   p->pin ? "blue" : "gold");
    style(icon, p->pin ? "gold" : "blue");
    gtk_image_set_from_icon_name(GTK_IMAGE(icon),
                                 p->pin ? "starred-symbolic"
                                 : g_str_has_suffix(p->path, ".code-workspace")
                                     ? "text-x-generic-symbolic"
                                     : "folder-symbolic",
                                 GTK_ICON_SIZE_BUTTON);
    gtk_label_set_text(g_object_get_data(G_OBJECT(r), "name"), p->name);
    g_autofree char *s = short_path(p->path);
    gtk_label_set_text(g_object_get_data(G_OBJECT(r), "path"), s);

    gtk_label_set_text(g_object_get_data(G_OBJECT(r), "ide"),
                       ide_name(default_cmd(p)));
    GtkWidget *memo = g_object_get_data(G_OBJECT(r), "memo");
    show_memo(memo, p);
    gtk_widget_show(GTK_WIDGET(r));
  }
  gtk_list_box_invalidate_headers(GTK_LIST_BOX(list));
  gtk_list_box_select_row(
      GTK_LIST_BOX(list),
      hits->len ? gtk_list_box_get_row_at_index(GTK_LIST_BOX(list), 0) : NULL);
  selection(GTK_LIST_BOX(list),
            gtk_list_box_get_selected_row(GTK_LIST_BOX(list)), NULL);
  if (!*q)
    fit_list();
  gtk_adjustment_set_value(
      gtk_scrolled_window_get_vadjustment(GTK_SCROLLED_WINDOW(scroll)), 0);
}
static void header(GtkListBoxRow *r, GtkListBoxRow *before, gpointer data) {
  int i = gtk_list_box_row_get_index(r);
  if (i < 0 || (guint)i >= hits->len)
    return;
  Project *p = hits->pdata[i];
  gboolean query = *gtk_entry_get_text(GTK_ENTRY(entry)) != 0;
  const char *title = NULL;
  if (query) {
    if (!i)
      title = _("Results");
  } else if (!i || section(p) != section(hits->pdata[i - 1]))
    title = p->pin     ? _("Pinned")
            : p->found ? _("Found")
                       : _("Recently opened");
  GtkWidget *old = gtk_list_box_row_get_header(r);
  if (old && title)
    gtk_label_set_text(GTK_LABEL(old), title);
  else if (title || old)
    gtk_list_box_row_set_header(r, title ? label(title, "heading") : NULL);
}
static void changed(GtkEditable *e, gpointer data) { render(); }
#include "details.h"
static void show_shortcuts(void);
#include "prefs.h"
static void action(int idx, int key) {
  if (idx < 0 || (guint)idx >= hits->len)
    return;
  Project *p = hits->pdata[idx];
  g_autofree char *dir = g_file_test(p->path, G_FILE_TEST_IS_DIR)
                             ? g_strdup(p->path)
                             : g_path_get_dirname(p->path);
  char *path = (char *)p->path, *editor = (char *)p->editor;
  if (key == 'e' || key == 'm') {
    details(p, key == 'e');
    return;
  }
  if (key == 'r' && !resume_path)
    return;
  if (key == 'a')
    start_agent(p);
  if (key == 'w')
    continue_agent(p);
  if (key == 'g')
    show_agents(p, agent_btn);
  if (key == 'b')
    briefing(p);
  if (key == 's')
    show_sessions(p);
  if (key == ',')
    preferences(NULL);
  if (key && strchr("awgbs,", key))
    return;
  if (key == 'c') {
    GtkClipboard *cb = gtk_clipboard_get(GDK_SELECTION_CLIPBOARD);
    gtk_clipboard_set_text(cb, path, -1);
    gtk_label_set_text(GTK_LABEL(footer), _("Path copied"));
    return;
  }
  if (key == 'x') {
    if (p->pin)
      gtk_label_set_text(GTK_LABEL(footer), _("Unpin it first"));
    else if (sql("INSERT OR IGNORE INTO hidden(path) VALUES(?1)", path, "", 0)) {
      reload();
      gtk_label_set_text(GTK_LABEL(footer),
                         _("Hidden. The settings bring it back."));
    }
    return;
  }
  if (key == 'p') {
    g_autofree char *saved_path = g_strdup(path);
    char *args[] = {
        helper,   p->pin ? "unpin" : "pin", "--path", path, "--editor", editor,
        "--kind", (char *)p->kind,          NULL};
    int status;
    if (!g_spawn_sync(NULL, args, NULL, 0, NULL, NULL, NULL, NULL, &status,
                      NULL) ||
        status != 0) {
      gtk_label_set_text(GTK_LABEL(footer),
                         _("Pins could not be saved."));
      return;
    }
    gtk_container_foreach(GTK_CONTAINER(list), destroy_row, NULL);
    if (!load()) {
      gtk_main_quit();
      return;
    }
    render();
    start_overview();
    for (guint j = 0; j < hits->len; j++)
      if (!strcmp(((Project *)hits->pdata[j])->path, saved_path))
        select_at(j);
    return;
  }
  if (key != 't' && key != 'o') {
    g_autoptr(GError) problem = NULL;
    if (launch_project(p, key == 'n', key == 'r' ? resume_path : NULL,
                       resume_line, &problem))
      gtk_main_quit();
    else {
      gtk_label_set_text(GTK_LABEL(footer), problem->message);
      gtk_widget_set_tooltip_text(footer, problem->message);
    }
    return;
  }
  char *files[] = {"xdg-open", dir, NULL};
  g_autoptr(GError) err = NULL;
  gboolean ok = key == 't' ? launch_terminal(path, "", "", &err)
                           : g_spawn_async(dir, files, NULL,
                                           G_SPAWN_SEARCH_PATH, NULL, NULL,
                                           NULL, &err);
  started(ok, err);
}
static void activate(GtkListBox *box, GtkListBoxRow *row, gpointer data) {
  action(gtk_list_box_row_get_index(row), 0);
}
static void run_action(GtkWidget *w, gpointer value) {
  action(selected(), GPOINTER_TO_INT(value));
}
static void show_actions(GdkEvent *trigger) {
  int i = selected();
  if (i < 0 || (guint)i >= hits->len)
    return;
  Project *p = hits->pdata[i];
  GtkWidget *menu = gtk_menu_new();
  // Act 0 opens; -1 starts a new group.
  const struct {
    int act;
    const char *name;
  } items[] = {{0, _("Open")},
               {'n', _("Open in new window")},
               {'r', _("Continue in file")},
               {'e', _("Open with …")},
               {-1, NULL},
               {'a', _("Start coding agent")},
               {'w', _("Continue last session")},
               {'g', _("Choose agent, session or terminal …")},
               {'s', _("Agent sessions")},
               {-1, NULL},
               {'b', _("Briefing")},
               {'m', _("Edit note and status")},
               {'p', p->pin ? _("Unpin") : _("Pin")},
               {'x', _("Hide from the list")},
               {-1, NULL},
               {'t', _("Open terminal")},
               {'o', _("Show in file manager")},
               {'c', _("Copy path")},
               {-1, NULL},
               {',', _("Settings")}};
  gboolean agents = any_agent();
  for (guint j = 0; j < G_N_ELEMENTS(items); j++) {
    int act = items[j].act;
    // Without agents their group and the line above it are left out.
    if (!agents && j >= 4 && j <= 8)
      continue;
    GtkWidget *item = act < 0 ? gtk_separator_menu_item_new()
                              : gtk_menu_item_new_with_label(items[j].name);
    if (act >= 0) {
      Binding b = act ? binding_for(act) : (Binding){GDK_KEY_Return, 0};
      if (b.key)
        gtk_accel_label_set_accel(
            GTK_ACCEL_LABEL(gtk_bin_get_child(GTK_BIN(item))), b.key, b.mods);
      g_signal_connect(item, "activate", G_CALLBACK(run_action),
                       GINT_TO_POINTER(act));
      if (act == 'x')
        gtk_widget_set_sensitive(item, !p->pin);
      if (act == 'r')
        gtk_widget_set_sensitive(item, resume_path != NULL);
    }
    gtk_menu_shell_append(GTK_MENU_SHELL(menu), item);
  }
  gtk_menu_attach_to_widget(GTK_MENU(menu), window, NULL);
  g_signal_connect_swapped(menu, "selection-done",
                           G_CALLBACK(gtk_widget_destroy), menu);
  gtk_widget_show_all(menu);
  if (trigger && trigger->type == GDK_BUTTON_PRESS)
    gtk_menu_popup_at_pointer(GTK_MENU(menu), trigger);
  else
    gtk_menu_popup_at_widget(GTK_MENU(menu), actions_btn,
                             GDK_GRAVITY_NORTH_EAST, GDK_GRAVITY_SOUTH_EAST,
                             trigger);
}
static void menu_click(GtkButton *b, gpointer data) {
  GdkEvent *ev = gtk_get_current_event();
  show_actions(ev);
  if (ev)
    gdk_event_free(ev);
}
static gboolean context(GtkWidget *w, GdkEventButton *e, gpointer data) {
  if (e->button != 3)
    return FALSE;
  GtkListBoxRow *row = gtk_list_box_get_row_at_y(GTK_LIST_BOX(list), e->y);
  if (!row)
    return FALSE;
  gtk_list_box_select_row(GTK_LIST_BOX(list), row);
  show_actions((GdkEvent *)e);
  return TRUE;
}
static GtkWidget *button(const char *text, int act) {
  GtkWidget *btn = gtk_button_new(),
            *inner = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 5);
  style(btn, "flat");
  gtk_container_add(GTK_CONTAINER(btn), inner);
  GtkWidget *name = label(text, "command"), *keys = caps(act, 0);
  gtk_label_set_ellipsize(GTK_LABEL(name), PANGO_ELLIPSIZE_NONE);
  pack(inner, name, TRUE);
  pack(inner, keys, FALSE);
  if (!cap_boxes)
    cap_boxes = g_ptr_array_new();
  g_ptr_array_add(cap_boxes, keys);
  return btn;
}
// Brings key caps, tooltips and the agent button in line with the settings.
static void show_shortcuts(void) {
  for (guint i = 0; i < cap_boxes->len; i++)
    show_caps(cap_boxes->pdata[i],
              GPOINTER_TO_INT(
                  g_object_get_data(G_OBJECT(cap_boxes->pdata[i]), "act")),
              0);
  g_autofree char *add = with_keys(_("Add project"), 'd');
  g_autofree char *set = with_keys(_("Settings"), ',');
  gtk_widget_set_tooltip_text(plus_btn, add);
  gtk_widget_set_tooltip_text(prefs_btn, set);
  gtk_widget_set_visible(agent_btn, any_agent());
}
static void open_preferences(GtkWidget *w, gpointer data) { preferences(NULL); }
static gboolean keys(GtkWidget *w, GdkEventKey *ev, gpointer data) {
  guint k = pressed(ev).key;
  GtkListBoxRow *r = gtk_list_box_get_selected_row(GTK_LIST_BOX(list));
  int i = r ? gtk_list_box_row_get_index(r) : 0;
  int act = action_of(ev, IN_PALETTE);
  Binding copy = {'c', GDK_CONTROL_MASK};
  if (k == GDK_KEY_Escape)
    gtk_main_quit();
  else if (same_binding(0, pressed(ev), copy) &&
           gtk_editable_get_selection_bounds(GTK_EDITABLE(entry), NULL, NULL))
    return FALSE; // copies the marked search text
  else if (act == 'd')
    add_folder(NULL, NULL);
  else if (act == ',')
    preferences(NULL);
  else if (act == 'k')
    show_actions((GdkEvent *)ev);
  else if (act == 'l') {
    gtk_widget_grab_focus(entry);
    gtk_editable_select_region(GTK_EDITABLE(entry), 0, -1);
  } else if (act >= '1' && act <= '9')
    action(act - '1', 0);
  else if (act)
    action(i, act);
  else if (k == GDK_KEY_Up || k == GDK_KEY_Down) {
    if (hits->len)
      select_at((i + (int)hits->len + (k == GDK_KEY_Up ? -1 : 1)) %
                (int)hits->len);
  } else if (k == GDK_KEY_Return && !pressed(ev).mods)
    action(i, 0);
  else
    return FALSE;
  return TRUE;
}
// `codepick --briefing PATH` and the like, as used by notifications.
static char *wish, *wish_path;
static gboolean grant(gpointer data) {
  const struct {
    const char *verb;
    int act;
  } verbs[] = {{"--briefing", 'b'}, {"--sessions", 's'}, {"--edit", 'm'}};
  if (!strcmp(wish, "--settings")) {
    preferences(wish_path);
    gtk_main_quit();
    return G_SOURCE_REMOVE;
  }
  for (guint j = 0; wish_path && j < hits->len; j++) {
    if (strcmp(((Project *)hits->pdata[j])->path, wish_path))
      continue;
    select_at(j);
    for (guint i = 0; i < G_N_ELEMENTS(verbs); i++)
      if (!strcmp(wish, verbs[i].verb))
        action(j, verbs[i].act);
    break;
  }
  return G_SOURCE_REMOVE;
}
static void present(GApplication *app, gpointer data) {
  if (window) {
    gtk_window_present(GTK_WINDOW(window));
    gtk_widget_grab_focus(entry);
  }
}
// A newer start took over. An open dialog finishes first, so no note is lost.
static gboolean replaced(GApplication *app, gpointer data) {
  g_autoptr(GList) windows = gtk_window_list_toplevels();
  for (GList *l = windows; l; l = l->next)
    if (g_object_get_data(G_OBJECT(l->data), "expendable"))
      gtk_dialog_response(GTK_DIALOG(l->data), GTK_RESPONSE_CLOSE);
  gtk_main_quit();
  return TRUE;
}
// GTK 3 knows only its theme name; the desktop's light or dark choice is separate.
static void follow_color_scheme(void) {
  GSettingsSchemaSource *source = g_settings_schema_source_get_default();
  const char *id = "org.gnome.desktop.interface";
  g_autoptr(GSettingsSchema) schema =
      source ? g_settings_schema_source_lookup(source, id, TRUE) : NULL;
  if (!schema || !g_settings_schema_has_key(schema, "color-scheme"))
    return;
  g_autoptr(GSettings) desktop = g_settings_new(id);
  g_autoptr(GVariant) chosen = g_settings_get_user_value(desktop, "color-scheme");
  if (chosen)
    g_object_set(gtk_settings_get_default(),
                 "gtk-application-prefer-dark-theme",
                 !strcmp(g_variant_get_string(chosen, NULL), "prefer-dark"),
                 NULL);
}
int main(int argc, char **argv) {
  if (argc == 2 && !strcmp(argv[1], "--version")) {
    g_print("Codepick %s\n", CODEPICK_VERSION);
    return 0;
  }
  g_autofree char *self = g_file_read_link("/proc/self/exe", NULL);
  if (!self)
    return 1;
  g_autofree char *base = g_path_get_dirname(self);
  init_locale(base);
  helper = g_build_filename(base, "vsc-recent-projects", NULL);
  core = g_build_filename(base, "codepick-core", NULL);
  all = g_ptr_array_new_with_free_func(release);
  hits = g_ptr_array_new();
  parser = json_parser_new();
  load_choices();
  if (!load()) {
    g_printerr("Cannot read project history via %s\n", helper);
    return 1;
  }
  if (argc > 1 && !strcmp(argv[1], "--search")) {
    search(argc > 2 ? argv[2] : "");
    for (guint i = 0; i < hits->len; i++) {
      Project *p = hits->pdata[i];
      g_print("%s\n", p->path);
    }
    return 0;
  }
  if (argc == 2 && !strcmp(argv[1], "--catalog")) {
    for (guint i = 0; i < all->len; i++) {
      Project *p = all->pdata[i];
      fwrite(p->path, 1, strlen(p->path) + 1, stdout);
    }
    return 0;
  }
  if (argc == 2 && !strcmp(argv[1], "--due"))
    return print_due();
  if (argc > 1 && (!strcmp(argv[1], "--settings") ||
                   !strcmp(argv[1], "--briefing") ||
                   !strcmp(argv[1], "--sessions") || !strcmp(argv[1], "--edit"))) {
    wish = argv[1];
    wish_path = argc > 2 ? argv[2] : NULL;
    argc = 1;
  }
  if (argc == 3 && !strcmp(argv[1], "--open")) {
    for (guint i = 0; i < all->len; i++) {
      Project *p = all->pdata[i];
      if (!strcmp(p->path, argv[2])) {
        if (launch_project(p, FALSE, NULL, 0, NULL))
          return 0;
        break;
      }
    }
    argc = 1;
  }
  resume_script = g_build_filename(base, "resume.py", NULL);
  // Matches the desktop entry, so that the shell shows name and icon.
  g_set_prgname("io.codepick.Launcher");
  gtk_init(NULL, NULL);
  follow_color_scheme();
  load_keys();
  g_autoptr(GApplication) app =
      g_application_new("io.codepick.Palette",
                        G_APPLICATION_ALLOW_REPLACEMENT | G_APPLICATION_REPLACE);
  // Wayland does not let an old window raise itself, and after an update it
  // would still run the old program. So the newest start always wins.
  g_signal_connect(app, "name-lost", G_CALLBACK(replaced), NULL);
  g_signal_connect(app, "activate", G_CALLBACK(present), NULL);
  if (argc == 1 && g_application_register(app, NULL, NULL) &&
      g_application_get_is_remote(app)) {
    g_application_activate(app);
    return 0;
  }
  g_autofree char *icon_path = g_build_filename(base, "codepick.svg", NULL);
  g_autofree char *stylesheet = g_build_filename(base, "style.css", NULL);
  window = gtk_window_new(GTK_WINDOW_TOPLEVEL);
  style(window, "codepick");
  gtk_window_set_title(GTK_WINDOW(window), "Codepick");
  gtk_window_set_icon_from_file(GTK_WINDOW(window), icon_path, NULL);
  gtk_window_set_resizable(GTK_WINDOW(window), FALSE);
  gtk_window_set_type_hint(GTK_WINDOW(window), GDK_WINDOW_TYPE_HINT_DIALOG);
  gtk_window_set_position(GTK_WINDOW(window), GTK_WIN_POS_CENTER);
  g_signal_connect(window, "destroy", G_CALLBACK(gtk_main_quit), NULL);
  g_signal_connect(window, "key-press-event", G_CALLBACK(keys), NULL);
  GtkCssProvider *css = gtk_css_provider_new();
  g_autoptr(GError) err = NULL;
  if (!gtk_css_provider_load_from_path(css, stylesheet, &err))
    g_warning("%s", err->message);
  gtk_style_context_add_provider_for_screen(
      gdk_screen_get_default(), GTK_STYLE_PROVIDER(css),
      GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
  GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
  gtk_container_add(GTK_CONTAINER(window), box);
  gtk_widget_set_size_request(box, 720, -1);
  GtkWidget *bar = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 12);
  style(bar, "head");
  pack(bar,
       gtk_image_new_from_icon_name("system-search-symbolic",
                                    GTK_ICON_SIZE_LARGE_TOOLBAR),
       FALSE);
  entry = gtk_entry_new();
  atk_object_set_name(gtk_widget_get_accessible(entry),
                      _("Search projects or paths"));
  gtk_entry_set_max_length(GTK_ENTRY(entry), 256);
  GtkWidget *overlay = gtk_overlay_new();
  gtk_container_add(GTK_CONTAINER(overlay), entry);
  placeholder = label(_("Search project, task or state …"), "placeholder");
  gtk_overlay_add_overlay(GTK_OVERLAY(overlay), placeholder);
  gtk_overlay_set_overlay_pass_through(GTK_OVERLAY(overlay), placeholder, TRUE);
  pack(bar, overlay, TRUE);
  count_label = label("", "detail");
  pack(bar, count_label, FALSE);
  GtkWidget *plus =
      gtk_button_new_from_icon_name("list-add-symbolic", GTK_ICON_SIZE_BUTTON);
  style(plus, "flat");
  plus_btn = plus;
  g_signal_connect(plus, "clicked", G_CALLBACK(add_folder), NULL);
  pack(bar, plus, FALSE);
  prefs_btn = gtk_button_new_from_icon_name("emblem-system-symbolic",
                                            GTK_ICON_SIZE_BUTTON);
  style(prefs_btn, "flat");
  g_signal_connect(prefs_btn, "clicked", G_CALLBACK(open_preferences), NULL);
  pack(bar, prefs_btn, FALSE);
  GtkWidget *dismiss = gtk_button_new();
  gtk_container_add(GTK_CONTAINER(dismiss), keycap(_("Esc")));
  gtk_widget_set_tooltip_text(dismiss, _("Close"));
  style(dismiss, "flat");
  g_signal_connect_swapped(dismiss, "clicked", G_CALLBACK(gtk_widget_destroy),
                           window);
  pack(bar, dismiss, FALSE);
  gtk_window_set_titlebar(GTK_WINDOW(window), bar);
  scroll = gtk_scrolled_window_new(NULL, NULL);
  gtk_container_set_border_width(GTK_CONTAINER(scroll), 9);
  pack(box, scroll, TRUE);
  gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(scroll), GTK_POLICY_NEVER,
                                 GTK_POLICY_AUTOMATIC);
  list = gtk_list_box_new();
  gtk_container_add(GTK_CONTAINER(scroll), list);
  GtkWidget *empty = gtk_box_new(GTK_ORIENTATION_VERTICAL, 4);
  gtk_widget_set_valign(empty, GTK_ALIGN_CENTER);
  empty_title = label("", "project");
  empty_hint = label("", "detail");
  gtk_label_set_xalign(GTK_LABEL(empty_title), .5);
  gtk_label_set_xalign(GTK_LABEL(empty_hint), .5);
  pack(empty, empty_title, FALSE);
  pack(empty, empty_hint, FALSE);
  gtk_widget_show_all(empty);
  gtk_list_box_set_placeholder(GTK_LIST_BOX(list), empty);
  gtk_list_box_set_header_func(GTK_LIST_BOX(list), header, NULL, NULL);
  GtkWidget *resume = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 12),
            *summary = gtk_box_new(GTK_ORIENTATION_VERTICAL, 4);
  style(resume, "resume");
  story = resume;
  gtk_widget_set_size_request(resume, -1, 108);
  gtk_widget_set_valign(summary, GTK_ALIGN_CENTER);
  story_title = label("", "project");
  story_facts = label("", "detail");
  story_text = label("", "detail");
  resume_file = label("", "detail");
  yield(story_title);
  yield(story_facts);
  yield(story_text);
  yield(resume_file);
  pack(summary, story_title, FALSE);
  pack(summary, story_facts, FALSE);
  pack(summary, story_text, FALSE);
  pack(summary, resume_file, FALSE);
  pack(resume, summary, TRUE);
  resume_btn = button(_("Go to file"), 'r');
  g_signal_connect(resume_btn, "clicked", G_CALLBACK(run_action),
                   GINT_TO_POINTER('r'));
  GtkWidget *side = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
  gtk_widget_set_valign(side, GTK_ALIGN_CENTER);
  brief_btn = button(_("Briefing"), 'b');
  g_signal_connect(brief_btn, "clicked", G_CALLBACK(run_action),
                   GINT_TO_POINTER('b'));
  pack(side, brief_btn, FALSE);
  pack(side, resume_btn, FALSE);
  pack(resume, side, FALSE);
  pack(box, resume, FALSE);
  g_signal_connect(list, "row-selected", G_CALLBACK(selection), NULL);
  GtkWidget *bottom = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 6);
  style(bottom, "foot");
  GdkMonitor *screen = gdk_display_get_monitor(gdk_display_get_default(), 0);
  int scale = screen ? gdk_monitor_get_scale_factor(screen) : 1;
  g_autoptr(GdkPixbuf) badge = gdk_pixbuf_new_from_file_at_scale(
      icon_path, 24 * scale, 24 * scale, TRUE, NULL);
  if (badge) {
    cairo_surface_t *sharp =
        gdk_cairo_surface_create_from_pixbuf(badge, scale, NULL);
    pack(bottom, gtk_image_new_from_surface(sharp), FALSE);
    cairo_surface_destroy(sharp);
  }
  pack(bottom, label("Codepick " CODEPICK_VERSION, "brand"), FALSE);
  footer = label("", "notice");
  yield(footer);
  pack(bottom, footer, TRUE);
  agent_btn = button(_("Agent"), 'g');
  g_signal_connect(agent_btn, "clicked", G_CALLBACK(run_action),
                   GINT_TO_POINTER('g'));
  pack(bottom, agent_btn, FALSE);
  open_btn = button(_("Open"), 0);
  pack(bottom, open_btn, FALSE);
  GtkWidget *divider = gtk_separator_new(GTK_ORIENTATION_VERTICAL);
  style(divider, "split");
  pack(bottom, divider, FALSE);
  actions_btn = button(_("Actions"), 'k');
  pack(bottom, actions_btn, FALSE);
  pack(box, bottom, FALSE);
  g_signal_connect(open_btn, "clicked", G_CALLBACK(run_action), NULL);
  g_signal_connect(actions_btn, "clicked", G_CALLBACK(menu_click), NULL);
  g_signal_connect(entry, "changed", G_CALLBACK(changed), NULL);
  g_signal_connect(list, "row-activated", G_CALLBACK(activate), NULL);
  g_signal_connect(list, "button-press-event", G_CALLBACK(context), NULL);
  gtk_widget_show_all(bar);
  if (argc > 1)
    gtk_entry_set_text(GTK_ENTRY(entry), argv[1]);
  // The size has to be right before the window appears, or it is off centre.
  search("");
  fit_list();
  gtk_widget_show_all(window);
  show_shortcuts();
  render();
  start_overview();
  start_search(NULL);
  gtk_widget_grab_focus(entry);
  if (wish)
    g_timeout_add(120, grant, NULL);
  gtk_main();
  return 0;
}
