# Boots the public Omarchy VM image (the one Omarchy's own tests use) under KVM and runs the scripts named in hunt/plan in its desktop.
set -uo pipefail
mkdir -p v; cp -r plugin v/p-new; cp "$NEW" v/b-new
if grep -q "mixed\|update" hunt/plan; then
git fetch -q --depth 1 origin tag v0.6.1 && git archive FETCH_HEAD plugin | tar xf - -C v && mv v/plugin v/p-old; curl -fsSL -o v/b-old "https://github.com/$GITHUB_REPOSITORY/releases/download/v0.6.1/makase-x86_64-linux"; chmod +x v/b-old; v/b-old --version
git clone -q https://github.com/itsthecsguy/omarchy-makase pr && mkdir -p v/d-old && git -C pr archive 578d5c4 | tar xf - -C v/d-old; bash tools/publish-plugin.sh --dir "$NEW" "$NEW" v/d-new; ls v/d-*; "$NEW" --version
fi
[ -f hunt/env ] && . hunt/env; work=$PWD; out=$OUT; vm=$work/vm; mkdir -p "$vm"; export DEBIAN_FRONTEND=noninteractive
df -h / /mnt 2>/dev/null; ls -l /dev/kvm
sudo chmod 666 /dev/kvm
(sudo apt-get update -qq; sudo apt-get install -y -qq aria2 qemu-system-x86 qemu-utils) >/dev/null 2>&1
qemu-system-x86_64 --version | head -1
curl -fsS --retry 3 -o "$vm/latest.json" https://nightly.omarchy.org/stable/latest.json
j() { python3 -c "import json,sys;print(json.load(open('$vm/latest.json'))$1)"; }
echo "omarchy $(j "['omarchy_version']") kernel $(j "['kernel']")"
url=$(j "['vm']['url']"); un=$(j "['vm']['unpacked']")
for f in vmlinuz initrd cmdline; do curl -fsS --retry 3 -o "$vm/$f" "$un$f"; done
t=$SECONDS; aria2c --quiet -x 16 -s 16 -d "$vm" -o base.qcow2 "$url"; echo "image in $((SECONDS-t)) s"
echo "$(j "['vm']['sha256']")  $vm/base.qcow2" | sha256sum -c - || exit 1

ssh-keygen -q -t ed25519 -N '' -C rig -f "$vm/key"
keys=$(printf 'd /home/omarchy/.ssh 0700 omarchy omarchy -\nf+ /home/omarchy/.ssh/authorized_keys 0600 omarchy omarchy - %s\n' "$(cat "$vm/key.pub")" | base64 -w0)
S() { ssh -i "$vm/key" -p 22022 -o BatchMode=yes -o IdentitiesOnly=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=5 -o LogLevel=ERROR omarchy@127.0.0.1 "$@"; }
boot() { # smp mem
  rm -f "$vm/run.qcow2"; qemu-img create -qf qcow2 -b "$vm/base.qcow2" -F qcow2 "$vm/run.qcow2"
  sudo systemd-run --quiet --scope --uid="$(id -u)" --gid="$(id -g)" ${CPU_QUOTA:+-p CPUQuota=$CPU_QUOTA} qemu-system-x86_64 -cpu host -enable-kvm -machine q35,accel=kvm -smp "$1" -m "$2" \
    -kernel "$vm/vmlinuz" -initrd "$vm/initrd" -append "$(cat "$vm/cmdline") systemd.tty.term.console=dumb" \
    -uuid "$(cat /proc/sys/kernel/random/uuid)" \
    -drive "file=$vm/run.qcow2,format=qcow2,if=none,id=d0,cache=unsafe,discard=unmap" -device virtio-blk-pci,drive=d0 \
    -smbios "type=11,value=io.systemd.credential.binary:tmpfiles.extra=$keys" \
    -device virtio-vga -device virtio-rng-pci -display none \
    -netdev "user,id=n0,hostfwd=tcp:127.0.0.1:22022-:22" -device virtio-net-pci,netdev=n0 \
    -pidfile "$vm/pid" -daemonize || return 1
  t=$SECONDS
  until S true 2>/dev/null; do [ $((SECONDS-t)) -gt 300 ] && return 1; sleep 1; done; echo "ssh after $((SECONDS-t)) s"
  until S 'systemctl --user show-environment | grep -q ^HYPRLAND_INSTANCE_SIGNATURE='; do [ $((SECONDS-t)) -gt 300 ] && return 1; sleep 1; done; echo "desktop after $((SECONDS-t)) s"
}
push() {
  rm -rf "$vm/push"; mkdir -p "$vm/push"; cp "$MODEL" "$vm/push/makase.gguf"; cp hunt/*.py hunt/guest.sh hunt/plan "$vm/push/"; cp -r v "$vm/push/v"
  tar cf - -C "$vm/push" . | S 'mkdir -p ~/rig && tar xf - -C ~/rig'
}
boot "${SMP:-4}" "${MEM:-6G}" || { echo "no desktop"; exit 1; }
push
timeout 1850 ssh -i "$vm/key" -p 22022 -o IdentitiesOnly=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ServerAliveInterval=20 omarchy@127.0.0.1 'bash ~/rig/guest.sh' ; rc=$?
S 'tar cf - -C ~/rig/out .' | tar xf - -C "$out"
if [ -n "${LAST:-}" ]; then
  S 'cd ~/rig && eval "$(systemctl --user show-environment | grep -E "^(OMARCHY_PATH|HYPRLAND_INSTANCE_SIGNATURE|WAYLAND_DISPLAY|XDG_RUNTIME_DIR|PATH|DBUS_SESSION_BUS_ADDRESS)=" | sed "s/^/export /")"; python3 -u last.py' < /dev/null 2>&1 | tail -8; t=$SECONDS
  while kill -0 "$(cat "$vm/pid" 2>/dev/null)" 2>/dev/null && [ $((SECONDS-t)) -lt 130 ]; do S true 2>/dev/null || { echo "no answer after $((SECONDS-t)) s"; sleep 15; break; }; sleep 1; done
  kill -0 "$(cat "$vm/pid" 2>/dev/null)" 2>/dev/null && echo "the machine still runs" || echo "the machine is off after $((SECONDS-t)) s"
fi
kill "$(cat "$vm/pid" 2>/dev/null)" 2>/dev/null
exit $rc
