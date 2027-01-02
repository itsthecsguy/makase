# shellcheck shell=bash
# What the rehearsals share. Each one makes `$work`, its scratch folder, first
# and reads this from the top of the checkout.
# shellcheck disable=SC2034,SC2154
# They ask for changes in words that no card knows, so the model is what answers:
# "have the bar sit along the bottom edge" and "have the night light come on".
failed=0
# Makase talks to Hyprland itself where it finds this. The rehearsals must reach
# the stand-in and never the desktop they are run on.
unset HYPRLAND_INSTANCE_SIGNATURE
check() { # <what> <command...>
  local what="$1"
  shift
  if "$@" > /dev/null 2>&1; then echo "  ok    $what"; else echo "  FAIL  $what"; failed=1; fi
}
# What the rehearsals say of the model holds only while no card reads the two.
by_model() { # <request>
  case "$({ MAKASE_TIMING=1 "$makase" ask "$1" > /dev/null; } 2>&1)" in *"answered by: model"*) ;; *) return 1 ;; esac
}
plan_id() { sed -n 's/.*"id":"\([0-9a-f]*\)".*/\1/p'; }
mode() { stat -c %a "$1"; }
# Hyprland, which likes every config it reads.
fake_hyprctl() {
  cat > "$work/fakebin/hyprctl" << 'SH'
#!/usr/bin/env bash
[ "$1" != --batch ] || printf 'ok\n\n\n'
SH
}
# Omarchy 4.5, which reads its commands, keys and version from files in $work.
fake_omarchy() {
  cp tests/fixtures/commands-4.5.0.json "$work/commands.json"
  printf 'SUPER + B  \xe2\x86\x92 Browser\tbrowser\t0\n' > "$work/keys"
  echo 4.5.0 > "$work/version"
  cat > "$work/fakebin/omarchy" << SH
#!/usr/bin/env bash
echo "\$*" >> "$work/calls"
case "\$*" in
  "commands --all --json") cat "$work/commands.json" ;;
  "theme list") printf 'Nord\nTokyo Night\n' ;;
  "font list") printf 'Hack Nerd Font\n' ;;
  "menu keybindings --print") cat "$work/keys" ;;
  "version") cat "$work/version" ;;
  "bar position") echo top ;;
  "plugin list --json") echo '[{"id":"io.github.itsthecsguy.makase"}]' ;;
esac
SH
}
