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
# Comfortably past the 150 ms after which a preview is asked for, for a test
# that nothing was asked, and past the 400 ms a plan has to be on screen.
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

    def previews(self, text):
        """Types `text` and waits until the box has asked about it."""
        before = len(self.asked)
        self.type(text)
        self.asks(text, before)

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
        self.box.type("x")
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

    CHANGED = {"event": "proposal", "id": "ab12", "summary": "Lock", "detail": "", "tier": "apply", "changed": True}
    DONE = {"event": "applied", "summary": "Lock", "undoable": True}

    def reopened(self):
        """Applies a plan, closes the box while that runs and opens it again."""
        self.previewed("apply")
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12"])
        self.box.key(Qt.Key.Key_Escape)
        self.assertFalse(self.see("opened"))
        self.box.call("open", "")

    def typed(self):
        return next(child for child in self.box.root.findChildren(QObject) if child.metaObject().indexOfProperty("placeholderText") >= 0).property("text")

    def test_what_a_change_from_before_says_never_touches_the_new_words(self):
        late = [
            self.CHANGED,
            self.DONE,
            {"event": "undone", "summary": "Lock"},
            {"event": "question", "text": "Locked already."},
            {"event": "error", "message": "that failed"},
        ]
        for event in late:
            with self.subTest(event=event["event"]):
                self.setUp()
                self.reopened()
                self.box.previews("gaps 12")
                self.box.answer(id="ef56", summary="Gaps 12")
                QTest.qWait(READ)
                self.box.finish(event)
                self.assertEqual((self.typed(), self.see("phase"), self.see("headline")), ("gaps 12", "proposal", "Gaps 12"))
                self.box.enter()
                self.assertEqual(self.box.ran, ["apply ab12", "apply ef56"])

    def test_a_late_changed_plan_is_not_applied_over_other_words(self):
        # Before the preview is asked for and while it is on its way. The same
        # words are a request of their own too.
        for words in ("g", "gaps 12", "lock it"):
            for asked in (False, True):
                if asked and len(words) < 3:
                    continue
                with self.subTest(words=words, asked=asked):
                    self.setUp()
                    self.reopened()
                    self.box.previews(words) if asked else self.box.type(words)
                    self.box.finish(self.CHANGED)
                    self.assertEqual(self.see("phase"), "input")
                    QTest.qWait(READ)
                    self.box.enter()
                    QTest.qWait(READ)
                    self.assertEqual(self.box.ran, ["apply ab12"])

    def test_an_empty_box_shows_how_the_change_from_before_ended(self):
        for event, phase, said in (
            (self.CHANGED, "proposal", "Lock"),
            (self.DONE, "note", "Done. Type undo to reverse it."),
            ({"event": "question", "text": "Locked already."}, "note", "Locked already."),
            ({"event": "error", "message": "that failed"}, "note", "that failed"),
            (None, "note", "Makase did not answer. Run makase doctor in a terminal to see why."),
        ):
            with self.subTest(said=said):
                self.setUp()
                self.reopened()
                self.box.finish(event) if event else self.box.leaves()
                self.assertEqual((self.see("phase"), self.see("headline")), (phase, said))
        # The plan is there to read, so Enter can take it.
        def changed():
            self.reopened()
            self.box.finish(self.CHANGED)

        self.enters_at_once(changed)
        self.assertEqual(self.box.ran, ["apply ab12"])
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12", "apply ab12"])

    # What leaves the change before the last one as the one `undo` reverses.
    NOT_MADE = [CHANGED, {"event": "question", "text": "Locked already."}, {"event": "error", "message": "that failed"}, None]

    def test_undo_never_reaches_past_a_change_that_was_not_made(self):
        for words in ("undo", "revert that", "/undo"):
            for event in self.NOT_MADE:
                # Enter before the change has ended, and after.
                for waits in (True, False):
                    with self.subTest(words=words, event=event and event["event"], waits=waits):
                        self.setUp()
                        self.reopened()
                        self.box.type(words)
                        if waits:
                            self.box.enter()
                        self.box.finish(event) if event else self.box.leaves()
                        if not waits:
                            self.assertEqual((self.typed(), self.see("phase")), (words, "input"))
                            self.box.enter()
                        self.assertEqual((self.box.ran, self.typed()), (["apply ab12"], ""))
                        said = event and (event.get("summary") or event.get("text") or event.get("message"))
                        self.assertEqual(self.see("headline"), said or "Makase did not answer. Run makase doctor in a terminal to see why.")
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
        self.reopened()
        self.box.previews("gaps 12")
        self.box.answer(id="ef56")
        QTest.qWait(READ)
        self.box.finish({"event": "error", "message": "that failed"})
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
        self.box.answer(id="ef56")
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12", "apply ef56"])

    def test_enter_waits_for_the_change_from_before(self):
        self.reopened()
        self.box.previews("gaps 12")
        self.box.answer(id="ef56")
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual((self.box.ran, self.see("phase"), self.see("headline")), (["apply ab12"], "busy", "Working it out"))
        self.box.enter()
        self.box.finish(self.DONE)
        self.assertEqual((self.box.ran, self.see("headline")), (["apply ab12", "apply ef56"], "Applying"))
        self.box.finish(self.DONE)
        self.assertEqual(self.see("phase"), "note")
        self.box.previews("a bit more")
        self.assertEqual(self.box.asked[-1]["after"], "ef56")

    def test_undo_and_a_request_without_a_session_wait_too(self):
        for words, starts in (("undo", "undo"), ("gaps 12", "ask")):
            with self.subTest(words=words):
                self.setUp()
                self.reopened()
                if starts == "ask":
                    self.box.call("handleSession", json.dumps({"event": "error", "message": "no session"}))
                self.box.type(words)
                self.box.enter()
                self.assertEqual(self.box.ran, ["apply ab12"])
                self.box.finish(self.DONE)
                self.assertEqual((self.box.ran, self.typed()), (["apply ab12", starts], words))
                self.assertEqual(plain(self.box.proc.property("sent")) or [], ["gaps 12\n"] if starts == "ask" else [])

    def test_escape_drops_an_enter_that_still_waits(self):
        for again in (False, True):
            with self.subTest(again=again):
                self.setUp()
                self.reopened()
                self.box.previews("gaps 12")
                self.box.answer(id="ef56")
                QTest.qWait(READ)
                self.box.enter()
                self.box.key(Qt.Key.Key_Escape)
                if again:
                    self.box.call("open", "")
                self.box.finish(self.DONE)
                self.assertEqual(self.box.ran, ["apply ab12"])
                self.assertEqual(self.see("opened"), again)

    def test_an_edit_calls_off_an_enter_that_still_waits(self):
        self.reopened()
        self.box.previews("gaps 12")
        self.box.answer(id="ef56")
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual(self.see("phase"), "busy")
        self.box.type("5")
        self.box.asks("gaps 125")
        self.box.finish(self.DONE)
        self.assertEqual((self.box.ran, self.typed()), (["apply ab12"], "gaps 125"))
        # It never started, so there is nothing to go on from.
        self.box.type("6")
        self.box.asks("gaps 1256")
        self.assertNotIn("after", self.box.asked[-1])

    def test_opening_an_open_box_keeps_what_it_is_doing(self):
        self.previewed("apply")
        self.box.enter()
        self.box.call("open", "")
        self.assertEqual((self.see("phase"), self.see("headline"), self.typed()), ("busy", "Applying", "lock it"))
        self.box.finish(self.DONE)
        self.assertEqual((self.see("phase"), self.see("headline")), ("note", "Done. Type undo to reverse it."))
        self.setUp()
        self.downloading()
        self.box.call("open", "")
        self.box.proc.property("stdout").read.emit(json.dumps({"event": "download", "done": 30000000, "total": 60000000}))
        self.assertEqual((self.see("phase"), self.see("progress")), ("setup", 0.5))
        self.box.finish({"event": "ready", "model": "there"})
        self.assertEqual(self.box.asked[-1]["text"], "volume up")

    def test_the_change_just_tried_is_gone_on_from_even_if_it_was_not_made(self):
        # "Make it 20" after a volume change that failed is about the volume,
        # and not about the gaps that were set before it.
        for event in self.NOT_MADE:
            with self.subTest(event=event and event["event"]):
                self.setUp()
                self.previewed("apply")
                self.box.enter()
                self.box.finish(self.DONE)
                self.box.previews("volume down")
                self.assertEqual(self.box.asked[-1]["after"], "ab12")
                self.box.answer(id="ef56")
                QTest.qWait(READ)
                self.box.enter()
                self.box.finish(event) if event else self.box.leaves()
                self.box.type("x")
                self.box.asks("volume downx")
                self.assertEqual(self.box.asked[-1]["after"], "ef56")

    def test_an_undo_that_failed_leaves_the_change_to_go_on_from(self):
        self.previewed("apply")
        self.box.enter()
        self.box.finish(self.DONE)
        self.box.type("undo")
        self.box.enter()
        self.box.finish({"event": "error", "message": "that failed"})
        self.box.type("x")
        self.box.asks("undox")
        self.assertEqual(self.box.asked[-1]["after"], "ab12")

    def test_a_changed_plan_that_was_applied_is_gone_on_from(self):
        self.previewed("apply")
        self.box.enter()
        self.box.finish(self.CHANGED)
        QTest.qWait(READ)
        self.box.enter()
        self.box.finish(self.DONE)
        self.box.previews("a bit more")
        self.assertEqual((self.box.ran, self.box.asked[-1]["after"]), (["apply ab12", "apply ab12"], "ab12"))

    def test_a_plan_that_changed_keeps_its_doubt(self):
        for doubt in ({"unsure": "guess"}, {"unsure": "not"}, {"unsure": "left", "left": "dim it"}, {}):
            with self.subTest(doubt=doubt):
                self.setUp()
                self.box.previews("lock it")
                self.box.answer("confirm" if doubt else "apply", **doubt)
                said = self.see("doubt")
                self.assertEqual(said != "", bool(doubt))
                QTest.qWait(READ)
                self.box.enter()
                if doubt:
                    QTest.qWait(READ)
                    self.box.enter()
                self.assertEqual(self.box.ran, ["apply ab12"])
                # And a second time, should the desktop change once more.
                for _ in range(2):
                    self.box.finish(self.CHANGED)
                    self.assertEqual((self.see("doubt"), self.see("risky")), (said, bool(doubt)))
                    QTest.qWait(READ)
                    self.box.enter()
                self.box.finish(self.DONE)
                # The doubt was about those words and no others.
                self.box.previews("gaps 12")
                self.box.answer(id="ef56")
                self.assertEqual((self.see("doubt"), self.see("risky")), ("", False))
                QTest.qWait(READ)
                self.box.enter()
                self.box.finish({**self.CHANGED, "id": "ef56"})
                self.assertEqual((self.see("doubt"), self.see("risky")), ("", False))

    def downloading(self):
        """The first request, on a machine without the model."""
        missing = {"event": "setup", "need": "model", "bytes": 1}
        self.box.call("handleSession", json.dumps(missing))
        self.box.session.setProperty("running", False)
        self.box.session.exited.emit(0, 0)
        self.box.type("volume up")
        self.box.enter()
        self.assertEqual(self.box.ran, ["ask"])
        self.box.finish(missing)
        self.assertEqual(self.box.ran, ["ask", "setup --model-only --json"])

    def test_a_key_right_after_the_download_does_not_drop_the_request(self):
        self.downloading()
        self.box.finish({"event": "ready", "model": "there"})
        self.assertEqual((self.see("phase"), self.see("headline")), ("busy", "Working it out"))
        self.box.type("x")
        self.assertEqual((self.typed(), len(self.box.asked)), ("volume up", 1))
        self.box.answer()
        self.assertEqual((self.see("phase"), self.see("planId")), ("proposal", "ab12"))

    def test_a_plan_made_right_after_the_download_can_be_gone_on_from(self):
        self.downloading()
        self.box.finish({"event": "ready", "model": "there"})
        # `makase ask` keeps no plans, so a session has to make this one.
        self.assertEqual((self.box.ran[2:], self.box.asked[-1]["text"]), ([], "volume up"))
        self.box.answer()
        QTest.qWait(READ)
        self.box.enter()
        self.box.finish(self.DONE)
        self.box.previews("a bit more")
        self.assertEqual(self.box.asked[-1]["after"], "ab12")

    def test_a_session_that_fails_after_the_download_still_gets_an_answer(self):
        self.box.call("handleSession", json.dumps({"event": "error", "message": "no session"}))
        self.box.type("volume up")
        self.box.enter()
        self.box.finish({"event": "setup", "need": "model", "bytes": 1})
        self.box.finish({"event": "ready", "model": "there"})
        self.box.session.setProperty("running", False)
        self.box.session.exited.emit(1, 0)
        QTest.qWait(30)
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
