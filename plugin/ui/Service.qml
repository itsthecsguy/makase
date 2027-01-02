import Quickshell.Io
import QtQuick

// Runs once when the plugin is enabled and again each time the desktop starts.
// `makase setup --auto` binds the key the first time only, downloads the
// model when it is missing or when an update expects a newer one. The daily
// look for a newer release of the plugin comes last. First it reads Omarchy's
// lists and runs the model once, so the first request is as fast as the rest.
//
// It also keeps a window for the box. If Kept.qml does not load, setup still
// runs and the box makes its own window.
Item {
  id: root

  property var shell: null
  property var manifest: null

  readonly property string binary: decodeURIComponent(Qt.resolvedUrl("../bin/makase").toString().replace(/^file:\/\//, ""))

  readonly property var keptWindow: kept.item

  Loader { id: kept; source: "Kept.qml" }

  // A change of the font starts the shell again. The box was open then, and it
  // comes back to say how that went.
  Process {
    command: [root.binary, "told"]
    running: true
    stdout: SplitParser {
      onRead: function(line) {
        if (root.shell && typeof root.shell.summon === "function") root.shell.summon(root.manifest && root.manifest.id || "io.github.itsthecsguy.makase", line)
      }
    }
  }

  Process {
    id: setup
    command: [root.binary, "setup", "--auto", "--json"]
    running: true
    // Read and drop the progress lines so the pipe never fills up.
    stdout: SplitParser {
      onRead: function(line) {}
    }
  }
}
