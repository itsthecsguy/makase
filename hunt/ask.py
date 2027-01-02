"""ask.py <binary> <model> <requests, one a line> <out>: what each request gets on the stand-in desktop, with the switches both ways."""
import importlib.util, json, subprocess, sys, tempfile
from pathlib import Path
binary, model, asked, out = (str(Path(one).resolve()) for one in sys.argv[1:])
spec = importlib.util.spec_from_file_location("everyday", Path.cwd() / "tools/everyday.py")
everyday = importlib.util.module_from_spec(spec); spec.loader.exec_module(everyday)
requests = [line for line in Path(asked).read_text().splitlines() if line.strip()]
with tempfile.TemporaryDirectory() as folder, open(out, "w") as to:
    work = Path(folder); env = everyday.desktop(work); env["MAKASE_MODEL"] = model
    subprocess.run([binary, "cards"], capture_output=True, env=env)
    got = {}
    for now in "ab":
        (work / "state").write_text(now); session = everyday.Session(binary, env)
        for n, request in enumerate(requests): got[n, now] = session.ask(request)
        session.close()
    for n, request in enumerate(requests):
        row = {"request": request}
        for now in "ab":
            event, actions = got[n, now]
            row[now] = {"event": event["event"], "card": event.get("card"), "warned": bool(event.get("unsure")), "once": bool(event.get("once")), "said": event.get("text") or event.get("reason") or event.get("message"), "actions": actions}
        if row["a"] == row["b"]: del row["b"]
        to.write(json.dumps(row, ensure_ascii=False) + "\n")
print(len(requests), "requests answered")
