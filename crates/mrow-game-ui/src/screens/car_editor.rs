//! BSN scenes for the part and paint editor (`ui/car_editor.rs`): the car
//! over its stats, and the pages beside it. The garage and the vehicle
//! designer's window both show them.

use bevy::{
    feathers::{
        controls::{ColorChannel, FeathersColorSlider},
        focus::FocusIndicator,
    },
    input_focus::tab_navigation::TabIndex,
    picking::{cursor::EntityCursor, hover::Hovered},
    prelude::*,
    ui_widgets::{Button, SliderStep},
    window::SystemCursorIcon,
};
use mrow_ui::{
    CarbonRichText, CarbonTextTone, CarbonTheme, Chooser, chooser, chooser_row, intern_label,
    muted_text, rich_label, rich_text, screen_tab, screen_tabs, window_summary,
};

use super::preview::car_preview;
use crate::{
    car_editor::{
        ColorSliderKind, EditorBox, EditorButton, EditorLine, EditorPage, card_count,
        press_editor_button, slide_color,
    },
    garage::stat_label,
};
use mrow_gameplay::{
    parts::{Finish, PartSlot, Pattern, SWATCHES},
    vehicle::{MAX_LEVEL, Stat},
};

/// Size of a part's card, and of its picture.
const CARD: f32 = 164.0;
const PICTURE: Vec2 = Vec2::new(128.0, 80.0);

/// The car, `width` wide, over what its parts add up to.
pub(crate) fn car_stage(width: f32) -> impl SceneList {
    let stats: Vec<_> = Stat::ALL.into_iter().map(stat_row).collect();
    bsn_list! {
        @car_preview(width)
        --
        Node { width: px(width), flex_direction: FlexDirection::Column, row_gap: px(4) }
        Children [
            {stats}
            --
            @editor_line(EditorLine::Mass, 12, 13.0, CarbonTextTone::Muted)
        ]
    }
}

/// Parts and paint, one at a time.
pub(crate) fn editor_pages() -> impl SceneList {
    let pages: Vec<_> = [EditorPage::Parts, EditorPage::Paint]
        .into_iter()
        .map(|page| {
            let label = match page {
                EditorPage::Parts => "car_editor.parts",
                EditorPage::Paint => "car_editor.paint",
            };
            view_choice(Chooser::Switch, label, EditorButton::Page(page))
        })
        .collect();
    bsn_list! {
        @chooser_row(Chooser::Switch)
        Children [ {pages} ]
        --
        @editor_box(EditorBox::Parts, parts())
        --
        @editor_box(EditorBox::Paint, paint())
    }
}

fn parts() -> impl SceneList {
    let slots: Vec<_> = PartSlot::ALL
        .into_iter()
        .map(|slot| view_choice(Chooser::Filter, slot_name(slot), EditorButton::Slot(slot)))
        .collect();
    let cards: Vec<_> = (0..card_count()).map(card).collect();
    bsn_list! {
        @chooser_row(Chooser::Filter)
        Children [ {slots} ]
        --
        Node {
            width: percent(100),
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(8),
            row_gap: px(8),
        }
        Children [ {cards} ]
        --
        @window_summary(bsn_list! {
            @editor_line(EditorLine::Description, 40, 14.0, CarbonTextTone::Muted)
        })
    }
}

fn paint() -> impl SceneList {
    let targets: Vec<_> = std::iter::once(None)
        .chain(
            PartSlot::ALL
                .into_iter()
                .filter(|slot| slot.painted())
                .map(Some),
        )
        .map(|target| {
            let label = target.map_or("car_editor.whole_car", slot_name);
            view_choice(Chooser::Filter, label, EditorButton::Target(target))
        })
        .collect();
    let finishes: Vec<_> = Finish::ALL
        .into_iter()
        .map(|finish| {
            let label = intern_label(&format!("paint.finish.{}", finish.key()));
            choice(label, EditorButton::Finish(finish))
        })
        .collect();
    let patterns: Vec<_> = Pattern::ALL
        .into_iter()
        .map(|pattern| {
            let label = intern_label(&format!("paint.pattern.{}", pattern.key()));
            choice(label, EditorButton::Pattern(pattern))
        })
        .collect();
    let swatches: Vec<_> = (0..SWATCHES.len()).map(swatch).collect();
    bsn_list! {
        @chooser_row(Chooser::Filter)
        Children [ {targets} ]
        --
        @muted_text("car_editor.finish", 13.0)
        --
        @screen_tabs()
        Children [ {finishes} ]
        --
        @editor_box(EditorBox::Patterns, bsn_list! {
            @muted_text("car_editor.pattern", 13.0)
            --
            @screen_tabs()
            Children [ {patterns} ]
            --
            @muted_text("car_editor.color", 13.0)
            --
            @chooser_row(Chooser::Switch)
            Children [
                @view_choice(Chooser::Switch, "car_editor.main_color", EditorButton::Second(false))
                --
                @view_choice(Chooser::Switch, "car_editor.second_color", EditorButton::Second(true))
            ]
        })
        --
        Node { width: percent(100), column_gap: px(14) }
        Children [
            Node {
                width: px(64),
                flex_shrink: 0.0,
                border_radius: BorderRadius::all(px(4)),
            }
            EditorBox::Sample
            BackgroundColor(Color::NONE)
            --
            Node {
                flex_grow: 1.0,
                min_width: px(0),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
            }
            Children [
                @slider("car_editor.hue", ColorSliderKind::Hue)
                --
                @slider("car_editor.saturation", ColorSliderKind::Saturation)
                --
                @slider("car_editor.lightness", ColorSliderKind::Lightness)
            ]
        ]
        --
        Node {
            width: percent(100),
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(6),
            row_gap: px(6),
        }
        Children [ {swatches} ]
    }
}

fn slot_name(slot: PartSlot) -> &'static str {
    intern_label(&format!("part.slot.{}", slot.key()))
}

pub(crate) fn editor_box(part: EditorBox, contents: impl SceneList) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
        }
        template(move |_| Ok(part))
        Children [ {contents} ]
    }
}

/// A choice of what the editor shows, not of what the car gets.
pub(crate) fn view_choice(kind: Chooser, label: &'static str, button: EditorButton) -> impl Scene {
    bsn! {
        @chooser(kind, label)
        template(move |_| Ok(button))
        on(press_editor_button)
    }
}

fn choice(label: &'static str, button: EditorButton) -> impl Scene {
    bsn! {
        @screen_tab(label, false)
        template(move |_| Ok(button))
        on(press_editor_button)
    }
}

fn card(index: usize) -> impl Scene {
    bsn! {
        Button
        Hovered(false)
        TabIndex(0)
        FocusIndicator
        EntityCursor::System(SystemCursorIcon::Pointer)
        Node {
            width: px(CARD),
            padding: UiRect::all(px(8)),
            border: UiRect::all(px(2)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::FlexEnd,
            row_gap: px(3),
            border_radius: BorderRadius::all(px(4)),
        }
        BackgroundColor(Color::NONE)
        BorderColor
        template(move |_| Ok(EditorBox::Card(index)))
        template(move |_| Ok(EditorButton::Card(index)))
        on(press_editor_button)
        Children [
            Node { width: px(PICTURE.x), height: px(PICTURE.y) }
            ImageNode
            template(move |_| Ok(EditorBox::Icon(index)))
            Pickable::IGNORE
            --
            @editor_line(EditorLine::Name(index), 6, 14.0, CarbonTextTone::Ink)
            --
            @editor_line(EditorLine::Changes(index), 12, 12.0, CarbonTextTone::Muted)
            Node { justify_content: JustifyContent::Center }
        ]
    }
}

fn swatch(index: usize) -> impl Scene {
    let [red, green, blue] = SWATCHES[index];
    bsn! {
        Button
        Hovered(false)
        TabIndex(0)
        FocusIndicator
        EntityCursor::System(SystemCursorIcon::Pointer)
        Node {
            width: px(34),
            height: px(28),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(4)),
        }
        BackgroundColor(Color::srgb_u8(red, green, blue))
        BorderColor
        template(move |_| Ok(EditorButton::Swatch(index)))
        on(press_editor_button)
    }
}

fn slider(label: &'static str, kind: ColorSliderKind) -> impl Scene {
    let (channel, step) = match kind {
        ColorSliderKind::Hue => (ColorChannel::HslHue, 5.0_f32),
        ColorSliderKind::Saturation => (ColorChannel::HslSaturation, 0.05),
        ColorSliderKind::Lightness => (ColorChannel::HslLightness, 0.05),
    };
    bsn! {
        Node { width: percent(100), align_items: AlignItems::Center, column_gap: px(10) }
        Children [
            Node { width: px(84), flex_shrink: 0.0 }
            Children [ @muted_text(label, 13.0) ]
            --
            @FeathersColorSlider { @channel: channel }
            SliderStep(step)
            template(move |_| Ok(kind))
            on(slide_color)
        ]
    }
}

/// A stat: its name, its level as a bar, and what that comes to.
fn stat_row(stat: Stat) -> impl Scene {
    let pips: Vec<_> = (1..=MAX_LEVEL).map(|level| pip(stat, level)).collect();
    bsn! {
        Node {
            width: percent(100),
            min_height: px(22),
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            Node { width: px(84), flex_shrink: 0.0 }
            Children [ @rich_label(stat_label(stat), 3, 14.0, CarbonTextTone::Ink) ]
            --
            Node { flex_grow: 1.0, min_width: px(110), height: px(12), column_gap: px(2) }
            Children [ {pips} ]
            --
            Node { width: px(104), flex_shrink: 0.0 }
            Children [ @editor_line(EditorLine::Effect(stat), 5, 13.0, CarbonTextTone::Muted) ]
        ]
    }
}

fn pip(stat: Stat, level: u8) -> impl Scene {
    bsn! {
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            height: percent(100),
            border_radius: BorderRadius::all(px(3)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().line)))
        template(move |_| Ok(EditorBox::Pip(stat, level)))
    }
}

fn editor_line(line: EditorLine, slots: usize, size: f32, tone: CarbonTextTone) -> impl Scene {
    bsn! {
        @rich_text(slots, size, tone, CarbonRichText::default())
        template(move |_| Ok(line))
    }
}
