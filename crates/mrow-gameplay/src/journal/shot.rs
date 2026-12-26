//! What one photo takes in: its frame, how far one can see in it, and the
//! land that stands in the way.

use bevy::prelude::*;

/// Width over height of the journal's pictures. A wider or taller window
/// loses its edges.
pub(super) const ASPECT: f32 = 16.0 / 9.0;
/// Share of the frame, from its middle, a thing must be in.
const INSIDE: f32 = 0.94;
/// How far land may rise over a line of sight without hiding what is behind
/// it, in metres: the mesh is coarser than the height field.
const GRAZE: f32 = 0.6;
/// The parts of a line of sight next to the camera and next to what is
/// looked at that nothing blocks, in metres.
const NEAR: f32 = 3.0;
const FOOT: f32 = 7.0;

/// The share of a view of this aspect that the picture keeps, each way.
pub(super) fn kept(aspect: f32) -> Vec2 {
    Vec2::new((ASPECT / aspect).min(1.0), (aspect / ASPECT).min(1.0))
}

pub(super) struct Shot {
    pub eye: Vec3,
    clip_from_world: Mat4,
    world_from_clip: Mat4,
    kept: Vec2,
}

impl Shot {
    pub(super) fn new(camera: &Camera, place: &GlobalTransform) -> Self {
        let clip_from_view = camera.clip_from_view();
        let clip_from_world = clip_from_view * place.to_matrix().inverse();
        Self {
            eye: place.translation(),
            clip_from_world,
            world_from_clip: clip_from_world.inverse(),
            kept: kept(clip_from_view.y_axis.y / clip_from_view.x_axis.x),
        }
    }

    /// How far `at` is from the picture's middle, 0 to about 1.4 in a corner,
    /// if it is in the picture.
    pub(super) fn frames(&self, at: Vec3) -> Option<f32> {
        let clip = self.clip_from_world * at.extend(1.0);
        if clip.w <= 0.1 {
            return None;
        }
        let off = clip.xy() / clip.w / self.kept;
        (off.abs().max_element() < INSIDE).then(|| off.length())
    }

    /// The way the camera looks at a spot of the picture, each from -1 to 1.
    pub(super) fn way(&self, spot: Vec2) -> Vec3 {
        let clip = (spot * self.kept).extend(0.5).extend(1.0);
        let at = self.world_from_clip * clip;
        (at.xyz() / at.w - self.eye).normalize_or(Vec3::NEG_Z)
    }

    /// Whether no land stands between the camera and `at`.
    pub(super) fn clear(&self, land: impl Fn(Vec2) -> f32, at: Vec3) -> bool {
        let away = at - self.eye;
        let far = away.length();
        let way = away / far.max(0.01);
        !steps(far - FOOT).any(|along| {
            let point = self.eye + way * along;
            land(point.xz()) > point.y + GRAZE
        })
    }

    /// Where the camera, looking this `way`, meets the land within `far`
    /// metres.
    pub(super) fn meets(&self, land: impl Fn(Vec2) -> f32, way: Vec3, far: f32) -> Option<Vec3> {
        steps(far)
            .map(|along| self.eye + way * along)
            .find(|point| land(point.xz()) > point.y)
    }
}

/// Metres along a line of sight to look at the land at, wider apart far off.
fn steps(far: f32) -> impl Iterator<Item = f32> {
    std::iter::successors(Some(NEAR), |along| Some(along + (along * 0.04).max(1.5)))
        .take_while(move |along| *along < far)
}
