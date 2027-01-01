//! Hyprland's windows, workspaces and screens, asked on its socket.
//!
//! A call that changes something answers `ok` even when it did nothing, such as
//! for a window that is gone. So whoever makes a change reads how things are
//! after it, and `wait` is for that.

use crate::system::System;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::{Duration, Instant};

/// A window, told from one that got the same address after it closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowId {
    /// `0x55d0c1a2b3c0`.
    pub address: String,
    pub pid: u32,
    pub class: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub id: WindowId,
    /// The app or a web page wrote this. It is only ever shown.
    pub title: String,
    /// Below 0 for a hidden one, such as the one for minimized windows.
    pub workspace: i64,
    pub workspace_name: String,
    /// The `id` of its `Monitor`.
    pub monitor: i64,
    pub floating: bool,
    pub pinned: bool,
    /// 0 for no, 1 for one that fills the screen beside the bar, 2 for full screen.
    pub full: u8,
    pub at: [i64; 2],
    pub size: [i64; 2],
    /// Omarchy notes here where a minimized window came from.
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    pub id: i64,
    pub name: String,
    pub focused: bool,
    /// The id of the workspace it shows.
    pub workspace: i64,
    /// False while the screen is dark.
    pub on: bool,
    pub size: [i64; 2],
    pub rate: f64,
    pub scale: f64,
    /// Quarter turns, and 4 more for a mirrored picture.
    pub turn: u8,
    /// `1920x1080@60.00Hz`.
    pub modes: Vec<String>,
}

/// The longest title that is shown, in letters.
const TITLE: usize = 80;

impl Window {
    /// The window as a plan shows it, such as `firefox: Inbox`. The title may
    /// hold anything, so it is cut, and letters that nobody sees are left out.
    pub fn shown(&self) -> String {
        // The second list turns the direction of the text around, or hides in it.
        let seen = |c: &char| !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
        let clean = |text: &str| text.chars().filter(seen).take(TITLE).collect::<String>();
        format!("{}: {}", clean(&self.id.class), clean(&self.title))
    }
}

fn read(request: &str, sys: &dyn System) -> Result<Value, String> {
    let said = sys.hypr(request).map_err(|why| format!("Hyprland did not answer: {why}"))?;
    serde_json::from_str(&said).map_err(|_| format!("Hyprland did not answer `{request}` as expected"))
}

fn text(from: &Value) -> String {
    from.as_str().unwrap_or_default().to_string()
}

fn texts(from: &Value) -> Vec<String> {
    from.as_array().into_iter().flatten().map(text).collect()
}

fn small<T: TryFrom<i64> + Default>(from: &Value) -> T {
    from.as_i64().and_then(|n| n.try_into().ok()).unwrap_or_default()
}

fn pair(from: &Value) -> [i64; 2] {
    [0, 1].map(|at| from[at].as_i64().unwrap_or_default())
}

/// `None` for an entry without an address, which is how no window reads.
fn window(from: &Value) -> Option<Window> {
    Some(Window {
        id: WindowId {
            address: from["address"].as_str()?.to_string(),
            pid: small(&from["pid"]),
            class: text(&from["class"]),
        },
        title: text(&from["title"]),
        workspace: small(&from["workspace"]["id"]),
        workspace_name: text(&from["workspace"]["name"]),
        monitor: small(&from["monitor"]),
        floating: from["floating"] == true,
        pinned: from["pinned"] == true,
        full: small(&from["fullscreen"]),
        at: pair(&from["at"]),
        size: pair(&from["size"]),
        tags: texts(&from["tags"]),
    })
}

/// The window the user is in. It is the same one while the box is open.
pub fn active(sys: &dyn System) -> Result<Option<Window>, String> {
    Ok(window(&read("j/activewindow", sys)?))
}

/// Every window, the one used last first.
pub fn windows(sys: &dyn System) -> Result<Vec<Window>, String> {
    let all = read("j/clients", sys)?;
    let all = all.as_array().ok_or("Hyprland gave no list of windows")?;
    let mut all: Vec<&Value> = all.iter().filter(|window| window["mapped"] != false).collect();
    // One that never had the keyboard has -1 and comes last.
    all.sort_by_key(|window| window["focusHistoryID"].as_u64().unwrap_or(u64::MAX));
    Ok(all.into_iter().filter_map(window).collect())
}

pub fn monitors(sys: &dyn System) -> Result<Vec<Monitor>, String> {
    let all = read("j/monitors", sys)?;
    let all = all.as_array().ok_or("Hyprland gave no list of screens")?;
    let monitor = |from: &Value| Monitor {
        id: small(&from["id"]),
        name: text(&from["name"]),
        focused: from["focused"] == true,
        workspace: small(&from["activeWorkspace"]["id"]),
        on: from["dpmsStatus"] != false && from["disabled"] != true,
        size: [small(&from["width"]), small(&from["height"])],
        rate: from["refreshRate"].as_f64().unwrap_or_default(),
        scale: from["scale"].as_f64().unwrap_or(1.0),
        turn: small(&from["transform"]),
        modes: texts(&from["availableModes"]),
    };
    Ok(all.iter().map(monitor).collect())
}

/// The id of the workspace the user is on.
pub fn workspace(sys: &dyn System) -> Result<i64, String> {
    read("j/activeworkspace", sys)?["id"].as_i64().ok_or("Hyprland did not say which workspace this is".into())
}

/// Finds a window again. Only one with the same address, process and class is
/// the same window.
pub fn again(id: &WindowId, sys: &dyn System) -> Result<Option<Window>, String> {
    Ok(windows(sys)?.into_iter().find(|window| window.id == *id))
}

/// Has Hyprland do one line of Lua. An answer other than `ok` is an error, and
/// `ok` proves nothing.
pub fn tell(lua: &str, sys: &dyn System) -> Result<(), String> {
    let said = sys.hypr(&format!("dispatch {lua}")).map_err(|why| format!("Hyprland did not answer: {why}"))?;
    match said.trim() {
        "ok" => Ok(()),
        "" => Err("Hyprland did not answer".into()),
        why => Err(format!("Hyprland said: {}", why.chars().filter(|c| !c.is_control()).take(200).collect::<String>())),
    }
}

/// How often and how long `wait` looks.
const LOOK: Duration = Duration::from_millis(10);
const LONG: Duration = Duration::from_millis(500);

/// Reads until `done` holds. False if it never does.
pub fn wait<T>(read: impl Fn() -> Result<T, String>, done: impl Fn(&T) -> bool) -> Result<bool, String> {
    let end = Instant::now() + LONG;
    loop {
        if done(&read()?) {
            return Ok(true);
        }
        if Instant::now() >= end {
            return Ok(false);
        }
        std::thread::sleep(LOOK);
    }
}

/// How a line of Lua names a window: `address:0x55d0c1a2b3c0`. The address may
/// come from a saved plan, so it is checked before it goes into one.
pub fn at(id: &WindowId) -> Result<String, String> {
    let digits = id.address.strip_prefix("0x").unwrap_or_default();
    if (1..=16).contains(&digits.len()) && digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Ok(format!("address:{}", id.address))
    } else {
        Err("that is not the address of a window".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::FakeSystem;
    use std::cell::Cell;

    /// As Hyprland 0.57 writes one, without the fields nobody reads here.
    const FIREFOX: &str = r#"{"address":"0x55d0","mapped":true,"hidden":false,"at":[12,38],"size":[621,750],"workspace":{"id":2,"name":"2"},
        "floating":false,"monitor":0,"class":"firefox","title":"Inbox","pid":4120,"pinned":false,"fullscreen":1,"tags":["omarchy-titlebar*"],"focusHistoryID":1}"#;
    const FOOT: &str = r#"{"address":"0x55e0","mapped":true,"at":[1,2],"size":[3,4],"workspace":{"id":-97,"name":"special:minimized"},
        "floating":true,"monitor":1,"class":"foot","title":"~","pid":77,"pinned":true,"fullscreen":0,"tags":[],"focusHistoryID":0}"#;

    #[test]
    fn the_window_in_use_is_read() {
        let sys = FakeSystem::default();
        sys.reply("hypr j/activewindow", FIREFOX);
        let window = active(&sys).unwrap().unwrap();
        assert_eq!((window.id.class.as_str(), window.id.pid, window.title.as_str()), ("firefox", 4120, "Inbox"));
        assert_eq!((window.workspace, window.full, window.at, window.size), (2, 1, [12, 38], [621, 750]));
        assert_eq!(window.tags, ["omarchy-titlebar*"]);
        assert_eq!(window.shown(), "firefox: Inbox");
        let title = format!("a\n\u{202e}b\u{1b}{}", "c".repeat(100));
        let odd = Window { title, ..window };
        assert_eq!(odd.shown(), format!("firefox: ab{}", "c".repeat(78)));
        // An empty workspace.
        sys.reply("hypr j/activewindow", "{}");
        assert_eq!(active(&sys), Ok(None));
        sys.reply("hypr j/activewindow", "Invalid");
        assert!(active(&sys).is_err());
        sys.fail("hypr j/activewindow", "");
        assert!(active(&sys).is_err());
    }

    #[test]
    fn windows_come_in_the_order_they_were_used() {
        let sys = FakeSystem::default();
        let starting = FOOT.replace("\"mapped\":true", "\"mapped\":false");
        let never = FOOT.replace("0x55e0", "0x1").replace("\"focusHistoryID\":0", "\"focusHistoryID\":-1");
        sys.reply("hypr j/clients", &format!("[{never},{FIREFOX},{starting},{FOOT}]"));
        let all = windows(&sys).unwrap();
        assert_eq!(all.iter().map(|window| window.id.address.as_str()).collect::<Vec<_>>(), ["0x55e0", "0x55d0", "0x1"]);
        assert_eq!((all[0].workspace, all[0].workspace_name.as_str(), all[0].pinned), (-97, "special:minimized", true));

        let id = all[1].id.clone();
        assert_eq!(again(&id, &sys).unwrap(), Some(all[1].clone()));
        // The address went to another window since.
        for other in [WindowId { pid: 1, ..id.clone() }, WindowId { class: "foot".into(), ..id }] {
            assert_eq!(again(&other, &sys), Ok(None));
        }
    }

    #[test]
    fn screens_and_the_workspace_are_read() {
        let sys = FakeSystem::default();
        sys.reply(
            "hypr j/monitors",
            r#"[{"id":0,"name":"eDP-1","width":1920,"height":1080,"refreshRate":60.02,"activeWorkspace":{"id":3,"name":"3"},"scale":1.25,
                "transform":1,"focused":true,"dpmsStatus":false,"disabled":false,"availableModes":["1920x1080@60.02Hz"]}]"#,
        );
        sys.reply("hypr j/activeworkspace", r#"{"id":3,"name":"3"}"#);
        let all = monitors(&sys).unwrap();
        let [screen] = all.as_slice() else { panic!("{all:?}") };
        assert_eq!((screen.name.as_str(), screen.focused, screen.workspace, screen.on), ("eDP-1", true, 3, false));
        assert_eq!((screen.size, screen.rate, screen.scale, screen.turn), ([1920, 1080], 60.02, 1.25, 1));
        assert_eq!(screen.modes, ["1920x1080@60.02Hz"]);
        assert_eq!(workspace(&sys), Ok(3));
    }

    #[test]
    fn an_answer_other_than_ok_is_an_error() {
        let sys = FakeSystem::default();
        assert_eq!(tell("hl.dsp.window.close({})", &sys), Ok(()));
        assert!(sys.ran("hypr dispatch hl.dsp.window.close({})"));
        sys.reply("hypr dispatch hl.dsp.window.pin({})", "warning: =[C]:-1: Window does not qualify to be pinned\n");
        assert!(tell("hl.dsp.window.pin({})", &sys).unwrap_err().contains("does not qualify"));
    }

    #[test]
    fn a_change_is_waited_for_and_given_up() {
        let looks = Cell::new(0);
        let read = || {
            looks.set(looks.get() + 1);
            Ok(looks.get())
        };
        assert_eq!(wait(read, |looks| *looks == 3), Ok(true));
        assert_eq!(wait(read, |_| false), Ok(false));
        assert_eq!(wait(|| Err::<(), _>("gone".to_string()), |_| false), Err("gone".into()));
    }

    #[test]
    fn only_an_address_goes_into_a_line_of_lua() {
        let id = |address: &str| WindowId {
            address: address.into(),
            pid: 1,
            class: "foot".into(),
        };
        assert_eq!(at(&id("0x55d0C1a2")).unwrap(), "address:0x55d0C1a2");
        for bad in ["", "0x", "55d0", "0x55d0\"})", "0x12345678901234567", "0xg"] {
            assert!(at(&id(bad)).is_err(), "{bad}");
        }
    }
}
