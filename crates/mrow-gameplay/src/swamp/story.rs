//! What a drive remembers of the ghost in the swamp (`Story`, saved with the
//! game): the errand it set, how it ended, whose wreck lies open, and when it
//! last stepped in for the player.

use std::str::SplitWhitespace;

use bevy::prelude::*;

/// A part the ghost lost. The order is that of `props/ghost-parts.glb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LostPart {
    Wheel,
    Door,
    Headlight,
    Bonnet,
}

impl LostPart {
    pub const ALL: [Self; 4] = [Self::Wheel, Self::Door, Self::Headlight, Self::Bonnet];

    /// Its id in the strings.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Wheel => "wheel",
            Self::Door => "door",
            Self::Headlight => "headlight",
            Self::Bonnet => "bonnet",
        }
    }
}

/// Where a lost part is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fate {
    #[default]
    Lost,
    /// In the player's car.
    Carried,
    /// Back on the ghost.
    Returned,
}

/// The ghost's grudge against the raider who has its engine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Grudge {
    /// Not spoken of yet.
    #[default]
    Untold,
    /// The raider holds out at a place, which is still being looked for.
    Told,
    /// They hold out at the place in this region, which trades here.
    Hunted { region: IVec2, at: Vec2 },
    /// They are dead, and the engine lies here.
    Fallen(Vec2),
    /// The player has the engine.
    Carried,
}

/// The ghost's quest while it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Errand {
    /// Where its body lies.
    pub spot: Vec3,
    /// By `LostPart`.
    pub parts: [Fate; 4],
    pub grudge: Grudge,
}

impl Errand {
    pub(super) fn at(spot: Vec3) -> Self {
        Self {
            spot,
            parts: default(),
            grudge: default(),
        }
    }

    pub fn count(&self, fate: Fate) -> usize {
        self.parts.iter().filter(|part| **part == fate).count()
    }

    /// Whether the ghost is whole but for its engine.
    pub(super) fn whole(&self) -> bool {
        self.count(Fate::Returned) == self.parts.len()
    }
}

/// How the ghost's story ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// It is free, and rides with the player by night.
    Helped,
    Beaten,
    /// Its body was looted.
    Robbed,
}

impl Ending {
    const ALL: [Self; 3] = [Self::Helped, Self::Beaten, Self::Robbed];

    const fn key(self) -> &'static str {
        match self {
            Self::Helped => "helped",
            Self::Beaten => "beaten",
            Self::Robbed => "robbed",
        }
    }
}

/// A body nobody guards any more, and the night it was left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Grave {
    pub spot: Vec3,
    pub night: u32,
}

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Story {
    pub errand: Option<Errand>,
    pub ending: Option<Ending>,
    pub(crate) grave: Option<Grave>,
    /// The last night the ghost took a blow for the player.
    pub(crate) spared: Option<u32>,
}

/// How far from where it was scared off the ghost shows itself next.
const ELSEWHERE: f32 = 600.0;

impl Story {
    /// Whether the ghost may lie in wait at `spot` on this night.
    pub(super) fn waits(&self, spot: Vec3, tonight: u32) -> bool {
        self.ending.is_none()
            && self.errand.is_none()
            && self
                .grave
                .is_none_or(|grave| grave.night != tonight && grave.spot.distance(spot) > ELSEWHERE)
    }

    /// The body that can be looted in peace: until the night is over where
    /// the ghost was only scared off, for good where it was beaten.
    pub(super) fn open_grave(&self, tonight: u32) -> Option<Vec3> {
        let grave = self.grave?;
        (self.ending == Some(Ending::Beaten) || grave.night == tonight).then_some(grave.spot)
    }

    pub fn blessed(&self) -> bool {
        self.ending == Some(Ending::Helped)
    }

    /// Its lines in a save.
    pub(crate) fn text(&self) -> String {
        let mut text = String::new();
        if let Some(ending) = self.ending {
            text += &format!("ghost {}\n", ending.key());
        }
        if let Some(Grave { spot, night }) = self.grave {
            text += &format!("grave {} {} {} {night}\n", spot.x, spot.y, spot.z);
        }
        if let Some(night) = self.spared {
            text += &format!("spared {night}\n");
        }
        if let Some(errand) = self.errand {
            let Vec3 { x, y, z } = errand.spot;
            let parts: String = (errand.parts.iter())
                .map(|fate| match fate {
                    Fate::Lost => '0',
                    Fate::Carried => '1',
                    Fate::Returned => '2',
                })
                .collect();
            text += &format!("errand {x} {y} {z} {parts}\n");
            text += &match errand.grudge {
                Grudge::Untold => String::new(),
                Grudge::Told => "grudge told\n".to_owned(),
                Grudge::Hunted { region, at } => {
                    format!(
                        "grudge hunted {} {} {} {}\n",
                        region.x, region.y, at.x, at.y
                    )
                }
                Grudge::Fallen(at) => format!("grudge fallen {} {}\n", at.x, at.y),
                Grudge::Carried => "grudge carried\n".to_owned(),
            };
        }
        text
    }

    /// Reads the rest of a line that starts with `key`.
    pub(crate) fn parse(&mut self, key: &str, parts: &mut SplitWhitespace) -> Option<()> {
        match key {
            "ghost" => {
                let word = parts.next()?;
                self.ending = Some(Ending::ALL.into_iter().find(|end| end.key() == word)?);
            }
            "grave" => {
                self.grave = Some(Grave {
                    spot: place(parts)?,
                    night: parts.next()?.parse().ok()?,
                });
            }
            "spared" => self.spared = Some(parts.next()?.parse().ok()?),
            "errand" => {
                let mut errand = Errand::at(place(parts)?);
                let fates = parts.next()?;
                for (fate, digit) in errand.parts.iter_mut().zip(fates.chars()) {
                    *fate = match digit {
                        '1' => Fate::Carried,
                        '2' => Fate::Returned,
                        _ => Fate::Lost,
                    };
                }
                self.errand = Some(errand);
            }
            "grudge" => {
                let grudge = match parts.next()? {
                    "told" => Grudge::Told,
                    "hunted" => Grudge::Hunted {
                        region: IVec2::new(
                            parts.next()?.parse().ok()?,
                            parts.next()?.parse().ok()?,
                        ),
                        at: Vec2::new(number(parts)?, number(parts)?),
                    },
                    "fallen" => Grudge::Fallen(Vec2::new(number(parts)?, number(parts)?)),
                    "carried" => Grudge::Carried,
                    _ => return None,
                };
                self.errand.as_mut()?.grudge = grudge;
            }
            _ => {}
        }
        Some(())
    }
}

/// A coordinate, if it is one the land reaches.
fn number(parts: &mut SplitWhitespace) -> Option<f32> {
    let value: f32 = parts.next()?.parse().ok()?;
    (value.abs() < 1.0e6).then_some(value)
}

fn place(parts: &mut SplitWhitespace) -> Option<Vec3> {
    Some(Vec3::new(number(parts)?, number(parts)?, number(parts)?))
}
