"""words.py <binary> <part> <parts>: tools/words-check.py with its long second reading split over several machines.
Every machine makes the same sentences and reads the phrases themselves. Of the changed ones each reads its share."""
import importlib.util, sys
from pathlib import Path
binary, part, parts = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
spec = importlib.util.spec_from_file_location("words_check", Path.cwd() / "tools/words-check.py")
check = importlib.util.module_from_spec(spec); spec.loader.exec_module(check)
whole, phrases = check.read, check.phrases
NOTHING = {"card": None, "actions": None, "which": None, "out": None, "evidence": None, "values": None}
def split(*given):
    calls = 0
    def read(binary, env, work, requests):
        nonlocal calls
        calls += 1
        if calls != 2: return whole(binary, env, work, requests)
        lines = [NOTHING] * len(requests)
        lines[part::parts] = whole(binary, env, work, requests[part::parts])
        print(f"part {part + 1} of {parts}: read {len(requests[part::parts])} of the {len(requests)} changed ones")
        return lines
    check.read = read
    return phrases(*given)
check.phrases = split
sys.argv = ["words-check.py", binary]
check.main()
