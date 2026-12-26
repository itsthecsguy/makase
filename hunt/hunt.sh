# Boots the public Omarchy VM image (the one Omarchy's own tests use) under KVM,
# puts the plugin in it and times the box from inside. Runs bench.py in the guest.
set -uo pipefail
# v/p-two is the plugin of this commit, v/p-all the one before it, p-base the released one.
mkdir -p v; cp -r plugin v/p-two; cp "$NEW" v/b-all; git apply -R hunt/two.patch && cp -r plugin v/p-all && git apply hunt/two.patch; ls v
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
    -device virtio-vga,max_hostmem=1G -device virtio-rng-pci -display none \
    -netdev "user,id=n0,hostfwd=tcp:127.0.0.1:22022-:22" -device virtio-net-pci,netdev=n0 \
    -pidfile "$vm/pid" -daemonize || return 1
  t=$SECONDS
  until S true 2>/dev/null; do [ $((SECONDS-t)) -gt 300 ] && return 1; sleep 1; done; echo "ssh after $((SECONDS-t)) s"
  until S 'systemctl --user show-environment | grep -q ^HYPRLAND_INSTANCE_SIGNATURE='; do [ $((SECONDS-t)) -gt 300 ] && return 1; sleep 1; done; echo "desktop after $((SECONDS-t)) s"
}
push() {
  rm -rf "$vm/push"; mkdir -p "$vm/push/plugin/bin/x86_64" "$vm/push/plugin/bin/aarch64"
  cp -r plugin/. "$vm/push/plugin/"; git fetch -q --depth 1 origin tag v0.5.1 && git archive FETCH_HEAD plugin | tar xf - -C "$vm/push" --transform "s,^plugin,base-plugin,"; cp "$BASE" "$vm/push/plugin/bin/x86_64/makase"; chmod +x "$vm/push/plugin/bin/x86_64/makase" "$vm/push/plugin/bin/makase"
  cp "$MODEL" "$vm/push/makase.gguf"; [ -f "$NEW" ] && cp "$NEW" "$vm/push/new"; cp hunt/*.py hunt/*.c hunt/*.xml hunt/guest.sh "$vm/push/"; cp -r v "$vm/push/v"; [ -f hunt/plan ] && cp hunt/plan "$vm/push/"
  tar cf - -C "$vm/push" . | S 'mkdir -p ~/rig && tar xf - -C ~/rig'
}
boot "${SMP:-4}" "${MEM:-6G}" || { echo "no desktop"; exit 1; }
push
timeout 1900 ssh -i "$vm/key" -p 22022 -o IdentitiesOnly=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ServerAliveInterval=20 omarchy@127.0.0.1 'bash ~/rig/guest.sh' ; rc=$?
S 'tar cf - -C ~/rig/out .' | tar xf - -C "$out"
kill "$(cat "$vm/pid")"
exit $rc
