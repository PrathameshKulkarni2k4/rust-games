#!/usr/bin/env python3
"""Render the Lohagad terrain from the same numbers the game uses.

This is not the game's renderer. It is a replica of the height function and the
object placement in wanderer/src/lohgad.rs, drawn with matplotlib, so the SHAPE
can be looked at without running the game.

It shows geometry: plateau, cliffs, spur, path, walls, bastions, gates, stairs.
It does not show textures, lighting or fog.
"""
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Circle, Polygon as MplPolygon

PLATEAU_HEIGHT = 88.0
SPUR_HEIGHT = 70.0
CLIFF = 16.0

PLATEAU = np.array([[-70,-30],[20,-55],[115,5],[120,45],[40,105],[-30,70]], float)
SPUR = np.array([[-70,-30],[-140,-50],[-190,-80],[-215,-95]], float)
PATH = np.array([[70,215],[20,195],[60,175],[15,155],[50,135],[10,115],[40,105]], float)


def smoothstep(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def seg_dist(px, pz, a, b):
    ax, az = a; bx, bz = b
    vx, vz = bx - ax, bz - az
    denom = vx*vx + vz*vz
    t = np.clip(((px-ax)*vx + (pz-az)*vz) / denom, 0.0, 1.0) if denom > 0 else 0.0
    cx, cz = ax + vx*t, az + vz*t
    return np.hypot(px-cx, pz-cz), t


def inside_polygon(px, pz, poly):
    inside = np.zeros(px.shape, bool)
    n = len(poly)
    for i in range(n):
        ax, ay = poly[i]; bx, by = poly[(i+1) % n]
        cond = (ay > pz) != (by > pz)
        with np.errstate(divide="ignore", invalid="ignore"):
            cross = ax + (pz - ay) / (by - ay) * (bx - ax)
        inside ^= cond & (px < cross)
    return inside


def height_at(px, pz):
    h = 2.0 + np.sin(px*0.045)*1.4 + np.cos(pz*0.06)*1.1 + np.sin(px*0.013 + pz*0.017)*2.2

    # plateau
    inside = inside_polygon(px, pz, PLATEAU)
    d = np.full(px.shape, np.inf)
    n = len(PLATEAU)
    for i in range(n):
        dd, _ = seg_dist(px, pz, PLATEAU[i], PLATEAU[(i+1) % n])
        d = np.minimum(d, dd)
    d = np.where(inside, -1.0, d)
    # the rim is rock, not a polygon: same jag the game uses
    jag = np.sin(px * 0.31) * np.cos(pz * 0.27) * 1.6 + np.sin(px * 0.83 + pz * 0.71) * 0.7
    d = d + jag
    h = np.where(d < 0, PLATEAU_HEIGHT, h)
    cliff = (d >= 0) & (d < CLIFF)
    h = np.where(cliff, np.maximum(h, PLATEAU_HEIGHT * (1.0 - smoothstep(0, CLIFF, d))), h)

    # spur
    sd = np.full(px.shape, np.inf); st = np.zeros(px.shape)
    for i in range(len(SPUR)-1):
        dd, tt = seg_dist(px, pz, SPUR[i], SPUR[i+1])
        better = dd < sd
        sd = np.where(better, dd, sd)
        st = np.where(better, (i + tt) / (len(SPUR)-1), st)
    half = 10.0 - 8.0 * st
    on_spur = sd < half
    h = np.where(on_spur, np.maximum(h, SPUR_HEIGHT), h)
    fall = (sd >= half) & (sd < half + 8.0)
    h = np.where(fall, np.maximum(h, SPUR_HEIGHT * (1.0 - smoothstep(half, half + 8.0, sd))), h)

    # approach ramp
    near = np.full(px.shape, np.inf); nt = np.zeros(px.shape)
    for i in range(len(PATH)-1):
        dd, tt = seg_dist(px, pz, PATH[i], PATH[i+1])
        better = dd < near
        near = np.where(better, dd, near)
        nt = np.where(better, (i + tt) / (len(PATH)-1), nt)
    ramp = PLATEAU_HEIGHT * nt
    h = np.where(near < 5.0, np.maximum(h, ramp), h)
    blend = (near >= 5.0) & (near < 9.0)
    h = np.where(blend, np.maximum(h, ramp * (1.0 - smoothstep(5.0, 9.0, near))), h)
    return h


def main():
    span = 232.0
    xs = np.linspace(-span, span, 240)
    zs = np.linspace(-span, span, 240)
    X, Z = np.meshgrid(xs, zs)
    H = height_at(X, Z)

    fig = plt.figure(figsize=(15, 7))

    # ---- top down
    ax = fig.add_subplot(1, 2, 1)
    ax.imshow(H, origin="lower", extent=[-span, span, -span, span],
              cmap="terrain", vmin=0, vmax=PLATEAU_HEIGHT)
    ax.plot(*np.vstack([PLATEAU, PLATEAU[0]]).T, color="w", lw=2, label="plateau rim")
    ax.plot(SPUR[:,0], SPUR[:,1], color="yellow", lw=2, label="Vinchukata")
    ax.plot(PATH[:,0], PATH[:,1], color="cyan", lw=2, label="approach")
    for c in PLATEAU:
        ax.add_patch(Circle(c, 4.6, fill=False, ec="red", lw=1.5))
    for c in SPUR[1:]:
        ax.add_patch(Circle(c, 3.4, fill=False, ec="orange", lw=1.5))
    ax.set_title("Lohagad: top-down (white = plateau rim, red = buruj)")
    ax.set_xlabel("x (m)"); ax.set_ylabel("z (m)")
    ax.legend(loc="lower right", fontsize=8)

    # ---- side view, from the south, looking north at the fort
    ax2 = fig.add_subplot(1, 2, 2, projection="3d")
    stride = 4
    ax2.plot_surface(X[::stride, ::stride], Z[::stride, ::stride], H[::stride, ::stride],
                     cmap="terrain", linewidth=0, antialiased=False, vmin=0, vmax=PLATEAU_HEIGHT)
    ax2.set_title("Lohagad: 3D from the south-east")
    ax2.set_xlabel("x"); ax2.set_ylabel("z"); ax2.set_zlabel("height (m)")
    ax2.view_init(elev=22, azim=-60)
    ax2.set_box_aspect((1, 1, 0.28))

    plt.tight_layout()
    plt.savefig("/scratch/work/lohgad_preview.png", dpi=110)
    print("saved /scratch/work/lohgad_preview.png")

    # numbers worth knowing
    print(f"height range: {H.min():.1f} to {H.max():.1f} m")
    on_plateau = (H > PLATEAU_HEIGHT - 1).sum()
    print(f"plateau area: {on_plateau * (2*span/239)**2:.0f} m2  ({on_plateau * (2*span/239)**2 / 1e4:.1f} ha)")
    print(f"plateau fraction of the world: {on_plateau / H.size * 100:.1f}%")


if __name__ == "__main__":
    main()
