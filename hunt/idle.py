from ways import *
enable(); keys = Keys(); begin = time.time(); names = list(WAYS)
D = lambda x: sh(f"hyprctl dispatch '{x}'")
def term(cls, body, more=""):
    return subprocess.Popen(f"exec foot -a {cls} {more} sh -c '{body}'", shell=True, stderr=subprocess.DEVNULL)
def switches():
    for i in range(16): D('hl.dsp.focus({ workspace = "%d" })' % (5 + i % 2)); time.sleep(.5)
say("mpv", sh("command -v mpv ffplay")); say(sh("hyprctl -j clients | jq -c '[.[]|{class,at,size}]'"))
def layers(): return sh("hyprctl -j layers | jq -c '[to_entries[]|.key as $m|.value.levels|to_entries[]|.key as $l|.value[]|select(.namespace|startswith(\"makase\"))|[$m,$l,.namespace,.w,.h]]'")
def round_(r, size=""):
    for n in names[r % 4:] + names[:r % 4]:
        put(n); restart(); time.sleep(14); sh("omarchy-shell notifications dismissAll"); time.sleep(2); D('hl.dsp.focus({ workspace = "4" })'); time.sleep(1)
        if r == 0 or size: say("  ", n, layers())
        if not size:
            note("nothing happens, never opened", n, over(40)); say("    ", n, [round(x, 2) for x in got["nothing happens, never opened"][n][-1]])
            if WAYS[n]:
                for _ in range(3): keys.chord("m"); time.sleep(.6); keys.type("bar left", .05); time.sleep(.5); keys.tap("ESC"); time.sleep(.6)
                time.sleep(4); note("nothing happens, after 3 openings", n, over(20))
        a = term("one", "while :; do seq 1 40; sleep .05; done"); time.sleep(2); note(size + "a terminal prints 20 pages a second", n, over(8))
        if r == 0 or size: say("      its window", sh("hyprctl -j clients | jq -c '[.[]|{class,size,at}]'"))
        a.kill(); time.sleep(1)
        a = term("dot", "while :; do printf \"\\r%s\" $(date +%N); sleep .03; done"); time.sleep(2); note(size + "one line changes 30 times a second", n, over(8)); a.kill(); time.sleep(1)
        note(size + "change of workspace, two a second, empty desktop", n, over(0, switches))
    say("round", r, size, round(time.time() - begin), "s")
for r in range(4):
    if time.time() - begin > 1150: break
    round_(r)
show()
say(sh("hyprctl eval 'hl.monitor({ output = \"Virtual-1\", mode = \"3840x2160\", position = \"auto\", scale = 2 })'"), sh("hyprctl -j monitors | jq -c '.[]|{width,height,scale}'")); time.sleep(3)
if time.time() - begin < 1400: round_(4, "4K, "); show()
sh("journalctl -t omarchy-shell --no-pager | tail -n 200 > out/shell.log")
