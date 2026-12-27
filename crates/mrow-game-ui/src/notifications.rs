//! Notice wording, the toast queue ViewModel, and toast-slot projection.

use std::collections::VecDeque;

use bevy::{picking::hover::Hovered, prelude::*};
use mrow_ui::{
    CarbonInline, CarbonReferenceIndex, CarbonReveal, CarbonRichText, CarbonStatus, CarbonStrings,
    ReferenceText,
};

use crate::{
    hud_look::{ACTIVE, DANGER, GOOD, HudIcon, IconParts, MUTED, show_icon},
    strings::number,
};
use mrow_gameplay::{
    SaveSlot,
    journal::PhotoOutcome,
    notifications::{GameNotice, SaveOutcome},
    utilities::Utility,
};

/// Number of toast slots authored in the gameplay scene.
pub(super) const NOTIFICATION_SLOTS: usize = 3;
const NOTIFICATION_SECONDS: f32 = 3.5;
/// Characters up to which a notice stays on one line.
const SHORT: usize = 34;
/// Word slots per toast; sized for the longest notice plus a repeat count.
pub(super) const NOTIFICATION_WORD_SLOTS: usize = 18;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Toast {
    pub(super) status: CarbonStatus,
    icon: HudIcon,
    pub(super) text: CarbonRichText,
    /// `text` with the repeat count, as shown.
    pub(super) label: CarbonRichText,
    pub(super) repeats: u32,
    pub(super) remaining_seconds: f32,
}

/// `text` followed by the repeat count when the notice repeated.
fn with_repeats(text: &CarbonRichText, repeats: u32, context: &ReferenceText) -> CarbonRichText {
    let mut label = text.clone();
    if repeats > 1 {
        label
            .0
            .extend(notice_line(context, "repeats", &[("count", number(repeats))]).0);
    }
    label
}

/// Toasts currently on screen, newest first. Display-only state derived from
/// `GameNotice` messages.
#[derive(Resource, Debug, Default)]
pub(super) struct NotificationViewModel {
    pub(super) toasts: VecDeque<Toast>,
}

impl NotificationViewModel {
    fn push(&mut self, notice: GameNotice, context: &ReferenceText) {
        let (status, text) = describe(notice, context);
        // Repeating the newest notice refreshes it instead of stacking copies.
        if let Some(newest) = self.toasts.front_mut()
            && newest.text == text
        {
            newest.repeats += 1;
            newest.label = with_repeats(&newest.text, newest.repeats, context);
            newest.remaining_seconds = NOTIFICATION_SECONDS;
            return;
        }
        self.toasts.push_front(Toast {
            status,
            icon: icon(&notice),
            label: text.clone(),
            text,
            repeats: 1,
            remaining_seconds: NOTIFICATION_SECONDS,
        });
        self.toasts.truncate(NOTIFICATION_SLOTS);
    }

    /// Counts down every toast except those in `held` slots (hovered toasts
    /// stay open), then drops expired ones.
    fn tick(&mut self, seconds: f32, held: &[usize]) {
        for (slot, toast) in self.toasts.iter_mut().enumerate() {
            if !held.contains(&slot) {
                toast.remaining_seconds -= seconds;
            }
        }
        self.toasts.retain(|toast| toast.remaining_seconds > 0.0);
    }

    /// Closes the toast shown in `slot` immediately.
    pub(super) fn dismiss(&mut self, slot: usize) {
        self.toasts.remove(slot);
    }
}

/// The notice string `notice.<key>` with its arguments, as rich text.
fn notice_line(
    context: &ReferenceText,
    key: &str,
    args: &[(&str, CarbonInline)],
) -> CarbonRichText {
    context.strings.rich(
        &format!("notice.{key}"),
        context.index,
        context.reveal,
        args,
    )
}

/// Player-facing wording and status for each gameplay notice, from the
/// strings database (`notice.*`).
fn describe(notice: GameNotice, context: &ReferenceText) -> (CarbonStatus, CarbonRichText) {
    use CarbonStatus::{Danger, Neutral, Positive, Warning};
    let line = |key: &str, args: &[(&str, CarbonInline)]| notice_line(context, key, args);
    match notice {
        GameNotice::Save(SaveOutcome::Saved(SaveSlot::Manual(slot))) => (
            Positive,
            line("saved", &[("slot", number(u32::from(slot)))]),
        ),
        GameNotice::Save(SaveOutcome::Saved(SaveSlot::Autosave)) => {
            (Positive, line("autosaved", &[]))
        }
        GameNotice::Save(SaveOutcome::Failed) => (Danger, line("save_failed", &[])),
        GameNotice::CarReset => (Neutral, line("car_reset", &[])),
        GameNotice::Cleared { scrap } => (Positive, line("cleared", &[("scrap", number(scrap))])),
        GameNotice::Salvaged { scrap } => (Positive, line("salvaged", &[("scrap", number(scrap))])),
        GameNotice::Alarm => (Warning, line("alarm", &[])),
        GameNotice::WagonMended => (Danger, line("wagon_mended", &[])),
        GameNotice::Disarmed => (Positive, line("disarmed", &[])),
        GameNotice::RepairKit => (Positive, line("repair_kit", &[])),
        GameNotice::Dark => (Warning, line("dark", &[])),
        GameNotice::LastRun => (Warning, line("last_run", &[])),
        GameNotice::Laid => (Neutral, line("laid", &[])),
        GameNotice::Rested => (Positive, line("rested", &[])),
        GameNotice::Delivered { scrap, whole } => (
            Positive,
            line(
                "delivered",
                &[("scrap", number(scrap)), ("whole", number(whole))],
            ),
        ),
        GameNotice::CargoLost(cargo) => (Danger, line(&format!("cargo_lost.{}", cargo.key()), &[])),
        GameNotice::CargoAmbush => (Warning, line("cargo_ambush", &[])),
        GameNotice::Besieged => (Danger, line("besieged", &[])),
        GameNotice::TownSaved { scrap } => {
            (Positive, line("town_saved", &[("scrap", number(scrap))]))
        }
        GameNotice::TownLost => (Danger, line("town_lost", &[])),
        // The first explains what they are.
        GameNotice::Piece { found, of } => (
            Warning,
            line(
                if found == 1 { "piece" } else { "piece_next" },
                &[("found", number(found)), ("of", number(of))],
            ),
        ),
        GameNotice::Transmitter => (Warning, line("transmitter", &[])),
        GameNotice::Answered => (Danger, line("answered", &[])),
        GameNotice::DrivenOff => (Warning, line("driven_off", &[])),
        GameNotice::SkyWon => (Positive, line("sky_won", &[])),
        GameNotice::FriendCalled => (Positive, line("friend_called", &[])),
        GameNotice::Photo(outcome) => {
            let name = |subject| {
                CarbonInline::text(crate::journal::subject_name(context.strings, subject))
            };
            let text = match outcome {
                PhotoOutcome::New { subject, more: 0 } => {
                    line("photo.new", &[("subject", name(subject))])
                }
                PhotoOutcome::New { subject, more } => line(
                    "photo.new_more",
                    &[("subject", name(subject)), ("more", number(more))],
                ),
                PhotoOutcome::Again(subject) => line("photo.again", &[("subject", name(subject))]),
                PhotoOutcome::Nothing => line("photo.nothing", &[]),
                PhotoOutcome::Failed => line("photo.failed", &[]),
            };
            (Neutral, text)
        }
        GameNotice::GhostFled => (Neutral, line("ghost_fled", &[])),
        GameNotice::GhostBeaten => (Positive, line("ghost_beaten", &[])),
        GameNotice::GhostHook => (Positive, line("ghost_hook", &[])),
        GameNotice::LostPart(part) => {
            let name = context.strings.text(&format!("ghost.part.{}", part.key()));
            (
                Positive,
                line("lost_part", &[("part", CarbonInline::text(name))]),
            )
        }
        GameNotice::VranaHunt => (Neutral, line("vrana_hunt", &[])),
        GameNotice::VranaDown => (Positive, line("vrana_down", &[])),
        GameNotice::StolenEngine => (Positive, line("stolen_engine", &[])),
        GameNotice::GhostFreed => (Positive, line("ghost_freed", &[])),
        GameNotice::Spared => (Warning, line("spared", &[])),
        GameNotice::Repaired => (Positive, line("repaired", &[])),
        GameNotice::Found(upgrade) => {
            let name = crate::gun_building::upgrade_name(context.strings, upgrade);
            (
                Positive,
                line("found", &[("upgrade", CarbonInline::text(name))]),
            )
        }
        GameNotice::OverBudget { energy, budget } => (
            Warning,
            line(
                "over_budget",
                &[
                    ("energy", crate::strings::number(energy)),
                    ("budget", crate::strings::number(budget)),
                ],
            ),
        ),
        GameNotice::Praise {
            feat,
            line: wording,
            pronouns,
            distance,
        } => {
            let who = context
                .strings
                .plain(&format!("notice.praise.who.{}", pronouns.key()), &[]);
            (
                Positive,
                line(
                    &format!("praise.{}.{}", feat.key(), wording + 1),
                    &[
                        ("who", CarbonInline::text(who)),
                        ("distance", number(distance)),
                    ],
                ),
            )
        }
    }
}

/// The picture beside a notice.
fn icon(notice: &GameNotice) -> HudIcon {
    match notice {
        GameNotice::Save(SaveOutcome::Saved(_)) => HudIcon::Saved,
        GameNotice::Save(SaveOutcome::Failed) => HudIcon::Warning,
        GameNotice::CarReset | GameNotice::Repaired => HudIcon::Hull,
        GameNotice::Cleared { .. } | GameNotice::Delivered { .. } => HudIcon::Done,
        GameNotice::Salvaged { .. } => HudIcon::Scrap,
        GameNotice::Alarm | GameNotice::WagonMended | GameNotice::Disarmed => HudIcon::Train,
        GameNotice::RepairKit => HudIcon::Utility(Utility::RepairKit),
        GameNotice::Dark | GameNotice::LastRun | GameNotice::Laid | GameNotice::Rested => {
            HudIcon::Ship
        }
        GameNotice::CargoLost(cargo) => HudIcon::from(*cargo),
        GameNotice::CargoAmbush | GameNotice::VranaHunt | GameNotice::VranaDown => HudIcon::Raider,
        GameNotice::Besieged | GameNotice::TownSaved { .. } | GameNotice::TownLost => {
            HudIcon::Siege
        }
        GameNotice::Piece { .. } | GameNotice::Transmitter => {
            HudIcon::Utility(Utility::Transmitter)
        }
        GameNotice::Answered
        | GameNotice::SkyWon
        | GameNotice::DrivenOff
        | GameNotice::FriendCalled => HudIcon::Helicopter,
        GameNotice::GhostFled
        | GameNotice::GhostBeaten
        | GameNotice::GhostHook
        | GameNotice::GhostFreed
        | GameNotice::Spared => HudIcon::Ghost,
        GameNotice::LostPart(_) | GameNotice::StolenEngine => HudIcon::Engine,
        GameNotice::Found(_) => HudIcon::Gift,
        GameNotice::OverBudget { .. } => HudIcon::Reactor,
        GameNotice::Photo(_) => HudIcon::Photo,
        GameNotice::Praise { .. } => HudIcon::Praise,
    }
}

/// Toast slot root; slot 0 shows the newest notice.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct NotificationSlot(pub(super) usize);

#[derive(Component, Clone, Copy, Default)]
pub(super) struct NotificationText(pub(super) usize);

#[derive(Component, Clone, Copy, Default)]
pub(super) struct NotificationIcon(pub(super) usize);

/// Turns new gameplay notices into toasts and expires old ones. Hovered
/// toasts do not count down.
pub(super) fn collect_notifications(
    time: Res<Time<Real>>,
    mut notices: MessageReader<GameNotice>,
    mut view_model: ResMut<NotificationViewModel>,
    slots: Query<(&NotificationSlot, &Hovered)>,
    strings: Res<CarbonStrings>,
    index: Res<CarbonReferenceIndex>,
    reveal: Res<CarbonReveal>,
) {
    let held: Vec<usize> = slots
        .iter()
        .filter(|(_, hovered)| hovered.get())
        .map(|(slot, _)| slot.0)
        .collect();
    // Counting down must not mark the ViewModel changed every frame; only an
    // expiry or a new notice changes what is shown.
    let before = view_model.toasts.len();
    view_model
        .bypass_change_detection()
        .tick(time.delta_secs(), &held);
    if view_model.toasts.len() != before {
        view_model.set_changed();
    }
    let context = ReferenceText {
        strings: &strings,
        index: &index,
        reveal: &reveal,
    };
    for notice in notices.read() {
        view_model.push(*notice, &context);
    }
}

/// Whether a toast fits on one line, and is only as wide as that.
fn short(toast: &Toast) -> bool {
    toast.label.plain_text().chars().count() <= SHORT
}

/// Projects the toast queue onto the fixed toast slots.
pub(super) fn notification_projection(
    view_model: Res<NotificationViewModel>,
    mut slots: Query<(&NotificationSlot, &mut Visibility, &mut Node), Without<NotificationText>>,
    mut icons: Query<(&NotificationIcon, IconParts)>,
    mut texts: Query<(&NotificationText, &mut CarbonRichText, &mut Node)>,
) {
    if !view_model.is_changed() {
        return;
    }
    for (slot, mut visibility, mut node) in &mut slots {
        let next = if view_model.toasts.get(slot.0).is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next {
            *visibility = next;
        }
        if let Some(entry) = view_model.toasts.get(slot.0) {
            let width = if short(entry) { auto() } else { percent(100) };
            if node.width != width {
                node.width = width;
            }
        }
    }
    for (slot, mut image) in &mut icons {
        if let Some(entry) = view_model.toasts.get(slot.0) {
            let color = match entry.status {
                CarbonStatus::Positive => GOOD,
                CarbonStatus::Warning => ACTIVE,
                CarbonStatus::Danger => DANGER,
                _ => MUTED,
            };
            show_icon(&mut image, entry.icon, color);
        }
    }
    for (slot, mut text, mut node) in &mut texts {
        if let Some(entry) = view_model.toasts.get(slot.0) {
            let (wrap, grow) = if short(entry) {
                (FlexWrap::NoWrap, 0.0)
            } else {
                (FlexWrap::Wrap, 1.0)
            };
            if node.flex_wrap != wrap {
                node.flex_wrap = wrap;
                node.flex_grow = grow;
                node.flex_basis = if grow > 0.0 { px(0) } else { auto() };
            }
            if *text != entry.label {
                *text = entry.label.clone();
            }
        }
    }
}

/// Clears toasts left over from a previous session.
pub(super) fn reset_notifications(mut view_model: ResMut<NotificationViewModel>) {
    view_model.toasts.clear();
}
