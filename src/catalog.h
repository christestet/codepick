// Private per-user metadata. The VS Code history and shared pins stay read-only
// here.
#include <sqlite3.h>
#include <sys/stat.h>
static sqlite3 *db;
static const char *states[] = {N_("No status"), N_("In progress"), N_("Paused"),
                               N_("Blocked"), N_("Done")};
typedef struct {
  const char *cmd, *name;
} Ide;
static const Ide choices[] = {{"code", "VS Code"},
                              {"codium", "VSCodium"},
                              {"code-insiders", "VS Code Insiders"},
                              {"code-oss", "Code OSS"},
                              {"cursor", "Cursor"},
                              {"windsurf", "Windsurf"},
                              {"zed", "Zed"},
                              {"zeditor", "Zed"},
                              {"idea", "IntelliJ IDEA"},
                              {"pycharm", "PyCharm"},
                              {"webstorm", "WebStorm"},
                              {"goland", "GoLand"},
                              {"clion", "CLion"},
                              {"rustrover", "RustRover"},
                              {"phpstorm", "PhpStorm"},
                              {"rider", "Rider"},
                              {"subl", "Sublime Text"},
                              {"kate", "Kate"},
                              {"nvim", "Neovim"},
                              {"vim", "Vim"},
                              {"emacs", "Emacs"},
                              {"hx", "Helix"},
                              {"micro", "micro"},
                              {"nano", "nano"},
                              {"kiro", "Kiro"},
                              {"antigravity", "Antigravity"},
                              {"studio", "Android Studio"}};
static gboolean installed[G_N_ELEMENTS(choices)];
static char *ides_off, *ide_default;
// Off lists name what the user switched off, so new tools are on by themselves.
static gboolean has_id(const char *ids, const char *id) {
  g_auto(GStrv) parts = g_strsplit(ids ? ids : "", ",", -1);
  return g_strv_contains((const char *const *)parts, id);
}
static void load_choices(void) {
  g_free(ides_off);
  g_free(ide_default);
  ides_off = setting("ides_off");
  ide_default = setting("ide");
  g_autofree char *without = setting("agents_off");
  g_setenv("CODEPICK_WITHOUT", without, TRUE);
  for (guint i = 0; i < G_N_ELEMENTS(choices); i++) {
    g_autofree char *exe = g_find_program_in_path(choices[i].cmd);
    installed[i] = exe != NULL;
  }
}
static gboolean allowed(const char *cmd) {
  return g_str_has_prefix(cmd, "agent:") ? tool_name("agents", cmd + 6) != NULL
                                         : !has_id(ides_off, cmd);
}
static gboolean in_terminal(const char *name) {
  return !strcmp(name, "nvim") || !strcmp(name, "vim") || !strcmp(name, "hx") ||
         !strcmp(name, "micro") || !strcmp(name, "nano");
}
static const char *ide_name(const char *cmd) {
  if (g_str_has_prefix(cmd, "agent:")) {
    const char *agent = tool_name("agents", cmd + 6);
    return agent ? agent : cmd + 6;
  }
  for (guint i = 0; i < G_N_ELEMENTS(choices); i++)
    if (!strcmp(choices[i].cmd, cmd))
      return choices[i].name;
  const char *base = strrchr(cmd, '/');
  return base ? base + 1 : cmd;
}
// The editor for a single file: never an agent.
static const char *editor_cmd(Project *p) {
  if (*ide_default && !g_str_has_prefix(ide_default, "agent:") &&
      allowed(ide_default))
    return ide_default;
  const char *first = NULL;
  for (guint i = 0; i < G_N_ELEMENTS(choices); i++) {
    if (!installed[i] || !allowed(choices[i].cmd))
      continue;
    if (!strcmp(p->editor, choices[i].cmd))
      return p->editor;
    if (!first)
      first = choices[i].cmd;
  }
  return first ? first : "code";
}
// The project's own choice, then the general one, then the editor it came from.
static const char *default_cmd(Project *p) {
  if (p->ide && *p->ide && allowed(p->ide))
    return p->ide;
  if (*ide_default && allowed(ide_default))
    return ide_default;
  return editor_cmd(p);
}
static gboolean database(void) {
  if (db)
    return TRUE;
  g_autofree char *folder =
      g_build_filename(g_get_user_data_dir(), "codepick", NULL);
  g_autofree char *path = g_build_filename(folder, "projects.sqlite3", NULL);
  if (g_mkdir_with_parents(folder, 0700))
    return FALSE;
  mode_t mask = umask(0077);
  int rc = sqlite3_open_v2(
      path, &db,
      SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE | SQLITE_OPEN_NOFOLLOW, NULL);
  umask(mask);
  if (rc == SQLITE_OK) {
    sqlite3_busy_timeout(db, 500);
    sqlite3_db_config(db, SQLITE_DBCONFIG_TRUSTED_SCHEMA, 0, NULL);
    rc = sqlite3_exec(
        db,
        "CREATE TABLE IF NOT EXISTS projects(path TEXT PRIMARY KEY, ide TEXT "
        "NOT NULL DEFAULT '', note TEXT NOT NULL DEFAULT '', state INTEGER NOT "
        "NULL DEFAULT 0, updated INTEGER NOT NULL DEFAULT 0, opened INTEGER "
        "NOT NULL DEFAULT 0);"
        "CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT "
        "NOT NULL);"
        "CREATE TABLE IF NOT EXISTS facts(path TEXT PRIMARY KEY, seen TEXT NOT "
        "NULL DEFAULT '', tried INTEGER NOT NULL DEFAULT 0, level TEXT NOT "
        "NULL DEFAULT '', label TEXT NOT NULL DEFAULT '', headline TEXT NOT "
        "NULL DEFAULT '');"
        "CREATE TABLE IF NOT EXISTS notices(path TEXT NOT NULL, kind TEXT NOT "
        "NULL, mark TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(path,kind));"
        "CREATE TABLE IF NOT EXISTS found(path TEXT PRIMARY KEY, at INTEGER NOT "
        "NULL);"
        "CREATE TABLE IF NOT EXISTS hidden(path TEXT PRIMARY KEY)",
        NULL, NULL, NULL);
  }
  if (rc == SQLITE_OK)
    return TRUE;
  sqlite3_close(db);
  db = NULL;
  return FALSE;
}
static gboolean store_details(const char *path, const char *ide,
                              const char *note, int state, gboolean launched) {
  if (!database())
    return FALSE;
  const char *sql =
      launched ? "INSERT INTO projects(path,opened) VALUES(?1,?2) ON "
                 "CONFLICT(path) DO UPDATE SET opened=excluded.opened"
               : "INSERT INTO projects(path,ide,note,state,updated) "
                 "VALUES(?1,?2,?3,?4,?5) ON CONFLICT(path) DO UPDATE SET "
                 "ide=excluded.ide,note=excluded.note,state=excluded.state,"
                 "updated=CASE WHEN note!=excluded.note OR "
                 "state!=excluded.state THEN excluded.updated ELSE updated END";
  sqlite3_stmt *st = NULL;
  if (sqlite3_prepare_v2(db, sql, -1, &st, NULL) != SQLITE_OK)
    return FALSE;
  sqlite3_bind_text(st, 1, path, -1, SQLITE_TRANSIENT);
  if (launched)
    sqlite3_bind_int64(st, 2, g_get_real_time());
  else {
    sqlite3_bind_text(st, 2, ide, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(st, 3, note, -1, SQLITE_TRANSIENT);
    sqlite3_bind_int(st, 4, state);
    sqlite3_bind_int64(st, 5, g_get_real_time() / G_USEC_PER_SEC);
  }
  int rc = sqlite3_step(st);
  sqlite3_finalize(st);
  return rc == SQLITE_DONE;
}
static Project *append(const char *path) {
  if (!g_file_test(path, G_FILE_TEST_EXISTS))
    return NULL;
  Project *p = g_new0(Project, 1);
  p->path = p->own_path = g_strdup(path);
  p->name = p->own_name = g_path_get_basename(path);
  p->title = fold(p->name);
  p->editor = "code";
  p->kind = g_str_has_suffix(path, ".code-workspace") ? "workspace" : "folder";
  p->order = all->len;
  g_ptr_array_add(all, p);
  return p;
}
// Adds what the search found, below everything known, and takes out what the
// user has hidden.
static void discovered(void) {
  g_autoptr(GHashTable) known =
      g_hash_table_new_full(g_str_hash, g_str_equal, free, NULL);
  for (guint i = 0; i < all->len; i++) {
    // The same folder may be known under a link.
    char *real = realpath(((Project *)all->pdata[i])->path, NULL);
    if (real)
      g_hash_table_add(known, real);
  }
  sqlite3_stmt *st = NULL;
  if (sqlite3_prepare_v2(db, "SELECT path FROM found ORDER BY at DESC,path", -1,
                         &st, NULL) == SQLITE_OK)
    while (sqlite3_step(st) == SQLITE_ROW) {
      const char *path = (const char *)sqlite3_column_text(st, 0);
      Project *p = path && !g_hash_table_contains(known, path) ? append(path) : NULL;
      if (p)
        p->found = TRUE;
    }
  sqlite3_finalize(st);
  st = NULL;
  if (sqlite3_prepare_v2(db, "SELECT path FROM hidden", -1, &st, NULL) ==
      SQLITE_OK)
    while (sqlite3_step(st) == SQLITE_ROW) {
      Project *p = find_project((const char *)sqlite3_column_text(st, 0));
      if (p && !p->pin)
        g_ptr_array_remove(all, p);
    }
  sqlite3_finalize(st);
}
static gboolean metadata(void) {
  if (!database())
    return FALSE;
  g_autoptr(GHashTable) by_path = g_hash_table_new(g_str_hash, g_str_equal);
  for (guint i = 0; i < all->len; i++) {
    Project *p = all->pdata[i];
    g_hash_table_insert(by_path, (gpointer)p->path, p);
  }
  sqlite3_stmt *st = NULL;
  if (sqlite3_prepare_v2(db,
                         "SELECT path,ide,note,state,updated,opened FROM "
                         "projects ORDER BY opened DESC,updated DESC",
                         -1, &st, NULL) != SQLITE_OK)
    return FALSE;
  int rc;
  while ((rc = sqlite3_step(st)) == SQLITE_ROW) {
    const char *path = (const char *)sqlite3_column_text(st, 0);
    if (!path || !g_path_is_absolute(path) || !g_utf8_validate(path, -1, NULL))
      continue;
    Project *p = g_hash_table_lookup(by_path, path);
    if (!p && !(p = append(path)))
      continue;
    p->ide = g_strdup((const char *)sqlite3_column_text(st, 1));
    p->note = g_strdup((const char *)sqlite3_column_text(st, 2));
    int s = sqlite3_column_int(st, 3);
    p->state = s > 0 && s < (int)G_N_ELEMENTS(states) ? s : 0;
    p->updated = sqlite3_column_int64(st, 4);
    p->opened = sqlite3_column_int64(st, 5);
  }
  sqlite3_finalize(st);
  if (rc != SQLITE_DONE)
    return FALSE;
  discovered();
  // The last known state is on screen at once; the overview then refreshes it.
  st = NULL;
  if (sqlite3_prepare_v2(
          db, "SELECT path,seen,tried,level,label,headline FROM facts", -1, &st,
          NULL) != SQLITE_OK)
    return FALSE;
  while ((rc = sqlite3_step(st)) == SQLITE_ROW) {
    Project *p = find_project((const char *)sqlite3_column_text(st, 0));
    if (!p)
      continue;
    p->seen = g_strdup((const char *)sqlite3_column_text(st, 1));
    p->tried = sqlite3_column_int64(st, 2);
    p->level = g_strdup((const char *)sqlite3_column_text(st, 3));
    p->label = g_strdup((const char *)sqlite3_column_text(st, 4));
    p->headline = g_strdup((const char *)sqlite3_column_text(st, 5));
  }
  sqlite3_finalize(st);
  return rc == SQLITE_DONE;
}
static gboolean launch_project(Project *p, gboolean fresh, const char *file,
                               int line, GError **err) {
  const char *cmd = default_cmd(p);
  if (g_str_has_prefix(cmd, "agent:")) {
    if (!file)
      return launch_terminal(p->path, cmd + 6, "", err);
    cmd = editor_cmd(p); // A single file still opens in the editor.
  }
  g_autofree char *dir = g_file_test(p->path, G_FILE_TEST_IS_DIR)
                             ? g_strdup(p->path)
                             : g_path_get_dirname(p->path);
  g_autofree char *binary = g_find_program_in_path(cmd);
  if (!binary || !g_path_is_absolute(binary)) {
    g_autofree char *what = g_strdup_printf(_("%s is missing"), ide_name(cmd));
    g_autofree char *hint = with_keys(what, 'e');
    g_set_error_literal(err, G_IO_ERROR, G_IO_ERROR_NOT_FOUND, hint);
    return FALSE;
  }
  char *args[7] = {NULL};
  int n = 0;
  const char *name = strrchr(cmd, '/');
  name = name ? name + 1 : cmd;
  args[n++] = binary;
  for (guint i = 0; i < 6; i++)
    if (!strcmp(name, choices[i].cmd))
      args[n++] = fresh ? "--new-window" : "--reuse-window";
  if (fresh && (!strcmp(name, "zed") || !strcmp(name, "zeditor") ||
                !strcmp(name, "subl")))
    args[n++] = "-n";
  g_autofree char *where = NULL;
  if (file && line > 0 && in_terminal(name) && strcmp(name, "hx")) {
    where = g_strdup_printf("+%d", line);
    args[n++] = where;
  } else if (file && line > 0) {
    gboolean vscode = FALSE;
    for (guint j = 0; j < 6; j++)
      if (!strcmp(name, choices[j].cmd))
        vscode = TRUE;
    if (vscode) {
      args[n++] = "--goto";
      where = g_strdup_printf("%s:%d", file, line);
      file = where;
    } else if (!strcmp(name, "zed") || !strcmp(name, "zeditor") ||
               !strcmp(name, "subl") || !strcmp(name, "hx")) {
      where = g_strdup_printf("%s:%d", file, line);
      file = where;
    }
  }
  args[n++] = (char *)(file ? file : p->path);
  if (!(in_terminal(name)
            ? launch_program(p->path, args, err)
            : g_spawn_async(dir, args, NULL, G_SPAWN_SEARCH_PATH, NULL, NULL,
                            NULL, err)))
    return FALSE;
  if (!store_details(p->path, NULL, NULL, 0, TRUE))
    g_warning("Could not save last launch");
  return TRUE;
}
