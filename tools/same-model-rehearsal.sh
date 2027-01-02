#!/usr/bin/env bash
# Replays an update between two releases that use the same model, with their
# real binaries, stand-ins for the desktop commands and a throwaway HOME.
# Nothing outside the work directory is touched, and nothing may be downloaded.
#
#   tools/same-model-rehearsal.sh <old-binary> <new-binary> <model>
#
# tools/update-rehearsal.sh covers an update that brings another model.
#
# The helpers below run through `check`, which shellcheck cannot follow.
# shellcheck disable=SC2317
set -uo pipefail
old="$(realpath -e "${1:?old binary}")" && new="$(realpath -e "${2:?new binary}")" && given="$(realpath -e "${3:?model}")" || exit 1
cd "$(dirname "$0")/.." || exit 1

renamed="$PWD/tests/fixtures/commands-4.6.0.json"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
# shellcheck source=tools/rehearsal.sh
. tools/rehearsal.sh

export HOME="$work/home"
unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_STATE_HOME MAKASE_MODEL MAKASE_THREADS
plugin="$HOME/.config/omarchy/plugins/io.github.itsthecsguy.makase"
data="$HOME/.local/share/makase" state="$HOME/.local/state/makase"
model="$data/makase.gguf" makase="$plugin/bin/makase" hypr="$HOME/.config/hypr"
mkdir -p "$work/fakebin" "$plugin/bin" "$data" "$hypr"
for file in bindings.lua input.lua looknfeel.lua autostart.lua; do : > "$hypr/$file"; done
printf 'local o = require("omarchy")\n\nreturn {\n  o,\n}\n' > "$hypr/bindings.lua"
fake_omarchy
fake_hyprctl
for name in omarchy-shell notify-send; do printf '#!/usr/bin/env bash\nexit 0\n' > "$work/fakebin/$name"; done
# Any download fails, and is seen.
printf '#!/usr/bin/env bash\necho "$*" >> "%s/downloads"\nexit 6\n' "$work" > "$work/fakebin/curl"
: > "$work/calls"
: > "$work/downloads"
chmod +x "$work/fakebin"/*
export PATH="$work/fakebin:$PATH"

swap() { cp "$1" "$makase.new" && chmod +x "$makase.new" && mv "$makase.new" "$makase"; }
ask() { "$makase" ask "$1" 2> /dev/null; }
answers() { ask "have the bar sit along the bottom edge" | grep -q '"event":"proposal"'; }
wants_model() { ask "have the bar sit along the bottom edge" | grep -q '"event":"setup"'; }
applies() { "$makase" apply "$(ask "$1" | plan_id)" | grep -q '"event":"applied"'; }
undoes() { "$makase" undo | grep -q '"event":"undone"'; }
no_download() { ! grep -q gguf "$work/downloads"; }
loads() { ! command -v luac > /dev/null || luac -p "$1"; }

echo "The release before, in use"
cp "$given" "$model"
chmod 755 "$data"
swap "$old"
check "it answers" answers
check "and applies a change" applies "have the bar sit along the bottom edge"
check "and again from the lists it kept" answers

echo "The new binary over it"
swap "$new"
check "a request is answered at once" answers
check "no card reads what this asks for" by_model "have the bar sit along the bottom edge"
check "nor the other request" by_model "have the night light come on"
check "no model is downloaded" no_download
check "the model is the same file" cmp -s "$model" "$given"
check "the model's folder is closed to others" test "$(mode "$data")" = 700
check "so is the state directory" test "$(mode "$state")" = 700
check "the background service has nothing to fetch" "$makase" setup --auto --json
check "still nothing is downloaded" no_download
check "doctor names no earlier model" bash -c "! '$makase' doctor | grep -q 'earlier release'"
check "a change the old release made is undone" undoes

echo "A bindings file that ends in a return"
cp "$hypr/bindings.lua" "$work/bindings.before"
check "a key is bound" applies "bind super+y to spotify"
check "the return is still the last statement" bash -c "tail -n 3 '$hypr/bindings.lua' | head -n 1 | grep -q '^return {'"
check "the file loads" loads "$hypr/bindings.lua"
check "undo runs" undoes
check "and puts the file back as it was" cmp -s "$hypr/bindings.lua" "$work/bindings.before"

echo "A model file that somebody else could have changed"
chmod 777 "$data"
check "is still answered from, once it is hashed again" answers
check "and its folder is closed again" test "$(mode "$data")" = 700
printf 'x' | dd of="$model" bs=1 seek=5000000 conv=notrunc 2> /dev/null
check "a changed file of the same size is not loaded" wants_model
cp "$given" "$model"
check "the right one is" answers

echo "Several that start at once after an update"
together() { # every one of them finds a file others can read, and no stamp
  local round n
  for round in $(seq 25); do
    rm -f "$model.sha256" "$work"/together.*
    chmod 644 "$model"
    for n in 1 2 3 4; do ask "have the bar sit along the bottom edge" > "$work/together.$round.$n" & done
    "$makase" setup --auto --json > /dev/null 2>&1 &
    wait
    [ "$(cat "$work"/together.* | grep -c '"event":"proposal"')" = 4 ] || return 1
  done
}
check "all of them answer" together
check "and none starts a download" no_download

echo "Omarchy 4.6 under it"
cp "$renamed" "$work/commands.json"
echo 4.6.0 > "$work/version"
printf '#!/usr/bin/env bash\n' > "$work/fakebin/omarchy-new-thing"
chmod +x "$work/fakebin/omarchy-new-thing"
check "a request is answered" answers
check "and applied" applies "have the night light come on"
check "and undone" undoes

echo "Back to the release before"
swap "$old"
check "it answers with the same model" answers
check "and nothing was downloaded all along" no_download

if [ "$failed" = 0 ]; then echo "The same-model rehearsal passed."; else echo "The same-model rehearsal FAILED." >&2; fi
exit "$failed"
