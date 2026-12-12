#!/usr/bin/env bash
# Runs Makase against a stand-in for Omarchy A, the port of Omarchy to Apple
# tablets and phones, with a throwaway HOME. Nothing outside the work
# directory is touched.
#
#   tools/omarchy-a-rehearsal.sh <makase-binary> [model.gguf]
#
# Omarchy A's `omarchy` cannot list its commands, and it has a command that
# changes one color of the theme in use. The stand-ins below copy both from
# the port's own scripts. The last part swaps in an Omarchy that does list
# its commands and checks that none of this shows there.
#
# With a model, requests in plain words are checked too. That needs a binary
# built with the llama feature and the model that binary expects.
#
# The helpers below run through `check`, which shellcheck cannot follow.
# shellcheck disable=SC2317
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

makase="$(cd "$(dirname "${1:?makase binary}")" && pwd)/$(basename "$1")"
given_model="${2:-}"
fixture="$PWD/tests/fixtures/commands-4.5.0.json"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failed=0
check() { # <what> <command...>
  local what="$1"
  shift
  if "$@" > /dev/null 2>&1; then echo "  ok    $what"; else echo "  FAIL  $what"; failed=1; fi
}

export HOME="$work/home" OMARCHY_PATH="$work/omarchy"
unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_STATE_HOME MAKASE_MODEL MAKASE_FAST
current="$HOME/.local/state/omarchy/current"
colors="$current/theme/colors.toml"
mkdir -p "$work/fakebin" "$OMARCHY_PATH/bin" "$OMARCHY_PATH/themes/cosmos" "$current/theme" "$HOME/.config/omarchy" "$HOME/.local/share/makase"
echo '{}' > "$HOME/.config/omarchy/shell.json"
echo cosmos > "$current/theme.name"
cat > "$OMARCHY_PATH/themes/cosmos/colors.toml" << 'TOML'
# Cosmos. Violet focus rings, cool starlight and warm nebular dust.
mode = "dark"
accent = "#c2aaf4"
selection = "#39304f"
muted = "#9993ad"
background = "#100f17"
dark_background = "#0c0b12"
foreground = "#e5dfef"
TOML
cp "$OMARCHY_PATH/themes/cosmos/colors.toml" "$colors"
: > "$work/calls"

# The port's `omarchy`, with the routes its theme color change adds.
cat > "$work/fakebin/omarchy" << SH
#!/usr/bin/env bash
echo "\$*" >> "$work/calls"
case "\${1:-} \${2:-}" in
  "version ") echo 4.6.0-rc1 ;;
  "theme list") printf 'cosmos\nnord\n' ;;
  "theme current") cat "$current/theme.name" ;;
  "theme set") shift 2; exec omarchy-theme-set "\$@" ;;
  "theme color-set") shift 2; exec omarchy-theme-color-set "\$@" ;;
  "font list") printf 'Hack Nerd Font\n' ;;
  *) echo 'Unsupported Omarchy CLI command in this labwc port' >&2; exit 2 ;;
esac
SH
# shellcheck disable=SC2016
printf '#!/bin/bash\n# omarchy:summary=Set a theme\n# omarchy:args=<theme-name>\necho "$1" > "%s/theme.name"\n' "$current" > "$OMARCHY_PATH/bin/omarchy-theme-set"
printf '#!/bin/bash\n# omarchy:args=(--all | --raw | <key> [fallback])\n# omarchy:hidden=true\nexit 0\n' > "$OMARCHY_PATH/bin/omarchy-theme-color"
printf '#!/bin/bash\n# omarchy:requires-sudo=true\nexit 0\n' > "$OMARCHY_PATH/bin/omarchy-update"
# One key and a `#rrggbb`, or `reset`, which copies the theme's own file back.
cat > "$OMARCHY_PATH/bin/omarchy-theme-color-set" << SH
#!/bin/bash
set -euo pipefail
case "\${1:-}" in
  reset) cp "$OMARCHY_PATH/themes/\$(cat "$current/theme.name")/colors.toml" "$colors" ;;
  accent|background|foreground|selection|muted)
    [[ \${2:-} =~ ^#[0-9a-fA-F]{6}\$ ]] || { echo "Invalid hex color: \${2:-}" >&2; exit 2; }
    grep -v "^\$1 = " "$colors" > "$colors.new" || true
    printf '%s = "%s"\n' "\$1" "\$2" >> "$colors.new"
    mv "$colors.new" "$colors"
    ;;
  *) echo 'Usage: omarchy-theme-color-set <key> <#rrggbb> | reset' >&2; exit 2 ;;
esac
SH
chmod +x "$work/fakebin"/* "$OMARCHY_PATH/bin"/*
real_path="$PATH"
export PATH="$work/fakebin:$OMARCHY_PATH/bin:$real_path"

ask() { "$makase" ask "$1" 2> "$work/err"; }
plan_id() { sed -n 's/.*"id":"\([0-9a-f]*\)".*/\1/p'; }
color() { sed -n "s/^$1 = \"\(.*\)\"/\1/p" "$colors"; }
apply() { "$makase" apply "$(ask "$1" | plan_id)" | grep -q '"event":"applied"'; }

echo "Omarchy A, which cannot list its commands"
check "its omarchy refuses to list them" bash -c "! omarchy commands --all --json"
"$makase" doctor > "$work/doctor" 2>&1
check "doctor says the list was read from its programs" grep -q 'read them from its omarchy- programs' "$work/doctor"
check "and that theme colors can be changed" grep -q 'theme colors can be changed' "$work/doctor"
check "it does not fault the port for the commands it lacks" bash -c "! grep -q 'this Omarchy has no' '$work/doctor'"
check "a theme is planned, as its program is there" bash -c "'$makase' ask '/theme nord' | grep -q '\"event\":\"proposal\"'"

echo "Theme colors"
check "/help lists the color commands" bash -c "'$makase' ask /help | grep -q '/color <name> <color>'"
check "/colors shows the accent in use" bash -c "'$makase' ask /colors | grep -q 'accent #c2aaf4'"
check "/color plans one command" bash -c "'$makase' ask '/color accent purple' | grep -q 'omarchy theme color-set accent #9933ff'"
check "which changes nothing until it is applied" test "$(color accent)" = "#c2aaf4"
check "applying it sets the color" apply "/color accent purple"
check "in the theme in use" test "$(color accent)" = "#9933ff"
check "through omarchy, by the name the port gives it" grep -qx "theme color-set accent #9933ff" "$work/calls"
check "undo puts the old color back" bash -c "'$makase' undo | grep -q '\"event\":\"undone\"'"
check "the accent is the theme's own again" test "$(color accent)" = "#c2aaf4"
check "a color that is no color is not planned" bash -c "'$makase' ask '/color accent reddish' | grep -q '\"event\":\"question\"'"

echo "A reset, which copies the whole file back"
check "one color is changed" apply "/color accent purple"
check "and another" apply "/color bg #0D1117"
check "both are in the file" test "$(color accent) $(color background)" = "#9933ff #0d1117"
check "/reset is applied" apply "/reset"
check "the file is the theme's own" cmp -s "$colors" "$OMARCHY_PATH/themes/cosmos/colors.toml"
check "undo runs" bash -c "'$makase' undo | grep -q '\"event\":\"undone\"'"
check "and brings both colors back" test "$(color accent) $(color background)" = "#9933ff #0d1117"
check "a reset is applied again" apply "/reset"
check "and with nothing left to reset, the next one is refused" bash -c "! '$makase' ask /reset | grep -q '\"event\":\"proposal\"'"

if [ -n "$given_model" ]; then
  echo "Plain words, with the model on disk"
  cp "$given_model" "$HOME/.local/share/makase/makase.gguf"
  plain() { { MAKASE_TIMING=1 "$makase" ask "$1" > "$work/out"; } 2> "$work/err"; }
  plain "make the background #0d1117"
  check "a theme color is planned" grep -q 'omarchy theme color-set background #0d1117' "$work/out"
  check "and the model is not asked" grep -q '^prompt 0 tokens' "$work/err"
  plain "make the border crimson"
  check "the border is the accent on this desktop" grep -q 'omarchy theme color-set accent #dc143c' "$work/out"
fi

echo "An Omarchy that lists its commands"
cat > "$work/fakebin/omarchy" << SH
#!/usr/bin/env bash
case "\$*" in
  "commands --all --json") cat "$fixture" ;;
  "theme list") printf 'Nord\nTokyo Night\n' ;;
  "font list") printf 'Hack Nerd Font\n' ;;
  "version") echo 4.5.0 ;;
esac
SH
rm -rf "$HOME/.local/state/makase"
"$makase" doctor > "$work/doctor" 2>&1
check "doctor says nothing of programs or theme colors" bash -c "! grep -q 'omarchy- programs\|theme colors' '$work/doctor'"
check "/help has no color commands" bash -c "! '$makase' ask /help | grep -qi 'color'"
for command in /colors "/color accent purple" /reset; do
  check "$command is no command there" bash -c "'$makase' ask '$command' | grep -q 'There is no /'"
done
check "a theme color is not planned, whoever asks" bash -c "! '$makase' propose '{\"type\":\"set\",\"key\":\"theme.color.accent\",\"to\":\"#9933ff\"}'"
check "and the colors file is untouched" bash -c "test \"\$(sed -n 's/^accent = \"\\(.*\\)\"/\\1/p' '$colors')\" = '#c2aaf4'"

if [ "$failed" = 0 ]; then echo "The Omarchy A rehearsal passed."; else echo "The Omarchy A rehearsal FAILED." >&2; fi
exit "$failed"
