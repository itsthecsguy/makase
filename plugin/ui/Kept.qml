import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import Quickshell.Wayland
import qs.Ui

// A window that stays open while the box is closed, because making one is most
// of what opening the box costs. Empty, it is see-through, lies under every
// other window and takes no key and no click. The box moves in as it opens and
// out as it closes. Where this window cannot be used, the box makes its own.
OverlayWindow {
  id: window

  // What the box shows, while it is in here. Null again if the box is unloaded.
  property Item box: null
  // The monitor of the last opening, if this window did not fit there.
  property string last: ""

  // Under a fullscreen window Hyprland may draw nothing else. This one then gets
  // no next frame, and a box that moved in would not come up.
  readonly property bool covered: {
    const monitor = Hyprland.focusedMonitor
    return !!monitor && !!monitor.activeWorkspace && monitor.activeWorkspace.hasFullscreen
  }

  shownLayer: box ? WlrLayer.Overlay : WlrLayer.Background
  shownKeyboardFocus: box ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
  mask: box ? null : nothing
  // Hyprland then leaves the empty window out of every frame it draws. Without
  // this it blends a see-through picture as large as the screen into each one.
  HyprlandWindow.visibleMask: box ? null : nothing
  Region { id: nothing }
  // Not the name of the box's own window. A blur or dim rule someone has for that
  // one would otherwise stay on the desktop while the box is closed.
  WlrLayershell.namespace: "makase-kept"

  // The way back without an update. With this file there, the window is never
  // made and the box makes its own at each opening. Read as the shell starts.
  FileView {
    id: off
    path: (Quickshell.env("XDG_STATE_HOME") || Quickshell.env("HOME") + "/.local/state") + "/makase/no-kept-window"
    printErrors: false
  }

  // Lets the box in, if this window is drawn for the monitor the user is on. If
  // not, the box makes its own there, as it always did. At the second opening in
  // a row there this window is made anew in place of that one. Someone who opens
  // the box on two monitors in turns pays nothing for it.
  function take(content) {
    const here = Hyprland.focusedMonitor
    if (box || !shown || covered || !here) return
    const fits = ready && contentRevealed && !!screen && screen.name === here.name
    const again = last === here.name
    last = fits || again ? "" : here.name
    if (!fits && !again) return
    if (!fits) anew()
    box = content
  }

  // Omarchy 4.5 has neither of these two. Its window is ready at the same point,
  // and it is made anew when it was away.
  readonly property bool ready: window.strictReady === undefined ? contentReady : window.strictReady
  function anew() {
    if (typeof window.remap === "function") return window.remap()
    shown = false
    shown = true
  }

  // A remap makes the new window before the old one is gone. Quickshell then goes
  // on telling Hyprland what is visible of the old one, and the new one is drawn
  // in every frame. So the new one waits until the old one is gone.
  Connections {
    target: window
    ignoreUnknownSignals: true
    function onRemappingChanged() { if (window.remapping) gap.restart() }
  }
  Timer { id: gap; interval: 1 }
  Binding {
    target: window
    property: "visible"
    value: false
    when: gap.running
  }

  // Makes the window once the shell has settled and nothing is fullscreen.
  onCoveredChanged: settle.restart()
  Connections {
    target: Hyprland
    function onFocusedMonitorChanged() { settle.restart() }
  }
  Timer {
    id: settle
    interval: 1000
    running: true
    onTriggered: if (!off.loaded && !window.covered && Hyprland.focusedMonitor) window.shown = true
  }

  // The layer and the keyboard change hands with the next frame. If none comes,
  // the box must not stay unseen, nor an empty window hold the keyboard. Making
  // a window can take longer than that, so a box that waits for one is left alone.
  onBoxChanged: {
    if (!box || contentRevealed) late.restart()
    else late.stop()
  }
  Connections {
    target: window.contentItem.Window.window
    function onFrameSwapped() { late.stop() }
  }
  Timer {
    id: late
    interval: 500
    onTriggered: {
      window.box = null
      window.anew()
    }
  }
}
