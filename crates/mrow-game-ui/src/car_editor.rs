//! The part and paint editor of modes whose car is put together from parts:
//! which slot and colour is being worked on, and the ViewModel derived from
//! that and the car. It edits the garage's car before a drive and the one
//! driven during it. `car_editor/input.rs` turns clicks into changes,
//! `car_editor/projection.rs` draws the result, and the scenes live in
//! `screens/car_editor.rs`.

mod input;
mod projection;

pub(crate) use input::{press_editor_button, slide_color, track_hovered_card};
pub(crate) use projection::car_editor_projection;

use bevy::{ecs::system::SystemParam, prelude::*};
use mrow_ui::{
    CarbonInline, CarbonReferenceIndex, CarbonReveal, CarbonRichText, CarbonStatus, CarbonStrings,
};

use crate::{garage::effect, strings::number};
use mrow_core::state::AppState;
use mrow_gameplay::{
    GameMode, GameSetup,
    parts::{CustomCar, Finish, Paint, PartSlot, PartSpec, Pattern, RefitRequest},
    settings::PlayerSettings,
    vehicle::{Stat, VehicleBuild},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum EditorPage {
    #[default]
    Parts,
    Paint,
}

/// UI state only: the car itself lives in the `GameSetup` or `VehicleBuild`.
#[derive(Resource, Debug, Default)]
pub(crate) struct CarEditorState {
    /// Whether the vehicle designer shows it, and not the gun.
    open: bool,
    page: EditorPage,
    slot: PartSlot,
    /// What is painted: one slot, or the whole car.
    target: Option<PartSlot>,
    /// Whether the colours go to the pattern.
    second: bool,
    hovered: Option<usize>,
    /// The colour as the sliders hold it. A grey has no hue of its own, so
    /// this keeps the one last set.
    color: Hsla,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct CarEditorViewModel {
    open: bool,
    page: EditorPage,
    slot: PartSlot,
    target: Option<PartSlot>,
    second: bool,
    hovered: Option<usize>,
    color: Hsla,
    car: CustomCar,
    /// Each stat's level, and with the part pointed at.
    levels: Vec<(Stat, u8, u8)>,
    lines: Vec<(EditorLine, CarbonRichText)>,
}

/// Everything in the editor that is pressed.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) enum EditorButton {
    /// Shows the editor in the vehicle designer, or the gun again.
    Open(bool),
    Page(EditorPage),
    Slot(PartSlot),
    /// A part of the slot shown, by place in `PartSlot::parts`.
    Card(usize),
    Target(Option<PartSlot>),
    /// Whether the second colour is worked on.
    Second(bool),
    /// By place in `SWATCHES`.
    Swatch(usize),
    Finish(Finish),
    Pattern(Pattern),
}

impl Default for EditorButton {
    fn default() -> Self {
        Self::Page(EditorPage::Parts)
    }
}

/// Boxes the projection shows, hides or colours.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum EditorBox {
    /// The vehicle designer's gun and utilities, and its editor.
    Designer,
    Editor,
    #[default]
    Parts,
    Paint,
    /// Pattern and second colour, which not every part takes.
    Patterns,
    Card(usize),
    /// The part's picture.
    Icon(usize),
    /// The colour being worked on.
    Sample,
    /// One level of a stat's bar.
    Pip(Stat, u8),
}

/// Rich text the projection writes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum EditorLine {
    /// The part pointed at, or the one fitted.
    #[default]
    Description,
    Name(usize),
    /// What a part does to the car.
    Changes(usize),
    Effect(Stat),
    Mass,
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ColorSliderKind {
    #[default]
    Hue,
    Saturation,
    Lightness,
}

/// The most parts any slot has.
pub(crate) fn card_count() -> usize {
    let counts = PartSlot::ALL.map(|slot| slot.parts().len());
    counts.into_iter().max().unwrap_or_default()
}

/// The car the editor works on: the garage's, or the one being driven.
#[derive(SystemParam)]
pub(crate) struct EditedCar<'w> {
    state: Res<'w, State<AppState>>,
    mode: Res<'w, GameMode>,
    setup: ResMut<'w, GameSetup>,
    build: Res<'w, VehicleBuild>,
    request: ResMut<'w, RefitRequest>,
}

impl EditedCar<'_> {
    fn driven(&self) -> bool {
        *self.state.get() == AppState::InGame
    }

    fn get(&self) -> CustomCar {
        if self.driven() {
            self.request.0.or(self.build.custom)
        } else {
            self.setup.build(*self.mode).custom
        }
        .unwrap_or_default()
    }

    fn set(&mut self, car: CustomCar) {
        if self.get() == car {
            return;
        }
        if self.driven() {
            self.request.0 = Some(car);
        } else {
            *self.setup.build_mut(*self.mode) = VehicleBuild::refitted(car);
        }
    }

    fn is_changed(&self) -> bool {
        self.state.is_changed()
            || self.mode.is_changed()
            || self.setup.is_changed()
            || self.build.is_changed()
            || self.request.is_changed()
    }
}

pub(crate) fn reset_car_editor(mut state: ResMut<CarEditorState>) {
    *state = default();
}

/// The slots `target` stands for. Rims have a paint of their own, so the
/// whole car's leaves them alone.
fn painted(target: Option<PartSlot>) -> impl Iterator<Item = PartSlot> {
    PartSlot::ALL.into_iter().filter(move |slot| match target {
        Some(target) => *slot == target,
        None => slot.patterned(),
    })
}

/// The paint `target` shows; the cabin's stands for the whole car.
fn paint_of(car: &CustomCar, target: Option<PartSlot>) -> Paint {
    car.paint(target.unwrap_or(PartSlot::Cabin))
}

fn to_hsla([red, green, blue]: [u8; 3]) -> Hsla {
    Srgba::rgb_u8(red, green, blue).into()
}

fn from_hsla(color: Hsla) -> [u8; 3] {
    let [red, green, blue, _] = Srgba::from(color).to_u8_array();
    [red, green, blue]
}

pub(crate) fn sync_car_editor_view_model(
    edited: EditedCar,
    settings: Res<PlayerSettings>,
    strings: Res<CarbonStrings>,
    index: Res<CarbonReferenceIndex>,
    reveal: Res<CarbonReveal>,
    mut state: ResMut<CarEditorState>,
    mut view_model: ResMut<CarEditorViewModel>,
) {
    if !edited.is_changed()
        && !state.is_changed()
        && !settings.is_changed()
        && !strings.is_changed()
    {
        return;
    }
    let car = edited.get();
    let paint = paint_of(&car, state.target);
    let color = if state.second {
        paint.second
    } else {
        paint.color
    };
    if from_hsla(state.color) != color {
        state.color = to_hsla(color);
    }

    let rich = |key: &str, args: &[(&str, CarbonInline)]| strings.rich(key, &index, &reveal, args);
    let slot = state.slot;
    let hovered = state.hovered.and_then(|index| slot.parts().get(index));
    let build = VehicleBuild::refitted(car);
    let mut tried = car;
    if let Some(part) = hovered {
        tried.fit(slot, part.key);
    }
    let tried = VehicleBuild::refitted(tried);
    let shown = hovered.unwrap_or(car.part(slot));
    let mut lines = vec![
        (
            EditorLine::Description,
            rich(
                &format!("part.{}.{}.description", slot.key(), shown.key),
                &[],
            ),
        ),
        (
            EditorLine::Mass,
            rich(
                "car_editor.mass",
                &[("mass", number(format!("{:.0}", tried.tuning().mass)))],
            ),
        ),
    ];
    lines.extend(Stat::ALL.map(|stat| {
        let key = format!("garage.effect.{}", stat.key());
        let line = rich(&key, &effect(&tried, stat, &settings, &strings));
        (EditorLine::Effect(stat), line)
    }));
    for (index, part) in slot.parts().iter().enumerate() {
        let name = strings.text(&format!("part.{}.{}.name", slot.key(), part.key));
        lines.push((
            EditorLine::Name(index),
            CarbonRichText(vec![CarbonInline::text(name)]),
        ));
        lines.push((EditorLine::Changes(index), changes(part, &strings)));
    }
    view_model.set_if_neq(CarEditorViewModel {
        open: state.open,
        page: state.page,
        slot,
        target: state.target,
        second: state.second,
        hovered: state.hovered,
        color: state.color,
        car,
        levels: Stat::ALL
            .map(|stat| (stat, build.level(stat), tried.level(stat)))
            .into(),
        lines,
    });
}

/// What a part does to the car, compared with the stock one.
fn changes(part: &PartSpec, strings: &CarbonStrings) -> CarbonRichText {
    let mut line = Vec::new();
    let mut say = |text: String, status: CarbonStatus| {
        if !line.is_empty() {
            line.push(CarbonInline::text(" · "));
        }
        line.push(CarbonInline::Status(text, status));
    };
    for stat in Stat::ALL {
        let change = part.change(stat);
        if change != 0 {
            let name = strings.text(crate::garage::stat_label(stat));
            let status = if change > 0 {
                CarbonStatus::Positive
            } else {
                CarbonStatus::Danger
            };
            let sign = if change > 0 { "+" } else { "−" };
            say(format!("{sign}{} {name}", change.unsigned_abs()), status);
        }
    }
    if part.rough() {
        let text = strings.text("car_editor.off_road");
        say(text, CarbonStatus::Positive);
    }
    if line.is_empty() {
        line.push(CarbonInline::text(strings.text("car_editor.no_change")));
    }
    CarbonRichText(line)
}
