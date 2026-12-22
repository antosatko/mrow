//! The shops of a town that serve the player: gunsmiths, outfitters and
//! garages in houses along the wide streets, each with a bay to pull up in,
//! and the town hall by the market.

use bevy::prelude::*;

use super::{
    Town,
    houses::{Building, Front, Style, Trade},
};

/// Something to visit in a town.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    /// The market place.
    Square,
    Park,
    Trade(Trade),
}

/// What a town has, in the order they are found houses for.
const TRADES: [Trade; 6] = [
    Trade::Gunsmith,
    Trade::Outfitter,
    Trade::Garage,
    Trade::Gunsmith,
    Trade::Outfitter,
    Trade::Garage,
];
/// Least distance between two of them, and from the market, in metres.
const APART: f32 = 85.0;
const FROM_MARKET: f32 = 55.0;
/// Size of a bay along the street and across it.
pub(super) const BAY: Vec2 = Vec2::new(8.0, 2.6);
/// How far from the middle of its bay a shop still serves.
const SERVES: f32 = 8.5;

/// A shop that serves the player, and where a car stops for it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Serving {
    pub trade: Trade,
    /// The middle of its bay, relative to the town's centre until the town
    /// hands it out.
    pub bay: Vec2,
    /// The way the street runs there.
    pub along: Vec2,
}

impl Serving {
    pub fn reaches(&self, at: Vec2) -> bool {
        self.bay.distance(at) < SERVES
    }
}

/// Gives houses of `town` their trades, nearest the centre first.
pub(super) fn settle(town: &mut Town, market: Vec2) {
    let mut fitting: Vec<(usize, Serving)> = (town.buildings.iter().enumerate())
        .filter(|(_, house)| {
            matches!(house.style, Style::OldTown | Style::Inner) && house.size().x > 7.5
        })
        .filter_map(|(i, house)| Some((i, bay(town, house)?)))
        .collect();
    fitting.sort_by(|a, b| a.1.bay.length().total_cmp(&b.1.bay.length()));
    let mut chosen: Vec<(usize, Serving)> = Vec::new();
    for trade in TRADES {
        let spot = (fitting.iter()).find(|(i, spot)| {
            let wide = trade != Trade::Garage || town.buildings[*i].size().x > 9.0;
            wide && spot.bay.distance(market) > FROM_MARKET
                && (chosen.iter()).all(|(_, other)| other.bay.distance(spot.bay) > APART)
        });
        if let Some(&(i, spot)) = spot {
            chosen.push((i, Serving { trade, ..spot }));
        }
    }
    for (i, serving) in chosen {
        let house = &mut town.buildings[i];
        house.front = Front::Trade(serving.trade);
        house.height = house.height.max(7.4);
        town.servings.push(serving);
    }
    // The town hall looks on to the market place.
    let hall = (0..town.buildings.len())
        .filter(|&i| {
            let house = &town.buildings[i];
            matches!(house.style, Style::OldTown | Style::Inner)
                && house.size().x > 9.0
                && !matches!(house.front, Front::Trade(_))
        })
        .min_by(|&a, &b| {
            let distance = |i: usize| town.buildings[i].center().distance(market);
            distance(a).total_cmp(&distance(b))
        });
    if let Some(hall) = hall {
        let house = &mut town.buildings[hall];
        house.front = Front::Hall;
        house.height = house.height.max(10.5);
    }
}

/// The bay in front of a house, if a wide street runs right past it.
fn bay(town: &Town, house: &Building) -> Option<Serving> {
    let front = house.corners[0].midpoint(house.corners[1]);
    let out = -(house.corners[1] - house.corners[0])
        .normalize_or_zero()
        .perp();
    let street = town.wide_street(front, 4.5)?;
    let along = (street.1 - street.0).normalize_or(Vec2::X);
    // It has to face that street, clear of the junctions at its ends.
    let kerb = town.off_street(front);
    let bay = front + out * (kerb + BAY.y / 2.0 + 0.1);
    let (from_start, to_end) = (bay.distance(street.0), bay.distance(street.1));
    let clear = [-0.5, 0.5].iter().all(|side| {
        let end = bay + along * (BAY.x * side) + out * -(BAY.y / 2.0 + 0.6);
        town.off_street(end) > 0.0 && town.off_street(end) < 1.6
    });
    (out.dot(along).abs() < 0.2 && clear && from_start.min(to_end) > 3.0).then_some(Serving {
        trade: Trade::Garage,
        bay,
        along,
    })
}
