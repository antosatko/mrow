//! What has been knocked down in this drive: it does not stand again when
//! its land is loaded anew, and what fell over stays lying where it fell.

use std::collections::VecDeque;

use bevy::{platform::collections::HashSet, prelude::*};

use super::{
    PropKind, StandingProp, Structure, TerrainChunks, debris::Debris, fixtures::Fixture,
    fixtures::Span,
};

/// Most fallen props kept; the oldest fade out for new ones.
const LYING: usize = 300;

#[derive(Resource, Default)]
pub(crate) struct Wreckage {
    /// Where they stood, in tenths of a metre.
    gone: HashSet<IVec3>,
    /// Feet of the poles among them, whose wires are gone too.
    poles: Vec<Vec2>,
    lying: VecDeque<Entity>,
}

fn place(at: Vec3) -> IVec3 {
    (at * 10.0).round().as_ivec3()
}

/// Whether something else sees to its standing again.
fn renewed(kind: PropKind) -> bool {
    matches!(
        kind,
        PropKind::Structure(Structure::RaceGate | Structure::FuelPump)
    )
}

impl Wreckage {
    pub(super) fn note(&mut self, kind: PropKind, at: Vec3) {
        if renewed(kind) {
            return;
        }
        self.gone.insert(place(at));
        if kind == PropKind::Fixture(Fixture::Pole) {
            self.poles.push(at.xz());
        }
    }

    /// Keeps a prop that has come to rest, and gives one to let go instead
    /// if there are too many.
    pub(super) fn keep(&mut self, prop: Entity) -> Option<Entity> {
        self.lying.push_back(prop);
        (self.lying.len() > LYING)
            .then(|| self.lying.pop_front())
            .flatten()
    }
}

pub(super) fn forget(mut wreckage: ResMut<Wreckage>) {
    *wreckage = default();
}

/// Asks for everything knocked down to stand again.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct Regrow;

/// Loads all the land anew, with nothing gone from it.
pub(super) fn regrow(
    mut asked: MessageReader<Regrow>,
    mut commands: Commands,
    mut wreckage: ResMut<Wreckage>,
    mut chunks: ResMut<TerrainChunks>,
    debris: Query<Entity, With<Debris>>,
) {
    if asked.is_empty() {
        return;
    }
    asked.clear();
    *wreckage = default();
    chunks.renew();
    for piece in &debris {
        commands.entity(piece).try_despawn();
    }
}

/// Takes away what land loaded anew put back up. Runs once the props'
/// places in the world are known.
pub(super) fn clear_gone(
    mut commands: Commands,
    wreckage: Res<Wreckage>,
    props: Query<(Entity, &StandingProp, &GlobalTransform), Added<StandingProp>>,
    spans: Query<(Entity, &Span), (Added<Span>, Without<Debris>)>,
) {
    if wreckage.gone.is_empty() {
        return;
    }
    for (entity, prop, global) in &props {
        if !renewed(prop.kind) && wreckage.gone.contains(&place(global.translation())) {
            commands.entity(entity).try_despawn();
        }
    }
    for (entity, span) in &spans {
        if (wreckage.poles.iter()).any(|pole| span.hangs_at(*pole)) {
            commands.entity(entity).try_despawn();
        }
    }
}
