#!/usr/bin/env python3
"""Turn OpenStreetMap GeoJSON into Rust data for the game.

GeoLibre (https://web.geolibre.app) downloads OSM buildings and roads through
Overpass and exports them as GeoJSON. This converts that GeoJSON into the two
data files the game reads:

    budhwar_streets.rs    road segments
    budhwar_buildings.rs  building footprints

The projection and scale must match what budhwar_streets.rs already uses, or the
new geometry will not line up with the streets that are already in the game.

Usage:
    python3 tools/osm_to_rust.py --buildings buildings.geojson --roads roads.geojson
    python3 tools/osm_to_rust.py --buildings b.geojson --roads r.geojson --write

Without --write it only prints what it would produce, which is the safer default.
"""
import argparse
import json
import math
import os

# Must match the transform used to generate budhwar_streets.rs
LAT0 = 18.51775
LON0 = 73.85775
CROP = 430.0
TARGET = 215.0
SCALE = TARGET / CROP

# OSM highway tag -> street class used by the game
HIGHWAY_CLASS = {
    "motorway": 2, "motorway_link": 2, "trunk": 2, "trunk_link": 2,
    "primary": 2, "primary_link": 2, "secondary": 2, "secondary_link": 2,
    "tertiary": 1, "tertiary_link": 1, "unclassified": 1,
    "residential": 1, "living_street": 1,
    "service": 0, "footway": 0, "pedestrian": 0, "path": 0, "steps": 0,
    "alley": 0, "crossing": 0, "track": 0,
}
# tags that are not drivable roads at all
NOT_A_ROAD = {"traffic_signals", "bus_stop", "platform", "street_lamp",
              "crossing", "stop", "give_way", "turning_circle", "mini_roundabout"}


def project(lon, lat):
    """WGS84 -> game metres, matching budhwar_streets.rs"""
    x = (lon - LON0) * 111320.0 * math.cos(math.radians(LAT0))
    y = -(lat - LAT0) * 110540.0
    return x * SCALE, y * SCALE


def inside(x, y, limit=TARGET):
    return abs(x) <= limit and abs(y) <= limit


def parse_length(value):
    """OSM length tags are free text: "12", "12 m", "30-40m", "~9", "100'".

    Returns metres, or None. A range takes the midpoint, because half a building
    is better than a crash and better than a default.
    """
    if value is None:
        return None
    text = str(value).strip().lower()
    if not text:
        return None
    feet = text.endswith("'") or text.endswith("ft")
    text = text.replace("'", "").replace("ft", "").replace("m", "").replace("~", "").strip()

    def number(part):
        try:
            return float(part)
        except ValueError:
            digits = "".join(c for c in part if c.isdigit() or c == ".")
            try:
                return float(digits)
            except ValueError:
                return None

    if "-" in text:
        parts = [p for p in text.split("-") if p.strip()]
        values = [number(p) for p in parts]
        values = [v for v in values if v is not None]
        if not values:
            return None
        metres = sum(values) / len(values)
    else:
        metres = number(text)
        if metres is None:
            return None
    return metres * 0.3048 if feet else metres


# Fallback heights by building type, for the 96% of OSM buildings with no height.
BUILDING_HEIGHT = {
    "residential": 9.5, "apartments": 15.0, "house": 7.0, "detached": 7.0,
    "commercial": 12.0, "retail": 9.0, "office": 16.0, "hotel": 18.0,
    "temple": 8.0, "place_of_worship": 8.0, "school": 10.0, "college": 12.0,
    "hospital": 15.0, "industrial": 8.0, "warehouse": 8.0, "garage": 3.0,
    "garages": 3.0, "shed": 3.5, "hut": 3.0, "roof": 4.0, "yes": 9.0,
}

def rings(geometry):
    """Every ring of a Polygon or MultiPolygon, outer and inner."""
    kind = geometry.get("type")
    coords = geometry.get("coordinates") or []
    if kind == "Polygon":
        return [coords[0]] if coords else []
    if kind == "MultiPolygon":
        return [poly[0] for poly in coords if poly]
    return []


def longest_edge_angle(points):
    """Angle of the longest edge: a good guess at which way a building faces."""
    best, angle = -1.0, 0.0
    for a, b in zip(points, points[1:] + points[:1]):
        dx, dy = b[0] - a[0], b[1] - a[1]
        length = dx * dx + dy * dy
        if length > best:
            best, angle = length, math.atan2(dy, dx)
    return angle


def fit_rectangle(points):
    """Rotate the footprint onto its longest edge and take the bounding box.

    Real footprints are rarely axis-aligned; this gives a rectangle that follows
    the building rather than the world axes, which is what makes a street look
    like a street.
    """
    angle = longest_edge_angle(points)
    cos_a, sin_a = math.cos(-angle), math.sin(-angle)
    rotated = [(x * cos_a - y * sin_a, x * sin_a + y * cos_a) for x, y in points]
    xs = [p[0] for p in rotated]
    ys = [p[1] for p in rotated]
    cx, cy = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
    width, depth = max(xs) - min(xs), max(ys) - min(ys)
    # rotate the centre back
    cos_b, sin_b = math.cos(angle), math.sin(angle)
    return (cx * cos_b - cy * sin_b, cx * sin_b + cy * cos_b, width, depth, angle)


def read_features(path):
    with open(path) as handle:
        data = json.load(handle)
    if data.get("type") == "FeatureCollection":
        return data.get("features") or []
    if data.get("type") == "Feature":
        return [data]
    return []


def buildings_from(path):
    out = []
    for feature in read_features(path):
        geometry = feature.get("geometry") or {}
        props = feature.get("properties") or {}
        height = parse_length(props.get("height"))
        if height is None:
            levels = parse_length(props.get("building:levels"))
            if levels is not None:
                height = levels * 3.2
        if height is None:
            kind = str(props.get("building", "yes")).lower()
            height = BUILDING_HEIGHT.get(kind, 9.0)
        # nothing in the peth is a skyscraper, and a bad tag should not make one
        height = max(2.5, min(height, 45.0))

        for ring in rings(geometry):
            points = [project(c[0], c[1]) for c in ring]
            if len(points) < 3:
                continue
            cx, cy, width, depth, angle = fit_rectangle(points)
            if not inside(cx, cy):
                continue
            if width < 1.5 or depth < 1.5:
                continue
            out.append((cx, cy, width, depth, float(height), angle))
    return out


def roads_from(path):
    out = []
    for feature in read_features(path):
        geometry = feature.get("geometry") or {}
        props = feature.get("properties") or {}
        if geometry.get("type") != "LineString":
            continue
        highway = str(props.get("highway", "")).lower()
        if highway in NOT_A_ROAD:
            continue
        kind = HIGHWAY_CLASS.get(highway, 0)
        line = [project(c[0], c[1]) for c in geometry.get("coordinates") or []]
        for a, b in zip(line, line[1:]):
            if not (inside(*a) and inside(*b)):
                continue
            if math.dist(a, b) < 0.4:
                continue
            out.append((a[0], a[1], b[0], b[1], kind))
    return out


POI_KIND = {
    "place_of_worship": 0, "temple": 0,
    "restaurant": 1, "cafe": 1, "fast_food": 1,
    "school": 2, "college": 2, "university": 2,
    "hospital": 3, "clinic": 3, "pharmacy": 3,
    "bank": 4, "atm": 4,
    "marketplace": 5,
}


def pois_from(path):
    """Points of interest: temples, eateries, schools, hospitals, banks, markets."""
    out = []
    for feature in read_features(path):
        geometry = feature.get("geometry") or {}
        props = feature.get("properties") or {}
        if geometry.get("type") != "Point":
            continue

        kind = POI_KIND.get(str(props.get("amenity", "")).lower())
        if kind is None:
            shop = str(props.get("shop", "")).lower()
            if shop and shop != "none":
                kind = 6
            else:
                continue

        lon, lat = geometry["coordinates"][0], geometry["coordinates"][1]
        x, y = project(lon, lat)
        if not inside(x, y):
            continue
        name = props.get("name") or props.get("name:mr") or ""
        out.append((x, y, kind, str(name)[:40]))
    return out


def write_pois(rows, path):
    lines = [
        "//! Points of interest in Budhwar Peth, from OpenStreetMap.",
        "//!",
        "//! Generated by tools/osm_to_rust.py from GeoLibre's OSM downloader.",
        f"//! {len(rows)} places: temples, eateries, schools, hospitals, banks, shops.",
        "",
        "/// x, z, kind, name. Kind: 0 temple, 1 eatery, 2 school, 3 health, 4 bank,",
        "/// 5 market, 6 shop.",
        "pub const BUDHWAR_POIS: &[(f32, f32, u8, &str)] = &[",
    ]
    for x, y, kind, name in rows:
        safe = name.replace('\\', '').replace('"', "'")
        lines.append(f'    ({x:8.1f}, {y:8.1f}, {kind}, "{safe}"),')
    lines += ["];"]
    open(path, "w").write("\n".join(lines) + "\n")


def write_streets(rows, path):
    lines = [
        "//! Streets of Budhwar Peth, from OpenStreetMap.",
        "//!",
        "//! Generated by tools/osm_to_rust.py from GeoLibre's OSM downloader.",
        f"//! {len(rows)} segments. Coordinates are game metres, x east, z south.",
        "",
        "/// x1, z1, x2, z2, class (0 galli, 1 secondary, 2 arterial).",
        "pub const BUDHWAR_STREETS: &[(f32, f32, f32, f32, u8)] = &[",
    ]
    for x1, z1, x2, z2, kind in rows:
        lines.append(f"    ({x1:8.1f}, {z1:8.1f}, {x2:8.1f}, {z2:8.1f}, {kind}),")
    lines += ["];", "", "/// Width in metres for each street class.",
              "pub fn width_for(kind: u8) -> f32 {", "    match kind {",
              "        2 => 11.0,", "        1 => 7.0,", "        _ => 3.6,", "    }", "}"]
    open(path, "w").write("\n".join(lines) + "\n")


def write_buildings(rows, path):
    lines = [
        "//! Building footprints of Budhwar Peth, from OpenStreetMap.",
        "//!",
        "//! Generated by tools/osm_to_rust.py. Each row is a rectangle fitted to the",
        "//! real footprint: centre x and z, width, depth, height and rotation in radians.",
        f"//! {len(rows)} buildings.",
        "",
        "/// x, z, width, depth, height, rotation.",
        "pub const BUDHWAR_BUILDINGS: &[(f32, f32, f32, f32, f32, f32)] = &[",
    ]
    for cx, cy, width, depth, height, angle in rows:
        lines.append(
            f"    ({cx:8.1f}, {cy:8.1f}, {width:5.1f}, {depth:5.1f}, {height:5.1f}, {angle:6.3f}),"
        )
    lines += ["];"]
    open(path, "w").write("\n".join(lines) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--buildings")
    parser.add_argument("--roads")
    parser.add_argument("--pois", help="an OSM 'all features' export, for points of interest")
    parser.add_argument("--write", action="store_true", help="actually write the .rs files")
    parser.add_argument("--out", default="wanderer/src", help="where to write the .rs files")
    args = parser.parse_args()

    if not args.buildings and not args.roads:
        parser.error("give --buildings and/or --roads")

    if args.buildings:
        rows = buildings_from(args.buildings)
        print(f"buildings: {len(rows)} footprints inside the crop")
        if rows:
            heights = sorted(r[4] for r in rows)
            print(f"  heights: min {heights[0]:.1f}, median {heights[len(heights)//2]:.1f}, max {heights[-1]:.1f}")
            widths = sorted(r[2] for r in rows)
            print(f"  widths:  min {widths[0]:.1f}, median {widths[len(widths)//2]:.1f}, max {widths[-1]:.1f}")
        if args.write and rows:
            target = os.path.join(args.out, "budhwar_buildings.rs")
            write_buildings(rows, target)
            print(f"  wrote {target}")

    if args.pois:
        rows = pois_from(args.pois)
        kinds = {}
        for row in rows:
            kinds[row[2]] = kinds.get(row[2], 0) + 1
        print(f"pois: {len(rows)} places inside the crop")
        print(f"  by kind: {kinds}")
        if args.write and rows:
            target = os.path.join(args.out, "budhwar_pois.rs")
            write_pois(rows, target)
            print(f"  wrote {target}")

    if args.roads:
        rows = roads_from(args.roads)
        kinds = {0: 0, 1: 0, 2: 0}
        for row in rows:
            kinds[row[4]] += 1
        print(f"roads: {len(rows)} segments inside the crop")
        print(f"  by class: galli {kinds[0]}, secondary {kinds[1]}, arterial {kinds[2]}")
        if args.write and rows:
            target = os.path.join(args.out, "budhwar_streets.rs")
            write_streets(rows, target)
            print(f"  wrote {target}")


if __name__ == "__main__":
    main()
