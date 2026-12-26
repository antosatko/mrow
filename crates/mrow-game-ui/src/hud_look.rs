//! The look of the driving HUD: its colours, its icons (`driving-icons.png`),
//! and the dusk-coloured fades that stand in for panels.

use bevy::prelude::*;
use mrow_gameplay::{
    bosses::Boss, deliveries::Cargo, navigation::Goal, terrain::SiteKind, utilities::Utility,
    weapons::TurretKind, weather::WeatherKind,
};

pub(crate) const INK: Color = Color::srgb(1.0, 0.965, 0.925);
pub(crate) const MUTED: Color = Color::srgb(0.851, 0.796, 0.902);
/// Working now, wants attention, or shows the way.
pub(crate) const ACTIVE: Color = Color::srgb(1.0, 0.761, 0.302);
/// Only for what can wreck the car.
pub(crate) const DANGER: Color = Color::srgb(1.0, 0.302, 0.302);
pub(crate) const READY: Color = Color::srgb(0.647, 0.941, 0.941);
pub(crate) const GOOD: Color = Color::srgb(0.498, 0.941, 0.863);
pub(crate) const HULL: Color = Color::srgb(1.0, 0.914, 0.812);
pub(crate) const ENERGY: Color = Color::srgb(0.455, 0.922, 0.918);
/// The empty part of a bar, and the marks on it.
pub(crate) const TRACK: Color = Color::srgba(0.851, 0.784, 0.949, 0.3);
pub(crate) const NOTCH: Color = Color::srgb(0.09, 0.063, 0.169);
const SHADE: Color = Color::srgb(0.11, 0.059, 0.212);
const ALARM: Color = Color::srgb(0.639, 0.071, 0.18);

/// Px from which text is set in the heavier face.
const HEAVY: f32 = 17.0;

const ATLAS: &str = "ui/icons/driving-icons.png";
/// A cell of the atlas in pixels, and cells per row. A gun takes two.
const CELL: f32 = 48.0;
const COLUMNS: usize = 8;
/// Cells before the utilities', which follow `Utility::ALL`, and the row of
/// the guns, which follow `TurretKind`.
const UTILITIES: usize = 32;
const GUNS: usize = 7;

/// An icon of the atlas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HudIcon {
    #[default]
    Hull,
    Reactor,
    Scrap,
    Raider,
    Helicopter,
    Train,
    Ship,
    Ghost,
    Siege,
    NoWay,
    Clear,
    Cloudy,
    Fog,
    Rain,
    Storm,
    Glass,
    Machinery,
    Fuel,
    GunShop,
    Farm,
    Gas,
    Forecast,
    TurnAround,
    Done,
    Saved,
    Warning,
    Photo,
    Praise,
    Gift,
    Engine,
    Hunting,
    Unaware,
    Pointer,
    Utility(Utility),
    Gun(TurretKind),
}

impl HudIcon {
    pub(crate) fn rect(self) -> Rect {
        let after = UTILITIES + Utility::ALL.len();
        let (cell, wide) = match self {
            Self::Utility(utility) => {
                let place = Utility::ALL.iter().position(|other| *other == utility);
                (UTILITIES + place.unwrap_or(0), 1)
            }
            Self::Gun(kind) => (GUNS * COLUMNS + kind as usize * 2, 2),
            Self::Hunting => (after, 1),
            Self::Unaware => (after + 1, 1),
            Self::Pointer => (after + 2, 1),
            Self::Hull => (0, 1),
            Self::Reactor => (1, 1),
            Self::Scrap => (2, 1),
            Self::Raider => (3, 1),
            Self::Helicopter => (4, 1),
            Self::Train => (6, 1),
            Self::Ship => (7, 1),
            Self::Ghost => (8, 1),
            Self::Siege => (9, 1),
            Self::NoWay => (10, 1),
            Self::Clear => (11, 1),
            Self::Cloudy => (12, 1),
            Self::Fog => (13, 1),
            Self::Rain => (14, 1),
            Self::Storm => (15, 1),
            Self::Glass => (16, 1),
            Self::Machinery => (17, 1),
            Self::Fuel => (18, 1),
            Self::GunShop => (19, 1),
            Self::Farm => (20, 1),
            Self::Gas => (21, 1),
            Self::Forecast => (22, 1),
            Self::TurnAround => (23, 1),
            Self::Done => (24, 1),
            Self::Saved => (25, 1),
            Self::Warning => (26, 1),
            Self::Photo => (27, 1),
            Self::Praise => (28, 1),
            Self::Gift => (29, 1),
            Self::Engine => (30, 1),
        };
        let at = Vec2::new((cell % COLUMNS) as f32, (cell / COLUMNS) as f32) * CELL;
        Rect::from_corners(at, at + Vec2::new(CELL * wide as f32, CELL))
    }
}

impl From<WeatherKind> for HudIcon {
    fn from(kind: WeatherKind) -> Self {
        match kind {
            WeatherKind::Clear => Self::Clear,
            WeatherKind::Cloudy => Self::Cloudy,
            WeatherKind::Fog => Self::Fog,
            WeatherKind::Rain => Self::Rain,
            WeatherKind::Storm => Self::Storm,
        }
    }
}

impl From<Cargo> for HudIcon {
    fn from(cargo: Cargo) -> Self {
        match cargo {
            Cargo::Glass => Self::Glass,
            Cargo::Machinery => Self::Machinery,
            Cargo::Fuel => Self::Fuel,
        }
    }
}

impl From<Boss> for HudIcon {
    fn from(boss: Boss) -> Self {
        match boss {
            Boss::Wrecks => Self::Ship,
            Boss::Legion => Self::Train,
            Boss::Helicopter => Self::Helicopter,
            Boss::Ghost => Self::Ghost,
        }
    }
}

/// Where the guide leads; the cargo on board tells what is delivered.
pub(crate) fn goal_icon(goal: Goal, cargo: Option<Cargo>) -> HudIcon {
    match goal {
        Goal::Delivery => cargo.map_or(HudIcon::Scrap, HudIcon::from),
        Goal::Grudge => HudIcon::Raider,
        Goal::Nearest(SiteKind::Station) => HudIcon::Forecast,
        Goal::Nearest(SiteKind::Warehouse | SiteKind::Town) => HudIcon::GunShop,
        Goal::Nearest(SiteKind::Farm) => HudIcon::Farm,
        Goal::Nearest(SiteKind::GasStation) => HudIcon::Gas,
    }
}

/// An icon `size` px high, which a projection may change with [`show_icon`].
pub(crate) fn hud_icon(icon: HudIcon, size: f32, color: Color) -> impl Scene {
    let rect = icon.rect();
    let width = size * rect.width() / rect.height();
    bsn! {
        Node { width: px(width), height: px(size), flex_shrink: 0.0 }
        Pickable::IGNORE
        template(move |ctx| {
            let atlas = ctx.resource::<AssetServer>().load(ATLAS);
            Ok(ImageNode::new(atlas)
                .with_rect(rect)
                .with_mode(NodeImageMode::Stretch)
                .with_color(color))
        })
    }
}

pub(crate) fn show_icon(image: &mut Mut<ImageNode>, icon: HudIcon, color: Color) {
    let rect = Some(icon.rect());
    if image.rect != rect || image.color != color {
        image.rect = rect;
        image.color = color;
    }
}

/// The HUD's own font. The interface's stands in for letters it lacks, such as
/// Greek and Cyrillic.
fn hud_font(assets: &AssetServer, heavy: bool) -> FontSource {
    let face = if heavy {
        "ui/fonts/SairaSemiCondensed-SemiBold.ttf"
    } else {
        "ui/fonts/SairaSemiCondensed-Medium.ttf"
    };
    FontSource::List(vec![
        FontSource::Handle(assets.load(face)),
        FontSource::Handle(Handle::default()),
    ])
}

/// Gives the rich text below it the HUD's font.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct HudFont;

pub(crate) fn apply_hud_font(
    added: Query<Entity, Added<HudFont>>,
    children: Query<&Children>,
    assets: Res<AssetServer>,
    mut fonts: Query<&mut TextFont>,
) {
    for root in &added {
        for entity in children.iter_descendants(root) {
            if let Ok(mut font) = fonts.get_mut(entity) {
                font.font = hud_font(&assets, false);
            }
        }
    }
}

/// Text of the HUD, readable without a panel.
pub(crate) fn hud_text(size: f32, color: Color) -> impl Scene {
    bsn! {
        Text("")
        template(move |ctx| Ok(TextFont {
            font: hud_font(ctx.resource::<AssetServer>(), size >= HEAVY),
            font_size: FontSize::Px(size),
            ..default()
        }))
        TextColor(color)
        Pickable::IGNORE
        template(|_| Ok(TextShadow {
            offset: Vec2::splat(1.0),
            color: SHADE.with_alpha(0.95),
        }))
    }
}

fn stops(shares: &[(f32, f32)]) -> Vec<ColorStop> {
    (shares.iter())
        .map(|(at, alpha)| ColorStop::new(SHADE.with_alpha(*alpha), percent(*at)))
        .collect()
}

/// Dark at the screen's left or right edge.
pub(crate) fn fade_left() -> BackgroundGradient {
    LinearGradient::to_right(stops(&[(0.0, 0.85), (60.0, 0.6), (100.0, 0.0)])).into()
}

pub(crate) fn fade_right() -> BackgroundGradient {
    LinearGradient::to_right(stops(&[(0.0, 0.0), (22.0, 0.65), (100.0, 0.88)])).into()
}

/// Dark in the middle.
pub(crate) fn fade_sides() -> BackgroundGradient {
    let shares = [(0.0, 0.0), (18.0, 0.78), (82.0, 0.78), (100.0, 0.0)];
    LinearGradient::to_right(stops(&shares)).into()
}

/// The same for warnings, red where their icon is.
pub(crate) fn fade_alarm() -> BackgroundGradient {
    let mut all = vec![
        ColorStop::new(ALARM.with_alpha(0.0), percent(0)),
        ColorStop::new(ALARM.with_alpha(0.95), percent(20)),
    ];
    all.extend(stops(&[(80.0, 0.84), (100.0, 0.0)]));
    LinearGradient::to_right(all).into()
}

/// Behind the middle of the screen's lower edge.
pub(crate) fn glow(wide: f32, high: f32) -> BackgroundGradient {
    RadialGradient::new(
        UiPosition::BOTTOM,
        RadialGradientShape::Ellipse(px(wide), px(high)),
        stops(&[(0.0, 0.95), (50.0, 0.8), (100.0, 0.0)]),
    )
    .into()
}

fn blend(from: Color, to: Color) -> BackgroundGradient {
    let ends = vec![
        ColorStop::new(from, percent(0)),
        ColorStop::new(to, percent(100)),
    ];
    LinearGradient::to_right(ends).into()
}

pub(crate) fn hull_fill() -> BackgroundGradient {
    blend(Color::srgb(1.0, 0.541, 0.361), HULL)
}

pub(crate) fn low_fill() -> BackgroundGradient {
    blend(DANGER, Color::srgb(1.0, 0.541, 0.302))
}

pub(crate) fn energy_fill() -> BackgroundGradient {
    blend(Color::srgb(0.353, 0.51, 1.0), ENERGY)
}

pub(crate) fn spent_fill() -> BackgroundGradient {
    blend(ACTIVE, ACTIVE)
}

/// A thin bar with a stretch for each of `uses`, filled up to `charge`.
pub(crate) fn underline(charge: f32, uses: u8, color: Color) -> BackgroundGradient {
    let gap = if uses > 1 { 6.0 } else { 0.0 };
    let long = (100.0 - gap * f32::from(uses - 1)) / f32::from(uses);
    let mut all = Vec::new();
    let mut stretch = |color: Color, from: f32, to: f32| {
        all.push(ColorStop::new(color, percent(from)));
        all.push(ColorStop::new(color, percent(to)));
    };
    for index in 0..uses {
        let from = (long + gap) * f32::from(index);
        let full = (charge * f32::from(uses) - f32::from(index)).clamp(0.0, 1.0);
        if index > 0 {
            stretch(Color::NONE, from - gap, from);
        }
        if full > 0.0 {
            stretch(color, from, from + long * full);
        }
        if full < 1.0 {
            stretch(TRACK, from + long * full, from + long);
        }
    }
    LinearGradient::to_right(all).into()
}
