#include "i18n.h"
#include "pixels.h"
#include <gio/gio.h>
#include <libdbusmenu-glib/menuitem.h>
#include <libdbusmenu-glib/server.h>
#include <stdlib.h>
#include <string.h>
static GMainLoop *loop;
static char *launcher;
static const char xml[] =
    "<node><interface name='org.kde.StatusNotifierItem'>"
    "<property name='Category' type='s' access='read'/>"
    "<property name='Id' type='s' access='read'/>"
    "<property name='Title' type='s' access='read'/>"
    "<property name='IconName' type='s' access='read'/>"
    "<property name='IconPixmap' type='a(iiay)' access='read'/>"
    "<property name='Status' type='s' access='read'/>"
    "<property name='Menu' type='o' access='read'/>"
    "<property name='ItemIsMenu' type='b' access='read'/>"
    "<method name='Activate'><arg type='i'/><arg type='i'/></method>"
    "<method name='SecondaryActivate'><arg type='i'/><arg type='i'/></method>"
    "<method name='ContextMenu'><arg type='i'/><arg type='i'/></method>"
    "</interface></node>";
static GVariant *property(GDBusConnection *bus, const char *sender,
                          const char *path, const char *iface, const char *name,
                          GError **err, gpointer data) {
  if (g_str_equal(name, "IconPixmap")) {
    GVariantBuilder b;
    g_variant_builder_init(&b, G_VARIANT_TYPE("a(iiay)"));
    for (guint i = 0; i < G_N_ELEMENTS(icons); i++) {
      int n = icons[i].size;
      g_variant_builder_add(&b, "(ii@ay)", n, n,
                            g_variant_new_fixed_array(G_VARIANT_TYPE_BYTE,
                                                      icons[i].bytes, n * n * 4,
                                                      1));
    }
    return g_variant_builder_end(&b);
  }
  if (g_str_equal(name, "Category"))
    return g_variant_new_string("ApplicationStatus");
  if (g_str_equal(name, "Id"))
    return g_variant_new_string("codepick");
  if (g_str_equal(name, "Status"))
    return g_variant_new_string("Active");
  if (g_str_equal(name, "Menu"))
    return g_variant_new_object_path("/Menu");
  if (g_str_equal(name, "ItemIsMenu"))
    return g_variant_new_boolean(FALSE);
  if (g_str_equal(name, "IconName"))
    return g_variant_new_string("");
  return g_variant_new_string("Codepick");
}
static void run(const char *verb, const char *path, const char *token) {
  char *args[] = {launcher, (char *)verb, (char *)path, NULL};
  g_auto(GStrv) env = g_get_environ();
  // Lets the window come to the front although the click was elsewhere.
  if (token) {
    env = g_environ_setenv(env, "XDG_ACTIVATION_TOKEN", token, TRUE);
    env = g_environ_setenv(env, "DESKTOP_STARTUP_ID", token, TRUE);
  }
  g_autoptr(GError) e = NULL;
  if (!g_spawn_async(NULL, args, env, 0, NULL, NULL, NULL, &e))
    g_warning("%s", e->message);
}
static void open_palette(void) { run(NULL, NULL, NULL); }

// --- Notifications: `codepick --due` decides, this shows and reacts ---------
#define NOTES "org.freedesktop.Notifications"
typedef struct {
  char *verb, *path, *token;
} Notice;
static GHashTable *notices; // id to Notice, until closed
static char *icon_file;
static void free_notice(gpointer data) {
  Notice *n = data;
  g_free(n->verb);
  g_free(n->path);
  g_free(n->token);
  g_free(n);
}
static void shown(GObject *bus, GAsyncResult *result, gpointer data) {
  g_autoptr(GVariant) r =
      g_dbus_connection_call_finish(G_DBUS_CONNECTION(bus), result, NULL);
  guint32 id;
  if (!r) {
    free_notice(data);
    return;
  }
  g_variant_get(r, "(u)", &id);
  g_hash_table_insert(notices, GUINT_TO_POINTER(id), data);
}
static void show_due(GObject *source, GAsyncResult *result, gpointer data) {
  g_autoptr(GDBusConnection) bus = data;
  g_autofree char *out = NULL;
  if (!g_subprocess_communicate_utf8_finish(G_SUBPROCESS(source), result, &out,
                                            NULL, NULL) ||
      !out || !*out)
    return;
  g_autoptr(GVariant) list =
      g_variant_parse(G_VARIANT_TYPE("a(sssss)"), out, NULL, NULL, NULL);
  if (!list)
    return;
  GVariantIter i;
  const char *title, *body, *verb, *path, *button;
  g_variant_iter_init(&i, list);
  while (
      g_variant_iter_next(&i, "(&s&s&s&s&s)", &title, &body, &verb, &path, &button)) {
    Notice *n = g_new0(Notice, 1);
    n->verb = g_strdup(verb);
    n->path = g_strdup(path);
    // The body may carry markup, so project and session names are escaped.
    g_autofree char *safe = g_markup_escape_text(body, -1);
    const char *actions[] = {"default", button, "show", button, NULL};
    GVariantBuilder hints;
    g_variant_builder_init(&hints, G_VARIANT_TYPE("a{sv}"));
    g_variant_builder_add(&hints, "{sv}", "desktop-entry",
                          g_variant_new_string("io.codepick.Launcher"));
    g_dbus_connection_call(
        bus, NOTES, "/org/freedesktop/Notifications", NOTES, "Notify",
        g_variant_new("(susss^asa{sv}i)", "Codepick", 0, icon_file, title, safe,
                      actions, &hints, -1),
        G_VARIANT_TYPE("(u)"), 0, 5000, NULL, shown, n);
  }
}
static void on_notice(GDBusConnection *bus, const char *sender, const char *path,
                      const char *iface, const char *signal, GVariant *args,
                      gpointer data) {
  if (!g_variant_n_children(args))
    return;
  g_autoptr(GVariant) first = g_variant_get_child_value(args, 0);
  if (!g_variant_is_of_type(first, G_VARIANT_TYPE_UINT32))
    return;
  gpointer id = GUINT_TO_POINTER(g_variant_get_uint32(first));
  Notice *n = g_hash_table_lookup(notices, id);
  if (!n)
    return;
  if (!strcmp(signal, "ActivationToken")) {
    g_free(n->token);
    g_variant_get(args, "(us)", NULL, &n->token);
  } else if (!strcmp(signal, "ActionInvoked"))
    run(n->verb, n->path, n->token);
  else if (!strcmp(signal, "NotificationClosed"))
    g_hash_table_remove(notices, id);
}
static gboolean look(gpointer bus) {
  g_autoptr(GSubprocess) p =
      g_subprocess_new(G_SUBPROCESS_FLAGS_STDOUT_PIPE, NULL, launcher, "--due",
                       NULL);
  if (p)
    g_subprocess_communicate_utf8_async(p, NULL, NULL, show_due,
                                        g_object_ref(bus));
  return G_SOURCE_CONTINUE;
}
static gboolean first_look(gpointer bus) {
  look(bus);
  return G_SOURCE_REMOVE;
}
static void watch_projects(GDBusConnection *bus) {
  const char *fast = g_getenv("CODEPICK_NOTICE_SECONDS"); // for the tests
  guint every = fast ? MAX(1, atoi(fast)) : 600;
  notices = g_hash_table_new_full(NULL, NULL, NULL, free_notice);
  g_dbus_connection_signal_subscribe(bus, NOTES, NOTES, NULL,
                                     "/org/freedesktop/Notifications", NULL, 0,
                                     on_notice, NULL, NULL);
  g_timeout_add_seconds(MIN(every, 60), first_look, bus);
  g_timeout_add_seconds(every, look, bus);
}
static void method(GDBusConnection *bus, const char *sender, const char *path,
                   const char *iface, const char *name, GVariant *params,
                   GDBusMethodInvocation *call, gpointer data) {
  open_palette();
  g_dbus_method_invocation_return_value(call, NULL);
}
static void menu_click(DbusmenuMenuitem *item, guint time, gpointer choice) {
  int i = GPOINTER_TO_INT(choice);
  if (i == 2)
    g_main_loop_quit(loop);
  else
    run(i ? "--settings" : NULL, NULL, NULL);
}
static void register_item(GDBusConnection *bus, const char *name,
                          const char *owner, gpointer data) {
  g_dbus_connection_call(
      bus, owner, "/StatusNotifierWatcher", "org.kde.StatusNotifierWatcher",
      "RegisterStatusNotifierItem", g_variant_new("(s)", "/StatusNotifierItem"),
      NULL, 0, 5000, NULL, NULL, NULL);
}
static void start(GDBusConnection *bus, const char *name, gpointer data) {
  static const GDBusInterfaceVTable vt = {.method_call = method,
                                          .get_property = property};
  g_autoptr(GDBusNodeInfo) node = g_dbus_node_info_new_for_xml(xml, NULL);
  if (!g_dbus_connection_register_object(bus, "/StatusNotifierItem",
                                         node->interfaces[0], &vt, NULL, NULL,
                                         NULL))
    g_error("StatusNotifierItem");
  DbusmenuServer *server = dbusmenu_server_new("/Menu");
  DbusmenuMenuitem *root = dbusmenu_menuitem_new();
  for (int i = 0; i < 3; i++) {
    DbusmenuMenuitem *item = dbusmenu_menuitem_new();
    dbusmenu_menuitem_property_set(item, DBUSMENU_MENUITEM_PROP_LABEL,
                                   i == 2   ? _("Quit panel icon")
                                   : i == 1 ? _("Settings …")
                                            : _("Search projects …"));
    g_signal_connect(item, DBUSMENU_MENUITEM_SIGNAL_ITEM_ACTIVATED,
                     G_CALLBACK(menu_click), GINT_TO_POINTER(i));
    dbusmenu_menuitem_child_append(root, item);
    g_object_unref(item);
  }
  dbusmenu_server_set_root(server, root);
  g_bus_watch_name_on_connection(bus, "org.kde.StatusNotifierWatcher", 0,
                                 register_item, NULL, NULL, NULL);
  watch_projects(bus);
}
static void stop(GDBusConnection *bus, const char *name, gpointer data) {
  g_main_loop_quit(loop);
}
int main(int argc, char **argv) {
  if (argc == 2 && !strcmp(argv[1], "--check"))
    return 0;
  g_autofree char *exe = g_file_read_link("/proc/self/exe", NULL);
  if (!exe)
    return 1;
  g_autofree char *base = g_path_get_dirname(exe);
  init_locale(base);
  launcher = g_build_filename(base, "codepick", NULL);
  icon_file = g_build_filename(base, "codepick.svg", NULL);
  loop = g_main_loop_new(NULL, FALSE);
  g_bus_own_name(G_BUS_TYPE_SESSION, "io.codepick.Tray",
                 G_BUS_NAME_OWNER_FLAGS_DO_NOT_QUEUE, NULL, start, stop, NULL,
                 NULL);
  g_main_loop_run(loop);
  return 0;
}
