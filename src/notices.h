// Notifications: `codepick --due` decides what is worth telling and prints it;
// the panel icon runs that regularly and shows the result.
static gboolean is_on(const char *key) {
  g_autofree char *v = setting(key);
  return strcmp(v, "0") != 0;
}
// New if this fact was not told yet and the last one of its kind is `gap` old.
static gboolean untold(const char *path, const char *kind, const char *mark,
                       gint64 gap) {
  sqlite3_stmt *st = NULL;
  gboolean fresh = TRUE;
  if (!database() ||
      sqlite3_prepare_v2(db,
                         "SELECT mark,at FROM notices WHERE path=?1 AND kind=?2",
                         -1, &st, NULL) != SQLITE_OK)
    return FALSE;
  sqlite3_bind_text(st, 1, path, -1, SQLITE_TRANSIENT);
  sqlite3_bind_text(st, 2, kind, -1, SQLITE_TRANSIENT);
  if (sqlite3_step(st) == SQLITE_ROW)
    fresh = strcmp((const char *)sqlite3_column_text(st, 0), mark) != 0 &&
            g_get_real_time() / G_USEC_PER_SEC - sqlite3_column_int64(st, 1) >=
                gap;
  sqlite3_finalize(st);
  return fresh;
}
// Claims a fact. FALSE if it is taken already, also by a run at the same time.
static gboolean told(const char *path, const char *kind, const char *mark) {
  sqlite3_stmt *st = NULL;
  if (!database() ||
      sqlite3_prepare_v2(db,
                         "INSERT INTO notices(path,kind,mark,at) "
                         "VALUES(?1,?2,?3,?4) ON CONFLICT(path,kind) DO UPDATE "
                         "SET mark=excluded.mark,at=excluded.at "
                         "WHERE mark!=excluded.mark",
                         -1, &st, NULL) != SQLITE_OK)
    return FALSE;
  sqlite3_bind_text(st, 1, path, -1, SQLITE_TRANSIENT);
  sqlite3_bind_text(st, 2, kind, -1, SQLITE_TRANSIENT);
  sqlite3_bind_text(st, 3, mark, -1, SQLITE_TRANSIENT);
  sqlite3_bind_int64(st, 4, g_get_real_time() / G_USEC_PER_SEC);
  gboolean ok = sqlite3_step(st) == SQLITE_DONE && sqlite3_changes(db) == 1;
  sqlite3_finalize(st);
  return ok;
}
static JsonObject *brief_of(JsonObject *o) {
  JsonNode *n = json_object_get_member(o, "brief");
  return n && JSON_NODE_HOLDS_OBJECT(n) ? json_node_get_object(n) : NULL;
}
static void brief_shown(JsonObject *o) {
  JsonObject *b = brief_of(o);
  if (!b)
    return;
  g_autofree char *mark = g_strdup_printf(
      "%" G_GINT64_FORMAT, json_object_get_int_member(b, "at"));
  told(text_of(o, "path"), "brief", mark);
}
enum { QUIET = 600, DAY = 86400, MAX_NOTICES = 3 };
// At most one notice per project and three per run; the rest waits its turn.
static int print_due(void) {
  if (!is_on("notify"))
    return 0;
  g_autoptr(GString) paths = project_lines();
  g_autoptr(GSubprocess) run =
      g_subprocess_new(G_SUBPROCESS_FLAGS_STDIN_PIPE |
                           G_SUBPROCESS_FLAGS_STDOUT_PIPE,
                       NULL, core, "overview", NULL);
  g_autofree char *out = NULL;
  if (!run || !g_subprocess_communicate_utf8(run, paths->str, NULL, &out, NULL,
                                             NULL) || !out)
    return 1;
  // The first run only takes stock, so that nobody is greeted by a flood.
  g_autofree char *before = setting("notices_since");
  gboolean first = !*before;
  gint64 now = g_get_real_time() / G_USEC_PER_SEC;
  guint n = 0;
  GVariantBuilder list;
  g_variant_builder_init(&list, G_VARIANT_TYPE("a(sssss)"));
  g_auto(GStrv) lines = g_strsplit(out, "\n", -1);
  for (guint i = 0; lines[i] && (first || n < MAX_NOTICES); i++) {
    g_autoptr(JsonParser) json = json_parser_new();
    if (!*lines[i] || !json_parser_load_from_data(json, lines[i], -1, NULL) ||
        !root_of(json))
      continue;
    JsonObject *o = root_of(json), *b = brief_of(o);
    Project *p = find_project(text_of(o, "path"));
    if (!p)
      continue;
    JsonArray *ss = json_object_get_array_member(o, "sessions");
    JsonObject *s =
        json_array_get_length(ss) ? json_array_get_object_element(ss, 0) : NULL;
    JsonObject *repo = json_object_get_object_member(o, "repo");
    gint64 at = json_object_get_int_member(o, "at");
    gint64 talked = s ? json_object_get_int_member(s, "at") : 0;
    guint unseen = count(o, "unseen"), sum = count(o, "unseen_lines");
    const struct {
      const char *key, *kind;
    } kinds[] = {{"notify_waiting", "waiting"},
                 {"notify_review", "review"},
                 {"notify_brief", "brief"},
                 {"notify_note", "note"}};
    for (guint k = 0; k < G_N_ELEMENTS(kinds); k++) {
      g_autofree char *mark = NULL, *title = NULL, *body = NULL;
      const char *verb = "--briefing", *button = _("Open briefing");
      gint64 gap = 0;
      if (!is_on(kinds[k].key))
        continue;
      if (k == 0 && *text_of(o, "waiting") && s && now - talked >= QUIET &&
          now - talked < DAY) {
        const char *agent = tool_name("agents", text_of(o, "waiting"));
        mark = g_strdup_printf("%s:%" G_GINT64_FORMAT, text_of(s, "id"), talked);
        title = g_strdup_printf(_("%s is waiting for an answer"),
                                agent ? agent : text_of(o, "waiting"));
        body = g_strdup_printf("%s: %s", p->name, text_of(s, "title"));
        verb = "--sessions";
        button = _("Show session");
      } else if (k == 1 && (unseen >= 5 || sum >= 300) && now - at >= QUIET &&
                 now - at < 14 * DAY) {
        mark = g_strdup(text_of(repo, "head"));
        gap = DAY;
        // Translators: %s is a project.
        title = g_strdup_printf(_("Much has changed in %s"), p->name);
        g_autofree char *what = g_strdup_printf(
            ngettext("%u agent commit you have not confirmed yet.",
                     "%u agent commits you have not confirmed yet.", unseen),
            unseen);
        body = b && json_object_get_boolean_member(o, "stale")
                   ? g_strconcat(what, " ", _("The briefing is outdated."), NULL)
                   : g_strdup(what);
      } else if (k == 2 && b) {
        gint64 made = json_object_get_int_member(b, "at");
        if (now - made < DAY) {
          mark = g_strdup_printf("%" G_GINT64_FORMAT, made);
          title = g_strdup_printf(_("New briefing for %s"), p->name);
          body = g_strdup(text_of(b, "next"));
        }
      } else if (k == 3 && p->note && *p->note && now - p->updated >= 7 * DAY) {
        JsonArray *cs = json_object_get_array_member(repo, "commits");
        guint since = 0;
        for (guint j = 0; j < json_array_get_length(cs); j++)
          since += json_object_get_int_member(
                       json_array_get_object_element(cs, j), "at") > p->updated;
        if (since >= 5 || talked > p->updated + 7 * DAY) {
          g_autofree char *age = ago(p->updated);
          mark = g_strdup_printf("%" G_GINT64_FORMAT, now / DAY);
          gap = 14 * DAY;
          title = g_strdup_printf(_("Is your note on %s still right?"), p->name);
          body = g_strdup_printf(_("“%s” · written %s, much has happened since."),
                                 p->note, age);
          verb = "--edit";
          button = _("Edit note");
        }
      }
      if (!mark || !untold(p->path, kinds[k].kind, mark, gap))
        continue;
      // Not stored would mean telling it every time: then rather not at all.
      if (!told(p->path, kinds[k].kind, mark) || first)
        continue;
      g_variant_builder_add(&list, "(sssss)", title, body, verb, p->path, button);
      n++;
      break;
    }
  }
  if (first)
    set_setting("notices_since", "1");
  g_autoptr(GVariant) all_due = g_variant_ref_sink(g_variant_builder_end(&list));
  g_autofree char *text = g_variant_print(all_due, TRUE);
  g_print("%s\n", text);
  return 0;
}
