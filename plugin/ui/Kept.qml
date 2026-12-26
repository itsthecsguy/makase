import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland
import qs.Ui
import qs.Commons as Commons

// A window that stays open while the box is closed, because making one is most
// of what opening the box costs. Empty, it is see-through, lies under every
// other window and takes no key and no click. The box moves in as it opens and
// out as it closes. Whenever this window does not fit, the box makes its own.
OverlayWindow {
  id: window

  // What the box shows, while it is in here. Null again if the box is unloaded.
  property Item box: null
  // Set by the box while it is open in a window of its own.
  property bool away: false
  // The monitor of the last opening, if this window was not the one it used, and
  // the one this window should move to.
  property string last: ""
  property string wanted: ""

  // Under a fullscreen window Hyprland may draw nothing else. This one then gets
  // no next frame, and a box that moved in would not come up.
  readonly property bool covered: {
    const monitor = Hyprland.focusedMonitor
    return !!monitor && !!monitor.activeWorkspace && monitor.activeWorkspace.hasFullscreen
  }
  // Drawn at the size and scale of the monitor the user is on.
  readonly property bool fits: !box && !covered && !!window.strictReady && contentRevealed && front.ready
    && !!screen && !!Hyprland.focusedMonitor && screen.name === Hyprland.focusedMonitor.name

  // One layer below the card, so the two can never change places.
  shownLayer: box ? WlrLayer.Top : WlrLayer.Background
  shownKeyboardFocus: WlrKeyboardFocus.None
  mask: box ? null : nothing
  Region { id: nothing }

  // The card and the letters typed are drawn in here, the dimmed screen in the
  // window around it. That one is drawn once for each opening.
  property Item card: null
  property int room: usual
  readonly property int usual: whole(Commons.Style.space(200))
  readonly property alias front: front
  // Sizes that are whole pixels at every scale Omarchy offers.
  function whole(n) { return Math.ceil(n / 40) * 40 }
  function grow(height) { if (box && height > room) room = whole(height) }

  PanelWindow {
    id: front
    readonly property bool ready: backingWindowVisible && width > 1 && height > 1 && Math.round(devicePixelRatio * 120) === Math.round(window.devicePixelRatio * 120)
    visible: window.shown && !window.remapping && window.contentRevealed
    screen: window.screen
    anchors.top: true
    margins.top: Math.round(window.height * 0.32)
    implicitWidth: Math.min(window.whole(Commons.Style.space(640)), window.width)
    implicitHeight: window.room
    color: "transparent"
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.namespace: "makase-kept"
    WlrLayershell.layer: window.box ? WlrLayer.Overlay : WlrLayer.Background
    WlrLayershell.keyboardFocus: window.box ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    mask: window.box ? body : none
    Region { id: none }
    Region { id: body; item: window.card }
    Binding { target: front.contentItem; property: "LayoutMirroring.enabled"; value: Commons.I18n.rightToLeft }
    Binding { target: front.contentItem; property: "LayoutMirroring.childrenInherit"; value: true }
  }
  // Not the name of the box's own window. A blur or dim rule someone has for that
  // one would otherwise stay on the desktop while the box is closed.
  WlrLayershell.namespace: "makase-kept"

  // Makes the window, or makes it anew on another monitor. That costs as much as
  // opening the box once did, so it takes two openings in a row there, and it
  // waits until the box has closed. Someone who only looks at a second monitor,
  // or opens the box on two of them in turns, pays nothing for it.
  // The OverlayWindow of Omarchy 4.5 cannot do it, and there it stays unmade.
  onAwayChanged: {
    if (away) {
      const here = Hyprland.focusedMonitor ? Hyprland.focusedMonitor.name : ""
      wanted = here === last ? here : ""
      last = here
    } else settle.restart()
  }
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
      if (window.fits || window.box || window.away || window.covered || !Hyprland.focusedMonitor || typeof window.remap !== "function") return
      if (!window.shown) window.shown = true
      else if (window.wanted === Hyprland.focusedMonitor.name) {
        window.last = window.wanted = ""
        window.remap()
      }
    }
  }

  // The layer and the keyboard change hands with the next frame. If none comes,
  // the box must not stay unseen, nor an empty window hold the keyboard.
  onBoxChanged: {
    last = wanted = ""
    if (!box) room = usual
    late.restart()
  }
  Connections {
    target: front.contentItem.Window.window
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
