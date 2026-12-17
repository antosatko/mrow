//! The garage's ViewModel: the chosen vehicle's stat levels, ranges, points
//! and characteristics derived from the `GameSetup`, the first turret from
//! the `Loadout`, the rules of the drive, and their projection. Observers
//! change the setup; projection syncs every label and slider.

use bevy::{
    prelude::*,
    ui_widgets::{Activate, SliderRange, SliderValue, ValueChange},
};
use mrow_ui::{CarbonInline, CarbonStrings, CarbonTab, CarbonText};

use crate::shop::utility_kind;
use mrow_core::state::AppState;
use mrow_gameplay::{
    GameMode, GameSetup, GameStartMode, Threat,
    settings::PlayerSettings,
    utilities::{StarterUtility, Utility},
    vehicle::{MAX_LEVEL, Stat, VehicleBuild, VehicleModel},
    weapons::{Loadout, TurretKind},
    weather::WeatherKind,
};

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

/// A stat's level slider. Its range is the selected model's range.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct StatSlider(pub Stat);

impl Default for StatSlider {
    fn default() -> Self {
        Self(Stat::Power)
    }
}

/// Labels the projection writes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum GarageText {
    #[default]
    Points,
    Level(Stat),
    Mass,
    TopSpeed,
    Durability,
    Reactor,
    Traverse,
    Turret,
    Utility,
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
    texts: Vec<(GarageText, String)>,
}

pub(crate) const fn model_label(model: VehicleModel) -> &'static str {
    match model {
        VehicleModel::Hatchback => "garage.model.hatchback",
        VehicleModel::Rally => "garage.model.rally",
        VehicleModel::Truck => "garage.model.truck",
    }
}

const fn model_description(model: VehicleModel) -> &'static str {
    match model {
        VehicleModel::Hatchback => "garage.description.hatchback",
        VehicleModel::Rally => "garage.description.rally",
        VehicleModel::Truck => "garage.description.truck",
    }
}

pub(crate) const fn stat_label(stat: Stat) -> &'static str {
    match stat {
        Stat::Power => "garage.stat.power",
        Stat::TopSpeed => "garage.stat.top_speed",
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
        Utility::Propeller => "utility.propeller.name",
        Utility::RocketBoost => "utility.rocket-boost.name",
        Utility::RocketBurst => "utility.rocket-burst.name",
        Utility::Mines => "utility.mines.name",
        Utility::Glider => "utility.glider.name",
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

pub(crate) fn sync_garage_view_model(
    setup: Res<GameSetup>,
    loadout: Res<Loadout>,
    starter: Res<StarterUtility>,
    settings: Res<PlayerSettings>,
    strings: Res<CarbonStrings>,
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
    let build = setup.build(*mode);
    let starter = starter.for_mode(*mode);
    let turret = loadout.gun.kind;
    let spec = build.model.spec();
    let tuning = if mode.is_zen() {
        build.maxed().tuning()
    } else {
        build.tuning()
    };
    let number = |value: f32| CarbonInline::text(format!("{value:.0}"));
    let mut levels = Vec::new();
    // In a race only the points in the stats that matter there count.
    let tied_up: u8 = Stat::ALL
        .into_iter()
        .filter(|stat| mode.is_race() && !stat.drives())
        .map(|stat| build.level(stat) - spec.ranges[stat.index()].0)
        .sum();
    let points = strings.plain(
        "garage.points",
        &[
            ("left", number(f32::from(build.remaining()))),
            ("budget", number(f32::from(spec.budget - tied_up))),
        ],
    );
    let mut texts = vec![(GarageText::Points, points)];
    for stat in Stat::ALL {
        let (low, high) = spec.ranges[stat.index()];
        let level = build.level(stat);
        levels.push((stat, level, (low, high)));
        texts.push((GarageText::Level(stat), format!("{level} / {high}")));
    }
    let unit = strings.plain(&format!("hud.{}", settings.speed_unit.key()), &[]);
    texts.push((
        GarageText::Mass,
        strings.plain("garage.mass", &[("mass", number(spec.mass))]),
    ));
    texts.push((
        GarageText::TopSpeed,
        strings.plain(
            "garage.top_speed",
            &[
                (
                    "speed",
                    number(settings.speed_unit.convert(tuning.top_speed)),
                ),
                ("unit", CarbonInline::text(unit)),
            ],
        ),
    ));
    texts.push((
        GarageText::Durability,
        strings.plain("garage.durability", &[("value", number(tuning.durability))]),
    ));
    let weapons = build.weapon_tuning();
    texts.push((
        GarageText::Reactor,
        strings.plain(
            "garage.reactor",
            &[
                ("energy", number(weapons.energy)),
                ("recharge", number(weapons.recharge)),
            ],
        ),
    ));
    texts.push((
        GarageText::Traverse,
        strings.plain(
            "garage.traverse",
            &[
                ("speed", number(weapons.traverse.to_degrees())),
                ("accuracy", number(100.0 / weapons.accuracy)),
            ],
        ),
    ));
    let spec = turret.spec();
    let per_minute = 60.0 / spec.interval;
    texts.push((
        GarageText::Turret,
        strings.plain(
            "garage.turret_stats",
            &[
                ("rate", number(per_minute)),
                ("damage", number(spec.damage * f32::from(spec.pellets))),
                ("range", number(turret.range())),
            ],
        ),
    ));
    let description = format!("utility.{}.description", starter.key());
    texts.push((
        GarageText::Utility,
        format!(
            "{}. {}",
            utility_kind(&strings, starter),
            strings.text(&description)
        ),
    ));
    view_model.set_if_neq(GarageViewModel {
        model: build.model,
        turret,
        utility: starter,
        threat: setup.rules.threat,
        weather: setup.rules.weather,
        levels,
        texts,
    });
}

#[allow(clippy::type_complexity)]
pub(crate) fn garage_projection(
    mut commands: Commands,
    view_model: Res<GarageViewModel>,
    added: Query<
        (),
        Or<(
            Added<GarageText>,
            Added<ModelTab>,
            Added<TurretTab>,
            Added<UtilityTab>,
            Added<WeatherTab>,
        )>,
    >,
    mut tabs: Query<(
        &mut CarbonTab,
        Option<&ModelTab>,
        Option<&TurretTab>,
        Option<&UtilityTab>,
        Option<&ThreatTab>,
        Option<&WeatherTab>,
    )>,
    mut descriptions: Query<&mut CarbonText, (With<ModelDescription>, Without<TurretDescription>)>,
    mut turret_descriptions: Query<
        &mut CarbonText,
        (With<TurretDescription>, Without<ModelDescription>),
    >,
    sliders: Query<(Entity, &StatSlider, &SliderValue, &SliderRange)>,
    mut texts: Query<(&GarageText, &mut Text)>,
) {
    // Sliders are checked every frame: a drag past what the budget allows
    // leaves the build unchanged, and the slider must snap back.
    for (entity, slider, value, range) in &sliders {
        let Some((_, level, (low, high))) = view_model
            .levels
            .iter()
            .find(|(stat, _, _)| *stat == slider.0)
        else {
            continue;
        };
        let wanted_range = SliderRange::new(f32::from(*low), f32::from(*high));
        if *range != wanted_range {
            commands.entity(entity).insert(wanted_range);
        }
        if value.0 != f32::from(*level) {
            commands
                .entity(entity)
                .insert(SliderValue(f32::from(*level)));
        }
    }
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    for (mut carbon_tab, model, turret, utility, threat, weather) in &mut tabs {
        let selected = model.is_some_and(|tab| tab.0 == view_model.model)
            || turret.is_some_and(|tab| tab.0 == view_model.turret)
            || utility.is_some_and(|tab| tab.0 == view_model.utility)
            || threat.is_some_and(|tab| tab.0 == view_model.threat)
            || weather.is_some_and(|tab| tab.0 == view_model.weather);
        if carbon_tab.selected != selected {
            carbon_tab.selected = selected;
        }
    }
    for mut text in &mut descriptions {
        let key = model_description(view_model.model);
        if text.0 != key {
            text.0 = key;
        }
    }
    for mut text in &mut turret_descriptions {
        let key = turret_description(view_model.turret);
        if text.0 != key {
            text.0 = key;
        }
    }
    for (kind, mut text) in &mut texts {
        if let Some((_, value)) = view_model.texts.iter().find(|(text, _)| text == kind)
            && text.0 != *value
        {
            text.0.clone_from(value);
        }
    }
}

pub(crate) fn choose_model(
    activate: On<Activate>,
    tabs: Query<&ModelTab>,
    mode: Res<GameMode>,
    mut setup: ResMut<GameSetup>,
) {
    if let Ok(tab) = tabs.get(activate.entity)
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

/// Moves a stat toward the slider's level, one point at a time, as far as
/// the range and budget allow.
pub(crate) fn slide_stat(
    change: On<ValueChange<f32>>,
    sliders: Query<&StatSlider>,
    mode: Res<GameMode>,
    mut setup: ResMut<GameSetup>,
) {
    let Ok(slider) = sliders.get(change.source) else {
        return;
    };
    if !change.value.is_finite() {
        return;
    }
    let target = change.value.round().clamp(1.0, f32::from(MAX_LEVEL)) as u8;
    let mut next = *setup.build(*mode);
    loop {
        let level = next.level(slider.0);
        let delta = match target.cmp(&level) {
            std::cmp::Ordering::Greater => 1,
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => break,
        };
        if !next.adjust(slider.0, delta) {
            break;
        }
    }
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
