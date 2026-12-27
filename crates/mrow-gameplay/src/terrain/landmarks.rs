//! Landmarks of the countryside, rare enough that finding one is an event:
//! forest lodges in the inside corner of a wood, facing the open land, with
//! a fire pit, stumps and a fallen trunk in the yard; radio masts on hilltops;
//! hunting stands at wood edges looking out over a meadow; and fire
//! lookouts on wooded hills. Each kind has its own grid of cells holding at
//! most one, chosen once per cell and cached; a landmark keeps far enough
//! inside its cell that a point only looks at its own cell. Trees, bushes
//! and rocks keep off them (`clear`). They stand only where their models do
//! (`fixtures.rs`).

use std::f32::consts::FRAC_PI_4;

use bevy::prelude::*;

use super::{
    CHUNK_SIZE, ChunkCoord, PropKind, PropPlacement, SNOW_LINE, SplitMix, WATER_LEVEL,
    fixtures::Fixture, height::TerrainHeight, once_map::OnceMap, scatter::in_field, smoothstep,
    vegetation::woodiness,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LandmarkKind {
    Lodge,
    RadioMast,
    HuntingStand,
    Lookout,
}

impl LandmarkKind {
    pub const ALL: [Self; 4] = [
        Self::Lodge,
        Self::RadioMast,
        Self::HuntingStand,
        Self::Lookout,
    ];

    /// Side of the cell holding at most one, in metres.
    pub fn cell(self) -> f32 {
        match self {
            Self::Lodge => 450.0,
            Self::RadioMast => 1100.0,
            Self::HuntingStand => 220.0,
            Self::Lookout => 900.0,
        }
    }

    /// Chance that a cell has one, where a spot suits it.
    fn chance(self) -> f32 {
        match self {
            Self::Lodge => 0.35,
            Self::RadioMast => 0.75,
            Self::HuntingStand => 0.4,
            Self::Lookout => 0.5,
        }
    }

    /// How far around it nothing else grows or lies.
    fn clearing(self) -> f32 {
        match self {
            Self::Lodge => 15.0,
            Self::RadioMast => 8.0,
            Self::HuntingStand => 2.5,
            Self::Lookout => 6.0,
        }
    }

    /// Half the side of the square it stands on, for its footing.
    fn footprint(self) -> f32 {
        match self {
            Self::Lodge => 4.5,
            Self::RadioMast => 3.7,
            Self::HuntingStand => 0.9,
            Self::Lookout => 2.3,
        }
    }

    fn fixture(self) -> Fixture {
        match self {
            Self::Lodge => Fixture::Lodge,
            Self::RadioMast => Fixture::RadioMast,
            Self::HuntingStand => Fixture::HuntingStand,
            Self::Lookout => Fixture::Lookout,
        }
    }

    /// Keeps a landmark this far inside its cell.
    fn margin(self) -> f32 {
        self.clearing() + 6.0
    }
}

/// One landmark: where it stands, the height of its base, and how it is
/// turned (its local +Z, a lodge's door, faces `yaw`).
#[derive(Clone, Copy, Debug)]
pub struct Landmark {
    pub kind: LandmarkKind,
    pub at: Vec2,
    pub ground: f32,
    pub yaw: f32,
    seed: u64,
}

/// Each kind's cells and their answers.
pub struct LandmarkMap {
    seed: u32,
    checked: OnceMap<(LandmarkKind, IVec2), Option<Landmark>>,
}

impl LandmarkMap {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            checked: OnceMap::default(),
        }
    }

    /// The landmark of `kind` in `cell`, if it has one.
    pub fn in_cell(
        &self,
        height: &TerrainHeight,
        kind: LandmarkKind,
        cell: IVec2,
    ) -> Option<Landmark> {
        if !height.features.landmarks {
            return None;
        }
        let salt = 0x1A4D_0000 + kind as u32;
        let mut rng = SplitMix::new(self.seed ^ salt, cell);
        if rng.unit() >= kind.chance() {
            return None;
        }
        self.checked
            .get_or_init((kind, cell), || find(height, kind, cell, &mut rng))
    }

    /// Whether plants and rocks may stand at `point`: not on a landmark's
    /// clearing.
    pub fn clear(&self, height: &TerrainHeight, point: Vec2) -> bool {
        LandmarkKind::ALL.into_iter().all(|kind| {
            let cell = (point / kind.cell()).floor().as_ivec2();
            self.in_cell(height, kind, cell)
                .is_none_or(|landmark| landmark.at.distance(point) > kind.clearing())
        })
    }
}

/// Looks over `cell` for a spot that suits `kind`.
fn find(
    height: &TerrainHeight,
    kind: LandmarkKind,
    cell: IVec2,
    rng: &mut SplitMix,
) -> Option<Landmark> {
    let size = kind.cell();
    let low = cell.as_vec2() * size + kind.margin();
    let span = size - 2.0 * kind.margin();
    let spot = match kind {
        LandmarkKind::Lodge => (0..48)
            .map(|_| low + Vec2::new(rng.unit(), rng.unit()) * span)
            .find_map(|at| lodge_spot(height, at)),
        LandmarkKind::HuntingStand => (0..24)
            .map(|_| low + Vec2::new(rng.unit(), rng.unit()) * span)
            .find_map(|at| stand_spot(height, at)),
        LandmarkKind::RadioMast | LandmarkKind::Lookout => hilltop(height, kind, low, span),
    }?;
    let (at, facing) = spot;
    let ground = footing(height, kind, at)?;
    Some(Landmark {
        kind,
        at,
        ground,
        yaw: facing.x.atan2(facing.y),
        seed: rng.next(),
    })
}

/// Whether nothing built or wet is at `at` within `margin`.
fn free(height: &TerrainHeight, at: Vec2, margin: f32) -> bool {
    at.length() > 80.0
        && !height.on_site(at, margin)
        && !height.on_road(at)
        && height.road(at).is_none_or(|road| road.distance > margin)
        && !height.railways.near(at, margin.min(55.0), height)
        && !height.near_water(at, margin + 4.0)
        && !in_field(height, at)
        && height.biomes.reef_near(at, margin).is_none()
}

/// How much trees can grow at the height of `at`: none on the beach, and
/// none from where woods thin out toward the tree line (`vegetation.rs`).
fn lowland(height: &TerrainHeight, at: Vec2) -> f32 {
    let y = height.river_base(at);
    smoothstep(WATER_LEVEL + 3.0, WATER_LEVEL + 5.0, y)
        * smoothstep(SNOW_LINE - 28.0, SNOW_LINE - 38.0, y)
}

/// How woody `at` really is: the woods pattern, where trees can grow.
fn woods(height: &TerrainHeight, at: Vec2) -> f32 {
    let woody = woodiness(height, at);
    if woody <= 0.0 {
        0.0
    } else {
        woody * lowland(height, at)
    }
}

/// The woods `reach` metres out from `at` in eight directions, from east
/// anticlockwise.
fn ring(height: &TerrainHeight, at: Vec2, reach: f32) -> [f32; 8] {
    std::array::from_fn(|i| woods(height, at + Vec2::from_angle(i as f32 * FRAC_PI_4) * reach))
}

/// A lodge stands in open land in the inside corner of a wood: woods on
/// three to five neighbouring sides of eight, open land on the rest, which
/// its door faces.
fn lodge_spot(height: &TerrainHeight, at: Vec2) -> Option<(Vec2, Vec2)> {
    if woodiness(height, at) > 0.08 || lowland(height, at) < 1.0 {
        return None;
    }
    let woods = ring(height, at, 32.0).map(|w| w > 0.6);
    let count = woods.iter().filter(|&&w| w).count();
    // The woody sides must be one run, so the wood wraps a corner.
    let runs = (0..8).filter(|&i| woods[i] && !woods[(i + 7) % 8]).count();
    if !(3..=5).contains(&count) || runs != 1 {
        return None;
    }
    let open = (0..8)
        .filter(|&i| !woods[i])
        .map(|i| Vec2::from_angle(i as f32 * FRAC_PI_4))
        .sum::<Vec2>()
        .normalize_or_zero();
    (open != Vec2::ZERO && free(height, at, LandmarkKind::Lodge.clearing())).then_some((at, open))
}

/// A hunting stand stands at a wood's edge, its front to the open side.
fn stand_spot(height: &TerrainHeight, at: Vec2) -> Option<(Vec2, Vec2)> {
    let here = woods(height, at);
    if !(0.25..0.6).contains(&here) {
        return None;
    }
    let around = ring(height, at, 25.0);
    let (open, least) = (0..8)
        .map(|i| (i, around[i]))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let behind = around[(open + 4) % 8];
    if least > 0.05 || behind < 0.7 || !free(height, at, 3.0) {
        return None;
    }
    // The ladder is on its +Z side, toward the wood.
    Some((at, -Vec2::from_angle(open as f32 * FRAC_PI_4)))
}

/// The top of the highest hill in a cell, for a mast or a lookout: high
/// enough and clearly above its surroundings, and for a lookout, in woods.
fn hilltop(
    height: &TerrainHeight,
    kind: LandmarkKind,
    low: Vec2,
    span: f32,
) -> Option<(Vec2, Vec2)> {
    let steps = 8;
    let mut best = (0..=steps)
        .flat_map(|x| {
            (0..=steps).map(move |z| low + Vec2::new(x as f32, z as f32) * span / steps as f32)
        })
        .map(|at| (height.river_base(at), at))
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
    for step in [24.0, 10.0, 4.0] {
        for _ in 0..8 {
            let next = (0..8)
                .map(|i| best.1 + Vec2::from_angle(i as f32 * FRAC_PI_4) * step)
                .filter(|at| at.cmpge(low).all() && at.cmple(low + span).all())
                .map(|at| (height.river_base(at), at))
                .max_by(|a, b| a.0.total_cmp(&b.0))?;
            if next.0 <= best.0 {
                break;
            }
            best = next;
        }
    }
    let (top, at) = best;
    let below = (0..8)
        .map(|i| height.river_base(at + Vec2::from_angle(i as f32 * FRAC_PI_4) * 160.0))
        .sum::<f32>()
        / 8.0;
    let (lowest, rise) = match kind {
        LandmarkKind::RadioMast => (14.0, 9.0),
        _ => (10.0, 8.0),
    };
    if top < lowest || top - below < rise || top > SNOW_LINE + 25.0 {
        return None;
    }
    if kind == LandmarkKind::Lookout
        && (lowland(height, at) < 1.0 || ring(height, at, 40.0).iter().sum::<f32>() / 8.0 < 0.5)
    {
        return None;
    }
    free(height, at, kind.clearing()).then_some((at, Vec2::Y))
}

/// The height `kind`'s base stands at on `at`: the lowest ground under its
/// footprint, a little sunk, or `None` where the ground is too uneven.
fn footing(height: &TerrainHeight, kind: LandmarkKind, at: Vec2) -> Option<f32> {
    let half = kind.footprint();
    let corners = [
        (-1.0, -1.0),
        (1.0, -1.0),
        (-1.0, 1.0),
        (1.0, 1.0),
        (0.0, 0.0),
    ]
    .map(|(x, z)| height.height(at.x + x * half, at.y + z * half));
    let low = corners.iter().copied().fold(f32::MAX, f32::min);
    let high = corners.iter().copied().fold(f32::MIN, f32::max);
    let allowed = match kind {
        LandmarkKind::Lodge => 1.4,
        LandmarkKind::HuntingStand => 0.8,
        _ => 2.5,
    };
    (high - low <= allowed).then_some(low - 0.15)
}

/// A lodge's yard in its own frame, the door toward +Z: what stands where,
/// and how it is turned.
const YARD: [(Fixture, f32, f32, f32); 6] = [
    (Fixture::FirePit, 2.5, 9.0, 0.0),
    (Fixture::Stump, 4.2, 8.0, 0.7),
    (Fixture::Stump, 0.6, 10.6, 2.1),
    (Fixture::Log, -6.5, 1.5, 1.45),
    (Fixture::Log, -7.0, 0.4, 1.6),
    (Fixture::Stump, -7.4, 4.8, 0.3),
];

/// The landmarks and lodge yards standing on one chunk.
pub fn placed(height: &TerrainHeight, coord: ChunkCoord) -> Vec<PropPlacement> {
    let half = Vec2::splat(CHUNK_SIZE / 2.0);
    let (low, high) = (coord.center() - half, coord.center() + half);
    let inside = |at: Vec2| at.cmpge(low).all() && at.cmplt(high).all();
    let mut props = Vec::new();
    for kind in LandmarkKind::ALL {
        let reach = kind.clearing();
        let first = ((low - reach) / kind.cell()).floor().as_ivec2();
        let last = ((high + reach) / kind.cell()).floor().as_ivec2();
        for x in first.x..=last.x {
            for z in first.y..=last.y {
                let Some(landmark) = height.landmarks.in_cell(height, kind, IVec2::new(x, z))
                else {
                    continue;
                };
                let mut stand = |fixture: Fixture, at: Vec2, y: f32, yaw: f32, variant: u32| {
                    if inside(at) {
                        let local = at - coord.center();
                        props.push(PropPlacement {
                            kind: PropKind::Fixture(fixture),
                            position: Vec3::new(local.x, y, local.y),
                            yaw,
                            pitch: 0.0,
                            scale: 1.0,
                            variant,
                        });
                    }
                };
                let variant = landmark.seed as u32;
                stand(
                    kind.fixture(),
                    landmark.at,
                    landmark.ground,
                    landmark.yaw,
                    variant,
                );
                if kind != LandmarkKind::Lodge {
                    continue;
                }
                let turn = Quat::from_rotation_y(landmark.yaw);
                for (i, (fixture, x, z, yaw)) in YARD.into_iter().enumerate() {
                    let offset = turn * Vec3::new(x, 0.0, z);
                    let at = landmark.at + offset.xz();
                    let y = height.height(at.x, at.y) - 0.05;
                    stand(
                        fixture,
                        at,
                        y,
                        landmark.yaw + yaw,
                        variant.wrapping_add(i as u32),
                    );
                }
            }
        }
    }
    props
}
