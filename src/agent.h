// Bridge to codepick-core: automatic project state, briefings and agents in a
// terminal. This file only shows and starts things; the decisions live in the
// core.
static char *core;
static JsonParser *tools;
static GSubprocess *overview, *asker;
static JsonParser *context_json;
static char *context_path;
static char *problem(JsonObject *o);
static GtkWidget *story_title, *story_facts, *story_text;

static gboolean sql(const char *query, const char *a, const char *b, gint64 n) {
  sqlite3_stmt *st = NULL;
  if (!database() || sqlite3_prepare_v2(db, query, -1, &st, NULL) != SQLITE_OK)
    return FALSE;
  sqlite3_bind_text(st, 1, a, -1, SQLITE_TRANSIENT);
  if (sqlite3_bind_parameter_count(st) > 1)
    sqlite3_bind_text(st, 2, b, -1, SQLITE_TRANSIENT);
  if (sqlite3_bind_parameter_count(st) > 2)
    sqlite3_bind_int64(st, 3, n);
  int rc = sqlite3_step(st);
  sqlite3_finalize(st);
  return rc == SQLITE_DONE;
}
static char *setting(const char *key) {
  sqlite3_stmt *st = NULL;
  char *out = NULL;
  if (database() &&
      sqlite3_prepare_v2(db, "SELECT value FROM settings WHERE key=?1", -1, &st,
                         NULL) == SQLITE_OK) {
    sqlite3_bind_text(st, 1, key, -1, SQLITE_TRANSIENT);
    if (sqlite3_step(st) == SQLITE_ROW)
      out = g_strdup((const char *)sqlite3_column_text(st, 0));
  }
  sqlite3_finalize(st);
  return out ? out : g_strdup("");
}
static void set_setting(const char *key, const char *value) {
  sql("INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO "
      "UPDATE SET value=excluded.value",
      key, value, 0);
}
static const char *text_of(JsonObject *o, const char *key) {
  return json_object_get_string_member_with_default(o, key, "");
}
static JsonObject *root_of(JsonParser *json) {
  JsonNode *n = json ? json_parser_get_root(json) : NULL;
  return n && JSON_NODE_HOLDS_OBJECT(n) ? json_node_get_object(n) : NULL;
}
static JsonArray *tool_list(const char *kind) {
  if (!tools) {
    char *args[] = {core, "tools", NULL};
    g_autofree char *out = NULL;
    tools = json_parser_new();
    if (g_spawn_sync(NULL, args, NULL, 0, NULL, NULL, &out, NULL, NULL, NULL) &&
        out)
      json_parser_load_from_data(tools, out, -1, NULL);
  }
  JsonObject *o = root_of(tools);
  return o ? json_object_get_array_member(o, kind) : NULL;
}
static const char *tool_name(const char *kind, const char *id) {
  JsonArray *a = tool_list(kind);
  for (guint i = 0; a && i < json_array_get_length(a); i++) {
    JsonObject *o = json_array_get_object_element(a, i);
    if (!strcmp(text_of(o, "id"), id))
      return text_of(o, "name");
  }
  return NULL;
}
// The chosen agent, or the first installed one.
static char *default_agent(gboolean briefing) {
  g_autofree char *id = setting("agent");
  if (*id && tool_name("agents", id) &&
      (!briefing || !strcmp(id, "claude") || !strcmp(id, "codex")))
    return g_steal_pointer(&id);
  JsonArray *a = tool_list("agents");
  for (guint i = 0; a && i < json_array_get_length(a); i++) {
    const char *x = text_of(json_array_get_object_element(a, i), "id");
    if (!briefing || !strcmp(x, "claude") || !strcmp(x, "codex"))
      return g_strdup(x);
  }
  return g_strdup("");
}
// agent "" opens a plain shell, session "" starts fresh, "last" continues.
static gboolean run_plan(const char *path, char **args, GError **err) {
  g_autofree char *out = NULL;
  if (!g_spawn_sync(NULL, args, NULL, 0, NULL, NULL, &out, NULL, NULL, err))
    return FALSE;
  g_autoptr(JsonParser) json = json_parser_new();
  if (!out || !json_parser_load_from_data(json, out, -1, err))
    return FALSE;
  JsonObject *o = root_of(json);
  if (!o || *text_of(o, "error")) {
    g_autofree char *why = o ? problem(o) : g_strdup(_("Start failed"));
    g_set_error(err, G_IO_ERROR, G_IO_ERROR_NOT_FOUND, "%s", why);
    return FALSE;
  }
  JsonArray *a = json_object_get_array_member(o, "argv");
  g_autoptr(GPtrArray) argv = g_ptr_array_new();
  for (guint i = 0; i < json_array_get_length(a); i++)
    g_ptr_array_add(argv, (gpointer)json_array_get_string_element(a, i));
  g_ptr_array_add(argv, NULL);
  if (!g_spawn_async(text_of(o, "cwd"), (char **)argv->pdata, NULL, 0, NULL,
                     NULL, NULL, err))
    return FALSE;
  if (!store_details(path, NULL, NULL, 0, TRUE))
    g_warning("Could not save last launch");
  return TRUE;
}
static gboolean launch_terminal(const char *path, const char *agent,
                                const char *session, GError **err) {
  g_autofree char *terminal = setting("terminal");
  char *args[] = {core,       "plan",   (char *)path, "--agent",
                  (char *)agent, "--terminal", terminal,     "--session",
                  (char *)session, NULL};
  return run_plan(path, args, err);
}
// A terminal editor with its arguments, in the chosen terminal.
static gboolean launch_program(const char *path, char **program, GError **err) {
  g_autofree char *terminal = setting("terminal");
  g_autoptr(GPtrArray) args = g_ptr_array_new();
  char *start[] = {core,     "plan",      (char *)path, "--terminal",
                   terminal, "--program", program[0]};
  for (guint i = 0; i < G_N_ELEMENTS(start); i++)
    g_ptr_array_add(args, start[i]);
  for (guint i = 1; program[i]; i++) {
    g_ptr_array_add(args, "--with");
    g_ptr_array_add(args, program[i]);
  }
  g_ptr_array_add(args, NULL);
  return run_plan(path, (char **)args->pdata, err);
}
static gboolean any_agent(void) {
  JsonArray *a = tool_list("agents");
  return a && json_array_get_length(a);
}

// --- Wording of the core's facts --------------------------------------------
static char *when(gint64 at) {
  g_autoptr(GDateTime) d = g_date_time_new_from_unix_local(at);
  return d ? g_date_time_format(d, "%x %H:%M") : g_strdup("");
}
static char *ago(gint64 at) {
  gint64 s = MAX(0, g_get_real_time() / G_USEC_PER_SEC - at);
  guint n;
  if (s < 90)
    return g_strdup(_("just now"));
  if (s < 5400) {
    n = (s + 30) / 60;
    return g_strdup_printf(ngettext("%u minute ago", "%u minutes ago", n), n);
  }
  if (s < 129600) {
    n = (s + 1800) / 3600;
    return g_strdup_printf(ngettext("%u hour ago", "%u hours ago", n), n);
  }
  n = (s + 43200) / 86400;
  return g_strdup_printf(ngettext("%u day ago", "%u days ago", n), n);
}
static guint count(JsonObject *o, const char *key) {
  return json_object_get_int_member_with_default(o, key, 0);
}
enum { SHORT, BRANCH, FULL };
static char *describe(JsonObject *o, int detail) {
  g_autoptr(GPtrArray) parts = g_ptr_array_new_with_free_func(g_free);
  JsonObject *repo = json_object_get_object_member(o, "repo");
  if (detail >= BRANCH && *text_of(repo, "branch"))
    g_ptr_array_add(parts, g_strdup(text_of(repo, "branch")));
  guint before = parts->len, n;
  if (*text_of(o, "waiting")) {
    const char *name = tool_name("agents", text_of(o, "waiting"));
    // Translators: %s is a coding agent such as Claude Code.
    g_ptr_array_add(parts,
                    g_strdup_printf(_("%s is waiting for an answer"),
                                    name ? name : text_of(o, "waiting")));
  }
  if ((n = count(o, "unseen"))) {
    guint lines = count(o, "unseen_lines");
    g_autofree char *size =
        g_strdup_printf(ngettext("%u line", "%u lines", lines), lines);
    g_autofree char *what = g_strdup_printf(
        json_object_get_boolean_member(o, "capped")
            ? ngettext("more than %u new agent commit",
                       "more than %u new agent commits", n)
            : ngettext("%u new agent commit", "%u new agent commits", n),
        n);
    g_ptr_array_add(parts, detail == FULL ? g_strdup_printf("%s (%s)", what, size)
                                : g_strdup(what));
  }
  if ((n = count(repo, "dirty")))
    g_ptr_array_add(parts, g_strdup_printf(ngettext("%u uncommitted change",
                                                    "%u uncommitted changes", n),
                                           n));
  if ((n = count(repo, "ahead")))
    g_ptr_array_add(
        parts, g_strdup_printf(ngettext("%u commit not pushed",
                                        "%u commits not pushed", n),
                               n));
  gint64 at = json_object_get_int_member(o, "at");
  if (parts->len == before && at && json_object_get_boolean_member(repo, "present"))
    g_ptr_array_add(parts, g_strdup(_("everything committed")));
  if (at && detail != BRANCH) // the row above already says when
    g_ptr_array_add(parts, ago(at));
  g_ptr_array_add(parts, NULL);
  return g_strjoinv(" · ", (char **)parts->pdata);
}
static char *problem(JsonObject *o) {
  const char *code = text_of(o, "error"), *detail = text_of(o, "detail");
  if (!strcmp(code, "agent_missing"))
    return g_strdup_printf(_("%s is not installed."), detail);
  if (!strcmp(code, "agent_unknown"))
    return g_strdup_printf(_("Unknown agent: %s"), detail);
  if (!strcmp(code, "no_terminal"))
    return g_strdup(_("No supported terminal found."));
  if (!strcmp(code, "brief_unsupported"))
    return g_strdup_printf(
        _("%s cannot write briefings yet. Choose Claude Code or Codex."),
        detail);
  if (!strcmp(code, "brief_failed"))
    return g_strdup_printf(_("The agent reported a problem: %s"), detail);
  if (!strcmp(code, "brief_invalid"))
    return g_strdup(_("The answer was not a valid briefing. Try again."));
  return g_strdup(code);
}

// --- State of every project in the list -----------------------------------
static void index_project(Project *p) {
  g_autofree char *index = g_strjoin(
      " ", p->path, ide_name(default_cmd(p)), p->state ? _(states[p->state]) : "",
      p->note ? p->note : "", p->label ? p->label : "",
      p->headline ? p->headline : "", NULL);
  g_free(p->location);
  p->location = fold(index);
}
static void show_memo(GtkWidget *memo, Project *p) {
  g_autoptr(GPtrArray) parts = g_ptr_array_new();
  if (p->state)
    g_ptr_array_add(parts, (gpointer)_(states[p->state]));
  if (p->note && *p->note)
    g_ptr_array_add(parts, p->note);
  if (p->label && *p->label)
    g_ptr_array_add(parts, p->label);
  g_ptr_array_add(parts, NULL);
  g_autofree char *text = g_strjoinv(" · ", (char **)parts->pdata);
  gtk_label_set_text(GTK_LABEL(memo), text);
  gtk_widget_set_visible(memo, *text);
  GtkStyleContext *css = gtk_widget_get_style_context(memo);
  gboolean urgent =
      p->level && (!strcmp(p->level, "question") || !strcmp(p->level, "review"));
  gboolean quiet = p->level && !strcmp(p->level, "clean") && !p->state &&
                   !(p->note && *p->note);
  (urgent ? gtk_style_context_add_class
          : gtk_style_context_remove_class)(css, "urgent");
  (quiet ? gtk_style_context_add_class
         : gtk_style_context_remove_class)(css, "quiet");
}
static Project *find_project(const char *path) {
  for (guint i = 0; i < all->len; i++)
    if (!strcmp(((Project *)all->pdata[i])->path, path))
      return all->pdata[i];
  return NULL;
}
static void apply_state(JsonObject *o) {
  Project *p = find_project(text_of(o, "path"));
  if (!p)
    return;
  g_free(p->level);
  g_free(p->label);
  g_free(p->headline);
  p->level = g_strdup(text_of(o, "level"));
  p->label = describe(o, SHORT);
  p->headline = g_strdup(text_of(o, "headline"));
  p->stale = json_object_get_boolean_member_with_default(o, "stale", FALSE);
  p->active = json_object_get_int_member_with_default(o, "at", 0);
  index_project(p);
  sqlite3_stmt *st = NULL;
  if (database() &&
      sqlite3_prepare_v2(db,
                         "INSERT INTO facts(path,level,label,headline) "
                         "VALUES(?1,?2,?3,?4) ON CONFLICT(path) DO UPDATE SET "
                         "level=excluded.level,label=excluded.label,"
                         "headline=excluded.headline",
                         -1, &st, NULL) == SQLITE_OK) {
    const char *v[] = {p->path, p->level, p->label, p->headline};
    for (int i = 0; i < 4; i++)
      sqlite3_bind_text(st, i + 1, v[i], -1, SQLITE_TRANSIENT);
    sqlite3_step(st);
  }
  sqlite3_finalize(st);
  for (guint i = 0; i < hits->len; i++) {
    if (hits->pdata[i] != p)
      continue;
    GtkListBoxRow *row = gtk_list_box_get_row_at_index(GTK_LIST_BOX(list), i);
    if (row)
      show_memo(g_object_get_data(G_OBJECT(row), "memo"), p);
  }
}
static const char *brief_language(void) {
  // Translators: the English name of your language, for example "German".
  // Agents write their briefings in it.
  return C_("language for AI briefings", "English");
}
// Opt-in: refreshes at most two outdated briefings per start, each at most
// every 30 minutes. The processes outlive the palette on purpose.
static void refresh_briefs(void) {
  g_autofree char *on = setting("auto_brief");
  if (strcmp(on, "1"))
    return;
  g_autofree char *agent = default_agent(TRUE);
  gint64 now = g_get_real_time() / G_USEC_PER_SEC;
  for (guint i = 0, n = 0; *agent && i < all->len && n < 2; i++) {
    Project *p = all->pdata[i];
    // Nothing is sent to an AI from projects that were merely found.
    if (p->found || !p->stale || now - p->active > 7 * 86400 || now - p->tried < 1800)
      continue;
    char *args[] = {core,      "brief", (char *)p->path,           "--agent",
                    agent,     "--seen", p->seen ? p->seen : "", "--language",
                    (char *)brief_language(), NULL};
    sql("INSERT INTO facts(path,seen,tried) VALUES(?1,?2,?3) ON CONFLICT(path) "
        "DO UPDATE SET tried=excluded.tried",
        p->path, p->seen ? p->seen : "", now);
    p->tried = now;
    g_spawn_async(NULL, args, NULL,
                  G_SPAWN_STDOUT_TO_DEV_NULL | G_SPAWN_STDERR_TO_DEV_NULL, NULL,
                  NULL, NULL, NULL);
    n++;
  }
}
static void state_line(GObject *source, GAsyncResult *result, gpointer child) {
  GDataInputStream *in = G_DATA_INPUT_STREAM(source);
  g_autofree char *line =
      g_data_input_stream_read_line_finish_utf8(in, result, NULL, NULL);
  if (child != (gpointer)overview)
    return;
  if (!line) {
    g_clear_object(&overview);
    refresh_briefs();
    return;
  }
  g_autoptr(JsonParser) json = json_parser_new();
  if (json_parser_load_from_data(json, line, -1, NULL) && root_of(json))
    apply_state(root_of(json));
  g_data_input_stream_read_line_async(in, 0, NULL, state_line, child);
}
static GString *project_lines(void) {
  GString *paths = g_string_new(NULL);
  for (guint i = 0; i < all->len && i < 40; i++) {
    Project *p = all->pdata[i];
    if (!strpbrk(p->path, "\n\r\t"))
      g_string_append_printf(paths, "%s\t%s\n", p->seen ? p->seen : "",
                             p->path);
  }
  return paths;
}
static void start_overview(void) {
  if (overview) {
    g_subprocess_force_exit(overview);
    g_clear_object(&overview);
  }
  g_autoptr(GString) paths = project_lines();
  overview = g_subprocess_new(G_SUBPROCESS_FLAGS_STDIN_PIPE |
                                  G_SUBPROCESS_FLAGS_STDOUT_PIPE |
                                  G_SUBPROCESS_FLAGS_STDERR_SILENCE,
                              NULL, core, "overview", NULL);
  if (!overview)
    return;
  // At most 40 paths: this fits the pipe buffer, so the write cannot block.
  GOutputStream *to = g_subprocess_get_stdin_pipe(overview);
  g_output_stream_write_all(to, paths->str, MIN(paths->len, 60000), NULL, NULL,
                            NULL);
  g_output_stream_close(to, NULL, NULL);
  g_autoptr(GDataInputStream) in =
      g_data_input_stream_new(g_subprocess_get_stdout_pipe(overview));
  g_data_input_stream_read_line_async(in, 0, NULL, state_line, overview);
}

#include "discover.h"
// --- Details of the selected project ---------------------------------------
static void got_context(GObject *source, GAsyncResult *result, gpointer data) {
  g_autofree char *path = data, *out = NULL;
  gboolean ok = g_subprocess_communicate_utf8_finish(G_SUBPROCESS(source),
                                                     result, &out, NULL, NULL);
  if (source != (GObject *)asker)
    return;
  g_clear_object(&asker);
  g_autoptr(JsonParser) json = json_parser_new();
  if (!ok || !out || !json_parser_load_from_data(json, out, -1, NULL) ||
      !root_of(json))
    return;
  g_set_object(&context_json, json);
  g_free(context_path);
  context_path = g_steal_pointer(&path);
  JsonObject *o = root_of(context_json);
  Project *p = find_project(context_path);
  g_autofree char *facts = describe(o, BRANCH);
  if (*facts)
    gtk_label_set_text(GTK_LABEL(story_facts), facts);
  JsonArray *ss = json_object_get_array_member(o, "sessions");
  const char *last = text_of(json_object_get_object_member(o, "repo"), "last");
  const char *headline = text_of(o, "headline");
  gboolean noted = p && p->note && *p->note;
  // Without session or briefing the headline is the last commit: say it once.
  gboolean same = !noted && !strcmp(headline, last);
  g_autofree char *commit = g_strdup_printf(_("Last commit: %s"), last);
  if (!noted && *headline)
    gtk_label_set_text(GTK_LABEL(story_title), same ? commit : headline);
  g_autofree char *text =
      json_array_get_length(ss)
          ? g_strdup_printf(_("You last asked: %s"),
                            text_of(json_array_get_object_element(ss, 0), "ask"))
          : g_strdup(same || !*last ? "" : commit);
  gtk_label_set_text(GTK_LABEL(story_text), text);
  gtk_widget_set_visible(story_text, *text);
}
static void drop_context(void) {
  if (asker) {
    g_subprocess_force_exit(asker);
    g_clear_object(&asker);
  }
  g_clear_object(&context_json);
  g_clear_pointer(&context_path, g_free);
}
static void ask_context(Project *p) {
  asker = g_subprocess_new(
      G_SUBPROCESS_FLAGS_STDOUT_PIPE | G_SUBPROCESS_FLAGS_STDERR_SILENCE, NULL,
      core, "context", p->path, "--seen", p->seen ? p->seen : "", NULL);
  if (asker)
    g_subprocess_communicate_utf8_async(asker, NULL, NULL, got_context,
                                        g_strdup(p->path));
}
// The context of `p`, fetched now if the selection has not delivered it yet.
static JsonObject *need_context(Project *p) {
  if (context_json && !g_strcmp0(context_path, p->path))
    return root_of(context_json);
  drop_context();
  char *args[] = {core,     "context",
                  (char *)p->path, "--seen",
                  p->seen ? p->seen : "", NULL};
  g_autofree char *out = NULL;
  g_autoptr(JsonParser) json = json_parser_new();
  if (!g_spawn_sync(NULL, args, NULL, 0, NULL, NULL, &out, NULL, NULL, NULL) ||
      !out || !json_parser_load_from_data(json, out, -1, NULL))
    return NULL;
  context_json = g_steal_pointer(&json);
  context_path = g_strdup(p->path);
  return root_of(context_json);
}
static JsonObject *newest_session(Project *p) {
  JsonObject *o = need_context(p);
  JsonArray *a = o ? json_object_get_array_member(o, "sessions") : NULL;
  return a && json_array_get_length(a) ? json_array_get_object_element(a, 0)
                                       : NULL;
}
static void started(gboolean ok, GError *err) {
  if (ok) {
    gtk_main_quit();
    return;
  }
  const char *why = err ? err->message : _("Start failed");
  gtk_label_set_text(GTK_LABEL(footer), why);
  gtk_widget_set_tooltip_text(footer, why);
}
static void start_agent(Project *p) {
  g_autofree char *agent = default_agent(FALSE);
  g_autoptr(GError) err = NULL;
  if (!*agent) {
    gtk_label_set_text(GTK_LABEL(footer), _("No coding agent available, see the settings"));
    return;
  }
  gboolean ok = launch_terminal(p->path, agent, "", &err);
  started(ok, err);
}
// Reopens the newest known conversation, whichever agent it belongs to.
static void continue_agent(Project *p) {
  JsonObject *s = newest_session(p);
  g_autofree char *agent =
      s ? g_strdup(text_of(s, "agent")) : default_agent(FALSE);
  g_autoptr(GError) err = NULL;
  gboolean ok =
      launch_terminal(p->path, agent, s ? text_of(s, "id") : "last", &err);
  started(ok, err);
}

// --- Menu: which agent, which terminal --------------------------------------
static void pick_agent(GtkWidget *item, gpointer data) {
  const char *agent = g_object_get_data(G_OBJECT(item), "agent"),
             *session = g_object_get_data(G_OBJECT(item), "session");
  int i = selected();
  if (i < 0 || (guint)i >= hits->len)
    return;
  if (!*session)
    set_setting("agent", agent);
  g_autoptr(GError) err = NULL;
  gboolean ok = launch_terminal(((Project *)hits->pdata[i])->path, agent,
                                session, &err);
  started(ok, err);
}
static void pick_terminal(GtkCheckMenuItem *item, gpointer data) {
  if (gtk_check_menu_item_get_active(item))
    set_setting("terminal", g_object_get_data(G_OBJECT(item), "terminal"));
}
static void agent_item(GtkWidget *menu, const char *text, const char *agent,
                       const char *session) {
  GtkWidget *item = gtk_menu_item_new_with_label(text);
  g_object_set_data_full(G_OBJECT(item), "agent", g_strdup(agent), g_free);
  g_object_set_data_full(G_OBJECT(item), "session", g_strdup(session), g_free);
  g_signal_connect(item, "activate", G_CALLBACK(pick_agent), NULL);
  gtk_menu_shell_append(GTK_MENU_SHELL(menu), item);
}
static void show_agents(Project *p, GtkWidget *anchor) {
  GtkWidget *menu = gtk_menu_new();
  JsonArray *a = tool_list("agents");
  for (guint i = 0; a && i < json_array_get_length(a); i++) {
    JsonObject *o = json_array_get_object_element(a, i);
    g_autofree char *text = g_strdup_printf(_("Start %s"), text_of(o, "name"));
    agent_item(menu, text, text_of(o, "id"), "");
  }
  if (!a || !json_array_get_length(a)) {
    GtkWidget *none = gtk_menu_item_new_with_label(
        _("No coding agent available, see the settings"));
    gtk_widget_set_sensitive(none, FALSE);
    gtk_menu_shell_append(GTK_MENU_SHELL(menu), none);
  }
  gtk_menu_shell_append(GTK_MENU_SHELL(menu), gtk_separator_menu_item_new());
  JsonObject *o = need_context(p);
  JsonArray *past = o ? json_object_get_array_member(o, "sessions") : NULL;
  for (guint i = 0; past && i < json_array_get_length(past); i++) {
    JsonObject *s = json_array_get_object_element(past, i);
    const char *name = tool_name("agents", text_of(s, "agent"));
    if (!name)
      continue;
    g_autofree char *title = g_utf8_substring(
        text_of(s, "title"), 0,
        MIN(60, g_utf8_strlen(text_of(s, "title"), -1)));
    g_autofree char *text =
        g_strdup_printf(_("Continue: %s  (%s)"), title, name);
    agent_item(menu, text, text_of(s, "agent"), text_of(s, "id"));
  }
  gtk_menu_shell_append(GTK_MENU_SHELL(menu), gtk_separator_menu_item_new());
  GtkWidget *sub = gtk_menu_new(),
            *terminal = gtk_menu_item_new_with_label(_("Terminal"));
  g_autofree char *now = setting("terminal");
  JsonArray *t = tool_list("terminals");
  GSList *group = NULL;
  for (guint i = 0; t && i < json_array_get_length(t); i++) {
    JsonObject *x = json_array_get_object_element(t, i);
    GtkWidget *item =
        gtk_radio_menu_item_new_with_label(group, text_of(x, "name"));
    group = gtk_radio_menu_item_get_group(GTK_RADIO_MENU_ITEM(item));
    if (!strcmp(now, text_of(x, "id")))
      gtk_check_menu_item_set_active(GTK_CHECK_MENU_ITEM(item), TRUE);
    g_object_set_data_full(G_OBJECT(item), "terminal",
                           g_strdup(text_of(x, "id")), g_free);
    g_signal_connect(item, "toggled", G_CALLBACK(pick_terminal), NULL);
    gtk_menu_shell_append(GTK_MENU_SHELL(sub), item);
  }
  gtk_menu_item_set_submenu(GTK_MENU_ITEM(terminal), sub);
  gtk_menu_shell_append(GTK_MENU_SHELL(menu), terminal);
  gtk_menu_attach_to_widget(GTK_MENU(menu), window, NULL);
  g_signal_connect_swapped(menu, "selection-done",
                           G_CALLBACK(gtk_widget_destroy), menu);
  gtk_widget_show_all(menu);
  g_autoptr(GdkEvent) ev = gtk_get_current_event();
  gtk_menu_popup_at_widget(GTK_MENU(menu), anchor, GDK_GRAVITY_NORTH_EAST,
                           GDK_GRAVITY_SOUTH_EAST, ev);
}

#include "notices.h"
// --- Briefing ----------------------------------------------------------------
enum { MAKE = 1, UNDERSTOOD, CONTINUE, SESSIONS };
static void show_sessions(Project *p);
static GtkWidget *page, *brief_note, *brief_spin, *brief_dialog;
static GSubprocess *writer;
static void recommend(GtkWidget *dialog, int response) {
  style(gtk_dialog_get_widget_for_response(GTK_DIALOG(dialog), response),
        "suggested-action");
}
static const struct {
  int act, response;
} answers[] = {{SUMMARIZE, MAKE},
               {CONFIRM, UNDERSTOOD},
               {'s', SESSIONS},
               {'w', CONTINUE}};
static gboolean dialog_keys(GtkWidget *dialog, GdkEventKey *ev, gpointer data) {
  int act = action_of(ev, IN_BRIEFING);
  for (guint i = 0; act && i < G_N_ELEMENTS(answers); i++) {
    GtkWidget *b = gtk_dialog_get_widget_for_response(GTK_DIALOG(dialog),
                                                      answers[i].response);
    if (b && gtk_widget_get_sensitive(b) && answers[i].act == act) {
      gtk_dialog_response(GTK_DIALOG(dialog), answers[i].response);
      return TRUE;
    }
  }
  return FALSE;
}
static void add_shortcuts(GtkWidget *dialog) {
  for (guint i = 0; i < G_N_ELEMENTS(answers); i++) {
    GtkWidget *b = gtk_dialog_get_widget_for_response(GTK_DIALOG(dialog),
                                                      answers[i].response);
    g_autofree char *keys = keys_label(answers[i].act);
    if (b)
      gtk_widget_set_tooltip_text(b, keys);
  }
  // Nothing typed here can get lost, so a newer start may close it.
  g_object_set_data(G_OBJECT(dialog), "expendable", dialog);
  g_signal_connect(dialog, "key-press-event", G_CALLBACK(dialog_keys), NULL);
}
static GtkWidget *wrapped(const char *text, const char *css) {
  GtkWidget *w = label(text, css);
  gtk_label_set_single_line_mode(GTK_LABEL(w), FALSE);
  gtk_label_set_ellipsize(GTK_LABEL(w), PANGO_ELLIPSIZE_NONE);
  gtk_label_set_line_wrap(GTK_LABEL(w), TRUE);
  gtk_label_set_line_wrap_mode(GTK_LABEL(w), PANGO_WRAP_WORD_CHAR);
  gtk_label_set_selectable(GTK_LABEL(w), TRUE);
  gtk_widget_set_can_focus(w, FALSE);
  gtk_label_set_max_width_chars(GTK_LABEL(w), 72);
  return w;
}
static void para(const char *caption, const char *text) {
  if (!text || !*text)
    return;
  if (caption)
    pack(page, label(caption, "caption"), FALSE);
  pack(page, wrapped(text, "para"), FALSE);
}
// A list item whose wrapped lines stay clear of the bullet, number or tag.
static GtkWidget *item(const char *caption, GtkWidget *mark, const char *text) {
  if (caption)
    pack(page, label(caption, "caption"), FALSE);
  GtkWidget *line = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
  gtk_widget_set_valign(mark, GTK_ALIGN_START);
  pack(line, mark, FALSE);
  pack(line, wrapped(text, "para"), TRUE);
  pack(page, line, FALSE);
  return line;
}
static void bullets(const char *caption, JsonArray *a) {
  for (guint i = 0; a && i < json_array_get_length(a); i++)
    item(i ? NULL : caption, label("•", "detail"),
         json_array_get_string_element(a, i));
}
static void fill_brief(JsonObject *o) {
  brief_shown(o);
  gtk_container_foreach(GTK_CONTAINER(page), destroy_row, NULL);
  JsonObject *repo = json_object_get_object_member(o, "repo");
  JsonNode *bn = json_object_get_member(o, "brief");
  if (bn && JSON_NODE_HOLDS_OBJECT(bn)) {
    JsonObject *b = json_node_get_object(bn);
    para(_("Next step"), text_of(b, "next"));
    para(_("What this is about"), text_of(b, "goal"));
    para(_("Where it stands"), text_of(b, "state"));
    bullets(_("What changed"), json_object_get_array_member(b, "changed"));
    para(_("Why"), text_of(b, "why"));
    bullets(_("Open points"), json_object_get_array_member(b, "open"));
    bullets(_("Can you answer these?"),
            json_object_get_array_member(b, "check"));
    g_autofree char *date = when(json_object_get_int_member(b, "at"));
    const char *by = tool_name("agents", text_of(b, "by"));
    g_autofree char *note = g_strdup_printf(
        json_object_get_boolean_member(o, "stale")
            ? _("AI summary by %s, %s. Outdated: something changed since then.")
            : _("AI summary by %s, %s. It may contain mistakes."),
        by ? by : text_of(b, "by"), date);
    gtk_label_set_text(GTK_LABEL(brief_note), note);
  } else {
    g_autofree char *agent = default_agent(TRUE);
    const char *name = tool_name("agents", agent);
    g_autofree char *note =
        name ? g_strdup_printf(_("“Summarize” sends commit texts, file names "
                                 "and session excerpts to %s."),
                               name)
             : g_strdup(
                   _("Install Claude Code or Codex for AI briefings."));
    gtk_label_set_text(GTK_LABEL(brief_note), note);
  }
  JsonArray *commits = json_object_get_array_member(repo, "commits");
  guint n = json_array_get_length(commits);
  g_autofree char *head = g_strdup_printf(
      json_object_get_boolean_member(repo, "since_seen")
          ? ngettext("Since you last confirmed (%u commit)",
                     "Since you last confirmed (%u commits)", n)
          : ngettext("Last 14 days (%u commit)", "Last 14 days (%u commits)",
                     n),
      n);
  g_autoptr(GtkSizeGroup) marks = gtk_size_group_new(GTK_SIZE_GROUP_HORIZONTAL);
  for (guint i = 0; i < n && i < 12; i++) {
    JsonObject *c = json_array_get_object_element(commits, i);
    gboolean agent = json_object_get_boolean_member(c, "agent");
    g_autofree char *size = g_strdup_printf(
        "+%" G_GINT64_FORMAT "  −%" G_GINT64_FORMAT,
        json_object_get_int_member(c, "added"),
        json_object_get_int_member(c, "removed"));
    GtkWidget *mark = label(agent ? _("Agent") : _("Person"), "tag");
    gtk_label_set_xalign(GTK_LABEL(mark), .5);
    if (agent)
      style(mark, "by-agent");
    gtk_size_group_add_widget(marks, mark);
    GtkWidget *line = item(i ? NULL : head, mark, text_of(c, "subject")),
              *lines = label(size, "detail");
    gtk_widget_set_valign(lines, GTK_ALIGN_START);
    pack(line, lines, FALSE);
    if (*text_of(c, "why")) {
      GtkWidget *gap = label("", "tag-gap");
      gtk_size_group_add_widget(marks, gap);
      GtkWidget *why = item(NULL, gap, text_of(c, "why"));
      style(why, "why");
    }
  }
  JsonArray *ss = json_object_get_array_member(o, "sessions");
  for (guint i = 0; i < json_array_get_length(ss); i++) {
    JsonObject *s = json_array_get_object_element(ss, i);
    const char *name = tool_name("agents", text_of(s, "agent"));
    g_autofree char *date = when(json_object_get_int_member(s, "at"));
    g_autofree char *cap =
        g_strdup_printf("%s, %s: %s", name ? name : text_of(s, "agent"), date,
                        text_of(s, "title"));
    g_autofree char *ask = g_strdup_printf(_("You: %s"), text_of(s, "ask"));
    g_autofree char *reply = g_strdup_printf(_("Agent: %s"), text_of(s, "reply"));
    para(cap, ask);
    if (*text_of(s, "reply"))
      para(NULL, reply);
  }
  if (!n && !json_array_get_length(ss))
    para(_("Nothing to report yet"),
         _("No new commits and no agent session in this project."));
  gtk_widget_show_all(page);
}
static void brief_busy(gboolean on) {
  gtk_dialog_set_response_sensitive(GTK_DIALOG(brief_dialog), MAKE, !on);
  gtk_widget_set_visible(brief_spin, on);
  (on ? gtk_spinner_start : gtk_spinner_stop)(GTK_SPINNER(brief_spin));
}
static void brief_done(GObject *source, GAsyncResult *result, gpointer data) {
  g_autofree char *path = data, *out = NULL;
  g_subprocess_communicate_utf8_finish(G_SUBPROCESS(source), result, &out, NULL,
                                       NULL);
  gboolean mine = source == (GObject *)writer;
  if (mine)
    g_clear_object(&writer);
  if (!mine || !brief_dialog)
    return;
  brief_busy(FALSE);
  g_autoptr(JsonParser) json = json_parser_new();
  if (!out || !json_parser_load_from_data(json, out, -1, NULL) ||
      !root_of(json)) {
    gtk_label_set_text(GTK_LABEL(brief_note), _("The briefing failed."));
    return;
  }
  JsonObject *o = root_of(json);
  if (*text_of(o, "error")) {
    g_autofree char *why = problem(o);
    gtk_label_set_text(GTK_LABEL(brief_note), why);
    return;
  }
  drop_context();
  context_json = g_steal_pointer(&json);
  context_path = g_steal_pointer(&path);
  fill_brief(root_of(context_json));
  apply_state(root_of(context_json));
}
static void auto_toggled(GtkToggleButton *b, gpointer data) {
  set_setting("auto_brief", gtk_toggle_button_get_active(b) ? "1" : "0");
}
static void briefing(Project *p) {
  JsonObject *o = need_context(p);
  if (!o) {
    gtk_label_set_text(GTK_LABEL(footer), _("The project state could not be read"));
    return;
  }
  g_autofree char *path = g_strdup(p->path);
  brief_dialog = gtk_dialog_new_with_buttons(
      _("Briefing"), GTK_WINDOW(window),
      GTK_DIALOG_MODAL | GTK_DIALOG_DESTROY_WITH_PARENT, _("_Summarize"),
      MAKE, _("_Understood"), UNDERSTOOD, _("_Continue session"), CONTINUE,
      _("_All sessions"), SESSIONS, NULL);
  gtk_window_set_default_size(GTK_WINDOW(brief_dialog), 660, 620);
  style(brief_dialog, "editor");
  GtkWidget *body = gtk_dialog_get_content_area(GTK_DIALOG(brief_dialog));
  gtk_container_set_border_width(GTK_CONTAINER(body), 18);
  gtk_box_set_spacing(GTK_BOX(body), 6);
  pack(body, label(p->name, "project"), FALSE);
  g_autofree char *summary = describe(o, FULL);
  GtkWidget *facts = wrapped(summary, "detail");
  pack(body, facts, FALSE);
  GtkWidget *view = gtk_scrolled_window_new(NULL, NULL);
  gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(view), GTK_POLICY_NEVER,
                                 GTK_POLICY_AUTOMATIC);
  page = gtk_box_new(GTK_ORIENTATION_VERTICAL, 5);
  gtk_container_add(GTK_CONTAINER(view), page);
  pack(body, view, TRUE);
  GtkWidget *line = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
  brief_spin = gtk_spinner_new();
  brief_note = label("", "detail");
  gtk_label_set_ellipsize(GTK_LABEL(brief_note), PANGO_ELLIPSIZE_END);
  pack(line, brief_spin, FALSE);
  pack(line, brief_note, TRUE);
  pack(body, line, FALSE);
  GtkWidget *keep = gtk_check_button_new_with_label(
      _("Update briefings of active projects automatically when opening"));
  gtk_widget_set_tooltip_text(
      keep, _("At most two projects per start and every 30 minutes. Uses the "
              "quota of your agent."));
  g_autofree char *on = setting("auto_brief");
  gtk_toggle_button_set_active(GTK_TOGGLE_BUTTON(keep), !strcmp(on, "1"));
  g_signal_connect(keep, "toggled", G_CALLBACK(auto_toggled), NULL);
  pack(body, keep, FALSE);
  g_autofree char *agent = default_agent(TRUE);
  recommend(brief_dialog, UNDERSTOOD);
  add_shortcuts(brief_dialog);
  gtk_widget_show_all(brief_dialog);
  fill_brief(o);
  brief_busy(FALSE);
  gtk_dialog_set_response_sensitive(GTK_DIALOG(brief_dialog), MAKE, *agent);
  g_autofree char *head =
      g_strdup(text_of(json_object_get_object_member(o, "repo"), "head"));
  gtk_dialog_set_response_sensitive(GTK_DIALOG(brief_dialog), UNDERSTOOD,
                                    *head);
  gtk_dialog_set_response_sensitive(GTK_DIALOG(brief_dialog), CONTINUE,
                                    newest_session(p) != NULL);
  int answer;
  while ((answer = gtk_dialog_run(GTK_DIALOG(brief_dialog))) == MAKE) {
    g_clear_object(&writer);
    writer = g_subprocess_new(
        G_SUBPROCESS_FLAGS_STDOUT_PIPE | G_SUBPROCESS_FLAGS_STDERR_SILENCE,
        NULL, core, "brief", path, "--agent", agent, "--seen",
        p->seen ? p->seen : "", "--language", brief_language(), NULL);
    if (!writer)
      continue;
    brief_busy(TRUE);
    gtk_label_set_text(GTK_LABEL(brief_note),
                       _("Summarizing, usually less than a minute …"));
    g_subprocess_communicate_utf8_async(writer, NULL, NULL, brief_done,
                                        g_strdup(path));
  }
  // Closing the dialog keeps a running briefing alive; it is stored when done.
  g_clear_object(&writer);
  gtk_widget_destroy(brief_dialog);
  brief_dialog = NULL;
  if (answer == UNDERSTOOD) {
    // The commit shown in the dialog, not whatever an agent added meanwhile.
    gboolean ok =
        sql("INSERT INTO facts(path,seen) VALUES(?1,?2) ON CONFLICT(path) DO "
            "UPDATE SET seen=excluded.seen",
            path, head, 0);
    refresh(path);
    gtk_label_set_text(GTK_LABEL(footer),
                       ok ? _("Marked as understood") : _("Saving failed"));
  } else if (answer == CONTINUE)
    continue_agent(p);
  else if (answer == SESSIONS)
    show_sessions(p);
}

// --- Past agent sessions -----------------------------------------------------
static void show_session(GtkListBox *box, GtkListBoxRow *row, gpointer view) {
  JsonObject *s = row ? g_object_get_data(G_OBJECT(row), "session") : NULL;
  if (!s)
    return;
  gtk_container_foreach(GTK_CONTAINER(page), destroy_row, NULL);
  JsonArray *asks = json_object_get_array_member(s, "asks");
  guint n = json_array_get_length(asks), turns = count(s, "turns");
  g_autofree char *head =
      g_strdup_printf(ngettext("What you asked for (%u request)",
                               "What you asked for (%u requests)", turns),
                      turns);
  g_autoptr(GtkSizeGroup) marks = gtk_size_group_new(GTK_SIZE_GROUP_HORIZONTAL);
  for (guint i = 0; i < n; i++) {
    g_autofree char *number = g_strdup_printf("%u.", i + 1);
    GtkWidget *mark = label(number, "detail");
    gtk_size_group_add_widget(marks, mark);
    item(i ? NULL : head, mark, json_array_get_string_element(asks, i));
  }
  if (turns > n)
    para(NULL, "…");
  para(_("Result"), text_of(s, "reply"));
  JsonArray *files = json_object_get_array_member(s, "files"),
            *commits = json_object_get_array_member(s, "commits");
  bullets(_("Commits during this session"), commits);
  bullets(_("Files edited"), files);
  if (!json_array_get_length(files))
    para(_("Files edited"),
         _("None recorded. Edits through shell commands do not show up here."));
  gtk_widget_show_all(page);
  gtk_adjustment_set_value(
      gtk_scrolled_window_get_vadjustment(GTK_SCROLLED_WINDOW(view)), 0);
}
static void chosen(GtkWidget *dialog) {
  gtk_dialog_response(GTK_DIALOG(dialog), CONTINUE);
}
static void show_sessions(Project *p) {
  char *args[] = {core, "sessions", (char *)p->path, NULL};
  g_autofree char *out = NULL, *path = g_strdup(p->path);
  g_autoptr(JsonParser) json = json_parser_new();
  if (!g_spawn_sync(NULL, args, NULL, 0, NULL, NULL, &out, NULL, NULL, NULL) ||
      !out || !json_parser_load_from_data(json, out, -1, NULL) ||
      !root_of(json)) {
    gtk_label_set_text(GTK_LABEL(footer), _("The sessions could not be read"));
    return;
  }
  JsonArray *ss = json_object_get_array_member(root_of(json), "sessions");
  guint n = json_array_get_length(ss);
  if (!n) {
    gtk_label_set_text(GTK_LABEL(footer),
                       _("No agent sessions in this project yet"));
    return;
  }
  GtkWidget *dialog = gtk_dialog_new_with_buttons(
      _("Agent sessions"), GTK_WINDOW(window),
      GTK_DIALOG_MODAL | GTK_DIALOG_DESTROY_WITH_PARENT,
      _("_Continue session"), CONTINUE, NULL);
  gtk_window_set_default_size(GTK_WINDOW(dialog), 920, 640);
  style(dialog, "editor");
  GtkWidget *body = gtk_dialog_get_content_area(GTK_DIALOG(dialog)),
            *split = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 16);
  gtk_container_set_border_width(GTK_CONTAINER(body), 18);
  pack(body, split, TRUE);
  GtkWidget *left = gtk_scrolled_window_new(NULL, NULL),
            *right = gtk_scrolled_window_new(NULL, NULL),
            *rows = gtk_list_box_new();
  gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(left), GTK_POLICY_NEVER,
                                 GTK_POLICY_AUTOMATIC);
  gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(right), GTK_POLICY_NEVER,
                                 GTK_POLICY_AUTOMATIC);
  gtk_widget_set_size_request(left, 300, -1);
  gtk_container_add(GTK_CONTAINER(left), rows);
  page = gtk_box_new(GTK_ORIENTATION_VERTICAL, 5);
  gtk_container_add(GTK_CONTAINER(right), page);
  pack(split, left, FALSE);
  pack(split, right, TRUE);
  for (guint i = 0; i < n; i++) {
    JsonObject *s = json_array_get_object_element(ss, i);
    const char *name = tool_name("agents", text_of(s, "agent"));
    g_autofree char *date = when(json_object_get_int_member(s, "at"));
    g_autofree char *line = g_strdup_printf(
        "%s  ·  %s", name ? name : text_of(s, "agent"), date);
    GtkWidget *row = gtk_list_box_row_new(),
              *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
    gtk_container_set_border_width(GTK_CONTAINER(box), 8);
    GtkWidget *title = label(text_of(s, "title"), "caption-plain");
    gtk_label_set_ellipsize(GTK_LABEL(title), PANGO_ELLIPSIZE_END);
    gtk_label_set_max_width_chars(GTK_LABEL(title), 34);
    pack(box, title, FALSE);
    pack(box, label(line, "detail"), FALSE);
    gtk_container_add(GTK_CONTAINER(row), box);
    g_object_set_data(G_OBJECT(row), "session", s);
    gtk_container_add(GTK_CONTAINER(rows), row);
  }
  g_signal_connect(rows, "row-selected", G_CALLBACK(show_session), right);
  g_signal_connect_swapped(rows, "row-activated", G_CALLBACK(chosen), dialog);
  recommend(dialog, CONTINUE);
  add_shortcuts(dialog);
  gtk_widget_show_all(dialog);
  GtkListBoxRow *first = gtk_list_box_get_row_at_index(GTK_LIST_BOX(rows), 0);
  gtk_list_box_select_row(GTK_LIST_BOX(rows), first);
  gtk_widget_grab_focus(GTK_WIDGET(first));
  int answer = gtk_dialog_run(GTK_DIALOG(dialog));
  GtkListBoxRow *row = gtk_list_box_get_selected_row(GTK_LIST_BOX(rows));
  JsonObject *s = row ? g_object_get_data(G_OBJECT(row), "session") : NULL;
  gtk_widget_destroy(dialog);
  if (answer == CONTINUE && s) {
    g_autoptr(GError) err = NULL;
    gboolean ok =
        launch_terminal(path, text_of(s, "agent"), text_of(s, "id"), &err);
    started(ok, err);
  }
}
