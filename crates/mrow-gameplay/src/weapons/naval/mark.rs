//! The mark where a shell will burst: a glowing fence that follows the ground,
//! and a disc inside it that blinks faster the closer the shell is.

use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};

/// Corners of the circle, and rings of the disc.
const SIDES: usize = 40;
const RINGS: usize = 3;
/// Width of the line on the ground, as a share of the radius, and height of
/// the fence over it (m).
const LINE: f32 = 0.16;
const FENCE: f32 = 1.5;
/// How far over the ground it all lies (m).
const OVER: f32 = 0.16;
/// How dense the disc and the foot of the fence are.
const DISC: f32 = 0.45;
const FOOT: f32 = 0.85;

/// The disc, for the blinking.
#[derive(Component)]
pub(in crate::weapons) struct Disc;

#[derive(Resource)]
pub(in crate::weapons) struct MarkLook(Handle<StandardMaterial>);

pub(super) fn look(materials: &mut Assets<StandardMaterial>) -> MarkLook {
    MarkLook(materials.add(StandardMaterial {
        base_color: Color::linear_rgb(3.0, 0.32, 0.05),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        fog_enabled: false,
        // Before the grass and stones it lies in.
        depth_bias: 60.0,
        ..default()
    }))
}

/// Triangles with an opacity at each corner.
#[derive(Default)]
struct Sheet {
    positions: Vec<Vec3>,
    colors: Vec<[f32; 4]>,
}

impl Sheet {
    fn quad(&mut self, corners: [(Vec3, f32); 4]) {
        for corner in [0, 1, 2, 0, 2, 3] {
            let (at, alpha) = corners[corner];
            self.positions.push(at);
            self.colors.push([1.0, 1.0, 1.0, alpha]);
        }
    }

    fn mesh(self) -> Mesh {
        let normals = vec![Vec3::Y; self.positions.len()];
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }
}

/// Lays one of this radius about `at`; `ground` gives the height of a place.
pub(super) fn lay(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    look: &MarkLook,
    at: Vec3,
    radius: f32,
    ground: impl Fn(Vec2) -> f32,
) -> Entity {
    let point = |side: usize, share: f32| {
        let angle = side as f32 / SIDES as f32 * std::f32::consts::TAU;
        let off = Vec2::from_angle(angle) * radius * share;
        let height = ground(at.xz() + off) - at.y + OVER;
        Vec3::new(off.x, height, off.y)
    };
    let (mut fence, mut disc) = (Sheet::default(), Sheet::default());
    for side in 0..SIDES {
        let (a, b) = (point(side, 1.0), point(side + 1, 1.0));
        let (c, d) = (point(side + 1, 1.0 - LINE), point(side, 1.0 - LINE));
        fence.quad([(a, 1.0), (b, 1.0), (c, 1.0), (d, 1.0)]);
        let up = Vec3::Y * FENCE;
        fence.quad([(a, FOOT), (b, FOOT), (b + up, 0.0), (a + up, 0.0)]);
        for ring in 0..RINGS {
            let share = |ring: usize| ring as f32 / RINGS as f32 * (1.0 - LINE);
            let (near, far) = (share(ring), share(ring + 1));
            disc.quad([
                (point(side, near), DISC),
                (point(side + 1, near), DISC),
                (point(side + 1, far), DISC),
                (point(side, far), DISC),
            ]);
        }
    }
    let shown = |mesh: Handle<Mesh>| {
        (
            Mesh3d(mesh),
            MeshMaterial3d(look.0.clone()),
            bevy::light::NotShadowCaster,
        )
    };
    let disc = commands.spawn((Disc, shown(meshes.add(disc.mesh())))).id();
    let mut mark = commands.spawn((
        Name::new("Shell's mark"),
        shown(meshes.add(fence.mesh())),
        Transform::from_translation(at),
    ));
    mark.add_child(disc);
    mark.id()
}
