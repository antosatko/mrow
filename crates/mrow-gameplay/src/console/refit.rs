//! `part` and `paint`: refitting the car being driven from the console.

use super::command::ParseError;
use crate::parts::{CustomCar, Finish, Paint, PartSlot, PartSpec, Pattern, from_hex};

/// One change to the car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Refit {
    Part(PartSlot, &'static str),
    /// One slot's paint, or the whole car's.
    Paint(Option<PartSlot>, Coat),
}

/// What of the paint to change.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Coat {
    color: Option<[u8; 3]>,
    second: Option<[u8; 3]>,
    finish: Option<Finish>,
    pattern: Option<Pattern>,
}

impl Coat {
    fn over(self, paint: Paint) -> Paint {
        Paint {
            color: self.color.unwrap_or(paint.color),
            second: self.second.unwrap_or(paint.second),
            finish: self.finish.unwrap_or(paint.finish),
            pattern: self.pattern.unwrap_or(paint.pattern),
        }
    }
}

impl Refit {
    pub fn apply(self, car: &mut CustomCar) {
        match self {
            Self::Part(slot, key) => {
                car.fit(slot, key);
            }
            Self::Paint(slot, coat) => {
                let slots = PartSlot::ALL.into_iter().filter(|other| match slot {
                    Some(slot) => *other == slot,
                    // Rims keep a paint of their own unless named.
                    None => other.patterned(),
                });
                for slot in slots {
                    car.set_paint(slot, coat.over(car.paint(slot)));
                }
            }
        }
    }
}

/// `<slot> <part>`. `None` if that is not what was typed.
pub(super) fn parse_part(rest: &[String]) -> Result<Option<Refit>, ParseError> {
    let [slot, key] = rest else {
        return Ok(None);
    };
    let Some(slot) = PartSlot::from_key(slot) else {
        return Ok(None);
    };
    let parts = slot.parts();
    let found = |part: &&PartSpec| part.key == key;
    let part = parts.iter().find(found);
    part.map(|part| Some(Refit::Part(slot, part.key)))
        .ok_or_else(|| ParseError::UnknownPart(key.clone(), slot))
}

/// `<slot or all>`, then colours, a finish and a pattern in any order. `None`
/// if that is not what was typed.
pub(super) fn parse_paint(rest: &[String]) -> Option<Refit> {
    let (slot, words) = rest.split_first()?;
    let slot = match slot.as_str() {
        "all" => None,
        key => Some(PartSlot::from_key(key).filter(|slot| slot.painted())?),
    };
    let mut coat = Coat::default();
    for word in words {
        if let Some(finish) = Finish::from_key(word) {
            coat.finish = Some(finish);
        } else if let Some(pattern) = Pattern::from_key(word) {
            coat.pattern = Some(pattern);
        } else {
            let color = from_hex(word.trim_start_matches('#'))?;
            if coat.color.is_none() {
                coat.color = Some(color);
            } else {
                coat.second = Some(color);
            }
        }
    }
    (coat != Coat::default()).then_some(Refit::Paint(slot, coat))
}
