#!/usr/bin/env bash
# Replays an update on a Linux machine, with stand-ins for the desktop commands
# and a throwaway HOME. Nothing outside the work directory is touched.
#
#   tools/update-rehearsal.sh <old-binary> <old-model> <model-b> <model-c>
#
# <old-binary> and <old-model> are what the previous release left on a machine.
# <old-model> must be one the checkout lists as an earlier model. The script
# builds this checkout twice, once expecting <model-b> and once expecting
# <model-c> with <model-b> as the earlier one, both read from disk in place
# of a download. Give two models of the same size to rehearse the case the
# size cannot catch.
#
# Needs what a normal build needs: cargo, and MAKASE_LLAMA_SRC or vendor/llama.cpp.
#
# The helpers below run through `check`, which shellcheck cannot follow.
# shellcheck disable=SC2317
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

old_binary="$(realpath "${1:?old binary}")" old_model="$(realpath "${2:?old model}")"
model_b="$(realpath "${3:?model b}")" model_c="$(realpath "${4:?model c}")"
# A target directory of its own. These builds carry file:// addresses, and
# one of them must never be left where a real build is expected.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}/rehearsal"
# The source is copied to a new directory on every run and the target
# directory is not. llama.cpp is always read from this checkout's own copy,
# because another path to it would be built from the start on every run.
export MAKASE_LLAMA_SRC="${MAKASE_LLAMA_SRC:-$PWD/vendor/llama.cpp}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
# shellcheck source=tools/rehearsal.sh
. tools/rehearsal.sh
sha_of() { sha256sum "$1" | cut -d' ' -f1; }

mkdir -p "$work/src" "$work/fakebin"
tar -cf - --exclude ./target --exclude ./.git --exclude ./dist --exclude ./media --exclude ./hf --exclude ./train --exclude ./vendor . | tar -xf - -C "$work/src"
build() { # <name> <model> [earlier-model]
  local bytes
  bytes="$(stat -c %s "$2")"
  sed -i "s|^pub const MODEL_URL: &str = .*|pub const MODEL_URL: \&str = \"file://$2\";|; s|^pub const MODEL_SHA256: &str = .*|pub const MODEL_SHA256: \&str = \"$(sha_of "$2")\";|; s|^pub const MODEL_BYTES: u64 = .*|pub const MODEL_BYTES: u64 = $bytes;|" "$work/src/src/setup.rs"
  if [ -n "${3:-}" ]; then
    sed -i "s|^const EARLIER_MODELS: &\[(&str, u64)\] = &\[|&(\"$(sha_of "$3")\", $(stat -c %s "$3")),|" "$work/src/src/setup.rs"
  fi
  # The target directory still holds the binary of the last run, so a build
  # that failed must never get as far as the copy.
  (cd "$work/src" && cargo build --release --features llama) > "$work/build.log" 2>&1 || { tail -n 40 "$work/build.log" >&2; echo "build failed" >&2; exit 1; }
  cp "$CARGO_TARGET_DIR/release/makase" "$work/bin-$1" || exit 1
}
build b "$model_b"
build c "$model_c" "$model_b"
cp "$old_binary" "$work/bin-old"
chmod +x "$work/bin-old"

real_path="$PATH"
export HOME="$work/home"
unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_STATE_HOME MAKASE_MODEL
mkdir -p "$HOME/.config/hypr" "$HOME/.config/omarchy" "$HOME/.local/share/makase" "$HOME/.local/bin"
for file in bindings.lua input.lua looknfeel.lua autostart.lua; do : > "$HOME/.config/hypr/$file"; done
echo '{}' > "$HOME/.config/omarchy/shell.json"
fake_omarchy
fake_hyprctl
printf '#!/usr/bin/env bash\nexit 0\n' > "$work/fakebin/omarchy-shell"
printf '#!/usr/bin/env bash\necho "$*" >> "%s/notified"\n' "$work" > "$work/fakebin/notify-send"
: > "$work/notified"
: > "$work/calls"
chmod +x "$work/fakebin"/*
export PATH="$work/fakebin:$real_path"

plugin="$HOME/.config/omarchy/plugins/io.github.itsthecsguy.makase"
mkdir -p "$plugin/bin"
makase="$plugin/bin/makase" data="$HOME/.local/share/makase" model="$HOME/.local/share/makase/makase.gguf"
state="$HOME/.local/state/makase" link="$HOME/.local/bin/makase"
entry="$HOME/.local/share/applications/makase.desktop"
icon="$HOME/.local/share/icons/hicolor/scalable/apps/makase.svg"
# A new file under the old name, which is how git puts an update in place.
swap() { cp "$work/bin-$1" "$makase.new" && mv "$makase.new" "$makase"; }
ask() { "$makase" ask "move the bar to the bottom" 2> /dev/null; }
answers() { ask | grep -q '"event":"proposal"'; }
wants_model() { ask | grep -q '"event":"setup"'; }
is_model() { cmp -s "$model" "$1"; }
no_leftovers() { ! compgen -G "$data/*.part" > /dev/null; }
arrives() { # <model>: a background download gets a minute
  for _ in $(seq 120); do is_model "$1" && return 0; sleep 0.5; done
  return 1
}
settles() { for _ in $(seq 40); do pgrep -f "$makase setup" > /dev/null || return 0; sleep 0.25; done; }

echo "The previous release, as it leaves a machine"
cp "$old_model" "$model"
ln -s /usr/bin/true "$link"
swap old
check "the old build answers with its model" answers
id="$(ask | plan_id)"
check "and applies a change" "$makase" apply "$id"

echo "An update that expects another model, while the download cannot be reached"
mv "$model_b" "$model_b.away"
swap b
check "the model from the release before still answers" answers
settles
check "the model on disk is untouched" is_model "$old_model"
check "nothing half-written is left" no_leftovers
check "doctor says the model is from an earlier release" bash -c "'$makase' doctor | grep -q 'earlier release'"
check "the background service reports the failure" bash -c "! '$makase' setup --auto --json"
check "the launcher entry is there before the model" test -f "$entry"
check "the launcher icon is there before the model" test -f "$icon"
check "the launcher entry is marked as Makase's" grep -q '^X-Makase-Managed=true$' "$entry"
check "the launcher icon matches the embedded one" cmp -s "$icon" "$work/src/plugin/makase.svg"
check "the launcher icon is marked as Makase's" grep -q '<desc>Makase application icon, managed by makase setup</desc>' "$icon"
check "requests are still answered" answers
settles
mv "$model_b.away" "$model_b"

echo "The same update once the download works"
check "a request is answered at once" answers
check "and its background download brings the new model" arrives "$model_b"
check "the stamp names it" grep -q "$(sha_of "$model_b")" "$model.sha256"
check "nothing half-written is left" no_leftovers
check "requests are answered by the new model" answers
check "the background service has nothing left to do" "$makase" setup --auto --json

echo "What the background service leaves ready for the first request"
timing() { { MAKASE_TIMING=1 "$makase" ask "move the bar to the bottom" > /dev/null; } 2>&1; }
check "the lists from Omarchy are kept" test -s "$state/lists.json"
check "and closed to others" test "$(mode "$state/lists.json")" = 600
check "the fixed part of the prompt is saved" compgen -G "$state/prefix2-*.state"
check "the state an earlier release saved for its larger context is gone" bash -c "! compgen -G '$state/prefix-*.state' > /dev/null"
first="$(timing)"
check "the first request reads the kept lists" grep -q "lists .*(kept)" <<< "$first"
check "and none of the fixed prompt again" bash -c "grep -q 'cached)' <<< '$first' && ! grep -q '(0 cached)' <<< '$first'"

echo "Lists kept between requests"
asked_omarchy() { grep -c "^commands --all --json" "$work/calls"; }
before="$(asked_omarchy)"
id="$(ask | plan_id)"
check "a request does not ask Omarchy for its commands" test "$(asked_omarchy)" = "$before"
"$makase" apply "$id" > /dev/null
check "apply reads the kept list while no script has changed" test "$(asked_omarchy)" = "$before"
"$makase" undo > /dev/null
id="$(ask | plan_id)"
printf '#!/usr/bin/env bash\n' > "$work/fakebin/omarchy-other-thing"
chmod +x "$work/fakebin/omarchy-other-thing"
check "apply asks Omarchy itself once a script has" bash -c "'$makase' apply '$id' | grep -q '\"event\":\"applied\"' && test \"\$(grep -c '^commands --all --json' '$work/calls')\" = '$((before + 1))'"
"$makase" undo > /dev/null
before="$(asked_omarchy)"
printf '#!/usr/bin/env bash\n' > "$work/fakebin/omarchy-new-thing"
chmod +x "$work/fakebin/omarchy-new-thing"
check "a new script beside omarchy makes the next request ask" grep -q "lists .*(asked Omarchy)" <<< "$(timing)"
check "and the one after reads what that kept" grep -q "lists .*(kept)" <<< "$(timing)"
check "Omarchy was asked once for it" test "$(asked_omarchy)" = "$((before + 1))"
rm -f "$state/lists.json"
check "the text box of an earlier release can still warm up" "$makase" warm
check "which brings the lists back" test -s "$state/lists.json"
check "and leaves nothing half-written" bash -c "! compgen -G '$state/*.new' > /dev/null"

echo "The session the text box keeps while it is open"
line() { printf '{"op":"ask","seq":%s,"text":"%s"}\n' "$1" "$2"; }
# Sends each line once the one before it is answered. Of requests that wait
# together, a session works out only the newest.
session() {
  local sent answer
  rm -f "$work/to" "$work/from"
  mkfifo "$work/to" "$work/from"
  MAKASE_TIMING=1 "$makase" session --idle-secs 20 < "$work/to" > "$work/from" 2> "$work/session.err" &
  exec 3> "$work/to" 4< "$work/from"
  while IFS= read -r sent; do
    printf '%s\n' "$sent" >&3
    IFS= read -r -t 60 answer <&4 && printf '%s\n' "$answer"
  done
  exec 3>&-
  cat <&4
  # One line too many, so the count of the answers is wrong.
  wait $! || echo "the session ended with $?"
}
replies="$({ line 1 "make the window borders 4 pixels wide"; line 2 "turn on night light"; line 3 "move the bar to the bottom"; echo '{"op":"quit"}'; } | session)"
check "every request gets one answer" test "$(wc -l <<< "$replies")" = 3
check "each a plan" test "$(grep -c '"event":"proposal"' <<< "$replies")" = 3
check "in order, with the number it came with" bash -c "sed -n 's/.*\"seq\":\([0-9]*\).*/\1/p' <<< '$replies' | tr '\n' ' ' | grep -q '^1 2 3 $'"
check "the fixed part of the prompt is read once for all of them" bash -c "test \"\$(grep -c 'cached)' '$work/session.err')\" = 3 && ! grep -q '(0 cached)' '$work/session.err'"
check "and Omarchy is not asked again" test "$(grep -c 'lists .*(kept)' "$work/session.err")" = 3
{ line 1 "make the window borders 4 pixels wide"; line 2 "turn on night light"; line 3 "move the bar to the bottom"; } > "$work/burst"
burst="$("$makase" session < "$work/burst" 2> /dev/null)"
check "of three that wait together only the newest is worked out" test "$(grep -o '"event":"[a-z]*"' <<< "$burst" | cut -d'"' -f4 | tr '\n' ' ')" = "skipped skipped proposal "
id="$(tail -n 1 <<< "$burst" | plan_id)"
check "the last plan is the one that can be applied" bash -c "'$makase' apply '$id' | grep -q '\"event\":\"applied\"'"
cp "$HOME/.config/hypr/bindings.lua" "$work/bindings.session"
cp "$state/journal.jsonl" "$work/journal.session"
replies="$({ line 4 "undo that"; line 5 "undo"; echo 'not json'; line 6 "turn on night light"; } | session)"
check "undo sent to a session is refused" test "$(grep -c '"event":"error"' <<< "$replies")" = 3
check "and undoes nothing" cmp -s "$state/journal.jsonl" "$work/journal.session"
check "the session carries on after it, and ends with its input" grep -q '"event":"proposal".*"seq":6' <<< "$replies"
check "a session that hears nothing leaves on its own" timeout 10 "$makase" session --idle-secs 1 < <(sleep 30)
hidden() { # the session's command line, read while a request is in it
  local seen
  { line 7 "turn on night light"; sleep 2; } | "$makase" session > /dev/null 2>&1 &
  sleep 1
  seen="$(pgrep -af "$makase session")"
  wait
  [ -n "$seen" ] && ! grep -q "night light" <<< "$seen"
}
check "a request is not in the session's command line" hidden
"$makase" undo > /dev/null

echo "A theme by its name, which needs no model"
named() { { MAKASE_TIMING=1 "$makase" ask "$1" > "$work/named.out"; } 2> "$work/named.err"; }
unread() { grep -q '^prompt 0 tokens' "$work/named.err"; }
named "tokyo night"
check "is planned" grep -q '"event":"proposal"' "$work/named.out"
check "as that theme" grep -qi 'tokyo night' "$work/named.out"
check "and the model is not asked" unread
named "tokio night theme"
check "a name one slip away is the same theme" bash -c "grep -qi 'tokyo night' '$work/named.out' && grep -q '^prompt 0 tokens' '$work/named.err'"
named "tokyo light"
check "a name that is another word goes to the model" bash -c "! grep -q '^prompt 0 tokens' '$work/named.err'"
named "what is the tokyo night theme?"
check "a question about one is answered, not planned" grep -q '"event":"question"' "$work/named.out"
MAKASE_FAST=off named "tokyo night"
check "with MAKASE_FAST=off even a theme by its name goes to the model" bash -c "! grep -q '^prompt 0 tokens' '$work/named.err'"
replies="$({ line 8 "tokyo night"; line 9 "turn on night light"; echo '{"op":"quit"}'; } | session)"
check "a session answers it in its place" bash -c "sed -n 's/.*\"seq\":\([0-9]*\).*/\1/p' <<< '$replies' | tr '\n' ' ' | grep -q '^8 9 $'"
check "without the model, and the next request with it" bash -c "test \"\$(grep -c '^prompt 0 tokens' '$work/session.err')\" = 1 && test \"\$(grep -c '^prompt ' '$work/session.err')\" = 2"

echo "Slash commands, which need no model either"
named "/themes"
check "/themes lists the themes as words to read" bash -c "grep -q '\"event\":\"question\"' '$work/named.out' && grep -q 'Installed themes' '$work/named.out' && grep -qi 'tokyo night' '$work/named.out'"
check "and the model is not asked" bash -c "! grep -q '^prompt' '$work/named.err'"
named "/theme tokyo-night"
check "/theme plans that theme" bash -c "grep -q '\"event\":\"proposal\"' '$work/named.out' && grep -qi 'tokyo night' '$work/named.out'"
named "/theme no such theme"
check "a theme that is not installed is not planned" bash -c "grep -q '\"event\":\"question\"' '$work/named.out' && grep -q 'No theme called' '$work/named.out'"
MAKASE_FAST=off named "/fonts"
check "MAKASE_FAST=off leaves them on" grep -q 'Installed fonts' "$work/named.out"
cp "$state/journal.jsonl" "$work/journal.slash"
replies="$({ line 10 "/settings"; line 11 "/help"; line 12 "/undo"; echo '{"op":"quit"}'; } | session)"
check "a session answers them in order" bash -c "sed -n 's/.*\"seq\":\([0-9]*\).*/\1/p' <<< '$replies' | tr '\n' ' ' | grep -q '^10 11 12 $'"
check "two as words to read" test "$(grep -c '"event":"question"' <<< "$replies")" = 2
check "/undo sent to a session is refused, as undo is" test "$(grep -c '"event":"error"' <<< "$replies")" = 1
check "and undoes nothing" cmp -s "$state/journal.jsonl" "$work/journal.slash"
check "the model reads none of them" bash -c "test \"\$(grep -c '^prompt 0 tokens' '$work/session.err')\" = 2 && test \"\$(grep -c '^prompt ' '$work/session.err')\" = 2"

echo "What the update cleaned up"
check "the undo history holds no request" bash -c "! grep -q '\"request\"' '$state/journal.jsonl'"
check "the last change can still be undone" bash -c "'$makase' undo | grep -q '\"event\":\"undone\"'"
check "the state directory is closed to others" test "$(mode "$state")" = 700
check "so is the undo history" test "$(mode "$state/journal.jsonl")" = 600
check "a link to another program was left alone" test "$(readlink "$link")" = /usr/bin/true

echo "A request on standard input"
check "is planned" bash -c "printf 'move the bar to the bottom\n' | '$makase' ask | grep -q '\"event\":\"proposal\"'"
check "undo that, typed into the box, is an undo" bash -c "printf 'undo that\n' | '$makase' ask 2>&1 | grep -q 'undo'"

echo "A desktop that changes between the plan and Enter"
bind='{"type":"bind","keys":"SUPER + Y","label":"Home","target":{"kind":"key","value":"HOME"}}'
id="$("$makase" propose "$bind" | plan_id)"
check "the saved plan is closed to others" test "$(mode "$state/pending/$id.json")" = 600
printf 'SUPER + Y  \xe2\x86\x92 Something else\tsomething\t0\n' >> "$work/keys"
cp "$HOME/.config/hypr/bindings.lua" "$work/bindings.before"
check "apply shows the new plan and stops" bash -c "'$makase' apply '$id' | grep -q '\"changed\":true'"
check "nothing was written" cmp -s "$HOME/.config/hypr/bindings.lua" "$work/bindings.before"
check "a second Enter applies it" bash -c "'$makase' apply '$id' | grep -q '\"event\":\"applied\"'"
check "and the binding is there" grep -q 'SUPER + Y' "$HOME/.config/hypr/bindings.lua"

echo "An update that expects a model of $(stat -c %s "$model_c") bytes, with $(stat -c %s "$model") on disk"
swap c
check "the model on disk still answers" answers
settles
check "the background service fetches the new one" "$makase" setup --auto --json
check "the model on disk is the new one" is_model "$model_c"
check "requests are answered" answers

echo "A file that is no model Makase shipped"
head -c "$(stat -c %s "$model_c")" /dev/zero > "$model"
check "is not loaded: a request asks for the model" wants_model
check "so does a session, which then leaves" bash -c "printf '' | '$makase' session | grep -q '\"event\":\"setup\"'"
check "the text box fetches it" "$makase" setup --model-only --json
check "the model on disk is the right one" is_model "$model_c"

echo "A cut-off download of one model, then an update to another"
swap b
cp "$old_model" "$model"
head -c 1000000 "$model_c" > "$model.$(sha_of "$model_c" | cut -c1-12).part"
check "setup fetches the right one" "$makase" setup --auto --json
check "the model on disk is the new one" is_model "$model_b"
check "the other model's leftovers are gone" no_leftovers

echo "The notice of a newer release"
git init -q "$work/origin" && git -C "$work/origin" -c user.name=x -c user.email=x@example.com commit -q --allow-empty -m release
git -C "$work/origin" tag v0.0.1 && git -C "$work/origin" tag v99.0.0
git init -q "$plugin" && git -C "$plugin" remote add origin "$work/origin"
echo '{}' > "$plugin/manifest.json"
told() { grep -c "Makase $1 is out" "$work/notified"; }
forget_the_last_look() { sed -i 's/"checked":[0-9]*/"checked":0/; s/"tried":[0-9]*/"tried":0/' "$state/updates.json"; }
"$makase" setup --auto --json > /dev/null
check "one notification names the release" test "$(told 99.0.0)" = 1
check "it says how to update" grep -q "omarchy plugin update io.github.itsthecsguy.makase" "$work/notified"
"$makase" setup --auto --json > /dev/null
forget_the_last_look
"$makase" setup --auto --json > /dev/null
check "the same release is not announced twice" test "$(told 99.0.0)" = 1
check "makase updates repeats it" bash -c "'$makase' updates | grep -q '99.0.0'"
check "so does doctor" bash -c "'$makase' doctor | grep -q '99.0.0'"
git -C "$work/origin" tag v100.0.0
"$makase" updates off > /dev/null
forget_the_last_look
"$makase" setup --auto --json > /dev/null
check "nothing is looked up while it is off" test "$(told 100.0.0)" = 0
"$makase" updates on > /dev/null
ask > /dev/null
for _ in $(seq 40); do [ "$(told 100.0.0)" = 1 ] && break; sleep 0.25; done
check "a request starts the look when one is due" test "$(told 100.0.0)" = 1

echo "Back to the previous release"
swap old
check "a request asks for its own model again" wants_model

echo "Remove"
swap b
check "the launcher files are there before removal" bash -c "test -f '$entry' && test -f '$icon'"
check "setup --remove runs" "$makase" setup --remove --json
check "the data directory is gone" test ! -e "$data"
check "the state directory is gone" test ! -e "$state"
check "the launcher entry is gone" test ! -e "$entry"
check "the launcher icon is gone" test ! -e "$icon"
check "the shared application folder remains" test -d "$HOME/.local/share/applications"
check "the shared icon folder remains" test -d "$HOME/.local/share/icons/hicolor/scalable/apps"
check "the link to another program is still there" test "$(readlink "$link")" = /usr/bin/true

if [ "$failed" = 0 ]; then echo "The update rehearsal passed."; else echo "The update rehearsal FAILED." >&2; fi
exit "$failed"
