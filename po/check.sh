#!/usr/bin/env bash
# Every language must be complete, current and free of format mistakes.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
xgettext --files-from=po/POTFILES --from-code=UTF-8 --language=C --keyword=_ --keyword=N_ --keyword=C_:1c,2 -o "$tmp/now.pot"
while read -r lang; do
  [[ $lang == \#* || -z $lang ]] && continue
  msgfmt --check -o /dev/null "po/$lang.po"
  msgmerge --quiet "po/$lang.po" "$tmp/now.pot" -o "$tmp/$lang.po"
  for kind in untranslated fuzzy; do
    left=$(msgattrib "--$( [[ $kind == fuzzy ]] && echo only-fuzzy || echo untranslated)" --no-obsolete "$tmp/$lang.po")
    if [[ -n $left ]]; then echo "$lang: $kind strings. Run make po-update and translate:"; echo "$left"; exit 1; fi
  done
done < po/LINGUAS
# English first in the list must win although German follows; needs a built tree.
if locale -a | grep -qix 'en_US.utf-\?8'; then
  pick() { TEXTDOMAINDIR=build/locale LC_ALL=en_US.UTF-8 LANGUAGE=$1 gettext -d codepick Open; }
  test "$(pick de)" = Öffnen
  test "$(pick en_US:de)" = Open
  test "$(pick xx)" = Open
fi
echo 'Translations OK'
