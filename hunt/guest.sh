# In the guest, as the desktop's user.
exec 2>&1 </dev/null
cd ~/rig; mkdir -p out; chmod +x makase
echo omarchy | sudo -S -p '' chmod 666 /dev/uinput
eval "$(systemctl --user show-environment | grep -E '^(OMARCHY_PATH|HYPRLAND_INSTANCE_SIGNATURE|WAYLAND_DISPLAY|XDG_RUNTIME_DIR|PATH|DBUS_SESSION_BUS_ADDRESS|XDG_CURRENT_DESKTOP|XDG_DATA_DIRS)=' | sed 's/^/export /')"
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$UID}
pacman -Q omarchy; cat $OMARCHY_PATH/version
mkdir -p ~/.local/share/makase; cp makase.gguf ~/.local/share/makase/
echo omarchy | sudo -S -p '' python3 -u air.py 2>&1 | tee out/air.txt
bash blue.sh 2>&1 | tee out/blue.txt
sleep 5
timeout 1300 python3 -u cards.py 2>&1 | tee out/cards.txt
