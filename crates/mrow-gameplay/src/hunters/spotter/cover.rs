//! How the spotter covers the tank: walls of smoke before it, mines dropped on
//! the way, and against a player who charges, both at once across its path.

use bevy::prelude::*;

use super::{Spotter, TELLS};
use crate::{
    audio::{Sfx, SoundCue},
    bosses::Plated,
    car::Car,
    hunters::{
        Smoke,
        drive::Crawler,
        tank::{RUSH, Tank},
    },
    particles::{self, Burst as _},
    terrain::Terrain,
    weapons::{HostileMine, ShotRng, WeaponAssets, lay_mine},
};

/// How near the player may come to the tank before there is smoke between
/// them. Seconds between two clouds, and how many of those it saves when the
/// player charges, or did this much harm to the tank or to it.
const SCREENS: f32 = 210.0;
const SMOKES: f32 = 26.0;
const SOONER: f32 = 16.0;
const HARM: (f32, f32) = (110.0, 50.0);
/// How far before the tank the smoke stands, and how far that is at most of
/// the way to one who charges. How far off the tank may be to be covered.
const WALL: f32 = 12.0;
const MET: f32 = 45.0;
const THROWS: f32 = 60.0;
/// Seconds between two mines, how many may lie about, and how near the
/// player must be.
const MINES: f32 = 5.0;
const MOST: usize = 4;
const TRAP: f32 = 140.0;
/// Seconds between two belts of mines, and how many are in one, this far
/// apart (m).
const BELTS: f32 = 14.0;
const BELT: i32 = 7;
const APART: f32 = 5.0;

#[allow(clippy::too_many_arguments)]
pub(in crate::hunters) fn cover(
    mut commands: Commands,
    time: Res<Time>,
    terrain: Res<Terrain>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    cars: Query<&Transform, With<Car>>,
    tanks: Query<(&Crawler, &Plated), With<Tank>>,
    mut spotters: Query<(&mut Spotter, &Crawler, &Plated)>,
    mines: Query<&HostileMine>,
    mut cues: MessageWriter<SoundCue>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    let ground = |at: Vec2| Vec3::new(at.x, terrain.height.height(at.x, at.y), at.y);
    for (mut spotter, crawler, hull) in &mut spotters {
        spotter.smoke -= dt;
        spotter.mine -= dt;
        spotter.belt -= dt;
        if spotter.broken.is_some() || spotter.alert <= 0.0 {
            continue;
        }
        let elder = (tanks.get(spotter.elder).ok())
            .filter(|(elder, _)| elder.at.distance(crawler.at) < THROWS);
        let off = |(elder, _): &(&Crawler, &Plated)| elder.at.distance(car.translation);
        let hurt = elder.filter(|(_, hull)| hull.health < spotter.hale.0 - HARM.0);
        let harmed = hull.health < spotter.hale.1 - HARM.1;
        let rushed = elder.filter(|elder| off(elder) < RUSH);
        let told = elder.filter(|elder| spotter.watched >= TELLS && off(elder) < SCREENS);
        let hidden = match rushed.or(hurt).or(told) {
            Some((elder, _)) => Some(elder.at),
            None => harmed.then_some(crawler.at),
        };
        let urgent = rushed.is_some() || hurt.is_some() || harmed;
        let mut thrown = false;
        if let Some(hidden) = hidden
            && spotter.smoke <= if urgent { SOONER } else { 0.0 }
        {
            spotter.smoke = SMOKES;
            spotter.hale = (elder.map_or(0.0, |(_, hull)| hull.health), hull.health);
            let to = (car.translation - hidden).xz();
            let way = to.normalize_or(Vec2::X);
            // One who charges drives into it, and it stands wider.
            let (far, wide) = match rushed {
                Some(_) => ((to.length() * 0.5).clamp(WALL, MET), 2),
                None => (WALL, 1),
            };
            for side in -wide..=wide {
                let at = hidden.xz() + way * far + way.perp() * side as f32 * 8.0;
                commands.spawn((
                    Name::new("Smoke pot"),
                    Smoke::new(ground(at)),
                    DespawnOnExit(mrow_core::state::AppState::InGame),
                ));
            }
            thrown = true;
        }
        if let Some((elder, _)) = rushed
            && spotter.belt <= 0.0
        {
            spotter.belt = BELTS;
            let to = (car.translation - elder.at).xz();
            let way = to.normalize_or(Vec2::X);
            let middle = elder.at.xz() + way * (to.length() * 0.4);
            for i in 0..BELT {
                let aside = (i - BELT / 2) as f32 * APART;
                let loose = rng.jitter().xz() * 5.0;
                let at = middle + way.perp() * aside + loose;
                lay_mine(&mut commands, &assets, ground(at));
            }
            thrown = true;
        }
        if thrown {
            let from = crawler.at + Vec3::Y * 2.0;
            commands.burst(move |p| particles::gun_smoke(p, from, Vec3::Y, 0.8));
            cues.write(SoundCue::at(Sfx::Mortar, from).gain(0.6));
        }

        let near = car.translation.distance(crawler.at) < TRAP;
        let laid = mines.iter().filter(|mine| mine.ashore).count();
        if spotter.mine <= 0.0 && near && laid < MOST && crawler.speed > 3.0 {
            spotter.mine = MINES;
            let back = Quat::from_rotation_y(crawler.heading) * Vec3::Z;
            let at = (crawler.at + back * 2.6).xz();
            lay_mine(&mut commands, &assets, ground(at));
        }
    }
}
