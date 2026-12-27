//! Delivery jobs: every farm, warehouse and town has cargo for a place some
//! way down the road (`JobBoard`), taken in its shop window. Cargo suffers
//! from what the car goes through, raiders wait along the way, and what
//! arrives whole is paid in `Scrap`. `Deliveries` is saved with the game.

use std::{cell::Cell, str::SplitWhitespace};

use avian3d::prelude::*;
use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mrow_core::state::AppState;

use crate::{
    GameplaySet,
    audio::{Sfx, SoundCue},
    car::{Blow, Car, CarHit},
    console::Cheats,
    enemies::EnemyOrders,
    mode::with_trade,
    navigation::{Goal, Guide, Navigation},
    notifications::GameNotice,
    particles::{self, Burst as _},
    shops::{NearbyPlace, Scrap},
    terrain::{SiteKind, SplitMix, Terrain},
    utilities::{Utility, UtilitySlots},
};

/// How far off (m, straight) the place a job leads to is, at least, and how
/// much farther that may be.
const FAR: (f32, f32) = (900.0, 1300.0);
/// Scrap for any job, and more for each kilometre of road: well above what
/// clearing a place pays in the same time, since the cargo can be lost.
const BASE_PAY: f32 = 30.0;
const PAY_PER_KM: f32 = 35.0;
/// Shares of the way still to go at which raiders strike, and how many come
/// the first time; each time after brings one more.
const AMBUSHES: [f32; 2] = [0.65, 0.3];
const RAIDERS: usize = 2;
/// Engine force left with heavy cargo.
const LADEN: f32 = 0.7;
/// The blow of exploding fuel, as `CarHit::impact`.
const FUEL_IMPACT: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cargo {
    /// Breaks with knocks and hard landings.
    Glass,
    /// Heavy: the engine labours.
    Machinery,
    /// Blows up if shot at too often. Pays best and draws the most raiders.
    Fuel,
}

impl Cargo {
    const ALL: [Self; 3] = [Self::Glass, Self::Machinery, Self::Fuel];

    /// Its id in the strings (`cargo.<key>`) and in saves.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Glass => "glass",
            Self::Machinery => "machinery",
            Self::Fuel => "fuel",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|cargo| cargo.key() == key)
    }

    const fn worth(self) -> f32 {
        match self {
            Self::Glass => 1.0,
            Self::Machinery => 1.2,
            Self::Fuel => 2.0,
        }
    }

    const fn ambushes(self) -> usize {
        match self {
            Self::Glass | Self::Machinery => 1,
            Self::Fuel => 2,
        }
    }

    /// The share of it a blow to the car ruins, per unit of impact.
    const fn frailty(self, from: Blow) -> f32 {
        match (self, from) {
            (Self::Glass, Blow::World) => 0.045,
            (Self::Glass, Blow::Enemy) => 0.03,
            (Self::Machinery, _) => 0.008,
            (Self::Fuel, Blow::World) => 0.02,
            (Self::Fuel, Blow::Enemy) => 0.1,
        }
    }
}

/// Cargo to bring to a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Job {
    pub cargo: Cargo,
    /// The kind of place, its region, and where it trades.
    pub kind: SiteKind,
    pub(crate) region: IVec2,
    pub to: Vec2,
    /// Straight from where it was taken to there, and along the road (m).
    far: f32,
    pub road: f32,
    /// Scrap for all of it.
    pub pay: u32,
}

/// The job being done.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haul {
    pub job: Job,
    /// The share of the cargo still whole.
    pub whole: f32,
    /// Ambushes already sent.
    sprung: usize,
}

impl Haul {
    /// Scrap for what is left of it.
    pub fn pay(&self) -> u32 {
        ((self.job.pay as f32 * self.whole).round() as u32).max(1)
    }

    /// Metres left, straight there.
    pub fn left(&self, from: Vec3) -> f32 {
        self.job.to.distance(from.xz())
    }
}

#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Deliveries {
    pub haul: Option<Haul>,
    /// Jobs taken so far, so that a place has another one each time.
    taken: u32,
}

impl Deliveries {
    /// The share of the engine's force left with what the car carries.
    pub(crate) fn engine_share(&self) -> f32 {
        match &self.haul {
            Some(haul) if haul.job.cargo == Cargo::Machinery => LADEN,
            _ => 1.0,
        }
    }

    /// Its lines in a save.
    pub(crate) fn text(&self) -> String {
        let taken = match self.taken {
            0 => String::new(),
            taken => format!("jobs {taken}\n"),
        };
        let Some(Haul { job, whole, sprung }) = &self.haul else {
            return taken;
        };
        let kind = match job.kind {
            SiteKind::Farm => "farm",
            SiteKind::Town => "town",
            _ => "warehouse",
        };
        format!(
            "{taken}haul {} {kind} {} {} {} {} {} {} {} {whole} {sprung}\n",
            job.cargo.key(),
            job.region.x,
            job.region.y,
            job.to.x,
            job.to.y,
            job.far,
            job.road,
            job.pay,
        )
    }

    pub(crate) fn parse_jobs(&mut self, parts: &mut SplitWhitespace) -> Option<()> {
        self.taken = parts.next()?.parse().ok()?;
        Some(())
    }

    pub(crate) fn parse_haul(&mut self, parts: &mut SplitWhitespace) -> Option<()> {
        let cargo = Cargo::from_key(parts.next()?)?;
        let kind = match parts.next()? {
            "farm" => SiteKind::Farm,
            "town" => SiteKind::Town,
            "warehouse" => SiteKind::Warehouse,
            _ => return None,
        };
        let region = IVec2::new(parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        let mut number = || {
            let value: f32 = parts.next()?.parse().ok()?;
            value.is_finite().then_some(value)
        };
        let to = Vec2::new(number()?, number()?);
        let (far, road) = (number()?, number()?);
        let pay = parts.next()?.parse().ok()?;
        let whole: f32 = parts.next()?.parse().ok()?;
        if !(whole > 0.0 && whole <= 1.0) {
            return None;
        }
        self.haul = Some(Haul {
            job: Job {
                cargo,
                kind,
                region,
                to,
                far,
                road,
                pay,
            },
            whole,
            sprung: parts.next()?.parse().ok()?,
        });
        Some(())
    }
}

/// A job and the way there.
type Found = Option<(Job, Vec<Vec3>)>;

/// What the place the car is at, or was last, has to be taken elsewhere.
#[derive(Resource, Default)]
pub struct JobBoard {
    /// The place's region and the jobs taken when it was asked.
    asked: Option<(IVec2, u32)>,
    search: Option<Task<Found>>,
    found: Found,
}

impl JobBoard {
    pub fn offer(&self) -> Option<&Job> {
        self.found.as_ref().map(|(job, _)| job)
    }

    /// Whether the place is still being asked.
    pub fn asking(&self) -> bool {
        self.search.is_some()
    }
}

/// What the shop window asks for.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JobRequest {
    #[default]
    None,
    Take,
    /// Leave the cargo behind.
    Drop,
}

pub(crate) fn plugin(app: &mut App) {
    let running = |time: Res<Time<Physics>>| !time.is_paused();
    app.init_resource::<Deliveries>()
        .init_resource::<JobBoard>()
        .init_resource::<JobRequest>()
        .add_systems(
            OnEnter(AppState::InGame),
            |mut board: ResMut<JobBoard>, mut request: ResMut<JobRequest>| {
                *board = default();
                *request = default();
            },
        )
        .add_systems(
            Update,
            (
                (ask_for_work, answer_requests),
                (suffer, ambush, arrive).run_if(running),
            )
                .chain()
                .in_set(GameplaySet::Simulation)
                .run_if(with_trade)
                .run_if(in_state(AppState::InGame)),
        );
}

/// Whether places of this kind send and take cargo.
fn deals(kind: SiteKind) -> bool {
    matches!(kind, SiteKind::Farm | SiteKind::Warehouse | SiteKind::Town)
}

/// Looks for the next job of the place the car is at, on another thread: the
/// way there has to be found first.
fn ask_for_work(
    terrain: Res<Terrain>,
    nearby: Res<NearbyPlace>,
    deliveries: Res<Deliveries>,
    cars: Query<&Transform, With<Car>>,
    mut board: ResMut<JobBoard>,
) {
    if let Some(task) = &mut board.bypass_change_detection().search {
        if let Some(found) = block_on(poll_once(task)) {
            board.search = None;
            board.found = found;
        }
        return;
    }
    let (Some(place), Ok(car)) = (&nearby.0, cars.single()) else {
        return;
    };
    let asked = Some((place.region, deliveries.taken));
    if place.stock.is_empty() || !deals(place.kind) || board.asked == asked {
        return;
    }
    let (home, from) = (place.region, car.translation.xz());
    let height = terrain.height.clone();
    let key = (home.x as u32 as u64) << 32 | u64::from(home.y as u32);
    let mut lot = SplitMix::from_key(
        key ^ u64::from(terrain.seed) << 16 ^ u64::from(deliveries.taken) << 48 ^ 0x5EA1_ED0C,
    );
    let least = FAR.0 + FAR.1 * lot.unit();
    let cargo = Cargo::ALL[(lot.unit() * 3.0) as usize % 3];
    board.asked = asked;
    board.found = None;
    board.search = Some(AsyncComputeTaskPool::get().spawn(async move {
        let goal = Cell::new(None);
        let way = height.roads.way(
            from,
            false,
            |region, site| {
                let fits = region != home && deals(site.kind) && site.shop.distance(from) > least;
                if fits {
                    goal.set(Some((region, *site)));
                }
                fits
            },
            &height,
        )?;
        let (region, site) = goal.get()?;
        let road = way.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
        let pay = (BASE_PAY + PAY_PER_KM * road / 1000.0) * cargo.worth();
        let job = Job {
            cargo,
            kind: site.kind,
            region,
            to: site.shop,
            far: site.shop.distance(from),
            road,
            pay: pay.round() as u32,
        };
        Some((job, way))
    }));
}

/// The guide, as the cargo's owner sets it.
#[derive(SystemParam)]
struct Lead<'w> {
    navigation: ResMut<'w, Navigation>,
    guide: ResMut<'w, Guide>,
}

impl Lead<'_> {
    fn to(&mut self, way: Vec<Vec3>) {
        self.guide.lead(way);
        *self.navigation = Navigation::following(Goal::Delivery);
    }

    /// Ends the guide if it leads to the cargo's place.
    fn end(&mut self) {
        if self.navigation.target == Some(Goal::Delivery) {
            *self.navigation = default();
            *self.guide = default();
        }
    }
}

fn answer_requests(
    mut request: ResMut<JobRequest>,
    mut board: ResMut<JobBoard>,
    mut deliveries: ResMut<Deliveries>,
    mut lead: Lead,
    mut cues: MessageWriter<SoundCue>,
) {
    if *request == JobRequest::None {
        return;
    }
    match std::mem::take(&mut *request) {
        JobRequest::None => {}
        JobRequest::Take if deliveries.haul.is_none() => {
            let Some((job, way)) = board.found.take() else {
                return;
            };
            info!("Took {:?} for {:?}, {:.0} m", job.cargo, job.to, job.road);
            deliveries.taken += 1;
            deliveries.haul = Some(Haul {
                job,
                whole: 1.0,
                sprung: 0,
            });
            lead.to(way);
            cues.write(SoundCue::flat(Sfx::Purchase));
        }
        JobRequest::Take => {}
        JobRequest::Drop => {
            deliveries.haul = None;
            lead.end();
        }
    }
}

/// Takes the car's blows off the cargo; none reach it behind a shield.
#[allow(clippy::too_many_arguments)]
fn suffer(
    mut commands: Commands,
    mut hits: ParamSet<(MessageReader<CarHit>, MessageWriter<CarHit>)>,
    cheats: Res<Cheats>,
    slots: Res<UtilitySlots>,
    cars: Query<&Transform, With<Car>>,
    mut deliveries: ResMut<Deliveries>,
    mut lead: Lead,
    mut notices: MessageWriter<GameNotice>,
) {
    let Some(haul) = deliveries.haul else {
        hits.p0().clear();
        return;
    };
    let cargo = haul.job.cargo;
    // Wheels that land together are one blow, as for the car.
    let loss = (hits.p0().read())
        .map(|hit| hit.impact * cargo.frailty(hit.from))
        .fold(0.0, f32::max);
    if loss <= 0.0 || cheats.god || slots.working(Utility::Shield) {
        return;
    }
    let whole = haul.whole - loss;
    if whole > 0.0 {
        deliveries.haul = Some(Haul { whole, ..haul });
        return;
    }
    deliveries.haul = None;
    lead.end();
    notices.write(GameNotice::CargoLost(cargo));
    if cargo == Cargo::Fuel
        && let Ok(car) = cars.single()
    {
        let at = car.translation;
        commands.write_message(SoundCue::at(Sfx::PumpBlast, at));
        commands.burst(move |p| particles::explosion(p, at, Vec3::Y, 4.0));
        hits.p1().write(CarHit::world(FUEL_IMPACT).blast());
    }
}

/// Sends raiders after the cargo at set points of the way.
fn ambush(
    cars: Query<&Transform, With<Car>>,
    mut deliveries: ResMut<Deliveries>,
    mut orders: ResMut<EnemyOrders>,
    mut notices: MessageWriter<GameNotice>,
) {
    let (Some(haul), Ok(car)) = (deliveries.haul, cars.single()) else {
        return;
    };
    let due = AMBUSHES[..haul.job.cargo.ambushes()].get(haul.sprung);
    if !due.is_some_and(|share| haul.left(car.translation) < haul.job.far * share) {
        return;
    }
    deliveries.haul = Some(Haul {
        sprung: haul.sprung + 1,
        ..haul
    });
    if !orders.stay_away {
        orders.spawn += RAIDERS + haul.sprung;
        notices.write(GameNotice::CargoAmbush);
    }
}

fn arrive(
    nearby: Res<NearbyPlace>,
    mut deliveries: ResMut<Deliveries>,
    mut scrap: ResMut<Scrap>,
    mut lead: Lead,
    mut notices: MessageWriter<GameNotice>,
    mut cues: MessageWriter<SoundCue>,
) {
    let (Some(haul), Some(place)) = (deliveries.haul, &nearby.0) else {
        return;
    };
    if place.region != haul.job.region || place.kind != haul.job.kind {
        return;
    }
    let pay = haul.pay();
    scrap.0 += pay;
    deliveries.haul = None;
    lead.end();
    notices.write(GameNotice::Delivered {
        scrap: pay,
        whole: (haul.whole * 100.0).round() as u32,
    });
    cues.write(SoundCue::flat(Sfx::Purchase));
}
