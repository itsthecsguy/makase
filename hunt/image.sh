# The newest public image.
curl -fsS --retry 3 -o "$vm/latest.json" https://nightly.omarchy.org/stable/latest.json
j() { python3 -c "import json,sys;print(json.load(open('$vm/latest.json'))$1)"; }
echo "omarchy $(j "['omarchy_version']") kernel $(j "['kernel']")"; url=$(j "['vm']['url']"); un=$(j "['vm']['unpacked']")
for f in vmlinuz initrd cmdline; do curl -fsS --retry 3 -o "$vm/$f" "$un$f"; done
t=$SECONDS; aria2c --quiet -x 16 -s 16 -d "$vm" -o base.qcow2 "$url"; echo "image in $((SECONDS-t)) s"; echo "$(j "['vm']['sha256']")  $vm/base.qcow2" | sha256sum -c - || exit 1
keys=$(printf 'd /home/omarchy/.ssh 0700 omarchy omarchy -\nf+ /home/omarchy/.ssh/authorized_keys 0600 omarchy omarchy - %s\n' "$(cat "$vm/key.pub")" | base64 -w0)
boot() { # smp mem
  qemu-img create -qf qcow2 -b "$vm/base.qcow2" -F qcow2 "$vm/run.qcow2"
  sudo systemd-run --quiet --scope --uid="$(id -u)" --gid="$(id -g)" qemu-system-x86_64 -cpu host -enable-kvm -machine q35,accel=kvm -smp "$1" -m "$2" \
    -kernel "$vm/vmlinuz" -initrd "$vm/initrd" -append "$(cat "$vm/cmdline") systemd.tty.term.console=dumb" \
    -uuid "$(cat /proc/sys/kernel/random/uuid)" \
    -drive "file=$vm/run.qcow2,format=qcow2,if=none,id=d0,cache=unsafe,discard=unmap" -device virtio-blk-pci,drive=d0 \
    -smbios "type=11,value=io.systemd.credential.binary:tmpfiles.extra=$keys" \
    -device virtio-vga -device virtio-rng-pci -display none -monitor "unix:$vm/mon,server,nowait" \
    -netdev "user,id=n0,hostfwd=tcp:127.0.0.1:22022-:22" -device virtio-net-pci,netdev=n0 -pidfile "$vm/pid" -daemonize
}
