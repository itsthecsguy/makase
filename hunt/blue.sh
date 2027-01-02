# Two Bluetooth controllers of the test program, and one of them paired with the other.
[ -f btvirt ] || { echo "no btvirt"; exit 0; }
chmod +x btvirt; root() { echo omarchy | sudo -S -p '' "$@"; }
root modprobe hci_vhci; ls -l /dev/vhci
root systemd-run --quiet --unit=btvirt "$PWD/btvirt" -l2; sleep 2; root systemctl start bluetooth; sleep 3
rfkill list; bluetoothctl list
mapfile -t all < <(bluetoothctl list | awk '{print $2}'); a=${all[0]}; b=${all[1]}
[ -n "$b" ] || { echo "not two controllers"; root journalctl -u btvirt -u bluetooth --no-pager | tail -20; exit 0; }
( echo "agent NoInputNoOutput"; sleep 1; echo default-agent; sleep 1
  for one in "$b" "$a"; do echo "select $one"; sleep 1; echo "power on"; sleep 2; done
  echo "select $b"; sleep 1; echo 'system-alias JBL Flip 6'; sleep 1; echo "pairable on"; sleep 1; echo "discoverable on"; sleep 1; echo "advertise on"; sleep 2
  echo "select $a"; sleep 1; echo "pairable on"; sleep 1; echo "scan on"; sleep 8; echo "devices"; echo "pair $b"; sleep 3; echo yes; sleep 6; echo "trust $b"; sleep 1; echo "scan off"; sleep 1; echo "info $b"; sleep 1; echo quit ) | timeout 60 bluetoothctl 2>&1 | tail -60 | cut -c1-160
bluetoothctl devices Paired
