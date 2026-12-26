//! The garage's ViewModel: which page shows, the chosen vehicle's stat
//! levels, ranges and what they come to, derived from the `GameSetup`, the
//! first turret from the `Loadout`, the rules of the drive, and their
//! projection. Observers change the setup; projection syncs every label.

use bevy::{picking::events::PointerClick, prelude::*, ui_widgets::Activate};
use mrow_ui::{
    CarbonInline, CarbonReferenceIndex, CarbonReveal, CarbonRichLabel, CarbonRichText,
    CarbonStatus, CarbonStrings, CarbonTab, CarbonTheme,
};

use crate::{shop::utility_kind, strings::number};
use mrow_core::state::AppState;
use mrow_gameplay::{
    GameMode, GameSetup, GameStartMode, Threat,
    settings::PlayerSettings,
    utilities::{StarterUtility, Utility},
    vehicle::{Stat, VehicleBuild, VehicleModel},
    weapons::{Loadout, TurretKind},
    weather::WeatherKind,
};

/// The garage's pages, beside the car.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum GaragePage {
    /// The points to spend.
    #[default]
    Stats,
    Gun,
    Utility,
    /// Enemies and weather.
    Drive,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct ShownPage(pub GaragePage);

/// A tab showing a page.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct PageTab(pub GaragePage);

/// A page, out of the layout while another shows.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct Page(pub GaragePage);

/// A tab choosing a vehicle model.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct ModelTab(pub VehicleModel);

impl Default for ModelTab {
    fn default() -> Self {
        Self(VehicleModel::default())
    }
}

/// The selected model's description.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct ModelDescription;

/// A tab choosing the turret on the first mount.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct TurretTab(pub TurretKind);

/// The selected turret's description.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct TurretDescription;

/// A tab choosing the utility the drive starts with.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct UtilityTab(pub Utility);

/// A tab choosing how hard enemies press.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct ThreatTab(pub Threat);

/// A tab choosing the weather, or that it changes.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct WeatherTab(pub Option<WeatherKind>);

/// One step of a stat's bar: the level it stands for. Clicking it sets the
/// stat to that level.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct StatPip {
    pub stat: Stat,
    pub level: u8,
}

impl Default for StatPip {
    fn default() -> Self {
        Self {
            stat: Stat::Power,
            level: 1,
        }
    }
}

/// Rich lines the projection writes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum GarageText {
    #[default]
    Points,
    /// What a stat's level comes to on this car.
    Effect(Stat),
    Rate,
    Damage,
    Range,
    /// Where the utility goes and how it is worked.
    UtilityKind,
    UtilityBody,
}

/// Raises or lowers a stat by one level.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct StatButton {
    pub stat: Stat,
    pub delta: i8,
}

impl Default for StatButton {
    fn default() -> Self {
        Self {
            stat: Stat::Power,
            delta: 1,
        }
    }
}

/// Display-only garage values.
#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct GarageViewModel {
    model: VehicleModel,
    turret: TurretKind,
    utility: Utility,
    threat: Threat,
    weather: Option<WeatherKind>,
    /// Each stat's level and the model's range for it.
    levels: Vec<(Stat, u8, (u8, u8))>,
    lines: Vec<(GarageText, CarbonRichText)>,
}

pub(crate) const fn model_label(model: VehicleModel) -> &'static str {
    match model {
        VehicleModel::Hatchback => "garage.model.hatchback",
        VehicleModel::Rally => "garage.model.rally",
        VehicleModel::Truck => "garage.model.truck",
        VehicleModel::Buggy => "garage.model.buggy",
    }
}

const fn model_description(model: VehicleModel) -> &'static str {
    match model {
        VehicleModel::Hatchback => "garage.description.hatchback",
        VehicleModel::Rally => "garage.description.rally",
        VehicleModel::Truck => "garage.description.truck",
        VehicleModel::Buggy => "garage.description.buggy",
    }
}

pub(crate) const fn stat_label(stat: Stat) -> &'static str {
    match stat {
        Stat::Power => "garage.stat.power",
        Stat::TopSpeed => "garage.stat.top-speed",
        Stat::Grip => "garage.stat.grip",
        Stat::Handling => "garage.stat.handling",
        Stat::Armor => "garage.stat.armor",
        Stat::Energy => "garage.stat.energy",
        Stat::Gunnery => "garage.stat.gunnery",
    }
}

pub(crate) const fn turret_label(kind: TurretKind) -> &'static str {
    match kind {
        TurretKind::MachineGun => "garage.turret.machine-gun",
        TurretKind::Cannon => "garage.turret.cannon",
        TurretKind::Scattergun => "garage.turret.scattergun",
        TurretKind::Railgun => "garage.turret.railgun",
        TurretKind::Mortar => "garage.turret.mortar",
    }
}

/// Strings key of a utility's name.
pub(crate) const fn utility_label(utility: Utility) -> &'static str {
    match utility {
        Utility::FloatRing => "utility.float-ring.name",
        Utility::Suction => "utility.suction.name",
        Utility::Shield => "utility.shield.name",
        Utility::Battery => "utility.battery.name",
        Utility::Gyro => "utility.gyro.name",
        Utility::PointDefense => "utility.point-defense.name",
        Utility::Springs => "utility.springs.name",
        Utility::RamPlate => "utility.ram-plate.name",
        Utility::Pulse => "utility.pulse.name",
        Utility::LuckyCat => "utility.lucky-cat.name",
        Utility::Transmitter => "utility.transmitter.name",
        Utility::DrownedLamp => "utility.drowned-lamp.name",
        Utility::Winch => "utility.winch.name",
        Utility::Propeller => "utility.propeller.name",
        Utility::RocketBoost => "utility.rocket-boost.name",
        Utility::RocketBurst => "utility.rocket-burst.name",
        Utility::Mines => "utility.mines.name",
        Utility::Glider => "utility.glider.name",
        Utility::RepairKit => "utility.repair-kit.name",
    }
}

const fn turret_description(kind: TurretKind) -> &'static str {
    match kind {
        TurretKind::MachineGun => "garage.turret_description.machine-gun",
        TurretKind::Cannon => "garage.turret_description.cannon",
        TurretKind::Scattergun => "garage.turret_description.scattergun",
        TurretKind::Railgun => "garage.turret_description.railgun",
        TurretKind::Mortar => "garage.turret_description.mortar",
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_garage_view_model(
    setup: Res<GameSetup>,
    loadout: Res<Loadout>,
    starter: Res<StarterUtility>,
    settings: Res<PlayerSettings>,
    strings: Res<CarbonStrings>,
    index: Res<CarbonReferenceIndex>,
    reveal: Res<CarbonReveal>,
    mode: Res<GameMode>,
    mut view_model: ResMut<GarageViewModel>,
) {
    if !setup.is_changed()
        && !mode.is_changed()
        && !loadout.is_changed()
        && !starter.is_changed()
        && !settings.is_changed()
        && !strings.is_changed()
    {
        return;
    }
    let rich = |key: &str, args: &[(&str, CarbonInline)]| strings.rich(key, &index, &reveal, args);
    let build = setup.build(*mode);
    let starter = starter.for_mode(*mode);
    let turret = loadout.gun.kind;
    let spec = build.model.spec();
    // In a race only the points in the stats that matter there count.
    let tied_up: u8 = Stat::ALL
        .into_iter()
        .filter(|stat| mode.is_race() && !stat.drives())
        .map(|stat| build.level(stat) - spec.ranges[stat.index()].0)
        .sum();
    let left = build.remaining();
    let points = rich(
        if left > 0 {
            "garage.points"
        } else {
            "garage.points_spent"
        },
        &[
            (
                "left",
                CarbonInline::Status(left.to_string(), CarbonStatus::Positive),
            ),
            ("budget", number(spec.budget - tied_up)),
        ],
    );
    let gun = turret.spec();
    let emphasis =
        |value: f32| CarbonRichText(vec![CarbonInline::emphasis(&format!("{value:.0}"))]);
    let mut lines = vec![
        (GarageText::Points, points),
        (GarageText::Rate, emphasis(60.0 / gun.interval)),
        (
            GarageText::Damage,
            emphasis(gun.damage * f32::from(gun.pellets)),
        ),
        (GarageText::Range, emphasis(turret.range())),
        (
            GarageText::UtilityKind,
            CarbonRichText(utility_kind(&strings, starter)),
        ),
        (
            GarageText::UtilityBody,
            rich(&format!("utility.{}.description", starter.key()), &[]),
        ),
    ];
    lines.extend(Stat::ALL.map(|stat| {
        let key = format!("garage.effect.{}", stat.key());
        let line = rich(&key, &effect(build, stat, &settings, &strings));
        (GarageText::Effect(stat), line)
    }));
    view_model.set_if_neq(GarageViewModel {
        model: build.model,
        turret,
        utility: starter,
        threat: setup.rules.threat,
        weather: setup.rules.weather,
        levels: Stat::ALL
            .map(|stat| (stat, build.level(stat), spec.ranges[stat.index()]))
            .into(),
        lines,
    });
}

/// What a stat's level comes to on this car, as arguments of its line.
fn effect(
    build: &VehicleBuild,
    stat: Stat,
    settings: &PlayerSettings,
    strings: &CarbonStrings,
) -> Vec<(&'static str, CarbonInline)> {
    const GRAVITY: f32 = 9.81;
    let tuning = build.tuning();
    let weapons = build.weapon_tuning();
    let whole = |value: f32| number(format!("{value:.0}"));
    let tenths = |value: f32| number(format!("{value:.2}"));
    match stat {
        Stat::Power => vec![("value", tenths(tuning.engine_force / tuning.mass / GRAVITY))],
        Stat::TopSpeed => {
            let unit = strings.plain(&format!("hud.{}", settings.speed_unit.key()), &[]);
            vec![
                (
                    "value",
                    whole(settings.speed_unit.convert(tuning.top_speed)),
                ),
                ("unit", CarbonInline::text(unit)),
            ]
        }
        Stat::Grip => vec![("value", tenths(tuning.friction))],
        Stat::Handling => vec![("value", whole(tuning.steering * 100.0))],
        Stat::Armor => vec![("value", whole(tuning.durability))],
        Stat::Energy => vec![
            ("value", whole(weapons.energy)),
            ("recharge", whole(weapons.recharge)),
        ],
        Stat::Gunnery => vec![("value", whole(weapons.traverse.to_degrees()))],
    }
}

type Tabs = (
    &'static mut CarbonTab,
    Option<&'static ModelTab>,
    Option<&'static TurretTab>,
    Option<&'static UtilityTab>,
    Option<&'static ThreatTab>,
    Option<&'static WeatherTab>,
    Option<&'static PageTab>,
);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn garage_projection(
    view_model: Res<GarageViewModel>,
    shown: Res<ShownPage>,
    theme: Res<CarbonTheme>,
    added: Query<(), Or<(Added<GarageText>, Added<ModelTab>)>>,
    mut tabs: Query<Tabs>,
    mut pages: Query<(&Page, &mut Node, &mut Visibility)>,
    mut descriptions: Query<
        &mut CarbonRichLabel,
        (With<ModelDescription>, Without<TurretDescription>),
    >,
    mut turret_descriptions: Query<
        &mut CarbonRichLabel,
        (With<TurretDescription>, Without<ModelDescription>),
    >,
    mut pips: Query<(&StatPip, &mut BackgroundColor)>,
    mut lines: Query<(&GarageText, &mut CarbonRichText)>,
) {
    if !view_model.is_changed() && !shown.is_changed() && added.is_empty() {
        return;
    }
    let vm = &*view_model;
    for (mut carbon_tab, model, turret, utility, threat, weather, page) in &mut tabs {
        let selected = model.is_some_and(|tab| tab.0 == vm.model)
            || turret.is_some_and(|tab| tab.0 == vm.turret)
            || utility.is_some_and(|tab| tab.0 == vm.utility)
            || threat.is_some_and(|tab| tab.0 == vm.threat)
            || weather.is_some_and(|tab| tab.0 == vm.weather)
            || page.is_some_and(|tab| tab.0 == shown.0);
        carbon_tab.set_if_neq(CarbonTab { selected });
    }
    for (page, mut node, mut visibility) in &mut pages {
        let (display, visible) = if page.0 == shown.0 {
            (Display::Flex, Visibility::Inherited)
        } else {
            (Display::None, Visibility::Hidden)
        };
        if node.display != display {
            node.display = display;
        }
        visibility.set_if_neq(visible);
    }
    for mut label in &mut descriptions {
        label.set_if_neq(CarbonRichLabel(model_description(vm.model)));
    }
    for mut label in &mut turret_descriptions {
        label.set_if_neq(CarbonRichLabel(turret_description(vm.turret)));
    }
    for (pip, mut background) in &mut pips {
        let Some((_, level, (low, high))) = vm.levels.iter().find(|(stat, _, _)| *stat == pip.stat)
        else {
            continue;
        };
        background.set_if_neq(BackgroundColor(if pip.level <= *low {
            theme.quiet
        } else if pip.level <= *level {
            theme.accent
        } else if pip.level <= *high {
            theme.line
        } else {
            // This car never gets there.
            theme.surface_deep.with_alpha(0.45)
        }));
    }
    for (kind, mut line) in &mut lines {
        if let Some((_, value)) = vm.lines.iter().find(|(text, _)| text == kind)
            && *line != *value
        {
            line.clone_from(value);
        }
    }
}

/// Opens the garage on the first page `mode` has.
pub(crate) fn reset_page(mode: Res<GameMode>, mut shown: ResMut<ShownPage>) {
    shown.0 = if mode.is_zen() {
        GaragePage::Utility
    } else {
        GaragePage::Stats
    };
}

pub(crate) fn show_page(
    activate: On<Activate>,
    tabs: Query<&PageTab>,
    mut shown: ResMut<ShownPage>,
) {
    if let Ok(tab) = tabs.get(activate.entity) {
        shown.0 = tab.0;
    }
}

pub(crate) fn choose_model(
    activate: On<Activate>,
    tabs: Query<&ModelTab>,
    mode: Res<GameMode>,
    mut setup: ResMut<GameSetup>,
) {
    if let Ok(tab) = tabs.get(activate.entity)
        && mode.starter().is_none()
        && setup.build(*mode).model != tab.0
    {
        *setup.build_mut(*mode) = VehicleBuild::stock(tab.0);
    }
}

pub(crate) fn choose_threat(
    activate: On<Activate>,
    tabs: Query<&ThreatTab>,
    mut setup: ResMut<GameSetup>,
) {
    if let Ok(tab) = tabs.get(activate.entity) {
        setup.rules.threat = tab.0;
    }
}

pub(crate) fn choose_weather(
    activate: On<Activate>,
    tabs: Query<&WeatherTab>,
    mut setup: ResMut<GameSetup>,
) {
    if let Ok(tab) = tabs.get(activate.entity) {
        setup.rules.weather = tab.0;
    }
}

pub(crate) fn choose_turret(
    activate: On<Activate>,
    tabs: Query<&TurretTab>,
    mut loadout: ResMut<Loadout>,
) {
    if let Ok(tab) = tabs.get(activate.entity)
        && loadout.gun.kind != tab.0
    {
        *loadout = Loadout::starting(tab.0);
    }
}

pub(crate) fn choose_utility(
    activate: On<Activate>,
    tabs: Query<&UtilityTab>,
    mut starter: ResMut<StarterUtility>,
) {
    if let Ok(tab) = tabs.get(activate.entity) {
        starter.0 = tab.0;
    }
}

pub(crate) fn change_stat(
    activate: On<Activate>,
    buttons: Query<&StatButton>,
    mode: Res<GameMode>,
    mut setup: ResMut<GameSetup>,
) {
    if let Ok(button) = buttons.get(activate.entity) {
        let mut next = *setup.build(*mode);
        if next.adjust(button.stat, button.delta) {
            *setup.build_mut(*mode) = next;
        }
    }
}

/// Moves a stat toward the clicked step's level, one point at a time, as
/// far as the range and budget allow.
pub(crate) fn pick_level(
    click: On<PointerClick>,
    pips: Query<&StatPip>,
    mode: Res<GameMode>,
    mut setup: ResMut<GameSetup>,
) {
    let Ok(pip) = pips.get(click.entity) else {
        return;
    };
    let mut next = *setup.build(*mode);
    let delta = if pip.level > next.level(pip.stat) {
        1
    } else {
        -1
    };
    while next.level(pip.stat) != pip.level && next.adjust(pip.stat, delta) {}
    if next != *setup.build(*mode) {
        *setup.build_mut(*mode) = next;
    }
}

pub(crate) fn start_drive(
    _activate: On<Activate>,
    mut start_mode: ResMut<GameStartMode>,
    mut loadout: ResMut<Loadout>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    // A new run starts with only the picked turret, whatever the last
    // drive (or a loaded save) had collected.
    *loadout = Loadout::starting(loadout.gun.kind);
    *start_mode = GameStartMode::NewGame;
    next_state.set(AppState::Loading);
}
