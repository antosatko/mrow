//! What a helicopter shoots: bursts from the gun under its belly as it
//! circles, and a string of rockets on a run.

use bevy::prelude::*;

use super::{APART, BURST, FAR, Heli, MUZZLE, POD, REACH, ROCKET, STRING, Spinner, TRUE, Task};
use crate::{
    audio::{Sfx, SoundCue},
    particles::{self, Burst as _},
    weapons::{Bombard, ShotRng, WeaponAssets, shoot as shoot_round, support},
};

#[allow(clippy::too_many_arguments)]
pub(in crate::hunters) fn shoot(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut helis: Query<(&mut Heli, &GlobalTransform)>,
    guns: Query<(&Spinner, &GlobalTransform)>,
    mut bombard: MessageWriter<Bombard>,
    mut cues: MessageWriter<SoundCue>,
) {
    let dt = time.delta_secs();
    for (spinner, gun) in &guns {
        let Spinner::Gun(entity) = spinner else {
            continue;
        };
        let Ok((mut heli, _)) = helis.get_mut(*entity) else {
            continue;
        };
        heli.round_due -= dt;
        heli.trigger = (heli.trigger + dt) % (BURST.0 + BURST.1);
        let away = heli.at.distance(heli.mark);
        if heli.task != Task::Circling
            || !heli.sees
            || (heli.friend() && heli.quarry.is_none())
            || away > FAR
            || heli.off > TRUE
            || heli.trigger > BURST.0
            || heli.round_due > 0.0
        {
            continue;
        }
        let from = gun.transform_point(MUZZLE);
        // A third of the lead it would take, so that driving on helps.
        let lead = heli.drive * away / 300.0 * 0.35;
        heli.round_due = if heli.friend() {
            support::shoot(
                &mut commands,
                &assets,
                &mut rng,
                from,
                heli.mark,
                heli.drive,
            )
        } else {
            let way = (heli.mark + lead - from).normalize_or(Vec3::NEG_Y);
            shoot_round(&mut commands, &assets, &mut rng, from, way)
        };
    }
    for (mut heli, place) in &mut helis {
        let Task::Running(left, wait) = heli.task else {
            continue;
        };
        let wait = wait - dt;
        heli.task = Task::Running(left, wait);
        let rockets = heli.rockets();
        let away = (heli.mark - heli.at).with_y(0.0);
        let nose = (place.forward().as_vec3())
            .with_y(0.0)
            .normalize_or(Vec3::NEG_Z);
        let ready = (REACH.0..REACH.1).contains(&away.length())
            && nose.dot(away.normalize_or(Vec3::NEG_Z)) > 0.95;
        if left == 0 || wait > 0.0 || !(ready || left < rockets) {
            continue;
        }
        heli.task = Task::Running(left - 1, APART);
        let side = if left % 2 == 0 { 1.0 } else { -1.0 };
        let from = place.transform_point(POD * Vec3::new(side, 1.0, 1.0));
        // They walk up to the player and past them.
        let part = f32::from(rockets - left) / f32::from(rockets - 1) - 0.55;
        let ahead = heli.drive.with_y(0.0) * ROCKET.flight * 0.6;
        let across = nose.cross(Vec3::Y) * (rng.next() * 2.0 - 1.0) * STRING.0;
        let to = heli.mark + ahead + nose * part * STRING.1 + across;
        if heli.friend() {
            // Straight at them; the string is for scaring players.
            let to = heli.mark + across * 0.25;
            support::rocket(&mut commands, &assets, from, to, heli.drive);
        } else {
            bombard.write(Bombard {
                from,
                to,
                caliber: ROCKET,
            });
        }
        cues.write(SoundCue::at(Sfx::RocketFire, from));
        commands.burst(move |p| {
            particles::muzzle_flash(p, from, nose, 1.3);
            particles::gun_smoke(p, from, -nose, 1.2);
        });
    }
}
