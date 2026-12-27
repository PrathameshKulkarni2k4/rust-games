#!/usr/bin/env python3
"""Turn the GNM Body model into a rigged glTF (.glb) the game can load.

GNM is Google's Generative aNthropometric Model (Apache 2.0). The body preview
ships as one npz: 37,105 vertices, 64 joints, skinning weights, UVs and 352
identity components.

This exports the MEAN body - all identity coefficients zero - with its skin and
no animation. Animating it needs clips retargeted onto its 64 joints, which is a
separate job.

Usage:
    python3 tools/gnm_export.py --npz gnm_body.npz --out wanderer/assets/models/gnm_body.glb
"""
import argparse
import json
import struct

import numpy as np

MAX_INFLUENCES = 4


def top_influences(skinning, joints, weights):
    """Keep the four strongest joints per vertex, renormalised."""
    out_j = np.zeros((joints, MAX_INFLUENCES), dtype=np.uint16)
    out_w = np.zeros((joints, MAX_INFLUENCES), dtype=np.float32)

    for v in range(joints):
        column = skinning[:, v]
        best = np.argsort(column)[-MAX_INFLUENCES:]
        w = column[best]
        total = w.sum()
        out_j[v] = best.astype(np.uint16)
        out_w[v] = w / total if total > 0 else np.array([1.0, 0, 0, 0], dtype=np.float32)
    return out_j, out_w


def vertex_normals(vertices, triangles):
    normals = np.zeros_like(vertices)
    a = vertices[triangles[:, 0]]
    b = vertices[triangles[:, 1]]
    c = vertices[triangles[:, 2]]
    face = np.cross(b - a, c - a)
    for corner in range(3):
        np.add.at(normals, triangles[:, corner], face)
    length = np.linalg.norm(normals, axis=1, keepdims=True)
    return normals / np.maximum(length, 1e-8)


def per_vertex_uvs(triangles, triangle_uvs, count):
    uv = np.zeros((count, 2), dtype=np.float32)
    seen = np.zeros(count, dtype=bool)
    for corner in range(3):
        v = triangles[:, corner]
        first = ~seen[v]
        uv[v[first]] = triangle_uvs[:, corner][first]
        seen[v[first]] = True
    return uv


class Glb:
    def __init__(self):
        self.bin = bytearray()
        self.buffer_views = []
        self.accessors = []

    def add(self, data, component_type, count, kind, target=None, minmax=False):
        while len(self.bin) % 4:
            self.bin.append(0)
        offset = len(self.bin)
        raw = data.tobytes()
        self.bin.extend(raw)

        view = {"buffer": 0, "byteOffset": offset, "byteLength": len(raw)}
        if target:
            view["target"] = target
        self.buffer_views.append(view)

        accessor = {
            "bufferView": len(self.buffer_views) - 1,
            "componentType": component_type,
            "count": count,
            "type": kind,
        }
        if minmax:
            accessor["min"] = data.min(axis=0).tolist()
            accessor["max"] = data.max(axis=0).tolist()
        self.accessors.append(accessor)
        return len(self.accessors) - 1


def export(npz_path, out_path):
    model = np.load(npz_path, allow_pickle=True)

    vertices = model["template_vertex_positions"].astype(np.float32)
    triangles = model["triangles"].astype(np.uint32)
    joints = model["template_joint_positions"].astype(np.float32)
    parents = model["joint_parent_indices"].astype(np.int32)
    names = [str(n) for n in model["joint_names"]]
    skinning = model["skinning_weights"].astype(np.float32)

    normals = vertex_normals(vertices, triangles).astype(np.float32)
    uvs = per_vertex_uvs(triangles, model["triangle_uvs"].astype(np.float32), len(vertices))
    influence_j, influence_w = top_influences(skinning, len(vertices), len(joints))

    # inverse bind matrices: the rest pose has every joint at its template spot
    ibm = np.zeros((len(joints), 16), dtype=np.float32)
    for j in range(len(joints)):
        m = np.eye(4, dtype=np.float32)
        m[3, :3] = -joints[j]  # row-major translation; glTF stores column-major
        ibm[j] = m.T.reshape(16)

    glb = Glb()
    pos = glb.add(vertices, 5126, len(vertices), "VEC3", 34962, minmax=True)
    nor = glb.add(normals, 5126, len(vertices), "VEC3", 34962)
    tex = glb.add(uvs, 5126, len(vertices), "VEC2", 34962)
    joi = glb.add(influence_j, 5123, len(vertices), "VEC4", 34962)
    wei = glb.add(influence_w, 5126, len(vertices), "VEC4", 34962)
    idx = glb.add(triangles.reshape(-1), 5125, triangles.size, "SCALAR", 34963)
    ibm_acc = glb.add(ibm, 5126, len(joints), "MAT4")

    # nodes: 0 is the mesh, 1..N are the joints
    nodes = [{"name": "gnm_body", "mesh": 0, "skin": 0}]
    for j in range(len(joints)):
        node = {"name": names[j], "translation": joints[j].tolist()}
        children = [c + 1 for c in range(len(joints)) if parents[c] == j]
        if children:
            node["children"] = children
        nodes.append(node)
    for j in range(len(joints)):
        if parents[j] == -1:
            nodes[0].setdefault("children", []).append(j + 1)

    gltf = {
        "asset": {"version": "2.0", "generator": "gnm_export.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": nodes,
        "meshes": [{
            "name": "gnm_body",
            "primitives": [{
                "attributes": {
                    "POSITION": pos, "NORMAL": nor, "TEXCOORD_0": tex,
                    "JOINTS_0": joi, "WEIGHTS_0": wei,
                },
                "indices": idx,
                "material": 0,
            }],
        }],
        "materials": [{"name": "gnm_skin", "pbrMetallicRoughness": {
            "baseColorFactor": [0.78, 0.62, 0.52, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.8,
        }}],
        "skins": [{"joints": list(range(1, len(joints) + 1)), "inverseBindMatrices": ibm_acc}],
        "accessors": glb.accessors,
        "bufferViews": glb.buffer_views,
        "buffers": [{"byteLength": len(glb.bin)}],
    }

    json_bytes = json.dumps(gltf, separators=(",", ":")).encode()
    while len(json_bytes) % 4:
        json_bytes += b" "
    while len(glb.bin) % 4:
        glb.bin.append(0)

    total = 12 + 8 + len(json_bytes) + 8 + len(glb.bin)
    with open(out_path, "wb") as handle:
        handle.write(struct.pack("<III", 0x46546C67, 2, total))
        handle.write(struct.pack("<II", len(json_bytes), 0x4E4F534A))
        handle.write(json_bytes)
        handle.write(struct.pack("<II", len(glb.bin), 0x004E4942))
        handle.write(glb.bin)

    print(f"wrote {out_path}")
    print(f"  vertices {len(vertices)}, triangles {len(triangles)}, joints {len(joints)}")
    print(f"  height {vertices[:,1].max() - vertices[:,1].min():.3f} m")
    print(f"  {total / 1e6:.2f} MB")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--npz", default="gnm_body.npz")
    parser.add_argument("--out", default="wanderer/assets/models/gnm_body.glb")
    args = parser.parse_args()
    export(args.npz, args.out)
