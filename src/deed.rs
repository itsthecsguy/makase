//! What Makase does itself, where Omarchy has no command for it.
//!
//! A deed is a card with `How::Do`. Eight modules carry them out, and this one
//! only passes the calls on by the card's owner. Each module has the same six
//! functions. `plan` and `tell` only read how things are, and a session calls
//! nothing else. `way_back` reads what `back` will need, right before `run`
//! makes the change.

use crate::cards::{self, Card, Effect, Enter, How, Owner};
use crate::hypr::WindowId;
use crate::journal::Back;
use crate::system::{Paths, System};
use crate::{apps, facts, media, outside, screen, spaces, timers, window};

/// How a deed reads before it runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Planned {
    /// What each value of `with` is called here, such as `Firefox`. As long as `with`.
    pub says: Vec<String>,
    /// The command or the Lua line, as the user may read it.
    pub detail: String,
    /// The window it is about, such as `Firefox: Inbox`.
    pub about: Option<String>,
    pub on: Option<WindowId>,
    /// There is nothing to run, and this sentence says why: it is that way now,
    /// or what it is about is not there. It is an answer. An `Err` is for what
    /// went wrong.
    pub already: Option<String>,
    /// Here it is worse than the card says. Never milder.
    pub effect: Option<Effect>,
    /// The Enter it gets at best here. The one of the card counts too.
    pub at_most: Option<Enter>,
    /// What the plan and what came of it are called, where the card's own words do
    /// not say what it is for.
    pub named: Option<(String, String)>,
}

/// What came of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Done {
    pub note: Option<String>,
    /// A window or an app opened.
    pub opened: bool,
    /// Known only after it ran. Replaces the one from `way_back`.
    pub back: Option<Back>,
    /// It goes back by itself after so many seconds, unless `makase keep` runs.
    pub keep: Option<u32>,
}

/// The answer to a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    pub text: String,
    /// It is shown and kept nowhere.
    pub secret: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Deed<'a> {
    pub card: &'static Card,
    /// `Value::id` of each slot. They may come from a saved plan, so `plan` and
    /// `run` check them again.
    pub with: &'a [String],
    pub on: Option<&'a WindowId>,
}

impl<'a> Deed<'a> {
    /// The deed that an `Action::Do` names. A saved plan may name anything.
    pub fn of(card: &str, with: &'a [String], on: Option<&'a WindowId>) -> Result<Deed<'a>, String> {
        let card = cards::find(card).filter(|card| matches!(card.how, How::Do(_)));
        let card = card.ok_or("that is not something this Makase does")?;
        if with.len() != card.slots.len() {
            return Err(format!("`{}` takes {} values and got {}", card.id, card.slots.len(), with.len()));
        }
        Ok(Deed { card, with, on })
    }

    /// The module that carries it out, or answers it.
    pub fn owner(&self) -> Option<Owner> {
        match self.card.how {
            How::Do(owner) | How::Tell(owner) => Some(owner),
            How::Cmd(_) | How::Set(..) | How::Switch(..) | How::Look(_) => None,
        }
    }
}

/// Calls the function of this name in the owner's module.
macro_rules! pass_on {
    ($owner:expr, $name:ident($($given:expr),*)) => {
        match $owner {
            Owner::Window => window::$name($($given),*),
            Owner::Media => media::$name($($given),*),
            Owner::Apps => apps::$name($($given),*),
            Owner::Outside => outside::$name($($given),*),
            Owner::Screen => screen::$name($($given),*),
            Owner::Timer => timers::$name($($given),*),
            Owner::Fact => facts::$name($($given),*),
            Owner::Space => spaces::$name($($given),*),
            #[cfg(test)]
            Owner::Test => test::$name($($given),*),
        }
    };
}

fn owner_of(deed: &Deed) -> Result<Owner, String> {
    deed.owner().ok_or(format!("`{}` is a command and no deed", deed.card.id))
}

pub fn plan(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Planned, String> {
    let planned = pass_on!(owner_of(deed)?, plan(deed, sys, paths))?;
    if planned.says.len() != deed.with.len() {
        return Err(format!("`{}` has no name for one of its values", deed.card.id));
    }
    Ok(planned)
}

/// Reads how it is now. Called right before `run`. `Back::None` if there is no way back.
pub fn way_back(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Back, String> {
    pass_on!(owner_of(deed)?, way_back(deed, sys, paths))
}

pub fn run(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    pass_on!(owner_of(deed)?, run(deed, sys, paths))
}

/// Takes a deed back. `what` and `was` are what the owner put in its `Back::Deed`.
pub fn back(owner: Owner, what: &str, on: Option<&WindowId>, was: &serde_json::Value, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    pass_on!(owner, back(what, on, was, sys, paths))
}

/// Whether the owner can take back what it calls `what`. One from a newer
/// Makase may have a name that is not known here.
pub fn knows(owner: Owner, what: &str) -> bool {
    pass_on!(owner, knows(what))
}

pub fn tell(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Told, String> {
    pass_on!(owner_of(deed)?, tell(deed, sys, paths))
}

/// An owner for the tests of everything around the deeds. It talks to a program
/// named `test`, which only a `FakeSystem` has.
///
/// `test state` says how things are. When it says `flipped`, `test.flip` is done
/// already. `test flip`, `test stick`, `test lose` and `test turn` are the changes, and
/// `test back <state>` takes a flip back. A reply to `hypr j/activewindow` makes
/// the deed one about that window.
#[cfg(test)]
pub mod test {
    use super::*;
    use crate::cards::{Leaves, Slot, Way};
    use crate::hypr;
    use crate::system::words;
    use serde_json::{json, Value};

    const fn card(id: &'static str, title: &'static str, done: &'static str, effect: Effect) -> Card {
        Card {
            id,
            title,
            done,
            how: How::Do(Owner::Test),
            effect,
            at_most: Enter::Now,
            leaves: Leaves::Stays,
            way: Way::On,
            things: &[],
            slots: &[],
        }
    }

    pub const CARDS: &[Card] = &[
        card("test.flip", "Flip the test switch", "Flipped the test switch.", Effect::Back),
        // `way_back` finds none for this one.
        card("test.stuck", "Stick the test switch", "The test switch is stuck.", Effect::Back),
        card("test.lose", "Lose the test switch", "The test switch is lost.", Effect::Loses),
        // It goes back by itself when nobody keeps it.
        Card {
            slots: &[("side", Slot::Side)],
            ..card("test.turn", "Turn the test switch to the {side}", "Turned the test switch.", Effect::Free)
        },
        // Its answer is a secret.
        Card {
            how: How::Tell(Owner::Test),
            ..card("test.secret", "What the test word is", "", Effect::Free)
        },
    ];

    pub const PHRASES: &str = "\
test.flip\tsay\tflip (the|my) test switch
test.flip\tsay\t[flick|toss] <switch>
test.flip\tmay\tflip it for the test
test.stuck\tsay\tstick <switch>
test.stuck\tsay\tjam <switch>
test.lose\tsay\tlose <switch>
test.lose\tsay\tmisplace <switch>
test.turn\tsay\tturn <switch> to the {side}
test.turn\tsay\tspin <switch> to the {side}
test.turn\task\tturn <switch>
test.secret\tsay\twhat is the test word
test.secret\tsay\t[tell me|see] the test word
switch\tlist\t[the|my|this] test switch
";

    fn test(args: &[&str], sys: &dyn System) -> Result<String, String> {
        match sys.run("test", &words(args)) {
            Ok(out) if out.ok => Ok(out.stdout.trim().to_string()),
            Ok(out) => Err(out.stderr),
            Err(why) => Err(why.to_string()),
        }
    }

    fn verb(deed: &Deed) -> &'static str {
        match deed.card.id {
            "test.flip" => "flip",
            "test.stuck" => "stick",
            "test.turn" => "turn",
            _ => "lose",
        }
    }

    pub fn plan(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Planned, String> {
        let window = hypr::active(sys).ok().flatten();
        let flipped = deed.card.id == "test.flip" && test(&["state"], sys)? == "flipped";
        Ok(Planned {
            says: deed.with.to_vec(),
            detail: format!("test {}", verb(deed)),
            about: window.as_ref().map(hypr::Window::shown),
            on: window.map(|window| window.id),
            already: flipped.then(|| "The test switch is flipped already.".into()),
            effect: None,
            at_most: None,
            named: None,
        })
    }

    pub fn way_back(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Back, String> {
        if deed.card.id != "test.flip" {
            return Ok(Back::None);
        }
        Ok(Back::Deed {
            owner: Owner::Test.name().into(),
            what: "flip".into(),
            on: deed.on.cloned(),
            was: json!({ "state": test(&["state"], sys)? }),
        })
    }

    pub fn run(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Done, String> {
        test(&[verb(deed)], sys)?;
        Ok(Done {
            keep: (deed.card.id == "test.turn").then_some(15),
            ..Done::default()
        })
    }

    pub fn knows(what: &str) -> bool {
        what == "flip"
    }

    pub fn back(what: &str, _on: Option<&WindowId>, was: &Value, sys: &dyn System, _paths: &Paths) -> Result<(), String> {
        match (what, was["state"].as_str()) {
            ("flip", Some(state)) => test(&["back", state], sys).map(|_| ()),
            _ => Err("that is not something a test switch can do".into()),
        }
    }

    pub fn tell(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Told, String> {
        Ok(Told {
            text: test(&["state"], sys)?,
            secret: deed.card.id == "test.secret",
        })
    }

    #[test]
    fn a_deed_runs_and_goes_back() {
        let (sys, paths) = (crate::system::fake::FakeSystem::default(), crate::system::fake::temp_paths());
        sys.reply("test state", "flat\n");
        let deed = Deed::of("test.flip", &[], None).unwrap();
        assert_eq!(super::plan(&deed, &sys, &paths).unwrap().detail, "test flip");
        let way = super::way_back(&deed, &sys, &paths).unwrap();
        assert_eq!(super::run(&deed, &sys, &paths).unwrap(), Done::default());
        let Back::Deed { owner, what, on, was } = way else { panic!("{way:?}") };
        super::back(Owner::named(&owner).unwrap(), &what, on.as_ref(), &was, &sys, &paths).unwrap();
        assert!(sys.ran("test flip") && sys.ran("test back flat"));
        assert!(super::back(Owner::Test, "fly", None, &was, &sys, &paths).is_err());

        let stuck = Deed::of("test.stuck", &[], None).unwrap();
        assert_eq!(super::way_back(&stuck, &sys, &paths).unwrap(), Back::None);
        assert!(Deed::of("test.nothing", &[], None).is_err());
        assert!(Deed::of("test.flip", &words(&["one"]), None).is_err(), "it has no slots");
        sys.fail("test flip", "no");
        assert_eq!(super::run(&deed, &sys, &paths).unwrap_err(), "no");
    }
}
