import QtQuick
import Quickshell.Hyprland

// `remaps` counts how often the window was made anew.
Item {
  id: root
  property bool shown
  property int shownLayer
  property int shownKeyboardFocus
  property var mask
  property var screen: ({ name: "left" })
  property bool strictReady: shown
  property bool contentRevealed: shown
  property int remaps: 0
  property bool remapping: false
  visible: !remapping
  readonly property Item contentItem: root
  // It takes a moment, and the window comes up where the user is.
  function remap() {
    remaps += 1
    remapping = true
    strictReady = contentRevealed = false
    screen = Hyprland.focusedMonitor
    Qt.callLater(function() { root.remapping = false; root.strictReady = root.contentRevealed = Qt.binding(function() { return root.shown }) })
  }
  width: 800
  height: 600
}
