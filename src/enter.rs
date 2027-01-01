//! Which Enter a plan takes, and what the box does around it.

use crate::action::Action;
use crate::cards::{self, Card, Effect, Enter, Evidence, Leaves};
use crate::plan::Plan;
use crate::policy::{self, Tier};
use crate::settings;

/// What an action costs when it was not meant.
pub fn effect(action: &Action) -> Effect {
    let tier = match action {
        Action::Do { card, .. } => return cards::find(card).map_or(Effect::Loses, |card| card.effect),
        Action::Cmd { argv } => policy::find(argv).map_or(Tier::Confirm, |rule| policy::tier(rule, argv)),
        Action::Set { key, .. } => settings::find(key).map_or(Tier::Confirm, |setting| setting.tier),
        _ => Tier::Confirm,
    };
    match tier {
        Tier::Apply => Effect::Back,
        Tier::Confirm => Effect::Loses,
    }
}

pub fn leaves(action: &Action) -> Leaves {
    match action {
        Action::Do { card, .. } => cards::find(card).map_or(Leaves::Stays, |card| card.leaves),
        Action::Cmd { argv } if policy::needs_the_screen(argv) => Leaves::First,
        _ => Leaves::Stays,
    }
}

/// `changed` is true for a plan that takes the place of one the user has read.
pub fn of(plan: &Plan, _evidence: Evidence, _card: Option<&Card>, _changed: bool) -> Enter {
    match plan.tier {
        Tier::Apply => Enter::Read,
        Tier::Confirm => Enter::Twice,
    }
}

/// For a row the user picked.
pub fn picked(plan: &Plan, card: Option<&Card>) -> Enter {
    of(plan, Evidence::Whole, card, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deed_has_the_effect_of_its_card() {
        for card in cards::all().filter(|card| matches!(card.how, cards::How::Do(_))) {
            let action = Action::Do {
                card: card.id.into(),
                with: Vec::new(),
                on: None,
            };
            assert_eq!((effect(&action), leaves(&action)), (card.effect, card.leaves), "{}", card.id);
        }
    }
}
