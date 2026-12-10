import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// A centered text box. It runs the `makase` binary that ships in the plugin
// folder, one level up, and shows what comes back. All decisions live in the binary: this file only
// draws and forwards keys.
//
// Modeled on the built-in emoji picker (shell/plugins/emojis/Emojis.qml).
Item {
  id: root

  property var shell: null
  property var manifest: null

  readonly property string pluginId: "io.github.itsthecsguy.makase"
  readonly property string binary: decodeURIComponent(Qt.resolvedUrl("../bin/makase").toString().replace(/^file:\/\//, ""))

  property bool opened: false
  // input | busy | setup | proposal | note
  property string phase: "input"
  // True while apply or undo runs. Closing the box does not stop those.
  property bool changing: false
  // True when the box was closed during a change and the shell has not been told yet.
  property bool leaving: false
  property string planId: ""
  property string headline: ""
  property string detail: ""
  property string replaces: ""
  property string hint: ""
  property bool failed: false
  property bool risky: false
  property bool gotEvent: false

  // First run: the request waits here while the model downloads.
  property string pending: ""
  property bool needsModel: false
  property bool modelReady: false
  property real progress: 0
  // What the next process is sent on standard input. A request goes there
  // and not into the command line, which every user on the machine can list.
  property string say: ""

  property color background: Commons.Color.menu.background
  property color foreground: Commons.Color.menu.text
  // Omarchy 4.6 added a warning color. On 4.5 the accent stands in for it.
  property color caution: Commons.Color.warning || Commons.Color.accent
  property var borderSpec: Border.surfaceSpec("menu", "border", Commons.Color.menu.border, Math.max(1, Style.space(2)))
  property int cardWidth: Math.min(Style.space(640), panel.width - Style.gapsOut * 2)

  Translations { id: strings; directory: Qt.resolvedUrl("../i18n") }

  function reset() {
    root.phase = "input"
    root.planId = ""
    root.headline = ""
    root.detail = ""
    root.replaces = ""
    root.hint = ""
    root.failed = false
    root.risky = false
  }

  function open(payloadJson) {
    root.leaving = false
    root.reset()
    root.pending = ""
    input.text = ""
    root.opened = true
    warm.running = true
    Qt.callLater(function() { input.forceActiveFocus() })
  }

  function close() {
    // Stops a download this box started. It picks up where it left off next time.
    // A change that is being applied or undone runs to the end instead.
    if (!root.changing) proc.running = false
    root.pending = ""
    root.opened = false
  }

  function dismiss() {
    root.close()
    // The shell unloads this file on hide, which would kill a change that is
    // still running. The window is hidden now and the shell hears once it ends.
    if (root.changing) {
      root.leaving = true
      return
    }
    root.leave()
  }

  function leave() {
    if (root.shell && typeof root.shell.hide === "function")
      root.shell.hide((root.manifest && root.manifest.id) || root.pluginId)
  }

  function run(args, busyText, say) {
    if (proc.running) return
    root.reset()
    root.phase = "busy"
    root.headline = busyText
    root.gotEvent = false
    root.needsModel = false
    root.modelReady = false
    root.changing = args[0] === "apply" || args[0] === "undo"
    // An argument list, never a shell string. The request is not in it.
    root.say = say ? String(say).replace(/[\r\n]+/g, " ") : ""
    proc.command = [root.binary].concat(args)
    proc.running = true
  }

  function note(text, isError) {
    root.phase = "note"
    root.headline = text
    root.detail = ""
    root.replaces = ""
    root.failed = isError
    root.hint = strings.t("hint.close")
  }

  function submit() {
    const text = input.text.trim()
    if (root.phase === "busy" || root.phase === "setup") return
    if (root.phase === "proposal" && root.planId) {
      root.run(["apply", root.planId], strings.t("applying"))
    } else if (/^(undo|revert)(\s+(that|it|change|last(\s+change)?|the\s+last\s+change))?[.!?]*$/i.test(text)) {
      root.run(["undo"], strings.t("thinking"))
    } else if (text) {
      root.pending = text
      root.run(["ask"], strings.t("thinking"), text)
    }
  }

  function megabytes(bytes) {
    return Math.floor(Number(bytes || 0) / 1000000)
  }

  function handle(line) {
    let event
    try { event = JSON.parse(line) } catch (e) { return }
    if (!event || typeof event.event !== "string") return
    root.gotEvent = true

    if (event.event === "proposal") {
      root.phase = "proposal"
      root.planId = String(event.id || "")
      root.headline = String(event.summary || "")
      root.detail = String(event.detail || "")
      root.replaces = event.replaces ? strings.t("replaces").arg(String(event.replaces)) : ""
      // The binary marks changes people rely on, such as shutting down or
      // turning Bluetooth off. The box says so before the second Enter.
      root.risky = event.tier === "confirm"
      // `changed` marks a plan that takes the place of the one Enter was
      // pressed on, because the desktop moved on in between.
      root.hint = (event.changed ? strings.t("hint.changed") + " " : "") + strings.t(root.risky ? "hint.confirm" : "hint.apply")
    } else if (event.event === "applied") {
      input.text = ""
      root.note(strings.t(event.undoable ? "applied" : "applied.noUndo"), false)
    } else if (event.event === "undone") {
      input.text = ""
      root.note(strings.t("undone").arg(String(event.summary || "")), false)
    } else if (event.event === "question") {
      root.note(String(event.text || ""), false)
    } else if (event.event === "handoff") {
      // The reason is one of a fixed list in the binary, never free text.
      root.note(String(event.reason || "") || strings.t("handoff"), false)
    } else if (event.event === "setup") {
      // The model is not here yet. Download it once this process has exited.
      root.needsModel = true
      root.phase = "setup"
      root.progress = 0
      root.headline = strings.t("setup.starting")
      root.hint = strings.t("setup.hint")
    } else if (event.event === "download") {
      const total = Number(event.total || 0)
      const done = Number(event.done || 0)
      root.phase = "setup"
      root.progress = total > 0 ? Math.min(1, done / total) : 0
      root.headline = total > 0 && done >= total
        ? strings.t("setup.checking")
        : strings.t("setup.downloading").arg(root.megabytes(done)).arg(root.megabytes(total))
      root.hint = strings.t("setup.hint")
    } else if (event.event === "ready") {
      root.modelReady = true
    } else if (event.event === "error") {
      root.note(String(event.message || ""), true)
    }
  }

  // Runs after the process has let go, so the next one can start.
  function afterExit() {
    if (!root.opened) return
    if (root.needsModel) {
      root.needsModel = false
      root.gotEvent = false
      proc.command = [root.binary, "setup", "--model-only", "--json"]
      proc.running = true
    } else if (root.modelReady) {
      root.modelReady = false
      const text = root.pending
      root.reset()
      if (text) root.run(["ask"], strings.t("thinking"), text)
    } else if (!root.gotEvent && (root.phase === "busy" || root.phase === "setup")) {
      root.note(strings.t("error.noAnswer"), true)
    }
  }

  Process {
    id: proc
    stdinEnabled: true
    onStarted: {
      if (root.say === "") return
      proc.write(root.say + "\n")
      root.say = ""
    }
    stdout: SplitParser {
      onRead: function(line) { root.handle(line) }
    }
    onExited: function(exitCode, exitStatus) {
      root.changing = false
      if (root.leaving) {
        root.leaving = false
        if (!root.opened) root.leave()
        return
      }
      Qt.callLater(root.afterExit)
    }
  }

  // Started as the box opens. While the request is typed, the binary reads
  // the model back into memory and looks whether Omarchy's lists have changed.
  Process {
    id: warm
    command: [root.binary, "warm"]
  }

  OverlayWindow {
    id: panel
    shown: root.opened
    WlrLayershell.namespace: "makase"

    Rectangle {
      anchors.fill: parent
      color: Commons.Color.menu.scrim
    }

    MouseArea {
      anchors.fill: parent
      onClicked: root.dismiss()
    }

    BorderSurface {
      id: card
      width: root.cardWidth
      height: column.implicitHeight + card.contentTopInset + card.contentBottomInset
      radius: Style.cornerRadius
      anchors.horizontalCenter: parent.horizontalCenter
      // Sits a little above center, where the eye lands first.
      y: Math.round(parent.height * 0.32)
      color: root.background
      borderSpec: root.borderSpec
      padding: Style.spacing.panelPadding

      MouseArea { anchors.fill: parent; onClicked: {} }

      Column {
        id: column
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.topMargin: card.contentTopInset
        anchors.leftMargin: card.contentLeftInset
        anchors.rightMargin: card.contentRightInset
        spacing: Style.spacing.md

        TextField {
          id: input
          width: parent.width
          font.pixelSize: Style.font.heading
          placeholderText: strings.t("placeholder")
          readOnly: root.phase === "busy" || root.phase === "setup"
          onAccepted: root.submit()
          // Editing the request throws away a plan made for the old text.
          onTextEdited: if (root.phase !== "busy" && root.phase !== "setup") root.reset()
          Keys.onEscapePressed: root.dismiss()
        }

        Text {
          visible: root.phase !== "input"
          width: parent.width
          textFormat: Text.PlainText
          text: root.headline
          color: root.failed ? Commons.Color.urgent : root.foreground
          font.family: Style.font.family
          font.pixelSize: Style.font.body
          wrapMode: Text.Wrap
        }

        // Download progress, drawn only on first run.
        Rectangle {
          visible: root.phase === "setup"
          width: parent.width
          height: Math.max(2, Style.space(4))
          radius: height / 2
          color: Qt.rgba(root.foreground.r, root.foreground.g, root.foreground.b, 0.15)

          Rectangle {
            width: Math.round(parent.width * root.progress)
            height: parent.height
            radius: parent.radius
            color: root.foreground
          }
        }

        Text {
          visible: root.detail !== ""
          width: parent.width
          textFormat: Text.PlainText
          text: root.detail
          color: root.foreground
          opacity: 0.7
          font.family: Style.font.family
          font.pixelSize: Style.font.body
          wrapMode: Text.Wrap
        }

        Text {
          visible: root.replaces !== ""
          width: parent.width
          textFormat: Text.PlainText
          text: root.replaces
          color: root.caution
          font.family: Style.font.family
          font.pixelSize: Style.font.body
          wrapMode: Text.Wrap
        }

        Text {
          visible: root.hint !== ""
          width: parent.width
          textFormat: Text.PlainText
          text: root.hint
          color: root.risky ? root.caution : root.foreground
          opacity: root.risky ? 1 : 0.5
          font.family: Style.font.family
          font.pixelSize: Style.font.body
          wrapMode: Text.Wrap
        }
      }
    }
  }
}
