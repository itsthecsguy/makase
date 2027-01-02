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
import shutil
import sys
import tempfile
import time
import unittest
from pathlib import Path

os.environ["QT_QPA_PLATFORM"] = "offscreen"
os.environ["QT_QUICK_CONTROLS_STYLE"] = "Basic"
from PySide6.QtCore import Q_ARG, QCoreApplication, QEvent, QMetaObject, QObject, QPoint, Qt, QUrl  # noqa: E402
from PySide6.QtGui import QGuiApplication, QKeyEvent  # noqa: E402
from PySide6.QtQml import QQmlComponent, QQmlExpression  # noqa: E402
from PySide6.QtQuick import QQuickItem, QQuickView  # noqa: E402
from PySide6.QtTest import QTest  # noqa: E402

here = Path(__file__).resolve().parent
app = QGuiApplication([])
# Long enough for a preview to be asked for, for a test that nothing was asked,
# and past the 400 ms a plan has to be on screen.
PAUSE, READ = 260, 520


def plain(value):
    return value.toVariant() if hasattr(value, "toVariant") else value


class Box:
    def __init__(self, folder, kept=False, loads=True, opens=True, stubs=here / "stubs"):
        for name in ("Makase.qml", "Kept.qml", "Service.qml"):
            # The lines that need a compiled Quickshell type.
            qml = (here.parent.parent / "plugin/ui" / name).read_text()
            qml, lines = re.subn(r'  WlrLayershell\.namespace: "[a-z-]+"\n', "", qml)
            assert lines == (name != "Service.qml")
            masked, lines = re.subn(r"  HyprlandWindow\.visibleMask: box \? null : nothing\n", "", qml)
            assert lines == (name == "Kept.qml")
            # Left in, Kept.qml does not load.
            qml = masked if loads else qml
            (Path(folder) / name).write_text(qml)
        self.view = QQuickView()
        self.view.engine().addImportPath(str(stubs))
        self.view.setSource(QUrl.fromLocalFile(str(Path(folder) / "Makase.qml")))
        assert not self.view.errors(), [error.toString() for error in self.view.errors()]
        self.view.resize(800, 600)
        self.view.show()
        self.view.requestActivate()
        self.root = self.view.rootObject()
        strings = next(child for child in self.root.findChildren(QObject) if child.metaObject().indexOfProperty("table") >= 0)
        strings.setProperty("table", json.loads((here.parent.parent / "plugin/i18n/en.json").read_text()))
        if kept:
            made = QQmlComponent(self.view.engine(), QUrl.fromLocalFile(str(Path(folder) / "Service.qml")))
            self.service = made.create()
            assert self.service, made.errorString()
            self.service.setParent(self.view)
            self.service.setParentItem(self.view.contentItem())
            self.kept = self.service.property("keptWindow")
            self.root.setProperty("service", self.service)
            QTest.qWait(1200)
        if opens:
            self.call("open", "")
            QTest.qWait(30)
        found = [child for child in self.root.findChildren(QObject) if child.metaObject().indexOfProperty("runs") >= 0]
        self.session = next(p for p in found if "session" in plain(p.property("command")))
        self.news, self.unheard = (next(p for p in found if plain(p.property("command"))[1:] == ["told", word]) for word in ("--heard", "--drop"))
        self.proc = next(p for p in found if p not in (self.session, self.news, self.unheard))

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
    def sent(self):
        return [json.loads(line) for line in plain(self.session.property("sent")) or []]

    @property
    def said(self):
        """All but the word that each session starts with."""
        return [line for line in self.sent if line["op"] != "waits"]

    @property
    def asked(self):
        return [line for line in self.said if line["op"] == "ask"]

    @property
    def ran(self):
        return plain(self.proc.property("runs")) or []

    def answer(self, tier="apply", id="ab12", **fields):
        event = {"event": "proposal", "id": id, "summary": "Lock the screen", "detail": "omarchy system lock", "tier": tier, "changed": False}
        self.call("handleSession", json.dumps({**event, **fields, "seq": self.asked[-1]["seq"]}))

    def rows(self, *rows):
        """The rows for the request on its way. They come before its answer."""
        self.call("handleSession", json.dumps({"event": "matches", "rows": list(rows), "seq": self.asked[-1]["seq"]}))

    def set(self, name, ago):
        """Makes the box think that something happened `ago` ms ago, so that no test
        depends on how fast this machine is."""
        self.root.setProperty(name, time.time() * 1000 - ago)

    def texts(self, item=None):
        """Every text there is, those of the rows too."""
        item = item or self.view.contentItem()
        # One with a property of its own has a longer class name.
        own = [item] if re.fullmatch(r"QQuickText(_QML_\d+)?", item.metaObject().className()) else []
        return own + [text for child in item.childItems() for text in self.texts(child)]

    def click(self, title):
        """A click on the row with this title."""
        # Draws, and with that everything gets to its place.
        self.view.grabWindow()
        text = next(text for text in self.texts() if text.property("text") == title)
        at = text.mapToScene(text.boundingRect().center()).toPoint()
        QTest.mouseClick(self.view, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, at)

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
        self.assertEqual((self.box.ran, self.see("doubt"), len(self.see("found"))), ([], "", 0))
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12"])

    def test_the_enter_on_the_number_pad_counts_too(self):
        self.previewed("apply")
        self.box.enter(Qt.Key.Key_Enter)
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
                    if how == self.previewed:
                        # It was seen all the same.
                        self.assertEqual(self.see("hint"), "Enter once more to go ahead, Esc to cancel.")
                    QTest.qWait(READ)
                    self.box.enter()
                    if (tier, how) == ("confirm", self.requested):
                        # Both came right behind each other, and so were one. It asked.
                        self.assertEqual(self.box.ran, [])
                        QTest.qWait(READ)
                        self.box.enter()
                    self.assertEqual(self.box.ran, ["apply ab12"])

    def test_a_requested_plan_is_applied_by_the_next_enter(self):
        self.requested("apply")
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12"])

    def test_the_enter_that_asks_is_not_the_first_of_two(self):
        self.requested("confirm")
        self.box.enter()
        self.assertEqual((self.box.ran, self.see("hint")), ([], "Enter once more to go ahead, Esc to cancel."))
        QTest.qWait(READ)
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

    def test_every_version_goes_to_the_session_marked_as_typing(self):
        # It decides how long each can wait, and the next one stops it.
        self.box.previews("lock it")
        self.box.type(" now")
        self.box.asks("lock it now")
        self.assertEqual({(line["op"], line.get("typing")) for line in self.box.said}, {("ask", True)})
        self.box.answer()
        self.assertEqual(self.see("phase"), "proposal")
        # Enter on words that have no plan is not typing.
        self.box.type("x")
        self.box.enter()
        self.assertNotIn("typing", self.box.asked[-1])

    def test_words_that_are_not_asked_about_stop_the_request_that_runs(self):
        for text, key, letter in (("loc", Qt.Key.Key_Backspace, ""), ("und", Qt.Key.Key_O, "o")):
            with self.subTest(text):
                self.setUp()
                self.box.previews(text)
                self.box.key(key, letter)
                QTest.qWait(PAUSE)
                self.assertEqual([line["op"] for line in self.box.said], ["ask", "drop"])

    def test_a_space_leaves_the_plan_as_it_is(self):
        self.box.previews("lock")
        # It is a key like any other while there is no plan, and the session waits on.
        self.box.type(" ")
        QTest.qWait(PAUSE)
        self.assertEqual([line["text"] for line in self.box.asked], ["lock", "lock"])
        self.setUp()
        self.previewed("apply")
        self.box.type(" ")
        QTest.qWait(PAUSE)
        self.assertEqual((len(self.box.said), self.see("phase")), (1, "proposal"))
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12"])

    def test_enter_ends_the_wait_for_the_next_key(self):
        self.box.previews("lock it")
        self.box.enter()
        self.assertEqual([line["op"] for line in self.box.said], ["ask", "go"])
        # What a binary from before this op says to it is about no request.
        self.box.call("handleSession", json.dumps({"event": "error", "message": "a line needs `op`", "seq": self.box.said[-1]["seq"]}))
        self.box.answer()
        self.assertEqual(self.see("phase"), "proposal")
        self.assertEqual(self.box.ran, [])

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

    def waits_for(self, name, value):
        for _ in range(500):
            if self.see(name) == value:
                return
            QTest.qWait(10)
        self.assertEqual(self.see(name), value)

    IN_A_WINDOW = {"event": "applied", "summary": "Make zed the default editor", "undoable": False, "note": None, "opened": True}

    def test_the_box_leaves_a_window_that_opened_to_the_user(self):
        self.previewed("apply")
        self.box.enter()
        self.box.finish(self.IN_A_WINDOW)
        self.assertFalse(self.see("opened"))
        # Something to read about the rest of the plan keeps it.
        self.setUp()
        self.previewed("apply")
        self.box.enter()
        self.box.finish({**self.IN_A_WINDOW, "note": "Something else sets it too."})
        self.assertIn("Something else sets it too.", self.see("headline"))
        self.assertTrue(self.see("opened"))

    def test_a_box_opened_again_stays_when_the_window_comes_up(self):
        self.previewed("apply")
        self.box.enter()
        self.box.key(Qt.Key.Key_Escape)
        self.box.call("open", "")
        self.box.finish(self.IN_A_WINDOW)
        self.assertTrue(self.see("opened"))

    def held(self):
        """Enter on a plan that needs the screen, such as a screenshot. A binary
        from before `leaves` says so with `hides`."""
        self.box.previews("take a picture")
        self.box.answer(hides=True)
        QTest.qWait(READ)
        self.assertTrue(self.see("opened"))
        self.box.enter()
        self.assertEqual((self.box.ran, self.see("opened"), self.looks()), ([], True, (True, 0, 0)))

    def hidden(self):
        self.held()
        self.waits_for("opened", False)
        self.assertEqual(self.box.ran, ["apply ab12"])

    def test_a_second_tap_goes_nowhere_while_the_box_is_empty(self):
        self.held()
        self.box.enter()
        self.box.type("x")
        QTest.mouseClick(self.box.view, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(5, 5))
        self.assertEqual((self.box.ran, self.see("opened"), self.typed()), ([], True, "take a picture"))
        self.waits_for("opened", False)
        self.assertEqual(self.box.ran, ["apply ab12"])

    def test_escape_calls_off_a_plan_while_the_box_is_empty(self):
        self.held()
        self.box.key(Qt.Key.Key_Escape)
        QTest.qWait(400)
        self.assertEqual((self.box.ran, self.see("opened")), ([], False))
        self.box.call("open", "")
        self.assertEqual((self.looks(), self.see("phase"), self.see("missed")), ((True, 1, 1), "input", ""))

    def test_a_plan_that_takes_two_closes_the_box_at_the_second(self):
        self.box.previews("take a picture")
        self.box.answer("confirm", leaves="first")
        QTest.qWait(READ)
        self.box.enter()
        QTest.qWait(READ)
        self.assertEqual(self.box.ran, [])
        self.box.enter()
        self.assertEqual((self.box.ran, self.see("opened")), (["apply ab12"], False))

    def test_the_box_closes_before_a_plan_that_needs_the_screen(self):
        self.hidden()
        self.box.finish(self.DONE)
        self.assertFalse(self.see("opened"))
        self.box.call("open", "")
        self.assertEqual((self.see("phase"), self.see("missed"), self.typed()), ("input", "", ""))

    def looks(self):
        """Whether the window is there, and how much of the dark screen and of the box can be seen."""
        has = lambda part, name: part.metaObject().indexOfProperty(name) >= 0
        parts = self.box.root.findChildren(QQuickItem)
        dark = next(part for part in parts if has(part, "color") and part.width() == 800)
        card = next(part for part in parts if has(part, "borderSpec"))
        return any(part.property("shown") for part in parts if has(part, "shown")), dark.opacity(), card.opacity()

    def test_the_window_goes_empty_before_it_goes_away(self):
        self.assertEqual(self.looks(), (True, 1, 1))
        self.hidden()
        self.assertEqual(self.looks(), (False, 0, 0))
        self.box.finish(self.FAILED)
        self.assertEqual(self.looks(), (True, 1, 1))
        # An ordinary close takes the window away at once.
        self.box.key(Qt.Key.Key_Escape)
        self.assertFalse(self.looks()[0])

    def test_a_plan_that_fails_at_once_keeps_the_window(self):
        self.hidden()
        self.box.finish(self.FAILED)
        self.assertEqual(self.looks(), (True, 1, 1))
        QTest.qWait(200)
        self.assertEqual(self.looks(), (True, 1, 1))
        self.box.type("a")
        self.assertEqual(self.typed(), "a")

    def test_the_box_comes_back_when_such_a_plan_fails(self):
        for how, says in ((lambda: self.box.finish(self.FAILED), "that failed"), (lambda: self.box.leaves(), self.SILENT)):
            with self.subTest(says):
                self.setUp()
                self.hidden()
                how()
                self.assertEqual((self.see("opened"), self.see("headline"), self.see("failed"), self.see("missed")), (True, says, True, ""))
                self.assertEqual((self.typed(), self.field.property("selectedText")), ("take a picture", "take a picture"))
                # It closes and types like any other box.
                self.box.previews("gaps 12")
                self.box.key(Qt.Key.Key_Escape)
                self.assertFalse(self.see("opened"))

    def test_the_box_comes_back_with_such_a_plan_that_changed(self):
        self.hidden()
        self.box.finish({**self.CHANGED, "id": "cd34", "hides": True})
        self.assertEqual((self.see("opened"), self.see("phase"), self.typed()), (True, "proposal", "take a picture"))
        # Nobody asked for the box, so an Enter may have been for another window.
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual((self.box.ran, self.see("hint")), (["apply ab12"], "Enter once more to go ahead, Esc to cancel."))
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual((self.box.ran, self.see("opened")), (["apply ab12", "apply cd34"], False))

    def test_a_box_that_came_back_shows_each_plan_first(self):
        for again in (False, True):
            with self.subTest(again=again):
                self.setUp()
                self.hidden()
                self.box.finish(self.FAILED)
                if again:
                    self.box.key(Qt.Key.Key_Escape)
                    self.box.call("open", "")
                self.box.type("mute")
                self.box.enter()
                self.box.asks("mute")
                self.box.answer(id="cd34", once=True)
                # Opened by hand it is a box like any other.
                self.assertEqual(self.box.ran[1:], ["apply cd34 --unread"] if again else [])
                if not again:
                    QTest.qWait(READ)
                    self.box.enter()
                    self.assertEqual(self.box.ran[1:], ["apply cd34"])

    def test_undo_after_a_change_that_was_not_made_says_so_first(self):
        says = "The last change was not made, so there is nothing to undo. To reverse the one before it, type undo again."
        for event in (self.FAILED, self.CHANGED):
            with self.subTest(event["event"]):
                self.setUp()
                self.previewed("apply")
                self.box.enter()
                self.box.finish(event)
                for again in (False, True):
                    self.field.setProperty("text", "")
                    self.box.type("undo")
                    QTest.qWait(READ)
                    self.box.enter()
                    self.assertEqual(self.box.ran[1:], ["undo"] if again else [])
                    if not again:
                        self.assertEqual((self.see("headline"), self.typed()), (says, ""))

    def test_a_box_opened_again_meanwhile_keeps_its_words(self):
        self.hidden()
        self.box.call("open", "")
        self.box.type("gaps 12")
        self.box.finish(self.FAILED)
        self.assertEqual((self.see("opened"), self.typed(), self.see("missed")), (True, "gaps 12", "take a picture: that failed"))

    def test_the_box_stays_while_such_a_plan_waits_for_another_change(self):
        self.reopened()
        self.box.previews("take a picture")
        self.box.answer(id="cd34", hides=True)
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual((self.box.ran, self.see("opened")), (["apply ab12"], True))
        self.box.finish(self.DONE)
        self.assertEqual((self.box.ran, self.see("opened")), (["apply ab12", "apply cd34"], False))

    def test_an_undo_after_such_a_plan_does_not_bring_the_box_back(self):
        self.box.previews("take a picture")
        self.box.answer(hides=True)
        for _ in range(14):
            self.box.key(Qt.Key.Key_Backspace)
        self.box.type("undo")
        self.box.enter()
        self.assertEqual((self.box.ran, self.see("opened")), (["undo"], True))
        self.box.key(Qt.Key.Key_Escape)
        self.box.finish({"event": "undone", "summary": "Lock"})
        self.assertFalse(self.see("opened"))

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

    TURNED = {"event": "applied", "id": "ab12", "summary": "Turn the screen to the left", "done": "The screen is turned to the left.", "undoable": True, "keep": 15}

    def test_the_answer_to_a_question_takes_the_place_of_the_words(self):
        for asks, typed in ((True, "left"), (False, "turn the screenleft")):
            self.setUp()
            self.box.previews("turn the screen")
            self.reply({"event": "question", "text": "Which way?", **({"asks": True} if asks else {})})
            self.assertEqual(self.field.property("selectedText"), "")
            self.box.enter()
            self.assertEqual((self.see("headline"), self.typed()), ("Which way?", "turn the screen"))
            self.box.type("left")
            self.assertEqual(self.typed(), typed)
            QTest.qWait(PAUSE)
            self.assertEqual(self.box.asked[-1]["text"], typed)

    def turned(self, seen=READ):
        """A change that goes back by itself was made, and the box asks about it."""
        self.previewed("confirm")
        self.box.enter()
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12"])
        self.box.finish(self.TURNED)
        self.assertEqual(self.see("headline"), "The screen is turned to the left.\nKeep this?")
        self.assertEqual(self.see("hint"), "Enter to keep it, Esc to go back now. It goes back by itself in 14 s.")
        QTest.qWait(seen)

    def test_enter_keeps_a_change_that_goes_back_by_itself(self):
        self.turned()
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12", "keep ab12"])
        self.box.finish({"event": "question", "kind": "answer", "text": "The screen stays this way."})
        self.assertEqual((self.see("headline"), self.see("missed"), self.see("opened")), ("The screen stays this way.", "", True))
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual(len(self.box.ran), 2, "it is kept once")

    def test_escape_puts_it_back_and_the_next_one_closes_the_box(self):
        self.turned()
        self.box.key(Qt.Key.Key_Escape)
        self.assertEqual((self.box.ran, self.see("opened")), (["apply ab12", "undo"], True))
        self.box.finish({"event": "undone", "summary": "Turn the screen to the left"})
        self.assertEqual(self.see("headline"), "Reversed: Turn the screen to the left")
        self.box.key(Qt.Key.Key_Escape)
        self.assertEqual((len(self.box.ran), self.see("opened")), (2, False))

    def test_an_enter_before_the_question_could_be_read_keeps_nothing(self):
        for _ in range(20):
            self.setUp()
            self.turned(seen=0)
            asked = self.see("movedAt")
            # Long after the one that applied it.
            self.box.set("enterAt", 5000)
            self.box.enter()
            if time.time() * 1000 - asked < 390:
                break
        self.assertEqual((self.box.ran, self.see("keepId")), (["apply ab12"], "ab12"))
        QTest.qWait(READ)
        self.box.hold_enter(repeats=5)
        self.assertEqual(self.box.ran[1:], ["keep ab12"])

    def test_nobody_is_asked_after_the_time_is_up(self):
        self.turned(seen=0)
        self.box.root.setProperty("keepUntil", time.time() * 1000 + 2500)
        self.waits_for("hint", "Enter to keep it, Esc to go back now. It goes back by itself in 2 s.")
        self.box.set("keepUntil", 1)
        self.waits_for("headline", "Nobody kept it, so it goes back to how it was.")
        QTest.qWait(READ)
        self.box.enter()
        self.box.key(Qt.Key.Key_Escape)
        self.assertEqual((self.box.ran, self.see("opened")), (["apply ab12"], False))

    def test_other_words_and_a_closed_box_end_the_question(self):
        self.turned()
        self.box.type("m")
        self.assertEqual((self.see("keepId"), self.see("headline")), ("", ""))
        self.assertEqual((self.see("backId"), self.see("backIn")), ("ab12", 14))
        self.setUp()
        self.turned()
        QTest.mouseClick(self.box.view, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(5, 5))
        self.assertEqual((self.see("opened"), self.see("keepId"), self.see("backId")), (False, "", ""))
        self.box.call("open", "")
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12"])

    def test_the_question_can_be_answered_in_words(self):
        for words in ("yes", "keep it", "Keep", "keep this resolution", "yes, keep the new screen size", "keep it like this", "looks good"):
            self.setUp()
            self.turned()
            self.box.type(words)
            QTest.qWait(PAUSE)
            self.assertEqual(self.box.asked[1:], [], "nothing is planned for it")
            self.box.enter()
            self.assertEqual((self.box.ran, self.typed()), (["apply ab12", "keep ab12"], ""), words)
            self.box.finish({"event": "question", "kind": "answer", "text": "The screen stays this way."})
            self.assertEqual((self.see("headline"), self.see("backId")), ("The screen stays this way.", ""))
        # These name something else.
        for words in ("keep the window on top", "keep the screen on"):
            self.setUp()
            self.turned()
            self.box.type(words)
            self.box.enter()
            self.assertEqual(self.box.ran, ["apply ab12"], words)
        # Without the question these are words like any other.
        self.setUp()
        self.box.type("keep it")
        QTest.qWait(PAUSE)
        self.assertEqual(self.box.asked[-1]["text"], "keep it")

    def test_a_no_to_the_question_puts_it_back(self):
        for words in ("no", "Nope.", "no thanks", "go back", "put it back", "change it back please", "don't keep it", "ndo", "do"):
            self.setUp()
            self.turned()
            self.box.type(words)
            QTest.qWait(PAUSE)
            self.assertEqual(self.box.asked[1:], [], "nothing is planned for it")
            self.box.enter()
            self.assertEqual((self.box.ran, self.typed()), (["apply ab12", "undo"], ""), words)
            self.box.finish({"event": "undone", "summary": "Turn the screen to the left"})
            self.assertEqual((self.see("headline"), self.see("backId")), ("Reversed: Turn the screen to the left", ""))
        # Without the question, and with more words, it is a request like any other.
        self.setUp()
        self.box.previews("go back")
        self.setUp()
        self.turned()
        self.box.previews("go back to workspace 2")

    def test_an_answer_that_comes_too_late_is_told_so(self):
        over = "Nobody kept it, so it goes back to how it was."
        for words in ("yes", "keep it", "nope"):
            for typed_before in (False, True):
                self.setUp()
                self.turned()
                if typed_before:
                    self.box.type(words)
                self.box.set("keepUntil", 1)
                self.waits_for("tooLate", True)
                if not typed_before:
                    self.assertEqual(self.see("headline"), over)
                    self.box.type(words)
                QTest.qWait(READ)
                self.box.enter()
                self.assertEqual((self.box.ran, self.see("headline"), self.typed()), (["apply ab12"], over, ""), words)
        # Only until something else was asked.
        self.box.type("mute it")
        self.box.enter()
        self.box.type(" yes")
        self.assertFalse(self.see("tooLate"))

    def test_a_box_opened_again_can_still_keep_a_change_of_the_screen(self):
        self.assertEqual(self.box.sent, [{"op": "waits", "seq": 0}])
        self.box.call("handleSession", json.dumps({"event": "waits", "id": "ab12", "left": 9, "seq": 0}))
        self.assertEqual((self.see("backId"), self.see("backIn"), self.see("sessionFailed")), ("ab12", 9, False))
        self.box.type("keep it")
        QTest.qWait(PAUSE)
        self.assertEqual(self.box.asked, [], "nothing is planned for it")
        self.box.enter()
        self.assertEqual(self.box.ran, ["keep ab12"])
        # A binary that does not know the word says so, and the box goes on.
        self.setUp()
        self.box.call("handleSession", json.dumps({"event": "error", "message": "a line needs `op`", "seq": 0}))
        self.assertEqual((self.see("backId"), self.see("sessionFailed"), self.see("headline")), ("", False, ""))

    def test_who_types_on_still_reads_that_it_goes_back(self):
        self.turned()
        self.box.type("mute")
        self.assertEqual(self.see("backId"), "ab12")
        self.box.set("keepUntil", 1)
        self.waits_for("backId", "")
        self.box.enter()
        self.assertEqual(self.box.ran, ["apply ab12"])

    def test_words_to_type_stand_on_a_line_of_their_own(self):
        self.previewed("confirm")
        self.box.enter()
        QTest.qWait(READ)
        self.box.enter()
        done = "The computer shuts down in 20 minutes. To stop that, type: don't shut down"
        self.box.finish({"event": "applied", "id": "ab12", "summary": "Shut down in 20 minutes", "done": done, "undoable": True})
        self.assertEqual(self.see("headline"), done + "\nType undo to reverse it.")

    def test_a_change_from_before_the_box_was_opened_again_asks_nothing(self):
        self.reopened()
        self.box.finish(self.TURNED)
        self.assertEqual((self.see("keepId"), self.see("headline")), ("", "The screen is turned to the left. Type undo to reverse it."))

    SLOW = {"event": "question", "kind": "answer", "text": "Press Enter to ask for the weather.", "on_enter": "Asking for the weather"}

    def test_an_answer_that_takes_long_waits_for_enter(self):
        self.box.previews("is it cold")
        self.reply(self.SLOW)
        self.assertEqual((self.see("phase"), self.see("headline"), len(self.box.asked)), ("note", "Press Enter to ask for the weather.", 1))
        self.box.enter()
        self.assertEqual([line.get("typing") for line in self.box.asked], [True, None])
        self.assertEqual((self.box.asked[-1]["text"], self.see("headline")), ("is it cold", "Asking for the weather"))
        # Past the time after which any other request says that it works.
        QTest.qWait(READ)
        self.assertEqual(self.see("headline"), "Asking for the weather")
        self.reply({"event": "question", "kind": "answer", "text": "4 degrees."})
        self.assertEqual((self.see("phase"), self.see("headline"), self.see("waits")), ("note", "4 degrees.", ""))
        self.assertEqual(self.box.ran, [])

    def test_an_enter_before_it_asks_counts_for_such_an_answer(self):
        self.box.previews("is it cold")
        self.box.enter()
        self.reply(self.SLOW)
        self.assertEqual((len(self.box.asked), self.see("headline")), (2, "Asking for the weather"))
        # One that says the same again is shown, and not asked for without an end.
        self.reply(self.SLOW)
        self.assertEqual((len(self.box.asked), self.see("headline")), (2, "Press Enter to ask for the weather."))

    def test_other_words_end_the_wait_for_enter(self):
        self.box.previews("is it cold")
        self.reply(self.SLOW)
        self.box.type("er")
        self.assertEqual(self.see("waits"), "")
        self.box.asks("is it colder")

    def test_typing_goes_on_while_such_an_answer_is_on_its_way(self):
        self.box.previews("weather")
        self.reply(self.SLOW)
        self.box.enter()
        self.assertEqual(self.see("headline"), "Asking for the weather")
        QTest.qWait(READ)
        self.box.type("s")
        self.assertEqual((self.typed(), self.see("phase")), ("weathers", "input"))
        self.box.asks("weathers")
        # A change that is made takes no letters.
        self.setUp()
        self.previewed("apply")
        self.box.enter()
        self.assertEqual((self.see("phase"), self.field.property("readOnly")), ("busy", True))

    def secret(self):
        self.box.previews("wifi password")
        self.reply({"event": "question", "kind": "answer", "text": "sesame", "secret": True, "found": self.ROWS})
        self.assertEqual(self.see("headline"), "sesame")

    def holds_no(self, word):
        kind = self.box.root.metaObject()
        names = [kind.property(at).name() for at in range(kind.propertyOffset(), kind.propertyCount())]
        self.assertIn("previewLine", names)
        for name in names:
            self.assertNotIn(word, json.dumps(self.see(name), default=str), name)
        self.assertFalse([text for text in self.box.texts() if word in str(text.property("text"))])

    def test_a_secret_goes_with_the_next_key(self):
        for key, text in ((0, "x"), (0, " "), (Qt.Key.Key_Left, ""), (Qt.Key.Key_Return, "\r"), (Qt.Key.Key_Down, "")):
            with self.subTest(key=key, text=text):
                self.setUp()
                self.secret()
                self.box.key(key, text)
                self.holds_no("sesame")
                self.assertEqual((self.box.ran, self.see("opened")), ([], True))

    def test_a_secret_goes_when_the_box_closes(self):
        self.secret()
        self.box.key(Qt.Key.Key_Escape)
        self.assertFalse(self.see("opened"))
        self.holds_no("sesame")
        self.setUp()
        self.secret()
        # A click beside the box.
        QTest.mouseClick(self.box.view, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(5, 5))
        self.assertFalse(self.see("opened"))
        self.holds_no("sesame")

    def test_a_secret_from_a_process_goes_too(self):
        self.box.session.setProperty("running", False)
        self.box.session.exited.emit(1, 0)
        QTest.qWait(30)
        self.box.type("wifi password")
        self.box.enter()
        self.box.finish({"event": "question", "kind": "answer", "text": "sesame", "secret": True})
        self.assertEqual(self.see("headline"), "sesame")
        # The Enter that asked is still down.
        self.box.key(Qt.Key.Key_Return, "\r", repeat=True)
        self.assertEqual(self.see("headline"), "sesame")
        self.box.type("s")
        self.holds_no("sesame")

    def test_one_more_sentence_stays_until_the_box_closes(self):
        self.box.previews("lock it")
        self.box.answer(also="A timer was lost.")
        self.box.type(" now")
        QTest.qWait(30)
        self.assertEqual(self.see("also"), "A timer was lost.")
        self.assertTrue([text for text in self.box.texts() if text.property("text") == "A timer was lost." and text.isVisible()])
        self.box.key(Qt.Key.Key_Escape)
        self.box.call("open", "")
        self.assertEqual(self.see("also"), "")

    def refused(self):
        self.box.previews("turn wifi off")
        self.reply({"event": "handoff", "reason": "No command for that.", "found": self.ROWS})
        self.assertEqual(self.see("phase"), "input")
        self.box.enter()
        self.assertEqual((self.see("headline"), len(self.see("found"))), ("No command for that.", 3))

    def test_down_and_enter_open_a_row_and_step_over_a_key(self):
        self.refused()
        # They came with the Enter, so they are not picked by the next one yet.
        self.box.key(Qt.Key.Key_Down)
        self.assertEqual(self.see("chosen"), 1)
        self.box.set("rowsAt", 300)
        self.box.enter()
        self.assertEqual(self.box.ran, [])
        QTest.qWait(READ)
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
        self.box.key(Qt.Key.Key_Down)
        self.assertEqual((self.see("chosen"), self.see("rowsOld")), (-1, True))
        self.box.asks("turn wifi offx")
        self.box.answer()
        self.assertEqual(len(self.see("found")), 0)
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
        return [text.property("text") for text in self.box.texts() if text.property("visible")]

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
                self.assertEqual(self.see("headline"), "Done. Lock. Type undo to reverse it.")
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
        self.waits_for("phase", "busy")
        self.box.leaves()
        self.assertEqual((self.see("phase"), self.see("failed")), ("busy", False))
        self.box.answer(id="ef56", summary="Gaps 12")
        self.assertEqual((self.see("phase"), self.see("headline")), ("proposal", "Gaps 12"))

    def test_an_empty_box_shows_how_the_change_from_before_ended(self):
        for event, said in ((self.DONE, "Done. Lock. Type undo to reverse it."), (self.FAILED, "that failed"), (None, self.SILENT)):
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
        self.waits_for("phase", "busy")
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
        self.assertEqual(self.see("headline"), "Done. Lock. Type undo to reverse it.")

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
        # And a second time, should the desktop change once more. Each of them is
        # a new plan in doubt, and takes two.
        for _ in range(2):
            self.box.enter()
            QTest.qWait(READ)
            self.box.enter()
            self.box.finish(self.CHANGED)
            self.assertEqual((self.see("doubt"), self.see("risky")), (said, True))
            QTest.qWait(READ)
        self.box.enter()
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

    def test_a_refusal_is_shown_and_nothing_is_applied(self):
        self.box.type("volume 250")
        self.box.enter()
        self.box.call("handleSession", json.dumps({"event": "error", "message": "out of range", "seq": self.box.asked[-1]["seq"]}))
        self.assertEqual((self.box.root.property("headline"), self.box.root.property("failed")), ("out of range", True))
        self.assertEqual(self.box.ran, [])

    # Enter before the plan.

    CLEAR = {"once": True, "leaves": "stays", "card": "lock", "about": None, "picked": False, "hides": False, "unsure": False}
    UNREAD = "apply ab12 --unread"

    def early(self, asked=False):
        """Types, and presses Enter before the plan is there."""
        if asked:
            self.box.type("lock it")
        else:
            self.box.previews("lock it")
        self.box.enter()
        self.box.set("earlyAt", 50)
        self.assertEqual((self.box.asked[-1]["text"], self.box.ran), ("lock it", []))

    def test_an_early_enter_applies_a_clear_plan(self):
        for asked in (False, True):
            with self.subTest(asked=asked):
                self.setUp()
                self.early(asked)
                self.box.answer(**self.CLEAR)
                self.assertEqual((self.box.ran, self.see("headline")), ([self.UNREAD], "Applying"))
                self.box.finish({**self.DONE, "done": "Locked the screen."})
                self.assertEqual((self.see("headline"), self.typed()), ("Locked the screen. Type undo to reverse it.", ""))

    def test_an_early_enter_is_for_no_other_plan(self):
        """It is gone with the plan, and was not the first of two."""
        doubt = {**self.CLEAR, "unsure": "left", "left": "dim it"}
        plans = {
            "to read": ("apply", {**self.CLEAR, "once": False}, 1),
            "from an older binary": ("apply", {}, 1),
            "for two": ("confirm", {**self.CLEAR, "once": False}, 2),
            "for two, and called clear": ("confirm", self.CLEAR, 2),
            "in doubt, and called clear": ("apply", doubt, 2),
            "changed, and called clear": ("apply", {**self.CLEAR, "changed": True}, 1),
        }
        for name, (tier, fields, enters) in plans.items():
            for asked in (False, True):
                with self.subTest(name, asked=asked):
                    self.setUp()
                    self.early(asked)
                    self.box.answer(tier, **fields)
                    self.assertEqual((self.see("phase"), self.box.ran), ("proposal", []))
                    for left in range(enters, 0, -1):
                        QTest.qWait(READ)
                        self.assertEqual(self.box.ran, [])
                        self.box.enter()
                    self.assertEqual(self.box.ran, ["apply ab12"])

    def test_an_early_enter_counts_for_a_second(self):
        for ago, ran in ((950, [self.UNREAD]), (1001, [])):
            with self.subTest(ago):
                self.setUp()
                self.early()
                self.box.set("earlyAt", ago)
                self.box.answer(**self.CLEAR)
                self.assertEqual(self.box.ran, ran)
        # The plan is there, and it still takes only one.
        self.box.set("enterAt", 1001)
        self.box.enter()
        self.assertEqual(self.box.ran, [self.UNREAD])

    def test_a_later_enter_on_a_slow_plan_counts_from_then(self):
        self.early()
        self.waits_for("phase", "busy")
        self.box.set("earlyAt", 990)
        self.box.set("enterAt", 990)
        self.box.enter()
        QTest.qWait(50)
        self.box.answer(**self.CLEAR)
        self.assertEqual(self.box.ran, [self.UNREAD])

    def test_a_key_drops_an_early_enter(self):
        self.early()
        self.box.type("x")
        self.box.asks("lock itx")
        self.box.answer(**self.CLEAR)
        self.assertEqual((self.see("phase"), self.box.ran), ("proposal", []))
        # So does one that brings the same words back.
        self.setUp()
        self.early()
        self.box.type("x")
        self.box.key(Qt.Key.Key_Backspace)
        self.box.asks("lock it", before=1)
        self.box.answer(**self.CLEAR)
        self.assertEqual((self.see("phase"), self.box.ran), ("proposal", []))

    def test_escape_drops_an_early_enter(self):
        self.early()
        late = self.box.asked[-1]["seq"]
        self.box.key(Qt.Key.Key_Escape)
        self.box.call("handleSession", json.dumps({**self.PLAN, **self.CLEAR, "seq": late}))
        self.box.call("open", "")
        self.box.type("lock it")
        self.box.asks("lock it", before=1)
        self.box.answer(**self.CLEAR)
        self.assertEqual((self.see("phase"), self.box.ran), ("proposal", []))

    def test_an_answer_that_is_no_plan_drops_an_early_enter(self):
        for event in ({"event": "question", "text": "Which theme?"}, {"event": "handoff", "reason": "No."}, {"event": "error", "message": "No."}):
            with self.subTest(event["event"]):
                self.setUp()
                self.early()
                self.reply(event)
                self.assertEqual((self.see("phase"), self.see("early")), ("note", ""))
                # A plan that came behind it would be for nobody.
                self.box.answer(**self.CLEAR)
                self.assertEqual(self.box.ran, [])

    def test_a_session_that_dies_drops_an_early_enter(self):
        self.early()
        self.box.session.setProperty("running", False)
        self.box.session.exited.emit(1, 0)
        self.assertEqual(self.box.ran, ["ask"])
        self.box.finish({**self.PLAN, **self.CLEAR})
        self.assertEqual((self.see("phase"), self.box.ran), ("proposal", ["ask"]))

    def test_an_early_enter_does_not_come_back_with_its_words(self):
        self.early()
        before = len(self.box.asked)
        self.box.type("x")
        self.box.key(Qt.Key.Key_Backspace)
        self.box.asks("lock it", before)
        # As if all of that took no time.
        self.box.set("earlyAt", 50)
        self.box.answer(**self.CLEAR)
        self.assertEqual((self.see("phase"), self.box.ran), ("proposal", []))

    def test_an_early_enter_is_for_the_words_it_was_pressed_on(self):
        self.early()
        # Not by a key, so nothing has dropped it yet.
        self.field.setProperty("text", "gaps 12")
        self.box.answer(**self.CLEAR)
        self.assertEqual(self.box.ran, [])

    def test_the_plan_after_the_download_is_not_applied_by_the_enter_before_it(self):
        self.downloaded()
        self.box.answer(**self.CLEAR)
        self.assertEqual((self.see("phase"), self.box.ran[-1]), ("proposal", "setup --model-only --json"))

    def test_a_clear_plan_needs_no_time_on_screen(self):
        for seen, ran in ((0, self.UNREAD), (500, "apply ab12")):
            with self.subTest(seen):
                self.setUp()
                self.box.previews("lock it")
                self.box.answer(**self.CLEAR)
                self.assertEqual(self.box.ran, [])
                self.box.set("planShownAt", seen)
                self.box.enter()
                self.assertEqual(self.box.ran, [ran])

    def test_two_quick_enters_are_one(self):
        # The plan comes between the two.
        for fields, ran in ((self.CLEAR, [self.UNREAD]), ({}, [])):
            self.setUp()
            self.early()
            self.box.answer(**fields)
            self.box.set("planShownAt", 500)
            self.box.set("enterAt", 300)
            self.box.enter()
            self.assertEqual(self.box.ran, ran)
        # The change is made between the two.
        self.setUp()
        self.early()
        self.box.answer(**self.CLEAR)
        self.box.finish(self.DONE)
        self.box.set("enterAt", 300)
        self.box.enter()
        self.assertEqual((self.box.ran, len(self.box.asked), self.see("phase")), ([self.UNREAD], 1, "note"))
        # And an answer that waited is not asked for again.
        self.setUp()
        self.box.previews("lock it")
        self.reply({"event": "handoff", "reason": "No."})
        self.box.enter()
        self.box.set("enterAt", 300)
        self.box.enter()
        self.assertEqual((len(self.box.asked), self.see("headline")), (1, "No."))

    def test_a_plan_that_cannot_be_reversed_comes_back_for_one_more_enter(self):
        says = "Undo cannot reverse this. Press Enter to do it anyway."
        back = {**self.PLAN, "tier": "confirm", "once": False, "message": says}
        self.early()
        self.box.answer(**self.CLEAR)
        self.box.finish(back)
        self.assertEqual((self.see("phase"), self.see("hint"), self.box.ran), ("proposal", says, [self.UNREAD]))
        self.box.set("enterAt", 300)
        self.box.enter()
        self.assertEqual(self.box.ran, [self.UNREAD])
        QTest.qWait(READ)
        self.box.enter()
        self.assertEqual(self.box.ran, [self.UNREAD, "apply ab12"])
        # In a box that was opened again it is told next to the newer words.
        self.setUp()
        self.early()
        self.box.answer(**self.CLEAR)
        self.box.key(Qt.Key.Key_Escape)
        self.box.call("open", "")
        self.box.type("g")
        self.box.finish(back)
        self.assertEqual(self.see("missed"), "lock it: not done yet, because undo cannot reverse it. Ask again")

    def test_a_plan_for_two_that_changed_takes_two_more(self):
        """The Enter before it was for another plan, or for none yet."""
        switch = {**self.CHANGED, "id": "cd34", "tier": "confirm", "once": False}
        for early in (True, False):
            with self.subTest(early=early):
                self.setUp()
                if early:
                    self.early()
                    self.box.answer(**self.CLEAR)
                else:
                    self.previewed("apply")
                    self.box.enter()
                ran = self.box.ran
                self.assertEqual(len(ran), 1)
                self.box.finish(switch)
                for _ in range(2):
                    self.assertEqual((self.see("phase"), self.box.ran), ("proposal", ran))
                    QTest.qWait(READ)
                    self.box.enter()
                self.assertEqual(self.box.ran, [*ran, "apply cd34"])

    def test_the_line_after_a_change_says_what_was_done(self):
        for event, line in (
            ({"done": "Paused the music."}, "Paused the music. Type undo to reverse it."),
            ({"done": "Skipped.", "undoable": False}, "Skipped."),
            ({"done": "Muted the sound.\nUsing Nord."}, "Muted the sound.\nUsing Nord.\nType undo to reverse it."),
            ({"done": None, "summary": "Volume: 65% to 40%"}, "Done. Volume: 65% to 40%. Type undo to reverse it."),
            ({"summary": "Mute the sound\nUse Nord.", "undoable": False, "note": "An old error is in the way."}, "Done. Mute the sound, Use Nord. This one has no automatic undo. An old error is in the way."),
        ):
            with self.subTest(line):
                self.setUp()
                self.previewed("apply")
                self.box.enter()
                self.box.finish({**self.DONE, **event})
                self.assertEqual(self.see("headline"), line)

    # The rows under the plan.

    PLAY = {"place": "do", "title": "Play the music", "card": "media.play"}
    PAUSE = {"place": "do", "title": "Pause the music", "card": "media.pause"}
    MUTE = {"place": "key", "title": "Mute", "keys": "XF86AudioMute", "whose": "your key"}
    AUDIO = {"place": "menu", "title": "Setup > Audio", "open": "menu:setup.audio"}

    def matched(self, *rows, old=500):
        """Rows for words that are still being typed, `old` ms on screen."""
        self.box.previews("pause the music")
        self.box.rows(*rows)
        self.box.set("rowsAt", old)

    def picks(self):
        return [line for line in self.box.said if line["op"] == "pick"]

    def titles(self):
        """What can be seen of the rows."""
        return [line for line in self.lines() if line in [row["title"] for row in self.see("found")]]

    def test_the_box_asks_for_three_rows_and_shows_them_before_the_plan(self):
        self.matched(self.PLAY, self.MUTE, self.AUDIO)
        self.assertEqual(self.box.asked[-1]["rows"], 3)
        self.assertEqual((self.see("phase"), self.titles()), ("input", ["Play the music", "Mute", "Setup > Audio"]))
        for text in ("Down picks one of these:", "your key, XF86AudioMute", "Menu"):
            self.assertIn(text, self.lines())
        self.box.answer(**self.CLEAR)
        self.assertEqual((self.see("phase"), len(self.titles())), ("proposal", 3))
        # Enter without Down is about the plan.
        self.box.enter()
        self.assertEqual((self.box.ran, self.picks()), ([self.UNREAD], []))

    def test_rows_for_older_words_are_gray_and_cannot_be_picked(self):
        self.matched(self.PLAY, self.MUTE)
        part = next(item for item in self.box.root.findChildren(QQuickItem) if item.metaObject().indexOfProperty("rowHeight") >= 0)
        self.assertEqual(part.opacity(), 1)
        self.assertNotIn("Enter to pick this one, Esc to cancel.", self.lines())
        self.box.key(Qt.Key.Key_Down)
        self.assertEqual(self.see("chosen"), 0)
        self.assertIn("Enter to pick this one, Esc to cancel.", self.lines())
        self.box.type("x")
        self.assertEqual((self.titles(), self.see("chosen"), part.opacity() < 1), (["Play the music", "Mute"], -1, True))
        self.box.key(Qt.Key.Key_Down)
        self.assertEqual(self.see("chosen"), -1)
        self.box.click("Play the music")
        self.assertEqual((self.picks(), self.see("rowsOld")), ([], True))
        # With the answer they are gone, if it brought no new ones.
        self.box.asks("pause the musicx")
        self.reply({"event": "handoff", "reason": "No."})
        self.assertEqual(self.titles(), [])

    def test_words_that_are_not_asked_about_take_the_rows_away(self):
        self.box.previews("pau")
        self.box.rows(self.PLAY)
        self.box.key(Qt.Key.Key_Backspace)
        QTest.qWait(PAUSE)
        self.assertEqual(self.see("found"), [])

    def test_new_rows_clear_the_choice(self):
        self.matched(self.PLAY, self.MUTE)
        self.box.key(Qt.Key.Key_Down)
        self.box.type("x")
        self.box.asks("pause the musicx")
        self.box.rows(self.MUTE, self.PLAY)
        self.assertEqual(self.see("chosen"), -1)
        self.box.enter()
        self.assertEqual(self.picks(), [])
        # Rows that come while there is no key do so as well.
        self.box.key(Qt.Key.Key_Down)
        self.box.rows(self.AUDIO)
        self.assertEqual(self.see("chosen"), -1)

    def test_a_young_row_is_not_picked_by_key_or_mouse(self):
        for how in (lambda: self.box.enter(), lambda: self.box.click("Play the music")):
            self.setUp()
            self.matched(self.PLAY)
            self.box.answer(card="media.pause")
            self.box.set("planShownAt", 500)
            self.box.set("movedAt", 500)
            self.box.key(Qt.Key.Key_Down)
            self.box.set("rowsAt", 200)
            how()
            self.assertEqual((self.picks(), self.box.ran), ([], []))
            self.box.set("rowsAt", 450)
            how()
            self.assertEqual(len(self.picks()), 1)

    def test_a_row_that_just_moved_is_not_picked_by_mouse(self):
        self.matched(self.PLAY)
        # The plan pushes the row down, and the pointer may be over another one.
        self.box.answer(card="media.pause")
        self.box.set("movedAt", 200)
        self.box.click("Play the music")
        self.assertEqual(self.picks(), [])
        self.box.key(Qt.Key.Key_Down)
        self.box.enter()
        self.assertEqual(len(self.picks()), 1)

    def picked(self, **plan):
        """Down and Enter on the second row, and the plan for it."""
        self.matched(self.PLAY, self.MUTE, self.AUDIO)
        self.box.answer(card="media.pause")
        self.box.key(Qt.Key.Key_Down)
        self.box.key(Qt.Key.Key_Down)
        of = self.box.asked[-1]["seq"]
        self.box.enter()
        self.assertEqual(self.picks(), [{"op": "pick", "seq": of + 1, "of": of, "row": 1}])
        self.box.call("handleSession", json.dumps({**self.PLAN, "id": "cd34", "picked": True, "seq": of + 1, **plan}))

    def test_a_pick_that_is_clear_runs_at_once(self):
        self.picked(once=True, leaves="stays")
        self.assertEqual(self.box.ran, ["apply cd34 --unread"])

    def test_a_pick_that_is_not_clear_shows_its_plan(self):
        for tier, enters in (("apply", 1), ("confirm", 2)):
            with self.subTest(tier):
                self.setUp()
                self.picked(tier=tier, once=False)
                self.assertEqual((self.box.ran, self.see("phase")), ([], "proposal"))
                for _ in range(enters):
                    self.assertEqual(self.box.ran, [])
                    QTest.qWait(READ)
                    self.box.enter()
                self.assertEqual(self.box.ran, ["apply cd34"])

    def test_an_enter_on_the_plan_is_not_the_first_of_two_for_a_picked_row(self):
        self.matched(self.PLAY)
        self.box.answer("confirm", card="media.pause")
        QTest.qWait(READ)
        self.box.enter()
        self.assertTrue(self.see("pressed"))
        self.box.key(Qt.Key.Key_Down)
        self.box.enter()
        seq = self.picks()[0]["seq"]
        # At once, before the box says that it is thinking.
        self.box.call("handleSession", json.dumps({**self.PLAN, "seq": seq, "id": "cd34", "tier": "confirm"}))
        self.assertEqual((self.see("planId"), self.see("pressed")), ("cd34", False))
        for _ in range(2):
            self.assertEqual(self.box.ran, [])
            QTest.qWait(READ)
            self.box.enter()
        self.assertEqual(self.box.ran, ["apply cd34"])

    def test_a_box_opened_again_has_no_rows_from_before(self):
        self.matched(self.PLAY)
        self.box.key(Qt.Key.Key_Escape)
        self.assertFalse(self.see("opened"))
        self.box.call("open", "")
        self.assertEqual((self.see("opened"), self.see("found"), self.titles()), (True, [], []))

    def test_a_key_drops_a_pick(self):
        self.matched(self.PLAY)
        self.box.key(Qt.Key.Key_Down)
        self.box.enter()
        seq = self.picks()[0]["seq"]
        self.box.type("x")
        self.box.call("handleSession", json.dumps({**self.PLAN, **self.CLEAR, "seq": seq}))
        self.assertEqual((self.box.ran, self.see("phase")), ([], "input"))

    def test_the_row_that_is_the_plan_is_left_out_and_counted(self):
        self.matched(self.PAUSE, self.PLAY)
        self.box.key(Qt.Key.Key_Down)
        self.assertEqual(self.titles(), ["Pause the music", "Play the music"])
        self.box.answer(card="media.pause", summary="Pause the music")
        # The one that was chosen is the plan now, so Enter is about the plan. Its
        # words are on screen once, as the plan.
        self.assertEqual((self.titles(), self.see("rowsShown"), self.see("chosen")), (["Pause the music", "Play the music"], 1, -1))
        self.box.key(Qt.Key.Key_Down)
        self.box.enter()
        self.assertEqual(self.picks()[0]["row"], 1)

    def test_the_rows_for_other_apps_stay_beside_the_plan_for_one(self):
        nightly, zed = ({"place": "do", "title": title, "card": "open.app"} for title in ("Open Firefox Nightly", "Open Zed"))
        plan = {**self.GOES, "summary": "Open Firefox"}
        self.matched(nightly, zed)
        self.box.answer(**plan)
        self.assertEqual((self.titles(), self.see("rowsShown")), (["Open Firefox Nightly", "Open Zed"], 2))
        # One that was chosen before the plan came is still what Enter is about.
        self.setUp()
        self.matched(nightly, self.PLAY)
        self.box.key(Qt.Key.Key_Down)
        self.box.answer(**plan)
        self.assertEqual(self.see("chosen"), 0)
        self.box.enter()
        self.assertEqual((self.box.ran, [pick["row"] for pick in self.picks()]), ([], [0]))

    def test_a_picked_row_is_left_out_beside_its_plan(self):
        """The plan for a setting has other words than its row."""
        self.picked(tier="confirm", card="text.size", summary="Scale: 1 to 2")
        self.assertEqual(self.titles(), ["Play the music", "Mute", "Setup > Audio"])
        self.setUp()
        self.matched({**self.PLAY, "title": "Make everything bigger", "card": "text.size"}, self.PAUSE)
        self.box.key(Qt.Key.Key_Down)
        self.box.enter()
        seq = self.picks()[0]["seq"]
        self.box.call("handleSession", json.dumps({**self.PLAN, "seq": seq, "card": "text.size", "summary": "Scale: 1 to 2", "tier": "confirm"}))
        self.assertEqual((self.see("phase"), self.titles(), self.see("picking")), ("proposal", ["Pause the music"], None))

    def test_a_choice_outlasts_the_plan_that_comes_after_it(self):
        self.matched(self.PLAY)
        self.box.enter()
        self.box.key(Qt.Key.Key_Down)
        self.box.set("enterAt", 500)
        self.box.answer(**self.CLEAR)
        # Down came after that Enter, so it was not about the plan any more.
        self.assertEqual((self.box.ran, self.see("chosen")), ([], 0))
        self.box.enter()
        self.assertEqual((self.box.ran, len(self.picks())), ([], 1))

    def test_rows_that_are_gone_are_asked_for_again(self):
        self.matched(self.PLAY)
        self.box.key(Qt.Key.Key_Down)
        self.box.enter()
        self.box.call("handleSession", json.dumps({"event": "skipped", "seq": self.picks()[0]["seq"]}))
        self.assertEqual(self.see("found"), [])
        self.box.asks("pause the music", before=1)
        # So they are when the session left while nothing was typed.
        self.setUp()
        self.matched(self.PLAY)
        self.box.answer(card="media.pause")
        self.box.session.setProperty("running", False)
        self.box.session.exited.emit(0, 0)
        self.box.key(Qt.Key.Key_Down)
        self.box.enter()
        self.box.asks("pause the music", before=1)
        self.assertEqual((self.picks(), self.box.ran), ([], []))

    def test_a_key_that_makase_cannot_press_is_named(self):
        self.matched({"place": "key", "title": "Network", "keys": "SUPER CTRL + N"})
        self.box.key(Qt.Key.Key_Down)
        self.box.enter()
        self.box.call("handleSession", json.dumps({"event": "skipped", "seq": self.picks()[0]["seq"]}))
        self.assertEqual((self.see("phase"), self.see("headline")), ("note", "Makase cannot run that one from here. Its key is SUPER CTRL + N."))

    def test_a_row_with_a_menu_opens_it(self):
        self.matched(self.AUDIO)
        self.box.key(Qt.Key.Key_Down)
        self.box.enter()
        self.assertEqual((self.box.ran, self.picks()), (["open menu:setup.audio"], []))

    WHICH = {"event": "question", "text": "Which one?", "rows": [
        {"place": "do", "title": "Open Files", "card": "open.app"}, {"place": "do", "title": "Open the folder Files", "card": "open.folder"}]}

    def test_a_question_brings_rows_to_pick(self):
        for beside in (True, False):
            with self.subTest(beside=beside):
                self.setUp()
                self.box.previews("files")
                if beside:
                    self.box.rows(self.PLAY)
                    self.box.key(Qt.Key.Key_Down)
                self.reply(self.WHICH)
                # The session counts among these from now on, so no others may be
                # on screen. The question itself waits for Enter.
                self.assertEqual((self.titles(), self.see("phase"), self.see("chosen")), (["Open Files", "Open the folder Files"], "input", -1))
                self.box.enter()
                self.assertEqual((self.see("headline"), len(self.titles())), ("Which one?", 2))
                self.box.set("rowsAt", 500)
                self.box.key(Qt.Key.Key_Down)
                self.box.key(Qt.Key.Key_Down)
                self.box.enter()
                self.assertEqual([(pick["of"], pick["row"]) for pick in self.picks()], [(self.box.asked[-1]["seq"], 1)])

    def test_a_question_shows_all_there_is_to_choose_from(self):
        self.box.previews("cancel the timer")
        self.reply({**self.WHICH, "rows": [{"place": "do", "title": f"Cancel timer {n}", "card": "timer.stop"} for n in range(6)]})
        self.box.enter()
        self.assertEqual(len(self.titles()), 6)
        self.box.set("rowsAt", 500)
        for _ in range(6):
            self.box.key(Qt.Key.Key_Down)
        self.box.enter()
        self.assertEqual([pick["row"] for pick in self.picks()], [5])

    def test_rows_keep_what_is_below_them_in_its_place(self):
        part = next(item for item in self.box.root.findChildren(QQuickItem) if item.metaObject().indexOfProperty("rowHeight") >= 0)
        self.matched(self.PLAY)
        one = part.height()
        self.box.rows(self.PLAY, {**self.MUTE, "title": "a long title " * 30}, self.AUDIO)
        self.box.view.grabWindow()
        self.assertEqual(part.height(), one)
        self.assertLessEqual(part.childrenRect().height(), one + 2)
        top = part.y()
        self.box.answer()
        self.box.view.grabWindow()
        self.assertGreater(part.y(), top)

    def test_an_older_session_works_as_it_did(self):
        """It sends no rows before the plan, and none of the newer fields."""
        self.box.previews("turn wifi off")
        self.reply({**self.PLAN, "hides": False, "unsure": False, "found": self.ROWS})
        self.assertEqual(self.see("found"), [])
        self.box.set("planShownAt", 200)
        self.box.enter()
        self.assertEqual((self.box.ran, len(self.see("found"))), ([], 3))
        QTest.qWait(READ)
        self.box.enter()
        self.box.finish({"event": "applied", "summary": "Lock the screen", "undoable": True, "note": None})
        self.assertEqual((self.box.ran, self.see("headline")), (["apply ab12"], "Done. Lock the screen. Type undo to reverse it."))
        self.assertEqual({line["op"] for line in self.box.said}, {"ask"})

    def test_a_title_with_markup_is_only_text(self):
        title = '<b>Firefox</b>: <img src="https://example.com/a.png"> <a href="x">a</a> &amp; %1'
        self.matched({**self.PLAY, "title": title + " row"})
        self.box.answer(about=title, card="window.close")
        for text in (title, title + " row"):
            self.assertIn(text, self.lines())
        for text in self.box.texts():
            plain_text = QQmlExpression(self.box.view.rootContext(), text, "textFormat").evaluate()[0]
            self.assertEqual(plain_text, Qt.TextFormat.PlainText.value, text.property("text"))
        self.box.type("x")
        self.assertEqual(self.see("about"), "")

    # A plan that opens something.

    GOES = {**CLEAR, "leaves": "goes", "card": "open.app"}
    OPENED = {"event": "applied", "summary": "Open Firefox", "done": "Opening Firefox.", "undoable": False, "note": None, "opened": True}

    def goes(self):
        self.box.previews("firefox")
        self.box.answer(**self.GOES)
        self.box.enter()
        self.assertEqual((self.box.ran, self.see("opened")), ([self.UNREAD], True))
        return next(timer for timer in self.box.root.findChildren(QObject) if timer.property("interval") == 300)

    def test_what_opens_something_keeps_the_keyboard_for_a_moment(self):
        for first in (True, False):
            with self.subTest(first=first):
                self.setUp()
                timer = self.goes()
                self.assertTrue(timer.property("running"))
                if first:
                    self.box.finish(self.OPENED)
                # The second of two quick taps goes nowhere.
                self.box.enter()
                self.box.type("x")
                self.assertEqual((self.see("opened"), self.typed(), self.box.ran), (True, "firefox", [self.UNREAD]))
                timer.triggered.emit()
                self.assertFalse(self.see("opened"))
                if not first:
                    self.box.finish(self.OPENED)
                self.assertFalse(self.see("opened"))
                self.box.call("open", "")
                self.assertEqual((self.see("phase"), self.typed()), ("input", ""))

    def test_the_box_goes_by_itself_after_300_ms(self):
        self.goes()
        self.box.finish(self.OPENED)
        self.waits_for("opened", False)

    def test_what_fails_to_open_is_told(self):
        for how, says in ((lambda: self.box.finish(self.FAILED), "that failed"), (self.leaves_silently, self.SILENT)):
            for closed in (False, True):
                with self.subTest(says, closed=closed):
                    self.setUp()
                    timer = self.goes()
                    if closed:
                        timer.triggered.emit()
                        self.assertFalse(self.see("opened"))
                    how()
                    QTest.qWait(READ)
                    self.assertEqual((self.see("opened"), self.see("headline"), self.typed()), (True, says, "firefox"))
        # Something to read about it keeps the box too, or brings it back.
        for closed in (False, True):
            with self.subTest("note", closed=closed):
                self.setUp()
                timer = self.goes()
                if closed:
                    timer.triggered.emit()
                    self.assertFalse(self.see("opened"))
                self.box.finish({**self.OPENED, "note": "An old error is in the way."})
                QTest.qWait(READ)
                self.assertEqual((self.see("opened"), self.see("headline"), self.typed()), (True, "Opening Firefox. An old error is in the way.", ""))

    def leaves_silently(self):
        self.box.leaves()

    def test_escape_closes_what_opens_something_at_once(self):
        timer = self.goes()
        self.box.key(Qt.Key.Key_Escape)
        self.assertEqual((self.see("opened"), timer.property("running")), (False, False))

    def test_a_pick_can_close_the_box_first(self):
        self.picked(once=True, leaves="first", hides=True)
        self.waits_for("opened", False)
        self.assertEqual((self.box.ran, self.see("opened")), (["apply cd34 --unread"], False))

    # The list of failed requests.

    def missed(self):
        return [(line["text"], line["why"], line["near"]) for line in self.box.said if line["op"] == "missed"]

    def left_plan(self, seen=500, misses=True, **fields):
        """A plan that stood for so long, on words nobody pressed Enter on."""
        self.box.previews("make it cozy")
        self.box.rows({**self.PLAY, "card": "night.on"})
        self.box.answer(card="theme.dark", **({"misses": True} if misses else {}), **fields)
        self.box.set("planShownAt", seen)

    def erase(self, count):
        for _ in range(count):
            self.box.key(Qt.Key.Key_Backspace)

    def test_nothing_is_told_while_the_list_is_off(self):
        for words in ("volume 5", None):
            self.setUp()
            self.left_plan(misses=False)
            if words:
                self.erase(12)
                self.box.type(words)
                self.box.enter()
            self.box.key(Qt.Key.Key_Escape)
            self.assertEqual({line["op"] for line in self.box.said}, {"ask"})
            self.assertFalse(self.box.session.property("running"))
        # It was on, and the last answer says nothing about it.
        self.setUp()
        self.left_plan()
        self.box.type("x")
        self.box.asks("make it cozyx")
        self.reply({"event": "handoff", "reason": "No."})
        self.box.enter()
        self.box.key(Qt.Key.Key_Escape)
        self.assertEqual(self.missed(), [])

    def test_a_plan_the_user_closed_is_told(self):
        for fields, why in (({}, "not_taken"), ({"unsure": "guess"}, "unsure")):
            with self.subTest(why):
                self.setUp()
                self.left_plan(**fields)
                self.box.key(Qt.Key.Key_Escape)
                self.assertEqual(self.missed(), [("make it cozy", why, ["theme.dark", "night.on"])])
        # Not one that was hardly there.
        self.setUp()
        self.left_plan(seen=200)
        self.box.key(Qt.Key.Key_Escape)
        self.assertEqual(self.missed(), [])

    def test_a_plan_is_told_when_the_next_words_are_other_ones(self):
        told = [("make it cozy", "not_taken", ["theme.dark", "night.on"])]
        for erased, words, missed in ((12, "volume 5", told), (4, "warmer", []), (7, "the bar red", told), (12, "undo", told)):
            with self.subTest(words):
                self.setUp()
                self.left_plan()
                self.erase(erased)
                self.assertEqual(self.missed(), [], "nobody knows yet what comes next")
                self.box.type(words)
                self.box.enter()
                self.assertEqual(self.missed(), missed)
                self.box.key(Qt.Key.Key_Escape)
                self.assertEqual(self.missed(), missed)
        # Closed half way, nothing came next.
        self.setUp()
        self.left_plan()
        self.erase(4)
        self.box.key(Qt.Key.Key_Escape)
        self.assertEqual(self.missed(), told)

    def test_a_word_that_was_not_written_out_is_not_told(self):
        for first, more, missed in (("mut", "e", []), ("mute the so", "und", []), ("mut", " x", []), ("mute", "", [("mute", "not_taken", ["lock"])])):
            with self.subTest(first + more):
                self.setUp()
                self.box.previews(first)
                self.box.answer(card="lock", misses=True)
                self.box.set("planShownAt", 500)
                if more:
                    self.box.type(more)
                else:
                    self.erase(1)
                    self.box.type("sic up")
                self.box.enter()
                self.assertEqual(self.missed(), missed)

    def test_a_plan_that_was_taken_is_not_told(self):
        self.left_plan()
        self.box.enter()
        self.box.finish(self.DONE)
        self.box.key(Qt.Key.Key_Escape)
        self.assertEqual(self.missed(), [])

    def test_a_refusal_is_told_once_it_was_read_and_left(self):
        for event in ({"event": "handoff", "reason": "No."}, {"event": "error", "message": "No."}):
            for how in (lambda: self.box.type("x"), lambda: self.box.key(Qt.Key.Key_Escape)):
                with self.subTest(event["event"]):
                    self.setUp()
                    self.box.type("make it cozy")
                    self.box.enter()
                    self.box.rows({**self.PLAY, "card": "night.on"})
                    self.reply({**event, "misses": True})
                    self.assertEqual(self.missed(), [])
                    how()
                    self.assertEqual(self.missed(), [("make it cozy", "refused", ["night.on"])])
        # Half a word that fits nothing is no request yet.
        self.setUp()
        self.box.previews("make it co")
        self.reply({"event": "handoff", "reason": "No.", "misses": True})
        self.box.type("z")
        self.box.key(Qt.Key.Key_Escape)
        self.assertEqual(self.missed(), [])

    def test_a_pick_is_told_and_an_answer_is_not(self):
        self.box.previews("make it cozy")
        self.box.rows(self.PLAY, {**self.PLAY, "card": "night.on"})
        self.box.answer(card="theme.dark", misses=True)
        self.box.set("rowsAt", 500)
        self.box.key(Qt.Key.Key_Down)
        self.box.key(Qt.Key.Key_Down)
        self.box.enter()
        self.assertEqual(self.missed(), [("make it cozy", "other_row", ["night.on", "theme.dark", "media.play"])])
        self.assertEqual(len(self.picks()), 1)
        self.setUp()
        self.box.type("files")
        self.box.enter()
        self.reply({**self.WHICH, "misses": True})
        self.box.set("rowsAt", 500)
        self.box.key(Qt.Key.Key_Down)
        self.box.enter()
        self.assertEqual((len(self.picks()), self.missed()), (1, []))

    def test_an_undo_within_a_minute_is_told(self):
        for ago, missed in ((1000, [("make it cozy", "undone", ["theme.dark"])]), (61000, [])):
            with self.subTest(ago):
                self.setUp()
                self.left_plan()
                self.box.enter()
                self.box.finish(self.DONE)
                made = self.see("made")
                self.assertLess(abs(made["at"] - time.time() * 1000), 60000)
                self.box.root.setProperty("made", {**made, "at": time.time() * 1000 - ago})
                self.box.type("undo")
                self.box.enter()
                self.assertEqual(self.missed(), [])
                self.box.finish({"event": "undone", "summary": "Lock"})
                self.assertEqual(self.missed(), missed)
                # The next undo is about an older change.
                self.box.type("undo")
                self.box.enter()
                self.box.finish({"event": "undone", "summary": "Lock"})
                self.assertEqual(self.missed(), missed)

    def shell(self):
        made = QQmlComponent(self.box.view.engine())
        made.setData(b"import QtQuick\nQtObject { property int hidden: 0; function hide(id) { hidden += 1 } }", QUrl())
        shell = made.create()
        self.assertTrue(shell, made.errorString())
        shell.setParent(self.box.view)
        self.box.root.setProperty("shell", shell)
        return shell

    def test_the_session_reads_what_it_was_told_as_the_box_closed(self):
        shell = self.shell()
        self.box.key(Qt.Key.Key_Escape)
        self.assertEqual((shell.property("hidden"), self.box.session.property("running")), (1, False))
        # The shell unloads the box, and with it the session, once it hears of it.
        self.box.call("open", "")
        self.left_plan()
        self.box.key(Qt.Key.Key_Escape)
        self.assertEqual([line["op"] for line in self.box.said][-3:], ["missed", "drop", "quit"])
        self.assertEqual((self.see("opened"), shell.property("hidden"), self.box.session.property("running")), (False, 1, True))
        self.box.session.setProperty("running", False)
        self.box.session.exited.emit(0, 0)
        self.assertEqual(shell.property("hidden"), 2)

    def test_a_session_that_does_not_leave_is_stopped(self):
        self.left_plan()
        self.box.key(Qt.Key.Key_Escape)
        for _ in range(300):
            if not self.box.session.property("running"):
                break
            QTest.qWait(10)
        self.assertFalse(self.box.session.property("running"))

    def test_a_box_opened_again_meanwhile_gets_a_session_of_its_own(self):
        shell = self.shell()
        self.left_plan()
        self.box.key(Qt.Key.Key_Escape)
        self.box.call("open", "")
        self.box.session.setProperty("running", False)
        self.box.session.exited.emit(15, 1)
        QTest.qWait(30)
        self.assertEqual((shell.property("hidden"), self.box.session.property("running"), self.see("sessionFailed")), (0, True, False))
        # What was typed until then went to the one that left, and is asked again.
        self.left_plan()
        self.box.key(Qt.Key.Key_Escape)
        self.box.call("open", "")
        self.box.previews("gaps 12")
        before = len(self.box.asked)
        self.box.session.setProperty("running", False)
        self.box.session.exited.emit(0, 0)
        self.box.asks("gaps 12", before)
        self.box.answer(summary="Gaps 12")
        self.assertEqual((self.see("phase"), self.see("headline"), self.box.ran), ("proposal", "Gaps 12", []))

    def test_the_list_is_turned_on_by_enter_and_by_nothing_else(self):
        says = {"event": "question", "text": "Keeps a list."}
        for word in ("on", "off", "clear"):
            with self.subTest(word):
                self.setUp()
                self.box.previews(f"/misses {word}")
                self.reply(says)
                # What Enter would do is there to read.
                self.assertEqual((self.see("headline"), self.see("hint"), self.box.ran), ("Keeps a list.", "Enter to apply, Esc to cancel.", []))
                self.box.enter()
                self.assertEqual(self.box.ran, [f"misses {word}"])
                self.box.proc.property("stdout").read.emit("The list is so.")
                self.box.leaves()
                self.assertEqual((self.see("phase"), self.see("headline"), self.see("failed"), self.see("missed")), ("note", "The list is so.", False, ""))
        # Enter need not wait for the session.
        self.setUp()
        self.box.previews("/misses on")
        self.box.enter()
        self.assertEqual(self.box.ran, ["misses on"])
        self.box.finish(self.FAILED)
        self.assertEqual((self.see("headline"), self.see("failed")), ("that failed", True))
        for words in ("/misses", "/misses show", "/misses on now", "misses on", "/missesX on"):
            with self.subTest(words):
                self.setUp()
                self.box.type(words)
                self.box.enter()
                self.reply(says)
                QTest.qWait(READ)
                self.box.enter()
                self.assertEqual(self.box.ran, [])

    def test_escape_does_not_stop_the_list_from_being_cleared(self):
        shell = self.shell()
        self.box.type("/misses clear")
        self.box.enter()
        self.box.key(Qt.Key.Key_Escape)
        self.assertEqual((self.box.proc.property("running"), shell.property("hidden")), (True, 0))
        self.box.leaves()
        self.assertEqual(shell.property("hidden"), 1)


class ToldTest(unittest.TestCase):
    """The change takes the box away, and the next one says how it ended."""

    FONT = {"event": "applied", "summary": "Font", "done": "The font is Hack.", "undoable": True}

    def made(self, **how):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        box = Box(folder.name, **how)
        self.addCleanup(box.view.close)
        return box

    def test_a_box_that_was_loaded_anew_comes_back_with_the_news(self):
        box = self.made(opens=False)
        QTest.qWait(200)
        self.assertEqual(plain(box.news.property("runs")), ["told --heard"])
        self.assertFalse(box.root.property("opened"), "nothing ended, so nothing comes")
        box.news.property("stdout").read.emit(json.dumps(self.FONT))
        QTest.qWait(30)
        self.assertTrue(box.root.property("opened"))
        self.assertIn("The font is Hack.", box.root.property("headline"))
        # Whoever types now may mean another window.
        box.previews("lock it")
        box.answer(once=True)
        self.assertEqual((box.root.property("once"), box.root.property("cameBack")), (False, True))

    def test_a_box_that_was_opened_asks_for_no_news(self):
        box = self.made()
        QTest.qWait(200)
        self.assertFalse(plain(box.news.property("runs")))

    def test_news_is_not_shown_over_words(self):
        box = self.made(opens=False)
        QTest.qWait(200)
        box.call("open", "")
        QTest.qWait(30)
        box.type("lo")
        box.news.property("stdout").read.emit(json.dumps(self.FONT))
        self.assertNotIn("Hack", box.root.property("headline"))

    def test_what_the_service_passes_on_is_shown(self):
        box = self.made(opens=False)
        for payload in ("{}", "", "no", json.dumps({"event": "proposal", "id": "x"})):
            box.call("open", payload)
            self.assertEqual(box.root.property("phase"), "input", payload)
        box.call("open", json.dumps({"event": "error", "message": "that failed"}))
        self.assertEqual((box.root.property("headline"), box.root.property("failed")), ("that failed", True))

    def test_the_service_asks_as_the_shell_starts(self):
        box = self.made(kept=True)
        made = QQmlComponent(box.view.engine())
        made.setData(b"import QtQuick; QtObject { property var got: []; function summon(id, line) { got = got.concat([id, line]) } }", QUrl())
        shell = made.create()
        box.service.setProperty("shell", shell)
        runs = [child for child in box.service.findChildren(QObject) if child.metaObject().indexOfProperty("runs") >= 0]
        told = next(child for child in runs if plain(child.property("command"))[1:] == ["told"])
        self.assertTrue(told.property("running"))
        told.property("stdout").read.emit("a line")
        self.assertEqual(plain(shell.property("got")), ["io.github.itsthecsguy.makase", "a line"])

    def test_who_closes_the_box_hears_no_more_of_it(self):
        box = self.made()
        box.key(Qt.Key.Key_Escape)
        self.assertFalse(plain(box.unheard.property("runs")), "nothing ran")
        box.call("open", "")
        QTest.qWait(30)
        box.previews("lock it")
        box.answer()
        QTest.qWait(READ)
        box.enter()
        box.key(Qt.Key.Key_Escape)
        self.assertEqual((box.ran, plain(box.unheard.property("runs"))), (["apply ab12"], ["told --drop"]))

    def test_an_undo_says_what_it_waits_for(self):
        box = self.made()
        box.previews("take a picture")
        box.answer()
        QTest.qWait(READ)
        box.enter()
        box.key(Qt.Key.Key_Escape)
        box.call("open", "")
        QTest.qWait(READ)
        box.type("undo")
        box.enter()
        self.assertEqual(box.root.property("headline"), "Working it out")
        QTest.qWait(1100)
        self.assertEqual(box.root.property("headline"), '"take a picture" is not finished yet, and this waits for it.')
        self.assertEqual(box.ran, ["apply ab12"])
        box.finish(BoxTest.DONE)
        self.assertEqual((box.ran, box.root.property("hint")), (["apply ab12", "undo"], ""))

    def test_the_window_of_an_older_omarchy_is_kept_too(self):
        """That one cannot make itself anew, and says in other words that it is ready."""
        with tempfile.TemporaryDirectory() as folder:
            stubs = Path(folder) / "stubs"
            shutil.copytree(here / "stubs", stubs)
            file = stubs / "qs/Ui/OverlayWindow.qml"
            old = re.sub(r"  function remap\(\) \{.*?\n  \}\n", "", file.read_text(), flags=re.S).replace("strictReady", "contentReady")
            assert "remap()" not in old and "contentReady" in old
            file.write_text(old.replace("property bool remapping: false", "readonly property bool remapping: false"))
            box = self.made(kept=True, stubs=stubs)
            self.assertTrue(box.root.property("kept"))
            box.key(Qt.Key.Key_Escape)
            # It does not fit twice in a row, so it goes away and comes again.
            shown = []
            box.kept.shownChanged.connect(lambda: shown.append(box.kept.property("shown")))
            box.kept.setProperty("contentReady", False)
            for kept in (False, True):
                box.call("open", "")
                QTest.qWait(30)
                self.assertEqual(box.root.property("kept"), kept)
                box.key(Qt.Key.Key_Escape)
            self.assertEqual(shown, [False, True])


class KeptWindowTest(unittest.TestCase):
    """The box moves into the window that Service.qml keeps, and out again."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.box = Box(folder.name, kept=True)
        self.addCleanup(self.box.view.close)
        self.kept = self.box.kept
        self.own = next(child for child in self.box.root.findChildren(QObject) if child.metaObject().indexOfProperty("remaps") >= 0)
        self.box.key(Qt.Key.Key_Escape)

    def on(self, monitor, fullscreen=False):
        desktop = self.box.view.engine().singletonInstance("Quickshell.Hyprland", "Hyprland")
        desktop.setProperty("focusedMonitor", monitor and {"name": monitor, "activeWorkspace": {"hasFullscreen": fullscreen}})

    def opens_in(self, window):
        self.box.call("open", "")
        QTest.qWait(30)
        self.holds(window)

    def holds(self, window):
        """`window` has the box, and the other one is not in the way."""
        kept = window is self.kept
        self.assertEqual((self.box.root.property("kept"), self.own.property("shown")), (kept, not kept))
        self.at_the_back(not kept)
        self.box.type("a")
        self.assertEqual(self.box.view.activeFocusItem().property("text")[-1:], "a")

    def at_the_back(self, yes):
        """Under everything with no key and no click, or on top with all of them."""
        self.assertEqual((self.kept.property("shownLayer"), self.kept.property("shownKeyboardFocus")), (0, 0) if yes else (3, 1))
        self.assertEqual(self.kept.property("box") is None, yes)
        self.assertEqual(plain(self.kept.property("mask")) is not None, yes)

    def test_the_box_goes_in_and_out(self):
        for _ in range(3):
            self.opens_in(self.kept)
            self.box.key(Qt.Key.Key_Escape)
            self.at_the_back(True)
            self.assertFalse(self.own.property("shown"))
        QTest.qWait(1200)
        self.assertEqual(self.kept.property("remaps"), 0)

    def opens_and_closes_in(self, window, remaps):
        """And has made the kept window anew that often by then."""
        self.opens_in(window)
        self.box.key(Qt.Key.Key_Escape)
        self.assertEqual(self.kept.property("remaps"), remaps)

    def test_a_window_that_does_not_fit_is_made_anew_at_the_second_opening(self):
        for remaps, name in ((0, "strictReady"), (1, "contentRevealed")):
            self.kept.setProperty(name, False)
            self.opens_and_closes_in(self.own, remaps)
            self.opens_and_closes_in(self.kept, remaps + 1)
            self.opens_and_closes_in(self.kept, remaps + 1)

    def test_a_new_window_waits_until_the_old_one_is_gone(self):
        for _ in range(2):
            QMetaObject.invokeMethod(self.kept, "remap")
            QCoreApplication.sendPostedEvents()
            self.assertEqual((self.kept.property("remapping"), self.kept.property("visible")), (False, False))
            QTest.qWait(200)
            self.assertTrue(self.kept.property("visible"))
        self.opens_in(self.kept)

    def test_it_follows_the_box_and_not_the_user(self):
        for remaps, name in ((0, "right"), (1, "left"), (2, "right")):
            self.on(name)
            QTest.qWait(1300)
            self.opens_and_closes_in(self.own, remaps)
            self.on("left" if name == "right" else "right")
            self.on(name)
            QTest.qWait(1300)
            self.opens_and_closes_in(self.kept, remaps + 1)
            self.opens_and_closes_in(self.kept, remaps + 1)

    def test_openings_on_two_monitors_in_turns_make_nothing(self):
        for _ in range(3):
            self.on("right")
            self.opens_and_closes_in(self.own, 0)
            self.on("left")
            self.opens_and_closes_in(self.kept, 0)

    def test_it_stays_out_of_the_way_of_a_fullscreen_window(self):
        for name in ("left", "right"):
            self.on(name, fullscreen=True)
            self.opens_and_closes_in(self.own, 0)
            QTest.qWait(1300)
            self.opens_and_closes_in(self.own, 0)
        self.on("left")
        self.opens_and_closes_in(self.kept, 0)

    def test_a_new_window_may_take_its_time(self):
        late = next(child for child in self.kept.findChildren(QObject) if child.property("interval") == 500)
        self.opens_in(self.kept)
        self.box.key(Qt.Key.Key_Escape)
        self.assertTrue(late.property("running"))
        self.on("right")
        self.opens_and_closes_in(self.own, 0)
        self.box.call("open", "")
        self.assertFalse(late.property("running"))
        QTest.qWait(30)
        self.holds(self.kept)

    def test_it_is_made_once_the_screen_is_free(self):
        self.kept.setProperty("shown", False)
        # Nor is it made where there is no Hyprland to ask.
        for taken in (lambda: self.on("left", fullscreen=True), lambda: self.on(None)):
            taken()
            QTest.qWait(1300)
            self.assertFalse(self.kept.property("shown"))
        self.on("left")
        QTest.qWait(1300)
        self.assertTrue(self.kept.property("shown"))

    def test_it_can_be_turned_off(self):
        self.kept.setProperty("shown", False)
        file = next(child for child in self.kept.findChildren(QObject) if child.metaObject().indexOfProperty("printErrors") >= 0)
        self.assertEqual(file.property("path"), "/XDG_STATE_HOME/makase/no-kept-window")
        file.setProperty("loaded", True)
        self.on("right")
        for _ in range(3):
            self.opens_and_closes_in(self.own, 0)
            QTest.qWait(1300)
        self.assertFalse(self.kept.property("shown"))

    def test_a_window_that_draws_nothing_gives_the_box_back(self):
        words = lambda: self.box.view.activeFocusItem().property("text")
        self.opens_in(self.kept)
        self.box.type(" lock")
        self.assertEqual(words(), "a lock")
        late = next(child for child in self.kept.findChildren(QObject) if child.property("interval") == 500)
        late.triggered.emit()
        QTest.qWait(30)
        self.assertEqual(words(), "a lock")
        self.holds(self.own)
        self.assertEqual(words(), "a locka")
        self.assertEqual(self.kept.property("remaps"), 1)

    def test_the_kept_window_goes_empty_for_a_plan_that_needs_the_screen(self):
        shown = []
        self.own.shownChanged.connect(lambda: shown.append(self.own.property("shown")))
        for how in (lambda: self.box.finish(BoxTest.DONE), lambda: self.box.finish(BoxTest.FAILED), self.box.leaves):
            self.box.call("open", "")
            QTest.qWait(30)
            self.box.previews("take a picture")
            self.box.answer(hides=True)
            QTest.qWait(READ)
            self.box.enter()
            # A second tap still lands in here.
            self.at_the_back(False)
            self.assertTrue(self.box.root.property("opened"))
            QTest.qWait(READ)
            self.assertFalse(self.box.root.property("opened"))
            self.at_the_back(True)
            how()
            if self.box.root.property("opened"):
                self.assertEqual(self.box.view.activeFocusItem().property("text"), "take a picture")
                self.holds(self.kept)
                self.box.key(Qt.Key.Key_Escape)
            self.at_the_back(True)
        self.assertEqual((shown, len(self.box.ran)), ([], 3))

    def test_an_unloaded_box_leaves_the_window_empty(self):
        self.opens_in(self.kept)
        self.box.root.deleteLater()
        QTest.qWait(30)
        self.at_the_back(True)

    def test_without_the_service_the_box_makes_its_own_window(self):
        self.opens_in(self.kept)
        self.box.service.deleteLater()
        QTest.qWait(30)
        self.assertEqual((self.box.root.property("kept"), self.own.property("shown")), (False, True))

    def test_a_kept_window_that_does_not_load_leaves_the_box_its_own(self):
        with tempfile.TemporaryDirectory() as folder:
            box = Box(folder, kept=True, loads=False)
            self.addCleanup(box.view.close)
            self.assertIsNone(box.kept)
            # Setup runs from the same file.
            self.assertTrue(any(plain(child.property("command"))[1:2] == ["setup"] for child in box.service.findChildren(QObject) if child.metaObject().indexOfProperty("command") >= 0))
            own = next(child for child in box.root.findChildren(QObject) if child.metaObject().indexOfProperty("remaps") >= 0)
            for _ in range(2):
                self.assertEqual((box.root.property("kept"), own.property("shown")), (False, True))
                box.type("a")
                self.assertEqual(box.view.activeFocusItem().property("text"), "a")
                box.key(Qt.Key.Key_Escape)
                self.assertFalse(own.property("shown"))
                box.call("open", "")
                QTest.qWait(30)


if __name__ == "__main__":
    unittest.main(verbosity=1)
