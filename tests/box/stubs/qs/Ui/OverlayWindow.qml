import QtQuick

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
  property real devicePixelRatio: 1
  readonly property Item contentItem: root
  function remap() { remaps += 1 }
  width: 800
  height: 600
}
