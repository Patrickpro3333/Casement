#!/bin/bash
# Tests install.sh's update of its own copy (update_copy) against a stand-in "GitHub" repository on disk:
# a normal update, an update after GitHub's history was rewritten, files changed in the copy (kept, update stops),
# and the build folder (kept). Run: bash tests/installer-update.sh [scratch folder]
set -u
R=$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd)
T=${1:-$(mktemp -d)}; mkdir -p "$T"
pass=0 fail=0
ok() { if eval "$2"; then echo "  ok    $1"; pass=$((pass + 1)); else echo "  FAIL  $1"; fail=$((fail + 1)); fi; }
g() { git -c user.name=t -c user.email=t@t -c commit.gpgsign=false "$@"; }

# the installer's helpers and update_copy, as they are in install.sh
DRY=0 bold= off=
eval "$(sed -n -e '/^die() /p' -e '/^run() /p' -e '/^note() /p' -e '/^update_copy() {/,/^}/p' "$R/install.sh")"

g init -q -b main "$T/github"; echo one > "$T/github/file"; g -C "$T/github" add file; g -C "$T/github" commit -q -m one
DEST=$T/copy; git clone -q --depth 1 "file://$T/github" "$DEST"
mkdir -p "$DEST/rust/target"; echo built > "$DEST/rust/target/app"; echo 'rust/target/' > "$DEST/.git/info/exclude"

echo two > "$T/github/file"; g -C "$T/github" commit -q -am two
( update_copy ) >/dev/null 2>&1
ok "normal update"                          '[ "$(cat "$DEST/file")" = two ]'

g -C "$T/github" commit -q --amend -m "two, reworded"   # history rewritten: a pull would refuse
echo three > "$T/github/file"; g -C "$T/github" commit -q -am three
out=$( ( update_copy ) 2>&1 ); code=$?
ok "update after a rewritten history"       '[ $code = 0 ] && [ "$(cat "$DEST/file")" = three ]'
ok "build folder kept"                      '[ "$(cat "$DEST/rust/target/app")" = built ]'

echo mine > "$DEST/file"; echo four > "$T/github/file"; g -C "$T/github" commit -q -am four
out=$( ( update_copy ) 2>&1 ); code=$?
ok "changed files: stops with a message"    '[ $code != 0 ] && grep -q "you changed files" <<< "$out"'
ok "changed files: kept"                    '[ "$(cat "$DEST/file")" = mine ]'

[ $# = 0 ] && rm -rf -- "$T"
echo "  == $pass passed, $fail failed"
[ "$fail" = 0 ]
