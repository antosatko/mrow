//! Tests that saves keep their format.

use super::*;

fn sample() -> SaveData {
    use crate::weapons::{MountedTurret, TurretKind, Upgrade};
    let mut mortar = MountedTurret::new(TurretKind::Mortar);
    assert!(mortar.build.fit(mortar.kind, &[3], Upgrade::Shrapnel));
    assert!(mortar.build.fit(mortar.kind, &[3, 0], Upgrade::Explosive));
    assert!(
        mortar
            .build
            .fit(mortar.kind, &[3, 0, 0], Upgrade::Incendiary)
    );
    assert!(mortar.build.fit(mortar.kind, &[0], Upgrade::RapidCycle));
    SaveData {
        seed: 1234,
        position: Vec3::new(10.5, 3.25, -40.0),
        yaw: 1.5,
        odometer: 812.5,
        build: {
            use crate::parts::{CustomCar, Finish, Paint, PartSlot, Pattern};
            let mut car = CustomCar::default();
            assert!(car.fit(PartSlot::Cabin, "pickup"));
            assert!(car.fit(PartSlot::Armour, "heavy"));
            car.set_paint(
                PartSlot::Nose,
                Paint {
                    color: [0, 171, 9],
                    second: [255, 16, 1],
                    finish: Finish::Worn,
                    pattern: Pattern::Flames,
                },
            );
            crate::vehicle::VehicleBuild::refitted(car)
        },
        durability: 0.625,
        loadout: crate::weapons::Loadout {
            gun: MountedTurret::new(TurretKind::Railgun),
            spare: vec![mortar],
        },
        armory: crate::weapons::Armory {
            stash: vec![Upgrade::Choke, Upgrade::Incendiary, Upgrade::Choke],
        },
        found: crate::pickups::FoundPickups([(0, 0), (-3, 7)].into_iter().collect()),
        utilities: {
            let mut utilities = Utilities::starting(Utility::Mines);
            utilities.add(Utility::Glider);
            utilities.add(Utility::LuckyCat);
            utilities.fit(Utility::Glider);
            utilities
        },
        scrap: Scrap(75),
        sold: SoldWares([(-2, 5, 3), (0, 1, 0)].into_iter().collect()),
        visits: Visits {
            mended: [((-2, 5, 1), 3)].into_iter().collect(),
            blown: [((4, -1), 3)].into_iter().collect(),
            cleared: [((-812, 1430), 3)].into_iter().collect(),
            laid: [((0, -2), 4)].into_iter().collect(),
            stopped: [((-812, 95), 3)].into_iter().collect(),
            sacked: [((6, -2), 3)].into_iter().collect(),
            rescued: [(-1, 9)].into_iter().collect(),
            rested: [(3, -2)].into_iter().collect(),
        },
        raid: Some(SavedRaid {
            station: IVec2::new(-812, 95),
            side: -1.0,
            facing: 1.0,
            way: -1.0,
            x: -212.5,
            roused: true,
            wagons: Some([320.0, 0.0, 612.5, 700.0, 880.0, 1.5, 0.0]),
        }),
        deliveries: {
            let mut deliveries = Deliveries::default();
            let mut haul =
                "fuel town -3 7 -1702.5 4310.25 1412.5 2210 104 0.75 1".split_whitespace();
            deliveries.parse_haul(&mut haul).expect("a haul loads");
            deliveries
        },
        transmitter: Transmitter {
            masts: [(-640, 1210), (77, 3)].into_iter().collect(),
            won: true,
            wait: 61.5,
            clear: false,
        },
        story: {
            let mut story = Story::default();
            for line in [
                "grave -310.5 2.25 1200 6",
                "spared 9",
                "errand 2085 1.5 -3145.25 0122",
                "grudge hunted -3 7 -1702.5 4310.25",
                "ghost beaten",
            ] {
                let mut parts = line.split_whitespace();
                let key = parts.next().expect("a key");
                story.parse(key, &mut parts).expect("the ghost loads");
            }
            story
        },
        weather: WeatherClock {
            now: 754.25,
            heard: 1200.5,
            skipped: 7.25,
            chosen: Some((WeatherKind::Storm, 900.0)),
        },
        mode: GameMode::Zen,
        rules: DriveRules {
            threat: Threat::Calm,
            weather: Some(WeatherKind::Fog),
        },
        name: Some("Coast road".into()),
    }
}

#[test]
fn saves_round_trip_through_the_file_text() {
    let save = sample();
    assert_eq!(parse_save(&serialize_save(&save)), Some(save));
}

#[test]
fn version_2_saves_load_with_the_new_stats_and_a_stock_turret() {
    let text = "version 2\nseed 7\npos 1 2 3\nyaw 0\nodometer 5\nmode zen\nvehicle rally 6 6 6 4 3\ndurability 0.5\n";
    let save = parse_save(text).expect("a version 2 save loads");
    let spec = crate::vehicle::VehicleModel::Rally.spec();
    assert_eq!(&save.build.levels[..5], &[6, 6, 6, 4, 3]);
    assert_eq!(save.build.levels[5], spec.ranges[5].0);
    assert_eq!(save.loadout, crate::weapons::Loadout::default());
}

#[test]
fn damaged_lines_cost_only_what_they_say() {
    let damaged = serialize_save(&sample())
        .lines()
        .map(|line| match line.split(' ').next() {
            Some("pos") => "pos 1e30 5 -1e30\n".to_owned(),
            Some("weather") => "weather 1e38 1e38 1e38\n".to_owned(),
            Some("vehicle") => "vehicle zeppelin 1\n".to_owned(),
            Some("chosen") => "chosen storm 1e38\n".to_owned(),
            _ => format!("{line}\n"),
        })
        .collect::<String>();
    let save = parse_save(&damaged).expect("the rest still loads");
    assert_eq!(save.position, Vec3::ZERO);
    assert!(save.weather.now <= LONGEST);
    assert!(
        save.weather
            .chosen
            .is_some_and(|(_, end)| end <= 2.0 * LONGEST)
    );
    assert_eq!(save.scrap, sample().scrap);
    assert_eq!(parse_save("not a save"), None);
}
