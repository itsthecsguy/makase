import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland
import qs.Ui

// A window that stays open while the box is closed, because making one is most
// of what opening the box costs. Empty, it is see-through, lies under every
// other window and takes no key and no click. The box moves in as it opens and
// out as it closes. Whenever this window does not fit, the box makes its own.
OverlayWindow {
  id: window

  // What the box shows, while it is in here. Null again if the box is unloaded.
  property Item box: null

  // Under a fullscreen window Hyprland may draw nothing else. This one then gets
  // no next frame, and a box that moved in would not come up.
  readonly property bool covered: {
    const monitor = Hyprland.focusedMonitor
    return !!monitor && !!monitor.activeWorkspace && monitor.activeWorkspace.hasFullscreen
  }
  // Drawn at the size and scale of the monitor the user is on.
  readonly property bool fits: !box && !covered && !!window.strictReady && contentRevealed
    && !!screen && !!Hyprland.focusedMonitor && screen.name === Hyprland.focusedMonitor.name

  shownLayer: box ? WlrLayer.Overlay : WlrLayer.Background
  shownKeyboardFocus: box ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
  mask: box ? null : nothing
  Region { id: nothing }
  // Not the name of the box's own window. A blur or dim rule someone has for that
  // one would otherwise stay on the desktop while the box is closed.
  WlrLayershell.namespace: "makase-kept"

  // Makes the window, or makes it anew where the user is now. That costs as
  // much as opening the box once did, so it waits until things have settled.
  // The OverlayWindow of Omarchy 4.5 cannot do it, and there it stays unmade.
  onFitsChanged: settle.restart()
  onCoveredChanged: settle.restart()
  Connections {
    target: Hyprland
    function onFocusedMonitorChanged() { settle.restart() }
  }
  Timer {
    id: settle
    interval: 1000
    running: true
    onTriggered: {
      if (window.fits || window.box || window.covered || !Hyprland.focusedMonitor || typeof window.remap !== "function") return
      if (window.shown) window.remap()
      else window.shown = true
    }
  }

  // The layer and the keyboard change hands with the next frame. If none comes,
  // the box must not stay unseen, nor an empty window hold the keyboard.
  onBoxChanged: late.restart()
  Connections {
    target: window.contentItem.Window.window
    function onFrameSwapped() { late.stop() }
  }
  Timer {
    id: late
    interval: 500
    onTriggered: {
      window.box = null
      window.remap()
    }
  }
}
