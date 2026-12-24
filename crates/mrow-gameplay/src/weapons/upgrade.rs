//! Gun-building upgrades and the socket tree each mounted turret fits them
//! into. A socket is tagged by usage (`Socket`); an upgrade lists the
//! sockets it fits and may open sockets of its own below it.

use super::TurretKind;

/// What a socket is used for. An upgrade fits only sockets it is tagged for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Socket {
    /// How the gun fires: rate, spread, heat.
    Barrel,
    /// The round itself: damage, speed, weight.
    Round,
    /// What the round leaves along its flight.
    Trail,
    /// What happens where the round hits.
    Hit,
    /// What happens where something explodes.
    Blast,
}

impl Socket {
    /// Stable id for strings.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Barrel => "barrel",
            Self::Round => "round",
            Self::Trail => "trail",
            Self::Hit => "hit",
            Self::Blast => "blast",
        }
    }
}

/// Deepest a socket can sit: the gun's own sockets are at depth 0, and an
/// upgrade at this depth opens no further sockets.
pub const MAX_DEPTH: usize = 4;

/// An upgrade that can be fitted into a gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Upgrade {
    // Barrel: how the gun fires.
    /// Fires faster, less accurately.
    RapidCycle,
    /// Tightens the spread.
    Choke,
    /// Every shot fires three rounds, each weaker.
    Splitter,
    /// Much faster fire for much more energy.
    Overclock,
    /// Shots cost far less energy.
    EfficientCoils,
    /// Soaks up recoil and steadies the aim.
    Stabilizer,
    // Round: the round itself.
    /// Harder-hitting, slower rounds.
    HeavyRounds,
    /// Faster rounds with a little more punch.
    HotLoad,
    /// Huge, slow, crushing rounds.
    GiantRounds,
    /// Rounds go through what they hit.
    Piercing,
    /// Rounds bounce off the ground.
    Ricochet,
    /// Rounds curve toward the crosshair.
    Guided,
    /// Bigger bursts.
    PackedCharge,
    // Trail: what the round leaves along its flight.
    /// Drops bomblets along the flight.
    Bomblets,
    /// Zaps things the round flies past.
    StaticField,
    // Hit and Blast: what happens where it lands or bursts.
    /// Sets things on fire where it hits, along the round's flight, or
    /// around a blast.
    Incendiary,
    /// The round bursts where it hits.
    Explosive,
    /// Throws fragments that hit things of their own.
    Shrapnel,
    /// Lobs bomblets that scatter and burst.
    Cluster,
    /// Lightning jumps to things nearby.
    ChainArc,
    /// A ring of force that throws things outward.
    Shockwave,
    /// Plants a charge that goes off a moment later.
    DelayedCharge,
    // Gun-exclusive.
    /// Machine gun: the barrels heat up half as fast.
    BeltFeed,
    /// Machine gun: fires faster as the barrels heat up.
    SpinUp,
    /// Scattergun: one heavy slug instead of pellets.
    Slug,
    /// Scattergun: the tube holds more shells.
    ExtendedTube,
    /// Cannon: fires three shells in quick succession.
    Autoloader,
    /// Cannon: a load of pellets instead of a shell, like a giant shotgun.
    CanisterShot,
    /// Cannon: shells burst as they pass close to something.
    ProximityFuse,
    /// Cannon: a machine gun beside the barrel that fires a few rounds with
    /// each shell. Only the wrecks off the Reefs leave one.
    Coax,
    /// Railgun: charges faster.
    Capacitor,
    /// Railgun: holds a charge past full, for more power.
    Overcharge,
    /// Railgun: the beam splits into a fan where it first strikes.
    Prism,
    /// Railgun: the beam lingers and follows the aim for a moment.
    SweepBeam,
    /// Railgun: fires on its own at full charge while held, charging fast.
    Repeater,
    /// Mortar: shells burst in the air above the target.
    Airburst,
    /// Mortar: a salvo of shells scattered around the target.
    Barrage,
    /// Mortar: shells spread a field of fire where they burst.
    Napalm,
    /// Mortar: falling shells home in on something nearby.
    SeekerShells,
    /// Mortar: shells split into six on the way down.
    ClusterWarhead,
    /// Mortar: shells burst in a line of blasts rolling on from where they
    /// land.
    RollingThunder,
    /// Mortar: shells burst with a huge shockwave.
    QuakeShell,
}

impl Upgrade {
    pub const ALL: [Self; 42] = [
        Self::RapidCycle,
        Self::Choke,
        Self::Splitter,
        Self::Overclock,
        Self::EfficientCoils,
        Self::Stabilizer,
        Self::HeavyRounds,
        Self::HotLoad,
        Self::GiantRounds,
        Self::Piercing,
        Self::Ricochet,
        Self::Guided,
        Self::PackedCharge,
        Self::Bomblets,
        Self::StaticField,
        Self::Incendiary,
        Self::Explosive,
        Self::Shrapnel,
        Self::Cluster,
        Self::ChainArc,
        Self::Shockwave,
        Self::DelayedCharge,
        Self::BeltFeed,
        Self::SpinUp,
        Self::Slug,
        Self::ExtendedTube,
        Self::Autoloader,
        Self::CanisterShot,
        Self::ProximityFuse,
        Self::Coax,
        Self::Capacitor,
        Self::Overcharge,
        Self::Prism,
        Self::SweepBeam,
        Self::Repeater,
        Self::Airburst,
        Self::Barrage,
        Self::Napalm,
        Self::SeekerShells,
        Self::ClusterWarhead,
        Self::RollingThunder,
        Self::QuakeShell,
    ];

    /// Stable id for strings and save files.
    pub const fn key(self) -> &'static str {
        match self {
            Self::RapidCycle => "rapid-cycle",
            Self::Choke => "choke",
            Self::Splitter => "splitter",
            Self::Overclock => "overclock",
            Self::EfficientCoils => "efficient-coils",
            Self::Stabilizer => "stabilizer",
            Self::HeavyRounds => "heavy-rounds",
            Self::HotLoad => "hot-load",
            Self::GiantRounds => "giant-rounds",
            Self::Piercing => "piercing",
            Self::Ricochet => "ricochet",
            Self::Guided => "guided",
            Self::PackedCharge => "packed-charge",
            Self::Bomblets => "bomblets",
            Self::StaticField => "static-field",
            Self::Incendiary => "incendiary",
            Self::Explosive => "explosive",
            Self::Shrapnel => "shrapnel",
            Self::Cluster => "cluster",
            Self::ChainArc => "chain-arc",
            Self::Shockwave => "shockwave",
            Self::DelayedCharge => "delayed-charge",
            Self::BeltFeed => "belt-feed",
            Self::SpinUp => "spin-up",
            Self::Slug => "slug",
            Self::ExtendedTube => "extended-tube",
            Self::Autoloader => "autoloader",
            Self::Coax => "coax",
            Self::Capacitor => "capacitor",
            Self::Overcharge => "overcharge",
            Self::CanisterShot => "canister-shot",
            Self::ProximityFuse => "proximity-fuse",
            Self::Prism => "prism",
            Self::SweepBeam => "sweep-beam",
            Self::Repeater => "repeater",
            Self::Airburst => "airburst",
            Self::Barrage => "barrage",
            Self::Napalm => "napalm",
            Self::SeekerShells => "seeker-shells",
            Self::ClusterWarhead => "cluster-warhead",
            Self::RollingThunder => "rolling-thunder",
            Self::QuakeShell => "quake-shell",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|upgrade| upgrade.key() == key)
    }

    /// The sockets it fits: its usage tags.
    pub const fn fits(self) -> &'static [Socket] {
        match self {
            Self::RapidCycle
            | Self::Choke
            | Self::Splitter
            | Self::Overclock
            | Self::EfficientCoils
            | Self::Stabilizer
            | Self::BeltFeed
            | Self::SpinUp
            | Self::Slug
            | Self::ExtendedTube
            | Self::Autoloader
            | Self::Coax
            | Self::Capacitor
            | Self::Overcharge
            | Self::CanisterShot
            | Self::Prism
            | Self::SweepBeam
            | Self::Repeater
            | Self::Barrage => &[Socket::Barrel],
            Self::HeavyRounds
            | Self::HotLoad
            | Self::GiantRounds
            | Self::Piercing
            | Self::Ricochet
            | Self::Guided
            | Self::PackedCharge
            | Self::Airburst
            | Self::ProximityFuse
            | Self::Napalm
            | Self::SeekerShells
            | Self::ClusterWarhead
            | Self::RollingThunder
            | Self::QuakeShell => &[Socket::Round],
            Self::Bomblets | Self::StaticField => &[Socket::Trail],
            Self::Incendiary => &[Socket::Hit, Socket::Trail, Socket::Blast],
            Self::Explosive => &[Socket::Hit],
            Self::Shrapnel
            | Self::Cluster
            | Self::ChainArc
            | Self::Shockwave
            | Self::DelayedCharge => &[Socket::Hit, Socket::Blast],
        }
    }

    /// Sockets it opens below itself once fitted.
    pub const fn opens(self) -> &'static [Socket] {
        match self {
            // The burst's own effects.
            Self::Explosive => &[Socket::Blast],
            // What the fragments, bomblets, struck targets or the charge
            // do where they land.
            Self::Shrapnel
            | Self::Cluster
            | Self::Bomblets
            | Self::ChainArc
            | Self::DelayedCharge => &[Socket::Hit],
            // What its own rounds are, and do where they land.
            Self::Coax => &[Socket::Round, Socket::Hit],
            _ => &[],
        }
    }

    /// The only turret it fits, for gun-exclusive upgrades.
    pub const fn only(self) -> Option<TurretKind> {
        match self {
            Self::BeltFeed | Self::SpinUp => Some(TurretKind::MachineGun),
            Self::Slug | Self::ExtendedTube => Some(TurretKind::Scattergun),
            Self::Autoloader | Self::CanisterShot | Self::ProximityFuse | Self::Coax => {
                Some(TurretKind::Cannon)
            }
            Self::Capacitor | Self::Overcharge | Self::Prism | Self::SweepBeam | Self::Repeater => {
                Some(TurretKind::Railgun)
            }
            Self::Airburst
            | Self::Barrage
            | Self::Napalm
            | Self::SeekerShells
            | Self::ClusterWarhead
            | Self::RollingThunder
            | Self::QuakeShell => Some(TurretKind::Mortar),
            _ => None,
        }
    }

    /// Whether it can go in a `socket` on a `kind` turret.
    pub fn fits_on(self, socket: Socket, kind: TurretKind) -> bool {
        self.fits().contains(&socket) && self.only().is_none_or(|only| only == kind)
    }

    /// The upgrade a random `roll` draws, rarer ones less often.
    pub fn drawn(roll: u32) -> Self {
        let total: u32 = Self::ALL
            .iter()
            .map(|upgrade| upgrade.rarity_weight())
            .sum();
        let mut left = roll % total;
        Self::ALL
            .into_iter()
            .find(|upgrade| {
                let weight = upgrade.rarity_weight();
                let drawn = left < weight;
                left = left.saturating_sub(weight);
                drawn
            })
            .unwrap_or(Self::RapidCycle)
    }

    /// Whether it is found nowhere but in one place.
    pub const fn exclusive(self) -> bool {
        matches!(self, Self::Coax)
    }

    /// How often it turns up, relative to the others.
    pub const fn rarity_weight(self) -> u32 {
        if self.exclusive() {
            return 0;
        }
        if self.only().is_some() {
            return 1;
        }
        match self {
            Self::Splitter
            | Self::Overclock
            | Self::Explosive
            | Self::Shrapnel
            | Self::Cluster
            | Self::ChainArc
            | Self::Bomblets
            | Self::DelayedCharge => 2,
            _ => 3,
        }
    }
}

/// One socket and the upgrade fitted in it, if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SocketNode {
    pub socket: Socket,
    pub fitted: Option<Fitted>,
}

/// An upgrade in a socket, and the sockets it opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fitted {
    pub upgrade: Upgrade,
    pub sockets: Vec<SocketNode>,
}

impl SocketNode {
    fn empty(socket: Socket) -> Self {
        Self {
            socket,
            fitted: None,
        }
    }
}

/// Where a socket is: its index among the gun's own sockets, then among the
/// sockets each upgrade on the way opened.
pub type SocketPath = Vec<u8>;

/// A socket reached by `GunBuild::walk`.
#[derive(Clone, Debug, PartialEq)]
pub struct WalkedSocket<'a> {
    pub path: SocketPath,
    pub node: &'a SocketNode,
}

/// The socket tree of one turret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GunBuild {
    pub sockets: Vec<SocketNode>,
}

impl GunBuild {
    /// A turret with nothing fitted: just its own sockets.
    pub fn new(kind: TurretKind) -> Self {
        Self {
            sockets: kind
                .sockets()
                .iter()
                .copied()
                .map(SocketNode::empty)
                .collect(),
        }
    }

    /// Whether `upgrade` is fitted anywhere in it.
    pub fn has(&self, upgrade: Upgrade) -> bool {
        (self.walk().iter())
            .any(|socket| (socket.node.fitted.as_ref()).is_some_and(|it| it.upgrade == upgrade))
    }

    pub fn node(&self, path: &[u8]) -> Option<&SocketNode> {
        let (first, rest) = path.split_first()?;
        let mut node = self.sockets.get(usize::from(*first))?;
        for index in rest {
            node = node.fitted.as_ref()?.sockets.get(usize::from(*index))?;
        }
        Some(node)
    }

    fn node_mut(&mut self, path: &[u8]) -> Option<&mut SocketNode> {
        let (first, rest) = path.split_first()?;
        let mut node = self.sockets.get_mut(usize::from(*first))?;
        for index in rest {
            node = node.fitted.as_mut()?.sockets.get_mut(usize::from(*index))?;
        }
        Some(node)
    }

    /// Whether `upgrade` can go in the empty socket at `path`.
    pub fn accepts(&self, kind: TurretKind, path: &[u8], upgrade: Upgrade) -> bool {
        // The coaxial gun's rounds are no shells, for what is made for those.
        let above = (path.split_last())
            .and_then(|(_, above)| self.node(above)?.fitted.as_ref())
            .map(|fitted| fitted.upgrade);
        path.len() <= MAX_DEPTH + 1
            && !(above == Some(Upgrade::Coax) && upgrade.only().is_some())
            && self
                .node(path)
                .is_some_and(|node| node.fitted.is_none() && upgrade.fits_on(node.socket, kind))
    }

    /// Fits `upgrade` into the empty socket at `path`. Returns false, and
    /// changes nothing, if the socket is missing, taken, or does not take it.
    pub fn fit(&mut self, kind: TurretKind, path: &[u8], upgrade: Upgrade) -> bool {
        if !self.accepts(kind, path, upgrade) {
            return false;
        }
        // An upgrade at the deepest level opens nothing more.
        let opens: &[Socket] = if path.len() > MAX_DEPTH {
            &[]
        } else {
            upgrade.opens()
        };
        let Some(node) = self.node_mut(path) else {
            return false;
        };
        node.fitted = Some(Fitted {
            upgrade,
            sockets: opens.iter().copied().map(SocketNode::empty).collect(),
        });
        true
    }

    /// Takes out the upgrade at `path` and everything fitted below it,
    /// in tree order.
    pub fn remove(&mut self, path: &[u8]) -> Vec<Upgrade> {
        let mut removed = Vec::new();
        if let Some(fitted) = self.node_mut(path).and_then(|node| node.fitted.take()) {
            collect(&fitted, &mut removed);
        }
        removed
    }

    /// Every socket in tree order: depth first, each upgrade's sockets
    /// right after it. Effects stack in this order.
    pub fn walk(&self) -> Vec<WalkedSocket<'_>> {
        let mut out = Vec::new();
        walk_into(&self.sockets, &mut Vec::new(), &mut out);
        out
    }
}

fn collect(fitted: &Fitted, out: &mut Vec<Upgrade>) {
    out.push(fitted.upgrade);
    for node in &fitted.sockets {
        if let Some(inner) = &node.fitted {
            collect(inner, out);
        }
    }
}

fn walk_into<'a>(nodes: &'a [SocketNode], path: &mut SocketPath, out: &mut Vec<WalkedSocket<'a>>) {
    for (index, node) in nodes.iter().enumerate() {
        path.push(index as u8);
        out.push(WalkedSocket {
            path: path.clone(),
            node,
        });
        if let Some(fitted) = &node.fitted {
            walk_into(&fitted.sockets, path, out);
        }
        path.pop();
    }
}
