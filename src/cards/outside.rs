//! Cards for the music player, the network, the screen's light and dictation.
//! Their phrases are in `src/data/phrases/outside.tsv`.

use super::today::{card, cuts, free, opens, reads, with};
use super::*;

const MEDIA: How = How::Do(Owner::Media);
const OUTSIDE: How = How::Do(Owner::Outside);
const SECONDS: &[(&str, Slot)] = &[("n", Slot::Number { min: 1, max: 600 })];

/// One line for each card, to read it as the table it is.
#[rustfmt::skip]
pub const CARDS: &[Card] = &[
    card("media.pause", "Pause the music", "Paused the music.", MEDIA, Way::Off, &["music", "song"]),
    card("media.play", "Play the music", "The music plays.", MEDIA, Way::On, &["music", "song"]),
    Card { at_most: Enter::Now, ..free("media.next", "Next song", "Went to the next song.", MEDIA, Way::Next, &["music", "song"]) },
    Card { at_most: Enter::Now, ..free("media.prev", "Song before this one", "Went back a song.", MEDIA, Way::Back, &["music", "song"]) },
    with(SECONDS, card("media.ahead", "Skip ahead {n} seconds", "Skipped ahead {n} seconds.", MEDIA, Way::Next, &["music", "song"])),
    with(SECONDS, card("media.back", "Go back {n} seconds", "Went back {n} seconds.", MEDIA, Way::Back, &["music", "song"])),
    card("media.start", "Start from the beginning", "Started from the beginning.", MEDIA, Way::Back, &["music", "song"]),
    Card { at_most: Enter::Now, ..free("media.what", "What is playing", "", How::Tell(Owner::Media), Way::Show, &["music", "song"]) },
    with(&[("n", Slot::Percent { min: 0, max: 100 })], card("mic.set", "Set the microphone to {n}%", "The microphone is at {n}%.", OUTSIDE, Way::Set, &["microphone"])),
    Card { at_most: Enter::Now, ..free("ask.mic_level", "How loud the microphone is", "", How::Tell(Owner::Outside), Way::Show, &["microphone"]) },
    cuts("net.wifi_off", "Turn Wi-Fi off", "Wi-Fi is off.", OUTSIDE, Way::Off, &["wifi"]),
    card("net.wifi_on", "Turn Wi-Fi on", "Wi-Fi is on.", OUTSIDE, Way::On, &["wifi"]),
    cuts("net.vpn_off", "Disconnect the VPN", "Disconnected the VPN.", OUTSIDE, Way::Off, &["vpn"]),
    Card { at_most: Enter::Read, ..opens("screen.off", "Turn the screen off", "Turned the screen off.", OUTSIDE, Way::Off, &["screen"]) },
    reads("charge.limit", "Limit charging to protect the battery", "Charging is limited.", OUTSIDE, Way::On, &["battery"]),
    // A limit the user names. The hardware has its own, and the plan says so.
    with(&[("n", Slot::Percent { min: 1, max: 100 })], reads("charge.limit_to", "Limit charging to protect the battery", "Charging is limited.", OUTSIDE, Way::Set, &["battery"])),
    reads("charge.full", "Charge the battery to the top", "The battery charges to the top.", OUTSIDE, Way::Off, &["battery"]),
    Card { at_most: Enter::Read, ..opens("dictation", "Start dictation", "Started dictation.", OUTSIDE, Way::On, &["dictation"]) },
];

#[cfg(test)]
mod tests {
    use crate::cards::tests::Kit;
    use crate::cards::Read;
    use crate::reader::read;

    /// The card a request reaches, with its values: `media.back 30`.
    fn card(request: &str) -> String {
        match read(request, &Kit::new().here()) {
            Read::One(reading) => {
                let values = reading.values.iter().map(|value| value.id.as_str());
                let id = reading.card.map_or("list", |card| card.id);
                std::iter::once(id).chain(values).collect::<Vec<_>>().join(" ")
            }
            Read::Which(_) => "which".into(),
            _ => "none".into(),
        }
    }

    fn all_are(wanted: &[(&str, &str)]) {
        let wrong: Vec<String> = wanted
            .iter()
            .filter_map(|(request, want)| {
                let got = card(request);
                (got != *want).then(|| format!("{request}: {got}, not {want}"))
            })
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn music_is_asked_for_in_many_ways() {
        all_are(&[
            ("hold the music a sec", "media.pause"),
            ("I don't want music anymore", "media.pause"),
            ("pause whats playing", "media.pause"),
            ("carry on playing", "media.play"),
            ("music back on", "media.play"),
            ("play the music again please", "media.play"),
            ("skip ahead to the next song", "media.next"),
            ("can we hear a different song", "media.next"),
            ("i don't like this one, next", "media.next"),
            ("play the song before this one", "media.prev"),
            ("I want the previous track back", "media.prev"),
            ("rewind 3 minutes", "media.back 180"),
            ("skip the next 30 seconds", "media.ahead 30"),
            ("replay the last 20 seconds", "media.back 20"),
            ("What album is this from?", "media.what"),
            ("i like this song what is it", "media.what"),
            ("show me the current song", "media.what"),
        ]);
    }

    #[test]
    fn a_song_starts_again_and_the_one_before_is_another() {
        all_are(&[
            ("play this song from the start", "media.start"),
            ("start the song from the beginning again", "media.start"),
            ("go to the beginning of the song", "media.start"),
            ("play it again", "media.start"),
            ("restart the movie", "media.start"),
            ("play the last song again", "media.prev"),
            ("play that last one again", "media.prev"),
            // These are about no song.
            ("start over", "none"),
            ("go to the start of the line", "none"),
            ("restart", "none"),
        ]);
    }

    #[test]
    fn sound_and_the_microphone_are_asked_for_in_many_ways() {
        all_are(&[
            ("turn up the headphones", "sound.up"),
            ("quiet the music down a bit", "sound.down"),
            ("raise the sound a little", "sound.up"),
            ("i want sound again", "sound.unmute"),
            ("volume down to 10", "sound.set 10"),
            ("mute myself in the call", "mic.mute"),
            ("nobody can hear me in the meeting", "mic.unmute"),
            ("make sure nobody can hear me", "mic.mute"),
            ("play the sound through the speakers instead", "panel.sound"),
            ("which speaker is it using", "ask.output"),
            // By that much, and not to it.
            ("volume down 10", "sound.less 10"),
            ("volume up 20", "sound.more 20"),
            ("turn the volume up by half", "none"),
            ("volume at about half", "sound.set 50"),
            // It asks how things are.
            ("can they hear me", "none"),
            ("they can hear me", "none"),
        ]);
    }

    #[test]
    fn what_makase_cannot_do_with_music_reaches_no_card() {
        for request in [
            "pause the music when the song ends",
            "don't pause the music",
            "don't skip this song",
            "never play this song again",
            "mute Discord",
            "turn the music down when someone calls",
            "play the music at 8",
            "play some jazz",
            "loop this song",
            "shuffle my playlist",
            "like this song",
            "skip to the last song of the album",
            "set the spotify volume to 30",
            "turn off the microphone and the camera",
            "how long is this song",
            "turn the bass up",
            "play the song i liked yesterday",
        ] {
            assert_eq!(card(request), "none", "{request}");
        }
    }

    #[test]
    fn words_near_sound_and_music_are_not_taken_for_them() {
        for request in [
            // A video is a window too, and a screen can show it.
            "move the video up",
            "put the game down",
            "move the video to the monitor",
            "put everything on the dock",
            // A time, and no level.
            "turn the sound down at 10",
            "music at 8",
            "go on for a minute",
            // How things are, and what may be a theme.
            "wifi down",
            "vpn down",
            "i liked the last one better",
            "start from scratch",
            "what's that number again",
            "don't go over 50",
            "make the screen dark",
            "what is this",
            "i don't want anyone to hear this",
            // The order is taken back.
            "next song, i meant the previous one",
            "pause the music, i changed my mind",
        ] {
            assert_eq!(card(request), "none", "{request}");
        }
        all_are(&[
            ("turn the volume up, i mean down", "sound.down"),
            ("turn the video down", "sound.down"),
            ("make the game louder", "sound.up"),
            ("volume at 30", "sound.set 30"),
            ("turn the music up to 60", "sound.set 60"),
            ("go back to the start", "media.start"),
            ("who sings this one", "media.what"),
            ("pause the music player", "media.pause"),
            ("turn the radio music off", "media.pause"),
            ("can they still hear me? kill the mic", "mic.mute"),
            ("shut everything up", "sound.mute"),
            ("sound", "panel.sound"),
        ]);
    }

    #[test]
    fn which_window_it_is_is_no_reason() {
        for request in ["close the window which is on the left", "hide the window that is on the right", "close whatever is open"] {
            assert_eq!(card(request), "none", "{request}");
        }
        all_are(&[
            ("kill the app that is frozen", "window.kill"),
            ("close this window it is annoying", "window.close"),
            ("turn it down everything is so loud", "sound.down"),
        ]);
    }

    #[test]
    fn a_reason_beside_an_order_is_no_order() {
        all_are(&[
            ("pause the song someones at the door", "media.pause"),
            ("pause the music dad is asleep", "media.pause"),
            ("stop the music so i can think", "media.pause"),
            ("class started, sound off", "sound.mute"),
            ("next song please, my kid hates this one", "media.next"),
            ("skip this one, too slow", "media.next"),
            ("rewind 30 seconds i got distracted", "media.back 30"),
            ("unmute me i need to say something", "mic.unmute"),
            ("turn the volume up, i want to hear the lyrics", "sound.up"),
            ("turn on the mic, i want to talk", "mic.unmute"),
            ("louder please, i love this song", "sound.up"),
            // More than a reason.
            ("turn on dark mode and email it to tom", "none"),
            ("pause the music, the lights too", "none"),
            ("mute the sound, email bob", "none"),
            ("pause the music, i will be back at 8", "none"),
        ]);
    }
}
