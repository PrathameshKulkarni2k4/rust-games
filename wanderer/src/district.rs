//! The districts of a compressed Pune.
//!
//! The world is a 15x15 grid of blocks. Districts are five blocks wide, so the
//! grid is three districts across and three deep. Each one gets its own palette,
//! height range and density, so crossing from one into the next is visible from
//! the street rather than only on the minimap.
//!
//! Real places, deliberately compressed: Old City around Shaniwar Wada, FC Road's
//! mid-rise strip, and Koregaon Park's low green lanes. At 15 blocks of 31 m the
//! world is 465 m across - about a tenth of real Pune, which is the scale at
//! which landmarks still read and the whole thing still runs.

use bevy::prelude::*;

use crate::config::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum District {
    /// Old City: stone, low and dense, Shaniwar Wada at its heart.
    OldCity,
    /// FC Road: mid-rise, busy, glass and concrete.
    FcRoad,
    /// Koregaon Park: low bungalows, trees, quiet.
    KoregaonPark,
}

impl District {
    /// Which district a block belongs to, from its grid position.
    pub fn at(gx: i32, gz: i32) -> District {
        // three across, three deep, alternating so neighbours contrast
        let across = (gx / BLOCKS_PER_DISTRICT).clamp(0, 2);
        let down = (gz / BLOCKS_PER_DISTRICT).clamp(0, 2);
        match (across + down) % 3 {
            0 => District::OldCity,
            1 => District::FcRoad,
            _ => District::KoregaonPark,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            District::OldCity => "OLD CITY",
            District::FcRoad => "FC ROAD",
            District::KoregaonPark => "KOREGAON PARK",
        }
    }

    /// Height range for buildings, metres.
    pub fn heights(self) -> (f32, f32) {
        match self {
            // heritage: wide but low
            District::OldCity => (5.0, 12.0),
            // commercial strip: the tallest thing in the city
            District::FcRoad => (10.0, 38.0),
            // bungalows and low apartments
            District::KoregaonPark => (4.0, 9.0),
        }
    }

    /// How likely a block is to hold three buildings instead of two.
    pub fn density(self) -> f32 {
        match self {
            District::OldCity => 0.75,
            District::FcRoad => 0.55,
            District::KoregaonPark => 0.25,
        }
    }

    /// Fraction of blocks left empty, for parks and setbacks.
    pub fn emptiness(self) -> f32 {
        match self {
            District::OldCity => 0.04,
            District::FcRoad => 0.05,
            District::KoregaonPark => 0.35,
        }
    }

    /// Trees per block.
    pub fn trees(self) -> i32 {
        match self {
            District::OldCity => 0,
            District::FcRoad => 1,
            District::KoregaonPark => 4,
        }
    }

    /// Palette, as a weighted list the generator picks from.
    pub fn palette(self) -> [u8; 4] {
        // 0 concrete, 1 brick, 2 glass, 3 stone
        match self {
            District::OldCity => [1, 3, 3, 1],
            District::FcRoad => [0, 0, 2, 0],
            District::KoregaonPark => [0, 3, 1, 0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every block on the grid must belong to a real district, and the three
    /// must all actually appear - otherwise the world is one district repeated.
    #[test]
    fn every_block_belongs_to_a_district_and_all_three_appear() {
        let mut seen = std::collections::HashSet::new();
        for gx in 0..BLOCKS_PER_SIDE {
            for gz in 0..BLOCKS_PER_SIDE {
                seen.insert(format!("{:?}", District::at(gx, gz)));
            }
        }
        assert_eq!(seen.len(), 3, "expected three districts, found {seen:?}");
    }

    /// Neighbouring districts must differ, or crossing a border is invisible.
    #[test]
    fn adjacent_districts_differ() {
        for gx in 1..BLOCKS_PER_SIDE {
            for gz in 0..BLOCKS_PER_SIDE {
                let here = District::at(gx, gz);
                let left = District::at(gx - 1, gz);
                // only assert across a district boundary
                if gx % BLOCKS_PER_DISTRICT == 0 {
                    assert_ne!(here, left, "no change crossing at gx={gx}, gz={gz}");
                }
            }
        }
    }

    /// Heights must be sane: above the player and below the sky.
    #[test]
    fn height_ranges_are_sane() {
        for d in [District::OldCity, District::FcRoad, District::KoregaonPark] {
            let (low, high) = d.heights();
            assert!(low > 0.0 && high > low, "{d:?} has heights {low}..{high}");
            assert!(high < 60.0, "{d:?} is unreasonably tall at {high}");
        }
    }

    /// FC Road is the commercial strip, so it must be the tallest - that contrast
    /// is the whole point of having districts.
    #[test]
    fn the_commercial_district_is_the_tallest() {
        let fc = District::FcRoad.heights().1;
        assert!(fc > District::OldCity.heights().1);
        assert!(fc > District::KoregaonPark.heights().1);
    }

    #[test]
    fn palettes_are_valid_indices() {
        for d in [District::OldCity, District::FcRoad, District::KoregaonPark] {
            for slot in d.palette() {
                assert!(slot <= 3, "{d:?} asked for material {slot}");
            }
        }
    }
}
