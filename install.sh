#!/usr/bin/env bash
# Installs Makase on an Omarchy desktop: the binary, the model, the text box
# plugin and a key to open it. Run it again to update. It never uses sudo.
#
#   ./install.sh                       install everything
#   ./install.sh --key "SUPER + Y"     open the box with another key
#   ./install.sh --no-key              leave the keybindings alone
#   ./install.sh --build               build the binary here instead of downloading it
#   ./install.sh --uninstall           remove everything this script installed
set -euo pipefail
cd "$(dirname "$0")"

VERSION="v0.1.0"
REPO="itsthecsguy/makase"
BIN_NAME="makase-x86_64-linux"
BIN_SHA="e617628ae6e69c2940f8fab3b4d702a343d7cf724b73fe9485f58310137a251a"
MODEL_FILE="makase-0.8B-32k-Q4_K_M.gguf"
MODEL_SHA="969c7a77507c0c079a395dcaa907acb5779f1a0824eb48bc2e142d280584ec34"
MODEL_SIZE="343 MB"
MODEL_URL="https://huggingface.co/thecsguy/makase-GGUF/resolve/main/$MODEL_FILE"
LLAMA_REPO="https://github.com/ggml-org/llama.cpp.git"
LLAMA_COMMIT="a105b192467c08611c1a00aec4f322bb947275ee"

KEY="SUPER + CTRL + M"
BUILD=0
BIND=1
UNINSTALL=0
while [ $# -gt 0 ]; do
  case "$1" in
    --key) KEY="${2:?--key needs a value, such as \"SUPER + Y\"}"; shift 2 ;;
    --no-key) BIND=0; shift ;;
    --build) BUILD=1; shift ;;
    --uninstall) UNINSTALL=1; shift ;;
    -h | --help) sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
done

BIN_DIR="$HOME/.local/bin"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/makase"
PLUGIN_DIR="$HOME/.config/omarchy/plugins/makase"
MODEL="$DATA_DIR/makase.gguf"
BINDINGS="$HOME/.config/hypr/bindings.lua"

step() { printf '\n\033[1m%s\033[0m\n' "$*"; }
note() { printf '  %s\n' "$*"; }
fail() { printf '\n\033[31m%s\033[0m\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }
sha() { sha256sum "$1" | cut -d' ' -f1; }

if [ "$UNINSTALL" = 1 ]; then
  step "Removing Makase"
  if have omarchy && [ -d "$PLUGIN_DIR" ]; then omarchy plugin disable makase >/dev/null 2>&1 || true; fi
  rm -rf "$PLUGIN_DIR" "$DATA_DIR" "$BIN_DIR/makase"
  note "Removed the plugin, the model and the binary."
  # Only the line this script added: Makase tags every line it writes.
  if grep -q '{ panel = "makase" }) -- makase:' "$BINDINGS" 2>/dev/null; then
    sed -i '/{ panel = "makase" }) -- makase:/d' "$BINDINGS"
    have hyprctl && hyprctl reload >/dev/null 2>&1 || true
    note "Removed the key that opened it."
  fi
  exit 0
fi

have curl || fail "curl is missing."
have sha256sum || fail "sha256sum is missing."
mkdir -p "$BIN_DIR" "$DATA_DIR"

# 1. The binary ---------------------------------------------------------------

build_binary() {
  local missing=()
  for tool in cargo cmake c++ git; do have "$tool" || missing+=("$tool"); done
  if [ ${#missing[@]} -gt 0 ]; then
    fail "Building needs ${missing[*]}. Install them with: sudo pacman -S --needed rust cmake base-devel git"
  fi
  if [ ! -f vendor/llama.cpp/include/llama.h ]; then
    note "Fetching llama.cpp at ${LLAMA_COMMIT:0:12}"
    rm -rf vendor/llama.cpp && mkdir -p vendor/llama.cpp
    git -C vendor/llama.cpp init -q
    git -C vendor/llama.cpp fetch -q --depth 1 "$LLAMA_REPO" "$LLAMA_COMMIT"
    git -C vendor/llama.cpp checkout -q FETCH_HEAD
  fi
  note "Compiling. This takes a few minutes the first time."
  cargo build --release --features llama
  install -m 755 target/release/makase "$BIN_DIR/makase"
}

download_binary() {
  local tmp="$BIN_DIR/.makase.download"
  rm -f "$tmp"
  # The plain URL works once the repository is public. Until then gh can fetch
  # it for anyone who has access.
  if curl -fL --progress-bar -o "$tmp" "https://github.com/$REPO/releases/download/$VERSION/$BIN_NAME" 2>/dev/null; then
    :
  elif have gh && gh release download "$VERSION" -R "$REPO" -p "$BIN_NAME" -O "$tmp" 2>/dev/null; then
    :
  else
    rm -f "$tmp"
    return 1
  fi
  if [ "$(sha "$tmp")" != "$BIN_SHA" ]; then
    rm -f "$tmp"
    fail "The downloaded binary does not match its checksum. Nothing was installed."
  fi
  chmod 755 "$tmp" && mv "$tmp" "$BIN_DIR/makase"
}

step "1/4  The makase binary"
if [ "$BUILD" = 1 ] || [ "$(uname -sm)" != "Linux x86_64" ]; then
  build_binary
elif download_binary; then
  note "Downloaded $VERSION."
else
  note "No download available, building from source instead."
  build_binary
fi
note "Installed $("$BIN_DIR/makase" --version) at $BIN_DIR/makase"
case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) note "Warning: $BIN_DIR is not on your PATH. The text box needs it there." ;;
esac

# 2. The model ----------------------------------------------------------------

step "2/4  The model, $MODEL_SIZE"
if [ -f "$MODEL" ] && [ "$(sha "$MODEL")" = "$MODEL_SHA" ]; then
  note "Already downloaded."
else
  # --continue-at picks up a download that was cut off.
  curl -fL --continue-at - --progress-bar -o "$MODEL.part" "$MODEL_URL" || fail "The model download failed. Run ./install.sh again to resume it."
  note "Checking the download"
  if [ "$(sha "$MODEL.part")" != "$MODEL_SHA" ]; then
    rm -f "$MODEL.part"
    fail "The model does not match its checksum. Run ./install.sh again."
  fi
  mv "$MODEL.part" "$MODEL"
  note "Saved to $MODEL"
fi

# 3. The plugin ---------------------------------------------------------------

step "3/4  The text box plugin"
if ! have omarchy; then
  fail "omarchy is not on PATH. The binary and the model are installed, but the plugin needs an Omarchy desktop."
fi
rm -rf "$PLUGIN_DIR"
mkdir -p "$(dirname "$PLUGIN_DIR")"
cp -R plugin "$PLUGIN_DIR"
omarchy plugin validate "$PLUGIN_DIR" >/dev/null || fail "Omarchy refused the plugin. Run: omarchy plugin validate $PLUGIN_DIR"
omarchy plugin enable makase >/dev/null || fail "Could not enable the plugin. Run: omarchy plugin enable makase"
note "Enabled at $PLUGIN_DIR"

# 4. The key ------------------------------------------------------------------

step "4/4  A key to open it"
opener="Run \`omarchy-shell shell toggle makase\`"
if [ "$BIND" = 0 ]; then
  note "Skipped. Open the box with: omarchy-shell shell toggle makase"
elif grep -qF "o.bind(\"$KEY\", \"Makase\", { panel = \"makase\" })" "$BINDINGS" 2>/dev/null; then
  note "$KEY already opens Makase."
  opener="Press $KEY"
else
  plan="$("$BIN_DIR/makase" propose "{\"type\":\"bind\",\"keys\":\"$KEY\",\"label\":\"Makase\",\"target\":{\"kind\":\"panel\",\"value\":\"makase\"}}" 2>&1 || true)"
  id="$(printf '%s' "$plan" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p' | head -n 1)"
  taken="$(printf '%s' "$plan" | sed -n 's/.*"replaces":"\([^"]*\)".*/\1/p' | head -n 1)"
  if [ -z "$id" ]; then
    note "Could not plan the keybinding: $plan"
    note "Open the box with: omarchy-shell shell toggle makase"
  elif [ "$taken" = "Makase" ]; then
    note "$KEY already opens Makase."
    opener="Press $KEY"
  elif [ -n "$taken" ]; then
    note "$KEY is taken by \"$taken\", so no key was bound."
    note "Pick another one: ./install.sh --key \"SUPER + Y\""
  elif "$BIN_DIR/makase" apply "$id" >/dev/null; then
    note "$KEY opens Makase."
    opener="Press $KEY"
  else
    note "Hyprland refused the keybinding. Open the box with: omarchy-shell shell toggle makase"
  fi
fi

step "Checking the install"
"$BIN_DIR/makase" doctor || true

printf '\n\033[1mDone.\033[0m %s and type what you want changed.\n' "$opener"
