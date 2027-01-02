//! Where a setting is in the menu of Omarchy, for "where do I change" and "where is".
//!
//! The words go here to the entry of the menu. Its path is always read from the menu
//! itself, so an entry that moved is named where it is now.

use super::ways::{find_in, way, Way};

/// Words that say nothing about which setting it is.
const IDLE: &str = "setting settings option options preference preferences config configuration menu entry change adjust choose edit configure set pick select \
    switch find see look located hidden hiding live lives go gone page section part under inside omarchy's how kind type much many manage control";

/// The first that fits counts. Of its entries the first that this Omarchy has.
const MENUS: &[Way] = &[
    way(
        "change shortcut, edit shortcut, shortcut setting, shortcut settings, change key bindings, edit key bindings, custom shortcut, customize shortcut, rebind keys, \
         remap keys, change shortcuts",
        "custom customize own keyboard rebind remap",
        "",
        &["setup.keyboard.keybindings", "setup.keybindings"],
    ),
    way(
        "keyboard layout, keyboard layouts, keyboard language, keyboard languages, input language, typing language, layout keyboard, input languages",
        "second more add layout layouts language languages keyboard typing input",
        "",
        &["setup.keyboard.inputs", "setup.typing.keyboard"],
    ),
    way(
        "input method, input methods, japanese input, chinese input, korean input, fcitx",
        "typing type method methods japanese chinese korean add",
        "",
        &["setup.keyboard.input-methods", "setup.typing.input"],
    ),
    way(
        "mouse, touchpad, trackpad, pointer, cursor speed, scroll speed, scrolling speed, natural scrolling, scroll direction, key repeat, repeat rate, repeat delay, \
         keyboard repeat, keyboard speed, caps lock, tap click, sensitivity",
        "speed sensitivity faster slower acceleration scroll scrolling natural direction cursor pointer repeat rate delay repeats tap click clicking mouse touchpad \
         trackpad keyboard caps lock input behavior fingers two finger",
        "",
        &["setup.input"],
    )
    .not("theme icon icons size bigger smaller disable enable off battery"),
    way(
        "keyboard setting, keyboard settings, keyboard options, keyboard preferences, keyboard menu, set up keyboard",
        "up",
        "",
        &["setup.keyboard", "setup.typing"],
    ),
    way(
        "hostname, computer name, name computer, name laptop, name pc, name machine, laptop name, rename computer, rename laptop, pc name, machine name, host name",
        "name rename called network",
        "",
        &["setup.network.hostname"],
    ),
    way(
        "dns, name server, nameserver, name servers",
        "server servers custom provider network own",
        "",
        &["setup.network.dns"],
    ),
    way("wifi qr, qr wifi, share wifi, wifi code", "qr code share password guest guests", "", &["setup.network.qr"]),
    way(
        "fingerprint, fingerprints, finger print, touch id",
        "reader scanner sensor login unlock add register enroll new finger print touch id set up",
        "",
        &["setup.security.fingerprint"],
    ),
    way(
        "fido2, yubikey, security key, hardware key",
        "key security hardware login add register set up",
        "",
        &["setup.security.fido2"],
    ),
    way("ssh agent", "key keys", "", &["setup.security.ssh-agent"]),
    way(
        "ssh, sshd, remote login, remote access",
        "server access login remote enable turn on off disable",
        "",
        &["setup.security.sshd"],
    ),
    way(
        "passwordless sudo, sudo password, sudo without password",
        "without password ask asking stop turn off",
        "",
        &["setup.security.passwordless-sudo"],
    ),
    way(
        "passwordless login, login without password, auto login, automatic login, autologin",
        "without password automatic automatically log in turn on off",
        "",
        &["setup.security.passwordless-login"],
    ),
    way("secure boot", "turn on off enable", "", &["setup.security.secure-boot"]),
    way("security", "privacy", "", &["setup.security"]),
    way(
        "change password, password setting, user password, login password, set password, drive password, encryption password, account password",
        "login user account drive encryption disk sign root new",
        "",
        &["update.password"],
    )
    .not("wifi manager network"),
    way("git", "name email user account identity set up", "", &["setup.git", "setup.config.git"]),
    way("plugin, plugins", "add install remove enable disable shell bar on off turn", "", &["setup.plugin"]),
    way("timezone, time zone, zone time", "time zone region", "", &["setup.region.timezone", "update.timezone"]),
    way(
        "clock format, time format, format clock, format time, date format, format date, 24 hour, 12 hour, 24 hours, 24h, am pm, seconds clock, clock look, clock bar",
        "bar clock time date 24 12 hour hours seconds look format style am pm",
        "",
        &["appearance.top-bar.indicators.clock"],
    ),
    way(
        "set clock, clock wrong, correct time, sync time, sync clock, date time, time date",
        "right correct wrong date clock time sync fix",
        "",
        &["update.time"],
    ),
    way(
        "system language, language, languages, display language, menu language",
        "system display menu region",
        "",
        &["setup.region.language", "setup.language"],
    ),
    way(
        "region, formats, locale, number format, currency format, regional",
        "number currency formats date units",
        "",
        &["setup.region.formats", "setup.region"],
    ),
    way("default agent, ai agent, coding agent", "default ai coding", "", &["setup.default.agent", "setup.default"]),
    way("default browser, browser default", "web", "", &["setup.default.browser"]),
    way("default terminal, terminal default", "", "", &["setup.default.terminal"]),
    way("default editor, editor default", "text code", "", &["setup.default.editor"]),
    way("dictation, voice typing", "default tool app voice typing", "", &["setup.default.dictation"]),
    way("default app, default apps, default", "", "", &["setup.default"]),
    way(
        "update omarchy, update system, system update, system updates, update computer, updates, software update, software updates, update everything",
        "software system updates check install new",
        "",
        &["update.omarchy"],
    )
    .not("theme themes firmware kernel channel"),
    way(
        "update channel, release channel, channel, edge channel, stable channel",
        "stable edge rc dev release update updates",
        "",
        &["update.channel"],
    ),
    way(
        "update firmware, firmware update, firmware updates, firmware",
        "update updates bios",
        "",
        &["update.firmware"],
    ),
    way("update kernel, kernel", "update version", "", &["update.kernel"]),
    way("update themes, extra themes, theme updates", "extra update updates", "", &["update.themes"]),
    way(
        "install theme, add theme, new theme, more theme, more themes",
        "install add more new download extra",
        "",
        &["install.style"],
    ),
    way("theme, color scheme, colors", "color colors scheme look", "", &["appearance.theme"]),
    way("wallpaper, desktop picture", "image picture", "", &["appearance.background"]),
    way("font, fonts", "system", "", &["appearance.font"]).not("size bigger smaller"),
    way(
        "icon theme, icon set, icon pack, icons, icon themes, icon",
        "theme set pack sets packs",
        "",
        &["appearance.icons"],
    ),
    way("dock", "position size background visibility hide show auto side icons", "", &["appearance.dock"]),
    way(
        "battery percentage, battery percent, battery number, indicators, tray icons",
        "bar show hide battery percentage percent number tray icons",
        "",
        &["appearance.top-bar.indicators"],
    ),
    way(
        "bar, top bar, menu bar, taskbar, status bar, panel",
        "top position hide show background transparent side status",
        "",
        &["appearance.top-bar"],
    ),
    way(
        "window corners, rounded corners, corners, round corners, corner radius, window rounding",
        "round rounded radius sharp rounding",
        "",
        &["appearance.windows.corners"],
    ),
    way(
        "window opacity, window transparency, transparency, opacity, transparent window, see through window",
        "transparent see opaque opacity transparency blur",
        "",
        &["appearance.windows.transparency"],
    )
    .not("bar dock terminal"),
    way("window gaps, gaps, space between window, gap", "space gaps gap between size", "", &["appearance.windows"]),
    way("window setting, window settings, window look", "look appearance", "", &["appearance.windows"]),
    way(
        "workspace layout, tiling layout, scrolling layout, window layout, layout window, layout workspace",
        "tiling scrolling floating layout default",
        "",
        &["appearance.workspace-layout"],
    ),
    way(
        "animations, animation, window effects",
        "turn on off effects disable enable",
        "",
        &["appearance.animations-on", "appearance.animations-off", "appearance"],
    ),
    way(
        "boot logo, screensaver text, screensaver logo, screensaver picture, branding, about text",
        "logo text picture image own",
        "",
        &["appearance.branding"],
    ),
    way(
        "stay awake, sleep setting, sleep settings, keep awake, screensaver, night light, nightlight, silence notifications",
        "turn on off awake stay toggle toggles switch",
        "",
        &["trigger.toggle"],
    ),
    way(
        "speed test, speedtest, test internet, test speed, test disk",
        "internet disk network connection wifi drive run",
        "",
        &["trigger.tests"],
    ),
    way(
        "transcode, convert video, convert picture, convert image, compress video",
        "compress smaller file video picture image",
        "",
        &["trigger.transcode"],
    ),
    way(
        "share file, share folder, send file, localsend, share, receive file",
        "send phone folder clipboard computer receive",
        "",
        &["trigger.share"],
    )
    .not("wifi screen"),
    way("qr scan, scan qr, read qr, qr code", "scan read code", "", &["trigger.capture"]),
    way(
        "touchscreen, touch screen, hybrid gpu, graphics switch, laptop screen off, hardware",
        "turn on off gpu dgpu igpu graphics disable enable",
        "",
        &["trigger.hardware"],
    ),
    way(
        "install web app, add web app, web app, web apps, webapp, webapps, new web app",
        "web install add create site website new",
        "",
        &["install.webapp"],
    ),
    way("install game, install games, gaming, steam, games", "install steam play", "", &["install.gaming"]),
    way("install ai, ai tools", "install tools", "", &["install.ai"]),
    way("aur", "install package", "", &["install.aur"]),
    way("install service, dropbox, tailscale", "install service services set up", "", &["install.service"]),
    way("remove theme", "installed", "", &["remove.theme"]),
    way("remove web app, remove webapp", "web", "", &["remove.webapp"]),
    way("remove app, remove apps, remove something", "installed", "", &["remove"]),
    way("install app, app store, install something", "store new software more", "", &["install"]),
    way(
        "snapshot, snapshots, restore point, restore points, roll back, rollback, system restore",
        "restore system go back older old previous earlier version roll",
        "",
        &["system.snapshots"],
    ),
    way(
        "factory reset, reset computer, reset everything, wipe computer, erase everything, reset omarchy",
        "factory wipe erase fresh whole",
        "",
        &["remove.factory-reset", "setup.reset"],
    ),
    way("bios, uefi, firmware screen", "reboot enter get into", "", &["system.firmware"]),
    way(
        "system info, about screen, system information, about page",
        "info information about",
        "",
        &["system.about", "about"],
    ),
    way("hyprland config, hyprland settings, hyprland", "file window manager", "", &["setup.config.hyprland"]),
    way("config files, config file, configs", "file files", "", &["setup.config"]),
    way("compose key, xcompose", "key", "", &["setup.config.xcompose"]),
    way("community, omarchy discord, get help, help", "get help discord support", "", &["learn.community", "learn"]),
    way(
        "omarchy manual, manual, documentation, docs, handbook, user guide, instructions",
        "read user guide",
        "",
        &["learn.omarchy"],
    ),
    way(
        "suspend, sleep, lock, shut down, restart, reboot, log out, power off, hibernate, power menu",
        "button buttons computer power off out down",
        "",
        &["system"],
    )
    .not("settings setting"),
];

/// The entries of the menu for what somebody looks for, the newest Omarchy's first.
pub fn ids(what: &str) -> Option<&'static [&'static str]> {
    find_in(MENUS, IDLE, what).map(|way| way.keys)
}

/// What "where do I change the mouse speed" and "where is the language setting" look
/// for. "Where are my downloads" looks for no setting.
pub fn looked_for(text: &str) -> Option<&str> {
    const STARTS: &[&str] = &[
        "where do i go to ",
        "where can i go to ",
        "where do i ",
        "where can i ",
        "where could i ",
        "where would i ",
        "where should i ",
        "where i can ",
        "where i ",
        "where to ",
        "where is ",
        "where are ",
        "where's ",
        "where in omarchy do i ",
        "where in the menu is ",
        "where in the menu do i ",
        "where did ",
        "where does ",
        "in which menu is ",
        "in which menu do i ",
        "which menu has ",
        "what menu has ",
        "which menu is ",
        "what menu is ",
        "under what menu is ",
        "where abouts is ",
    ];
    let rest = STARTS.iter().find_map(|start| text.strip_prefix(start))?;
    // A thing of its own may be anywhere. Its setting is in the menu.
    const SETS: &str = "setting settings option options preference preferences menu entry change adjust choose edit configure set pick select switch turn enable disable \
        manage control setup update install remove add rename customize rebind remap toggle register enroll format formats reset test scan panel";
    let is_menu = text.contains("which menu") || text.contains("what menu") || text.contains("the menu");
    (is_menu || rest.split(' ').any(|word| SETS.split_whitespace().any(|one| one == word))).then_some(rest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find::around;
    use crate::menu::entries;
    use crate::menu::tests::{with_menu, MENU_4_5, MENU_4_6};

    fn path(question: &str, menu: &str) -> Option<String> {
        let all = entries(&with_menu(menu));
        let found = ids(looked_for(question)?)?.iter().find_map(|id| around(id, &all))?;
        Some(found.1.join(" > "))
    }

    #[test]
    fn a_setting_is_found_in_the_menu_of_both() {
        for (question, new, old) in [
            ("where can i adjust mouse sensitivity", "Setup > Input", "Setup > Input"),
            ("where is the mouse speed setting", "Setup > Input", "Setup > Input"),
            ("where do i change my shortcuts", "Setup > Keyboard > Keybindings", "Setup > Keybindings"),
            (
                "where do i add a second keyboard layout",
                "Setup > Keyboard > Keyboard Inputs",
                "Setup > Typing > Keyboard Layouts",
            ),
            ("where are the language settings", "Setup > Region > Language", "Setup > Language"),
            ("where do i set the time zone", "Setup > Region > Timezone", "Update > Timezone"),
            ("where do i change my password", "Update > Password", "Update > Password"),
            (
                "where do i switch the clock to 24 hours",
                "Appearance > Menu Bar > Bar Indicators > Clock",
                "Appearance > Menu Bar > Bar Indicators > Clock",
            ),
            ("where do i change the update channel", "Update > Channel", "Update > Channel"),
            ("where is the factory reset option", "Remove > Factory Reset", "Setup > Reset Computer"),
            ("where do i set the dns", "Setup > Network > DNS", "Setup > Network > DNS"),
        ] {
            assert_eq!(path(question, MENU_4_6).as_deref(), Some(new), "{question}");
            assert_eq!(path(question, MENU_4_5).as_deref(), Some(old), "{question}");
        }
    }

    #[test]
    fn every_entry_is_in_a_menu_of_omarchy() {
        let (new, old) = (entries(&with_menu(MENU_4_6)), entries(&with_menu(MENU_4_5)));
        for id in MENUS.iter().flat_map(|way| way.keys) {
            assert!(around(id, &new).is_some() || around(id, &old).is_some(), "{id}");
        }
    }

    #[test]
    fn what_is_no_setting_is_not_in_the_menu() {
        for question in [
            "where are my downloads",
            "where is my mouse",
            "where do i buy a new mouse",
            "where can i change my ticket",
            "where do i set up my tent",
            "where is the theme park",
            "where do i change the font size of firefox",
            "where do i change my wifi password",
        ] {
            assert_eq!(path(question, MENU_4_6), None, "{question}");
        }
    }
}
