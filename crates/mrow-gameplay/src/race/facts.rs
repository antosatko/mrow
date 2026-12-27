//! What a race's course settles about it, for its screen: how long it is,
//! what earns the medals and how high the way goes. Those of the premade
//! races ship beside their maps as text.

use std::sync::Arc;

use bevy::asset::io::file::FileAssetReader;

use super::{Challenge, Course, Race, RaceKind, course::START_LINE};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RaceFacts {
    /// Metres from start to finish, or around once.
    pub length: f32,
    /// Seconds for gold, silver and bronze, unless places or the car's state
    /// earn them.
    pub targets: Option<[f32; 3]>,
    /// Heights (m) at even steps along the way; none where it is not known.
    pub heights: Vec<f32>,
}

impl RaceFacts {
    /// How many heights there are.
    pub const STEPS: usize = 48;

    pub(super) fn new(challenge: &Challenge, course: Arc<Course>) -> Self {
        let finish = course.gates.last().map_or(0.0, |gate| gate.along);
        let length = course.lap_length().unwrap_or(finish - START_LINE);
        // Nothing to tell where the way is secret or up to the player.
        let known = !course.hidden && challenge.kind != RaceKind::Harvest;
        let step = length / (Self::STEPS - 1) as f32;
        let heights = (0..Self::STEPS)
            .filter(|_| known)
            .map(|index| course.at(START_LINE + index as f32 * step).y)
            .collect();
        Self {
            length,
            targets: Race::new(challenge, course).targets,
            heights,
        }
    }

    fn path(challenge: &Challenge) -> String {
        format!("ui/races/{}.txt", challenge.id)
    }

    /// Those that ship with a premade race.
    pub(super) fn shipped(challenge: &Challenge) -> Option<Self> {
        let path = FileAssetReader::get_base_path()
            .join("assets")
            .join(Self::path(challenge));
        let text = std::fs::read_to_string(path).ok()?;
        let mut facts = Self::default();
        for line in text.lines() {
            let mut words = line.split_whitespace();
            let key = words.next();
            let numbers: Vec<f32> = words.filter_map(|word| word.parse().ok()).collect();
            match key {
                Some("length") => facts.length = *numbers.first()?,
                Some("targets") => facts.targets = numbers.try_into().ok(),
                Some("heights") => facts.heights = numbers,
                _ => {}
            }
        }
        Some(facts)
    }

    /// The name and text of the file `shipped` reads.
    pub fn file(&self, challenge: &Challenge) -> (String, String) {
        let row = |key: &str, numbers: &[f32]| {
            let numbers: Vec<String> = numbers.iter().map(|n| format!("{n:.1}")).collect();
            format!("{key} {}\n", numbers.join(" "))
        };
        let mut text = row("length", &[self.length]);
        if let Some(targets) = &self.targets {
            text += &row("targets", targets);
        }
        if !self.heights.is_empty() {
            text += &row("heights", &self.heights);
        }
        (Self::path(challenge), text)
    }
}
