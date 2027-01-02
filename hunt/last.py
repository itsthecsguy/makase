"""Shut down in 1 minute, for real, with the box closed."""
exec(open("fix8.py").read().rsplit('if __name__ ==', 1)[0])
if not (PLUG / "bin/makase").exists(): first_time()
t0, s, c = typed("shut down in 1 minute"); n, t, ok = enter(t0); put_away(); print("set", timers(), ok, "Enter x", n, time.strftime("%H:%M:%S"), flush=True); os.sync()
