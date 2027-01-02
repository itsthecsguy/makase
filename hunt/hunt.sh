# Every new card once, with its undo, on a real Omarchy desktop in a virtual machine. hunt/env says 4.6 or 4.5.
set -uo pipefail
. hunt/env; work=$PWD; out=$OUT; vm=$work/vm; mkdir -p "$vm"; export DEBIAN_FRONTEND=noninteractive
sudo chmod 666 /dev/kvm
(sudo apt-get update -qq; sudo apt-get install -y -qq aria2 qemu-system-x86 qemu-utils) >/dev/null 2>&1
ssh-keygen -q -t ed25519 -N '' -C rig -f "$vm/key"
o="-i $vm/key -p 22022 -o BatchMode=yes -o IdentitiesOnly=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=5 -o LogLevel=ERROR -o ServerAliveInterval=20"
S() { ssh $o omarchy@127.0.0.1 "$@"; }
# Two Bluetooth controllers that see each other, made by the test program of BlueZ.
(cd "$vm" && sudo apt-get install -y -qq build-essential libglib2.0-dev libdbus-1-dev libudev-dev >/dev/null 2>&1
 curl -fsSL https://www.kernel.org/pub/linux/bluetooth/bluez-5.79.tar.xz | tar xJf - && cd bluez-5.79 &&
 ./configure --enable-testing --disable-client --disable-obex --disable-cups --disable-systemd --disable-manpages --disable-monitor --disable-tools --disable-mesh && make -j3 all emulator/btvirt) > "$out/btvirt.txt" 2>&1 &
made=$!
case "$OMARCHY" in 4.6) . hunt/image46.sh ;; 4.5) . hunt/image45.sh ;; esac
up() {
  t=$SECONDS
  until S true 2>/dev/null; do [ $((SECONDS-t)) -gt 300 ] && return 1; sleep 1; done; echo "ssh after $((SECONDS-t)) s"
  until S 'systemctl --user show-environment | grep -q ^HYPRLAND_INSTANCE_SIGNATURE='; do [ $((SECONDS-t)) -gt 300 ] && return 1; sleep 1; done; echo "desktop after $((SECONDS-t)) s"
}
boot 4 8G && up || { echo "no desktop"; [ -f "$vm/serial" ] && tail -60 "$vm/serial"; exit 1; }
mkdir -p "$vm/push"; wait $made; cp "$vm/bluez-5.79/emulator/btvirt" "$vm/push/" || tail -5 "$out/btvirt.txt"; cp "$MODEL" "$vm/push/makase.gguf"; cp "$NEW" "$vm/push/makase"; cp hunt/*.py hunt/guest.sh "$vm/push/"; tar cf - -C "$vm/push" . | S 'mkdir -p ~/rig && tar xf - -C ~/rig'
timeout 1500 ssh $o omarchy@127.0.0.1 'bash ~/rig/guest.sh'; rc=$?
S 'tar cf - -C ~/rig/out .' | tar xf - -C "$out"
kill "$(cat "$vm/pid")" 2>/dev/null
exit $rc
