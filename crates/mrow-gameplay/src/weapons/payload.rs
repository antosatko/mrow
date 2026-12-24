//! What a turret's fitted upgrades add up to: its changed spec, its extra
//! turret behaviour, and the effects its rounds carry. Upgrades apply in the
//! tree's walk order (`GunBuild::walk`), so the same tree always gives the
//! same result: the gun's own sockets are Barrel, Round, Trail, Hit, Blast,
//! so stat changes are known before the hit steps that scale with them.

use super::load;
use std::sync::Arc;

use super::{
    TurretKind, TurretSpec,
    upgrade::{GunBuild, Socket, SocketNode, Upgrade},
};

/// Blast radius of the Explosive upgrade's burst, in metres.
pub(super) const BURST_RADIUS: f32 = 3.5;
/// Share of a round's damage its burst deals.
pub(super) const BURST_DAMAGE: f32 = 0.8;
/// Fragments one Shrapnel step throws.
pub(super) const FRAGMENTS: u8 = 6;
/// Share of a round's damage each fragment deals.
pub(super) const FRAGMENT_DAMAGE: f32 = 0.35;
/// Blast radius of a bomblet, in metres.
const BOMBLET_RADIUS: f32 = 2.5;
/// Radius of a Shockwave, in metres.
const SHOCKWAVE_RADIUS: f32 = 7.0;
/// Chance per metre of flight that an incendiary trail drops an ember.
const EMBERS_PER_METRE: f32 = 0.012;
/// Chance a cannon shell's burst sets each thing in reach on fire.
const CANNON_KINDLE: f32 = 0.35;
/// Most rounds one shot can fire, however many Splitters stack.
const MAX_ROUNDS: u8 = 60;

/// One thing that happens where a round hits or something bursts, in the
/// order it was fitted.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum HitStep {
    /// Starts a fire.
    Ignite,
    /// A burst, then the steps in its Blast socket.
    Burst { radius: f32, steps: HitEffects },
    /// `FRAGMENTS` fragments, each carrying the steps in its Hit socket.
    Shrapnel(Arc<RoundEffects>),
    /// Bomblets lobbed up to scatter and burst, each carrying the steps in
    /// its Hit socket.
    Cluster(Bomblets),
    /// Lightning to the nearest things around, running the steps in its
    /// Hit socket at each.
    Chain(HitEffects),
    /// A ring of force that throws things outward.
    Shockwave { radius: f32 },
    /// A charge that runs the steps in its Hit socket a moment later.
    Delay(Arc<HitEffects>),
}

/// Steps that run at one point, in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct HitEffects(pub Vec<HitStep>);

impl HitEffects {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Small bombs dropped or lobbed by an upgrade.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Bomblets {
    pub radius: f32,
    pub carried: Arc<RoundEffects>,
}

/// What every round of a turret carries.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RoundEffects {
    /// Where the round hits.
    pub hit: HitEffects,
    /// Where the gun's own shell bursts (cannon, mortar, railgun).
    pub blast: HitEffects,
    /// Chance per metre of flight to drop an ember that starts a fire.
    pub embers: f32,
    /// Props it passes through before it stops.
    pub pierce: u8,
    /// Times it bounces off the ground.
    pub bounces: u8,
    /// Curves toward the crosshair point it was fired at.
    pub guided: bool,
    /// Scale of the round's look.
    pub size: f32,
    /// Bomblets dropped along the flight.
    pub bomblets: Option<Bomblets>,
    /// Zaps props it flies past.
    pub static_field: bool,
    /// Mortar shells burst in the air above the ground.
    pub airburst: bool,
    /// Shells burst as they pass close to a prop or the ground.
    pub proximity: bool,
    /// Bursts spread a field of fire.
    pub napalm: bool,
    /// Falling shells steer toward the nearest prop.
    pub seeker: bool,
    /// Shells split on the way down into shells carrying these effects.
    pub split: Option<Arc<RoundEffects>>,
    /// Bursts come with a huge shockwave.
    pub quake: bool,
    /// Bursts roll on in a line of blasts.
    pub thunder: bool,
    /// A direct hit wrecks an enemy whatever its health.
    pub wrecks: bool,
    /// Chance its burst sets each tree and enemy in reach on fire.
    pub kindle: f32,
}

impl Default for RoundEffects {
    fn default() -> Self {
        Self {
            hit: HitEffects::default(),
            blast: HitEffects::default(),
            embers: 0.0,
            pierce: 0,
            bounces: 0,
            guided: false,
            size: 1.0,
            bomblets: None,
            static_field: false,
            airburst: false,
            proximity: false,
            napalm: false,
            seeker: false,
            split: None,
            quake: false,
            thunder: false,
            wrecks: false,
            kindle: 0.0,
        }
    }
}

/// Turret behaviour upgrades change, beyond its spec.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TurretExtras {
    /// Multiplier on machine gun heat per round.
    pub heat: f32,
    /// The machine gun fires faster as it heats up.
    pub spin_up: bool,
    /// Shells the scattergun's tube holds.
    pub tube: u8,
    /// The railgun's highest charge.
    pub max_charge: f32,
    /// Shots one pull of the trigger fires, and seconds between them.
    pub burst: u8,
    pub burst_gap: f32,
    /// How far around the target a mortar salvo scatters, in metres.
    pub scatter: f32,
    /// Railgun: the beam splits where it first strikes.
    pub prism: bool,
    /// Railgun: the beam lingers and follows the aim after the shot.
    pub sweep: bool,
    /// Railgun: fires by itself at full charge while held.
    pub repeater: bool,
}

impl Default for TurretExtras {
    fn default() -> Self {
        Self {
            heat: 1.0,
            spin_up: false,
            tube: super::firing::TUBE_SHELLS,
            max_charge: 1.0,
            burst: 1,
            burst_gap: 0.15,
            scatter: 0.0,
            prism: false,
            sweep: false,
            repeater: false,
        }
    }
}

/// A turret as its upgrades leave it.
#[derive(Clone, Debug)]
pub(super) struct Fitting {
    pub spec: TurretSpec,
    pub extras: TurretExtras,
    pub effects: Arc<RoundEffects>,
    /// The coaxial machine gun, if it has one.
    pub coax: Option<Coax>,
}

/// The machine gun beside a cannon's barrel: what its rounds are and carry.
#[derive(Clone, Debug)]
pub(super) struct Coax {
    pub spec: TurretSpec,
    pub effects: Arc<RoundEffects>,
}

/// Folds a build into a `Fitting`.
struct Folder {
    spec: TurretSpec,
    extras: TurretExtras,
    effects: RoundEffects,
    /// Multiplier on every burst's radius.
    blast_scale: f32,
    /// A Cluster warhead is fitted.
    split: bool,
    coax: Option<Coax>,
}

impl Coax {
    /// With what is fitted into its own sockets.
    fn of(sockets: &[SocketNode]) -> Self {
        let mut folder = Folder::new(TurretKind::MachineGun.spec());
        for node in sockets {
            match (&node.fitted, node.socket) {
                (Some(fitted), Socket::Round) => folder.modify(fitted.upgrade),
                (Some(_), Socket::Hit) => {
                    let step = folder.step(node);
                    folder.effects.hit.0.extend(step);
                }
                _ => {}
            }
        }
        Self {
            spec: folder.spec,
            effects: Arc::new(folder.effects),
        }
    }
}

impl Fitting {
    pub fn of(kind: TurretKind, build: &GunBuild) -> Self {
        let mut folder = Folder::new(kind.spec());
        for node in &build.sockets {
            let Some(fitted) = &node.fitted else {
                continue;
            };
            match node.socket {
                Socket::Barrel if fitted.upgrade == Upgrade::Coax => {
                    folder.coax = Some(Coax::of(&fitted.sockets));
                }
                Socket::Barrel | Socket::Round => folder.modify(fitted.upgrade),
                Socket::Trail => folder.trail(node),
                Socket::Hit => {
                    let step = folder.step(node);
                    folder.effects.hit.0.extend(step);
                }
                Socket::Blast => {
                    let step = folder.step(node);
                    folder.effects.blast.0.extend(step);
                }
            }
        }
        let mut effects = folder.effects;
        // The cannon's explosive shells; canister shot is only pellets.
        if kind == TurretKind::Cannon && folder.spec.blast > 0.0 {
            effects.wrecks = true;
            effects.kindle = CANNON_KINDLE;
        }
        // Split shells carry everything but the split itself.
        if folder.split {
            effects.split = Some(Arc::new(effects.clone()));
        }
        // Every round and burst a shot sets off costs reactor energy, so a
        // build that multiplies its work fires only as fast as the reactor
        // can feed it.
        folder.spec.energy += load::surcharge(kind, &folder.spec, &folder.extras, &effects);
        if let Some(coax) = &folder.coax {
            folder.spec.energy += load::burst(super::firing::COAX_ROUNDS, &coax.effects);
        }
        Self {
            spec: folder.spec,
            extras: folder.extras,
            coax: folder.coax,
            effects: Arc::new(effects),
        }
    }
}

impl Folder {
    fn new(spec: TurretSpec) -> Self {
        Self {
            spec,
            extras: TurretExtras::default(),
            effects: RoundEffects::default(),
            blast_scale: 1.0,
            split: false,
            coax: None,
        }
    }

    /// Applies a Barrel or Round upgrade.
    fn modify(&mut self, upgrade: Upgrade) {
        let spec = &mut self.spec;
        let effects = &mut self.effects;
        match upgrade {
            Upgrade::RapidCycle => {
                spec.interval *= 0.7;
                spec.energy *= 1.2;
                spec.spread *= 1.4;
            }
            Upgrade::Choke => spec.spread *= 0.4,
            Upgrade::Splitter => {
                spec.pellets = spec.pellets.saturating_mul(3).min(MAX_ROUNDS);
                spec.damage *= 0.4;
                spec.energy *= 1.2;
                spec.spread = spec.spread * 1.3 + 2.5;
            }
            Upgrade::Overclock => {
                spec.interval *= 0.6;
                spec.energy *= 2.0;
            }
            Upgrade::EfficientCoils => spec.energy *= 0.65,
            Upgrade::Stabilizer => {
                spec.recoil *= 0.3;
                spec.spread *= 0.7;
            }
            Upgrade::HeavyRounds => {
                spec.damage *= 1.25;
                spec.energy *= 1.15;
                spec.knockback *= 1.5;
                spec.muzzle_speed *= 0.85;
            }
            Upgrade::HotLoad => {
                spec.damage *= 1.1;
                spec.muzzle_speed *= 1.35;
            }
            Upgrade::GiantRounds => {
                spec.damage *= 1.35;
                spec.energy *= 1.3;
                spec.knockback *= 2.0;
                spec.muzzle_speed *= 0.7;
                effects.size *= 2.2;
            }
            Upgrade::Piercing => {
                effects.pierce = effects.pierce.saturating_add(2);
                spec.damage *= 0.9;
            }
            Upgrade::Ricochet => effects.bounces = effects.bounces.saturating_add(2),
            Upgrade::Guided => effects.guided = true,
            Upgrade::PackedCharge => {
                spec.blast *= 1.35;
                spec.energy *= 1.2;
                self.blast_scale *= 1.35;
            }
            Upgrade::Airburst => effects.airburst = true,
            Upgrade::BeltFeed => self.extras.heat *= 0.5,
            Upgrade::SpinUp => self.extras.spin_up = true,
            Upgrade::Slug => {
                spec.damage *= f32::from(spec.pellets) * 0.75;
                spec.pellets = 1;
                spec.spread *= 0.15;
                spec.knockback *= 2.0;
                effects.size *= 2.5;
            }
            Upgrade::ExtendedTube => self.extras.tube = self.extras.tube.saturating_add(4),
            Upgrade::Autoloader => {
                self.extras.burst = self.extras.burst.saturating_add(2);
                self.extras.burst_gap = 0.14;
                spec.interval *= 1.4;
                // A salvo shoves the car three times over.
                spec.recoil *= 0.3;
            }
            Upgrade::CanisterShot => {
                spec.pellets = spec.pellets.saturating_mul(14).min(MAX_ROUNDS);
                spec.damage *= 0.11;
                spec.spread = spec.spread.max(1.0) * 7.0;
                spec.blast = 0.0;
                spec.lifetime = 0.5;
                spec.knockback *= 0.5;
            }
            Upgrade::ProximityFuse => effects.proximity = true,
            Upgrade::Prism => self.extras.prism = true,
            Upgrade::SweepBeam => {
                self.extras.sweep = true;
                // The beam has to stay on target while it lingers.
                spec.recoil *= 0.3;
            }
            Upgrade::Repeater => {
                self.extras.repeater = true;
                spec.interval *= 0.3;
                spec.damage *= 0.3;
                spec.energy *= 0.45;
                spec.recoil *= 0.15;
            }
            Upgrade::Barrage => {
                self.extras.burst = self.extras.burst.saturating_add(3);
                self.extras.burst_gap = 0.22;
                self.extras.scatter += 9.0;
                spec.interval *= 1.5;
            }
            Upgrade::Napalm => effects.napalm = true,
            Upgrade::SeekerShells => effects.seeker = true,
            // The split shells get their effects once the whole build is
            // folded (`Fitting::of`).
            Upgrade::ClusterWarhead => self.split = true,
            Upgrade::RollingThunder => effects.thunder = true,
            Upgrade::QuakeShell => effects.quake = true,
            // The railgun's interval is its charge time.
            Upgrade::Capacitor => {
                spec.interval *= 0.6;
                spec.energy *= 1.25;
            }
            Upgrade::Overcharge => self.extras.max_charge += 0.45,
            Upgrade::Coax
            | Upgrade::Bomblets
            | Upgrade::StaticField
            | Upgrade::Incendiary
            | Upgrade::Explosive
            | Upgrade::Shrapnel
            | Upgrade::Cluster
            | Upgrade::ChainArc
            | Upgrade::Shockwave
            | Upgrade::DelayedCharge => {}
        }
    }

    /// Applies a Trail upgrade.
    fn trail(&mut self, node: &SocketNode) {
        let Some(fitted) = &node.fitted else {
            return;
        };
        match fitted.upgrade {
            Upgrade::Incendiary => self.effects.embers += EMBERS_PER_METRE,
            Upgrade::StaticField => self.effects.static_field = true,
            Upgrade::Bomblets => {
                let bomblets = self.bomblets(&fitted.sockets);
                self.effects.bomblets = Some(bomblets);
            }
            _ => {}
        }
    }

    fn bomblets(&self, sockets: &[SocketNode]) -> Bomblets {
        Bomblets {
            radius: BOMBLET_RADIUS * self.blast_scale,
            carried: Arc::new(RoundEffects {
                hit: self.steps(sockets),
                ..RoundEffects::default()
            }),
        }
    }

    fn steps(&self, sockets: &[SocketNode]) -> HitEffects {
        HitEffects(sockets.iter().filter_map(|node| self.step(node)).collect())
    }

    /// The hit step of the upgrade in a Hit or Blast socket, with the steps
    /// of the sockets it opened.
    fn step(&self, node: &SocketNode) -> Option<HitStep> {
        let fitted = node.fitted.as_ref()?;
        let inner = || self.steps(&fitted.sockets);
        match fitted.upgrade {
            Upgrade::Incendiary => Some(HitStep::Ignite),
            Upgrade::Explosive => Some(HitStep::Burst {
                radius: BURST_RADIUS * self.blast_scale,
                steps: inner(),
            }),
            Upgrade::Shrapnel => Some(HitStep::Shrapnel(Arc::new(RoundEffects {
                hit: inner(),
                ..RoundEffects::default()
            }))),
            Upgrade::Cluster => Some(HitStep::Cluster(self.bomblets(&fitted.sockets))),
            Upgrade::ChainArc => Some(HitStep::Chain(inner())),
            Upgrade::Shockwave => Some(HitStep::Shockwave {
                radius: SHOCKWAVE_RADIUS * self.blast_scale,
            }),
            Upgrade::DelayedCharge => Some(HitStep::Delay(Arc::new(inner()))),
            _ => None,
        }
    }
}
