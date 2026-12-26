#!/bin/bash
# Kills a change and an undo right after each system call, against a stand-in Hyprland.
set -uo pipefail
sudo apt-get update -qq; sudo apt-get install -y -qq lua5.4 luajit strace >/dev/null 2>&1
timeout 1900 python3 hunt/sim_kill.py "$BASE" "$NEW" "$OUT" 2>&1 | tee "$OUT/kill.txt"
