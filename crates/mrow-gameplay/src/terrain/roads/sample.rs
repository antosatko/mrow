//! The nearest road to a point and how it shapes the ground there: the flat
//! surface and shoulders, the cut wall uphill and the embankment downhill.

use bevy::prelude::*;

use super::{
    Canal, HALF_WIDTH, INFLUENCE, LayBy, RoadSegment, SHOULDER, smoothstep, tunnels::flare,
};

/// Rise of a cut wall per metre out from the shoulder, beside asphalt (a
/// steep rock face) and beside a track (a worn bank).
const CUT_SLOPE: [f32; 2] = [1.8, 1.15];
/// Drop of an embankment per metre out from the shoulder.
const FILL_SLOPE: [f32; 2] = [0.8, 0.6];
/// Distance of a track's two wheel ruts from its middle, in metres.
const RUT: f32 = 1.2;
/// Where another stretch of road is at most this much further away than the
/// nearest, in metres, the ground lies between the two.
const SHARED: f32 = 6.0;
/// Roads this far over one another, and further, share no ground.
const OVER: [f32; 2] = [3.0, 4.5];

/// The cut and fill slopes of a road that is `track` (0 to 1) a track.
fn slopes(track: f32) -> (f32, f32) {
    let mix = |[road, dirt]: [f32; 2]| road + (dirt - road) * track;
    (mix(CUT_SLOPE), mix(FILL_SLOPE))
}

/// The nearest road to a point.
#[derive(Clone, Copy, Debug)]
pub struct RoadSample {
    /// Distance from the road's centre line.
    pub distance: f32,
    /// Height of the road's surface there.
    pub height: f32,
    pub bridge: bool,
    /// How much it is a rough track rather than asphalt, 0 to 1.
    pub track: f32,
    /// Extra flat ground beside it, running up to a tunnel, in metres.
    flare: f32,
    /// Whether the point is on the hill over a tunnel.
    buried: bool,
    /// The highest and lowest the land may lie here for every road near,
    /// such as the next leg of a climb.
    pub(super) below: f32,
    pub(super) above: f32,
    /// The canal beside a road that reaches here.
    pub(in crate::terrain) canal: Option<Canal>,
    /// The lay-by beside a road that reaches here.
    pub(in crate::terrain) lay_by: Option<LayBy>,
}

impl RoadSample {
    /// The nearest road to `point` among `segments`, those of the cell it is
    /// in, if one reaches it. On the hill over a tunnel none does.
    pub(in crate::terrain) fn among(segments: &[RoadSegment], point: Vec2) -> Option<Self> {
        let mut best: Option<RoadSample> = None;
        let (mut below, mut above) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut canals, mut rests) = (false, false);
        for segment in segments {
            let (distance, road) = segment.nearest(point);
            canals |= road.canal != 0.0 && distance < Canal::REACH;
            rests |= road.rest != 0.0 && distance < LayBy::REACH;
            let flare = flare(road.tunnel);
            if !road.bridge && road.tunnel <= 0.0 && distance < INFLUENCE {
                let out = (distance - HALF_WIDTH - SHOULDER - flare).max(0.0);
                let fade = smoothstep(INFLUENCE * 0.7, INFLUENCE, distance) * 1000.0;
                let (cut, fill) = slopes(road.track);
                below = below.min(road.height + out * cut + fade);
                above = above.max(road.height - out * fill - fade);
            }
            if distance < INFLUENCE && best.is_none_or(|b| distance < b.distance) {
                best = Some(RoadSample {
                    distance,
                    height: road.height,
                    bridge: road.bridge,
                    track: road.track,
                    flare,
                    buried: road.tunnel > 0.0,
                    below,
                    above,
                    canal: None,
                    lay_by: None,
                });
            }
        }
        best.filter(|best| !best.buried).map(|best| RoadSample {
            height: if best.bridge || best.distance > INFLUENCE * 0.5 {
                best.height
            } else {
                best.shared(segments, point)
            },
            below,
            above,
            canal: canals.then(|| Canal::among(segments, point)).flatten(),
            lay_by: rests.then(|| LayBy::among(segments, point)).flatten(),
            ..best
        })
    }

    /// The height of the ground between this road and those that run into
    /// it: by the nearest alone, it would be a wall halfway between them.
    fn shared(&self, segments: &[RoadSegment], point: Vec2) -> f32 {
        let (mut total, mut sum) = (0.0, 0.0);
        for segment in segments {
            let (distance, road) = segment.nearest(point);
            let further = distance - self.distance;
            if further >= SHARED || road.tunnel > 0.0 {
                continue;
            }
            let off = road.height - self.height;
            let share = smoothstep(SHARED, 0.0, further) * smoothstep(OVER[1], OVER[0], off.abs());
            total += share;
            sum += share * off;
        }
        self.height + sum / total.max(1.0)
    }

    /// How much of the ground here is road surface, 0 to 1.
    pub fn surface(&self) -> f32 {
        if self.bridge {
            0.0
        } else {
            smoothstep(HALF_WIDTH + 0.8, HALF_WIDTH - 0.2, self.distance)
        }
    }

    /// Like [`Self::surface`], but linear across the edge over a metre,
    /// for a town's paving, whose shader draws the edge as a crisp line.
    pub fn surface_edge(&self) -> f32 {
        if self.bridge {
            0.0
        } else {
            (HALF_WIDTH + 0.3 - self.distance).clamp(0.0, 1.0)
        }
    }

    /// How much of the ground here is the gravel shoulder beside the
    /// surface (the surface itself included), 0 to 1.
    pub fn shoulder(&self) -> f32 {
        if self.bridge {
            0.0
        } else {
            smoothstep(
                HALF_WIDTH + SHOULDER + 0.6,
                HALF_WIDTH + SHOULDER - 0.4,
                self.distance,
            )
        }
    }

    /// This sample with a track's edges frayed by `noise` (about -1 to 1).
    pub fn frayed(mut self, noise: f32) -> Self {
        self.distance = (self.distance + noise * 1.3 * self.track).max(0.0);
        self
    }

    /// How deep in a track's wheel ruts this is, 0 to 1.
    pub fn rut(&self) -> f32 {
        self.track * (1.0 - smoothstep(0.25, 0.95, (self.distance - RUT).abs()))
    }

    /// Whether props must keep off this point.
    pub fn clear(&self) -> bool {
        self.distance < HALF_WIDTH + SHOULDER + 2.5
            || self.canal.is_some_and(|canal| canal.bank() > 0.0)
            || self.lay_by.is_some_and(|lay_by| lay_by.clear())
    }

    /// `ground` with the road cut into it or built up over it. `rock` is
    /// noise (about -1 to 1) that roughens cut walls into rock faces;
    /// `water` is how far the point is from water, where no embankment may
    /// spill.
    pub fn shape(&self, ground: f32, rock: f32, water: f32) -> f32 {
        if self.bridge {
            return ground;
        }
        let out = (self.distance - HALF_WIDTH - SHOULDER - self.flare).max(0.0);
        // Past the road's reach the bounds open up, smoothly.
        let fade = smoothstep(INFLUENCE * 0.85, INFLUENCE, self.distance) * 1000.0;
        let ledges = rock * (2.5 - 1.3 * self.track) * smoothstep(0.5, 4.0, out);
        let (cut_slope, fill_slope) = slopes(self.track);
        // A track leans and sinks with the land, and is bumpy and rutted.
        let lean = (ground - self.height).clamp(-0.4, 0.7)
            * smoothstep(0.8, HALF_WIDTH + SHOULDER, self.distance);
        let surface = self.height + self.track * (lean + rock * 0.09) - 0.1 * self.rut();
        let cut = surface + out * cut_slope + ledges + fade;
        // No embankment into water, so a road beside a river does not fill
        // its channel; but the road and its shoulder always stand, or the
        // channel would bite into the asphalt.
        let wet = (1.0 - smoothstep(0.5, 3.0, water)) * smoothstep(0.0, 1.5, out) * 1000.0;
        let fill = surface - out * fill_slope - fade - wet;
        // Rounded where the cut or embankment meets the natural slope, but
        // not on the road itself, which must lie at exactly its height
        // (bridge decks meet it there).
        let round = 1.5 * smoothstep(0.0, 3.0, out);
        let raised = -soft_min(-ground, -fill, round);
        let shaped = soft_min(raised, cut.max(fill), round);
        // The slopes of other roads run up to this one's shoulder, never
        // over it.
        let slack = 40.0 * (1.0 - smoothstep(0.0, 9.0, out)).powi(2);
        shaped
            .min(self.below + ledges + slack)
            .max(self.above - slack - wet)
    }
}

/// The smaller of `a` and `b`, rounded over `k` where they meet.
fn soft_min(a: f32, b: f32, k: f32) -> f32 {
    let k = k.max(1e-4);
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}
