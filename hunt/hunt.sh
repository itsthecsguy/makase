# Boots the public Omarchy VM image (the one Omarchy's own tests use) under KVM and runs the scripts named in hunt/plan in its desktop.
set -uo pipefail
[ -f hunt/env ] && . hunt/env; work=$PWD; out=$OUT; vm=$work/vm; mkdir -p "$vm" v; export DEBIAN_FRONTEND=noninteractive
cp -r plugin v/p-new; [ -f "${NEW:-}" ] && cp "$NEW" v/b-new; true
sudo chmod 666 /dev/kvm
(sudo apt-get update -qq; sudo apt-get install -y -qq aria2 qemu-system-x86 qemu-utils) >/dev/null 2>&1
ssh-keygen -q -t ed25519 -N '' -C rig -f "$vm/key"
S() { ssh -i "$vm/key" -p 22022 -o BatchMode=yes -o IdentitiesOnly=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=5 -o LogLevel=ERROR omarchy@127.0.0.1 "$@"; }
. hunt/image.sh || exit 1
up() {
  t=$SECONDS
  until S true 2>/dev/null; do [ $((SECONDS-t)) -gt 300 ] && return 1; sleep 1; done; echo "ssh after $((SECONDS-t)) s"
  until S 'systemctl --user show-environment | grep -q ^HYPRLAND_INSTANCE_SIGNATURE='; do [ $((SECONDS-t)) -gt 300 ] && return 1; sleep 1; done; echo "desktop after $((SECONDS-t)) s"
}
boot "${SMP:-4}" "${MEM:-8G}" && up || { echo "no desktop"; [ -f "$vm/serial" ] && tail -60 "$vm/serial"; exit 1; }
mkdir -p "$vm/push"; cp "$MODEL" "$vm/push/makase.gguf"; cp hunt/*.py hunt/guest.sh hunt/plan "$vm/push/"; cp -r v "$vm/push/v"; tar cf - -C "$vm/push" . | S 'mkdir -p ~/rig && tar xf - -C ~/rig'
timeout 1800 ssh -i "$vm/key" -p 22022 -o IdentitiesOnly=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ServerAliveInterval=20 omarchy@127.0.0.1 'bash ~/rig/guest.sh' ; rc=$?
S 'tar cf - -C ~/rig/out .' | tar xf - -C "$out"
if [ -n "${ENDING:-}" ]; then
  mon() { python3 - "$1" "$vm/mon" <<'P'
import socket, sys, time
s = socket.socket(socket.AF_UNIX); s.connect(sys.argv[2]); time.sleep(.3); s.recv(9999); s.send((sys.argv[1] + "\n").encode()); time.sleep(.5); print(s.recv(9999).decode(errors="replace").splitlines()[-2:])
P
  }
  for w in "put the computer to sleep" "log me out" "restart the computer" "shut down the computer"; do
    echo "== $w"; was=$(S 'cat /proc/sys/kernel/random/boot_id'); hy=$(S 'pgrep -x Hyprland'); S "bash ~/rig/last.sh '$w'" < /dev/null; sleep 12
    mon "info status"; kill -0 "$(cat "$vm/pid")" 2>/dev/null && echo "the machine is there" || echo "the machine is off"
    [ "$w" = "put the computer to sleep" ] && { mon system_wakeup; sleep 4; }
    kill -0 "$(cat "$vm/pid")" 2>/dev/null || break
    up; echo "same boot $([ "$was" = "$(S 'cat /proc/sys/kernel/random/boot_id')" ] && echo yes || echo no), desktop before $hy now $(S 'pgrep -x Hyprland')"; sleep 6
  done
fi
kill "$(cat "$vm/pid")" 2>/dev/null
exit $rc
