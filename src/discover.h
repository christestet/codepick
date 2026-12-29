// Projects nobody had to add: below the chosen folders and from agent sessions.
// The core searches; the result is kept, so the next start shows it at once.
static GSubprocess *searcher;
static void reload(void);

static GSubprocess *spawn_search(void) {
  g_autofree char *sessions = setting("from_sessions");
  return g_subprocess_new(
      G_SUBPROCESS_FLAGS_STDIN_PIPE | G_SUBPROCESS_FLAGS_STDOUT_PIPE |
          G_SUBPROCESS_FLAGS_STDERR_SILENCE,
      NULL, core, "discover", strcmp(sessions, "0") ? "--sessions" : NULL, NULL);
}
// TRUE if projects appeared or vanished. A failed search changes nothing.
static gboolean store_found(const char *out) {
  g_autoptr(JsonParser) json = json_parser_new();
  if (!out || !json_parser_load_from_data(json, out, -1, NULL) ||
      !root_of(json) || !database())
    return FALSE;
  JsonArray *a = json_object_get_array_member(root_of(json), "projects");
  g_autoptr(GHashTable) old =
      g_hash_table_new_full(g_str_hash, g_str_equal, g_free, NULL);
  sqlite3_stmt *st = NULL;
  if (sqlite3_prepare_v2(db, "SELECT path FROM found", -1, &st, NULL) == SQLITE_OK)
    while (sqlite3_step(st) == SQLITE_ROW)
      g_hash_table_add(old, g_strdup((const char *)sqlite3_column_text(st, 0)));
  sqlite3_finalize(st);
  guint n = json_array_get_length(a);
  gboolean changed = n != g_hash_table_size(old);
  if (sqlite3_exec(db, "BEGIN IMMEDIATE; DELETE FROM found", NULL, NULL, NULL) !=
      SQLITE_OK) {
    sqlite3_exec(db, "ROLLBACK", NULL, NULL, NULL);
    return FALSE;
  }
  gboolean ok = TRUE;
  for (guint i = 0; i < n; i++) {
    JsonObject *o = json_array_get_object_element(a, i);
    const char *path = text_of(o, "path");
    changed |= !g_hash_table_contains(old, path);
    g_autofree char *at = g_strdup_printf("%" G_GINT64_FORMAT,
                                          json_object_get_int_member(o, "at"));
    ok &= sql("INSERT OR REPLACE INTO found(path,at) VALUES(?1,?2)", path, at, 0);
  }
  sqlite3_exec(db, ok ? "COMMIT" : "ROLLBACK", NULL, NULL, NULL);
  return ok && changed;
}
// For runs without a window.
static gboolean search_projects(void) {
  g_autofree char *roots = setting("roots"), *out = NULL;
  g_autoptr(GSubprocess) run = spawn_search();
  return run &&
         g_subprocess_communicate_utf8(run, roots, NULL, &out, NULL, NULL) &&
         store_found(out);
}
static void search_done(GObject *source, GAsyncResult *result, gpointer done) {
  g_autofree char *out = NULL;
  gboolean ok = g_subprocess_communicate_utf8_finish(G_SUBPROCESS(source),
                                                     result, &out, NULL, NULL);
  if (source != (GObject *)searcher)
    return; // a newer search is on its way
  g_clear_object(&searcher);
  gboolean changed = ok && store_found(out);
  if (done)
    ((void (*)(void))done)();
  // Dialogs and menus hold on to their project; they load again when closed.
  else if (changed && !gtk_grab_get_current())
    reload();
}
static void start_search(void (*done)(void)) {
  if (searcher) {
    g_subprocess_force_exit(searcher);
    g_clear_object(&searcher);
  }
  g_autofree char *roots = setting("roots");
  searcher = spawn_search();
  if (searcher)
    g_subprocess_communicate_utf8_async(searcher, roots, NULL, search_done,
                                        (gpointer)done);
}
