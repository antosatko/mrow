//! Paint: a colour, a finish, and a pattern in a second colour.

use bevy::prelude::*;

/// How paint takes the light.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Finish {
    #[default]
    Gloss,
    Matte,
    Metallic,
    /// Faded, scratched and rusting.
    Worn,
}

impl Finish {
    pub const ALL: [Self; 4] = [Self::Gloss, Self::Matte, Self::Metallic, Self::Worn];

    /// Stable id for strings, saves and the console.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Gloss => "gloss",
            Self::Matte => "matte",
            Self::Metallic => "metallic",
            Self::Worn => "worn",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|finish| finish.key() == key)
    }
}

/// What the second colour draws. Patterns run on from part to part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pattern {
    #[default]
    Plain,
    /// Two stripes from nose to tail.
    Stripes,
    /// A band along the flanks.
    Band,
    /// The lower half.
    TwoTone,
    Camouflage,
    Flames,
    Checker,
    Hazard,
}

impl Pattern {
    /// In the order `car/paint.wesl` numbers them.
    pub const ALL: [Self; 8] = [
        Self::Plain,
        Self::Stripes,
        Self::Band,
        Self::TwoTone,
        Self::Camouflage,
        Self::Flames,
        Self::Checker,
        Self::Hazard,
    ];

    /// Stable id for strings, saves and the console.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Stripes => "stripes",
            Self::Band => "band",
            Self::TwoTone => "two-tone",
            Self::Camouflage => "camouflage",
            Self::Flames => "flames",
            Self::Checker => "checker",
            Self::Hazard => "hazard",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|pattern| pattern.key() == key)
    }
}

/// Colours offered ready mixed (sRGB).
pub const SWATCHES: [[u8; 3]; 16] = [
    [153, 18, 13],
    [206, 74, 18],
    [222, 163, 24],
    [104, 134, 38],
    [27, 84, 52],
    [22, 116, 122],
    [28, 82, 160],
    [22, 34, 82],
    [98, 42, 122],
    [198, 84, 128],
    [106, 62, 36],
    [172, 148, 108],
    [84, 88, 62],
    [232, 230, 222],
    [128, 130, 134],
    [22, 23, 25],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    /// sRGB, as is `second`, which the pattern is in.
    pub color: [u8; 3],
    pub second: [u8; 3],
    pub finish: Finish,
    pub pattern: Pattern,
}

impl Default for Paint {
    /// The hatchback's red.
    fn default() -> Self {
        Self {
            color: SWATCHES[0],
            second: SWATCHES[13],
            finish: Finish::Gloss,
            pattern: Pattern::Plain,
        }
    }
}

impl Paint {
    pub const RIMS: Self = Self {
        color: [170, 170, 172],
        second: SWATCHES[15],
        finish: Finish::Metallic,
        pattern: Pattern::Plain,
    };

    pub(crate) fn text(&self) -> String {
        format!(
            "{} {} {} {}",
            hex(self.color),
            hex(self.second),
            self.finish.key(),
            self.pattern.key()
        )
    }

    /// Reads `text`; what is left out or unknown stays as it is by default.
    pub(crate) fn parse<'a>(words: &mut impl Iterator<Item = &'a str>) -> Option<Self> {
        let mut paint = Self {
            color: from_hex(words.next()?)?,
            ..default()
        };
        if let Some(second) = words.next() {
            paint.second = from_hex(second)?;
        }
        paint.finish = words.next().and_then(Finish::from_key).unwrap_or_default();
        paint.pattern = words.next().and_then(Pattern::from_key).unwrap_or_default();
        Some(paint)
    }
}

fn hex(color: [u8; 3]) -> String {
    let [red, green, blue] = color;
    format!("{red:02x}{green:02x}{blue:02x}")
}

pub(crate) fn from_hex(text: &str) -> Option<[u8; 3]> {
    let value = u32::from_str_radix(text, 16).ok()?;
    (text.len() == 6).then_some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}
