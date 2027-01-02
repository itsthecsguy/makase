# In the guest, as the desktop's user.
exec 2>&1 </dev/null
cd ~/rig; mkdir -p out
echo omarchy | sudo -S -p '' chmod 666 /dev/uinput
eval "$(systemctl --user show-environment | grep -E '^(OMARCHY_PATH|HYPRLAND_INSTANCE_SIGNATURE|WAYLAND_DISPLAY|XDG_RUNTIME_DIR|PATH|DBUS_SESSION_BUS_ADDRESS|XDG_CURRENT_DESKTOP|XDG_DATA_DIRS)=' | sed 's/^/export /')"
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$UID}
for p in omarchy hyprland quickshell uwsm foot; do pacman -Q $p; done; cat $OMARCHY_PATH/version
systemd-run --user --quiet --collect --wait omarchy-toggle-idle stay-awake
mkdir -p ~/.local/share/makase; cp makase.gguf ~/.local/share/makase/
grep -q rest plan && ! python3 -c 'import gi' 2>/dev/null && echo omarchy | sudo -S -p '' pacman -Sy --noconfirm python-gobject >/dev/null
while read -r b <&3; do echo "##### $b"; timeout 1740 python3 -u $b; done 3< plan
journalctl --user -b --no-pager | tail -600 > out/journal.txt
