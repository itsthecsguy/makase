"""Makes test copies of the plugin. The box in each says when things happen.
A mark is a line `MK <what> <ms since 1970>` in the shell's log."""
import json, re, shutil, sys
from pathlib import Path

HOOKS = '''
  function mark(what) { console.log("MK " + what + " " + Date.now()) }
  property double bornAt: { root.mark("born"); return Date.now() }
  Component.onCompleted: root.mark("made-NAME")
  Component.onDestruction: root.mark("gone-NAME")
'''
WINDOW = '''
    onRemappingChanged: root.mark("remapping-" + panel.remapping)
    onScreenChanged: root.mark("screen-" + (panel.screen ? panel.screen.name : "none"))
    onWidthChanged: root.mark("width-" + panel.width)
    onContentRevealedChanged: root.mark("revealed-" + panel.contentRevealed)
    onBackingWindowVisibleChanged: root.mark("mapped-" + panel.backingWindowVisible)
    onStrictReadyChanged: root.mark("strict-" + panel.strictReady)
    onRevealFallbackReadyChanged: root.mark("fallback-" + panel.revealFallbackReady)
'''
FIELD = '''
          onActiveFocusChanged: root.mark("focus-" + input.activeFocus)
          onTextChanged: root.mark("text-" + JSON.stringify(input.text).replace(/ /g, "_"))
          Connections {
            target: input.Window.window
            function onFrameSwapped() { root.mark("frame") }
            function onActiveChanged() { root.mark("active-" + input.Window.window.active) }
          }
'''

def one(text, old, new):
    assert text.count(old) == 1, (text.count(old), old)
    return text.replace(old, new)

def instrument(q):
    q = one(q, "import QtQuick\n", "import QtQuick\nimport QtQuick.Window\n")
    q = one(q, "  property var manifest: null\n", "  property var manifest: null\n" + HOOKS)
    q = one(q, "  function open(payloadJson) {\n", '  function open(payloadJson) {\n    root.mark("open")\n')
    q = one(q, "    Qt.callLater(function() { input.forceActiveFocus() })\n  }\n", '    Qt.callLater(function() { input.forceActiveFocus() })\n    root.mark("opened")\n  }\n')
    q = one(q, '    WlrLayershell.namespace: "makase"\n', '    WlrLayershell.namespace: "makase"\n' + WINDOW)
    q = one(q, "          id: input\n", "          id: input\n" + FIELD)
    q = one(q, "      onRead: function(line) { root.handleSession(line) }\n", '      onRead: function(line) { root.mark("answer"); root.handleSession(line); root.mark("handled"); root.mark("shows-" + JSON.stringify([root.headline, root.detail, root.doubt, root.hint, root.previewLine.replace(/"(id|seq)":[^,}]*/g, "")]).replace(/ /g, "_")) }\n')
    q = one(q, "      root.askSession(text, true)\n", '      root.mark("ask")\n      root.askSession(text, true)\n')
    return q

SHORTCUT = '''
  // The key reaches the box in the process that is running, with no script in between.
  GlobalShortcut {
    appid: "makase"
    name: "toggle"
    description: "Open Makase"
    onPressed: if (root.shell) root.shell.toggle("io.github.itsthecsguy.makase", "{}")
  }
'''

NOFADE = '''
  // Hyprland fades a new layer in, which Omarchy turns off for its own boxes by
  // name. A reload of the config forgets rules made this way.
  Process {
    id: noFade
    command: ["hyprctl", "eval", 'hl.layer_rule({ match = { namespace = "^makase$" }, no_anim = true, animation = "none" })']
    running: true
  }
  Connections {
    target: Hyprland
    function onRawEvent(event) { if (event.name === "configreloaded") noFade.running = true }
  }
'''
BOX = '''
  // The box is kept here, so opening it makes nothing new.
  property alias box: theBox
  Makase { id: theBox; shell: root.shell; manifest: root.manifest }
'''
STUB = '''import QtQuick
// The shell opens and closes this. The box itself lives in the service.
Item {
  property var shell: null
  property var manifest: null
  property var service: null
  readonly property bool opened: !!service && service.box.opened
  function open(payload) { if (service) service.box.open(payload) }
  function close() { if (service) service.box.close() }
}
'''
def stay(q):
    q = one(q, "    shown: root.opened\n", '''    // The window stays. Closed, it is empty, lies under everything else and
    // takes no key and no click.
    shown: true
    shownLayer: root.opened ? WlrLayer.Overlay : WlrLayer.Background
    shownKeyboardFocus: root.opened ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    mask: root.opened ? null : nothing
    Region { id: nothing }
''')
    q = one(q, "    Rectangle {\n      anchors.fill: parent\n      color: Commons.Color.menu.scrim\n", "    Rectangle {\n      visible: root.opened\n      anchors.fill: parent\n      color: Commons.Color.menu.scrim\n")
    q = one(q, "      id: card\n", "      id: card\n      visible: root.opened\n")
    q = one(q, "import Quickshell.Io\n", "import Quickshell.Io\nimport Quickshell.Hyprland\n")
    q = one(q, "    root.opened = true\n", "    if (root.elsewhere()) panel.remap()\n    root.opened = true\n")
    return one(q, "  function reset() {\n", '''  // The window is on the monitor it was made on.
  function elsewhere() {
    const now = Hyprland.focusedMonitor
    return !!now && !!panel.screen && panel.screen.name !== now.name
  }
  Connections {
    target: Hyprland
    function onFocusedMonitorChanged() { follow.restart() }
  }
  Timer { id: follow; interval: 300; onTriggered: if (!root.opened && root.elsewhere()) panel.remap() }

  function reset() {
''')

def make(src, dst, name, shortcut=False, keep=False, marks=True, edit=None, warm=False, nofade=False):
    shutil.rmtree(dst, ignore_errors=True); shutil.copytree(src, dst)
    ui = Path(dst) / f"ui-{name}"; (Path(dst) / "ui").rename(ui)
    box, service = ui / "Makase.qml", ui / "Service.qml"
    if warm: edit = stay; shortcut = True
    if edit: box.write_text(edit(box.read_text()))
    if marks: box.write_text(instrument(box.read_text()).replace("-NAME\")", f"-{name}\")"))
    if shortcut:
        s = one(service.read_text(), "import Quickshell.Io\n", "import Quickshell.Io\nimport Quickshell.Hyprland\n")
        service.write_text(one(s, "  Process {\n    id: setup\n", SHORTCUT + "\n  Process {\n    id: setup\n"))
    m = json.loads((Path(dst) / "manifest.json").read_text())
    m["entryPoints"] = {"overlay": f"ui-{name}/Makase.qml", "service": f"ui-{name}/Service.qml"}
    if nofade: service.write_text(one(service.read_text(), "  Process {\n    id: setup\n", NOFADE + "\n  Process {\n    id: setup\n"))
    if warm:
        s = service.read_text(); service.write_text(one(s, "  Process {\n    id: setup\n", BOX + "\n  Process {\n    id: setup\n"))
        (ui / "Open.qml").write_text(STUB); m["entryPoints"]["overlay"] = f"ui-{name}/Open.qml"
    if (ui / "Open.qml").exists(): m["entryPoints"]["overlay"] = f"ui-{name}/Open.qml"
    if keep: m["keepLoaded"] = True
    (Path(dst) / "manifest.json").write_text(json.dumps(m, indent=2))
