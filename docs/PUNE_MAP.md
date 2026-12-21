# The map: Pune's peths

The world is not a square grid. Pune's old city grew organically around Shaniwar
Wada between the 14th and 18th centuries, and the street pattern is the thing
that makes it recognisable. This file is the design; `peth.rs` is the data.

## What the sources say about the shape

> "There appears to be no regularity in the way the streets in Shaniwar Peth and
> Budwar Peth are formed. They are at their widest around Shaniwarwada, with the
> main arteries stretching from the river Mutha southwards. From Shaniwarwada,
> smaller secondary streets extend radially in all directions. These in turn are
> connected with extremely narrow alleys and lanes winding between the buildings."
> — KKH Inclusive India survey of Pune

Three rules follow directly, and they replace everything about the square grid:

1. **Radial, not orthogonal.** Arterial roads run outward from Shaniwar Wada.
2. **Width falls with distance.** Widest at the fort, narrowest inside blocks.
3. **Blocks are irregular.** Buildings are dense, low, and built to the plot edge.

## The peths, and when they were founded

| Peth | Founded | Character in game |
|---|---|---|
| Kasba | ~1300, the original village | oldest, Kasba Ganpati, Lal Mahal |
| Shaniwar | before 1610 | Shaniwar Wada, Omkareshwar on the river |
| Raviwar | before 1610 | river-side, ghats |
| Somwar | before 1610 | north, markets |
| Mangalwar | 1663 | north-west, dense |
| Budhwar | 1703 | the busiest: Dagdusheth Ganpati, Tambdi Jogeshwari, electronics |
| Shukrawar | 1734 | south, Mandai market |
| Guruwar | 1750 | south-west |
| Sadashiv | 1769 | the large residential peth |
| Narayan | 1761 | south-east |
| Bhavani | 1767 | south-east |
| Ghorpade | 1781 | east |
| Rasta | 1783 | east |
| Nana | 1789 | east |

Sources: the peth founding table in the Pune urban-growth literature, and
Wikipedia's *Peths in Pune*.

## Geography

- **Mutha river** along the west and south-west edge. Raviwar and Shaniwar Peth
  meet it; Omkareshwar temple sits on its bank.
- **Shaniwar Wada** at the centre-north. Its Delhi Darwaza gate faces south.
- **Dagdusheth Halwai Ganpati** is ~300 m from that gate: out of the gate, left
  onto Bajirao Road, right into Budhwar Peth. At our 1:9 compression that is
  about 35 m, so the two landmarks are deliberately close.
- **Bajirao Road** is the main artery past the fort, wide enough for trees.

## Scale

Real old-city Pune is roughly 3.5 km across. The world is 465 m, so about **1:8**.
That keeps the landmarks within sight of each other, which is what makes the
place navigable on foot.

## Landmarks, in the order you would meet them

| Landmark | Peth | What to build |
|---|---|---|
| Shaniwar Wada | Shaniwar | walled fort, 8 bastions, Delhi Darwaza gate, palace plinth inside |
| Dagdusheth Ganpati | Budhwar | small temple, gold-topped shikhara, deep queue courtyard |
| Kasba Ganpati | Kasba | Pune's oldest temple, small, on a raised plinth |
| Lal Mahal | Kasba | low red-brick palace |
| Vishrambaug Wada | Sadashiv | grand three-storey wada with a wooden facade |
| Tulshibaug | Shukrawar | temple + market square |
| Mandai | Shukrawar | large covered market hall |
| Omkareshwar | Shaniwar | temple on the river bank |
| Tambdi Jogeshwari | Budhwar | small red temple |

## Street hierarchy

| Class | Width | Where | Function |
|---|---|---|---|
| Arterial | 16 m | radiating from the Wada | the roads you drive |
| Secondary | 9 m | connecting arterials | the roads you walk |
| Lane (galli) | 4 m | inside blocks, meandering | the roads you get lost in |

## Implementation plan

1. **Data** (`peth.rs`) — the peth table above: name, centre, radius, density,
   heights, landmark. Tests assert the peths sit inside the world, do not
   overlap, and that Budhwar is next to Shaniwar.
2. **Road network** — spokes from the Wada at irregular angles, two rings,
   lanes generated inside blocks. Roads are segments with a width, not a lattice.
3. **Buildings** — placed on a jittered lattice, rejected where they land on a
   road or inside a landmark footprint. Old city pitch is ~14 m, half the
   current 31, because the peths are dense.
4. **Street furniture** — lamps and pedestrians attach to road segments instead
   of grid lines, which is what the current code assumes.
5. **River** — a band along the west edge, with the ground plane cut back.

Steps 1 and 2 are in place. Steps 3–5 are the work that replaces the grid.

## Getting real geometry: GeoLibre

The Overpass API and `api.openstreetmap.org` are blocked from the environment
this was built in, so the street network came from Google Maps routing (49
walking routes, decoded and merged — see `budhwar_streets.rs`). That gives road
centre lines but **no building footprints**.

[GeoLibre](https://web.geolibre.app) closes that gap, and it has to be run from a
browser rather than from here:

1. Open <https://web.geolibre.app> and zoom to Budhwar Peth.
2. **Add Data → Web services → OSM Downloader**.
3. Choose the current map extent, tick **buildings** and **roads**, and download.
   (Public Overpass is for bounded queries — keep the box tight.)
4. **Layer actions → Export → GeoJSON** for each layer.
5. Drop the two files in the repo and run:

```
python3 tools/osm_to_rust.py --buildings buildings.geojson --roads roads.geojson --write
```

That rewrites `wanderer/src/budhwar_buildings.rs` and `budhwar_streets.rs`. The
converter uses the same projection, crop and scale as the existing street data,
so the new geometry lands on top of what is already there.

What each OSM layer gives us that we do not have yet:

| OSM data | What it replaces |
|---|---|
| Building footprints | 520 invented rectangles → the real outlines, each fitted to a rectangle along its longest edge |
| `building:levels` / `height` | guessed heights → real storey counts where mappers recorded them |
| Road `highway` tag | a class guessed from how many routes used a segment → the actual road type |
| Road `name` | nothing → street names, so the HUD can say which street you are on |

GeoLibre can also extrude a polygon layer and **export it as glTF**, which would
give real building masses as one model instead of thousands of boxes. Worth
trying once the footprints are in.
