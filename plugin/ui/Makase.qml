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
  property var service: null
  // The window the service keeps open, and whether the box is in it.
  readonly property var keeper: service && service.keptWindow ? service.keptWindow : null
  readonly property bool kept: !!keeper && keeper.box === content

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
  // opened. What it says is not shown over newer words.
  property bool ours: false
  // What `run` was asked for while such a process had not ended.
  property var queued: null
  // How a change from before the box was last opened ended, until that is
  // shown or the next change starts.
  property string late: ""
  // If it was not made, a line that says so below everything else. The words
  // and the plan above it are newer and stay.
  property string missed: ""
  property string planId: ""
  property string headline: ""
  property string detail: ""
  property string replaces: ""
  // Why the plan on screen may not be what was meant.
  property string doubt: ""
  // The words of the change made last and the doubt about it. `apply` can
  // send back a changed plan, and it knows neither.
  property string words: ""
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
  // The plan puts something of its own on the screen, such as a menu, or takes
  // a picture of it. The box closes before such a plan runs.
  property bool hides: false
  // True while the box is closed for that. It comes back if the plan fails.
  property bool hidden: false
  property bool gotEvent: false

  // The words asked about last. A plan on screen is for these, and Enter
  // applies it only while they are the words in the box.
  property string asked: ""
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

  // The session is asked for a plan after every key, and decides itself how
  // long that can wait. Such a preview only plans. Nothing changes until Enter.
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
  property int cardWidth: Math.min(Style.space(640), content.width - Style.gapsOut * 2)

  Translations { id: strings; directory: Qt.resolvedUrl("../i18n") }

  function reset() {
    // It has been on screen next to how a newer change ended.
    if (root.phase === "note" && root.late === "") root.missed = ""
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
    root.hidden = false
    // An answer still on its way was for the box as it was before.
    root.ours = false
    root.cancelWait()
    root.forgetPreview()
    root.reset()
    root.lastApplied = ""
    input.text = ""
    if (!root.opened && root.keeper) root.keeper.take(content)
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
    root.requestSeq += 1
    root.waitingSession = true
    root.previewing = preview === true
    // The binary reads 400 characters of a request. The cut here keeps the
    // line under the 16 KB a session reads, whatever was pasted.
    const ask = { op: "ask", seq: root.requestSeq, text: String(text).replace(/[\r\n]+/g, " ").slice(0, 2000) }
    if (root.previewing) ask.typing = true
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
    root.cancelWait()
    root.run(["ask"], strings.t("thinking"), root.asked)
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
    root.opened = false
    if (root.kept) root.keeper.box = null
  }

  // Should the kept window fail, the box goes on in its own with the same words.
  onKeptChanged: Qt.callLater(function() { if (root.opened) input.forceActiveFocus() })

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
      // Escape still calls this one off, so it does not say "Applying" yet.
      root.headline = strings.t("thinking")
      root.queued = [args, busyText, say, doubt]
      return
    }
    // Undo reverses the last change that was made. If the one from before the
    // box was closed was not made, that is an older change than the user
    // thinks of. The box shows how it ended instead.
    if (args[0] === "undo" && root.late !== "" && root.parse(root.late).event !== "applied") {
      root.showLate()
      return
    }
    root.headline = busyText
    root.ours = true
    root.gotEvent = false
    root.needsModel = false
    root.modelReady = false
    root.changing = args[0] === "apply" || args[0] === "undo"
    if (root.changing) {
      root.late = ""
      // Tried again, how that ends is what counts.
      if (root.words === root.asked) root.missed = ""
      root.words = root.asked
      root.doubted = doubt || ""
    }
    // An argument list, never a shell string. The request is not in it.
    root.say = say ? String(say).replace(/[\r\n]+/g, " ") : ""
    proc.command = [root.binary].concat(args)
    proc.running = true
    // The command takes longer to start than the box to close.
    root.hidden = args[0] === "apply" && root.hides
    if (root.hidden) {
      // The kept window goes empty by itself.
      if (!root.kept) blank.restart()
      root.dismiss()
    }
  }

  // In an empty box a plan is shown under its own words. They are selected, so
  // the next key replaces them. Someone who typed undo gets no plan to apply,
  // only the line that says the change was not made.
  function showLate() {
    const line = root.late
    const missed = root.missed
    const plan = root.parse(line).event === "proposal"
    const empty = input.text === ""
    root.late = ""
    root.missed = ""
    root.reset()
    input.text = root.asked = plan && empty ? root.words : ""
    input.selectAll()
    if (plan && !empty) root.note(missed, true)
    else root.handle(line)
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
        busyTimer.restart()
        // It may still wait for the next key. A binary that does not know the
        // word says so under this number, and no request has that one.
        if (sessionProc.running) sessionProc.write(JSON.stringify({ op: "go", seq: 0 }) + "\n")
      }
      return
    }
    previewTimer.stop()
    // A plan for other words than the box holds now is never applied, however
    // it came. It is dropped, and Enter asks about the words that are there.
    if (root.phase === "proposal" && root.asked !== text || root.previewForText !== "" && root.previewForText !== text) {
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
      root.lastApplied = root.planId
      root.run(["apply", root.planId], strings.t("applying"), "", root.doubt)
    } else if (root.isUndo(text)) {
      root.forgetPreview()
      root.asked = text
      root.run(["undo"], strings.t("thinking"))
    } else if (text) {
      // The preview already has the answer to this text.
      if (root.previewLine !== "" && root.previewForText === text) {
        const line = root.previewLine
        root.forgetPreview()
        root.handle(line)
        return
      }
      root.forgetPreview()
      root.asked = text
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
      // The binary marks changes people rely on, such as shutting down or
      // turning Bluetooth off. The box says so before the second Enter.
      root.risky = event.tier === "confirm"
      root.hides = event.hides === true
      // `changed` marks a plan that takes the place of the one Enter was
      // pressed on, because the desktop moved on in between.
      root.doubt = event.unsure === "guess" ? strings.t("doubt.guess")
        : event.unsure === "not" ? strings.t("doubt.not")
        : event.unsure === "left" ? strings.t("doubt.left").arg(String(event.left || ""))
        : event.changed ? root.doubted : ""
      if (root.doubt !== "") root.risky = true
      root.hint = (event.changed ? strings.t("hint.changed") + " " : "")
        + strings.t(root.doubt !== "" ? "hint.doubt" : root.risky ? "hint.confirm" : "hint.apply")
        + (event.shortcut ? " " + strings.t("hint.key").arg(String(event.shortcut)) : "")
    } else if (event.event === "applied") {
      input.text = ""
      // It goes on in a window that opened, and that needs the keyboard. A box
      // that was opened again since then stays.
      if (event.opened && root.ours && !event.note) return root.dismiss()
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

  // The plan the box was closed for did not go through. The box opens again with
  // its words, to show what the process says about it.
  function comeBack() {
    root.open("")
    root.ours = true
    input.text = root.asked = root.words
    input.selectAll()
  }

  // Runs after the process has let go, so the next one can start.
  function afterExit() {
    // Enter can have started the next one already.
    if (!root.opened || proc.running) return
    if (root.queued) {
      root.run(...root.queued)
    } else if (!root.ours) {
      // Not over newer words. There, `missed` says it if it was not made.
      if (root.late !== "" && root.phase === "input" && input.text === "") root.showLate()
    } else if (root.needsModel) {
      root.needsModel = false
      root.gotEvent = false
      proc.command = [root.binary, "setup", "--model-only", "--json"]
      proc.running = true
    } else if (root.modelReady) {
      root.modelReady = false
      // The model is here now, so there can be a session. It makes this plan
      // too, because "a bit more" goes on only from a plan it made itself.
      root.sessionFailed = false
      root.askSession(root.asked)
      // It has waited for the whole download. A key must not drop it now.
      root.phase = "busy"
      root.headline = strings.t("thinking")
    } else if (!root.gotEvent && !root.waitingSession && (root.phase === "busy" || root.phase === "setup")) {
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
        const event = root.parse(line)
        if (root.hidden && event && event.event !== "applied") root.comeBack()
        if (root.ours) root.handle(line)
        if (root.changing && event) root.late = line
      }
    }
    onExited: function(exitCode, exitStatus) {
      if (root.hidden && !root.gotEvent) {
        root.comeBack()
        root.note(strings.t("error.noAnswer"), true)
      }
      if (root.changing) {
        root.late = root.ours ? "" : root.late || JSON.stringify({ event: "error", message: strings.t("error.noAnswer") })
        const event = root.parse(root.late)
        if (event) root.missed = event.event === "applied" || event.event === "undone" ? ""
          : root.words + ": " + String(event.message || event.text || strings.t("error.noAnswer"))
      }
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
      // At once, so that no key can change the words in between.
      else root.askWithoutSession()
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

  // A key was typed. Ask what the text so far would do. This sends an `ask`
  // to the session, which plans and changes nothing. Keys that come in
  // together are one version.
  Timer {
    id: previewTimer
    interval: 0
    onTriggered: {
      const text = input.text.trim()
      if (!root.opened || root.sessionFailed || !sessionProc.running) return
      if (root.waitingSession || root.phase !== "input") return
      if (text.length < 3 || root.isUndo(text)) return
      root.previewForText = text
      root.asked = text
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

  // Hyprland fades out a closed window with what it showed last, and a screenshot
  // would catch that. So the window first goes empty, and then away.
  Timer { id: blank; interval: 100 }

  OverlayWindow {
    id: panel
    shown: root.opened && !root.kept || blank.running
    WlrLayershell.namespace: "makase"
  }

  Item {
    id: content
    parent: root.kept ? root.keeper.contentItem : panel.contentItem
    anchors.fill: parent

    Rectangle {
      opacity: root.opened ? 1 : 0
      anchors.fill: parent
      color: Commons.Color.menu.scrim
    }

    MouseArea {
      anchors.fill: parent
      onClicked: root.dismiss()
    }

    BorderSurface {
      id: card
      opacity: root.opened ? 1 : 0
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
          // Editing the request throws away a plan made for the old text,
          // and an answer still on its way for it.
          onTextEdited: {
            if (root.phase === "busy" || root.phase === "setup") return
            const text = input.text.trim()
            // A space changes nothing about a plan that is there.
            if (text !== "" && root.previewForText === text && !root.waitingSession) return
            if (root.waitingSession) {
              root.cancelWait()
              // The next request stops the model. This does it when there is none.
              if (sessionProc.running && (text.length < 3 || root.isUndo(text))) sessionProc.write(JSON.stringify({ op: "drop" }) + "\n")
            }
            root.forgetPreview()
            root.reset()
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

        Text {
          visible: root.missed !== ""
          width: parent.width
          textFormat: Text.PlainText
          text: root.missed
          color: Commons.Color.urgent
          font.family: Style.font.family
          font.pixelSize: Style.font.body
          wrapMode: Text.Wrap
        }
      }
    }
  }
}
