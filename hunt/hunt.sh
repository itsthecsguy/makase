#!/bin/bash
# Boots the VM image that Omarchy publishes for its own tests and runs vm.py in its desktop session,
# with the released build and the new one in turns.
set -uo pipefail
IMG=/mnt/image; sudo mkdir -p $IMG /mnt/state; sudo chown -R "$(id -u)" $IMG /mnt/state; df -h / /mnt | tail -2
S=https://nightly.omarchy.org
curl -fsS $S/stable/latest.json -o $IMG/latest.json; jq -r '"Omarchy \(.omarchy_version) kernel \(.kernel)"' $IMG/latest.json
sudo apt-get update -qq; sudo apt-get install -y -qq --no-install-recommends aria2 >/dev/null
U=$(jq -r .vm.unpacked $IMG/latest.json)
for f in vmlinuz initrd cmdline; do curl -fsS --retry 3 -o $IMG/$f $U$f; done
aria2c --quiet -x 16 -s 16 -d $IMG -o base.qcow2 "$(jq -r .vm.url $IMG/latest.json)"
(cd $IMG && echo "$(jq -r .vm.sha256 latest.json)  base.qcow2" | sha256sum -c -) || exit 1
sudo chmod 0666 /dev/kvm
ssh-keygen -q -t ed25519 -N '' -C hunt -f /mnt/state/key
K=$(printf 'd /home/omarchy/.ssh 0700 omarchy omarchy -\nf+ /home/omarchy/.ssh/authorized_keys 0600 omarchy omarchy - %s\n' "$(cat /mnt/state/key.pub)" | base64 -w0)
docker run -d --name vm --device /dev/kvm --network host -v $IMG:/image:ro -v /mnt/state:/state ghcr.io/omacom/omarchy-ci-qemu:latest bash -c '
 qemu-img create -qf qcow2 -b /image/base.qcow2 -F qcow2 /state/run.qcow2
 exec qemu-system-x86_64 -cpu host -enable-kvm -machine q35,accel=kvm -smp 4 -m 8G -kernel /image/vmlinuz -initrd /image/initrd \
 -append "$(cat /image/cmdline) systemd.tty.term.console=dumb" -uuid "$(cat /proc/sys/kernel/random/uuid)" \
 -drive file=/state/run.qcow2,format=qcow2,if=none,id=d0,cache=writeback,discard=unmap -device virtio-blk-pci,drive=d0 \
 -smbios "type=11,value=io.systemd.credential.binary:tmpfiles.extra='"$K"'" -device virtio-vga -device virtio-rng-pci -display none \
 -netdev user,id=n0,hostfwd=tcp:127.0.0.1:2222-:22 -device virtio-net-pci,netdev=n0' >/dev/null
O="-i /mnt/state/key -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=5 -o LogLevel=ERROR"
vm() { ssh $O -p 2222 omarchy@127.0.0.1 "$@"; }
for i in $(seq 150); do vm true 2>/dev/null && break; sleep 2; done
for i in $(seq 100); do vm 'systemctl --user show-environment | grep -q ^HYPRLAND_INSTANCE_SIGNATURE=' && break; sleep 2; done
echo "desktop up after $SECONDS s"; sleep 20
vm 'systemd-run --user --quiet --collect --wait omarchy-toggle-idle stay-awake'
vm 'mkdir -p hunt res'
scp $O -P 2222 hunt/*.py omarchy@127.0.0.1:hunt/; scp $O -P 2222 "$BASE" omarchy@127.0.0.1:hunt/makase
scp $O -P 2222 "$MODEL" omarchy@127.0.0.1:hunt/model.gguf; 
scp $O -P 2222 "$NEW" omarchy@127.0.0.1:hunt/new
vm "echo omarchy | sudo -S pacman -Sy --noconfirm strace 2>&1 | tail -1; which strace luac"
go() { vm "systemd-run --user --quiet --collect --same-dir bash -c \"cd ~/hunt; rm -f ~/res/rc; timeout $3 python3 -u $1 >~/res/$2 2>&1; echo \\\$? >~/res/rc\""; sleep 5; for i in $(seq $(($3 / 2))); do [ $((i % 20)) = 0 ] && scp $O -P 2222 omarchy@127.0.0.1:res/$2 "$OUT/$2" 2>/dev/null; vm '[ -s res/rc ]' 2>/dev/null && break; vm 'pgrep -f [v]m_old.py >/dev/null' || { sleep 2; vm '[ -s res/rc ]' || echo 'THE SCRIPT WAS ENDED'; break; }; sleep 2; done; scp $O -P 2222 omarchy@127.0.0.1:res/$2 "$OUT/$2"; }

cat > swap.sh <<'S'
# swap.sh <server of a snapshot> <packages with their versions or without>
set -u; cd /tmp; srv="$1"; shift
printf '[options]\nArchitecture = x86_64\nSigLevel = Never\nDBPath = /tmp/old-db\n[%s]\nServer = %s\n' "$REPO" "$srv" > /tmp/old.conf
rm -rf /tmp/old-db; mkdir -p /tmp/old-db
pacman --config /tmp/old.conf -Sy >/dev/null 2>&1; mkdir -p dl; rm -f dl/*
for p in "$@"; do u=$(pacman --config /tmp/old.conf -Spdd "$p" 2>/dev/null | tail -1); [ -n "$u" ] && (cd dl && curl -fsSO --retry 3 "$u") || echo "no $p there"; done
pacman -Udd --noconfirm --overwrite '*' dl/*.zst 2>&1 | grep -iE "error|failed|downgrad|upgrad|install" | cut -c1-150 | head -30
[ -n "${SIDE:-}" ] && { # libraries that go beside the ones of today, under another number
  printf '[options]\nArchitecture = x86_64\nSigLevel = Never\nDBPath = /tmp/side-db\n[extra]\nServer = %s\n' "$SIDE" > /tmp/side.conf; rm -rf side side-db; mkdir -p side side-db; pacman --config /tmp/side.conf -Sy >/dev/null 2>&1
  for p in ${LIBS//,/ }; do u=$(pacman --config /tmp/side.conf -Spdd "$p" | tail -1); curl -fsS --retry 3 "$u" | bsdtar -xkf - -C side usr/lib; done; cp -an side/usr/lib/*.so* /usr/lib/; ldconfig; }
for b in /usr/bin/Hyprland /usr/bin/hyprctl; do ldd $b | grep "not found"; done; true
S
scp $O -P 2222 swap.sh omarchy@127.0.0.1:hunt/; vm touch hunt/quick
HYPR="hyprland aquamarine hyprutils hyprlang hyprgraphics hyprcursor hyprwire hyprtoolkit hyprland-guiutils xdg-desktop-portal-hyprland"
again() { # boots the machine anew, with what is installed now
  was=$(vm cat /proc/sys/kernel/random/boot_id); vm 'echo omarchy | sudo -S systemctl reboot' 2>/dev/null; sleep 6
  for i in $(seq 60); do now=$(vm cat /proc/sys/kernel/random/boot_id 2>/dev/null); [ -n "$now" ] && [ "$now" != "$was" ] && break; sleep 2; done
  for i in $(seq 30); do vm 'systemctl --user show-environment | grep -q ^HYPRLAND_INSTANCE_SIGNATURE=' && break; sleep 2; done; sleep 12
  vm 'systemctl --user show-environment | grep ^HYPRLAND_INSTANCE; systemd-run --user --quiet --collect --wait omarchy-toggle-idle stay-awake'; }
put() { REPO=$1; shift; vm "echo omarchy | sudo -S REPO=$REPO SIDE=$SIDE LIBS=$LIBS bash hunt/swap.sh $*"; }
n=0
while read -r name repo srv pk SIDE LIBS more; do
  [ $SECONDS -gt 1950 ] && { echo "no time left for $name"; continue; }
  echo "=== $name, at $SECONDS s"
  if [ "$repo" != - ]; then put "$repo" "$srv" $( [ "$pk" = hypr ] && echo "$HYPR" || echo "$pk" | tr , ' ') </dev/null
    [ -n "$more" ] && vm "echo omarchy | sudo -S pacman -Udd --noconfirm --overwrite '*' $more 2>&1 | grep -iE 'error|downgrad|install' | head" </dev/null
    again </dev/null; fi; vm "journalctl -b --no-pager | grep -iE 'hyprland|sddm|uwsm' | tail -5; pgrep -a Hyprland" </dev/null
  vm 'rm -f res/steps.txt' </dev/null; go vm_old.py "$name.txt" 800 </dev/null; cat "$OUT/$name.txt"
  vm 'echo "-- last steps"; tail -8 res/steps.txt; echo "-- crashes"; pgrep -a Hyprland; coredumpctl list --no-pager 2>/dev/null | tail -5; coredumpctl info --no-pager 2>/dev/null | grep -v "^ *Module" | head -60; echo "-- journal"; journalctl -b --no-pager | grep -v "sshd\|session" | grep -iE "hypr|core|segf|kill|oom|sddm|user@" | tail -30; ls -t ~/.cache/hyprland ~/.local/state/hyprland 2>/dev/null | head; echo "-- hyprland.log"; tail -25 $XDG_RUNTIME_DIR/hypr/*/hyprland.log | cut -c1-200' </dev/null | cut -c1-260 | tee "$OUT/$name-after.txt"
done < hunt/list
scp $O -P 2222 -r omarchy@127.0.0.1:res/. "$OUT/"; vm 'journalctl --user -b --no-pager | tail -300' > "$OUT/journal.txt"
true
