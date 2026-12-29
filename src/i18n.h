// Translations: English source strings, GNU gettext, catalogs in po/.
// The language follows the system (LANGUAGE, LC_ALL, LC_MESSAGES, LANG);
// without a matching catalog the English source string is shown.
#include <glib/gi18n.h>
#include <locale.h>
static void init_locale(const char *base) {
  g_autofree char *dir = g_build_filename(base, "locale", NULL);
  setlocale(LC_ALL, "");
  bindtextdomain("codepick", dir);
  bind_textdomain_codeset("codepick", "UTF-8");
  textdomain("codepick");
}
