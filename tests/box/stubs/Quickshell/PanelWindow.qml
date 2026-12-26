import QtQuick

// A window as large as it asks to be.
Item {
  id: root
  property var screen
  property color color
  property int exclusionMode
  property var mask
  property QtObject margins: QtObject { property int top }
  property bool backingWindowVisible: visible
  property real devicePixelRatio: 1
  readonly property Item contentItem: root
  width: implicitWidth
  height: implicitHeight
}
