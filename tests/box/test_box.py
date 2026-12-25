#!/usr/bin/env python3
"""Types into the real text box and checks what it starts.

    pip install PySide6-Essentials==6.12.1
    python3 tests/box/test_box.py

plugin/ui/Makase.qml runs here in Qt itself, with stand-ins for the parts that
come from Quickshell and Omarchy. The keys are real key events. The test plays
the binary's part, so nothing is ever applied.
"""
import json
import os
import re
import sys
import tempfile
import time
import unittest
from pathlib import Path

os.environ["QT_QPA_PLATFORM"] = "offscreen"
os.environ["QT_QUICK_CONTROLS_STYLE"] = "Basic"
from PySide6.QtCore import Q_ARG, QEvent, QMetaObject, QObject, Qt, QUrl  # noqa: E402
from PySide6.QtGui import QGuiApplication, QKeyEvent  # noqa: E402
from PySide6.QtQuick import QQuickView  # noqa: E402
from PySide6.QtTest import QTest  # noqa: E402

here = Path(__file__).resolve().parent
app = QGuiApplication([])
# Long enough for a preview to be asked for, for a test that nothing was asked,
# and past the 400 ms a plan has to be on screen.
PAUSE, READ = 260, 520


def plain(value):
    return value.toVariant() if hasattr(value, "toVariant") else value


class Box:
    def __init__(self, folder):
        # The one line that needs a compiled Quickshell type.
        qml = (here.parent.parent / "plugin/ui/Makase.qml").read_text()
        line = '    WlrLayershell.namespace: "makase"\n'
        assert qml.count(line) == 1
        (Path(folder) / "Makase.qml").write_text(qml.replace(line, ""))
        self.view = QQuickView()
        self.view.engine().addImportPath(str(here / "stubs"))
        self.view.setSource(QUrl.fromLocalFile(str(Path(folder) / "Makase.qml")))
        assert not self.view.errors(), [error.toString() for error in self.view.errors()]
        self.view.resize(800, 600)
        self.view.show()
        self.view.requestActivate()
        self.root = self.view.rootObject()
        strings = next(child for child in self.root.findChildren(QObject) if child.metaObject().indexOfProperty("table") >= 0)
        strings.setProperty("table", json.loads((here.parent.parent / "plugin/i18n/en.json").read_text()))
        self.call("open", "")
        QTest.qWait(30)
        found = [child for child in self.root.findChildren(QObject) if child.metaObject().indexOfProperty("runs") >= 0]
        self.session = next(p for p in found if "session" in plain(p.property("command")))
        self.proc = next(p for p in found if p is not self.session)

    def call(self, name, value):
        QMetaObject.invokeMethod(self.root, name, Q_ARG("QVariant", value))

    def key(self, key, text="", repeat=False, down=True):
        app.sendEvent(self.view, QKeyEvent(QEvent.Type.KeyPress if down else QEvent.Type.KeyRelease, key, Qt.KeyboardModifier.NoModifier, text, repeat))

    def type(self, text):
        for letter in text:
            self.key(0, letter)
            self.key(0, letter, down=False)

    def previews(self, text, whole=None):
        """Types `text` and waits until the box has asked about what it holds then."""
        before = len(self.asked)
        self.type(text)
        self.asks(whole or text, before)

    def asks(self, text, before=0):
        """Waits for a request after the first `before`. A busy machine takes longer to get there."""
        for _ in range(1000):
            if len(self.asked) > before and self.asked[-1]["text"] == text:
                return
            QTest.qWait(10)
        raise AssertionError(f"the box never asked about {text!r}")

    def enter(self, key=Qt.Key.Key_Return):
        self.key(key, "\r")
        self.key(key, "\r", down=False)

    def hold_enter(self, repeats=40, key=Qt.Key.Key_Return):
        """Goes down once, waits as long as a keyboard does, then repeats for a second."""
        self.key(key, "\r")
        QTest.qWait(600)
        for _ in range(repeats):
            self.key(key, "\r", repeat=True)
            QTest.qWait(25)
        self.key(key, "\r", down=False)

    @property
    def asked(self):
        return [json.loads(line) for line in plain(self.session.property("sent")) or []]

    @property
    def ran(self):
        return plain(self.proc.property("runs")) or []

    def answer(self, tier="apply", id="ab12", **fields):
        event = {"event": "proposal", "id": id, "summary": "Lock the screen", "detail": "omarchy system lock", "tier": tier, "changed": False}
        self.call("handleSession", json.dumps({**event, **fields, "seq": self.asked[-1]["seq"]}))

    def finish(self, event):
        """The process that applies prints `event` and leaves."""
        self.proc.property("stdout").read.emit(json.dumps(event))
        self.leaves()

    def leaves(self):
        self.proc.setProperty("running", False)
        self.proc.exited.emit(0, 0)
        QTest.qWait(10)


class BoxTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.box = Box(folder.name)
        self.addCleanup(self.box.view.close)

    def previewed(self, tier, seen=READ):
        """A plan that came while typing, on screen for `seen` ms."""
        self.box.previews("lock it")
        self.box.answer(tier)
        QTest.qWait(seen)

    def requested(self, tier, seen=READ):
        """A plan that came after Enter, on screen for `seen` ms."""
        self.box.type("lock it")
        self.box.enter()
        self.assertEqual(self.box.asked[-1]["text"], "lock it")
        QTest.qWait(30)
        self.box.answer(tier)
        QTest.qWait(seen)

    def enters_at_once(self, show):
        """Has `show` put up a plan and presses Enter before it can be read. A
        busy machine can take longer than that, and then it starts over."""
        for _ in range(20):
            self.setUp()
            show()
            shown = self.see("planShownAt")
            self.box.enter()
            if time.time() * 1000 - shown < 390:
                return
        self.fail("no plan was on screen for less than 400 ms")

    def test_one_enter_applies_a_plain_change_that_was_on_screen(self):
        self.previewed("apply")
        self.assertEqual(self.box.ran, [])
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12"])

    def test_the_enter_on_the_number_pad_counts_too(self):
        self.previewed("apply")
        self.box.enter(Qt.Key.Key_Enter)
        self.assertEqual(self.box.ran, ["apply ab12"])

    def test_a_risky_change_takes_two(self):
        self.previewed("confirm")
        self.box.enter()
        self.assertEqual(self.box.ran, [])
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12"])

    def test_two_quick_taps_do_not_apply_a_risky_change(self):
        # No wait in between: it could be a long one on a busy machine.
        self.previewed("confirm")
        self.box.enter()
        self.box.enter()
        self.assertEqual(self.box.ran, [])
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12"])

    def test_a_held_enter_never_confirms(self):
        for key in (Qt.Key.Key_Return, Qt.Key.Key_Enter):
            with self.subTest(key=key):
                self.setUp()
                self.previewed("confirm")
                self.box.hold_enter(key=key)
                self.assertEqual(self.box.ran, [])

    def test_a_held_enter_after_typing_only_asks(self):
        for tier in ("apply", "confirm"):
            with self.subTest(tier=tier):
                self.setUp()
                self.box.type("lock it")
                self.box.key(Qt.Key.Key_Return, "\r")
                QTest.qWait(30)
                self.box.answer(tier)
                QTest.qWait(600)
                for _ in range(40):
                    self.box.key(Qt.Key.Key_Return, "\r", repeat=True)
                    QTest.qWait(25)
                self.assertEqual(self.box.ran, [])
                self.assertEqual(len(self.box.asked), 1)

    def test_a_plan_that_just_appeared_is_not_applied(self):
        for tier in ("apply", "confirm"):
            for how in (self.previewed, self.requested):
                with self.subTest(tier=tier, how=how.__name__):
                    self.enters_at_once(lambda: how(tier, seen=0))
                    self.assertEqual(self.box.ran, [])
                    QTest.qWait(READ)
                    self.box.enter()
                    self.assertEqual(self.box.ran, ["apply ab12"])

    def test_a_requested_plan_is_applied_by_the_next_enter(self):
        for tier in ("apply", "confirm"):
            with self.subTest(tier=tier):
                self.setUp()
                self.requested(tier)
                self.box.enter()
                self.assertEqual(self.box.ran, ["apply ab12"])

    def test_a_plan_that_changed_has_to_be_read_again(self):
        def changed():
            self.previewed("apply")
            self.box.enter()
            self.assertEqual(self.box.ran, ["apply ab12"])
            self.box.finish({"event": "proposal", "id": "cd34", "summary": "Lock", "detail": "", "tier": "apply", "changed": True})

        self.enters_at_once(changed)
        self.assertEqual(self.box.ran, ["apply ab12"])
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12", "apply cd34"])

    def test_editing_the_words_drops_the_plan(self):
        self.previewed("apply")
        self.box.type("x")
        self.box.enter()
        self.assertEqual(self.box.ran, [])
        self.assertEqual(self.box.asked[-1]["text"], "lock itx")

    def faint(self):
        """The plan for "lock it", with an "x" typed behind it since."""
        self.setUp()
        self.box.previews("lock it")
        self.box.answer(detail="omarchy system lock", replaces="Sleep", unsure="left", left="dim it")
        self.assertFalse(self.see("stale"))
        QTest.qWait(READ)
        self.box.previews("x", "lock itx")
        self.assertTrue(self.see("stale"))

    def test_a_faint_plan_is_never_applied(self):
        # The answer for the new words does not come at all.
        self.faint()
        for _ in range(3):
            self.box.enter()
            QTest.qWait(READ)
        self.assertEqual((self.box.ran, self.see("planId"), self.see("headline")), ([], "", "Working it out"))
        # Nothing is left of it beside "Working it out".
        self.assertEqual((self.see("detail"), self.see("replaces"), self.see("doubt"), self.see("hint")), ("", "", "", ""))
        # Before the box has asked about them.
        self.setUp()
        self.previewed("apply")
        self.box.type("x")
        self.box.enter()
        self.box.enter()
        self.assertEqual(self.box.ran, [])

    def test_a_faint_plan_stays_until_the_answer_is_in(self):
        said = ("headline", "detail", "replaces", "doubt")
        self.faint()
        before = [self.see(name) for name in said]
        self.assertEqual(before, ["Lock the screen", "omarchy system lock", "Replaces: Sleep", 'This plan leaves out "dim it".'])
        self.box.type("yz")
        self.box.asks("lock itxyz")
        # The version typed before this one was stopped. That is no answer.
        self.box.call("handleSession", json.dumps({"event": "skipped", "seq": self.box.asked[-1]["seq"] - 1}))
        self.box.call("handleSession", json.dumps({"event": "skipped", "seq": self.box.asked[-1]["seq"]}))
        self.assertEqual(([self.see(name) for name in said], self.see("stale")), (before, True))
        self.box.answer(id="ef56", summary="Gaps 12", detail="")
        self.assertEqual([self.see(name) for name in said], ["Gaps 12", "", "", ""])
        self.assertEqual((self.see("stale"), self.see("planId")), (False, "ef56"))

    def test_a_faint_plan_goes_when_no_plan_takes_its_place(self):
        def dies():
            self.box.session.setProperty("running", False)
            self.box.session.exited.emit(1, 0)

        def erased(left):
            for _ in range(len("lock itx") - left):
                self.box.key(Qt.Key.Key_Backspace)
            QTest.qWait(30)

        def undo():
            erased(0)
            self.box.type("undo")
            QTest.qWait(30)

        ways = {
            "question": lambda: self.reply({"event": "question", "text": "Which theme?"}),
            "handoff": lambda: self.reply({"event": "handoff", "reason": "No command for that."}),
            "error": lambda: self.reply({"event": "error", "message": "out of range"}),
            "no session": lambda: self.box.call("handleSession", json.dumps({"event": "error", "message": "no session"})),
            "dies": dies,
            "two letters": lambda: erased(2),
            "nothing": lambda: erased(0),
            "undo": undo,
        }
        for name, way in ways.items():
            with self.subTest(way=name):
                self.faint()
                way()
                self.assertEqual((self.see("phase"), self.see("headline"), self.see("detail"), self.see("doubt")), ("input", "", "", ""))
                self.assertEqual(self.box.ran, [])

    def test_enter_in_an_emptied_box_takes_the_faint_plan_away(self):
        for waits in (False, True):
            with self.subTest(waits=waits):
                self.setUp()
                self.previewed("apply")
                for _ in range(len("lock it")):
                    self.box.key(Qt.Key.Key_Backspace)
                if waits:
                    QTest.qWait(30)
                # Before the box has got round to what is left of the words.
                self.box.enter()
                QTest.qWait(30)
                self.assertEqual((self.see("phase"), self.see("headline"), self.see("detail"), self.box.ran), ("input", "", "", []))

    def test_a_new_plan_is_at_full_strength_for_as_long_as_it_has_to_be_read(self):
        self.faint()
        QTest.qWait(READ)
        self.assertAlmostEqual(self.see("strength"), 0.4)
        # One more key does not light it up again.
        self.box.type("y")
        self.assertAlmostEqual(self.see("strength"), 0.4)
        self.box.asks("lock itxy")
        self.box.answer(id="ef56", summary="Gaps 12")
        self.assertEqual(self.see("strength"), 1)
        QTest.qWait(READ)
        self.assertEqual(self.see("strength"), 1)

    def test_a_faint_plan_goes_when_typing_starts_no_session(self):
        self.previewed("apply")
        self.box.session.setProperty("running", False)
        self.box.session.exited.emit(1, 0)
        self.box.type("x")
        QTest.qWait(30)
        self.assertEqual((self.see("headline"), self.box.ran), ("", []))

    def test_only_what_came_while_typing_goes_faint(self):
        self.box.previews("is blur on")
        self.reply({"event": "question", "kind": "answer", "text": "Blur is on."})
        self.box.type("?")
        self.assertEqual((self.see("stale"), self.see("headline")), (True, "Blur is on."))
        # How a change ended is no longer news once the next one is typed.
        self.setUp()
        self.previewed("apply")
        self.box.enter()
        self.box.finish(self.DONE)
        self.box.type("g")
        self.assertEqual((self.see("stale"), self.see("headline")), (False, ""))

    def retyped(self, before="apply", between=lambda: None, **fields):
        """A plan that was read, a letter more, and the plan for those words."""
        self.setUp()
        self.previewed(before)
        self.box.previews("x", "lock itx")
        between()
        self.box.answer(**{"tier": before, "id": "ef56", **fields})

    def test_a_plan_that_says_something_else_has_to_be_read(self):
        for change in (
            {"summary": "Lock"},
            {"detail": "omarchy system suspend"},
            {"replaces": "Sleep"},
            {"shortcut": "SUPER CTRL + L"},
            {"tier": "confirm"},
        ):
            with self.subTest(change=change):
                self.enters_at_once(lambda: self.retyped(**change))
                self.assertEqual(self.box.ran, [])
        for change in ({"unsure": "guess"}, {"unsure": "left", "left": "dim it"}):
            with self.subTest(change=change):
                self.enters_at_once(lambda: self.retyped("confirm", **change))
                QTest.qWait(READ)
                self.assertEqual((self.box.ran, self.see("doubt") != ""), ([], True))

    def test_a_plan_that_was_gone_in_between_has_to_be_read_again(self):
        def gone():
            self.reply({"event": "handoff", "reason": "No command for that."})
            self.box.previews("y", "lock itxy")

        self.enters_at_once(lambda: self.retyped(between=gone))
        self.assertEqual(self.box.ran, [])

    def test_a_risky_plan_that_stayed_the_same_still_takes_two(self):
        self.retyped("confirm")
        self.box.enter()
        self.box.enter()
        self.assertEqual(self.box.ran, [])
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ef56"])
        # The first Enter was for other words.
        self.setUp()
        self.previewed("confirm")
        self.box.enter()
        QTest.qWait(READ)
        self.box.previews("x", "lock itx")
        self.box.answer("confirm", id="ef56")
        self.box.enter()
        self.assertEqual(self.box.ran, [])

    def test_a_plan_that_stayed_the_same_has_to_be_read_for_the_new_words(self):
        # "Lock the screen when I close the lid" may get the plan that "lock
        # the screen" had, and only a look at it tells that a part is missing.
        self.enters_at_once(self.retyped)
        self.assertEqual(self.box.ran, [])
        self.assertFalse(self.see("stale"))
        QTest.qWait(READ)
        self.box.enter()
        # The plan for the words in the box, and not the one from before.
        self.assertEqual(self.box.ran, ["apply ef56"])

    def test_every_version_is_asked_about_at_once(self):
        versions = ["loc", "lock", "locki", "lockin", "locking"]
        self.box.type("lo")
        for version in versions:
            self.box.type(version[-1])
            QTest.qWait(1)
        self.assertEqual([ask["text"] for ask in self.box.asked], versions)

    def test_typing_brings_back_a_session_that_left_while_idle(self):
        self.box.session.setProperty("running", False)
        self.box.session.exited.emit(0, 0)
        QTest.qWait(30)
        self.box.type("lock it")
        self.assertTrue(self.box.session.property("running"))
        self.box.asks("lock it")
        self.box.answer()
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12"])

    def test_typing_does_not_start_one_that_failed(self):
        self.box.session.setProperty("running", False)
        self.box.session.exited.emit(1, 0)
        QTest.qWait(30)
        self.box.type("lock it")
        QTest.qWait(PAUSE)
        self.assertFalse(self.box.session.property("running"))
        self.assertEqual(self.box.asked, [])

    def test_a_late_answer_for_older_words_is_dropped(self):
        self.box.previews("lock it")
        late = self.box.asked[-1]["seq"]
        self.box.type("x")
        self.box.call("handleSession", json.dumps({"event": "proposal", "id": "ab12", "summary": "", "detail": "", "tier": "apply", "seq": late}))
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual(self.box.ran, [])

    def test_a_held_enter_undoes_once(self):
        self.box.type("undo")
        self.box.key(Qt.Key.Key_Return, "\r")
        self.assertEqual(self.box.ran, ["undo"])
        self.box.finish({"event": "undone", "summary": "Lock"})
        for _ in range(20):
            self.box.key(Qt.Key.Key_Return, "\r", repeat=True)
            QTest.qWait(25)
        self.assertEqual(self.box.ran, ["undo"])

    def test_other_keys_still_repeat(self):
        self.box.type("loc")
        for _ in range(5):
            self.box.key(0, "k", repeat=True)
        self.box.asks("lockkkkk")

    def test_a_note_about_a_finished_change_is_shown(self):
        self.previewed("apply")
        self.box.enter()
        self.box.finish({"event": "applied", "summary": "Lock", "undoable": True, "note": None})
        done = self.box.root.property("headline")
        self.assertTrue(done and "null" not in done, done)
        self.setUp()
        self.previewed("apply")
        self.box.enter()
        self.box.finish({"event": "applied", "summary": "Lock", "undoable": True, "note": "An old error is in the way."})
        self.assertEqual(self.box.root.property("headline"), done + " An old error is in the way.")

    ROWS = [
        {"place": "key", "title": "Network", "keys": "SUPER CTRL + N"},
        {"place": "menu", "title": "Setup > Wi-Fi", "open": "menu:setup"},
        {"place": "manual", "title": "Networking", "open": "manual:networking"},
    ]

    def reply(self, event):
        self.box.call("handleSession", json.dumps({**event, "seq": self.box.asked[-1]["seq"]}))

    def see(self, name):
        return plain(self.box.root.property(name))

    def test_a_guess_says_so_and_takes_two(self):
        self.box.previews("lock it")
        self.box.answer("confirm", unsure="guess", found=self.ROWS)
        self.assertIn("Not sure", self.see("doubt"))
        # Rows wait for Enter, as the words may not be finished.
        self.assertEqual(len(self.see("found")), 0)
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual((self.box.ran, len(self.see("found"))), ([], 3))
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12"])

    def test_a_plan_names_the_part_it_leaves_out(self):
        self.box.previews("lock it")
        self.box.answer("confirm", unsure="left", left="dim it")
        self.assertIn('"dim it"', self.see("doubt"))
        self.box.previews("x", "lock itx")
        self.box.answer()
        self.assertEqual(self.see("doubt"), "")

    def test_a_plan_from_an_older_binary_has_no_doubt(self):
        self.previewed("apply")
        self.assertEqual((self.see("doubt"), len(self.see("found"))), ("", 0))

    def test_an_answer_is_shown_while_typing_and_a_question_is_not(self):
        self.box.previews("is blur on")
        self.reply({"event": "question", "kind": "answer", "text": "Blur is on."})
        self.assertEqual((self.see("phase"), self.see("headline")), ("note", "Blur is on."))
        self.setUp()
        self.box.previews("make it")
        self.reply({"event": "question", "text": "Which theme?"})
        self.assertEqual(self.see("phase"), "input")
        self.box.enter()
        self.assertEqual(self.see("headline"), "Which theme?")

    def refused(self):
        self.box.previews("turn wifi off")
        self.reply({"event": "handoff", "reason": "No command for that.", "found": self.ROWS})
        self.assertEqual(self.see("phase"), "input")
        self.box.enter()
        self.assertEqual((self.see("headline"), len(self.see("found"))), ("No command for that.", 3))

    def test_down_and_enter_open_a_row_and_step_over_a_key(self):
        self.refused()
        self.box.key(Qt.Key.Key_Down)
        self.assertEqual(self.see("chosen"), 1)
        self.box.key(Qt.Key.Key_Down)
        self.box.key(Qt.Key.Key_Down)
        self.assertEqual(self.see("chosen"), 2)
        self.box.key(Qt.Key.Key_Up)
        self.box.enter()
        self.assertEqual(self.box.ran, ["open menu:setup"])
        self.box.finish({"event": "opened"})
        self.assertFalse(self.see("opened"))

    def test_up_leaves_the_rows_and_typing_drops_them(self):
        self.refused()
        self.box.key(Qt.Key.Key_Down)
        self.box.key(Qt.Key.Key_Up)
        self.assertEqual(self.see("chosen"), -1)
        self.box.type("x")
        self.assertEqual(len(self.see("found")), 0)
        self.box.key(Qt.Key.Key_Down)
        self.assertEqual(self.see("chosen"), -1)
        self.assertEqual(self.box.ran, [])

    def test_the_next_request_says_what_was_applied_before_it(self):
        self.previewed("apply")
        self.assertNotIn("after", self.box.asked[-1])
        self.box.enter()
        self.box.finish({"event": "applied", "summary": "Lock", "undoable": True})
        self.box.previews("a bit more")
        self.assertEqual(self.box.asked[-1]["after"], "ab12")
        # Reversed, there is nothing to go on from.
        self.reply({"event": "question", "text": "What?"})
        for _ in range(10):
            self.box.key(Qt.Key.Key_Backspace)
        self.box.type("undo")
        self.box.enter()
        self.box.finish({"event": "undone", "summary": "Lock"})
        self.box.previews("a bit more")
        self.assertNotIn("after", self.box.asked[-1])

    PLAN = {"event": "proposal", "id": "ab12", "summary": "Lock", "detail": "", "tier": "apply", "changed": False}
    CHANGED = {**PLAN, "changed": True, "message": "not done"}
    DONE = {"event": "applied", "summary": "Lock", "undoable": True}
    FAILED = {"event": "error", "message": "that failed"}
    SILENT = "Makase did not answer. Run makase doctor in a terminal to see why."

    @property
    def field(self):
        return next(child for child in self.box.root.findChildren(QObject) if child.metaObject().indexOfProperty("placeholderText") >= 0)

    def typed(self):
        return self.field.property("text")

    def asks_alone(self, words):
        """Enter on `words` in a box that has no session, which starts `makase ask`."""
        self.box.call("handleSession", json.dumps({"event": "error", "message": "no session"}))
        self.box.type(words)
        self.box.enter()

    def reopened(self):
        """Applies a plan, closes the box while that runs and opens it again."""
        self.previewed("apply")
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12"])
        self.box.key(Qt.Key.Key_Escape)
        self.assertFalse(self.see("opened"))
        self.box.call("open", "")

    def new_plan(self):
        """A plan for other words, in a box opened again while a change runs."""
        self.reopened()
        self.box.previews("gaps 12")
        self.box.answer(id="ef56", summary="Gaps 12")
        QTest.qWait(READ)

    def alone(self):
        self.asks_alone("lock it")
        self.box.finish(self.PLAN)

    def alone_after_a_wait(self):
        self.reopened()
        self.asks_alone("lock it")
        self.box.finish(self.DONE)
        self.box.finish(self.PLAN)

    def changed(self):
        self.previewed("apply")
        self.box.enter()
        self.box.finish(self.CHANGED)

    def changed_before(self):
        self.reopened()
        self.box.finish(self.CHANGED)

    def test_a_plan_is_applied_only_under_the_words_it_was_made_for(self):
        ways = [self.previewed, self.requested, self.alone, self.alone_after_a_wait, self.changed, self.changed_before]
        for way in ways:
            for same in (True, False):
                with self.subTest(way=way.__name__, same=same):
                    self.setUp()
                    way("apply") if way in ways[:2] else way()
                    self.assertEqual((self.see("phase"), self.typed()), ("proposal", "lock it"))
                    if not same:
                        # Not by a key, so nothing has dropped the plan yet.
                        self.field.setProperty("text", "gaps 12")
                    QTest.qWait(READ)
                    before = len(self.box.ran)
                    self.box.enter()
                    self.assertEqual("apply ab12" in self.box.ran[before:], same)

    def test_a_session_that_fails_leaves_no_request_for_older_words(self):
        for way in (lambda: None, self.reopened):
            self.setUp()
            way()
            self.box.type("lock it")
            self.box.enter()
            self.box.session.setProperty("running", False)
            self.box.session.exited.emit(1, 0)
            # These come before the box gets to anything it has put off.
            for _ in range(7):
                self.box.key(Qt.Key.Key_Backspace)
            self.box.type("gaps 12")
            QTest.qWait(30)
            if self.box.ran == ["apply ab12"]:
                self.box.finish(self.DONE)
            self.assertEqual(plain(self.box.proc.property("sent")), [self.typed() + "\n"])

    def test_what_a_change_from_before_says_never_touches_the_new_words(self):
        for event in (self.CHANGED, self.DONE, {"event": "undone", "summary": "Lock"}, self.FAILED):
            with self.subTest(event=event["event"]):
                self.setUp()
                self.new_plan()
                self.box.finish(event)
                self.assertEqual((self.typed(), self.see("phase"), self.see("headline")), ("gaps 12", "proposal", "Gaps 12"))
                self.assertEqual(self.see("missed"), "lock it: " + event["message"] if "message" in event else "")
                self.box.enter()
                self.assertEqual(self.box.ran, ["apply ab12", "apply ef56"])

    def lines(self):
        """The texts on screen."""
        items = [item for item in self.box.root.findChildren(QObject) if item.metaObject().className() == "QQuickText"]
        return [item.property("text") for item in items if item.property("visible")]

    def test_a_change_from_before_that_was_not_made_is_told_next_to_newer_words(self):
        for event, said in ((self.FAILED, "that failed"), (self.CHANGED, "not done"), ({"event": "question", "text": "already so"}, "already so"), (None, self.SILENT)):
            with self.subTest(said=said):
                said = "lock it: " + said
                self.setUp()
                self.reopened()
                self.box.type("g")
                self.box.finish(event) if event else self.box.leaves()
                self.assertEqual((self.typed(), self.see("phase")), ("g", "input"))
                self.assertIn(said, self.lines())
                # Typing on, a new plan and its end leave it there to be read.
                self.box.type("aps 12")
                self.box.asks("gaps 12")
                self.box.answer(id="ef56")
                QTest.qWait(READ)
                self.assertIn(said, self.lines())
                self.box.enter()
                self.box.finish(self.DONE)
                self.assertEqual(self.see("headline"), "Done. Type undo to reverse it.")
                self.assertIn(said, self.lines())
                self.box.type("x")
                self.assertNotIn(said, self.lines())

    def test_a_change_that_was_not_made_is_told_after_an_enter_that_waited(self):
        self.new_plan()
        self.box.enter()
        self.box.finish(self.FAILED)
        self.assertEqual((self.box.ran, self.see("headline")), (["apply ab12", "apply ef56"], "Applying"))
        self.assertIn("lock it: that failed", self.lines())
        # Not when it is the same change tried again.
        self.setUp()
        self.reopened()
        self.box.previews("lock it")
        self.box.answer(id="ef56")
        QTest.qWait(READ)
        self.box.enter()
        self.box.finish(self.FAILED)
        self.box.finish(self.DONE)
        self.assertEqual((self.box.ran, self.see("missed")), (["apply ab12", "apply ef56"], ""))

    def test_a_typed_undo_never_puts_up_a_plan_to_apply(self):
        for waits in (True, False):
            with self.subTest(waits=waits):
                self.setUp()
                self.reopened()
                self.box.type("undo")
                if waits:
                    self.box.enter()
                self.box.finish(self.CHANGED)
                if not waits:
                    self.box.enter()
                self.assertEqual((self.see("phase"), self.see("headline"), self.typed()), ("note", "lock it: not done", ""))
                QTest.qWait(READ)
                self.box.enter()
                self.assertEqual(self.box.ran, ["apply ab12"])

    def test_a_change_that_leaves_late_is_no_answer_to_the_next_request(self):
        self.previewed("apply")
        self.box.enter()
        self.box.proc.property("stdout").read.emit(json.dumps(self.DONE))
        self.box.type("gaps 12")
        self.box.enter()
        QTest.qWait(150)
        self.assertEqual(self.see("phase"), "busy")
        self.box.leaves()
        self.assertEqual((self.see("phase"), self.see("failed")), ("busy", False))
        self.box.answer(id="ef56", summary="Gaps 12")
        self.assertEqual((self.see("phase"), self.see("headline")), ("proposal", "Gaps 12"))

    def test_an_empty_box_shows_how_the_change_from_before_ended(self):
        for event, said in ((self.DONE, "Done. Type undo to reverse it."), (self.FAILED, "that failed"), (None, self.SILENT)):
            with self.subTest(said=said):
                self.setUp()
                self.reopened()
                self.box.finish(event) if event else self.box.leaves()
                self.assertEqual((self.see("phase"), self.see("headline")), ("note", said))

    def test_undo_never_reaches_past_a_change_that_was_not_made(self):
        for event, said in ((self.CHANGED, "lock it: not done"), (self.FAILED, "that failed"), (None, self.SILENT)):
            # Enter before the change has ended, and after.
            for waits in (True, False):
                with self.subTest(said=said, waits=waits):
                    self.setUp()
                    self.reopened()
                    self.box.type("undo")
                    if waits:
                        self.box.enter()
                    self.box.finish(event) if event else self.box.leaves()
                    if not waits:
                        self.assertEqual((self.typed(), self.see("phase")), ("undo", "input"))
                        self.box.enter()
                    self.assertEqual((self.box.ran, self.see("headline"), self.typed()), (["apply ab12"], said, ""))
                    # Typed again, by someone who has read that, it is meant.
                    self.box.type("undo")
                    self.box.enter()
                    self.assertEqual(self.box.ran, ["apply ab12", "undo"])

    def test_undo_twice_across_a_closed_box_reverses_one_change(self):
        self.box.type("undo")
        self.box.enter()
        self.box.key(Qt.Key.Key_Escape)
        self.box.call("open", "")
        self.box.type("undo")
        self.box.enter()
        self.box.finish({"event": "undone", "summary": "Lock"})
        self.assertEqual((self.box.ran, self.see("headline")), (["undo"], "Reversed: Lock"))

    def test_undo_after_a_new_change_is_about_that_one(self):
        self.new_plan()
        self.box.finish(self.FAILED)
        self.box.enter()
        self.box.finish(self.DONE)
        self.box.type("undo")
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12", "apply ef56", "undo"])

    def test_a_change_from_before_is_no_answer_to_the_new_request(self):
        self.reopened()
        self.box.type("gaps 12")
        self.box.enter()
        QTest.qWait(150)
        self.assertEqual(self.see("phase"), "busy")
        self.box.leaves()
        self.assertEqual((self.see("phase"), self.see("failed")), ("busy", False))

    def test_enter_just_as_the_change_from_before_ends_is_not_called_unanswered(self):
        self.new_plan()
        self.box.proc.setProperty("running", False)
        self.box.proc.exited.emit(0, 0)
        self.box.enter()
        QTest.qWait(30)
        self.assertEqual((self.box.ran, self.see("headline")), (["apply ab12", "apply ef56"], "Applying"))

    def test_enter_waits_for_the_change_from_before(self):
        self.new_plan()
        self.box.enter()
        self.box.type("5")
        self.assertEqual((self.box.ran, self.typed(), self.see("headline")), (["apply ab12"], "gaps 12", "Working it out"))
        self.box.enter()
        self.box.finish(self.DONE)
        self.assertEqual((self.box.ran, self.see("headline")), (["apply ab12", "apply ef56"], "Applying"))
        self.setUp()
        self.reopened()
        self.box.type("undo")
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12"])
        self.box.finish(self.DONE)
        self.assertEqual(self.box.ran, ["apply ab12", "undo"])

    def test_escape_drops_an_enter_that_still_waits(self):
        for again in (False, True):
            with self.subTest(again=again):
                self.setUp()
                self.new_plan()
                self.box.enter()
                self.assertEqual((self.see("queued") or [None])[0], ["apply", "ef56"])
                self.box.key(Qt.Key.Key_Escape)
                if again:
                    self.box.call("open", "")
                self.box.finish(self.DONE)
                self.assertEqual((self.box.ran, self.see("opened")), (["apply ab12"], again))

    def test_opening_an_open_box_keeps_what_it_is_doing(self):
        self.previewed("apply")
        self.box.enter()
        self.box.call("open", "")
        self.assertEqual((self.see("headline"), self.typed()), ("Applying", "lock it"))
        self.box.finish(self.DONE)
        self.assertEqual(self.see("headline"), "Done. Type undo to reverse it.")

    def test_an_undo_that_failed_leaves_the_change_to_go_on_from(self):
        self.previewed("apply")
        self.box.enter()
        self.box.finish(self.DONE)
        self.box.type("undo")
        self.box.enter()
        self.box.finish(self.FAILED)
        self.box.type("x")
        self.box.asks("undox")
        self.assertEqual(self.box.asked[-1]["after"], "ab12")

    def test_a_plan_that_changed_keeps_its_doubt(self):
        self.box.previews("lock it")
        self.box.answer("confirm", unsure="left", left="dim it")
        said = self.see("doubt")
        self.box.enter()
        # And a second time, should the desktop change once more.
        for _ in range(2):
            QTest.qWait(READ)
            self.box.enter()
            self.box.finish(self.CHANGED)
            self.assertEqual((self.see("doubt"), self.see("risky")), (said, True))
        QTest.qWait(READ)
        self.box.enter()
        self.box.finish(self.DONE)
        self.assertEqual(self.box.ran, ["apply ab12"] * 3)
        # The doubt was about those words and no others.
        self.previewed("apply")
        self.box.enter()
        self.box.finish(self.CHANGED)
        self.assertEqual((self.see("doubt"), self.see("risky")), ("", False))

    def downloaded(self):
        """The first request, on a machine that had no model until now."""
        self.asks_alone("volume up")
        self.box.finish({"event": "setup", "need": "model", "bytes": 1})
        self.box.finish({"event": "ready", "model": "there"})
        self.assertEqual(self.box.ran, ["ask", "setup --model-only --json"])

    def test_the_plan_made_right_after_the_download_can_be_gone_on_from(self):
        self.downloaded()
        # `makase ask` keeps no plans, so a session has to make this one. It
        # has waited for the whole download, and a key does not drop it.
        self.box.type("x")
        self.assertEqual((self.typed(), self.box.asked[-1]["text"]), ("volume up", "volume up"))
        self.box.answer()
        QTest.qWait(READ)
        self.box.enter()
        self.box.finish(self.DONE)
        self.box.previews("a bit more")
        self.assertEqual(self.box.asked[-1]["after"], "ab12")

    def test_a_session_that_fails_after_the_download_still_gets_an_answer(self):
        self.downloaded()
        self.box.session.setProperty("running", False)
        self.box.session.exited.emit(1, 0)
        self.assertEqual(self.box.ran, ["ask", "setup --model-only --json", "ask"])

    def test_a_key_that_does_the_same_is_named(self):
        self.box.previews("lock it")
        self.box.answer(shortcut="SUPER CTRL + L")
        self.assertIn("SUPER CTRL + L", self.see("hint"))

    def test_every_text_the_box_asks_for_is_there(self):
        source = (here.parent.parent / "plugin/ui/Makase.qml").read_text()
        table = json.loads((here.parent.parent / "plugin/i18n/en.json").read_text())
        asked = {name for call in re.findall(r"strings\.t\((.*)", source) for name in re.findall(r'"([a-z]+(?:\.[a-zA-Z]+)*)"', call)}
        self.assertEqual(sorted(asked - set(table) - {"guess", "not", "left", "manual"}), [])
        self.assertEqual(sorted(set(table) - asked), [])

    def test_a_refusal_is_shown_and_nothing_is_applied(self):
        self.box.type("volume 250")
        self.box.enter()
        self.box.call("handleSession", json.dumps({"event": "error", "message": "out of range", "seq": self.box.asked[-1]["seq"]}))
        self.assertEqual((self.box.root.property("headline"), self.box.root.property("failed")), ("out of range", True))
        self.assertEqual(self.box.ran, [])


if __name__ == "__main__":
    unittest.main(verbosity=1)
