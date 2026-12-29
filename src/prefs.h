// Settings: which tools take part, shortcuts, notifications. Applied at once.
#include <glib/gstdio.h>
static GtkWidget *prefs_dialog, *prefs_stack, *prefs_note, *capture_button;
static int capture_row = -1; // index into keymap, GLOBAL for the desktop's own
enum { GLOBAL = 1000 };
static JsonParser *every_tool;
static gboolean prefs_filling;
static void fill_page(GtkWidget *page_box);

static void add_rule(GtkWidget *box, const char *title, const char *hint) {
  pack(box, label(title, "caption"), FALSE);
  if (hint) {
    GtkWidget *w = wrapped(hint, "hint");
    gtk_label_set_selectable(GTK_LABEL(w), FALSE);
    pack(box, w, FALSE);
  }
}
// Scrolling the page must not change a choice the pointer happens to be over.
static gboolean pass_scroll(GtkWidget *w, GdkEvent *ev, gpointer data) {
  g_signal_stop_emission_by_name(w, "scroll-event");
  return FALSE;
}
static GtkWidget *pref_row(GtkWidget *box, const char *name, const char *more,
                           GtkWidget *control) {
  GtkWidget *row = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 10),
            *text = gtk_box_new(GTK_ORIENTATION_VERTICAL, 1);
  style(row, "pref");
  gtk_widget_set_valign(text, GTK_ALIGN_CENTER);
  gtk_widget_set_valign(control, GTK_ALIGN_CENTER);
  pack(text, label(name, "para"), FALSE);
  if (more) {
    GtkWidget *w = wrapped(more, "hint");
    gtk_label_set_selectable(GTK_LABEL(w), FALSE);
    pack(text, w, FALSE);
    g_object_set_data(G_OBJECT(control), "more", w);
  }
  pack(row, text, TRUE);
  pack(row, control, FALSE);
  if (GTK_IS_COMBO_BOX(control))
    g_signal_connect(control, "scroll-event", G_CALLBACK(pass_scroll), NULL);
  atk_object_set_name(gtk_widget_get_accessible(control), name);
  pack(box, row, FALSE);
  return row;
}

// --- Tools -------------------------------------------------------------------
// Everything installed, also what is switched off.
static JsonArray *every(const char *kind) {
  if (!every_tool) {
    char *args[] = {core, "tools", NULL};
    g_auto(GStrv) env = g_environ_unsetenv(g_get_environ(), "CODEPICK_WITHOUT");
    g_autofree char *out = NULL;
    every_tool = json_parser_new();
    if (g_spawn_sync(NULL, args, env, 0, NULL, NULL, &out, NULL, NULL, NULL) &&
        out)
      json_parser_load_from_data(every_tool, out, -1, NULL);
  }
  JsonObject *o = root_of(every_tool);
  return o ? json_object_get_array_member(o, kind) : NULL;
}
static void apply_tools(void) {
  load_choices();
  g_clear_object(&tools);
  drop_context();
}
static GtkWidget *ide_combo, *agent_combo;
static void fill_combos(void) {
  prefs_filling = TRUE;
  GtkComboBoxText *a = GTK_COMBO_BOX_TEXT(agent_combo),
                  *e = GTK_COMBO_BOX_TEXT(ide_combo);
  gtk_combo_box_text_remove_all(a);
  gtk_combo_box_text_remove_all(e);
  gtk_combo_box_text_append(a, "", _("First one found"));
  gtk_combo_box_text_append(e, "", _("Last used editor"));
  for (guint i = 0; i < G_N_ELEMENTS(choices); i++)
    if (installed[i] && allowed(choices[i].cmd))
      gtk_combo_box_text_append(e, choices[i].cmd, choices[i].name);
  JsonArray *on = tool_list("agents");
  for (guint i = 0; on && i < json_array_get_length(on); i++) {
    JsonObject *o = json_array_get_object_element(on, i);
    g_autofree char *id = g_strconcat("agent:", text_of(o, "id"), NULL);
    g_autofree char *name =
        g_strdup_printf(_("%s in a terminal"), text_of(o, "name"));
    gtk_combo_box_text_append(a, text_of(o, "id"), text_of(o, "name"));
    gtk_combo_box_text_append(e, id, name);
  }
  gtk_widget_set_sensitive(agent_combo, on && json_array_get_length(on));
  g_autofree char *agent = setting("agent");
  if (!gtk_combo_box_set_active_id(GTK_COMBO_BOX(agent_combo), agent))
    gtk_combo_box_set_active_id(GTK_COMBO_BOX(agent_combo), "");
  if (!gtk_combo_box_set_active_id(GTK_COMBO_BOX(ide_combo), ide_default))
    gtk_combo_box_set_active_id(GTK_COMBO_BOX(ide_combo), "");
  prefs_filling = FALSE;
}
static gboolean tool_switched(GtkSwitch *w, gboolean on, gpointer key) {
  const char *id = g_object_get_data(G_OBJECT(w), "id");
  g_autofree char *old = setting(key);
  g_auto(GStrv) parts = g_strsplit(old, ",", -1);
  g_autoptr(GString) list = g_string_new(NULL);
  for (guint i = 0; parts[i]; i++)
    if (*parts[i] && strcmp(parts[i], id))
      g_string_append_printf(list, "%s%s", list->len ? "," : "", parts[i]);
  if (!on)
    g_string_append_printf(list, "%s%s", list->len ? "," : "", id);
  set_setting(key, list->str);
  apply_tools();
  fill_combos();
  return FALSE;
}
static void tool_row(GtkWidget *box, const char *key, const char *id,
                     const char *name, const char *where) {
  g_autofree char *off = setting(key);
  g_autofree char *shown = short_path(where);
  GtkWidget *w = gtk_switch_new();
  gtk_switch_set_active(GTK_SWITCH(w), !has_id(off, id));
  g_object_set_data_full(G_OBJECT(w), "id", g_strdup(id), g_free);
  g_signal_connect(w, "state-set", G_CALLBACK(tool_switched), (gpointer)key);
  pref_row(box, name, shown, w);
}
static void combo_changed(GtkComboBox *w, gpointer key) {
  const char *id = gtk_combo_box_get_active_id(w);
  if (prefs_filling || !id)
    return;
  set_setting(key, id);
  apply_tools();
}
static void tools_page(GtkWidget *box) {
  add_rule(box, _("Defaults"), NULL);
  ide_combo = gtk_combo_box_text_new();
  agent_combo = gtk_combo_box_text_new();
  GtkWidget *term = gtk_combo_box_text_new();
  pref_row(box, _("Enter opens projects in"),
           _("Single projects can differ, see “Open with …”."), ide_combo);
  pref_row(box, _("Preferred agent"), NULL, agent_combo);
  pref_row(box, _("Terminal"), NULL, term);
  gtk_combo_box_text_append(GTK_COMBO_BOX_TEXT(term), "", _("First one found"));
  JsonArray *t = every("terminals");
  for (guint i = 0; t && i < json_array_get_length(t); i++) {
    JsonObject *o = json_array_get_object_element(t, i);
    gtk_combo_box_text_append(GTK_COMBO_BOX_TEXT(term), text_of(o, "id"),
                              text_of(o, "name"));
  }
  g_autofree char *now = setting("terminal");
  if (!gtk_combo_box_set_active_id(GTK_COMBO_BOX(term), now))
    gtk_combo_box_set_active_id(GTK_COMBO_BOX(term), "");
  g_autoptr(GtkSizeGroup) same = gtk_size_group_new(GTK_SIZE_GROUP_HORIZONTAL);
  gtk_size_group_add_widget(same, ide_combo);
  gtk_size_group_add_widget(same, agent_combo);
  gtk_size_group_add_widget(same, term);
  g_signal_connect(ide_combo, "changed", G_CALLBACK(combo_changed), "ide");
  g_signal_connect(agent_combo, "changed", G_CALLBACK(combo_changed), "agent");
  g_signal_connect(term, "changed", G_CALLBACK(combo_changed), "terminal");
  add_rule(box, _("Coding agents"),
           _("Switched off, an agent is neither offered nor are its sessions "
             "read. New ones take part as soon as they are installed."));
  JsonArray *a = every("agents");
  for (guint i = 0; a && i < json_array_get_length(a); i++) {
    JsonObject *o = json_array_get_object_element(a, i);
    tool_row(box, "agents_off", text_of(o, "id"), text_of(o, "name"),
             text_of(o, "path"));
  }
  if (!a || !json_array_get_length(a))
    pack(box, label(_("None found (Claude Code, Codex, OpenCode)"), "hint"),
         FALSE);
  add_rule(box, _("Editors"), NULL);
  guint n = 0;
  for (guint i = 0; i < G_N_ELEMENTS(choices); i++) {
    g_autofree char *exe = g_find_program_in_path(choices[i].cmd);
    if (exe) {
      tool_row(box, "ides_off", choices[i].cmd, choices[i].name, exe);
      n++;
    }
  }
  if (!n)
    pack(box, label(_("None found"), "hint"), FALSE);
  fill_combos();
}

// --- Projects ----------------------------------------------------------------
static GtkWidget *projects_box;
static gboolean refill(gpointer data) {
  if (prefs_dialog && projects_box)
    fill_page(projects_box);
  return G_SOURCE_REMOVE;
}
static void searched(void) { g_idle_add(refill, NULL); }
static void add_root(const char *path) {
  g_autofree char *old = setting("roots");
  g_auto(GStrv) have = g_strsplit(old, "\n", -1);
  if (!path || strchr(path, '\n') ||
      g_strv_contains((const char *const *)have, path))
    return;
  g_autofree char *all_roots = *old ? g_strconcat(old, "\n", path, NULL)
                                    : g_strdup(path);
  set_setting("roots", all_roots);
  start_search(searched);
}
static void root_added(GtkWidget *w, gpointer data) {
  add_root(g_object_get_data(G_OBJECT(w), "path"));
}
static void root_removed(GtkWidget *w, gpointer data) {
  const char *path = g_object_get_data(G_OBJECT(w), "path");
  g_autofree char *old = setting("roots");
  g_auto(GStrv) have = g_strsplit(old, "\n", -1);
  g_autoptr(GString) left = g_string_new(NULL);
  for (guint i = 0; have[i]; i++)
    if (strcmp(have[i], path))
      g_string_append_printf(left, "%s%s", left->len ? "\n" : "", have[i]);
  set_setting("roots", left->str);
  start_search(searched);
}
static void root_chosen(GtkWidget *w, gpointer data) {
  GtkWidget *chooser = gtk_file_chooser_dialog_new(
      _("Choose folder"), GTK_WINDOW(prefs_dialog),
      GTK_FILE_CHOOSER_ACTION_SELECT_FOLDER, _("_Cancel"), GTK_RESPONSE_CANCEL,
      _("_Add"), GTK_RESPONSE_ACCEPT, NULL);
  g_autofree char *path = NULL;
  if (gtk_dialog_run(GTK_DIALOG(chooser)) == GTK_RESPONSE_ACCEPT)
    path = gtk_file_chooser_get_filename(GTK_FILE_CHOOSER(chooser));
  gtk_widget_destroy(chooser);
  add_root(path);
}
static void unhide(GtkWidget *w, gpointer data) {
  sql("DELETE FROM hidden WHERE path=?1", g_object_get_data(G_OBJECT(w), "path"),
      "", 0);
  searched();
}
static gboolean sessions_switched(GtkSwitch *w, gboolean on, gpointer data) {
  set_setting("from_sessions", on ? "1" : "0");
  start_search(searched);
  return FALSE;
}
static GtkWidget *path_button(const char *text, const char *path,
                              GCallback clicked) {
  GtkWidget *w = gtk_button_new_with_label(text);
  g_object_set_data_full(G_OBJECT(w), "path", g_strdup(path), g_free);
  g_signal_connect(w, "clicked", clicked, NULL);
  return w;
}
static guint found_below(const char *root) {
  // Compared by characters, so % and _ in names mean nothing special.
  g_autofree char *real = realpath(root, NULL);
  sqlite3_stmt *st = NULL;
  guint n = 0;
  if (database() &&
      sqlite3_prepare_v2(db,
                         "SELECT count(*) FROM found WHERE path=?1 OR "
                         "substr(path,1,length(?1)+1)=?1||'/'",
                         -1, &st, NULL) == SQLITE_OK) {
    sqlite3_bind_text(st, 1, real ? real : root, -1, SQLITE_TRANSIENT);
    if (sqlite3_step(st) == SQLITE_ROW)
      n = sqlite3_column_int(st, 0);
  }
  sqlite3_finalize(st);
  return n;
}
static void projects_page(GtkWidget *box) {
  projects_box = box;
  add_rule(box, _("Search folders"),
           _("Finds Git projects up to three levels deep. Only the folders "
             "listed here are searched."));
  g_autofree char *roots = setting("roots");
  g_auto(GStrv) have = g_strsplit(roots, "\n", -1);
  for (guint i = 0; have[i]; i++) {
    if (!*have[i])
      continue;
    guint n = found_below(have[i]);
    g_autofree char *name = short_path(have[i]);
    g_autofree char *count_text =
        g_file_test(have[i], G_FILE_TEST_IS_DIR)
            ? g_strdup_printf(ngettext("%u Git project", "%u Git projects", n), n)
            : g_strdup(_("Folder not available"));
    pref_row(box, name, count_text,
             path_button(_("Remove"), have[i], G_CALLBACK(root_removed)));
  }
  const char *usual[] = {"Work",     "Projekte",  "Projects", "projects",
                         "dev",      "Developer", "src",      "code",
                         "Code",     "repos",     "git",      "workspace",
                         "Documents/GitHub"};
  for (guint i = 0; i < G_N_ELEMENTS(usual); i++) {
    g_autofree char *path = g_build_filename(g_get_home_dir(), usual[i], NULL);
    if (!g_file_test(path, G_FILE_TEST_IS_DIR) ||
        g_strv_contains((const char *const *)have, path))
      continue;
    g_autofree char *name = short_path(path);
    pref_row(box, name, _("Suggestion, not searched yet"),
             path_button(_("Search here"), path, G_CALLBACK(root_added)));
  }
  GtkWidget *other = gtk_button_new_with_label(_("Choose folder …"));
  g_signal_connect(other, "clicked", G_CALLBACK(root_chosen), NULL);
  pref_row(box, _("Another folder"), NULL, other);
  add_rule(box, _("Agent sessions"), NULL);
  GtkWidget *w = gtk_switch_new();
  gtk_switch_set_active(GTK_SWITCH(w), is_on("from_sessions"));
  g_signal_connect(w, "state-set", G_CALLBACK(sessions_switched), NULL);
  pref_row(box, _("Add projects your agents worked in"),
           _("Git projects only, from the sessions of the agents that are "
             "switched on"),
           w);
  sqlite3_stmt *st = NULL;
  if (database() && sqlite3_prepare_v2(db, "SELECT path FROM hidden ORDER BY path",
                                       -1, &st, NULL) == SQLITE_OK) {
    gboolean any = FALSE;
    while (sqlite3_step(st) == SQLITE_ROW) {
      if (!any)
        add_rule(box, _("Hidden projects"), NULL);
      any = TRUE;
      const char *path = (const char *)sqlite3_column_text(st, 0);
      g_autofree char *name = short_path(path);
      pref_row(box, name, NULL,
               path_button(_("Show again"), path, G_CALLBACK(unhide)));
    }
  }
  sqlite3_finalize(st);
}

// --- The desktop's shortcut for opening Codepick (GNOME) ---------------------
#define MEDIA "org.gnome.settings-daemon.plugins.media-keys"
static const char *global_default = "<Primary><Alt>o";
static gboolean has_schema(const char *id) {
  GSettingsSchemaSource *source = g_settings_schema_source_get_default();
  g_autoptr(GSettingsSchema) s =
      source ? g_settings_schema_source_lookup(source, id, TRUE) : NULL;
  return s != NULL;
}
static gboolean on_gnome(void) {
  const char *desktop = g_getenv("XDG_CURRENT_DESKTOP");
  return desktop && strstr(desktop, "GNOME") && has_schema(MEDIA) &&
         has_schema(MEDIA ".custom-keybinding");
}
static GSettings *global_entry(gboolean create) {
  g_autoptr(GSettings) media = g_settings_new(MEDIA);
  g_auto(GStrv) paths = g_settings_get_strv(media, "custom-keybindings");
  for (guint i = 0; paths[i]; i++) {
    GSettings *one = g_settings_new_with_path(MEDIA ".custom-keybinding", paths[i]);
    g_autofree char *command = g_settings_get_string(one, "command");
    if (g_str_has_suffix(command, "/codepick") || !strcmp(command, "codepick"))
      return one;
    g_object_unref(one);
  }
  if (!create)
    return NULL;
  const char *path = "/org/gnome/settings-daemon/plugins/media-keys/"
                     "custom-keybindings/codepick/";
  g_autofree char *self = g_file_read_link("/proc/self/exe", NULL);
  GSettings *one = g_settings_new_with_path(MEDIA ".custom-keybinding", path);
  g_settings_set_string(one, "name", "Codepick");
  g_settings_set_string(one, "command", self ? self : "codepick");
  guint n = g_strv_length(paths);
  g_autoptr(GPtrArray) more = g_ptr_array_new();
  for (guint i = 0; i < n; i++)
    if (strcmp(paths[i], path))
      g_ptr_array_add(more, paths[i]);
  g_ptr_array_add(more, (gpointer)path);
  g_ptr_array_add(more, NULL);
  g_settings_set_strv(media, "custom-keybindings",
                      (const char *const *)more->pdata);
  return one;
}
static gboolean same_accel(const char *text, Binding b) {
  Binding x = binding_of(text);
  return x.key && gdk_keyval_to_lower(x.key) == b.key && x.mods == b.mods;
}
// The name of a GNOME shortcut that already uses these keys, or NULL.
static char *taken_by_desktop(Binding b) {
  const char *ids[] = {"org.gnome.desktop.wm.keybindings",
                       "org.gnome.shell.keybindings",
                       "org.gnome.mutter.keybindings",
                       "org.gnome.mutter.wayland.keybindings", MEDIA};
  GSettingsSchemaSource *source = g_settings_schema_source_get_default();
  for (guint i = 0; i < G_N_ELEMENTS(ids); i++) {
    g_autoptr(GSettingsSchema) schema =
        g_settings_schema_source_lookup(source, ids[i], TRUE);
    if (!schema)
      continue;
    g_autoptr(GSettings) s = g_settings_new(ids[i]);
    g_auto(GStrv) names = g_settings_schema_list_keys(schema);
    for (guint j = 0; names[j]; j++) {
      g_autoptr(GVariant) v = g_settings_get_value(s, names[j]);
      if (!g_variant_is_of_type(v, G_VARIANT_TYPE_STRING_ARRAY) ||
          !strcmp(names[j], "custom-keybindings"))
        continue;
      g_autofree const char **keys = g_variant_get_strv(v, NULL);
      for (guint k = 0; keys[k]; k++)
        if (same_accel(keys[k], b)) {
          g_autoptr(GSettingsSchemaKey) key =
              g_settings_schema_get_key(schema, names[j]);
          const char *text = g_settings_schema_key_get_summary(key);
          return g_strdup(text ? text : names[j]);
        }
    }
  }
  g_autoptr(GSettings) media = g_settings_new(MEDIA);
  g_auto(GStrv) paths = g_settings_get_strv(media, "custom-keybindings");
  for (guint i = 0; paths[i]; i++) {
    g_autoptr(GSettings) one =
        g_settings_new_with_path(MEDIA ".custom-keybinding", paths[i]);
    g_autofree char *keys = g_settings_get_string(one, "binding");
    g_autofree char *command = g_settings_get_string(one, "command");
    if (same_accel(keys, b) && !g_str_has_suffix(command, "codepick"))
      return g_settings_get_string(one, "name");
  }
  return NULL;
}

// --- Shortcuts ---------------------------------------------------------------
static void note_text(const char *text) {
  gtk_label_set_text(GTK_LABEL(prefs_note), text);
}
static char *row_text(int row, gboolean *own, char **also) {
  Binding b = {0, 0}, second = {0, 0};
  *own = FALSE;
  if (row == GLOBAL) {
    g_autoptr(GSettings) entry = global_entry(FALSE);
    g_autofree char *keys =
        entry ? g_settings_get_string(entry, "binding") : NULL;
    b = binding_of(keys);
    *own = !same_accel(global_default, b);
  } else {
    g_autofree char *set = key_setting(row);
    *own = *set != 0;
    b = bound[row][0];
    second = bound[row][1];
  }
  if (!b.key)
    return g_strdup(_("None"));
  if (second.key) {
    g_autofree char *two = gtk_accelerator_get_label(second.key, second.mods);
    // Translators: %s is a second shortcut for the same action.
    *also = g_strdup_printf(_("also %s"), two);
  }
  return gtk_accelerator_get_label(b.key, b.mods);
}
static void show_binding(GtkWidget *button) {
  int row = GPOINTER_TO_INT(g_object_get_data(G_OBJECT(button), "row"));
  gboolean own;
  g_autofree char *also = NULL;
  g_autofree char *text = row_text(row, &own, &also);
  GtkWidget *more = g_object_get_data(G_OBJECT(button), "also");
  if (more) {
    gtk_label_set_text(GTK_LABEL(more), also ? also : "");
    gtk_widget_set_visible(more, also != NULL);
  }
  gtk_button_set_label(GTK_BUTTON(button), text);
  gtk_widget_set_sensitive(g_object_get_data(G_OBJECT(button), "reset"), own);
}
static void stop_capture(void) {
  if (!capture_button)
    return;
  gtk_style_context_remove_class(gtk_widget_get_style_context(capture_button),
                                 "suggested-action");
  show_binding(capture_button);
  capture_button = NULL;
  capture_row = -1;
}
static void start_capture(GtkWidget *button, gpointer data) {
  gboolean again = button == capture_button;
  stop_capture();
  if (again)
    return;
  capture_button = button;
  capture_row = GPOINTER_TO_INT(g_object_get_data(G_OBJECT(button), "row"));
  style(button, "suggested-action");
  gtk_button_set_label(GTK_BUTTON(button), _("Press keys …"));
  note_text(_("Esc cancels, Backspace removes the shortcut."));
}
static void store_binding(int row, const char *accel) {
  if (row == GLOBAL) {
    // An empty wish without an entry needs none.
    g_autoptr(GSettings) entry = global_entry(accel && *accel);
    if (entry)
      g_settings_set_string(entry, "binding", accel ? accel : "");
    g_settings_sync();
    return;
  }
  g_autofree char *name = g_strconcat("key.", keymap[row].id, NULL);
  set_setting(name, accel);
  load_keys();
}
static void reset_binding(GtkWidget *w, gpointer button) {
  stop_capture();
  int row = GPOINTER_TO_INT(g_object_get_data(G_OBJECT(button), "row"));
  // Someone else may have the default by now.
  if (row != GLOBAL)
    for (int j = 0; j < 2; j++) {
      Binding b = binding_of(j ? keymap[row].second : keymap[row].first);
      for (guint i = 0; b.key && i < G_N_ELEMENTS(keymap); i++)
        if ((int)i != row && keymap[i].where & keymap[row].where &&
            (same_binding(keymap[i].act, b, bound[i][0]) ||
             same_binding(keymap[i].act, b, bound[i][1]))) {
          g_autofree char *why = g_strdup_printf(
              _("The default is in use by “%s”. Change that first."),
              _(keymap[i].name));
          note_text(why);
          return;
        }
    }
  store_binding(row, row == GLOBAL ? global_default : "");
  show_binding(button);
  note_text("");
}
// Why these keys cannot be used, or NULL.
static char *refusal(Binding b, int row) {
  gboolean f = b.key >= GDK_KEY_F1 && b.key <= GDK_KEY_F12;
  guint strong = GDK_CONTROL_MASK | GDK_MOD1_MASK | GDK_SUPER_MASK;
  if (!f && !(b.mods & strong) && !(b.key == GDK_KEY_Return && b.mods))
    return g_strdup(_("Please combine it with Ctrl, Alt or Super."));
  if (b.mods == GDK_CONTROL_MASK && strchr("avxz", b.key < 128 ? (int)b.key : '?'))
    return g_strdup(_("These keys are needed for editing text."));
  if (row == GLOBAL) {
    g_autofree char *who = taken_by_desktop(b);
    return who ? g_strdup_printf(_("Already used by “%s”."), who) : NULL;
  }
  if (keymap[row].act == DIGIT && b.key != '1')
    return g_strdup(_("Please press the combination with a digit from 1 to 9."));
  for (guint i = 0; i < G_N_ELEMENTS(keymap); i++)
    for (int j = 0; j < 2; j++)
      if ((int)i != row && keymap[i].where & keymap[row].where &&
          same_binding(keymap[i].act, b, bound[i][j]))
        return g_strdup_printf(_("Already used by “%s”."), _(keymap[i].name));
  return NULL;
}
static gboolean prefs_keys(GtkWidget *w, GdkEventKey *ev, gpointer data) {
  if (!capture_button)
    return FALSE;
  if (ev->is_modifier)
    return TRUE;
  Binding b = pressed(ev);
  int row = capture_row;
  if (b.key == GDK_KEY_Escape && !b.mods) {
    stop_capture();
    note_text("");
    return TRUE;
  }
  if (b.key == GDK_KEY_BackSpace && !b.mods) {
    store_binding(row, row == GLOBAL ? "" : "-");
    stop_capture();
    note_text("");
    return TRUE;
  }
  if (row != GLOBAL && keymap[row].act == DIGIT && b.key >= '1' && b.key <= '9')
    b.key = '1';
  g_autofree char *why = refusal(b, row);
  if (why) {
    g_autofree char *keys = gtk_accelerator_get_label(b.key, b.mods);
    g_autofree char *text = g_strconcat(keys, ": ", why, NULL);
    note_text(text);
    return TRUE; // keep listening for a better choice
  }
  g_autofree char *accel = gtk_accelerator_name(b.key, b.mods);
  store_binding(row, accel);
  stop_capture();
  note_text("");
  return TRUE;
}
static void key_row(GtkWidget *box, int row, const char *name, const char *more) {
  GtkWidget *side = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 6),
            *button = gtk_button_new_with_label(""),
            *reset = gtk_button_new_from_icon_name("edit-undo-symbolic",
                                                   GTK_ICON_SIZE_BUTTON);
  style(button, "keys");
  style(reset, "flat");
  gtk_widget_set_tooltip_text(reset, _("Set to default"));
  gtk_widget_set_size_request(button, 210, -1);
  g_object_set_data(G_OBJECT(button), "row", GINT_TO_POINTER(row));
  g_object_set_data(G_OBJECT(button), "reset", reset);
  g_signal_connect(button, "clicked", G_CALLBACK(start_capture), NULL);
  g_signal_connect(reset, "clicked", G_CALLBACK(reset_binding), button);
  pack(side, button, FALSE);
  pack(side, reset, FALSE);
  pref_row(box, name, more ? more : "", side);
  if (!more) {
    GtkWidget *hint = g_object_get_data(G_OBJECT(side), "more");
    gtk_widget_set_no_show_all(hint, TRUE);
    g_object_set_data(G_OBJECT(button), "also", hint);
  }
  show_binding(button);
  atk_object_set_name(gtk_widget_get_accessible(button), name);
}
static void keys_page(GtkWidget *box) {
  if (on_gnome()) {
    add_rule(box, _("System-wide"), NULL);
    key_row(box, GLOBAL, _("Open Codepick"), _("Stored in the GNOME settings"));
  }
  add_rule(box, _("In Codepick"),
           _("Click a shortcut and press the new keys. Enter, Esc and the arrow "
             "keys are fixed."));
  for (guint i = 0; i < G_N_ELEMENTS(keymap); i++)
    key_row(box, i, _(keymap[i].name), NULL);
}

// --- Notifications -----------------------------------------------------------
static GtkWidget *notice_kinds;
static gboolean option_switched(GtkSwitch *w, gboolean on, gpointer key) {
  set_setting(key, on ? "1" : "0");
  if (!strcmp(key, "notify"))
    gtk_widget_set_sensitive(notice_kinds, on);
  return FALSE;
}
static void option_row(GtkWidget *box, const char *key, gboolean on,
                       const char *name, const char *more) {
  GtkWidget *w = gtk_switch_new();
  gtk_switch_set_active(GTK_SWITCH(w), on);
  g_signal_connect(w, "state-set", G_CALLBACK(option_switched), (gpointer)key);
  pref_row(box, name, more, w);
}
static gboolean tray_runs(void) {
  g_autoptr(GDBusConnection) bus = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, NULL);
  g_autoptr(GVariant) r =
      bus ? g_dbus_connection_call_sync(
                bus, "org.freedesktop.DBus", "/org/freedesktop/DBus",
                "org.freedesktop.DBus", "NameHasOwner",
                g_variant_new("(s)", "io.codepick.Tray"), G_VARIANT_TYPE("(b)"),
                0, 2000, NULL, NULL)
          : NULL;
  gboolean yes = FALSE;
  if (r)
    g_variant_get(r, "(b)", &yes);
  return yes;
}
static char *tray_file(void) {
  g_autofree char *dir = g_path_get_dirname(core);
  return g_build_filename(dir, "codepick-tray", NULL);
}
static char *login_file(void) {
  return g_build_filename(g_get_user_config_dir(), "autostart",
                          "io.codepick.Tray.desktop", NULL);
}
static gboolean login_switched(GtkSwitch *w, gboolean on, gpointer data) {
  g_autofree char *file = login_file(), *dir = g_path_get_dirname(file),
                  *tray = tray_file();
  gboolean ok;
  if (on) {
    // Desktop entries quote like a shell, but know % as well.
    g_autoptr(GString) exec = g_string_new("\"");
    for (const char *c = tray; *c; c++) {
      if (strchr("\"`$\\", *c))
        g_string_append(exec, "\\\\");
      g_string_append_c(exec, *c);
      if (*c == '%' || *c == '\\')
        g_string_append_c(exec, *c);
    }
    g_autofree char *text = g_strdup_printf(
        "[Desktop Entry]\nType=Application\nName=Codepick Tray\nExec=%s\"\n"
        "Icon=io.codepick.Launcher\nTerminal=false\nX-Codepick=true\n",
        exec->str);
    ok = !g_mkdir_with_parents(dir, 0755) &&
         g_file_set_contents(file, text, -1, NULL);
  } else
    ok = !g_unlink(file);
  if (!ok)
    note_text(_("Saving failed"));
  return FALSE;
}
static void start_tray(GtkWidget *w, gpointer data) {
  g_autofree char *tray = tray_file();
  char *args[] = {tray, NULL};
  if (g_spawn_async(NULL, args, NULL, 0, NULL, NULL, NULL, NULL))
    gtk_widget_set_sensitive(w, FALSE);
}
static void try_notice(GtkWidget *w, gpointer data) {
  g_autoptr(GDBusConnection) bus = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, NULL);
  g_autoptr(GError) err = NULL;
  g_autofree char *dir = g_path_get_dirname(core);
  g_autofree char *icon = g_build_filename(dir, "codepick.svg", NULL);
  GVariantBuilder hints;
  g_variant_builder_init(&hints, G_VARIANT_TYPE("a{sv}"));
  g_variant_builder_add(&hints, "{sv}", "desktop-entry",
                        g_variant_new_string("io.codepick.Launcher"));
  g_autoptr(GVariant) r =
      bus ? g_dbus_connection_call_sync(
                bus, "org.freedesktop.Notifications",
                "/org/freedesktop/Notifications",
                "org.freedesktop.Notifications", "Notify",
                g_variant_new("(susssasa{sv}i)", "Codepick", 0, icon,
                              _("Notifications work"),
                              _("This is how Codepick gets in touch."), NULL,
                              &hints, -1),
                NULL, 0, 3000, NULL, &err)
          : NULL;
  note_text(r     ? _("Sent. If nothing appears, check Do Not Disturb.")
            : err ? err->message
                  : _("No notification service found."));
}
static void notices_page(GtkWidget *box) {
  if (!tray_runs()) {
    GtkWidget *w = gtk_button_new_with_label(_("Start panel icon"));
    g_signal_connect(w, "clicked", G_CALLBACK(start_tray), NULL);
    pref_row(box, _("The panel icon is not running"),
             _("Without it there are no notifications."), w);
  }
  g_autofree char *file = login_file();
  GtkWidget *login = gtk_switch_new();
  gtk_switch_set_active(GTK_SWITCH(login), g_file_test(file, G_FILE_TEST_EXISTS));
  g_signal_connect(login, "state-set", G_CALLBACK(login_switched), NULL);
  pref_row(box, _("Start the panel icon at login"),
           _("It opens Codepick and sends the notifications."), login);
  add_rule(box, _("Notifications"),
           _("Codepick checks every ten minutes and tells everything only once, "
             "at most three things at a time."));
  gboolean on = is_on("notify");
  option_row(box, "notify", on, _("Show notifications"), NULL);
  notice_kinds = gtk_box_new(GTK_ORIENTATION_VERTICAL, 4);
  gtk_widget_set_sensitive(notice_kinds, on);
  option_row(notice_kinds, "notify_waiting", is_on("notify_waiting"),
             _("An agent is waiting for you"),
             _("After ten minutes without an answer"));
  option_row(notice_kinds, "notify_review", is_on("notify_review"),
             _("Much has changed"),
             _("From 5 agent commits or 300 lines you have not confirmed, at "
               "most daily"));
  option_row(notice_kinds, "notify_brief", is_on("notify_brief"),
             _("A new briefing is ready"),
             _("Unless you were watching while it was written"));
  option_row(notice_kinds, "notify_note", is_on("notify_note"),
             _("A note may be outdated"),
             _("Older than a week and much has happened since, at most every two "
               "weeks"));
  pack(box, notice_kinds, FALSE);
  GtkWidget *test = gtk_button_new_with_label(_("Send a test"));
  g_signal_connect(test, "clicked", G_CALLBACK(try_notice), NULL);
  pref_row(box, _("Try it"), NULL, test);
  add_rule(box, _("Briefings"), NULL);
  g_autofree char *automatic = setting("auto_brief");
  option_row(box, "auto_brief", !strcmp(automatic, "1"),
             _("Update briefings automatically"),
             _("When opening Codepick, for at most two active projects and every "
               "30 minutes. Uses the quota of your agent."));
}

// --- The window --------------------------------------------------------------
static const struct {
  const char *id, *title;
  void (*fill)(GtkWidget *);
} pages[] = {{"tools", N_("Tools"), tools_page},
             {"projects", N_("Projects"), projects_page},
             {"keys", N_("Shortcuts"), keys_page},
             {"notices", N_("Notifications"), notices_page}};
static void fill_page(GtkWidget *box) {
  int i = GPOINTER_TO_INT(g_object_get_data(G_OBJECT(box), "page"));
  gtk_container_foreach(GTK_CONTAINER(box), destroy_row, NULL);
  pages[i].fill(box);
  gtk_widget_show_all(box);
}
static void reset_page(GtkWidget *w, gpointer data) {
  stop_capture();
  GtkWidget *view = gtk_stack_get_visible_child(GTK_STACK(prefs_stack));
  GtkWidget *box = g_object_get_data(G_OBJECT(view), "box");
  int i = GPOINTER_TO_INT(g_object_get_data(G_OBJECT(box), "page"));
  const char *what[] = {
      "DELETE FROM settings WHERE key IN "
      "('agents_off','ides_off','ide','agent','terminal') OR key=?1",
      "DELETE FROM settings WHERE key IN ('roots','from_sessions') OR key=?1",
      "DELETE FROM settings WHERE key LIKE 'key.%' OR key=?1",
      "DELETE FROM settings WHERE key='auto_brief' OR (key LIKE 'notify%') OR "
      "key=?1"};
  gboolean ok = sql(what[i], "", "", 0);
  if (i == 1) {
    ok = sql("DELETE FROM hidden WHERE path!=?1", "", "", 0) && ok;
    start_search(searched);
  }
  if (i == 2 && on_gnome())
    store_binding(GLOBAL, global_default);
  load_keys();
  apply_tools();
  fill_page(box);
  note_text(ok ? _("This page is back to its defaults.") : _("Saving failed"));
}
static void leave_page(GObject *stack, GParamSpec *spec, gpointer data) {
  stop_capture();
  note_text("");
}
static void preferences(const char *first) {
  prefs_dialog =
      g_object_new(GTK_TYPE_DIALOG, "use-header-bar", 1, "title", _("Settings"),
                   "transient-for", window, "modal", TRUE, NULL);
  gtk_window_set_default_size(GTK_WINDOW(prefs_dialog), 640, 640);
  style(prefs_dialog, "editor");
  g_object_set_data(G_OBJECT(prefs_dialog), "expendable", prefs_dialog);
  GtkWidget *body = gtk_dialog_get_content_area(GTK_DIALOG(prefs_dialog)),
            *bar = gtk_dialog_get_header_bar(GTK_DIALOG(prefs_dialog)),
            *tabs = gtk_stack_switcher_new();
  prefs_stack = gtk_stack_new();
  gtk_stack_switcher_set_stack(GTK_STACK_SWITCHER(tabs), GTK_STACK(prefs_stack));
  gtk_header_bar_set_custom_title(GTK_HEADER_BAR(bar), tabs);
  gtk_container_set_border_width(GTK_CONTAINER(body), 0);
  prefs_note = label("", "hint");
  yield(prefs_note);
  g_clear_object(&every_tool);
  apply_tools();
  for (guint i = 0; i < G_N_ELEMENTS(pages); i++) {
    GtkWidget *view = gtk_scrolled_window_new(NULL, NULL),
              *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 4);
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(view), GTK_POLICY_NEVER,
                                   GTK_POLICY_AUTOMATIC);
    gtk_container_set_border_width(GTK_CONTAINER(box), 18);
    gtk_container_add(GTK_CONTAINER(view), box);
    g_object_set_data(G_OBJECT(box), "page", GINT_TO_POINTER(i));
    g_object_set_data(G_OBJECT(view), "box", box);
    fill_page(box);
    gtk_stack_add_titled(GTK_STACK(prefs_stack), view, pages[i].id,
                         _(pages[i].title));
  }
  pack(body, prefs_stack, TRUE);
  GtkWidget *foot = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 12),
            *reset = gtk_button_new_with_label(_("Reset this page"));
  style(foot, "prefs-foot");
  g_signal_connect(reset, "clicked", G_CALLBACK(reset_page), NULL);
  pack(foot, prefs_note, TRUE);
  pack(foot, reset, FALSE);
  pack(body, foot, FALSE);
  g_signal_connect(prefs_dialog, "key-press-event", G_CALLBACK(prefs_keys), NULL);
  g_signal_connect(prefs_stack, "notify::visible-child", G_CALLBACK(leave_page),
                   NULL);
  gtk_widget_show_all(prefs_dialog);
  if (first)
    gtk_stack_set_visible_child_name(GTK_STACK(prefs_stack), first);
  gtk_dialog_run(GTK_DIALOG(prefs_dialog));
  capture_button = NULL;
  capture_row = -1;
  gtk_widget_destroy(prefs_dialog);
  prefs_dialog = projects_box = NULL;
  show_shortcuts();
  int i = selected();
  g_autofree char *path =
      g_strdup(i >= 0 && (guint)i < hits->len ? ((Project *)hits->pdata[i])->path
                                              : "");
  refresh(path);
}
