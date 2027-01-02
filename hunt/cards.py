"""Asks for each new card in words, applies it, looks at the computer, undoes it, and looks again."""
import json, shutil
from lib import *
M = str(HOME / "rig/makase")
keys = Keys()
def makase(*a):
    r = subprocess.run([M, *a], capture_output=True, text=True, timeout=90)
    try: return json.loads(r.stdout.strip().splitlines()[-1])
    except Exception: return {"raw": (r.stdout + r.stderr)[:400]}
def windows():
    c = json.loads(sh("hyprctl clients -j") or "[]")
    return [f"{w['class']}: {w['title']}"[:80] for w in c]
def layers():
    return sorted({l["namespace"] for m in json.loads(sh("hyprctl layers -j") or "{}").values() for v in m["levels"].values() for l in v if l.get("mapped", True)})
def running(word): return [l[:130] for l in sh(f"pgrep -af '{word}'").splitlines() if "pgrep" not in l and "rig/makase" not in l][:3]
def clean():
    sh("omarchy menu close; omarchy-shell shell hideAll"); keys.tap("ESC"); time.sleep(.3); keys.tap("ESC")
    for a in [c["address"] for c in json.loads(sh("hyprctl clients -j") or "[]")]: sh(f"hyprctl dispatch 'hl.dsp.window.close({{window=\"address:{a}\"}})'")
    sh("pkill -x foot; pkill -x alacritty; pkill -x ghostty; pkill -x kitty"); time.sleep(.7)
def ask(text):
    a = makase("ask", text); return a, a.get("event") or a.get("type") or ("proposal" if a.get("id") else "other")
def short(a): return {k: a[k] for k in ("card", "tier", "summary", "about", "message", "answer", "text", "raw", "detail") if a.get(k)}
def look(how): return sh(how)
def change(text, how):
    """It changes something, and undo puts it back."""
    was = look(how); a, _ = ask(text)
    if not a.get("id"): print(f"- {text!r}: no plan | {short(a)}", flush=True); return
    d = makase("apply", a["id"]); time.sleep(1); mid = look(how); u = makase("undo"); time.sleep(1); end = look(how)
    print(f"- {text!r}: {was!r} -> {mid!r} -> {end!r} | changed {mid != was} back {end == was} | {short(a)} | {json.dumps(d)[:200]} | {json.dumps(u)[:200]}", flush=True)
def opens(text, word, wait=3, then=None):
    """It opens something of Omarchy. What opens, and what undo says."""
    had = windows(), layers(); a, _ = ask(text)
    if not a.get("id"): print(f"- {text!r}: no plan | {short(a)}", flush=True); return
    d = makase("apply", a["id"]); time.sleep(wait)
    new = [w for w in windows() if w not in had[0]], [l for l in layers() if l not in had[1]]
    run = running(word) if word else []
    more = then() if then else ""
    u = makase("undo"); clean()
    print(f"- {text!r}: windows {new[0]} layers {new[1]} running {run} {more} | {short(a)} | {json.dumps(d)[:160]} | {json.dumps(u)[:220]}", flush=True)
def says(text): a, _ = ask(text); print(f"- {text!r}: {json.dumps(a)[:330]}", flush=True)

print("first answer", makase("ask", "what channel am i on")); clean()
def mark(name): print("##", name, flush=True)
def root(c): return sh(f"echo omarchy | sudo -S -p '' sh -c {json.dumps(c)} 2>&1")
wifi = "nmcli -t -f NAME,TYPE,DEVICE connection show --active | grep wireless | cut -d: -f1"
saved = "nmcli -t -f NAME,TYPE connection show | grep wireless | cut -d: -f1 | sort | tr '\\n' ' '"
wired = "nmcli -t -f DEVICE,TYPE,STATE device | grep ':ethernet:'"
def join(name): sh(f"nmcli -w 30 connection up '{name}'"); time.sleep(1)
mark("questions on a wired computer")
for q in ("am i plugged in with a cable", "what vpns do i have", "is tailscale connected", "what is the address of my router", "what is my mac address", "which wifi networks are saved", "what wifi networks are around", "which bluetooth devices are paired"): says(q)
mark("wifi")
sh("nmcli device wifi rescan"); time.sleep(4)
print("in range:", sh("nmcli -t -f SSID,SECURITY,IN-USE device wifi list"), "| saved:", sh(saved), flush=True)
join("Office"); print("on", sh(wifi), flush=True)
says("which wifi networks are saved"); says("what wifi networks are around"); says("what wifi am i on")
change("join the wifi network cafe luna", wifi)
change("switch to cafe luna", wifi)
says("join the wifi network office")
change("disconnect from this wifi network", wifi)
change("disconnect from office", wifi)
says("disconnect from cafe luna")
change("connect to the wifi free library", wifi)
print("saved after it:", sh(saved), flush=True)
opens("join the wifi network zebra77", "")
join("Office")
change("keep wifi on 5 ghz", "omarchy network band")
change("keep wifi on 2.4 ghz", "omarchy network band")
change("let wifi pick the band by itself", "omarchy network band")
opens("show the qr code for this wifi", "")
opens("open the wifi login page", "captive")
change("forget the wifi network cafe luna", saved)
change("forget this wifi network", saved + "; " + wifi)
change("toggle wifi", "nmcli radio wifi"); sh("nmcli radio wifi on")
change("toggle wifi", "nmcli radio wifi")
mark("dns")
dns = "omarchy dns; cat /etc/NetworkManager/conf.d/20-omarchy-dns.conf 2>/dev/null"
change("use cloudflare dns", dns); change("use google dns", dns); sh("omarchy dns Google"); change("use the dns of my router", dns); sh("omarchy dns DHCP")
opens("type my own dns servers", "")
mark("cable")
says("am i plugged in with a cable")
change("turn ethernet off", wired)
sh("nmcli device disconnect $(" + wired + " | head -1 | cut -d: -f1)"); change("turn ethernet on", wired)
sh("nmcli -w 30 device connect $(" + wired + " | head -1 | cut -d: -f1)"); print(sh(wired), flush=True)
mark("vpn")
says("connect to my vpn")
key = sh("head -c 32 /dev/urandom | base64")
for n, name in enumerate(("work", "home lab")):
    print(sh(f"nmcli connection add type wireguard con-name '{name}' ifname wg{n} autoconnect no wireguard.private-key {key} ipv4.method manual ipv4.addresses 10.77.{n}.2/24 2>&1"), flush=True)
    if n == 0: change("connect to my vpn", "nmcli -t -f NAME,TYPE connection show --active | grep wireguard")
says("connect to my vpn"); says("what vpns do i have")
change("connect to the work vpn", "nmcli -t -f NAME,TYPE connection show --active | grep wireguard")
change("turn on the home lab vpn", "nmcli -t -f NAME,TYPE connection show --active | grep wireguard")
mark("tailscale, with a program that stands in for it")
says("turn on tailscale")
(HOME / "rig/tailscale").write_text("""#!/bin/bash
f=/tmp/tail; case "$1" in
up) echo Running > $f ;; down) echo Stopped > $f ;;
*) printf '{"BackendState":"%s","Self":{"HostName":"rig","TailscaleIPs":["100.64.0.2"]}}' "$(cat $f 2>/dev/null || echo Stopped)" ;; esac
"""); sh("chmod +x ~/rig/tailscale"); root("cp /home/omarchy/rig/tailscale /usr/local/bin/")
change("turn on tailscale", "cat /tmp/tail"); sh("tailscale up"); says("is tailscale connected"); change("disconnect tailscale", "cat /tmp/tail")
opens("open the tailscale panel", ""); root("rm /usr/local/bin/tailscale")
mark("bluetooth")
dev = "bluetoothctl devices Connected | sort -u"; pair = "bluetoothctl devices Paired | sort -u"
print("controllers:", sh("bluetoothctl list"), "| paired:", sh(pair), "| connected:", sh(dev), "|", sh("ls /sys/class/bluetooth"), flush=True)
says("which bluetooth devices are paired"); says("what bluetooth devices are connected")
change("toggle bluetooth", "omarchy bluetooth power is-on && echo on || echo off"); sh("omarchy bluetooth power on"); time.sleep(3)
change("scan for bluetooth devices for 5 seconds", "omarchy bluetooth power is-on && echo on || echo off")
opens("connect my zebra77 headphones", "")
change("connect the jbl flip 6", dev)
name = sh("bluetoothctl devices Paired | head -1 | cut -d' ' -f2")
print("by hand:", sh(f"timeout 20 bluetoothctl connect {name} 2>&1 | tail -3"), "|", sh(dev), flush=True); time.sleep(2)
change("disconnect the jbl flip 6", dev)
change("disconnect all bluetooth devices", dev)
change("forget the jbl flip 6", pair)
print("stderr of the journal:", sh("journalctl --user -b --no-pager | grep -i makase | tail -5"))
