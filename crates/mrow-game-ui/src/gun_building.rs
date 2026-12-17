//! The gun-building window's selection state, ViewModel, button observers,
//! and projection. The stash can be filtered by socket tag; upgrades the
//! shown turret cannot take are greyed out and listed last. Picking a stash
//! upgrade holds it; picking a socket then
//! asks gameplay to fit it there (`BuildRequests`), and picking a fitted
//! upgrade asks to take it out. Two more tabs list the utilities owned for
//! each slot; picking one fits it (`FitUtility`). The scene lives in `screens/gun_building.rs`.

use bevy::{picking::hover::Hovered, prelude::*, ui::InteractionDisabled, ui_widgets::Activate};
use mrow_ui::{CarbonStrings, CarbonTab};

use crate::{shop::utility_kind, strings::number};
use mrow_gameplay::{
    GameMode,
    utilities::{FitUtility, Utilities, Utility, UtilitySlot},
    vehicle::WeaponTuning,
    weapons::{
        Armory, BuildRequest, BuildRequests, Loadout, Socket, SocketPath, TurretKind, Upgrade,
    },
};

/// Socket rows authored in the window; deeper trees than this show only
/// their first rows.
pub(crate) const SOCKET_ROWS: usize = 20;
/// Utility rows authored in the window: the most one slot has.
pub(crate) const UTILITY_ROWS: usize = 10;

/// What the middle column shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BuildView {
    #[default]
    Gun,
    Utilities(UtilitySlot),
}

/// What the details panel describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Subject {
    Upgrade(Upgrade),
    Utility(Utility),
}

/// Which tab the window shows and which stash upgrade is held. UI state
/// only: the build itself lives in `Loadout`.
#[derive(Resource, Debug, Default)]
pub(crate) struct GunBuildingSelection {
    view: BuildView,
    held: Option<Upgrade>,
    /// What is under the pointer.
    hovered: Option<Subject>,
    /// The socket tag the stash is filtered by, if any.
    filter: Option<Socket>,
}

/// One stash upgrade as the window lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StashRow {
    upgrade: Upgrade,
    count: usize,
    /// The shown turret can take it.
    usable: bool,
}

/// One socket as the window lists it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SocketRow {
    path: SocketPath,
    depth: usize,
    socket: Socket,
    fitted: Option<Upgrade>,
    /// The held upgrade can go here.
    accepts: bool,
    /// Fitting the held upgrade here would cost more energy per shot than
    /// the reactor holds; the energy it would cost.
    over: Option<u32>,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct GunBuildingViewModel {
    view: BuildView,
    /// Reactor energy a shot of the shown turret costs, rounded up, and
    /// the reactor's size, rounded down.
    energy: u32,
    budget: u32,
    held: Option<Upgrade>,
    /// What the details panel describes: hovered, else held.
    shown: Option<Subject>,
    filter: Option<Socket>,
    /// Whether the stash holds anything at all.
    any_stashed: bool,
    /// The stash rows passing the filter: usable upgrades first, then the
    /// ones the shown turret cannot take, each in `Upgrade::ALL` order.
    stash: Vec<StashRow>,
    sockets: Vec<SocketRow>,
    /// The utilities owned for the shown slot, and whether each is fitted.
    utilities: Vec<(Utility, bool)>,
}

/// Buttons the window's observers answer.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BuildButton {
    View(BuildView),
    /// A stash filter: a socket tag, or none for everything.
    Filter(Option<Socket>),
    /// A stash row, by position in the list.
    Stash(usize),
    Socket(usize),
    Utility(usize),
}

impl Default for BuildButton {
    fn default() -> Self {
        Self::View(BuildView::Gun)
    }
}

/// Rows shown or hidden by the projection.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BuildRow {
    #[default]
    NoUtilities,
    StashEmpty,
    /// Nothing in the stash passes the filter.
    FilterEmpty,
    Stash(usize),
    Socket(usize),
    Utility(usize),
}

/// The spacer that indents a socket row by its depth.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct SocketIndent(pub usize);

/// Text the projection writes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BuildText {
    /// The shown upgrade's name.
    #[default]
    DetailTitle,
    /// The shown upgrade's description, or the window's hint.
    Detail,
    /// Which sockets the shown upgrade fits.
    Fits,
    /// What is held and what to do with it.
    Holding,
    /// The shown turret's energy per shot.
    Energy,
    /// A warning, in red, while the shown turret is over budget.
    EnergyOver,
    /// A warning, in red, beside a socket where the held upgrade would go
    /// over budget.
    SocketOver(usize),
    StashLabel(usize),
    SocketName(usize),
    SocketLabel(usize),
    UtilityLabel(usize),
}

/// Shows the tab a mode starts on: without guns, the front utilities.
pub(crate) fn reset_gun_building(mode: Res<GameMode>, mut selection: ResMut<GunBuildingSelection>) {
    let view = if mode.has_weapons() {
        BuildView::Gun
    } else {
        BuildView::Utilities(UtilitySlot::Front)
    };
    *selection = GunBuildingSelection { view, ..default() };
}

pub(crate) fn upgrade_name(strings: &CarbonStrings, upgrade: Upgrade) -> String {
    strings.text(&format!("upgrade.{}.name", upgrade.key()))
}

pub(crate) fn utility_name(strings: &CarbonStrings, utility: Utility) -> String {
    strings.text(crate::garage::utility_label(utility))
}

fn socket_name(strings: &CarbonStrings, socket: Socket) -> String {
    strings.text(&format!("gun_building.socket.{}", socket.key()))
}

pub(crate) fn sync_gun_building_view_model(
    loadout: Res<Loadout>,
    armory: Res<Armory>,
    utilities: Res<Utilities>,
    tuning: Res<WeaponTuning>,
    mut selection: ResMut<GunBuildingSelection>,
    mut view_model: ResMut<GunBuildingViewModel>,
) {
    let changed = loadout.is_changed()
        || armory.is_changed()
        || utilities.is_changed()
        || tuning.is_changed();
    if !changed && !selection.is_changed() {
        return;
    }
    // Nothing left to hold once the last one is fitted.
    if selection.held.is_some_and(|held| armory.count(held) == 0) {
        selection.held = None;
    }
    let turret = &loadout.gun;
    let utilities = match selection.view {
        BuildView::Gun => Vec::new(),
        BuildView::Utilities(slot) => utilities
            .owned()
            .filter(|utility| utility.slot() == slot)
            .map(|utility| (utility, utilities.has_fitted(utility)))
            .collect(),
    };
    let sockets = if selection.view != BuildView::Gun {
        Vec::new()
    } else {
        turret
            .build
            .walk()
            .into_iter()
            .map(|walked| SocketRow {
                depth: walked.path.len() - 1,
                socket: walked.node.socket,
                fitted: walked.node.fitted.as_ref().map(|fitted| fitted.upgrade),
                accepts: selection
                    .held
                    .is_some_and(|held| turret.build.accepts(turret.kind, &walked.path, held)),
                // What fitting the held upgrade here would cost, if that is
                // over the reactor's size.
                over: selection.held.and_then(|held| {
                    let mut trial = turret.clone();
                    let fitted = trial.build.fit(turret.kind, &walked.path, held);
                    let after = trial.energy_per_shot();
                    (fitted && after > tuning.energy).then(|| after.ceil() as u32)
                }),
                path: walked.path,
            })
            .collect()
    };
    let next = GunBuildingViewModel {
        view: selection.view,
        energy: turret.energy_per_shot().ceil() as u32,
        budget: tuning.energy.floor() as u32,
        held: selection.held,
        shown: selection.hovered.or(selection.held.map(Subject::Upgrade)),
        filter: selection.filter,
        any_stashed: !armory.stash.is_empty(),
        stash: stash_rows(&armory, turret.kind, selection.filter),
        sockets,
        utilities,
    };
    view_model.set_if_neq(next);
}

/// Keeps the hovered upgrade current, so the details panel describes what
/// is under the pointer.
pub(crate) fn track_hovered_upgrade(
    buttons: Query<(&BuildButton, &Hovered)>,
    view_model: Res<GunBuildingViewModel>,
    mut selection: ResMut<GunBuildingSelection>,
) {
    let hovered = buttons
        .iter()
        .filter(|(_, hovered)| hovered.get())
        .find_map(|(button, _)| match *button {
            BuildButton::View(_) | BuildButton::Filter(_) => None,
            BuildButton::Stash(row) => view_model
                .stash
                .get(row)
                .map(|row| Subject::Upgrade(row.upgrade)),
            BuildButton::Socket(row) => view_model
                .sockets
                .get(row)
                .and_then(|socket| socket.fitted.map(Subject::Upgrade)),
            BuildButton::Utility(row) => view_model
                .utilities
                .get(row)
                .map(|(utility, _)| Subject::Utility(*utility)),
        });
    if selection.hovered != hovered {
        selection.hovered = hovered;
    }
}

fn stash_rows(armory: &Armory, kind: TurretKind, filter: Option<Socket>) -> Vec<StashRow> {
    let mut rows: Vec<StashRow> = Upgrade::ALL
        .into_iter()
        .filter(|upgrade| filter.is_none_or(|socket| upgrade.fits().contains(&socket)))
        .map(|upgrade| StashRow {
            upgrade,
            count: armory.count(upgrade),
            usable: upgrade.only().is_none_or(|only| only == kind),
        })
        .filter(|row| row.count > 0)
        .collect();
    // Stable, so each group keeps the catalogue order.
    rows.sort_by_key(|row| !row.usable);
    rows
}

pub(crate) fn activate_build_button(
    activate: On<Activate>,
    buttons: Query<&BuildButton>,
    view_model: Res<GunBuildingViewModel>,
    mut selection: ResMut<GunBuildingSelection>,
    mut requests: ResMut<BuildRequests>,
    mut fit: ResMut<FitUtility>,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    match *button {
        BuildButton::View(view) => selection.view = view,
        BuildButton::Utility(row) => {
            fit.0 = view_model.utilities.get(row).map(|(utility, _)| *utility);
        }
        BuildButton::Filter(filter) => selection.filter = filter,
        BuildButton::Stash(row) => {
            let Some(row) = view_model.stash.get(row).filter(|row| row.usable) else {
                return;
            };
            let upgrade = row.upgrade;
            selection.held = (selection.held != Some(upgrade)).then_some(upgrade);
            // The sockets it fits are on the gun's tab.
            selection.view = BuildView::Gun;
        }
        BuildButton::Socket(row) => {
            let Some(socket) = view_model.sockets.get(row) else {
                return;
            };
            if socket.fitted.is_some() {
                requests.0.push(BuildRequest::Remove {
                    path: socket.path.clone(),
                });
            } else if let Some(upgrade) = selection.held
                && socket.accepts
            {
                requests.0.push(BuildRequest::Fit {
                    path: socket.path.clone(),
                    upgrade,
                });
            }
        }
    }
}

type TextFilter = (Without<BuildRow>, Without<SocketIndent>);
type IndentFilter = (Without<BuildRow>, Without<BuildText>);

#[allow(clippy::too_many_arguments)]
pub(crate) fn gun_building_projection(
    view_model: Res<GunBuildingViewModel>,
    strings: Res<CarbonStrings>,
    added: Query<(), Or<(Added<BuildText>, Added<BuildRow>, Added<BuildButton>)>>,
    mut commands: Commands,
    mut tabs: Query<(
        Entity,
        &BuildButton,
        &mut CarbonTab,
        Has<InteractionDisabled>,
    )>,
    mut rows: Query<(&BuildRow, &mut Node, &mut Visibility), Without<SocketIndent>>,
    mut indents: Query<(&SocketIndent, &mut Node), IndentFilter>,
    mut texts: Query<(&BuildText, &mut Text), TextFilter>,
) {
    if !view_model.is_changed() && !strings.is_changed() && added.is_empty() {
        return;
    }
    let vm = &*view_model;
    for (entity, button, mut tab, disabled) in &mut tabs {
        // Stash upgrades the shown turret cannot take are greyed out.
        if let BuildButton::Stash(row) = *button {
            let usable = vm.stash.get(row).is_none_or(|row| row.usable);
            if usable && disabled {
                commands.entity(entity).remove::<InteractionDisabled>();
            } else if !usable && !disabled {
                commands.entity(entity).insert(InteractionDisabled);
            }
        }
        let selected = match *button {
            BuildButton::View(view) => vm.view == view,
            BuildButton::Utility(row) => vm.utilities.get(row).is_some_and(|(_, fitted)| *fitted),
            BuildButton::Filter(filter) => vm.filter == filter,
            BuildButton::Stash(row) => vm
                .stash
                .get(row)
                .is_some_and(|row| vm.held == Some(row.upgrade)),
            // A socket lights up where the held upgrade fits.
            BuildButton::Socket(row) => vm.sockets.get(row).is_some_and(|socket| socket.accepts),
        };
        if tab.selected != selected {
            tab.selected = selected;
        }
    }
    for (row, mut node, mut visibility) in &mut rows {
        let shown = match *row {
            BuildRow::NoUtilities => vm.view != BuildView::Gun && vm.utilities.is_empty(),
            BuildRow::Utility(row) => row < vm.utilities.len(),
            BuildRow::StashEmpty => !vm.any_stashed,
            BuildRow::FilterEmpty => vm.any_stashed && vm.stash.is_empty(),
            BuildRow::Stash(row) => row < vm.stash.len(),
            BuildRow::Socket(index) => index < vm.sockets.len(),
        };
        let display = if shown { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        let wanted = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(wanted);
    }
    for (indent, mut node) in &mut indents {
        let depth = vm.sockets.get(indent.0).map_or(0, |socket| socket.depth);
        let width = px(depth as f32 * 22.0);
        if node.width != width {
            node.width = width;
        }
    }
    for (text, mut value) in &mut texts {
        let next = match *text {
            BuildText::DetailTitle => match vm.shown {
                Some(Subject::Upgrade(upgrade)) => upgrade_name(&strings, upgrade),
                Some(Subject::Utility(utility)) => utility_name(&strings, utility),
                None => strings.text("gun_building.detail_none"),
            },
            BuildText::Detail => match vm.shown {
                Some(Subject::Upgrade(upgrade)) => {
                    strings.text(&format!("upgrade.{}.description", upgrade.key()))
                }
                Some(Subject::Utility(utility)) => {
                    strings.text(&format!("utility.{}.description", utility.key()))
                }
                None if vm.view == BuildView::Gun => strings.text("gun_building.hint"),
                None => strings.text("gun_building.utility_detail"),
            },
            BuildText::Energy => match vm.view {
                BuildView::Gun => strings.plain(
                    "gun_building.energy",
                    &[("energy", number(vm.energy)), ("budget", number(vm.budget))],
                ),
                BuildView::Utilities(_) => strings.text("gun_building.utility_hint"),
            },
            BuildText::EnergyOver if vm.view == BuildView::Gun && vm.energy > vm.budget => {
                strings.text("gun_building.energy_over")
            }
            BuildText::EnergyOver => String::new(),
            BuildText::SocketOver(row) => match vm.sockets.get(row) {
                Some(SocketRow {
                    accepts: true,
                    over: Some(energy),
                    ..
                }) => strings.plain(
                    "gun_building.fit_over",
                    &[("energy", number(*energy)), ("budget", number(vm.budget))],
                ),
                _ => String::new(),
            },
            BuildText::Holding => vm.held.map_or_else(String::new, |upgrade| {
                strings.plain(
                    "gun_building.holding",
                    &[(
                        "name",
                        mrow_ui::CarbonInline::text(upgrade_name(&strings, upgrade)),
                    )],
                )
            }),
            BuildText::Fits => match vm.shown {
                Some(Subject::Upgrade(upgrade)) => fits_line(&strings, upgrade),
                Some(Subject::Utility(utility)) => utility_kind(&strings, utility),
                None => String::new(),
            },
            BuildText::UtilityLabel(row) => match vm.utilities.get(row) {
                Some((utility, true)) => {
                    let name = mrow_ui::CarbonInline::text(utility_name(&strings, *utility));
                    strings.plain("gun_building.fitted", &[("name", name)])
                }
                Some((utility, false)) => utility_name(&strings, *utility),
                None => String::new(),
            },
            BuildText::StashLabel(row) => vm.stash.get(row).map_or_else(String::new, |row| {
                strings.plain(
                    "gun_building.stash_item",
                    &[
                        (
                            "name",
                            mrow_ui::CarbonInline::text(upgrade_name(&strings, row.upgrade)),
                        ),
                        ("count", number(row.count as u32)),
                    ],
                )
            }),
            BuildText::SocketName(row) => vm
                .sockets
                .get(row)
                .map_or_else(String::new, |socket| socket_name(&strings, socket.socket)),
            BuildText::SocketLabel(row) => match vm.sockets.get(row) {
                Some(SocketRow {
                    fitted: Some(upgrade),
                    ..
                }) => upgrade_name(&strings, *upgrade),
                Some(socket) if socket.accepts => strings.text("gun_building.fit_here"),
                _ => strings.text("gun_building.empty"),
            },
        };
        if value.0 != next {
            value.0 = next;
        }
    }
}

/// "Fits: On hit, Trail · Railgun only" for an upgrade.
pub(crate) fn fits_line(strings: &CarbonStrings, upgrade: Upgrade) -> String {
    let sockets: Vec<String> = upgrade
        .fits()
        .iter()
        .map(|socket| socket_name(strings, *socket))
        .collect();
    let mut line = strings.plain(
        "gun_building.fits",
        &[("sockets", mrow_ui::CarbonInline::text(sockets.join(", ")))],
    );
    if let Some(only) = upgrade.only() {
        let turret = strings.text(&format!("garage.turret.{}", only.key()));
        line.push_str(&strings.plain(
            "gun_building.only",
            &[("turret", mrow_ui::CarbonInline::text(turret))],
        ));
    }
    line
}
