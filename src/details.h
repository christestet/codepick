static void custom_visible(GtkComboBox *combo, gpointer widget) {
  gtk_widget_set_visible(
      widget, g_strcmp0(gtk_combo_box_get_active_id(combo), "other") == 0);
}
// Loads again without disturbing what is typed or chosen.
static void reload(void) {
  int i = selected();
  g_autofree char *path = g_strdup(
      i >= 0 && (guint)i < hits->len ? ((Project *)hits->pdata[i])->path : "");
  gtk_container_foreach(GTK_CONTAINER(list), destroy_row, NULL);
  if (!load()) {
    gtk_main_quit();
    return;
  }
  render();
  start_overview();
  for (guint j = 0; j < hits->len; j++)
    if (!strcmp(((Project *)hits->pdata[j])->path, path))
      i = j;
  select_at(CLAMP(i, 0, MAX(0, (int)hits->len - 1)));
}
static void refresh(const char *path) {
  gtk_container_foreach(GTK_CONTAINER(list), destroy_row, NULL);
  if (!load()) {
    gtk_main_quit();
    return;
  }
  if (*gtk_entry_get_text(GTK_ENTRY(entry)))
    gtk_entry_set_text(GTK_ENTRY(entry), "");
  else
    render();
  start_overview();
  for (guint j = 0; j < hits->len; j++)
    if (!strcmp(((Project *)hits->pdata[j])->path, path)) {
      select_at(j);
      break;
    }
  gtk_widget_grab_focus(entry);
}
static GtkWidget *field(GtkWidget *box, const char *caption,
                        GtkWidget *widget) {
  pack(box, label(caption, "caption"), FALSE);
  pack(box, widget, FALSE);
  return widget;
}
static void details(Project *p, gboolean ide_focus) {
  g_autofree char *path = g_strdup(p->path);
  GtkWidget *dialog = gtk_dialog_new_with_buttons(
      _("Edit project"), GTK_WINDOW(window),
      GTK_DIALOG_MODAL | GTK_DIALOG_DESTROY_WITH_PARENT, _("_Cancel"),
      GTK_RESPONSE_CANCEL, _("_Save"), GTK_RESPONSE_OK, NULL);
  gtk_dialog_set_default_response(GTK_DIALOG(dialog), GTK_RESPONSE_OK);
  gtk_window_set_default_size(GTK_WINDOW(dialog), 500, -1);
  gtk_window_set_resizable(GTK_WINDOW(dialog), FALSE);
  style(dialog, "editor");
  GtkWidget *body = gtk_dialog_get_content_area(GTK_DIALOG(dialog));
  gtk_container_set_border_width(GTK_CONTAINER(body), 18);
  gtk_box_set_spacing(GTK_BOX(body), 6);
  pack(body, label(p->name, "project"), FALSE);
  g_autofree char *shown = short_path(path);
  pack(body, label(shown, "detail"), FALSE);
  GtkWidget *note = field(body, _("Your note (optional)"), gtk_entry_new());
  gtk_entry_set_max_length(GTK_ENTRY(note), 350);
  gtk_entry_set_activates_default(GTK_ENTRY(note), TRUE);
  gtk_entry_set_placeholder_text(
      GTK_ENTRY(note), _("Only what Git and sessions do not show …"));
  gtk_entry_set_text(GTK_ENTRY(note), p->note ? p->note : "");
  gtk_editable_set_position(GTK_EDITABLE(note), -1);
  GtkWidget *status = field(body, _("Your status (optional)"), gtk_combo_box_text_new());
  for (guint i = 0; i < G_N_ELEMENTS(states); i++)
    gtk_combo_box_text_append_text(GTK_COMBO_BOX_TEXT(status), _(states[i]));
  gtk_combo_box_set_active(GTK_COMBO_BOX(status), p->state);
  GtkWidget *ide =
      field(body, _("Enter opens the project in"), gtk_combo_box_text_new());
  gtk_combo_box_text_append(GTK_COMBO_BOX_TEXT(ide), "auto", _("Automatic"));
  for (guint i = 0; i < G_N_ELEMENTS(choices); i++) {
    if (installed[i] &&
        (allowed(choices[i].cmd) || !g_strcmp0(p->ide, choices[i].cmd)))
      gtk_combo_box_text_append(GTK_COMBO_BOX_TEXT(ide), choices[i].cmd,
                                choices[i].name);
  }
  JsonArray *found = tool_list("agents");
  for (guint i = 0; found && i < json_array_get_length(found); i++) {
    JsonObject *o = json_array_get_object_element(found, i);
    g_autofree char *id = g_strconcat("agent:", text_of(o, "id"), NULL);
    g_autofree char *name =
        g_strdup_printf(_("%s in a terminal"), text_of(o, "name"));
    gtk_combo_box_text_append(GTK_COMBO_BOX_TEXT(ide), id, name);
  }
  // An agent that is switched off stays the choice of this project.
  if (p->ide && g_str_has_prefix(p->ide, "agent:") && !allowed(p->ide))
    gtk_combo_box_text_append(GTK_COMBO_BOX_TEXT(ide), p->ide, p->ide + 6);
  gtk_combo_box_text_append(GTK_COMBO_BOX_TEXT(ide), "other",
                            _("Custom command …"));
  const char *pref = p->ide && *p->ide ? p->ide : "auto";
  if (!gtk_combo_box_set_active_id(GTK_COMBO_BOX(ide), pref))
    gtk_combo_box_set_active_id(GTK_COMBO_BOX(ide), "other");
  GtkWidget *custom = gtk_entry_new();
  gtk_entry_set_placeholder_text(
      GTK_ENTRY(custom), _("Program name or absolute path without arguments"));
  gtk_entry_set_activates_default(GTK_ENTRY(custom), TRUE);
  if (!strcmp(gtk_combo_box_get_active_id(GTK_COMBO_BOX(ide)), "other"))
    gtk_entry_set_text(GTK_ENTRY(custom), pref);
  pack(body, custom, FALSE);
  GtkWidget *message = label("", "detail");
  pack(body, message, FALSE);
  g_signal_connect(ide, "changed", G_CALLBACK(custom_visible), custom);
  recommend(dialog, GTK_RESPONSE_OK);
  gtk_widget_show_all(dialog);
  custom_visible(GTK_COMBO_BOX(ide), custom);
  gtk_widget_grab_focus(ide_focus ? ide : note);
  if (!ide_focus)
    gtk_editable_select_region(GTK_EDITABLE(note), -1, -1);
  gboolean saved = FALSE;
  while (gtk_dialog_run(GTK_DIALOG(dialog)) == GTK_RESPONSE_OK) {
    const char *cmd = gtk_combo_box_get_active_id(GTK_COMBO_BOX(ide));
    if (!strcmp(cmd, "auto"))
      cmd = "";
    else if (!strcmp(cmd, "other")) {
      cmd = gtk_entry_get_text(GTK_ENTRY(custom));
      g_autofree char *target = g_find_program_in_path(cmd);
      if (!*cmd || !target || (!g_path_is_absolute(cmd) && strchr(cmd, '/')) ||
          !g_file_test(target, G_FILE_TEST_IS_REGULAR)) {
        gtk_label_set_text(
            GTK_LABEL(message),
            _("Choose an executable file without arguments."));
        continue;
      }
    }
    saved =
        store_details(path, cmd, gtk_entry_get_text(GTK_ENTRY(note)),
                      gtk_combo_box_get_active(GTK_COMBO_BOX(status)), FALSE);
    if (saved)
      break;
    gtk_label_set_text(GTK_LABEL(message),
                       _("Saving failed. Check the data folder."));
  }
  gtk_widget_destroy(dialog);
  if (saved) {
    sql("DELETE FROM hidden WHERE path=?1", path, "", 0);
    refresh(path);
    gtk_label_set_text(GTK_LABEL(footer), _("Saved"));
  }
}
static void add_folder(GtkWidget *button, gpointer unused) {
  GtkWidget *chooser = gtk_file_chooser_dialog_new(
      _("Add project"), GTK_WINDOW(window),
      GTK_FILE_CHOOSER_ACTION_SELECT_FOLDER, _("_Cancel"), GTK_RESPONSE_CANCEL,
      _("_Add"), GTK_RESPONSE_ACCEPT, NULL);
  g_autofree char *path = NULL;
  if (gtk_dialog_run(GTK_DIALOG(chooser)) == GTK_RESPONSE_ACCEPT)
    path = gtk_file_chooser_get_filename(GTK_FILE_CHOOSER(chooser));
  gtk_widget_destroy(chooser);
  if (!path)
    return;
  for (guint i = 0; i < all->len; i++) {
    Project *p = all->pdata[i];
    if (!strcmp(path, p->path)) {
      details(p, TRUE);
      return;
    }
  }
  g_autofree char *name = g_path_get_basename(path);
  Project temp = {.name = name, .path = path, .editor = "code"};
  details(&temp, TRUE);
}
