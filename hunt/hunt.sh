# Boots the public Omarchy VM image (the one Omarchy's own tests use) under KVM,
# puts the plugin in it and times the box from inside. Runs bench.py in the guest.
set -uo pipefail
[ -f hunt/env ] && . hunt/env; work=$PWD; out=$OUT; vm=$work/vm; mkdir -p "$vm"; export DEBIAN_FRONTEND=noninteractive
df -h / /mnt 2>/dev/null; ls -l /dev/kvm
sudo chmod 666 /dev/kvm
exec 3>&1
(sudo apt-get update -qq; sudo apt-get install -y -qq aria2 qemu-system-x86 qemu-utils wayland-protocols; [ -n "${GL:-}" ] && for p in qemu-system-modules-opengl qemu-system-gui libegl1 libegl-mesa0 libgl1-mesa-dri libgbm1 libgles2 mesa-utils "linux-modules-extra-$(uname -r)"; do sudo apt-get install -y -qq $p || echo "no $p" >&3; done) >/dev/null 2>&1
VGA="virtio-vga"; SHOW="none"
if [ -n "${GL:-}" ]; then
  # A graphics driver in the guest: virtio with virgl, drawn by the host's processor. The host needs a render node for that, which vgem gives.
  sudo modprobe vgem; sleep 1; sudo udevadm settle; sudo chmod 666 /dev/dri/*; ls -l /dev/dri; eglinfo -B 2>&1 | head -20; export LIBGL_ALWAYS_SOFTWARE=1 GBM_ALWAYS_SOFTWARE=1
  VGA="virtio-vga-gl"; SHOW="egl-headless,rendernode=$(ls /dev/dri/renderD* | head -1)"
fi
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
  sudo systemd-run --quiet --scope --uid="$(id -u)" --gid="$(id -g)" ${GL:+--setenv=LIBGL_ALWAYS_SOFTWARE=1 --setenv=GBM_ALWAYS_SOFTWARE=1} ${CPU_QUOTA:+-p CPUQuota=$CPU_QUOTA} qemu-system-x86_64 -cpu host -enable-kvm -machine q35,accel=kvm -smp "$1" -m "$2" \
    -kernel "$vm/vmlinuz" -initrd "$vm/initrd" -append "$(cat "$vm/cmdline") systemd.tty.term.console=dumb" \
    -uuid "$(cat /proc/sys/kernel/random/uuid)" \
    -drive "file=$vm/run.qcow2,format=qcow2,if=none,id=d0,cache=unsafe,discard=unmap" -device virtio-blk-pci,drive=d0 \
    -smbios "type=11,value=io.systemd.credential.binary:tmpfiles.extra=$keys" \
    -device "$VGA${RES:-}" -device virtio-rng-pci -display "$SHOW" \
    -netdev "user,id=n0,hostfwd=tcp:127.0.0.1:22022-:22" -device virtio-net-pci,netdev=n0 \
    -pidfile "$vm/pid" -daemonize || return 1
  t=$SECONDS
  until S true 2>/dev/null; do [ $((SECONDS-t)) -gt 300 ] && return 1; sleep 1; done; echo "ssh after $((SECONDS-t)) s"
  until S 'systemctl --user show-environment | grep -q ^HYPRLAND_INSTANCE_SIGNATURE='; do [ $((SECONDS-t)) -gt 300 ] && return 1; sleep 1; done; echo "desktop after $((SECONDS-t)) s"
}
push() {
  rm -rf "$vm/push"; mkdir -p "$vm/push/plugin/bin/x86_64" "$vm/push/plugin/bin/aarch64"
  cp -r plugin/. "$vm/push/plugin/"; cp "$BASE" "$vm/push/plugin/bin/x86_64/makase"; chmod +x "$vm/push/plugin/bin/x86_64/makase" "$vm/push/plugin/bin/makase"
  cp "$MODEL" "$vm/push/makase.gguf"; cp -r hunt/base-plugin "$vm/push/"; [ -d hunt/old-plugin ] && cp -r hunt/old-plugin "$vm/push/"; cp /usr/share/wayland-protocols/stable/xdg-shell/xdg-shell.xml hunt/*.py hunt/*.qml hunt/*.c hunt/*.xml hunt/guest.sh "$vm/push/"; [ -f hunt/plan ] && cp hunt/plan "$vm/push/"
  tar cf - -C "$vm/push" . | S 'mkdir -p ~/rig && tar xf - -C ~/rig'
}
if [ -f hunt/boxtest ]; then
  python3 tools/check-plugin.py; pip install -q --break-system-packages PySide6-Essentials==6.12.1 2>&1 | tail -1; sudo apt-get install -y -qq libegl1 libgl1 libxkbcommon0 libdbus-1-3 libfontconfig1 >/dev/null 2>&1
  python3 tests/box/test_box.py 2>&1 | tail -25
fi
boot "${SMP:-4}" "${MEM:-6G}" || { echo "no desktop"; exit 1; }
push
timeout 1900 ssh -i "$vm/key" -p 22022 -o IdentitiesOnly=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ServerAliveInterval=20 omarchy@127.0.0.1 'bash ~/rig/guest.sh' ; rc=$?
S 'tar cf - -C ~/rig/out .' | tar xf - -C "$out"
kill "$(cat "$vm/pid")"
exit $rc
