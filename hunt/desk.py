"""A stand-in desktop for timing. env(folder) gives the environment for one: the lists of a stock
Omarchy, no desktop behind it. Use it as `from desk import env` with this file beside your script.
env(folder, fonts=300, themes=60) makes long lists."""
import importlib.util, os
from pathlib import Path
def env(work, fonts=0, themes=0, slow=0.0):
    root = Path.cwd()
    spec = importlib.util.spec_from_file_location("bench", root / "tools/bench.py"); bench = importlib.util.module_from_spec(spec); spec.loader.exec_module(bench)
    e = bench.desktop(Path(work)); f = Path(work) / "fakebin"
    o = (f / "omarchy").read_text()
    o = o.replace('case "$*" in', (f"sleep {slow}\n" if slow else "") + 'case "$*" in\n  "toggle nightlight --status") echo \'{"enabled":false}\' ;;' +
      (("\n  \"font list\") cat \"%s\" ;;" % (Path(work) / "fonts")) if fonts else "") + (("\n  \"theme list\") cat \"%s\" ;;" % (Path(work) / "themes")) if themes else ""), 1)
    (f / "omarchy").write_text(o)
    fam = ["JetBrainsMono", "Hack", "FiraCode", "Iosevka", "CaskaydiaCove", "Meslo LG", "Ubuntu Mono", "RobotoMono", "SauceCodePro", "VictorMono", "Terminess", "Lilex", "Mononoki", "Noto Mono", "Overpass"]
    st = ["", " Light", " Medium", " SemiBold", " Thin", " ExtraLight", " Retina", " Propo", " Mono", " Mono Light", " Mono Medium", " Propo Light", " Propo Medium", " ExtraBold", " Condensed"]
    (Path(work) / "fonts").write_text("".join(sorted(f"{a} Nerd Font{b}{'' if n == 0 else ' ' + str(n)}\n" for n in range(9) for a in fam for b in st)[:fonts] and [x for x in sorted([f"{a} Nerd Font{b}{'' if n == 0 else ' ' + str(n)}\n" for n in range(9) for a in fam for b in st][:fonts])]))
    (Path(work) / "themes").write_text("".join(f"{a} {b}\n" for a in ["Tokyo", "Rose", "Ocean", "Forest", "Amber", "Slate", "Coral", "Lunar"] for b in ["Night", "Dawn", "Mist", "Storm", "Light", "Dusk", "Bloom", "Frost"])[:10**6] if not themes else "".join([f"{a} {b}\n" for a in ["Tokyo", "Rose", "Ocean", "Forest", "Amber", "Slate", "Coral", "Lunar"] for b in ["Night", "Dawn", "Mist", "Storm", "Light", "Dusk", "Bloom", "Frost"]][:themes]))
    (f / "hyprctl").write_text('#!/bin/sh\ncase "$1" in getoption) echo "{\\"option\\":\\"$2\\",\\"float\\":0.2,\\"set\\":true}";; esac\n')
    (f / "wpctl").write_text('#!/bin/sh\necho "Volume: 0.55"\n')
    for x in f.iterdir(): x.chmod(0o755)
    e["MAKASE_MODEL"] = os.environ["MODEL"]; return e
