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
  // The window the plan is about. An app or a web page wrote that title.
  property string about: ""
  // The rows under the plan: cards, and menus, keys and pages of the manual.
  // `held` waits for Enter while the text is still being typed.
  property var found: []
  property var held: []
  property int chosen: -1
  // The request a session found the rows for, and it takes a pick by their place
  // in `found`. 0 for rows that can only open something.
  property int rowsOf: 0
  // True if the rows came beside a plan, and not as the answers to a question.
  property bool beside: false
  // When the rows came, and when something above them last moved them.
  property double rowsAt: 0
  property double movedAt: 0
  // The rows are for older words. They are gray until the new ones are there.
  property bool rowsOld: false
  // The row the session was asked for, until its answer is in.
  property var picking: null
  readonly property int rowsShown: found.filter(function(row) { return !root.isPlan(row) }).length
  // The plan applied last, while the box stays open. "A bit more" goes on
  // from it.
  property string lastApplied: ""
  property string hint: ""
  property bool failed: false
  property bool risky: false
  // The first Enter applies the plan, however short it has been on screen.
  property bool once: false
  // The first of the two presses a risky plan takes has come.
  property bool pressed: false
  // The card the plan was made from, if it was one.
  property string planCard: ""
  // What a row for the same thing is called. Every app has the same card.
  property string planTitle: ""
  // What the box does around the plan. `first`: it closes, and then the plan
  // runs, because that puts up a menu or takes a picture of the screen. `goes`:
  // the plan opens something, and the box closes a moment later. Or `stays`.
  property string leaves: "stays"
  // True while the box is closed for that. It comes back if the plan fails.
  property bool hidden: false
  // It did come back, by itself. Whoever types then may mean another window, so
  // until it is opened again every plan has to be seen before it is applied.
  property bool cameBack: false
  // The change asked for last in this box was not made.
  property bool notMade: false
  // The process that runs is for such a change, and not for an undo.
  property bool applies: false
  property bool gotEvent: false
  // The process that runs says plain sentences and not events.
  property bool plain: false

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
  // The words Enter was pressed on before their plan was there, and when. That
  // counts for a second, and only for a plan that takes one Enter.
  property string early: ""
  property double earlyAt: 0

  // The list of failed requests is on. The session says so with each answer, and
  // without that the box tells it nothing.
  property bool misses: false
  // The answer on screen is that Makase cannot do it.
  property bool refused: false
  // A plan nobody took, until it is clear whether the next words mean the same.
  property var leftOut: null
  // The change made last: its words, its card and when. An undo soon after says
  // that it was not what was meant.
  property var made: null
  // The session still has to read what it was told as the box closed.
  property bool telling: false

  // The plan of a change that goes back by itself, while the box asks whether to
  // keep it, and until when it asks.
  property string keepId: ""
  property double keepUntil: 0
  // The same plan once somebody types at that question, and how long it has left.
  // "Keep it" is still an answer then.
  property string backId: ""
  property int backIn: 0
  // The time was up before anybody answered. A "yes" that comes now is for that.
  property bool tooLate: false
  // What to show while an answer that takes long is on its way. It is on screen
  // as a sentence that asks for Enter until then. Empty for any other answer.
  property string waits: ""
  // The request on its way is for such an answer, and these are those words.
  property string slowly: ""
  readonly property bool isSlow: root.slowly !== "" && root.waitingSession
  // The request asked last was still being typed.
  property bool asTyped: false
  // The answer on screen is a secret. It goes with the next key.
  property bool secret: false
  // A sentence that came beside an answer. A session says it once, so it stays
  // until the box closes.
  property string also: ""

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
    root.about = ""
    root.doubt = ""
    root.held = []
    root.hint = ""
    root.failed = false
    root.risky = false
    root.once = false
    root.pressed = false
    root.planCard = ""
    root.refused = false
    root.queued = null
    root.keepId = ""
    root.waits = ""
    root.secret = false
  }

  function dropRows() {
    root.found = []
    root.chosen = -1
    root.rowsOf = 0
    root.rowsOld = false
  }

  // The words changed. The rows stay where they are, so that nothing flickers,
  // and cannot be picked.
  function ageRows() {
    root.chosen = -1
    root.rowsOld = true
  }

  // `of` is the request the session knows them by. The same rows again are no
  // new ones: a question brings them with Enter after they were already there.
  function showRows(rows, of, beside) {
    // The rows of a question are all there is to choose from, so none is left out.
    const most = !beside ? 6 : of > 0 ? 3 : 5
    const now = rows.slice(0, most)
    if (root.rowsOld || root.rowsOf !== of || JSON.stringify(root.found) !== JSON.stringify(now)) {
      root.chosen = -1
      root.found = now
      root.rowsAt = Date.now()
    }
    root.rowsOf = of
    root.rowsOld = false
    root.beside = beside
  }

  // The plan on screen is not offered a second time. The row keeps its place in
  // `found`, because the session counts it.
  function isPlan(row) {
    return root.phase === "proposal" && root.planCard !== "" && row.card === root.planCard && row.title === root.planTitle
  }

  // Whether these words answer "Keep this?".
  function keeps(text) {
    if (root.backId === "" && !root.tooLate) return false
    return /^(yes|yes please|yep|yeah|ok|okay|sure|looks good|(yes,? |ok,? |please )?keep( (it|this|that|the|new|screen|display|size|resolution|rate|refresh|way|like|please))*)[.!]*$/i.test(text)
  }

  // And whether they answer it with a no. An undo does too, and runs as one anyway.
  // Right after a change of the screen the first letters of it can get lost.
  function drops(text) {
    return (root.backId !== "" || root.tooLate)
      && /^(n?do|no|nope|nah|no thanks|no thank you|no,? don'?t|don'?t|don'?t keep (it|this|that)|cancel|(no,? |please )?(go|put|change|turn|switch|bring|set) (it |this |that |the screen )?back)( please)?[.!]*$/i.test(text)
  }

  function forgetPreview() {
    previewTimer.stop()
    root.previewForText = ""
    root.previewing = false
    root.previewLine = ""
  }

  function isUndo(text) {
    return /^(\/|((ok|okay|oh|no|oops|whoops|please|pls)[,!.]?\s+)*)(undo|revert)(\s+(that|it|this|change|last(\s+(change|one|thing))?|(the|my)\s+last\s+(change|one|thing)))?(,?\s+(please|pls|thanks))?[.!?]*$/i.test(text)
  }

  // `/misses on`, `off` and `clear` change something, so they run as a command.
  function missesWord(text) {
    const said = text.match(/^\/misses\s+(on|off|clear)$/i)
    return said ? said[1].toLowerCase() : ""
  }

  function open(payloadJson) {
    // Asked to open while it is open and at work, it goes on showing that.
    if (root.opened && (root.phase === "busy" || root.phase === "setup")) {
      input.forceActiveFocus()
      return
    }
    root.leaving = false
    root.hidden = false
    root.cameBack = false
    root.notMade = false
    // An answer still on its way was for the box as it was before.
    root.ours = false
    root.cancelWait()
    root.forgetPreview()
    root.reset()
    root.dropRows()
    goes.stop()
    root.leftOut = null
    root.misses = false
    root.lastApplied = ""
    root.also = ""
    root.backId = ""
    root.tooLate = false
    input.text = ""
    if (!root.opened && root.keeper) root.keeper.take(content)
    root.opened = true
    root.sessionFailed = false
    root.startSession()
    root.showNews(String(payloadJson || ""))
    Qt.callLater(function() { input.forceActiveFocus() })
  }

  // How a change ended that took the box away. The service passes it on after the
  // shell was started again. Nobody opened this box, so what is typed into it may
  // be meant for another window.
  function showNews(line) {
    const event = root.parse(line)
    if (!event || ["applied", "undone", "question", "error"].indexOf(event.event) < 0) return
    root.cameBack = true
    root.handle(line)
  }

  // The shell loads this file to open it. On Omarchy 4.5 it also loads it anew when
  // the bar or the dock changes, and then nobody opens the box that was there.
  Timer {
    interval: 100
    running: true
    onTriggered: if (!root.opened) news.running = true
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
    if (root.telling) {
      // It was just told something, and would be gone before it has read that.
      sessionProc.write(JSON.stringify({ op: "drop" }) + "\n")
      sessionProc.write(JSON.stringify({ op: "quit" }) + "\n")
      lastWords.restart()
      return
    }
    // A session only plans, so stopping it mid-request loses nothing.
    sessionProc.running = false
  }

  // Stops waiting for the answer to the last request. If it still comes, its
  // number no longer matches and it is dropped.
  function cancelWait() {
    root.requestSeq += 1
    root.waitingSession = false
    root.previewing = false
    root.picking = null
    root.early = ""
    busyTimer.stop()
  }

  // Sends a request down the session's pipe. Never on a command line.
  // `preview` marks one sent while the text is still being typed.
  function askSession(text, preview) {
    root.reset()
    root.ageRows()
    // The binary reads 400 characters of a request. The cut here keeps the
    // line under the 16 KB a session reads, whatever was pasted.
    const ask = { op: "ask", seq: root.requestSeq + 1, text: String(text).replace(/[\r\n]+/g, " ").slice(0, 2000), rows: 3 }
    if (preview === true) ask.typing = true
    if (root.lastApplied !== "") ask.after = root.lastApplied
    root.send(ask, preview === true)
  }

  // `message` has the number of the request it is, one more than the last.
  function send(message, preview) {
    root.requestSeq = message.seq
    root.waitingSession = true
    root.previewing = preview
    root.asTyped = message.typing === true
    root.slowly = ""
    root.picking = null
    const line = JSON.stringify(message) + "\n"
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

  // An answer that waits for Enter got it. The same words go out again, now as a
  // request that nobody types at any more.
  function askSlowly(words) {
    root.forgetPreview()
    root.askSession(root.asked)
    root.slowly = words
    root.phase = "busy"
    root.headline = words
  }

  // Says how long the change stays. The binary has a timer of its own, which
  // started before this one. So this one ends a second before it.
  function askToKeep() {
    const left = Math.ceil((root.keepUntil - Date.now()) / 1000)
    if (root.backId !== "") {
      root.backIn = left
      if (left <= 0) {
        root.backId = ""
        root.tooLate = true
      }
    } else if (left > 0) {
      root.hint = strings.t("keep.hint").arg(left)
    } else {
      root.keepId = ""
      root.tooLate = true
      root.note(strings.t("keep.over"), false)
    }
  }

  // Escape does not wait for the time to be up. No plan is on screen then.
  function putBack() {
    root.run(["undo"], strings.t("thinking"))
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
      root.dropRows()
      if (root.waitingSession && !root.previewing) root.askWithoutSession()
      else if (root.waitingSession) root.cancelWait()
      return
    }
    if (event.event === "waits") {
      const left = Number(event.left || 0)
      if (!root.opened || root.keepId !== "" || root.backId !== "" || !(left > 0)) return
      root.backId = String(event.id || "")
      root.keepUntil = Date.now() + left * 1000
      root.askToKeep()
      return
    }
    if (event.also) root.also = String(event.also)
    if (!root.waitingSession || event.seq !== root.requestSeq) return
    if (event.event === "skipped") {
      // For a pick it means that the row is gone. Else the typing had moved past
      // the request, and a newer one is on its way.
      if (root.picking) root.notPicked()
      return
    }
    if (event.event === "matches") {
      // They come before the answer, and that is still to come.
      if (Array.isArray(event.rows) && root.asked === input.text.trim()) root.showRows(event.rows, event.seq, true)
      return
    }
    const early = root.takeEarly()
    root.waitingSession = false
    root.misses = event.misses === true
    busyTimer.stop()
    // Enter came before the answer that asks for it.
    if (event.on_enter && root.asTyped && !root.previewing) return root.askSlowly(String(event.on_enter))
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
        root.handle(line, true)
      } else if (event.event === "question" && event.kind === "answer" && (!event.found || event.secret === true)) {
        // An answer changes nothing, so it need not wait for Enter.
        root.handle(line)
      } else if (event.event === "question" && root.missesWord(root.asked) !== "") {
        // Nor does this, and it says what Enter would do.
        root.handle(line)
        root.hint = strings.t("hint.apply")
      } else if (event.event === "question" || event.event === "handoff") {
        root.previewLine = line
        // A pick is among the rows that came last, so those are the ones to show.
        if (Array.isArray(event.rows)) root.showRows(event.rows, event.seq, false)
        else if (root.rowsOld) root.dropRows()
      } else {
        if (root.rowsOld) root.dropRows()
        // An error is shown when Enter asks again, and not before.
        root.previewForText = ""
      }
      return
    }
    root.handle(line)
    if (early && root.once) root.applyPlan(true)
    root.picking = null
  }

  // True if Enter was pressed for the words in the box less than a second ago,
  // while their plan was on its way. It counts once, for whatever came.
  function takeEarly() {
    const fits = root.early !== "" && root.early === root.asked && root.early === input.text.trim() && Date.now() - root.earlyAt < 1000
    root.early = ""
    return fits
  }

  // The only place where a plan starts to run. `unread` says that the user may
  // not have seen it. The binary then makes sure that undo can reverse it, and
  // sends it back if not.
  function applyPlan(unread, held) {
    // Many people tap Enter twice. The second one must not pick something in the
    // menu that comes up, or land in the window below. A plan that takes two has
    // had its second one.
    if (!held && root.leaves === "first" && !root.risky && !proc.running) {
      root.chosen = -1
      root.phase = "busy"
      hold.unread = unread
      hold.restart()
      return
    }
    root.lastApplied = root.planId
    root.made = { card: root.planCard, at: 0 }
    root.run(unread ? ["apply", root.planId, "--unread"] : ["apply", root.planId], strings.t("applying"), "", root.doubt, held)
  }

  function close() {
    // Stops a download this box started. It picks up where it left off next time.
    // A change that is being applied or undone runs to the end instead.
    if (!root.changing) proc.running = false
    goes.stop()
    hold.stop()
    root.opened = false
    // Nobody is asked any more, and the change goes back by itself.
    root.keepId = ""
    root.backId = ""
    if (root.secret) root.reset()
    root.setAside()
    root.judge("")
    root.forgetPreview()
    root.stopSession()
    if (root.kept) root.keeper.box = null
  }

  // Should the kept window fail, the box goes on in its own with the same words.
  onKeptChanged: Qt.callLater(function() { if (root.opened) input.forceActiveFocus() })

  function dismiss() {
    if (root.changing && !root.hidden) unheard.running = true
    root.close()
    // The shell unloads this file on hide, which would kill a change that is
    // still running. The window is hidden now and the shell hears once it ends.
    root.leaving = true
    root.leaveOnceDone()
  }

  function leaveOnceDone() {
    if (!root.leaving || root.changing || root.telling) return
    root.leaving = false
    if (!root.opened) root.leave()
  }

  function leave() {
    if (root.shell && typeof root.shell.hide === "function")
      root.shell.hide((root.manifest && root.manifest.id) || root.pluginId)
  }

  function run(args, busyText, say, doubt, held) {
    root.judge(root.asked)
    root.reset()
    root.dropRows()
    goes.stop()
    root.phase = "busy"
    if (proc.running) {
      // Escape still calls this one off, so it does not say "Applying" yet.
      root.headline = strings.t("thinking")
      root.queued = [args, busyText, say, doubt]
      waitsFor.restart()
      return
    }
    // Undo reverses the last change that was made. If the one from before the
    // box was closed was not made, that is an older change than the user
    // thinks of. The box shows how it ended instead.
    if (args[0] === "undo" && root.late !== "" && root.parse(root.late).event !== "applied") {
      root.showLate()
      return
    }
    // The same in the box where that was said. Typed once more, it is meant.
    if (args[0] === "undo" && root.notMade) {
      root.notMade = false
      input.text = ""
      root.note(strings.t("undo.notMade"), false)
      return
    }
    root.headline = busyText
    root.ours = true
    root.gotEvent = false
    root.needsModel = false
    root.modelReady = false
    root.plain = args[0] === "misses"
    root.applies = args[0] === "apply"
    root.changing = args[0] === "apply" || args[0] === "undo" || args[0] === "keep" || root.plain
    if (root.changing) {
      root.late = ""
      if (args[0] !== "apply") root.backId = ""
      root.tooLate = false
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
    root.hidden = args[0] === "apply" && root.leaves === "first"
    if (root.hidden) {
      // The kept window goes empty by itself, and after `hold` both are.
      if (!root.kept && !held) blank.restart()
      root.dismiss()
    }
    if (args[0] === "apply" && root.leaves === "goes") goes.restart()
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
    root.dropRows()
    input.text = root.asked = plan && empty ? root.words : ""
    input.selectAll()
    if (plan && !empty) root.note(missed, true)
    else root.handle(line)
  }

  function note(text, isError) {
    goes.stop()
    root.phase = "note"
    root.movedAt = Date.now()
    root.headline = text
    root.detail = ""
    root.replaces = ""
    root.about = ""
    root.failed = isError
    root.hint = strings.t(root.rowsOf === 0 && root.found.some(root.canPick) ? "hint.found" : "hint.close")
  }

  // What stands at the end of a row. `whose` marks a key or a menu entry that
  // the user made, and Makase knows nothing about what it does.
  function whereIs(row) {
    if (row.place === "do") return ""
    const place = row.keys ? String(row.keys) : row.whose ? "" : strings.t(row.place === "manual" ? "found.manual" : "found.menu")
    return [String(row.whose || ""), place].filter(function(part) { return part !== "" }).join(", ")
  }

  // A key has nothing to open. If it can be picked, a session has to say how.
  function canPick(row) {
    return !root.isPlan(row) && (!!row.open || root.rowsOf > 0)
  }

  // Moves through the rows that can be picked.
  function choose(step) {
    if (root.rowsOld) return true
    let at = root.chosen
    do { at += step } while (at >= 0 && at < root.found.length && !root.canPick(root.found[at]))
    if (at >= -1 && at < root.found.length) root.chosen = at
    // An Enter from before was about the plan, and now it is about the row.
    if (root.chosen >= 0) root.early = ""
    return root.found.length > 0
  }

  // By Enter or by mouse. A row that was not there a moment ago is not what the
  // user means, and under the mouse neither is one that just moved there.
  function pick(at, byMouse) {
    const row = root.found[at]
    const text = input.text.trim()
    const now = Date.now()
    if (!row || root.rowsOld || root.picking || root.asked !== text || hold.running || !root.canPick(row)) return
    if (now - root.rowsAt < 400 || byMouse && now - root.movedAt < 400) return
    // An answer to a question is no sign that something went wrong.
    if (root.beside) {
      const others = root.near().filter(function(card) { return card !== row.card })
      root.tellMissed(text, "other_row", row.card ? [String(row.card)].concat(others) : others)
    }
    root.refused = false
    if (row.open) {
      root.forgetPreview()
      root.cancelWait()
      root.openRow(root.found[at])
    } else if (sessionProc.running) {
      root.forgetPreview()
      root.send({ op: "pick", seq: root.requestSeq + 1, of: root.rowsOf, row: at }, false)
      root.picking = row
      root.chosen = -1
      root.early = text
      root.earlyAt = now
    } else {
      root.askAnew()
    }
  }

  // The session has nothing to run for that row.
  function notPicked() {
    const row = root.picking
    root.cancelWait()
    if (row.keys && !row.card) root.note(strings.t("found.press").arg(String(row.keys)), false)
    else root.askAnew()
  }

  // The rows are gone, with the session they came from. The next ones come as
  // they do while typing.
  function askAnew() {
    root.forgetPreview()
    root.reset()
    root.dropRows()
    root.startSession()
    previewTimer.restart()
  }

  function openRow(row) {
    if (row && row.open) root.run(["open", String(row.open)], strings.t("opening"))
  }

  function submit() {
    const text = input.text.trim()
    const now = Date.now()
    const sinceEnter = now - root.enterAt
    root.enterAt = now
    if (root.chosen >= 0 && root.chosen < root.found.length) {
      root.pick(root.chosen, false)
      return
    }
    // A second tap right behind the first is the same Enter.
    if (sinceEnter < 400) return
    const word = root.missesWord(text)
    if (word !== "" && root.phase !== "busy" && root.phase !== "setup") {
      root.cancelWait()
      root.forgetPreview()
      root.asked = text
      // What counts from here on is what the session says with its next answer.
      root.misses = false
      if (word === "on") root.run(["misses", "on"], strings.t("thinking"))
      else if (word === "off") root.run(["misses", "off"], strings.t("thinking"))
      else root.run(["misses", "clear"], strings.t("thinking"))
      return
    }
    if (root.waitingSession) {
      if (root.asked === text && !root.picking) {
        root.early = text
        root.earlyAt = now
      }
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
    if (root.phase === "busy" || root.phase === "setup") return
    if (root.tooLate && (root.keeps(text) || root.drops(text))) {
      root.forgetPreview()
      root.tooLate = false
      input.text = ""
      root.note(strings.t("keep.over"), false)
      return
    }
    if (root.drops(text)) {
      root.forgetPreview()
      root.asked = text
      input.text = ""
      root.putBack()
      return
    }
    if (root.keeps(text)) {
      root.forgetPreview()
      root.asked = text
      root.run(["keep", root.backId], strings.t("thinking"))
      input.text = ""
      return
    }
    if (root.keepId !== "" && text === "") {
      // The question has to be there long enough to read, like a plan.
      if (now - root.movedAt >= 400) root.run(["keep", root.keepId], strings.t("thinking"))
      return
    }
    if (root.waits !== "" && root.asked === text) {
      root.askSlowly(root.waits)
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
      // A clear plan that undo can reverse needs no look. Any other has to be
      // on screen long enough to read. A change to how the desktop behaves takes
      // two presses, and one from before the plan was there is not among them.
      const unread = now - root.planShownAt < 400
      const first = root.risky && !root.pressed
      root.pressed = true
      if (root.held.length > 0) root.showRows(root.held, 0, true)
      root.held = []
      // An Enter that came too early was seen, so the box says what it waits for.
      if (first || unread && !root.once) root.hint = strings.t("hint.again")
      if (first || unread && !root.once) return
      root.applyPlan(unread)
    } else if (root.isUndo(text)) {
      root.forgetPreview()
      root.asked = text
      root.run(["undo"], strings.t("thinking"))
    } else if (text) {
      // The preview already has the answer to this text.
      if (root.previewLine !== "" && root.previewForText === text) {
        const line = root.previewLine
        root.forgetPreview()
        root.tooLate = false
        root.handle(line)
        return
      }
      root.forgetPreview()
      root.tooLate = false
      root.asked = text
      root.judge(text)
      if (root.sessionFailed) {
        root.run(["ask"], strings.t("thinking"), text)
        return
      }
      root.askSession(text)
      root.early = text
      root.earlyAt = now
    }
  }

  // The cards that came near the words in the box.
  function near() {
    const cards = [root.planCard].concat(root.rowsOld ? [] : root.found.map(function(row) { return String(row.card || "") }))
    return cards.filter(function(card, at) { return card !== "" && cards.indexOf(card) === at })
  }

  // The words on screen are about to go. A refusal is told at once. Of a plan
  // that was there to read, nobody knows yet whether the next words mean the same.
  function setAside() {
    if (root.refused) {
      root.tellMissed(root.asked, "refused", root.near())
    } else if (root.phase === "proposal" && Date.now() - root.planShownAt >= 400) {
      root.judge(root.asked)
      root.leftOut = { text: root.asked, why: root.doubt !== "" ? "unsure" : "not_taken", near: root.near() }
    }
    root.refused = false
  }

  // The user went on to `text`. With half of the words in it that is the same
  // wish again, and the plan before it is no miss of its own. The last word may
  // not have been written out.
  function judge(text) {
    const before = root.leftOut
    root.leftOut = null
    if (!before) return
    const now = text.toLowerCase().split(/\s+/)
    const words = before.text.toLowerCase().split(/\s+/)
    const kept = words.filter(function(word, at) {
      return now.some(function(other) { return at === words.length - 1 ? other.startsWith(word) : other === word })
    }).length
    if (kept * 2 < words.length) root.tellMissed(before.text, before.why, before.near)
  }

  function tellMissed(text, why, near) {
    if (!root.misses || !sessionProc.running) return
    sessionProc.write(JSON.stringify({ op: "missed", text: text.slice(0, 2000), why: why, near: near }) + "\n")
    // The box is on its way out, and the session goes with it.
    root.telling = !root.opened
  }

  function megabytes(bytes) {
    return Math.floor(Number(bytes || 0) / 1000000)
  }

  // `preview` is true for a plan nobody asked for with Enter yet.
  function handle(line, preview) {
    const event = root.parse(line)
    if (!event) return
    root.gotEvent = true
    const isNew = Array.isArray(event.found) && event.found.length > 0
    if (Array.isArray(event.rows)) root.showRows(event.rows, event.seq || 0, false)
    else if (isNew && !preview) root.showRows(event.found, 0, true)
    else if (root.rowsOld) root.dropRows()
    root.held = isNew && preview ? event.found : []
    // Only a session gives its answers a number. `apply` failed at something else.
    root.refused = (event.event === "handoff" || event.event === "error") && event.seq !== undefined

    if (event.event === "proposal") {
      goes.stop()
      root.phase = "proposal"
      root.planShownAt = root.movedAt = Date.now()
      root.planId = String(event.id || "")
      root.headline = String(event.summary || "")
      root.detail = String(event.detail || "")
      root.about = String(event.about || "")
      root.replaces = event.replaces ? strings.t("replaces").arg(String(event.replaces)) : ""
      // The binary marks changes people rely on, such as shutting down or
      // turning Bluetooth off. The box says so before the second Enter.
      root.risky = event.tier === "confirm"
      root.pressed = false
      // A binary from before `leaves` says only whether the box is in the way.
      root.leaves = String(event.leaves || (event.hides === true ? "first" : "stays"))
      root.planCard = String(event.card || "")
      // The plan for a setting says more than its row: "Volume: 65% to 40%".
      root.planTitle = root.picking ? String(root.picking.title || "") : root.headline
      // `changed` marks a plan that takes the place of the one Enter was
      // pressed on, because the desktop moved on in between.
      root.doubt = event.unsure === "guess" ? strings.t("doubt.guess")
        : event.unsure === "not" ? strings.t("doubt.not")
        : event.unsure === "left" ? strings.t("doubt.left").arg(String(event.left || ""))
        : event.changed ? root.doubted : ""
      if (root.doubt !== "" || root.cameBack && event.changed) root.risky = true
      root.once = event.once === true && !root.risky && !event.changed && !root.cameBack
      if (root.chosen >= 0 && root.isPlan(root.found[root.chosen])) root.chosen = -1
      root.hint = (event.changed ? strings.t("hint.changed") + " " : "")
        + strings.t(root.doubt !== "" ? "hint.doubt" : event.tier === "confirm" ? "hint.confirm" : "hint.apply")
        + (event.shortcut ? " " + strings.t("hint.key").arg(String(event.shortcut)) : "")
      // It was sent back without a change, and this says what to know first.
      if (event.message && !event.changed) root.hint = String(event.message)
    } else if (event.event === "applied") {
      if (root.made) root.made = { text: root.words, card: root.made.card, at: Date.now() }
      // The box keeps the keyboard a little longer, for a second tap on Enter.
      if (goes.running && !event.note) return
      input.text = ""
      // It goes on in a window that opened, and that needs the keyboard. A box
      // that was opened again since then stays.
      if (event.opened && root.ours && !event.note) return root.dismiss()
      root.note(root.doneLine(event), false)
      // Not for a change from before the box was last opened.
      if (Number(event.keep) > 0 && root.lastApplied !== "") {
        root.keepId = root.lastApplied
        root.keepUntil = Date.now() + (Number(event.keep) - 1) * 1000
        root.headline = String(event.done || event.summary || "") + "\n" + strings.t("keep")
        root.askToKeep()
      }
    } else if (event.event === "undone") {
      input.text = ""
      root.lastApplied = ""
      const made = root.made
      root.made = null
      if (made && Date.now() - made.at < 60000) root.tellMissed(made.text, "undone", made.card !== "" ? [made.card] : [])
      root.note(strings.t("undone").arg(String(event.summary || "")), false)
    } else if (event.event === "question") {
      root.note(String(event.text || ""), false)
      root.waits = root.asTyped ? String(event.on_enter || "") : ""
      root.secret = event.secret === true
      // The answer takes the place of the words that brought the question.
      if (event.asks === true) input.selectAll()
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

  // What was done, whether it can be reversed, and what else there is to know.
  // Several changes come one to a line.
  function doneLine(event) {
    // A sentence that ends in words to type gets a line of its own.
    const done = String(event.done || "") || strings.t("applied").arg(String(event.summary || "").replace(/\.?\n/g, ", ").replace(/\.$/, ""))
    const undo = event.undoable ? strings.t("applied.undo") : event.done ? "" : strings.t("applied.noUndo")
    const rest = [undo, String(event.note || "")].filter(function(part) { return part !== "" }).join(" ")
    return rest === "" ? done : done + (done.indexOf("\n") >= 0 || event.done && !/[.!?]$/.test(done) ? "\n" : " ") + rest
  }

  // The plan the box was closed for did not go through. The box opens again with
  // its words, to show what the process says about it.
  function comeBack() {
    root.open("")
    root.ours = true
    root.cameBack = true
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
      onRead: function(said) {
        // `makase misses` talks to people, in plain words.
        const line = root.plain && !root.parse(said) ? JSON.stringify({ event: "question", text: said }) : said
        const event = root.parse(line)
        // A box that closed while something opened also has to show a note.
        if (root.hidden && event && (event.event !== "applied" || event.note && root.leaves === "goes")) root.comeBack()
        if (root.ours) root.handle(line)
        // The Enter that sent it here was the first one, but not for a plan that
        // is another one by now.
        if (root.ours && root.changing && event && !event.changed) root.pressed = true
        if (root.ours && event && root.applies) root.notMade = event.event !== "applied"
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
        if (event) root.missed = event.event === "applied" || event.event === "undone" || event.kind === "answer" ? ""
          : root.words + ": " + String(event.event === "proposal" && !event.changed ? strings.t("unread") : event.message || event.text || strings.t("error.noAnswer"))
      }
      root.changing = false
      if (root.leaving) {
        root.leaveOnceDone()
        return
      }
      Qt.callLater(root.afterExit)
    }
  }

  // Says something only if a change ended just now, or is about to.
  Process {
    id: news
    command: [root.binary, "told", "--heard"]
    stdout: SplitParser {
      onRead: function(line) {
        if (!root.opened) root.open(line)
        else if (root.phase === "input" && input.text === "") root.showNews(line)
      }
    }
  }

  // The user closed the box while a change ran, and wants to hear no more of it.
  Process {
    id: unheard
    command: [root.binary, "told", "--drop"]
  }

  // Started as the box opens and stopped as it closes. It plans and never
  // changes the desktop: apply and undo stay with the process above, which
  // outlives the box.
  Process {
    id: sessionProc
    command: [root.binary, "session"]
    stdinEnabled: true
    onStarted: {
      // A change of the screen that was made before the box closed may still wait to
      // be kept. A binary that does not know the word answers under the same number,
      // and no request has that one.
      sessionProc.write(JSON.stringify({ op: "waits", seq: 0 }) + "\n")
      if (root.sessionSay === "") return
      sessionProc.write(root.sessionSay)
      root.sessionSay = ""
    }
    stdout: SplitParser {
      onRead: function(line) { root.handleSession(line) }
    }
    onExited: function(exitCode, exitStatus) {
      if (root.telling) {
        root.telling = false
        lastWords.stop()
        root.leaveOnceDone()
        // The box was opened again meanwhile, and this one was not for it. What
        // it was asked since then, the next one is asked again.
        if (root.opened) Qt.callLater(function() {
          root.startSession()
          previewTimer.restart()
        })
      } else if (exitCode !== 0) {
        // It leaves with 0 when told to and when left idle. Anything else is
        // a binary without `session` or one that could not start.
        root.sessionFailed = true
      }
      if (!root.waitingSession || !root.opened) return
      // A preview that got no answer is dropped. A request is asked again.
      if (root.previewing) {
        root.cancelWait()
        root.dropRows()
      }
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
      // A pick leaves the plan on screen until here.
      root.reset()
      root.movedAt = Date.now()
      root.phase = "busy"
      root.headline = root.slowly || strings.t("thinking")
    }
  }

  // The change before is not through: it waits for someone to pick a part of the
  // screen, for one. Without this the box would wait along and not say for what.
  Timer {
    id: waitsFor
    interval: 1000
    onTriggered: {
      if (!root.queued || !proc.running || !root.changing) return
      root.headline = strings.t("waits").arg(root.words)
      root.hint = strings.t("waits.hint")
    }
  }

  // While a change waits to be kept. Anything else on screen ends the question,
  // and a line below says how long there is left.
  Timer {
    id: keepTimer
    interval: 250
    repeat: true
    running: root.keepId !== "" || root.backId !== ""
    onTriggered: root.askToKeep()
  }

  // A key was typed. Ask what the text so far would do. This sends an `ask`
  // to the session, which plans and changes nothing. Keys that come in
  // together are one version.
  Timer {
    id: previewTimer
    interval: 0
    onTriggered: {
      const text = input.text.trim()
      if (root.waitingSession || root.phase !== "input") return
      if (!root.opened || root.sessionFailed || !sessionProc.running || text.length < 3 || root.isUndo(text) || root.keeps(text) || root.drops(text)) {
        root.dropRows()
        return
      }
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

  // A plan that opens something has started, and the new window gets the keyboard
  // once the box is gone. Until then the box takes the keys, because many people
  // tap Enter twice, and the second one would land in that window.
  Timer {
    id: goes
    interval: 300
    onTriggered: {
      // Like a box that closed first, it comes back if the change fails.
      root.hidden = root.changing
      root.dismiss()
    }
  }

  // The box is empty already and the plan starts when it goes. Until then it
  // takes the keys, and Escape still calls the plan off.
  Timer {
    id: hold
    property bool unread: false
    interval: 300
    onTriggered: root.applyPlan(hold.unread, true)
  }

  // A session that was told something as the box closed leaves by itself. This
  // is for one that does not.
  Timer {
    id: lastWords
    interval: 500
    onTriggered: sessionProc.running = false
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
      opacity: root.opened && !hold.running ? 1 : 0
      anchors.fill: parent
      color: Commons.Color.menu.scrim
    }

    MouseArea {
      anchors.fill: parent
      onClicked: if (!hold.running) root.dismiss()
    }

    BorderSurface {
      id: card
      opacity: root.opened && !hold.running ? 1 : 0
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
          // Nothing is done while an answer that takes long is on its way, and who
          // types on no longer waits for it.
          readOnly: root.phase === "setup" || root.phase === "busy" && !root.isSlow
          onAccepted: root.submit()
          // Editing the request throws away a plan made for the old text,
          // and an answer still on its way for it.
          onTextEdited: {
            if (input.readOnly) return
            const text = input.text.trim()
            // A space changes nothing about a plan that is there.
            if (text !== "" && root.previewForText === text && !root.waitingSession) return
            root.enterAt = 0
            root.setAside()
            if (root.waitingSession) {
              root.cancelWait()
              // The next request stops the model. This does it when there is none.
              if (sessionProc.running && (text.length < 3 || root.isUndo(text))) sessionProc.write(JSON.stringify({ op: "drop" }) + "\n")
            }
            root.forgetPreview()
            if (root.keepId !== "") {
              root.backId = root.keepId
              root.askToKeep()
            }
            root.reset()
            root.ageRows()
            // The one from before may have left while nothing was typed.
            root.startSession()
            previewTimer.restart()
          }
          Keys.onEscapePressed: root.keepId !== "" ? root.putBack() : root.dismiss()
          // A held key repeats. Only the press itself counts as Enter, so
          // holding it cannot ask, confirm and apply in one go.
          Keys.onPressed: function(event) {
            if (root.secret && !event.isAutoRepeat) {
              root.forgetPreview()
              root.reset()
              // This Enter only puts it away.
              event.accepted = event.key === Qt.Key_Return || event.key === Qt.Key_Enter
              if (event.accepted) return
            }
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

        // The title of a window comes from an app or a web page.
        Text {
          visible: root.about !== ""
          width: parent.width
          textFormat: Text.PlainText
          text: root.about
          color: root.foreground
          opacity: 0.7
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

        // Rows beside a plan have room for three, however many there are, so that
        // nothing below them moves while the user types.
        Column {
          id: rows
          readonly property real rowHeight: rowsLabel.implicitHeight + Style.space(8)
          visible: root.rowsShown > 0
          width: parent.width
          height: root.rowsOf > 0 && root.beside ? rowsLabel.implicitHeight + 3 * (rowHeight + spacing) : implicitHeight
          spacing: Style.space(2)
          opacity: root.rowsOld ? 0.4 : 1

          Text {
            id: rowsLabel
            width: parent.width
            textFormat: Text.PlainText
            text: strings.t(root.rowsOf > 0 ? "found.pick" : "found")
            color: root.foreground
            opacity: 0.7
            font.family: Style.font.family
            font.pixelSize: Style.font.body
            elide: Text.ElideRight
          }

          Repeater {
            model: root.found

            Rectangle {
              id: row
              required property var modelData
              required property int index
              visible: !root.isPlan(row.modelData)
              width: parent.width
              height: rows.rowHeight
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
                maximumLineCount: 1
                elide: Text.ElideRight
              }

              Text {
                id: rowWhere
                anchors.verticalCenter: parent.verticalCenter
                anchors.right: parent.right
                anchors.rightMargin: Style.space(8)
                textFormat: Text.PlainText
                text: root.whereIs(row.modelData)
                color: root.foreground
                opacity: 0.6
                font.family: Style.font.family
                font.pixelSize: Style.font.body
              }

              MouseArea {
                anchors.fill: parent
                enabled: root.canPick(row.modelData)
                onClicked: root.pick(row.index, true)
              }
            }
          }
        }

        Text {
          // With a row chosen, Enter is about that and no more about the plan.
          readonly property bool warns: root.risky && root.chosen < 0
          visible: text !== ""
          width: parent.width
          textFormat: Text.PlainText
          text: root.chosen < 0 ? root.hint : strings.t("hint.pick")
          color: warns ? root.caution : root.foreground
          opacity: warns ? 1 : 0.5
          font.family: Style.font.family
          font.pixelSize: Style.font.body
          wrapMode: Text.Wrap
        }

        Text {
          visible: root.backId !== ""
          width: parent.width
          textFormat: Text.PlainText
          text: strings.t("keep.typing").arg(root.backIn)
          color: root.caution
          font.family: Style.font.family
          font.pixelSize: Style.font.body
          wrapMode: Text.Wrap
        }

        Text {
          visible: root.also !== ""
          width: parent.width
          textFormat: Text.PlainText
          text: root.also
          color: root.caution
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
