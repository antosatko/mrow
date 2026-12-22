//! The primitive pieces and building models places are put together from.

use bevy::prelude::*;

/// The unit meshes pieces are scaled from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A box.
    Block,
    /// A gable: a triangular prism with its ridge along local Z.
    Roof,
    /// An upright cylinder.
    Column,
    /// A sphere, half sunk into what it sits on.
    Dome,
    /// A variant of a building's model at its real size, standing on the
    /// piece's centre.
    Model(Building, u8),
}

/// Buildings drawn from a model file when there is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Building {
    Barn,
    Farmhouse,
    TallSilo,
    /// All of a warehouse but its containers, in the site's frame.
    Warehouse,
    Container,
    /// All of a gas station, in the site's frame.
    GasStation,
    /// All of a forecast station but its lamp, in the site's frame.
    WeatherStation,
    RestShelter,
    ParkingSign,
    /// All of a railway station, in the frame of its track.
    RailStation,
}

impl Building {
    pub const ALL: [Self; 10] = [
        Self::Barn,
        Self::Farmhouse,
        Self::TallSilo,
        Self::Warehouse,
        Self::Container,
        Self::GasStation,
        Self::WeatherStation,
        Self::RestShelter,
        Self::ParkingSign,
        Self::RailStation,
    ];

    /// The name of its file in `assets/props/`.
    pub const fn model_name(self) -> &'static str {
        match self {
            Self::Barn => "barn",
            Self::Farmhouse => "farmhouse",
            Self::TallSilo => "tall-silo",
            Self::Warehouse => "warehouse",
            Self::Container => "container",
            Self::GasStation => "gas-station",
            Self::WeatherStation => "weather-station",
            Self::RestShelter => "rest-shelter",
            Self::ParkingSign => "parking-sign",
            Self::RailStation => "rail-station",
        }
    }
}

impl Building {
    /// Where its lamps shine from, in its model's frame, and which part of
    /// the model their glass is.
    pub const fn lamps(self) -> Option<(&'static [Vec3], usize)> {
        match self {
            Self::Warehouse => Some((
                const { &[Vec3::new(-24.0, 7.9, -9.4), Vec3::new(24.0, 7.9, -9.4)] },
                12,
            )),
            // Eight lamps under the canopy, lit as two.
            Self::GasStation => Some((
                const { &[Vec3::new(-2.7, 4.4, -11.0), Vec3::new(2.7, 4.4, -11.0)] },
                12,
            )),
            _ => None,
        }
    }
}

/// Surface colours, in `Paint::ALL` order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    White,
    Cream,
    Ochre,
    Brick,
    BarnRed,
    RoofDark,
    RoofRed,
    Glass,
    Steel,
    Concrete,
    Wood,
    Hay,
    Sign,
    /// The red lamp on a mast.
    Beacon,
    Blue,
}

impl Paint {
    pub const ALL: [Self; 15] = [
        Self::White,
        Self::Cream,
        Self::Ochre,
        Self::Brick,
        Self::BarnRed,
        Self::RoofDark,
        Self::RoofRed,
        Self::Glass,
        Self::Steel,
        Self::Concrete,
        Self::Wood,
        Self::Hay,
        Self::Sign,
        Self::Beacon,
        Self::Blue,
    ];

    /// sRGB base colour and perceptual roughness.
    pub const fn look(self) -> ([f32; 3], f32) {
        match self {
            Self::White => ([0.86, 0.85, 0.82], 0.85),
            Self::Cream => ([0.85, 0.78, 0.62], 0.85),
            Self::Ochre => ([0.78, 0.60, 0.33], 0.85),
            Self::Brick => ([0.58, 0.30, 0.22], 0.9),
            Self::BarnRed => ([0.55, 0.14, 0.11], 0.85),
            Self::RoofDark => ([0.24, 0.24, 0.27], 0.8),
            Self::RoofRed => ([0.52, 0.22, 0.16], 0.8),
            Self::Glass => ([0.12, 0.16, 0.2], 0.15),
            Self::Steel => ([0.62, 0.64, 0.66], 0.45),
            Self::Concrete => ([0.55, 0.54, 0.52], 0.95),
            Self::Wood => ([0.40, 0.28, 0.17], 0.9),
            Self::Hay => ([0.80, 0.68, 0.36], 1.0),
            Self::Sign => ([0.95, 0.72, 0.12], 0.5),
            Self::Beacon => ([1.0, 0.12, 0.08], 0.5),
            Self::Blue => ([0.14, 0.31, 0.47], 0.7),
        }
    }

    /// How brightly it shines by itself.
    pub const fn glow(self) -> f32 {
        match self {
            Self::Beacon => 40_000.0,
            _ => 0.0,
        }
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|paint| *paint == self)
            .unwrap_or(0)
    }
}

/// One primitive of a place, in the site's local frame (Y from the pad).
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub shape: Shape,
    pub center: Vec3,
    pub size: Vec3,
    pub rotation: Quat,
    pub paint: Paint,
    /// Whether the car collides with it.
    pub solid: bool,
    /// The building it is part of; a piece is not drawn where the building's
    /// model is.
    pub stands_for: Option<Building>,
}
