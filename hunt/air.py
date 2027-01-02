"""Three Wi-Fi cards of the kernel's own test driver. Two of them are access points, with a small address server."""
import os, socket, struct, subprocess, sys, time
def sh(c): r = subprocess.run(c, shell=True, capture_output=True, text=True); return (r.stdout + r.stderr).strip()
DIR = "/run/air"; os.makedirs(DIR, exist_ok=True)
open("/etc/NetworkManager/conf.d/99-air.conf", "w").write("[keyfile]\nunmanaged-devices=mac:02:00:00:00:01:00;mac:02:00:00:00:02:00;mac:02:00:00:00:03:00\n")
print(sh("nmcli general reload; uname -r; modprobe mac80211_hwsim radios=4; sleep 3; ls /sys/class/ieee80211; cat /etc/NetworkManager/conf.d/*.conf | grep -v '^#'"))
def name(mac):
    for n in os.listdir("/sys/class/net"):
        if open(f"/sys/class/net/{n}/address").read().strip() == mac: return n
def serve(dev, net):
    """Just enough of an address server."""
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.setsockopt(socket.SOL_SOCKET, 25, dev.encode()); s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1); s.bind(("", 67))
    me, you = (socket.inet_aton(f"{net}.{n}") for n in (1, 50))
    while True:
        d = s.recv(2048); o, kind = d[240:], 0
        while o and o[0] != 255:
            if o[0] == 0: o = o[1:]; continue
            if o[0] == 53: kind = o[2]
            o = o[2 + o[1]:]
        if kind not in (1, 3): continue
        r = struct.pack("!BBBB4sHH4s4s4s4s", 2, 1, 6, 0, d[4:8], 0, 0x8000, b"\0" * 4, you, me, b"\0" * 4) + d[28:44] + b"\0" * 192 + b"\x63\x82\x53\x63"
        r += bytes([53, 1, 2 if kind == 1 else 5, 54, 4]) + me + bytes([51, 4]) + struct.pack("!I", 3600) + bytes([1, 4, 255, 255, 255, 0, 255])
        s.sendto(r, ("255.255.255.255", 68))
for n, (ssid, key, freq) in enumerate((("Office", "a made up key", 2412), ("Cafe Luna", "a made up key", 2437), ("Free Library", None, 2462)), 1):
    dev = name(f"02:00:00:00:0{n}:00"); print(ssid, dev)
    if not dev: sys.exit("no test card")
    how = f'psk="{key}"\n key_mgmt=WPA-PSK' if key else "key_mgmt=NONE"
    open(f"{DIR}/{n}.conf", "w").write(f'network={{\n ssid="{ssid}"\n mode=2\n frequency={freq}\n {how}\n}}\n')
    print(sh(f"ip addr add 10.9.{n}.1/24 dev {dev}; ip link set {dev} up; wpa_supplicant -B -i {dev} -c {DIR}/{n}.conf -f {DIR}/{n}.log"))
    if not os.fork():
        os.setsid(); z = os.open("/dev/null", os.O_RDWR); [os.dup2(z, f) for f in (0, 1, 2)]; serve(dev, f"10.9.{n}")
    if key:
        print(sh(f"nmcli connection add type wifi con-name '{ssid}' ssid '{ssid}' autoconnect no wifi-sec.key-mgmt wpa-psk wifi-sec.psk '{key}'"))
time.sleep(6); print(sh("nmcli device; nmcli device wifi rescan; sleep 4; nmcli device wifi list; nmcli -w 30 connection up Office; ip -4 -br addr; nmcli device disconnect $(nmcli -t -f DEVICE,TYPE,STATE device | grep ':wifi:connected' | head -1 | cut -d: -f1)"))
