// Keyboard shortcuts: one table for dispatch, key caps, menus and settings.
enum { IN_PALETTE = 1, IN_BRIEFING = 2 };
enum { SUMMARIZE = 'z', CONFIRM = 'u', DIGIT = '1' };
typedef struct {
  int act;
  const char *id, *name, *first, *second;
  int where;
} Shortcut;
static const Shortcut keymap[] = {
    {'n', "new-window", N_("Open in new window"), "<Shift>Return", "", 1},
    {DIGIT, "number", N_("Open result 1 to 9"), "<Primary>1", "<Alt>1", 1},
    {'r', "file", N_("Continue in file"), "<Primary>r", "", 1},
    {'e', "open-with", N_("Open with …"), "<Primary>e", "", 1},
    {'a', "agent", N_("Start coding agent"), "<Alt>Return", "<Primary>Return", 1},
    {'w', "continue", N_("Continue last session"), "<Shift><Alt>Return",
     "<Primary><Shift>Return", 3},
    {'g', "choose-agent", N_("Choose agent, session or terminal …"),
     "<Primary>g", "", 1},
    {'b', "briefing", N_("Briefing"), "<Primary>b", "", 1},
    {'s', "sessions", N_("Agent sessions"), "<Primary>s", "", 3},
    {'m', "note", N_("Edit note and status"), "<Primary>m", "", 1},
    {'p', "pin", N_("Pin or unpin"), "<Primary>p", "", 1},
    {'d', "add", N_("Add project"), "<Primary>d", "", 1},
    {'t', "terminal", N_("Open terminal"), "<Primary>t", "", 1},
    {'o', "files", N_("Show in file manager"), "<Primary>o", "", 1},
    {'c', "copy", N_("Copy path"), "<Primary>c", "", 1},
    {'x', "hide", N_("Hide from the list"), "", "", 1},
    {'l', "search", N_("Go to search"), "<Primary>l", "", 1},
    {'k', "actions", N_("Actions"), "<Primary>k", "", 1},
    {',', "settings", N_("Settings"), "<Primary>comma", "", 1},
    {SUMMARIZE, "summarize", N_("Briefing: summarize"), "<Primary>r", "", 2},
    {CONFIRM, "understood", N_("Briefing: mark as understood"), "<Primary>u", "",
     2}};
typedef struct {
  guint key;
  GdkModifierType mods;
} Binding;
static Binding bound[G_N_ELEMENTS(keymap)][2];

static char *key_setting(guint i) {
  g_autofree char *name = g_strconcat("key.", keymap[i].id, NULL);
  return setting(name);
}
static Binding binding_of(const char *accel) {
  Binding b = {0, 0};
  if (accel && *accel)
    gtk_accelerator_parse(accel, &b.key, &b.mods);
  return b;
}
static void load_keys(void) {
  for (guint i = 0; i < G_N_ELEMENTS(keymap); i++) {
    // Empty: the defaults. "-": switched off. Else the user's own choice.
    g_autofree char *own = key_setting(i);
    bound[i][0] = binding_of(!*own ? keymap[i].first : *own == '-' ? "" : own);
    bound[i][1] = binding_of(*own ? "" : keymap[i].second);
  }
}
static Binding pressed(const GdkEventKey *ev) {
  guint k = gdk_keyval_to_lower(ev->keyval);
  if (k == GDK_KEY_KP_Enter || k == GDK_KEY_ISO_Enter)
    k = GDK_KEY_Return;
  if (k >= GDK_KEY_KP_0 && k <= GDK_KEY_KP_9)
    k = '0' + (k - GDK_KEY_KP_0);
  if (k == GDK_KEY_ISO_Left_Tab)
    k = GDK_KEY_Tab;
  Binding b = {k, ev->state & (GDK_SHIFT_MASK | GDK_CONTROL_MASK | GDK_MOD1_MASK)};
  if (ev->state & (GDK_MOD4_MASK | GDK_SUPER_MASK))
    b.mods |= GDK_SUPER_MASK;
  return b;
}
static gboolean same_binding(int act, Binding a, Binding b) {
  if (act == DIGIT && a.key >= '1' && a.key <= '9')
    a.key = '1';
  return a.key && a.key == b.key && a.mods == b.mods;
}
// The action of a key press, 0 for none; '1' to '9' for the numbered results.
static int action_of(const GdkEventKey *ev, int where) {
  Binding b = pressed(ev);
  for (guint i = 0; i < G_N_ELEMENTS(keymap); i++)
    for (int j = 0; keymap[i].where & where && j < 2; j++)
      if (same_binding(keymap[i].act, b, bound[i][j]))
        return keymap[i].act == DIGIT ? (int)b.key : keymap[i].act;
  return 0;
}
static Binding binding_for(int act) {
  for (guint i = 0; i < G_N_ELEMENTS(keymap); i++)
    if (keymap[i].act == act)
      return bound[i][0];
  return (Binding){0, 0};
}
static char *keys_label(int act) {
  Binding b = binding_for(act);
  return b.key ? gtk_accelerator_get_label(b.key, b.mods) : g_strdup("");
}
// Tooltip or message text followed by its shortcut, if there is one.
static char *with_keys(const char *text, int act) {
  g_autofree char *keys = keys_label(act);
  return *keys ? g_strconcat(text, " · ", keys, NULL) : g_strdup(text);
}
static void add_cap(GtkWidget *box, const char *text) {
  gtk_box_pack_start(GTK_BOX(box), keycap(text), FALSE, FALSE, 0);
}
static void show_caps(GtkWidget *box, int act, int digit) {
  gtk_container_foreach(GTK_CONTAINER(box), destroy_row, NULL);
  Binding b = act ? binding_for(act) : (Binding){GDK_KEY_Return, 0};
  if (b.mods & GDK_CONTROL_MASK)
    add_cap(box, _("Ctrl"));
  if (b.mods & GDK_MOD1_MASK)
    add_cap(box, _("Alt"));
  if (b.mods & GDK_SUPER_MASK)
    add_cap(box, "Super");
  if (b.mods & GDK_SHIFT_MASK)
    add_cap(box, "⇧");
  if (b.key) {
    g_autofree char *name = b.key == GDK_KEY_Return
                                ? g_strdup("↵")
                                : gtk_accelerator_get_label(
                                      digit ? (guint)digit : b.key, 0);
    add_cap(box, name);
  }
  gtk_widget_show_all(box);
}
static GPtrArray *cap_boxes;
static GtkWidget *caps(int act, int digit) {
  GtkWidget *box = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 4);
  gtk_widget_set_valign(box, GTK_ALIGN_CENTER);
  g_object_set_data(G_OBJECT(box), "act", GINT_TO_POINTER(act));
  show_caps(box, act, digit);
  return box;
}
