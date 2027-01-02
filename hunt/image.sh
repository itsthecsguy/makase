# Omarchy 4.5.0 from its installer image, set up for one user the way the installer does it.
(sudo apt-get install -y -qq zstd btrfs-progs) >/dev/null 2>&1
t=$SECONDS; aria2c --quiet -x 16 -s 16 -d "$vm" -o a.iso https://iso.omarchy.org/omarchy-4.5.0-x86.iso; echo "5d6288bc57f96f6231719830457582c846a2291985201c36a9a7d1216978b00f  $vm/a.iso" | sha256sum -c - || exit 1
mkdir -p "$vm"/{m,r,k}; K="$vm/k"; sudo mount -o loop,ro "$vm/a.iso" "$vm/m"; zstd -d -q -o "$vm/disk.img" "$vm/m/arch/x86_64/omarchy-root.img.zst"; chmod u+w "$vm/disk.img"; truncate -s 30G "$vm/disk.img"
sudo mount -o loop,ro "$vm/m/arch/x86_64/airootfs.sfs" "$vm/r"; echo "unpacked after $((SECONDS-t)) s"
sudo mount -o loop "$vm/disk.img" "$K" || { dmesg | tail -5; exit 1; }; sudo btrfs property set "$K/omarchy-root" ro false; sudo btrfs filesystem resize max "$K" | tail -1; sudo umount "$K"; sudo mount -o loop,subvol=omarchy-root "$vm/disk.img" "$K"; df -h "$K" | tail -1
for d in proc sys dev dev/pts run; do sudo mkdir -p "$K/$d"; sudo mount --bind "/$d" "$K/$d"; done; sudo umount "$K/run"; sudo mount -t tmpfs tmpfs "$K/run"
sudo mkdir -p "$K/var/cache/omarchy/mirror/offline"; sudo mount --bind "$vm/r/var/cache/omarchy/mirror/offline" "$K/var/cache/omarchy/mirror/offline"; sudo cp "$K/etc/pacman.conf" "$vm/pacman.was"; sudo cp "$vm/r/etc/pacman.conf" "$K/etc/pacman.conf"
C() { sudo env -i PATH=/usr/local/bin:/usr/bin:/usr/sbin:/usr/share/omarchy/bin TERM=dumb LANG=C.UTF-8 chroot "$@"; }
sudo tee "$K/etc/hostname" <<< rig > /dev/null; C "$K" ln -sf /usr/share/zoneinfo/UTC /etc/localtime; C "$K" sh -c 'echo "en_US.UTF-8 UTF-8" > /etc/locale.gen; locale-gen >/dev/null; echo LANG=en_US.UTF-8 > /etc/locale.conf'
C "$K" useradd -m -u 1000 -G wheel -s /bin/bash omarchy; C "$K" sh -c 'echo omarchy:omarchy | chpasswd; echo "%wheel ALL=(ALL:ALL) ALL" > /etc/sudoers.d/10-wheel; chmod 440 /etc/sudoers.d/10-wheel'
E="OMARCHY_PATH=/usr/share/omarchy OMARCHY_INSTALL=/usr/share/omarchy/install OMARCHY_INSTALL_USER=omarchy OMARCHY_MIRROR=stable OMARCHY_RUNTIME_PACKAGE=omarchy OMARCHY_SETTINGS_PACKAGE=omarchy-settings OMARCHY_NVIM_PACKAGE=omarchy-nvim OMARCHY_INSTALL_LOG_FILE=/var/log/omarchy-install.log OMARCHY_LOG_TO_STDOUT=1 MISE_OFFLINE=1 OMARCHY_START_EPOCH=$(date +%s)"
sudo touch "$K/var/log/omarchy-install.log"; sudo chmod 666 "$K/var/log/omarchy-install.log"
C "$K" env $E "OMARCHY_START_TIME=2027-01-01 00:00:00" omarchy-apply-system --install-user omarchy --first-install > "$out/apply-system.txt" 2>&1; echo "system set up: $?"; tail -3 "$out/apply-system.txt"
C --userspec=1000:1000 --groups=1000,998 "$K" env $E "OMARCHY_START_TIME=2027-01-01 00:00:00" HOME=/home/omarchy USER=omarchy LOGNAME=omarchy SHELL=/bin/bash omarchy-provision-user --force --first-install > "$out/provision-user.txt" 2>&1; echo "user set up: $?"; tail -3 "$out/provision-user.txt"; sudo ls -A "$K/home/omarchy/.config" | tr '\n' ' '
sudo umount "$K/var/cache/omarchy/mirror/offline"; sudo cp "$vm/pacman.was" "$K/etc/pacman.conf"
echo "/dev/vda / btrfs rw,subvol=omarchy-root 0 0" | sudo tee "$K/etc/fstab" > /dev/null
sudo mkdir -p "$K/etc/sddm.conf.d" "$K/var/lib/sddm"; SE=$(sudo ls "$K/usr/share/wayland-sessions" "$K/usr/local/share/wayland-sessions" 2>/dev/null | grep -m1 -x omarchy.desktop || echo hyprland-uwsm.desktop); echo "session $SE"; printf "[Autologin]\nUser=omarchy\nSession=$SE\n" | sudo tee "$K/etc/sddm.conf.d/autologin.conf" > /dev/null; printf '[Theme]\nCurrent=omarchy\n\n[Users]\nRememberLastUser=true\nRememberLastSession=true\n' | sudo tee "$K/etc/sddm.conf.d/99-omarchy-login.conf" > /dev/null
C "$K" systemctl enable sddm.service sshd.service NetworkManager.service 2>&1 | tail -2; C "$K" systemctl disable ufw.service 2>&1 | tail -1; C "$K" systemctl set-default graphical.target
C "$K" ssh-keygen -A > /dev/null; sudo install -d -m 700 -o 1000 -g 1000 "$K/home/omarchy/.ssh"; sudo install -m 600 -o 1000 -g 1000 "$vm/key.pub" "$K/home/omarchy/.ssh/authorized_keys"
V=$(ls "$K/usr/lib/modules" | head -1); printf 'MODULES+=(virtio_blk virtio_pci virtio_gpu virtio_net btrfs)\n' | sudo tee "$K/etc/mkinitcpio.conf.d/zz-rig.conf" > /dev/null
C "$K" mkinitcpio -k "$V" -g /boot/rig.img -S autodetect,plymouth,encrypt,btrfs-overlayfs > "$out/initrd.txt" 2>&1; echo "initrd: $?"; tail -3 "$out/initrd.txt"
sudo cp "$K/boot/rig.img" "$vm/initrd"; sudo cp "$K/usr/lib/modules/$V/vmlinuz" "$vm/vmlinuz"; sudo chown "$USER" "$vm/initrd" "$vm/vmlinuz"; sudo ls "$K/usr/share/wayland-sessions"; cat "$K/usr/share/omarchy/version"
sync; sudo umount -R "$K" || { sudo lsof +D "$K" 2>/dev/null | head; sudo umount -lR "$K"; }; sudo umount "$vm/r" "$vm/m"; rm -f "$vm/a.iso"; echo "4.5 is ready after $((SECONDS-t)) s"
boot() { # smp mem
  sudo chmod 666 /dev/kvm
  sudo systemd-run --quiet --scope --uid="$(id -u)" --gid="$(id -g)" qemu-system-x86_64 -cpu host -enable-kvm -machine q35,accel=kvm -smp "$1" -m "$2" \
    -kernel "$vm/vmlinuz" -initrd "$vm/initrd" -append "root=/dev/vda rootflags=subvol=omarchy-root rootfstype=btrfs rw console=ttyS0 systemd.tty.term.console=dumb loglevel=4" \
    -drive "file=$vm/disk.img,format=raw,if=none,id=d0,cache=unsafe,discard=unmap" -device virtio-blk-pci,drive=d0 -serial "file:$vm/serial" \
    -device virtio-vga -device virtio-rng-pci -display none -monitor "unix:$vm/mon,server,nowait" \
    -netdev "user,id=n0,hostfwd=tcp:127.0.0.1:22022-:22" -device virtio-net-pci,netdev=n0 -pidfile "$vm/pid" -daemonize
}
