#!/usr/bin/env bash
# Builds Makase from this checkout and installs it on an Omarchy desktop.
# Most people do not need this script. The one-line install is:
#
#   omarchy plugin add https://github.com/itsthecsguy/omarchy-makase --enable
#
# Use this script to run your own build. It never uses sudo. Run it again to update.
#
#   ./install.sh                       build and install
#   ./install.sh --key "SUPER + Y"     open the box with another key
#   ./install.sh --no-key              leave the keybindings alone
#   ./install.sh --binary <file>       install a makase binary you already built
#   ./install.sh --uninstall           remove everything Makase installed
set -euo pipefail

ID="io.github.itsthecsguy.makase"
LLAMA_REPO="https://github.com/ggml-org/llama.cpp.git"

SETUP_ARGS=()
BINARY=""
UNINSTALL=0
while [ $# -gt 0 ]; do
  case "$1" in
    --key) SETUP_ARGS=(--key "${2:?--key needs a value, such as \"SUPER + Y\"}"); shift 2 ;;
    --no-key) SETUP_ARGS=(--no-key); shift ;;
    --binary) BINARY="${2:?--binary needs a file}"; shift 2 ;;
    --uninstall) UNINSTALL=1; shift ;;
    -h | --help) sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
done
# A path given to --binary is relative to where the script was called from.
case "$BINARY" in "" | /*) ;; *) BINARY="$PWD/$BINARY" ;; esac
cd "$(dirname "$0")"
LLAMA_COMMIT="$(cat llama.commit)"

PLUGIN_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/omarchy/plugins/$ID"
# A script that starts the binary in the folder named after this processor.
MAKASE="$PLUGIN_DIR/bin/makase"

step() { printf '\n\033[1m%s\033[0m\n' "$*"; }
note() { printf '  %s\n' "$*"; }
fail() { printf '\n\033[31m%s\033[0m\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }

if [ "$UNINSTALL" = 1 ]; then
  step "Removing Makase"
  if [ -x "$MAKASE" ]; then
    "$MAKASE" setup --remove --plain | sed '/^Now run:/d; s/^/  /'
  fi
  if have omarchy; then omarchy plugin disable "$ID" >/dev/null 2>&1 || true; fi
  rm -rf "$PLUGIN_DIR"
  if have omarchy-shell; then omarchy-shell shell rescanPlugins >/dev/null 2>&1 || true; fi
  note "Removed the plugin."
  exit 0
fi

have omarchy || fail "omarchy is not on PATH. Makase needs an Omarchy desktop."

# 1. The binary ---------------------------------------------------------------

step "1/3  The makase binary"
if [ -n "$BINARY" ]; then
  [ -x "$BINARY" ] || fail "$BINARY is not a program."
  built="$BINARY"
else
  missing=()
  for tool in cargo cmake c++ git; do have "$tool" || missing+=("$tool"); done
  if [ ${#missing[@]} -gt 0 ]; then
    fail "Building needs ${missing[*]}. Install them with: sudo pacman -S --needed rust cmake base-devel git"
  fi
  if [ ! -f vendor/llama.cpp/include/llama.h ] || [ "$(git -C vendor/llama.cpp rev-parse HEAD 2>/dev/null)" != "$LLAMA_COMMIT" ]; then
    note "Fetching llama.cpp at ${LLAMA_COMMIT:0:12}"
    rm -rf vendor/llama.cpp && mkdir -p vendor/llama.cpp
    git -C vendor/llama.cpp init -q
    git -C vendor/llama.cpp fetch -q --depth 1 "$LLAMA_REPO" "$LLAMA_COMMIT"
    git -C vendor/llama.cpp checkout -q FETCH_HEAD
  fi
  note "Compiling. This takes a few minutes the first time."
  cargo build --release --locked --features llama
  built="target/release/makase"
fi
note "Built $("$built" --version)"

# 2. The plugin ---------------------------------------------------------------

step "2/3  The text box plugin"
stage="$PLUGIN_DIR.new"
rm -rf "$stage"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$(dirname "$PLUGIN_DIR")"
cp -R plugin "$stage"
mkdir -p "$stage/bin/$(uname -m)"
install -m 755 "$built" "$stage/bin/$(uname -m)/makase"
cp LICENSE "$stage/LICENSE"
omarchy plugin validate "$stage" >/dev/null || { rm -rf "$stage"; fail "Omarchy refused the plugin. Run: omarchy plugin validate plugin"; }
rm -rf "$PLUGIN_DIR"
mv "$stage" "$PLUGIN_DIR"
note "Installed at $PLUGIN_DIR"

# 3. The model and the key ----------------------------------------------------

step "3/3  The model and a key to open the box"
# Setup runs before the plugin is enabled, so the background service finds its
# work already done.
"$MAKASE" setup "${SETUP_ARGS[@]}"

if have omarchy-shell; then omarchy-shell shell rescanPlugins >/dev/null 2>&1 || true; fi
omarchy plugin enable "$ID" >/dev/null || fail "Could not enable the plugin. Run: omarchy plugin enable $ID"

step "Checking the install"
"$MAKASE" doctor || true

printf '\n\033[1mDone.\033[0m Open the box and type what you want changed.\n'
printf 'No key yet? Open it with: omarchy-shell shell toggle %s\n' "$ID"
