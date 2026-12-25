#!/usr/bin/env python3
"""Tests of the training scripts that need no GPU, no box and no libraries.

    python3 tests/train/test_train.py

Each script is copied to a scratch folder with stand-ins for what it calls.
"""
import collections
import importlib.util
import json
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
import time
import types
import unittest
from pathlib import Path

root = Path(__file__).resolve().parent.parent.parent
train = root / "train"
sys.path.insert(0, str(train))
sys.dont_write_bytecode = True

import cut_vocab  # noqa: E402
import hints  # noqa: E402
import plain  # noqa: E402
import wire  # noqa: E402


def load(path, **stand_ins):
    """Runs one script as a module, with these modules in place of the real ones."""
    kept = {name: sys.modules.get(name) for name in stand_ins}
    sys.modules.update(stand_ins)
    try:
        spec = importlib.util.spec_from_file_location("loaded", path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module
    finally:
        for name, module in kept.items():
            sys.modules.pop(name) if module is None else sys.modules.update({name: module})


class Union(unittest.TestCase):
    def kept(self, requests):
        """The requests union.py keeps when each one's answer is a terminal program."""
        with tempfile.TemporaryDirectory() as scratch:
            work = Path(scratch) / "train"
            shutil.copytree(train, work, ignore=shutil.ignore_patterns("data", "__pycache__", "monitor"))
            shutil.copytree(root / "tests/fixtures", Path(scratch) / "tests/fixtures")
            (work / "data").mkdir()
            answer = wire.render({"type": "bind", "keys": "SUPER + G", "label": "Foo", "target": {"kind": "tui", "value": "foo"}})
            row = json.dumps({"request": "hello", "answer": answer, "key": "x"}) + "\n"
            for name in ("val", "train", "verified"):
                (work / f"data/{name}.jsonl").write_text(row)
            (work / "data/train-aug.jsonl").write_text("".join(json.dumps({"request": text, "answer": answer}) + "\n" for text in requests))
            (work / "build.py").write_text("import shutil\nfor name in ('train', 'val'): shutil.copy('data/verified.jsonl', f'data/{name}.jsonl')\n")
            (work / "rare.py").write_text("open('data/train-aug.jsonl', 'w')\n")
            (work / "remind.py").write_text("import sys\nopen(sys.argv[3], 'w')\n")
            subprocess.run([sys.executable, "union.py", "21"], cwd=work, check=True, capture_output=True)
            return [json.loads(line)["request"] for line in (work / "data/union.jsonl").read_text().splitlines()]

    def test_a_terminal_word_is_what_the_binary_says_it_is(self):
        requests = [f"super g opens {rest}" for rest in (
            "foo in a terminal", "foo from the commandline", "foo from the command-line", "foo on the command line", "the foo tui", "foo-cli", "the foo console",
            "foo in a shell", "the cli-tool foo", "foo", "foo at my command, line by line", "the client foo", "FOO IN THE TERMINAL",
        )]
        kept = self.kept(requests)
        self.assertEqual(kept, [text for text in requests if hints.says_terminal(text)])
        self.assertIn("super g opens foo from the commandline", kept)
        self.assertNotIn("super g opens the cli-tool foo", kept)


class CutVocab(unittest.TestCase):
    def test_a_control_token_that_is_only_among_the_added(self):
        vocab = {"a": 0, "b": 1, "c": 2, "ab": 3, "bc": 4, "abc": 5}
        merges = [("a", "b"), ("b", "c"), ("ab", "c")]
        added = {6: "<end>"}
        for counts in ({6: 9, 5: 3}, {6: 1}, {5: 3, 6: 1}, {}):
            for target in (4, 5, 6, 7):
                with self.subTest(counts=counts, target=target):
                    ids, _ = cut_vocab.choose(vocab, merges, added, [], counts, target)
                    self.assertEqual(len(ids), target)
                    self.assertIn(6, ids)
        ids, how = cut_vocab.choose(vocab, merges, added, [6, 5], {}, 6)
        self.assertEqual((ids, how["needed"]), ([0, 1, 2, 3, 5, 6], 6))
        cut, new = cut_vocab.cut_tokenizer({"added_tokens": [{"id": 6, "content": "<end>"}], "model": {"vocab": vocab, "merges": [list(m) for m in merges]}}, ids)
        self.assertEqual(cut["added_tokens"][0]["id"], new[6])
        cut_vocab.self_test()


class Monitor(unittest.TestCase):
    LOG = """1000 training rows, 50 validation rows, longest 90 tokens
{steps}
== step 200 val loss 0.1000 exact 0.9000
saved runs/a/hf
== a testset
MISS 'dim it'
     want ["x"]
     got  {{"y": 1}}
{score}
== a testset2, 4-bit
{score}
TRAIN_DONE
"""

    def run_of(self, steps, score):
        with tempfile.TemporaryDirectory() as scratch:
            (Path(scratch) / "logs").mkdir()
            (Path(scratch) / "logs/train-a.log").write_text(self.LOG.format(steps=steps, score=score))
            out = subprocess.run([sys.executable, str(train / "monitor/collect.py"), scratch], capture_output=True, text=True, check=True).stdout
        return json.loads(out.removeprefix("MAKASE_JSON "))["runs"][0]

    def test_the_scores_eval_prints_are_read(self):
        kinds = {"bind.launch": {"rows": 3, "exact": 0.6667, "action": 1.0}, "cmd": {"rows": 7, "exact": 1.0, "action": 1.0}}
        score = {"rows": 10, "exact": 0.9, "action": 1.0, "by_kind": kinds, "prompt_ms": 1.0, "decode_ms": 2.0, "output_tokens": 9.0}
        for indent in (1, 2, None):
            with self.subTest(indent=indent):
                run = self.run_of("step 50/200 loss 0.5000 10s", json.dumps(score, indent=indent))
                self.assertEqual([e["name"] for e in run["evals"]], ["testset", "testset2, 4-bit"])
                for read in run["evals"]:
                    self.assertEqual((read["rows"], read["exact"], read["action"]), (10, 0.9, 1.0))
                    # The page wants [rows, share] for each kind.
                    self.assertEqual(read["by_kind"], {"bind.launch": [3, 0.6667], "cmd": [7, 1.0]})
                self.assertTrue(run["done"] and run["saved"])
                self.assertIsNone(run["error"])

    def test_a_score_on_one_line_with_its_kinds_after_it_is_still_read(self):
        run = self.run_of("step 50/200 loss 0.5000 10s", """{"rows": 10, "exact": 0.9} {'cmd': (7, 1.0), 'ask': 0.5}""")
        self.assertEqual(run["evals"][0]["by_kind"], {"cmd": [7, 1.0], "ask": [None, 0.5]})

    def test_a_score_that_was_cut_off_is_left_out(self):
        run = self.run_of("step 50/200 loss 0.5000 10s", '{\n "rows": 10,')
        self.assertEqual(run["evals"], [])
        self.assertTrue(run["done"])

    def test_the_steps_of_both_trainers_are_read(self):
        run = self.run_of("step 50/200 loss 0.5000 10s\nstep 100/200 loss 0.4000 ce 0.3000 kl 0.1000 20s\nstep 150/200 loss nan 30s\nstep 200/200 loss nan ce nan kl inf 40s\nstep 9 of the plan", "{}")
        self.assertEqual(run["steps"], [[50, 0.5, 10], [100, 0.4, 20], [150, None, 30], [200, None, 40]])
        self.assertEqual(run["total"], 200)
        self.assertEqual(run["val"], [[200, 0.1, 0.9]])
        # As the two scripts write them today.
        for name in ("finetune.py", "distill.py"):
            line = re.search(r'print\(f"(step \{step\}[^"]*)"', (train / name).read_text()).group(1)
            line = re.sub(r"\{[^}]*\.4f\}", "0.2500", re.sub(r"\{[^}]*\.0f\}", "12", line)).replace("{step}", "50").replace("{total}", "80").replace("{steps}", "80")
            self.assertEqual(self.run_of(line, "{}")["steps"], [[50, 0.25, 12]], line)

    def polls(self, answers, asked_ago):
        """How often the box is asked in ten rounds of the loop."""
        server = load(train / "monitor/server.py")
        calls = []

        class Stop(Exception):
            pass

        def collect():
            calls.append(1)
            if not answers:
                raise RuntimeError("the box is away")
            return {"now": 0, "machine": {}}

        rounds = iter(range(9))

        def sleep(_):
            if next(rounds, None) is None:
                raise Stop

        server.collect, server.asked = collect, time.time() - asked_ago
        server.time = types.SimpleNamespace(time=time.time, sleep=sleep)
        self.assertRaises(Stop, server.poll)
        return len(calls)

    def test_polling_stops_when_nobody_looks(self):
        for answers in (True, False):
            with self.subTest(answers=answers):
                self.assertEqual(self.polls(answers, 1000), 0)
                self.assertEqual(self.polls(answers, 1), 10)


class Soup(unittest.TestCase):
    def test_the_rows_go_where_the_model_is(self):
        moved = []

        class Rows:
            shape = (2, 3)

            def to(self, where):
                moved.append(where)
                return self

            def cuda(self):
                raise AssertionError("no CUDA here")

        torch = types.SimpleNamespace(no_grad=lambda: lambda fn: fn)
        finetune = load(train / "finetune.py", torch=torch, transformers=types.SimpleNamespace(AutoModelForCausalLM=None, AutoTokenizer=None))

        class Reached(Exception):
            pass

        def answer_logits(*_):
            raise Reached

        finetune.batches, finetune.answer_logits = lambda *_: [(Rows(), Rows(), Rows())], answer_logits
        for device in ("cpu", "cuda:0"):
            moved.clear()
            model = types.SimpleNamespace(eval=lambda: None, train=lambda: None, parameters=lambda: iter([types.SimpleNamespace(device=device)]))
            self.assertRaises(Reached, finetune.evaluate, model, [], 2, 0)
            self.assertEqual(moved, [device] * 3)


class Plain(unittest.TestCase):
    def rows(self, seed):
        return list(plain.rows(random.Random(seed), set()))

    def test_a_background_has_one_answer(self):
        for seed in (11, 12, 13, 21, 22, 23):
            answers = collections.defaultdict(set)
            for key, text, answer in self.rows(seed):
                if key == "typed.bg":
                    answers[text.lower()].add(answer)
            self.assertEqual([text for text, all_of in answers.items() if len(all_of) > 1], [], seed)

    def test_please_is_said_once(self):
        for seed in (11, 12, 13, 21, 22, 23):
            for key, text, _ in self.rows(seed):
                # Two remaps in one request may each have their own.
                if not key.startswith("typed."):
                    self.assertLess(text.lower().split().count("please"), 2, text)
                    self.assertNotRegex(text, "acman -s")


if __name__ == "__main__":
    unittest.main()
