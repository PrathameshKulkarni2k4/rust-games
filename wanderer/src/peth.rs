//! The peths of old Pune, and the road network that connects them.
//!
//! Replaces the square grid. Pune's old city grew around Shaniwar Wada, and its
//! streets run *radially* from the fort with width falling as you go outward:
//! arterials at the centre, narrow gallis inside the blocks. See docs/PUNE_MAP.md.
//!
//! Positions are in world metres at roughly 1:8 of reality, so the landmarks stay
//! within sight of one another - which is what makes the place navigable on foot.

use bevy::prelude::*;

/// One old-city neighbourhood.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Peth {
    Shaniwar,
    Budhwar,
    Kasba,
    Somwar,
    Mangalwar,
    Raviwar,
    Shukrawar,
    Guruwar,
    Sadashiv,
    Narayan,
}

impl Peth {
    pub fn name(self) -> &'static str {
        match self {
            Peth::Shaniwar => "SHANIWAR PETH",
            Peth::Budhwar => "BUDHWAR PETH",
            Peth::Kasba => "KASBA PETH",
            Peth::Somwar => "SOMWAR PETH",
            Peth::Mangalwar => "MANGALWAR PETH",
            Peth::Raviwar => "RAVIWAR PETH",
            Peth::Shukrawar => "SHUKRAWAR PETH",
            Peth::Guruwar => "GURUWAR PETH",
            Peth::Sadashiv => "SADASHIV PETH",
            Peth::Narayan => "NARAYAN PETH",
        }
    }

    /// Centre in world metres. Shaniwar Wada is at the origin; Budhwar sits just
    /// south of it, as it does in life, and the rest ring the fort.
    ///
    /// Laid out on a ring rather than by guesswork so that no two peths swallow
    /// each other - the tightest pair overlaps by 17 m, which is street-level
    /// blur, not a bug.
    pub fn centre(self) -> Vec2 {
        match self {
            Peth::Shaniwar => Vec2::new(0.0, 20.0),
            // 300 m south of the Delhi Darwaza in life; ~67 m at this scale
            Peth::Budhwar => Vec2::new(30.0, -60.0),
            Peth::Kasba => Vec2::new(152.0, 0.0),
            Peth::Somwar => Vec2::new(87.2, 124.5),
            Peth::Mangalwar => Vec2::new(-52.0, 142.8),
            Peth::Raviwar => Vec2::new(-146.8, 39.3),
            Peth::Guruwar => Vec2::new(-142.8, -52.0),
            Peth::Shukrawar => Vec2::new(-52.0, -142.8),
            Peth::Sadashiv => Vec2::new(76.0, -131.6),
            Peth::Narayan => Vec2::new(131.6, -76.0),
        }
    }

    /// How far the peth reaches. Old-city peths are compact.
    pub fn radius(self) -> f32 {
        match self {
            Peth::Shaniwar => 40.0,
            Peth::Budhwar => 45.0,
            _ => 48.0,
        }
    }

    /// Building height range in metres: the peths are low, two to four floors.
    pub fn heights(self) -> (f32, f32) {
        match self {
            // the fort and its immediate surroundings
            Peth::Shaniwar => (6.0, 14.0),
            // the busiest, tallest of the old peths
            Peth::Budhwar => (8.0, 18.0),
            _ => (5.0, 12.0),
        }
    }

    /// How tightly packed, 0..1.
    pub fn density(self) -> f32 {
        match self {
            Peth::Budhwar => 0.92,
            Peth::Kasba => 0.88,
            Peth::Shaniwar => 0.80,
            _ => 0.75,
        }
    }

    pub fn all() -> [Peth; 10] {
        [
            Peth::Shaniwar,
            Peth::Budhwar,
            Peth::Kasba,
            Peth::Somwar,
            Peth::Mangalwar,
            Peth::Raviwar,
            Peth::Guruwar,
            Peth::Shukrawar,
            Peth::Sadashiv,
            Peth::Narayan,
        ]
    }

    /// Which peth a point belongs to, if any.
    pub fn at(point: Vec2) -> Option<Peth> {
        let mut best: Option<(Peth, f32)> = None;
        for peth in Peth::all() {
            let distance = point.distance(peth.centre()) / peth.radius();
            if distance <= 1.0 && best.map(|(_, d)| distance < d).unwrap_or(true) {
                best = Some((peth, distance));
            }
        }
        best.map(|(peth, _)| peth)
    }
}

/// One stretch of road: a centre line with a width.
#[derive(Clone, Copy, Debug)]
pub struct Road {
    pub from: Vec2,
    pub to: Vec2,
    pub width: f32,
}

impl Road {
    pub fn new(from: Vec2, to: Vec2, width: f32) -> Road {
        Road { from, to, width }
    }

    /// How far a point is from the centre line, in metres.
    pub fn distance_to(&self, point: Vec2) -> f32 {
        let along = self.to - self.from;
        let length = along.length_squared();
        if length < 1e-6 {
            return point.distance(self.from);
        }
        let t = ((point - self.from).dot(along) / length).clamp(0.0, 1.0);
        point.distance(self.from + along * t)
    }

    pub fn blocks(&self, point: Vec2, margin: f32) -> bool {
        self.distance_to(point) < self.width * 0.5 + margin
    }

    pub fn centre(&self) -> Vec2 {
        (self.from + self.to) * 0.5
    }

    pub fn length(&self) -> f32 {
        self.from.distance(self.to)
    }

    pub fn angle(&self) -> f32 {
        let along = self.to - self.from;
        along.y.atan2(along.x)
    }
}

/// Road widths, in metres. Widest at the fort, narrowest inside blocks.
pub const ARTERIAL: f32 = 16.0;
pub const SECONDARY: f32 = 9.0;
pub const GALLI: f32 = 4.0;


/// A landmark inside a peth: an offset from the peth centre and the space it
/// needs kept clear of ordinary buildings.
#[derive(Clone, Copy, Debug)]
pub struct Landmark {
    pub name: &'static str,
    pub offset: Vec2,
    pub footprint: f32,
}

/// The landmarks in each peth, at their real relative positions.
pub fn landmarks(peth: Peth) -> Vec<Landmark> {
    match peth {
        // Dagdusheth Halwai Ganpati: a small temple, deep courtyard, right in the
        // busiest peth. Tambdi Jogeshwari a few lanes away.
        Peth::Budhwar => vec![
            Landmark { name: "Dagdusheth Ganpati", offset: Vec2::new(0.0, -12.0), footprint: 15.0 },
            Landmark { name: "Tambdi Jogeshwari", offset: Vec2::new(24.0, 18.0), footprint: 10.0 },
        ],
        _ => Vec::new(),
    }
}

/// The streets inside one peth: two crossing secondaries and a scatter of gallis.
/// Deliberately irregular - a peth laid out on a grid is not a peth.
pub fn local_roads(peth: Peth) -> Vec<Road> {
    let centre = peth.centre();
    let radius = peth.radius();
    let mut roads = Vec::new();

    // two secondaries crossing the peth, at angles that differ per peth so no two
    // neighbourhoods look stamped from the same mould
    let skew = (peth as i32) as f32 * 0.7;
    for step in 0..2 {
        let angle = skew + step as f32 * 1.35;
        let direction = Vec2::new(angle.cos(), angle.sin());
        let from = centre - direction * radius;
        let to = centre + direction * radius;
        roads.push(Road::new(from, to, SECONDARY));
    }

    // gallis: short, at the golden angle, so no two run parallel
    for step in 0..8 {
        let angle = step as f32 * 2.399_963 + skew;
        let inner = radius * (0.15 + (step as f32 * 0.37).sin().abs() * 0.3);
        let outer = radius * (0.55 + (step as f32 * 0.61).cos().abs() * 0.4);
        let from = centre + Vec2::new(angle.cos(), angle.sin()) * inner;
        let to = centre + Vec2::new((angle + 0.8).cos(), (angle + 0.8).sin()) * outer;
        roads.push(Road::new(from, to, GALLI));
    }

    roads
}

/// The whole network: arterials radiating from the fort, two rings, and lanes.
pub fn road_network() -> Vec<Road> {
    let fort = Vec2::ZERO;
    let mut roads = Vec::new();

    // Arterials leave the fort at deliberately uneven angles. Evenly spaced spokes
    // read as a wheel; the old city's do not.
    let spokes = [
        0.35f32, 0.95, 1.55, 2.05, 2.65, 3.20, 3.85, 4.35, 4.95, 5.55, 6.05,
    ];
    for (index, angle) in spokes.iter().enumerate() {
        let direction = Vec2::new(angle.cos(), angle.sin());
        // uneven lengths, so the city does not look stamped
        let reach = 150.0 + (index as f32 * 37.0) % 70.0;
        roads.push(Road::new(fort, fort + direction * reach, ARTERIAL));
    }

    // Two rings, offset from the spokes so they cross rather than touch.
    for (radius, width) in [(70.0f32, SECONDARY), (145.0, SECONDARY)] {
        let segments = 14;
        for step in 0..segments {
            let a = step as f32 / segments as f32 * std::f32::consts::TAU;
            let b = (step + 1) as f32 / segments as f32 * std::f32::consts::TAU;
            let wobble = radius + (step as f32 * 1.7).sin() * 6.0;
            let from = Vec2::new(a.cos(), a.sin()) * wobble;
            let to = Vec2::new(b.cos(), b.sin()) * (wobble + 4.0);
            roads.push(Road::new(from, to, width));
        }
    }

    // Gallis: short, irregular, inside the peths. These are what you get lost in.
    for peth in Peth::all() {
        let centre = peth.centre();
        for step in 0..14 {
            let angle = step as f32 * 2.399_963; // golden angle: no two parallel
            let inner = peth.radius() * 0.25;
            let outer = peth.radius() * 0.85;
            let from = centre + Vec2::new(angle.cos(), angle.sin()) * inner;
            let to = centre + Vec2::new((angle + 0.9).cos(), (angle + 0.9).sin()) * outer;
            roads.push(Road::new(from, to, GALLI));
        }
    }

    roads
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WORLD_HALF;

    #[test]
    fn every_peth_is_inside_the_world() {
        for peth in Peth::all() {
            let centre = peth.centre();
            assert!(
                centre.x.abs() + peth.radius() <= WORLD_HALF,
                "{:?} reaches outside the world",
                peth
            );
            assert!(centre.y.abs() + peth.radius() <= WORLD_HALF, "{:?} too far", peth);
        }
    }

    /// The peths must not sit on top of each other, or "which peth am I in" has
    /// no answer.
    #[test]
    fn peths_do_not_overlap_much() {
        let all = Peth::all();
        for i in 0..all.len() {
            for j in (i + 1)..all.len() {
                let a = all[i];
                let b = all[j];
                let gap = a.centre().distance(b.centre()) - (a.radius() + b.radius());
                let overlap = -gap;
                assert!(gap > -25.0, "{a:?} and {b:?} overlap by {overlap} m");
            }
        }
    }

    /// Budhwar Peth is a few hundred metres from the fort in life, and the two
    /// landmarks are meant to be within sight of each other in the game.
    #[test]
    fn budhwar_is_next_to_the_fort() {
        let gap = Peth::Budhwar.centre().distance(Vec2::ZERO);
        assert!(gap < 90.0, "Budhwar is {gap} m from the fort, too far to see");
    }

    #[test]
    fn a_point_resolves_to_the_right_peth() {
        for peth in Peth::all() {
            assert_eq!(Peth::at(peth.centre()), Some(peth), "{peth:?} centre");
        }
        // far outside every peth
        assert_eq!(Peth::at(Vec2::new(WORLD_HALF - 1.0, WORLD_HALF - 1.0)), None);
    }

    /// Roads must stay inside the world, and there must be a mix of widths -
    /// a network of all-arterials is not a city.
    #[test]
    fn the_network_fits_and_has_a_hierarchy() {
        let roads = road_network();
        assert!(roads.len() > 50, "only {} roads", roads.len());

        for road in &roads {
            for end in [road.from, road.to] {
                assert!(
                    end.x.abs() <= WORLD_HALF + 30.0 && end.y.abs() <= WORLD_HALF + 30.0,
                    "road end {end:?} is outside the world"
                );
            }
        }

        let arterials = roads.iter().filter(|r| r.width == ARTERIAL).count();
        let gallis = roads.iter().filter(|r| r.width == GALLI).count();
        assert!(arterials > 5, "no arterials");
        assert!(gallis > 40, "the peths have no lanes");
    }

    /// The fort must be the hub: every arterial starts there.
    #[test]
    fn arterials_radiate_from_the_fort() {
        for road in road_network().iter().filter(|r| r.width == ARTERIAL) {
            assert!(
                road.from.distance(Vec2::ZERO) < 1.0,
                "an arterial starts {:?}, not at the fort",
                road.from
            );
        }
    }

    #[test]
    fn distance_to_a_road_is_sane() {
        let road = Road::new(Vec2::ZERO, Vec2::new(10.0, 0.0), 4.0);
        assert!(road.distance_to(Vec2::new(5.0, 0.0)) < 0.01);
        assert!((road.distance_to(Vec2::new(5.0, 3.0)) - 3.0).abs() < 0.01);
        // past the end, distance is to the end point
        assert!((road.distance_to(Vec2::new(13.0, 0.0)) - 3.0).abs() < 0.01);
    }
}
