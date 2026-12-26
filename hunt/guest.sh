# In the guest, as the desktop's user.
exec 2>&1
cd ~/rig; mkdir -p out
echo omarchy | sudo -S -p '' chmod 666 /dev/uinput; ls -l /dev/uinput
eval "$(systemctl --user show-environment | grep -E '^(OMARCHY_PATH|HYPRLAND_INSTANCE_SIGNATURE|WAYLAND_DISPLAY|XDG_RUNTIME_DIR|PATH|DBUS_SESSION_BUS_ADDRESS)=' | sed 's/^/export /')"
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$UID}
echo "$OMARCHY_PATH $WAYLAND_DISPLAY"; cat "$OMARCHY_PATH/version" 2>/dev/null; pacman -Q quickshell hyprland qt6-declarative qt6-base omarchy mesa 2>/dev/null
systemd-run --user --quiet --collect --wait omarchy-toggle-idle stay-awake
mkdir -p ~/.local/share/makase; cp makase.gguf ~/.local/share/makase/
hyprctl -j monitors | jq -c '.[]|{name,width,height,scale,refreshRate,focused}'
python3 --version
wayland-scanner client-header wlr-screencopy-unstable-v1.xml screencopy.h && wayland-scanner private-code wlr-screencopy-unstable-v1.xml screencopy.c && gcc -O2 -o eye eye.c screencopy.c -lwayland-client || echo 'no eye'
wayland-scanner client-header xdg-shell.xml xdg-shell.h && wayland-scanner private-code xdg-shell.xml xdg-shell.c && gcc -O2 -o game game.c xdg-shell.c -lwayland-client -lwayland-egl -lEGL -lGLESv2 || echo 'no game'
echo "drawn by: $(hyprctl systeminfo | grep -iE 'GL_RENDERER|renderer|driver' | head -5 | tr '\n' '|')"; ls -l /dev/dri; journalctl -k --no-pager | grep -iE 'virgl|virtio.*gpu|drm' | head -12
for b in $(cat plan 2>/dev/null || echo bench.py); do echo "##### $b"; python3 $b; done
