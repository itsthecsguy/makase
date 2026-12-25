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
  // False while the process that runs was started before the box was last
  // opened. The words it was for are gone, so what it says is not shown.
  property bool ours: false
  // What `run` was asked for while such a process had not ended.
  property var queued: null
  // What a change from before the box was last opened came to, until the box
  // shows it or starts another change.
  property string late: ""
  // The words are for a process that runs, so they cannot be edited. While
  // Enter only waits for an older one, an edit still calls it off.
  readonly property bool working: (root.phase === "busy" || root.phase === "setup") && root.queued === null
  property string planId: ""
  property string headline: ""
  property string detail: ""
  property string replaces: ""
  // Why the plan on screen may not be what was meant.
  property string doubt: ""
  // The doubt about the plan Enter was pressed on. `apply` plans again when
  // the desktop has changed, and only the box still knows of it.
  property string doubted: ""
  // Where to find something Makase does not do: menus, keys and pages of the
  // manual. `held` waits for Enter while the text is still being typed.
  property var found: []
  property var held: []
  property int chosen: -1
  // The plan applied last, while the box stays open. "A bit more" goes on
  // from it.
  property string lastApplied: ""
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

  // While the box is open, one `makase session` process holds the model and
  // answers every request. Each request carries a number, and an answer with
  // an older number is for text that has since been edited, so it is dropped.
  property int requestSeq: 0
  // True from sending a request to the session until its answer is in.
  property bool waitingSession: false
  // True when this binary has no session to offer, or it cannot start: the
  // model is not downloaded yet, or the process failed. Requests then go to
  // one `makase ask` each, as they did through 0.3.2.
  property bool sessionFailed: false
  // A request typed before the session had started. Sent once it has.
  property string sessionSay: ""

  // With this on, the session is asked for a plan once typing has paused,
  // and Enter applies a plan that is already on screen. A preview only
  // plans. Nothing changes until Enter. Set it to false to ask on Enter only.
  property bool livePreview: true
  // The text a preview was asked for, while it is in flight or on screen.
  property string previewForText: ""
  // True from sending a preview until its answer is in.
  property bool previewing: false
  // A preview's answer that is not a plan: a question, or why not. It waits
  // for Enter, because a question in the middle of a word only distracts.
  property string previewLine: ""
  // When the plan on screen appeared, and when Enter last went down, in milliseconds.
  property double planShownAt: 0
  property double enterAt: 0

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
    root.doubt = ""
    root.found = []
    root.held = []
    root.chosen = -1
    root.hint = ""
    root.failed = false
    root.risky = false
    root.queued = null
  }

  function forgetPreview() {
    previewTimer.stop()
    root.previewForText = ""
    root.previewing = false
    root.previewLine = ""
  }

  function isUndo(text) {
    return /^\/?(undo|revert)(\s+(that|it|change|last(\s+change)?|the\s+last\s+change))?[.!?]*$/i.test(text)
  }

  function open(payloadJson) {
    // Asked to open while it is open and at work, it goes on showing that.
    if (root.opened && (root.phase === "busy" || root.phase === "setup")) {
      input.forceActiveFocus()
      return
    }
    root.leaving = false
    // An answer still on its way was for the box as it was before.
    root.ours = false
    root.cancelWait()
    root.forgetPreview()
    root.reset()
    root.pending = ""
    root.lastApplied = ""
    input.text = ""
    root.opened = true
    root.sessionFailed = false
    root.startSession()
    Qt.callLater(function() { input.forceActiveFocus() })
  }

  // Loads the model while the request is being typed.
  function startSession() {
    if (root.sessionFailed || sessionProc.running) return
    root.sessionSay = ""
    sessionProc.running = true
    idleTimer.restart()
  }

  function stopSession() {
    root.cancelWait()
    root.sessionSay = ""
    idleTimer.stop()
    // A session only plans, so stopping it mid-request loses nothing.
    sessionProc.running = false
  }

  // Stops waiting for the answer to the last request. If it still comes, its
  // number no longer matches and it is dropped.
  function cancelWait() {
    root.requestSeq += 1
    root.waitingSession = false
    root.previewing = false
    busyTimer.stop()
  }

  // Sends a request down the session's pipe. Never on a command line.
  // `preview` marks one sent while the text is still being typed.
  function askSession(text, preview) {
    root.reset()
    root.gotEvent = false
    root.requestSeq += 1
    root.waitingSession = true
    root.previewing = preview === true
    // The binary reads 400 characters of a request. The cut here keeps the
    // line under the 16 KB a session reads, whatever was pasted.
    const ask = { op: "ask", seq: root.requestSeq, text: String(text).replace(/[\r\n]+/g, " ").slice(0, 2000) }
    if (root.lastApplied !== "") ask.after = root.lastApplied
    const line = JSON.stringify(ask) + "\n"
    // Most answers are back before "Thinking" could be read. It shows only
    // for one that takes longer, and never for a preview nobody asked for.
    if (!root.previewing) busyTimer.restart()
    idleTimer.restart()
    if (sessionProc.running) {
      sessionProc.write(line)
    } else {
      root.sessionSay = line
      sessionProc.running = true
    }
  }

  // The session went away or cannot answer. The request goes to `makase ask`.
  // Whether later requests get a session is for the caller to say: one that
  // left after its idle time is started again, one that failed is not.
  function askWithoutSession() {
    const text = root.pending
    root.cancelWait()
    if (text) root.run(["ask"], strings.t("thinking"), text)
  }

  // The event on a line, or null for a line that holds none.
  function parse(line) {
    try {
      const event = JSON.parse(line)
      return event && typeof event.event === "string" ? event : null
    } catch (e) { return null }
  }

  function handleSession(line) {
    const event = root.parse(line)
    if (!event) return
    if (event.seq === undefined) {
      // Not an answer to a request. The session says the model is missing or
      // that it failed. `makase ask` handles both, download included.
      root.sessionFailed = true
      if (root.waitingSession && !root.previewing) root.askWithoutSession()
      else if (root.waitingSession) root.cancelWait()
      return
    }
    // A request the typing had moved past. A newer one is on its way.
    if (event.event === "skipped") return
    if (!root.waitingSession || event.seq !== root.requestSeq) return
    root.waitingSession = false
    busyTimer.stop()
    if (root.previewing) {
      root.previewing = false
      // The text can change without a key: a change that finishes applying
      // empties the box. A preview for other text than the box holds now is
      // dropped, so a plan on screen is always for the words above it.
      if (root.previewForText !== input.text.trim()) {
        root.forgetPreview()
        return
      }
      if (event.event === "proposal") {
        root.handle(line)
        root.held = root.found
        root.found = []
      } else if (event.event === "question" && event.kind === "answer" && !event.found) {
        // An answer changes nothing, so it need not wait for Enter.
        root.handle(line)
      } else if (event.event === "question" || event.event === "handoff") {
        root.previewLine = line
      } else {
        // An error is shown when Enter asks again, and not before.
        root.previewForText = ""
      }
      return
    }
    root.handle(line)
  }

  function close() {
    // Stops a download this box started. It picks up where it left off next time.
    // A change that is being applied or undone runs to the end instead.
    if (!root.changing) proc.running = false
    root.forgetPreview()
    root.stopSession()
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

  function run(args, busyText, say, doubt) {
    root.reset()
    root.phase = "busy"
    if (proc.running) {
      // Closing the box now still calls this one off, so it does not say
      // "Applying" yet.
      root.headline = strings.t("thinking")
      root.queued = [args, busyText, say, doubt]
      return
    }
    root.headline = busyText
    root.ours = true
    root.gotEvent = false
    root.needsModel = false
    root.modelReady = false
    root.changing = args[0] === "apply" || args[0] === "undo"
    if (root.changing) root.late = ""
    root.doubted = doubt || ""
    // An argument list, never a shell string. The request is not in it.
    root.say = say ? String(say).replace(/[\r\n]+/g, " ") : ""
    proc.command = [root.binary].concat(args)
    proc.running = true
  }

  // Undo reverses the last change that was made. If the one from before the
  // box was closed was not made, or was an undo itself, that is an older
  // change than the user thinks of. So the box shows how it ended instead,
  // and this is true.
  function heldFromUndo() {
    if (proc.running || root.late === "" || root.parse(root.late).event === "applied") return false
    root.showLate()
    return true
  }

  // The words go, so that a plan is never shown under words it is not for.
  function showLate() {
    const line = root.late
    root.late = ""
    root.reset()
    input.text = ""
    root.handle(line)
  }

  function note(text, isError) {
    root.phase = "note"
    root.headline = text
    root.detail = ""
    root.replaces = ""
    root.failed = isError
    root.hint = strings.t(root.found.some(function(row) { return !!row.open }) ? "hint.found" : "hint.close")
  }

  // Moves through the rows that open something. A key has nothing to open.
  function choose(step) {
    let at = root.chosen
    do { at += step } while (at >= 0 && at < root.found.length && !root.found[at].open)
    if (at >= -1 && at < root.found.length) root.chosen = at
    return root.found.length > 0
  }

  function openRow(row) {
    if (row && row.open) root.run(["open", String(row.open)], strings.t("opening"))
  }

  function submit() {
    if (root.chosen >= 0 && root.chosen < root.found.length) {
      root.openRow(root.found[root.chosen])
      return
    }
    const text = input.text.trim()
    const now = Date.now()
    const sinceEnter = now - root.enterAt
    root.enterAt = now
    if (root.phase === "busy" || root.phase === "setup") return
    if (root.waitingSession) {
      // Enter on a preview still on its way makes it the request itself.
      if (root.previewing && root.previewForText === text) {
        root.previewing = false
        root.previewForText = ""
        root.pending = text
        busyTimer.restart()
      }
      return
    }
    previewTimer.stop()
    // A previewed plan for other words than the box holds now is never
    // applied. It is dropped, and Enter asks about the words that are there.
    if (root.previewForText !== "" && root.previewForText !== text) {
      root.forgetPreview()
      root.reset()
    }
    if (root.phase === "proposal" && root.planId) {
      // No plan is applied before it has been on screen long enough to read.
      // A change to how the desktop behaves takes an Enter of its own too,
      // and two quick taps count as one.
      const first = root.previewForText !== ""
      const unread = now - root.planShownAt < 400
      root.previewForText = ""
      if (first && root.held.length > 0) root.found = root.held
      if (unread || root.risky && (first || sinceEnter < 400)) return
      // Should this one fail, "make it 20" is about it and not about the
      // change before it.
      root.lastApplied = ""
      root.run(["apply", root.planId], strings.t("applying"), "", root.doubt)
    } else if (root.isUndo(text)) {
      root.forgetPreview()
      if (!root.heldFromUndo()) root.run(["undo"], strings.t("thinking"))
    } else if (text) {
      // The preview already has the answer to this text.
      if (root.previewLine !== "" && root.previewForText === text) {
        const line = root.previewLine
        root.forgetPreview()
        root.handle(line)
        return
      }
      root.forgetPreview()
      root.pending = text
      if (root.sessionFailed) root.run(["ask"], strings.t("thinking"), text)
      else root.askSession(text)
    }
  }

  function megabytes(bytes) {
    return Math.floor(Number(bytes || 0) / 1000000)
  }

  function handle(line) {
    const event = root.parse(line)
    if (!event) return
    root.gotEvent = true
    root.found = Array.isArray(event.found) ? event.found.slice(0, 5) : []
    root.chosen = -1

    if (event.event === "proposal") {
      root.phase = "proposal"
      root.planShownAt = Date.now()
      root.planId = String(event.id || "")
      root.headline = String(event.summary || "")
      root.detail = String(event.detail || "")
      root.replaces = event.replaces ? strings.t("replaces").arg(String(event.replaces)) : ""
      root.doubt = event.unsure === "guess" ? strings.t("doubt.guess")
        : event.unsure === "not" ? strings.t("doubt.not")
        : event.unsure === "left" ? strings.t("doubt.left").arg(String(event.left || ""))
        : event.changed ? root.doubted : ""
      // The binary marks changes people rely on, such as shutting down or
      // turning Bluetooth off. The box says so before the second Enter.
      root.risky = event.tier === "confirm" || root.doubt !== ""
      // `changed` marks a plan that takes the place of the one Enter was
      // pressed on, because the desktop moved on in between.
      root.hint = (event.changed ? strings.t("hint.changed") + " " : "")
        + strings.t(root.doubt !== "" ? "hint.doubt" : root.risky ? "hint.confirm" : "hint.apply")
        + (event.shortcut ? " " + strings.t("hint.key").arg(String(event.shortcut)) : "")
    } else if (event.event === "applied") {
      input.text = ""
      // The id `apply` was started with.
      root.lastApplied = String(proc.command[2])
      root.note(strings.t(event.undoable ? "applied" : "applied.noUndo") + (event.note ? " " + String(event.note) : ""), false)
    } else if (event.event === "undone") {
      input.text = ""
      root.lastApplied = ""
      root.note(strings.t("undone").arg(String(event.summary || "")), false)
    } else if (event.event === "question") {
      root.note(String(event.text || ""), false)
    } else if (event.event === "handoff") {
      // The reason is a sentence from the binary. It can quote a part of the
      // request, which the text shows as plain text.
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
    } else if (event.event === "opened") {
      root.dismiss()
    } else if (event.event === "ready") {
      root.modelReady = true
    } else if (event.event === "error") {
      root.note(String(event.message || ""), true)
    }
  }

  // Runs after the process has let go, so the next one can start.
  function afterExit() {
    if (!root.opened) return
    if (root.queued) {
      const [args, busyText, say, doubt] = root.queued
      if (args[0] !== "undo" || !root.heldFromUndo()) root.run(args, busyText, say, doubt)
      return
    }
    if (!root.ours) {
      // Over other words it is not shown, and `undo` may still ask for it.
      if (root.late !== "" && root.phase === "input" && input.text === "") root.showLate()
      return
    }
    if (root.needsModel) {
      root.needsModel = false
      root.gotEvent = false
      proc.command = [root.binary, "setup", "--model-only", "--json"]
      proc.running = true
    } else if (root.modelReady) {
      root.modelReady = false
      const text = root.pending
      root.reset()
      // The model is here now, so there can be a session. It makes this plan
      // too, because "a bit more" goes on only from a plan it made itself.
      root.sessionFailed = false
      if (text) {
        root.askSession(text)
        // It has waited for the whole download. A key must not drop it now.
        root.phase = "busy"
        root.headline = strings.t("thinking")
      } else {
        root.startSession()
      }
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
      onRead: function(line) {
        if (root.ours) root.handle(line)
        if (root.changing && root.parse(line)) root.late = line
      }
    }
    onExited: function(exitCode, exitStatus) {
      if (root.ours) root.late = ""
      else if (root.changing && root.late === "") root.late = JSON.stringify({ event: "error", message: strings.t("error.noAnswer") })
      root.changing = false
      if (root.leaving) {
        root.leaving = false
        if (!root.opened) root.leave()
        return
      }
      Qt.callLater(root.afterExit)
    }
  }

  // Started as the box opens and stopped as it closes. It plans and never
  // changes the desktop: apply and undo stay with the process above, which
  // outlives the box.
  Process {
    id: sessionProc
    command: [root.binary, "session"]
    stdinEnabled: true
    onStarted: {
      if (root.sessionSay === "") return
      sessionProc.write(root.sessionSay)
      root.sessionSay = ""
    }
    stdout: SplitParser {
      onRead: function(line) { root.handleSession(line) }
    }
    onExited: function(exitCode, exitStatus) {
      // It leaves with 0 when told to and when left idle. Anything else is
      // a binary without `session` or one that could not start.
      if (exitCode !== 0) root.sessionFailed = true
      if (!root.waitingSession || !root.opened) return
      // A preview that got no answer is dropped. A request is asked again.
      if (root.previewing) root.cancelWait()
      else Qt.callLater(root.askWithoutSession)
    }
  }

  // "Thinking" appears only if the answer is not back by then.
  Timer {
    id: busyTimer
    interval: 100
    onTriggered: {
      if (!root.waitingSession) return
      root.phase = "busy"
      root.headline = strings.t("thinking")
    }
  }

  // Typing has paused. Ask what the text so far would do. This sends an
  // `ask` to the session, which plans and changes nothing.
  Timer {
    id: previewTimer
    interval: 150
    onTriggered: {
      const text = input.text.trim()
      if (!root.livePreview || !root.opened || root.sessionFailed || !sessionProc.running) return
      if (root.waitingSession || root.phase !== "input") return
      if (text.length < 3 || root.isUndo(text)) return
      root.previewForText = text
      root.askSession(text, true)
    }
  }

  // A box left open gives the model's memory back after a minute without a
  // request. The next key typed starts a new session.
  Timer {
    id: idleTimer
    interval: 60000
    onTriggered: {
      if (sessionProc.running && !root.waitingSession) sessionProc.write(JSON.stringify({ op: "quit" }) + "\n")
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
          readOnly: root.working
          onAccepted: root.submit()
          // Editing the request throws away a plan made for the old text,
          // and an answer still on its way for it.
          onTextEdited: {
            if (root.working) return
            if (root.waitingSession) root.cancelWait()
            root.forgetPreview()
            root.reset()
            if (!root.livePreview) return
            // The one from before may have left while nothing was typed.
            root.startSession()
            previewTimer.restart()
          }
          Keys.onEscapePressed: root.dismiss()
          // A held key repeats. Only the press itself counts as Enter, so
          // holding it cannot ask, confirm and apply in one go.
          Keys.onPressed: function(event) {
            if ((event.key === Qt.Key_Down || event.key === Qt.Key_Up) && root.choose(event.key === Qt.Key_Down ? 1 : -1)) {
              event.accepted = true
              return
            }
            if (event.isAutoRepeat && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)) event.accepted = true
          }
        }

        // What can be typed, while nothing is.
        Text {
          visible: root.phase === "input" && input.text === ""
          width: parent.width
          textFormat: Text.PlainText
          text: strings.t("examples")
          color: root.foreground
          opacity: 0.5
          font.family: Style.font.family
          font.pixelSize: Style.font.body
          wrapMode: Text.Wrap
        }

        Text {
          visible: root.doubt !== ""
          width: parent.width
          textFormat: Text.PlainText
          text: root.doubt
          color: root.caution
          font.family: Style.font.family
          font.pixelSize: Style.font.body
          wrapMode: Text.Wrap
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

        Column {
          visible: root.found.length > 0
          width: parent.width
          spacing: Style.space(2)

          Text {
            width: parent.width
            textFormat: Text.PlainText
            text: strings.t("found")
            color: root.foreground
            opacity: 0.7
            font.family: Style.font.family
            font.pixelSize: Style.font.body
          }

          Repeater {
            model: root.found

            Rectangle {
              id: row
              required property var modelData
              required property int index
              width: parent.width
              height: rowText.implicitHeight + Style.space(8)
              radius: Style.cornerRadius
              color: Qt.rgba(root.foreground.r, root.foreground.g, root.foreground.b, root.chosen === row.index ? 0.15 : 0)

              Text {
                id: rowText
                anchors.verticalCenter: parent.verticalCenter
                anchors.left: parent.left
                anchors.right: rowWhere.left
                anchors.leftMargin: Style.space(8)
                anchors.rightMargin: Style.space(12)
                textFormat: Text.PlainText
                text: String(row.modelData.title || "")
                color: root.foreground
                font.family: Style.font.family
                font.pixelSize: Style.font.body
                elide: Text.ElideRight
              }

              Text {
                id: rowWhere
                anchors.verticalCenter: parent.verticalCenter
                anchors.right: parent.right
                anchors.rightMargin: Style.space(8)
                textFormat: Text.PlainText
                text: row.modelData.keys ? String(row.modelData.keys)
                  : strings.t(row.modelData.place === "manual" ? "found.manual" : "found.menu")
                color: root.foreground
                opacity: 0.6
                font.family: Style.font.family
                font.pixelSize: Style.font.body
              }

              MouseArea {
                anchors.fill: parent
                enabled: !!row.modelData.open
                onClicked: root.openRow(row.modelData)
              }
            }
          }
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
