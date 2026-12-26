//! The guide along the roads to the nearest town, farm, gas station or
//! forecast station, or to where the cargo goes (`deliveries.rs`): the player cycles the kind with one key, the way is searched on a background
//! thread (`terrain/roads/way.rs`), and arrows on the road show it ahead of
//! the car. It is searched again when the car strays. In a race the arrows
//! show the course instead.

use bevy::{
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mrow_core::state::AppState;

use crate::{
    GameMode, GameplaySet,
    camera::GameplayCamera,
    car::Car,
    controls::{ActionInput, InputAction},
    deliveries::Deliveries,
    mode::racing,
    shops::{self, SoldWares},
    swamp::{Grudge, Story},
    terrain::{SiteKind, SiteMap, SummitMap, Terrain},
    ui_stack::UiStack,
    utilities::Utilities,
    visits::Visits,
    weapons::Loadout,
    weather::Weather,
};

/// Seconds after the last key press before searching, so cycling through
/// the kinds does not start a search for each.
const SETTLE: f32 = 0.4;
/// Straying this far from the way searches it again, at most this often.
const STRAY: f32 = 70.0;
const RETRY: f32 = 4.0;
/// Arrows shown, their spacing along the way, and how far ahead of the car
/// the first one is, in metres.
const ARROWS: usize = 22;
const SPACING: f32 = 8.0;
const CLEARANCE: f32 = 9.0;
/// Height of the arrows over the road, and over the grass beside it.
const LIFT: f32 = 0.25;
const GRASS_LIFT: f32 = 0.9;
/// A jump in the way longer than this, through a farm's yard or a gas
/// station, gets no arrows.
const GAP: f32 = 20.0;
/// How far along the way the guide looks to tell whether it lies behind the
/// player, in metres, and the cosines to the camera's view at which it starts
/// and stops saying so.
const GLANCE: f32 = 25.0;
const BEHIND: f32 = -0.35;
const AHEAD: f32 = 0.1;

/// Where the guide can lead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    /// The nearest place of a kind.
    Nearest(SiteKind),
    /// Where the cargo on board goes.
    Delivery,
    /// Where the raider with the ghost's engine holds out (`swamp.rs`).
    Grudge,
}

/// Where the player wants to go and what the guide is doing about it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Navigation {
    pub target: Option<Goal>,
    pub state: GuideState,
}

impl Navigation {
    /// On a way to `goal` already found.
    pub(crate) fn following(goal: Goal) -> Self {
        Self {
            target: Some(goal),
            state: GuideState::Guiding,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GuideState {
    #[default]
    Searching,
    Guiding,
    /// Guiding, with the arrows out of sight behind the camera.
    Behind,
    /// No road leads to such a place.
    NoWay,
}

/// Where the way that is followed ends.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Destination(pub Option<Vec3>);

/// The way being followed and the search for a new one.
#[derive(Resource, Default)]
pub(crate) struct Guide {
    /// Points on the road, and each one's distance along the way.
    way: Vec<Vec3>,
    along: Vec<f32>,
    /// The point nearest the car.
    nearest: usize,
    search: Option<Task<Option<Vec<Vec3>>>>,
    /// Seconds until a search may start.
    wait: f32,
    wanted: bool,
}

impl Guide {
    /// Follows `way`, which the player did not ask for.
    pub(crate) fn lead(&mut self, way: Vec<Vec3>) {
        *self = default();
        self.take(way);
    }

    fn take(&mut self, way: Vec<Vec3>) {
        self.way = way;
        self.nearest = 0;
        let mut total = 0.0;
        self.along = (0..self.way.len())
            .map(|index| {
                if index > 0 {
                    total += self.way[index].distance(self.way[index - 1]);
                }
                total
            })
            .collect();
    }

    /// Finds the point of the way nearest `at` and returns how far off it
    /// is.
    pub(crate) fn follow(&mut self, at: Vec2) -> f32 {
        let distance = |index: usize| self.way[index].xz().distance_squared(at);
        let closest = |range: std::ops::Range<usize>| {
            range.min_by(|a, b| distance(*a).total_cmp(&distance(*b)))
        };
        // Near the last point first, so a way that passes the same spot
        // twice is followed in order.
        let last = self.way.len();
        let window = self.nearest.saturating_sub(10)..(self.nearest + 60).min(last);
        let mut nearest = closest(window).unwrap_or(0);
        if last > 0 && distance(nearest) > 30.0 * 30.0 {
            nearest = closest(0..last).unwrap_or(0);
        }
        self.nearest = nearest;
        self.way
            .get(nearest)
            .map_or(f32::INFINITY, |point| point.xz().distance(at))
    }
}

/// One of the arrows on the road, by its place in the row.
#[derive(Component)]
struct GuideArrow(usize);

pub struct NavigationPlugin;

impl Plugin for NavigationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Navigation>()
            .init_resource::<Guide>()
            .init_resource::<Destination>()
            .add_systems(OnEnter(AppState::InGame), start_guide)
            .add_systems(
                Update,
                (
                    choose_target.in_set(GameplaySet::Input).run_if(not(racing)),
                    (
                        (search_way, follow_way, tell_destination).run_if(not(racing)),
                        place_arrows,
                    )
                        .chain()
                        .in_set(GameplaySet::Simulation),
                )
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// A flat arrowhead on the ground pointing to -Z, about the road's lane wide.
fn chevron() -> Mesh {
    let outline = [
        [0.0, 0.0, -1.2],
        [1.5, 0.0, 0.5],
        [1.5, 0.0, 1.4],
        [0.0, 0.0, -0.3],
        [-1.5, 0.0, 1.4],
        [-1.5, 0.0, 0.5],
    ];
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, outline.to_vec())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 6])
        .with_inserted_indices(Indices::U32(vec![0, 3, 1, 1, 3, 2, 0, 5, 3, 5, 4, 3]))
}

fn start_guide(
    mut commands: Commands,
    deliveries: Res<Deliveries>,
    mut navigation: ResMut<Navigation>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Cargo in a loaded game is still to be brought to its place.
    let target = deliveries.haul.map(|_| Goal::Delivery);
    *navigation = Navigation {
        target,
        ..default()
    };
    commands.insert_resource(Guide {
        wanted: target.is_some(),
        ..default()
    });
    let mesh = meshes.add(chevron());
    let material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.1, 0.75, 1.0),
        unlit: true,
        cull_mode: None,
        ..default()
    });
    for index in 0..ARROWS {
        commands.spawn((
            Name::new("Guide arrow"),
            GuideArrow(index),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    }
}

/// The region of the raider the ghost has a grudge against.
fn grudge(story: &Story) -> Option<IVec2> {
    match story.errand?.grudge {
        Grudge::Hunted { region, .. } => Some(region),
        _ => None,
    }
}

/// Each press goes on to the next kind of place, then off. The cargo's place
/// comes first, then that of the ghost's grudge.
fn choose_target(
    input: ActionInput,
    ui: Res<UiStack>,
    (deliveries, story): (Res<Deliveries>, Res<Story>),
    mut navigation: ResMut<Navigation>,
    mut guide: ResMut<Guide>,
) {
    if !ui.is_empty() || input.typing() || !input.just_pressed(InputAction::Navigate) {
        return;
    }
    let target = match navigation.target {
        None if deliveries.haul.is_some() => Some(Goal::Delivery),
        None | Some(Goal::Delivery) if grudge(&story).is_some() => Some(Goal::Grudge),
        None | Some(Goal::Delivery | Goal::Grudge) => Some(Goal::Nearest(SiteKind::Warehouse)),
        Some(Goal::Nearest(kind)) => match kind {
            SiteKind::Warehouse | SiteKind::Town => Some(SiteKind::Farm),
            SiteKind::Farm => Some(SiteKind::GasStation),
            SiteKind::GasStation => Some(SiteKind::Station),
            SiteKind::Station => None,
        }
        .map(Goal::Nearest),
    };
    *navigation = Navigation {
        target,
        state: GuideState::Searching,
    };
    *guide = Guide {
        wait: SETTLE,
        wanted: target.is_some(),
        ..default()
    };
}

/// Starts a wanted search and takes the way it finds. Places with nothing
/// left to sell, dry gas stations, and the one the car is in, are passed over.
#[allow(clippy::too_many_arguments)]
fn search_way(
    time: Res<Time>,
    terrain: Res<Terrain>,
    mode: Res<GameMode>,
    sold: Res<SoldWares>,
    utilities: Res<Utilities>,
    loadout: Res<Loadout>,
    (visits, weather, deliveries, story): (Res<Visits>, Res<Weather>, Res<Deliveries>, Res<Story>),
    cars: Query<&Transform, With<Car>>,
    mut navigation: ResMut<Navigation>,
    mut guide: ResMut<Guide>,
) {
    let Some(goal) = navigation.target else {
        return;
    };
    guide.wait -= time.delta_secs();
    if let Some(task) = &mut guide.search {
        let Some(found) = block_on(poll_once(task)) else {
            return;
        };
        guide.search = None;
        let state = if found.is_some() {
            GuideState::Guiding
        } else {
            GuideState::NoWay
        };
        navigation.set_if_neq(Navigation {
            target: Some(goal),
            state,
        });
        guide.take(found.unwrap_or_default());
        return;
    }
    let Ok(car) = cars.single() else {
        return;
    };
    if !guide.wanted || guide.wait > 0.0 {
        return;
    }
    guide.wanted = false;
    guide.wait = RETRY;
    let from = car.translation.xz();
    let seed = terrain.seed;
    let height = terrain.height.clone();
    let trade = mode.has_trade();
    let (visits, today) = (visits.clone(), weather.today());
    let wanted = match goal {
        Goal::Grudge => grudge(&story),
        _ => deliveries.haul.map(|haul| haul.job.region),
    };
    let (sold, utilities, loadout) = (sold.clone(), utilities.clone(), loadout.clone());
    guide.search = Some(AsyncComputeTaskPool::get().spawn(async move {
        let here = height
            .place_at(from)
            .filter(|site| shops::inside(site, from))
            .map(|site| match site.kind {
                SiteKind::Station => SummitMap::cell_of(site.center),
                _ => SiteMap::region_of(site.center),
            });
        height.roads.way(
            from,
            goal == Goal::Nearest(SiteKind::Station),
            |region, site| {
                let Goal::Nearest(kind) = goal else {
                    return wanted == Some(region) && site.kind != SiteKind::Station;
                };
                site.kind.trades_as() == kind
                    && here != Some(region)
                    && !(kind == SiteKind::GasStation && visits.dry(region, 0, today))
                    && !(trade && shops::sold_out(seed, region, kind, &sold, &utilities, &loadout))
            },
            &height,
        )
    }));
}

/// Keeps track of where along the way the car is, searches again when it
/// strays, and ends the guide on arrival.
fn follow_way(
    terrain: Res<Terrain>,
    cars: Query<&Transform, With<Car>>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    mut navigation: ResMut<Navigation>,
    mut guide: ResMut<Guide>,
) {
    let (Ok(car), Ok(camera)) = (cars.single(), cameras.single()) else {
        return;
    };
    let at = car.translation.xz();
    let Some(&end) = guide.way.last() else {
        return;
    };
    let arrived = terrain
        .height
        .place_at(end.xz())
        .is_some_and(|site| shops::inside(&site, at));
    if arrived {
        *navigation = default();
        *guide = default();
        return;
    }
    let strayed = guide.follow(at) > STRAY;
    let (nearest, last) = (guide.nearest, guide.way.len());
    guide.wanted |= strayed && guide.search.is_none();

    let glance = guide.along[nearest] + GLANCE;
    let ahead = guide.along.partition_point(|along| *along < glance);
    let target = guide.way[ahead.min(last - 1)].xz();
    let heading = camera.forward().xz().normalize_or_zero();
    let facing = (target - at).normalize_or_zero().dot(heading);
    let state = match navigation.state {
        GuideState::Guiding if facing < BEHIND => GuideState::Behind,
        GuideState::Behind if facing > AHEAD => GuideState::Guiding,
        state => state,
    };
    let target = navigation.target;
    navigation.set_if_neq(Navigation { target, state });
}

fn tell_destination(guide: Res<Guide>, mut destination: ResMut<Destination>) {
    destination.set_if_neq(Destination(guide.way.last().copied()));
}

/// Lays the arrows at fixed spots along the way ahead of the car. Off the
/// road, a row first leads over to it.
fn place_arrows(
    terrain: Res<Terrain>,
    guide: Res<Guide>,
    cars: Query<&Transform, (With<Car>, Without<GuideArrow>)>,
    mut arrows: Query<(&GuideArrow, &mut Transform, &mut Visibility), Without<Car>>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let mut spots: Vec<(Vec3, Vec3)> = Vec::with_capacity(ARROWS);
    if let (Some(&near), Some(&start)) =
        (guide.way.get(guide.nearest), guide.along.get(guide.nearest))
    {
        let over = near.xz() - car.translation.xz();
        let away = over.length();
        if away > CLEARANCE * 1.5 {
            let direction = over / away;
            let mut step = away % SPACING;
            while step < away - 4.0 && spots.len() < ARROWS / 2 {
                if step > CLEARANCE {
                    let at = car.translation.xz() + direction * step;
                    let ground = |p: Vec2| terrain.height.height(p.x, p.y);
                    let ahead = at + direction;
                    let here = ground(at);
                    let rise = ground(ahead) - here;
                    spots.push((
                        at.extend(here + GRASS_LIFT).xzy(),
                        direction.extend(rise).xzy(),
                    ));
                }
                step += SPACING;
            }
        }
        let first = if away > CLEARANCE * 1.5 {
            start
        } else {
            start + CLEARANCE
        };
        let mut mark = (first / SPACING).ceil() * SPACING;
        let mut index = guide.nearest;
        while spots.len() < ARROWS && index + 1 < guide.way.len() {
            let (a, b) = (guide.along[index], guide.along[index + 1]);
            if mark > b {
                index += 1;
                continue;
            }
            let (from, to) = (guide.way[index], guide.way[index + 1]);
            if b - a < GAP && b > a {
                let at = from.lerp(to, ((mark - a) / (b - a)).clamp(0.0, 1.0));
                spots.push((at + Vec3::Y * LIFT, to - from));
            }
            mark += SPACING;
        }
    }
    for (arrow, mut transform, mut visibility) in &mut arrows {
        let Some((at, direction)) = spots.get(arrow.0) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        // The far end of the row tapers off.
        let left = (spots.len() - arrow.0) as f32;
        let next = Transform::from_translation(*at)
            .looking_to(*direction, Vec3::Y)
            .with_scale(Vec3::splat((left / 6.0).clamp(0.3, 1.0)));
        transform.set_if_neq(next);
        visibility.set_if_neq(Visibility::Inherited);
    }
}
