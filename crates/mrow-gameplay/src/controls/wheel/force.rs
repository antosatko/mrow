//! The motor of a steering wheel: plays `WheelForce` on it as three SDL
//! haptic effects that run all the time, a push, a shake and a drag, whose
//! strength follows the resource.

use std::ptr::NonNull;

use bevy::{ecs::system::NonSendMarker, prelude::*};
use sdl3_sys::{
    haptic::*,
    hints::{SDL_ResetHint, SDL_SetHint},
    joystick::SDL_Joystick,
};

use super::{DEVICES, error};
use crate::settings::PlayerSettings;

/// What the car does to the rim. Everything is a share of what the motor can
/// do at full strength.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct WheelForce {
    /// Turns the rim, from -1 to 1; positive turns it left, as steering is
    /// counted.
    pub push: f32,
    /// Shakes it, from 0 to 1, this many times a second.
    pub shake: f32,
    pub hertz: f32,
    /// Makes it heavy to turn, from 0 to 1.
    pub drag: f32,
}

/// Smaller changes are not worth a message to the wheel.
const STEP: f32 = 0.004;
/// Seconds after which the effects are started anew: on Windows an endless
/// one runs out after 71 minutes.
const RENEW: f32 = 1200.0;

pub(super) struct Force {
    haptic: NonNull<SDL_Haptic>,
    push: Option<SDL_HapticEffectID>,
    shake: Option<SDL_HapticEffectID>,
    drag: Option<SDL_HapticEffectID>,
    sent: WheelForce,
    age: f32,
}

impl Drop for Force {
    fn drop(&mut self) {
        // SAFETY: opened by `open` and closed only here, which also stops
        // and frees its effects.
        unsafe { SDL_CloseHaptic(self.haptic.as_ptr()) };
    }
}

fn direction() -> SDL_HapticDirection {
    SDL_HapticDirection {
        r#type: SDL_HAPTIC_STEERING_AXIS,
        dir: [0; 3],
    }
}

fn level(share: f32) -> i16 {
    (share.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16
}

fn push_effect(push: f32) -> SDL_HapticEffect {
    SDL_HapticEffect {
        constant: SDL_HapticConstant {
            r#type: SDL_HAPTIC_CONSTANT,
            direction: direction(),
            length: SDL_HAPTIC_INFINITY,
            level: level(push),
            ..default()
        },
    }
}

fn shake_effect(shake: f32, hertz: f32) -> SDL_HapticEffect {
    SDL_HapticEffect {
        periodic: SDL_HapticPeriodic {
            r#type: SDL_HAPTIC_SINE,
            direction: direction(),
            length: SDL_HAPTIC_INFINITY,
            period: (1000.0 / hertz.clamp(5.0, 100.0)) as u16,
            magnitude: level(shake.max(0.0)),
            ..default()
        },
    }
}

fn drag_effect(drag: f32) -> SDL_HapticEffect {
    let coefficient = level(drag.max(0.0));
    SDL_HapticEffect {
        condition: SDL_HapticCondition {
            r#type: SDL_HAPTIC_DAMPER,
            direction: direction(),
            length: SDL_HAPTIC_INFINITY,
            right_sat: [u16::MAX; 3],
            left_sat: [u16::MAX; 3],
            right_coeff: [coefficient; 3],
            left_coeff: [coefficient; 3],
            ..default()
        },
    }
}

impl Force {
    /// The motor of `joystick`, if it has one that can push.
    pub fn open(joystick: NonNull<SDL_Joystick>) -> Option<Self> {
        // SDL gives a device it also takes for a gamepad no motor, as it
        // does with some wheels on Linux, unless it is to act like SDL 2.
        const LIKE_SDL2: *const std::ffi::c_char = c"SDL2_COMPAT".as_ptr();
        // SAFETY: the joystick is open, and the strings end in a NUL.
        let haptic = unsafe {
            SDL_SetHint(LIKE_SDL2, c"1".as_ptr());
            let haptic = SDL_OpenHapticFromJoystick(joystick.as_ptr());
            SDL_ResetHint(LIKE_SDL2);
            haptic
        };
        let haptic = NonNull::new(haptic)?;
        let mut force = Self {
            haptic,
            push: None,
            shake: None,
            drag: None,
            sent: WheelForce::default(),
            age: 0.0,
        };
        let pointer = haptic.as_ptr();
        // SAFETY: the motor is open.
        let can = unsafe { SDL_GetHapticFeatures(pointer) };
        let has = |kind: SDL_HapticEffectType| can & u32::from(kind.0) != 0;
        // SAFETY: as above. The wheel's own spring always pulls to the
        // middle; the game does its own.
        unsafe {
            if can & SDL_HAPTIC_GAIN.0 as u32 != 0 {
                SDL_SetHapticGain(pointer, 100);
            }
            if can & SDL_HAPTIC_AUTOCENTER.0 as u32 != 0 {
                SDL_SetHapticAutocenter(pointer, 0);
            }
        }
        if has(SDL_HAPTIC_CONSTANT) {
            force.push = force.start(&push_effect(0.0));
        }
        if has(SDL_HAPTIC_SINE) {
            force.shake = force.start(&shake_effect(0.0, 20.0));
        }
        if has(SDL_HAPTIC_DAMPER) {
            force.drag = force.start(&drag_effect(0.0));
        }
        Some(force)
    }

    fn start(&self, effect: &SDL_HapticEffect) -> Option<SDL_HapticEffectID> {
        let haptic = self.haptic.as_ptr();
        // SAFETY: the motor is open and `effect` is a whole effect.
        let id = unsafe { SDL_CreateHapticEffect(haptic, effect) };
        // SAFETY: as above, with the effect just made.
        if id.0 < 0 || !unsafe { SDL_RunHapticEffect(haptic, id, 1) } {
            warn!("A force feedback effect does not work: {}", error());
            return None;
        }
        Some(id)
    }

    /// What it can do, for the log.
    pub fn describe(&self) -> String {
        let parts = [
            (self.push, "push"),
            (self.shake, "shake"),
            (self.drag, "drag"),
        ];
        let works: Vec<_> = (parts.iter())
            .filter(|(effect, _)| effect.is_some())
            .map(|(_, name)| *name)
            .collect();
        format!("force feedback: {}", works.join(", "))
    }

    fn play(&mut self, mut force: WheelForce, now: f32, dt: f32) {
        // A motor that cannot shake by itself is pushed to and fro.
        if self.shake.is_none() && force.shake > 0.0 {
            let turn = (now * force.hertz.min(20.0)).fract();
            force.push += force.shake * if turn < 0.5 { 1.0 } else { -1.0 };
            force.shake = 0.0;
        }
        let haptic = self.haptic.as_ptr();
        let differs = |a: f32, b: f32| (a - b).abs() > STEP || (a == 0.0) != (b == 0.0);
        let sent = &mut self.sent;
        // SAFETY: the motor is open, and each effect is its own and keeps
        // its type.
        unsafe {
            if let Some(id) = self.push
                && differs(force.push, sent.push)
            {
                SDL_UpdateHapticEffect(haptic, id, &push_effect(force.push));
                sent.push = force.push;
            }
            let pitch = force.shake > 0.0 && (force.hertz - sent.hertz).abs() > 2.0;
            if let Some(id) = self.shake
                && (differs(force.shake, sent.shake) || pitch)
            {
                SDL_UpdateHapticEffect(haptic, id, &shake_effect(force.shake, force.hertz));
                (sent.shake, sent.hertz) = (force.shake, force.hertz);
            }
            if let Some(id) = self.drag
                && differs(force.drag, sent.drag)
            {
                SDL_UpdateHapticEffect(haptic, id, &drag_effect(force.drag));
                sent.drag = force.drag;
            }
            self.age += dt;
            if self.age > RENEW {
                self.age = 0.0;
                for id in [self.push, self.shake, self.drag].into_iter().flatten() {
                    SDL_RunHapticEffect(haptic, id, 1);
                }
            }
        }
    }
}

pub(super) fn apply(
    _: NonSendMarker,
    time: Res<Time<Real>>,
    force: Res<WheelForce>,
    settings: Res<PlayerSettings>,
) {
    let strength = settings.feedback / 100.0;
    let way = if settings.reverse_feedback { -1.0 } else { 1.0 };
    let force = WheelForce {
        push: force.push * strength * way,
        shake: force.shake * strength,
        hertz: force.hertz,
        drag: force.drag * strength,
    };
    DEVICES.with_borrow_mut(|devices| {
        for motor in devices
            .iter_mut()
            .filter_map(|device| device.force.as_mut())
        {
            motor.play(force, time.elapsed_secs(), time.delta_secs());
        }
    });
}
