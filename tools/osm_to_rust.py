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
    "motorway": 2, "trunk": 2, "primary": 2, "secondary": 2,
    "tertiary": 1, "unclassified": 1, "residential": 1, "living_street": 1,
    "service": 0, "footway": 0, "pedestrian": 0, "path": 0, "steps": 0,
    "alley": 0,
}


def project(lon, lat):
    """WGS84 -> game metres, matching budhwar_streets.rs"""
    x = (lon - LON0) * 111320.0 * math.cos(math.radians(LAT0))
    y = -(lat - LAT0) * 110540.0
    return x * SCALE, y * SCALE


def inside(x, y, limit=TARGET):
    return abs(x) <= limit and abs(y) <= limit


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
        height = props.get("height") or props.get("building:height")
        if height is None:
            levels = props.get("building:levels")
            try:
                height = float(levels) * 3.2 if levels else None
            except (TypeError, ValueError):
                height = None
        if height is None:
            height = 9.0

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
        kind = HIGHWAY_CLASS.get(str(props.get("highway", "")).lower(), 0)
        line = [project(c[0], c[1]) for c in geometry.get("coordinates") or []]
        for a, b in zip(line, line[1:]):
            if not (inside(*a) and inside(*b)):
                continue
            if math.dist(a, b) < 0.4:
                continue
            out.append((a[0], a[1], b[0], b[1], kind))
    return out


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
        lines.append(f"    ({x1:8.1}, {z1:8.1}, {x2:8.1}, {z2:8.1}, {kind}),")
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
            f"    ({cx:8.1}, {cy:8.1}, {width:5.1}, {depth:5.1}, {height:5.1}, {angle:6.3}),"
        )
    lines += ["];"]
    open(path, "w").write("\n".join(lines) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--buildings")
    parser.add_argument("--roads")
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
