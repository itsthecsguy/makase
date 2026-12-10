import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// A centered text box. It runs the `makase` binary and shows what comes back.
// All decisions live in the binary: this file only draws and forwards keys.
//
// Not yet run on a real Omarchy desktop. Modeled on the built-in emoji picker
// (shell/plugins/emojis/Emojis.qml) at Omarchy 4.6.0.
Item {
  id: root

  property var shell: null
  property var manifest: null

  property bool opened: false
  // input | busy | proposal | note
  property string phase: "input"
  property string planId: ""
  property string headline: ""
  property string detail: ""
  property string replaces: ""
  property string hint: ""
  property bool failed: false
  property bool gotEvent: false

  property color background: Commons.Color.menu.background
  property color foreground: Commons.Color.menu.text
  property var borderSpec: Border.surfaceSpec("menu", "border", Commons.Color.menu.border, Math.max(1, Style.space(2)))
  property int cardWidth: Math.min(Style.space(640), panel.width - Style.gapsOut * 2)

  Translations { id: strings; directory: Qt.resolvedUrl("i18n") }

  function reset() {
    root.phase = "input"
    root.planId = ""
    root.headline = ""
    root.detail = ""
    root.replaces = ""
    root.hint = ""
    root.failed = false
  }

  function open(payloadJson) {
    root.reset()
    input.text = ""
    root.opened = true
    Qt.callLater(function() { input.forceActiveFocus() })
  }

  function close() {
    proc.running = false
    root.opened = false
  }

  function dismiss() {
    root.close()
    if (root.shell && typeof root.shell.hide === "function")
      root.shell.hide((root.manifest && root.manifest.id) || "makase")
  }

  function run(args, busyText) {
    if (proc.running) return
    root.reset()
    root.phase = "busy"
    root.headline = busyText
    root.gotEvent = false
    // An argument list, never a shell string, so the request cannot be read as code.
    proc.command = ["makase"].concat(args)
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
    var text = input.text.trim()
    if (root.phase === "proposal" && root.planId) {
      root.run(["apply", root.planId], strings.t("applying"))
    } else if (text.toLowerCase() === "undo") {
      root.run(["undo"], strings.t("thinking"))
    } else if (text) {
      root.run(["ask", text], strings.t("thinking"))
    }
  }

  function handle(line) {
    var event
    try { event = JSON.parse(line) } catch (e) { return }
    if (!event || typeof event.event !== "string") return
    root.gotEvent = true

    if (event.event === "proposal") {
      root.phase = "proposal"
      root.planId = String(event.id || "")
      root.headline = String(event.summary || "")
      root.detail = String(event.detail || "")
      root.replaces = event.replaces ? strings.t("replaces").arg(String(event.replaces)) : ""
      root.hint = strings.t("hint.apply")
    } else if (event.event === "applied") {
      input.text = ""
      root.note(strings.t(event.undoable ? "applied" : "applied.noUndo"), false)
    } else if (event.event === "undone") {
      input.text = ""
      root.note(strings.t("undone").arg(String(event.summary || "")), false)
    } else if (event.event === "question") {
      root.note(String(event.text || ""), false)
    } else if (event.event === "handoff") {
      root.note(strings.t("handoff"), false)
    } else if (event.event === "error") {
      root.note(String(event.message || ""), true)
    }
  }

  Process {
    id: proc
    stdout: SplitParser {
      onRead: function(line) { root.handle(line) }
    }
    onExited: function(exitCode, exitStatus) {
      if (!root.gotEvent && root.phase === "busy") root.note(strings.t("error.noAnswer"), true)
    }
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
          enabled: root.phase !== "busy"
          onAccepted: root.submit()
          // Editing the request throws away a plan made for the old text.
          onTextEdited: if (root.phase !== "busy") root.reset()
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

        Text {
          visible: root.detail !== ""
          width: parent.width
          textFormat: Text.PlainText
          text: root.detail
          color: root.foreground
          opacity: 0.7
          font.family: Style.font.family
          font.pixelSize: Style.font.body
          wrapMode: Text.WrapAnywhere
        }

        Text {
          visible: root.replaces !== ""
          width: parent.width
          textFormat: Text.PlainText
          text: root.replaces
          color: Commons.Color.warning
          font.family: Style.font.family
          font.pixelSize: Style.font.body
          wrapMode: Text.Wrap
        }

        Text {
          visible: root.hint !== ""
          width: parent.width
          textFormat: Text.PlainText
          text: root.hint
          color: root.foreground
          opacity: 0.5
          font.family: Style.font.family
          font.pixelSize: Style.font.body
        }
      }
    }
  }
}
