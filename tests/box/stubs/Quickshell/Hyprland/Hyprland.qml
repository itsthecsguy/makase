pragma Singleton
import QtQuick

QtObject {
  property var focusedMonitor: ({ name: "left", activeWorkspace: { hasFullscreen: false } })
}
