#include "i18n.h"
#include "pixels.h"
#include <gio/gio.h>
#include <libdbusmenu-glib/menuitem.h>
#include <libdbusmenu-glib/server.h>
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
static void open_palette(void) {
  char *args[] = {launcher, NULL};
  g_autoptr(GError) e = NULL;
  if (!g_spawn_async(NULL, args, NULL, 0, NULL, NULL, NULL, &e))
    g_warning("%s", e->message);
}
static void method(GDBusConnection *bus, const char *sender, const char *path,
                   const char *iface, const char *name, GVariant *params,
                   GDBusMethodInvocation *call, gpointer data) {
  open_palette();
  g_dbus_method_invocation_return_value(call, NULL);
}
static void menu_click(DbusmenuMenuitem *item, guint time, gpointer quit) {
  if (quit)
    g_main_loop_quit(loop);
  else
    open_palette();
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
  for (int i = 0; i < 2; i++) {
    DbusmenuMenuitem *item = dbusmenu_menuitem_new();
    dbusmenu_menuitem_property_set(item, DBUSMENU_MENUITEM_PROP_LABEL,
                                   i ? _("Quit panel icon")
                                     : _("Search projects …"));
    g_signal_connect(item, DBUSMENU_MENUITEM_SIGNAL_ITEM_ACTIVATED,
                     G_CALLBACK(menu_click), GINT_TO_POINTER(i));
    dbusmenu_menuitem_child_append(root, item);
    g_object_unref(item);
  }
  dbusmenu_server_set_root(server, root);
  g_bus_watch_name_on_connection(bus, "org.kde.StatusNotifierWatcher", 0,
                                 register_item, NULL, NULL, NULL);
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
  loop = g_main_loop_new(NULL, FALSE);
  g_bus_own_name(G_BUS_TYPE_SESSION, "io.codepick.Tray",
                 G_BUS_NAME_OWNER_FLAGS_DO_NOT_QUEUE, NULL, start, stop, NULL,
                 NULL);
  g_main_loop_run(loop);
  return 0;
}
