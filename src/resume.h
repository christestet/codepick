static GtkWidget *resume_file, *resume_btn, *agent_btn, *brief_btn;
static char *resume_script, *resume_path;
static int resume_line;
static guint pending;
static GSubprocess *reader;
static void received(GObject *source, GAsyncResult *result, gpointer data) {
  g_autofree char *out = NULL;
  gboolean ok = g_subprocess_communicate_utf8_finish(G_SUBPROCESS(source),
                                                     result, &out, NULL, NULL);
  if (source != (GObject *)reader)
    return;
  g_clear_object(&reader);
  if (!ok || !out)
    return;
  g_autoptr(JsonParser) json = json_parser_new();
  if (!json_parser_load_from_data(json, out, -1, NULL))
    return;
  JsonObject *o = json_node_get_object(json_parser_get_root(json));
  const char *path = json_object_get_string_member(o, "file");
  const char *title = json_object_get_string_member(o, "title");
  if (*path && g_path_is_absolute(path) &&
      g_file_test(path, G_FILE_TEST_IS_REGULAR)) {
    resume_path = g_strdup(path);
    resume_line = json_object_get_int_member(o, "line");
    gtk_widget_set_sensitive(resume_btn, TRUE);
    gtk_label_set_text(GTK_LABEL(resume_file), title);
    gtk_widget_show(resume_file);
  }
}
static gboolean retrieve(gpointer data) {
  pending = 0;
  int i = selected();
  if (i < 0 || (guint)i >= hits->len)
    return G_SOURCE_REMOVE;
  Project *p = hits->pdata[i];
  ask_context(p);
  reader = g_subprocess_new(
      G_SUBPROCESS_FLAGS_STDOUT_PIPE | G_SUBPROCESS_FLAGS_STDERR_SILENCE, NULL,
      "/usr/bin/python3", "-I", resume_script, p->path, default_cmd(p), NULL);
  if (reader)
    g_subprocess_communicate_utf8_async(reader, NULL, NULL, received, NULL);
  return G_SOURCE_REMOVE;
}
static void selection(GtkListBox *box, GtkListBoxRow *row, gpointer data) {
  if (pending) {
    g_source_remove(pending);
    pending = 0;
  }
  if (reader) {
    g_subprocess_force_exit(reader);
    g_clear_object(&reader);
  }
  drop_context();
  g_clear_pointer(&resume_path, g_free);
  resume_line = 0;
  gtk_widget_set_sensitive(resume_btn, FALSE);
  int i = row ? gtk_list_box_row_get_index(row) : -1;
  gtk_label_set_text(GTK_LABEL(story_title), "");
  gtk_label_set_text(GTK_LABEL(story_facts), "");
  gtk_label_set_text(GTK_LABEL(story_text), "");
  gtk_label_set_text(GTK_LABEL(resume_file), "");
  if (i < 0 || (guint)i >= hits->len)
    return;
  Project *p = hits->pdata[i];
  gtk_label_set_text(GTK_LABEL(story_title),
                     p->note && *p->note           ? p->note
                     : p->headline && *p->headline ? p->headline
                                                   : p->name);
  if (p->opened) {
    g_autoptr(GDateTime) d =
        g_date_time_new_from_unix_local(p->opened / G_USEC_PER_SEC);
    if (d) {
      g_autofree char *date =
          g_date_time_format(d, "In Codepick geöffnet am %d.%m. um %H:%M");
      gtk_label_set_text(GTK_LABEL(story_facts), date);
    }
  } else
    gtk_label_set_text(GTK_LABEL(story_facts), p->path);
  pending = g_timeout_add(150, retrieve, NULL);
}
