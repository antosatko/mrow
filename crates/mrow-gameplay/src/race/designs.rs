//! The cars that races bring, put together from the parts and paint of the
//! car editor (`parts.rs`). Their names are in the strings by race, under
//! `race.car`.

use crate::parts::{CustomCar, Finish, Paint, PartSlot as Slot, Pattern};

const fn paint(color: [u8; 3], second: [u8; 3], finish: Finish, pattern: Pattern) -> Paint {
    Paint {
        color,
        second,
        finish,
        pattern,
    }
}

const fn rims(color: [u8; 3]) -> Paint {
    paint(color, color, Finish::Metallic, Pattern::Plain)
}

const WHITE: [u8; 3] = [232, 230, 222];
const BLACK: [u8; 3] = [22, 23, 25];
const STEEL: [u8; 3] = [128, 130, 134];
const GOLD: [u8; 3] = [196, 150, 60];

/// Blue with white stripes, low and winged.
pub(super) const RING_ROAD: CustomCar = CustomCar::designed(
    &[
        (Slot::Cabin, "fastback"),
        (Slot::Nose, "wedge"),
        (Slot::Tail, "sport"),
        (Slot::Sides, "sport"),
        (Slot::FrontBumper, "splitter"),
        (Slot::RearBumper, "diffuser"),
        (Slot::Skirts, "sport"),
        (Slot::Arches, "wide"),
        (Slot::Wing, "gt"),
        (Slot::Rims, "mesh"),
        (Slot::Tyres, "slick"),
    ],
    paint([28, 82, 160], WHITE, Finish::Gloss, Pattern::Stripes),
    rims(GOLD),
);

/// An old estate with wooden sides and whitewall tyres.
pub(super) const TRAIN: CustomCar = CustomCar::designed(
    &[
        (Slot::Cabin, "estate"),
        (Slot::Nose, "retro"),
        (Slot::Tail, "retro"),
        (Slot::Sides, "woody"),
        (Slot::FrontBumper, "chrome"),
        (Slot::RearBumper, "chrome"),
        (Slot::Wing, "none"),
        (Slot::Rims, "wire"),
        (Slot::Tyres, "whitewall"),
    ],
    paint([27, 84, 52], WHITE, Finish::Gloss, Pattern::TwoTone),
    rims(WHITE),
);

/// Black with flames.
pub(super) const CHASED: CustomCar = CustomCar::designed(
    &[
        (Slot::Cabin, "saloon"),
        (Slot::Nose, "muscle"),
        (Slot::Tail, "sport"),
        (Slot::RearBumper, "none"),
        (Slot::Wing, "ducktail"),
        (Slot::Rims, "deep"),
        (Slot::Engine, "tuned"),
    ],
    paint(BLACK, [206, 74, 18], Finish::Gloss, Pattern::Flames),
    rims(STEEL),
);

/// A bare cage in orange checks.
pub(super) const STOWAWAY: CustomCar = CustomCar::designed(
    &[
        (Slot::Cabin, "cage"),
        (Slot::Nose, "rally"),
        (Slot::Sides, "stripped"),
        (Slot::Tail, "utility"),
        (Slot::Arches, "bolted"),
        (Slot::Skirts, "none"),
        (Slot::Wing, "none"),
        (Slot::Rims, "beadlock"),
    ],
    paint([206, 74, 18], WHITE, Finish::Gloss, Pattern::Checker),
    rims(BLACK),
);

/// A camouflaged mud runner.
pub(super) const DEAD_HEAT: CustomCar = CustomCar::designed(
    &[
        (Slot::Cabin, "cage"),
        (Slot::Nose, "offroad"),
        (Slot::Sides, "stripped"),
        (Slot::Tail, "utility"),
        (Slot::FrontBumper, "bullbar"),
        (Slot::RearBumper, "bar"),
        (Slot::Arches, "fenders"),
        (Slot::Skirts, "sliders"),
        (Slot::Wing, "none"),
        (Slot::Rims, "beadlock"),
        (Slot::Tyres, "mud"),
    ],
    paint([22, 116, 122], BLACK, Finish::Matte, Pattern::Camouflage),
    rims(BLACK),
);

/// Yellow and black, on gravel tyres, to be seen in a storm.
pub(super) const SPOTLIGHT: CustomCar = CustomCar::designed(
    &[
        (Slot::Nose, "rally"),
        (Slot::Sides, "sport"),
        (Slot::Tail, "sport"),
        (Slot::FrontBumper, "splitter"),
        (Slot::Arches, "wide"),
        (Slot::Wing, "rally"),
        (Slot::Rims, "turbine"),
        (Slot::Tyres, "gravel"),
        (Slot::Engine, "tuned"),
    ],
    paint([222, 163, 24], BLACK, Finish::Gloss, Pattern::Band),
    rims(WHITE),
);

/// A worn pickup in woodland colours.
pub(super) const OLD_SOLDIER: CustomCar = CustomCar::designed(
    &[
        (Slot::Cabin, "pickup"),
        (Slot::Nose, "offroad"),
        (Slot::Tail, "utility"),
        (Slot::FrontBumper, "skid"),
        (Slot::RearBumper, "bar"),
        (Slot::Arches, "fenders"),
        (Slot::Wing, "none"),
        (Slot::Rims, "steel"),
        (Slot::Tyres, "mud"),
    ],
    paint(
        [84, 88, 62],
        [106, 62, 36],
        Finish::Worn,
        Pattern::Camouflage,
    ),
    rims([84, 88, 62]),
);

/// A red wedge.
pub(super) const HOUNDS: CustomCar = CustomCar::designed(
    &[
        (Slot::Cabin, "fastback"),
        (Slot::Nose, "wedge"),
        (Slot::Tail, "sport"),
        (Slot::Sides, "sport"),
        (Slot::FrontBumper, "none"),
        (Slot::RearBumper, "diffuser"),
        (Slot::Wing, "ducktail"),
        (Slot::Rims, "turbine"),
        (Slot::Engine, "turbine"),
    ],
    paint([153, 18, 13], BLACK, Finish::Metallic, Pattern::TwoTone),
    rims(GOLD),
);

/// A light wrecker in warning stripes: it has to get away from raiders.
pub(super) const BAD_HARVEST: CustomCar = CustomCar::designed(
    &[
        (Slot::Cabin, "cage"),
        (Slot::Nose, "offroad"),
        (Slot::Sides, "stripped"),
        (Slot::Tail, "utility"),
        (Slot::FrontBumper, "bullbar"),
        (Slot::RearBumper, "none"),
        (Slot::Arches, "bolted"),
        (Slot::Skirts, "none"),
        (Slot::Wing, "none"),
        (Slot::Rims, "beadlock"),
        (Slot::Tyres, "mud"),
    ],
    paint([222, 163, 24], BLACK, Finish::Worn, Pattern::Hazard),
    rims(BLACK),
);

/// A white hill climber with orange stripes, high on gravel tyres.
pub(super) const SWITCHBACK: CustomCar = CustomCar::designed(
    &[
        (Slot::Cabin, "hatch"),
        (Slot::Nose, "offroad"),
        (Slot::Tail, "sport"),
        (Slot::Sides, "stripped"),
        (Slot::FrontBumper, "skid"),
        (Slot::RearBumper, "bar"),
        (Slot::Arches, "fenders"),
        (Slot::Skirts, "sliders"),
        (Slot::Wing, "gt"),
        (Slot::Rims, "beadlock"),
        (Slot::Tyres, "gravel"),
        (Slot::Engine, "v8"),
    ],
    paint(WHITE, [206, 74, 18], Finish::Worn, Pattern::Stripes),
    rims([206, 74, 18]),
);

/// White and red, bare of all that weighs, with a tail to fly by.
pub(super) const THREE_LANDINGS: CustomCar = CustomCar::designed(
    &[
        (Slot::Cabin, "fastback"),
        (Slot::Nose, "wedge"),
        (Slot::Sides, "stripped"),
        (Slot::Tail, "sport"),
        (Slot::RearBumper, "none"),
        (Slot::Skirts, "none"),
        (Slot::Wing, "gt"),
        (Slot::Rims, "wire"),
    ],
    paint(WHITE, [196, 38, 34], Finish::Gloss, Pattern::Stripes),
    rims(STEEL),
);

/// Sea green, flat and wide.
pub(super) const SKIPPING_STONES: CustomCar = CustomCar::designed(
    &[
        (Slot::Nose, "rally"),
        (Slot::Sides, "sport"),
        (Slot::Tail, "sport"),
        (Slot::FrontBumper, "splitter"),
        (Slot::RearBumper, "diffuser"),
        (Slot::Skirts, "sport"),
        (Slot::Arches, "wide"),
        (Slot::Wing, "ducktail"),
        (Slot::Rims, "turbine"),
    ],
    paint([24, 128, 118], WHITE, Finish::Gloss, Pattern::TwoTone),
    rims(WHITE),
);

/// Rusty red, and all that is left of a buggy.
pub(super) const DEAD_ENGINE: CustomCar = CustomCar::designed(
    &[
        (Slot::Cabin, "cage"),
        (Slot::Nose, "offroad"),
        (Slot::Sides, "stripped"),
        (Slot::Tail, "utility"),
        (Slot::FrontBumper, "bullbar"),
        (Slot::RearBumper, "none"),
        (Slot::Arches, "bolted"),
        (Slot::Skirts, "none"),
        (Slot::Wing, "none"),
        (Slot::Rims, "beadlock"),
        (Slot::Tyres, "mud"),
    ],
    paint([132, 58, 34], STEEL, Finish::Matte, Pattern::Camouflage),
    rims(STEEL),
);
