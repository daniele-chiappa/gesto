"""Export an Anny body preset to a skinned glTF (.glb) for the gesto engine.

    python -I /t/export_anny.py <out dir> [preset ...]      presets: male, female
    python -I /t/export_anny.py <out dir> --shapes [preset ...]

Writes <out>/anny-<preset>.glb and <out>/anny-<preset>.json (rig and provenance);
with --shapes, <out>/anny-<preset>-shapes.bin, the build's grid, the local
changes the photo wizard fits and the COCO keypoints (see export_shapes).
The mesh is split at UV seams (glTF wants one UV per vertex), keeps the eight
strongest bone influences of the nine Anny gives (renormalised; four dropped up
to a fifth of the weight at the clavicles, shoulders and neck, and the chest
followed the arm), and turns Anny's Z-up frame into glTF's Y-up. Influences go
in two sets, JOINTS_0/1 as bytes and WEIGHTS_0/1 as normalised 16-bit integers
summing to exactly one: the vertex stays 56 bytes. Runs in gesto-assets, Anny
at /anny.
"""
import json
import os
import struct
import sys

sys.path.insert(0, "/t")

import anny_env  # noqa: E402,F401  (before anny)
import numpy as np  # noqa: E402
import torch  # noqa: E402
import anny  # noqa: E402

# Adults of about 30: Anny's own calibration (data/shape_calibration) puts
# 18 years at age 0.77 and 64 at 0.83; the 0.5 of F0-F6 was about 13.
ADULT = 0.785
PRESETS = {
    # Anny's phenotype parameters are in [0, 1]; 0.5 is the model's average.
    # gender interpolates male (0) to female (1), unlike MakeHuman's slider.
    # A trained but ordinary build, muscle 0.65 and weight 0.45: at the average
    # (0.5, 0.5) the man's soft chest read as a hint of breasts (11/12).
    # The height comes from HEIGHTS.
    "male": {"gender": 0.0, "age": ADULT, "muscle": 0.65, "weight": 0.45, "proportions": 0.5},
    "female": {"gender": 1.0, "age": ADULT, "muscle": 0.65, "weight": 0.45, "proportions": 0.5},
}
HEIGHTS = {"male": 1.76, "female": 1.64}  # metres, about the averages


def preset_phenotype(model, name):
    """A preset's phenotype, with the height parameter that gives its height
    (linear in it for the rest fixed)."""
    ph = PRESETS[name]
    tall = [np.ptp(rest_model(model, {**ph, "height": x})[0][:, 2]) for x in (0.0, 1.0)]
    return {**ph, "height": float((HEIGHTS[name] - tall[0]) / (tall[1] - tall[0]))}

# Z-up (Anny) to Y-up (glTF): (x, y, z) -> (x, z, -y).
C = np.array([[1, 0, 0, 0], [0, 0, 1, 0], [0, -1, 0, 0], [0, 0, 0, 1]], dtype=np.float64)


def rest_model(model, phenotype, local_changes=None):
    pose = torch.eye(4, dtype=torch.float32)[None, None].repeat(1, model.bone_count, 1, 1)
    with torch.no_grad():
        out = model(pose_parameters=pose, phenotype_kwargs=phenotype,
                    local_changes_kwargs=local_changes or {})
    verts = out["rest_vertices"][0].double().numpy()
    bones = out["rest_bone_poses"][0].double().numpy()  # J x 4 x 4, world
    return verts, bones


def split_by_uv(faces, ft):
    """One output vertex per distinct (position, uv) corner."""
    key_to_new = {}
    src_pos, src_uv, new_faces = [], [], np.empty_like(faces)
    for f in range(faces.shape[0]):
        for c in range(3):
            key = (int(faces[f, c]), int(ft[f, c]))
            idx = key_to_new.get(key)
            if idx is None:
                idx = len(src_pos)
                key_to_new[key] = idx
                src_pos.append(key[0])
                src_uv.append(key[1])
            new_faces[f, c] = idx
    return np.array(src_pos), np.array(src_uv), new_faces


def vertex_normals(verts, faces):
    n = np.zeros_like(verts)
    tri = verts[faces]
    fn = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])  # area-weighted
    for c in range(3):
        np.add.at(n, faces[:, c], fn)
    n /= np.linalg.norm(n, axis=1, keepdims=True).clip(1e-12)
    return n


INFLUENCES = 8


def top_influences(weights, indices, n=INFLUENCES):
    """The n strongest influences, strongest first: weights as 16-bit integers
    summing to exactly 65535 (the rounding goes to the strongest), bones as bytes."""
    order = np.argsort(-weights, axis=1, kind="stable")[:, :n]
    w = np.take_along_axis(weights, order, 1)
    j = np.take_along_axis(indices, order, 1)
    w = w / w.sum(1, keepdims=True).clip(1e-12)
    q = np.rint(w * 65535).astype(np.int64)
    q[:, 0] += 65535 - q.sum(1)
    j[q == 0] = 0
    assert (q >= 0).all() and (q.sum(1) == 65535).all()
    assert j.max() < 256, "bone indices fit a byte"
    return q.astype(np.uint16), j.astype(np.uint8)


def dropped_max(weights, n=INFLUENCES):
    """The largest share of a vertex's weight the n strongest influences leave out."""
    kept = -np.sort(-weights, axis=1)[:, :n].sum(1)
    return float((1 - kept / weights.sum(1).clip(1e-12)).max())


def trs(m):
    t = m[:3, 3]
    r = m[:3, :3]
    s = np.linalg.norm(r, axis=0)
    r = r / s
    # quaternion (x, y, z, w) from a rotation matrix
    w = np.sqrt(max(0.0, 1 + r[0, 0] + r[1, 1] + r[2, 2])) / 2
    x = np.sqrt(max(0.0, 1 + r[0, 0] - r[1, 1] - r[2, 2])) / 2
    y = np.sqrt(max(0.0, 1 - r[0, 0] + r[1, 1] - r[2, 2])) / 2
    z = np.sqrt(max(0.0, 1 - r[0, 0] - r[1, 1] + r[2, 2])) / 2
    x = np.copysign(x, r[2, 1] - r[1, 2])
    y = np.copysign(y, r[0, 2] - r[2, 0])
    z = np.copysign(z, r[1, 0] - r[0, 1])
    q = np.array([x, y, z, w])
    return t.tolist(), (q / np.linalg.norm(q)).tolist(), s.tolist()


class GlbWriter:
    def __init__(self):
        self.bin = bytearray()
        self.gltf = {"asset": {"version": "2.0", "generator": "gesto export_anny.py"},
                     "buffers": [], "bufferViews": [], "accessors": []}

    def add(self, array, component, kind, target=None, minmax=False, normalized=False):
        array = np.ascontiguousarray(array)
        while len(self.bin) % 4:
            self.bin.append(0)
        view = {"buffer": 0, "byteOffset": len(self.bin), "byteLength": array.nbytes}
        if target:
            view["target"] = target
        self.bin += array.tobytes()
        self.gltf["bufferViews"].append(view)
        acc = {"bufferView": len(self.gltf["bufferViews"]) - 1, "componentType": component,
               "count": int(array.shape[0]), "type": kind}
        if normalized:
            acc["normalized"] = True
        if minmax:
            acc["min"] = array.min(0).tolist()
            acc["max"] = array.max(0).tolist()
        self.gltf["accessors"].append(acc)
        return len(self.gltf["accessors"]) - 1

    def write(self, path):
        while len(self.bin) % 4:
            self.bin.append(0)
        self.gltf["buffers"] = [{"byteLength": len(self.bin)}]
        js = json.dumps(self.gltf, separators=(",", ":")).encode()
        js += b" " * ((4 - len(js) % 4) % 4)
        with open(path, "wb") as f:
            f.write(struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(self.bin)))
            f.write(struct.pack("<II", len(js), 0x4E4F534A) + js)
            f.write(struct.pack("<II", len(self.bin), 0x004E4942) + bytes(self.bin))


def export(model, name, phenotype, out_dir):
    verts, bones = rest_model(model, phenotype)
    faces = model.faces.numpy().astype(np.int64)
    ft = model.face_texture_coordinate_indices.numpy().astype(np.int64)
    st = model.texture_coordinates.numpy().astype(np.float64)
    w9 = model.vertex_bone_weights.numpy().astype(np.float64)
    j9 = model.vertex_bone_indices.numpy().astype(np.int64)

    verts_y = (C[:3, :3] @ verts.T).T
    # Only the world frame turns: each bone keeps Anny's local axes, so a local
    # rotation means the same here as in Anny's pose parameters.
    bones_y = np.einsum("ij,bjk->bik", C, bones)
    normals_y = vertex_normals(verts_y, faces)

    pos_idx, uv_idx, new_faces = split_by_uv(faces, ft)
    position = verts_y[pos_idx].astype(np.float32)
    normal = normals_y[pos_idx].astype(np.float32)
    uv = st[uv_idx].copy()
    uv[:, 1] = 1.0 - uv[:, 1]  # Anny's ST origin is bottom-left, glTF's top-left
    wq, jb = top_influences(w9[pos_idx], j9[pos_idx])

    parents = [int(p) for p in model.bone_parents]
    labels = list(model.bone_labels)
    local = []
    for b, p in enumerate(parents):
        m = bones_y[b] if p < 0 else np.linalg.inv(bones_y[p]) @ bones_y[b]
        local.append(m)
    inv_bind = np.linalg.inv(bones_y).transpose(0, 2, 1).reshape(-1, 16).astype(np.float32)  # column-major

    g = GlbWriter()
    a_pos = g.add(position, 5126, "VEC3", 34962, minmax=True)
    a_nor = g.add(normal, 5126, "VEC3", 34962)
    a_uv = g.add(uv.astype(np.float32), 5126, "VEC2", 34962)
    a_j = [g.add(jb[:, 4 * k:4 * k + 4], 5121, "VEC4", 34962) for k in range(2)]
    a_w = [g.add(wq[:, 4 * k:4 * k + 4], 5123, "VEC4", 34962, normalized=True) for k in range(2)]
    a_idx = g.add(new_faces.reshape(-1).astype(np.uint32), 5125, "SCALAR", 34963)
    a_ibm = g.add(inv_bind, 5126, "MAT4")

    nodes = []
    for b, label in enumerate(labels):
        t, r, s = trs(local[b])
        node = {"name": label, "translation": t, "rotation": r}
        if max(abs(v - 1) for v in s) > 1e-5:
            node["scale"] = s
        children = [c for c, p in enumerate(parents) if p == b]
        if children:
            node["children"] = children
        nodes.append(node)
    mesh_node = len(nodes)
    nodes.append({"name": f"anny-{name}", "mesh": 0, "skin": 0})
    roots = [b for b, p in enumerate(parents) if p < 0]
    g.gltf.update({
        "scene": 0,
        "scenes": [{"nodes": roots + [mesh_node]}],
        "nodes": nodes,
        "meshes": [{"name": f"anny-{name}", "primitives": [{
            "attributes": {"POSITION": a_pos, "NORMAL": a_nor, "TEXCOORD_0": a_uv,
                           "JOINTS_0": a_j[0], "JOINTS_1": a_j[1],
                           "WEIGHTS_0": a_w[0], "WEIGHTS_1": a_w[1]},
            "indices": a_idx, "mode": 4}]}],
        "skins": [{"joints": list(range(len(labels))), "inverseBindMatrices": a_ibm,
                   "skeleton": roots[0]}],
    })
    glb = os.path.join(out_dir, f"anny-{name}.glb")
    g.write(glb)

    meta = {
        "source": "Anny (NAVER Corp.), commit 8f35dc2 (2026-10-26); code Apache-2.0, MakeHuman/MPFB2 assets CC0 1.0",
        "preset": name, "phenotype": phenotype, "frame": "glTF, Y-up, metres",
        "vertices": int(position.shape[0]), "triangles": int(new_faces.shape[0]),
        "bones": [{"name": labels[b], "parent": parents[b]} for b in range(len(labels))],
        "height_m": float(verts_y[:, 1].max() - verts_y[:, 1].min()),
        "influences": INFLUENCES,
        "weight_dropped_max": dropped_max(w9[pos_idx]),
    }
    with open(os.path.join(out_dir, f"anny-{name}.json"), "w") as f:
        json.dump(meta, f, indent=1)
    print(f"{glb}: {position.shape[0]} vertices, {new_faces.shape[0]} triangles, "
          f"height {meta['height_m']:.3f} m, {os.path.getsize(glb)} bytes")
    return position, uv, new_faces, jb, wq, labels


# The build's grid: for one gender Anny's shape is multilinear in muscle,
# weight and height between these anchors (its phenotype interpolation), so
# the 18 bodies at the nodes give every body in between exactly.
GRID = (("muscle", (0.0, 0.5, 1.0)), ("weight", (0.0, 0.5, 1.0)), ("height", (0.0, 1.0)))
QUANT = 0.0005  # metres a unit of the nodes' offsets


def export_shapes(model, name, phenotype, out_dir):
    """<out>/anny-<preset>-shapes.bin, little-endian:
        b"GSHP", u32 version 2, u32 Anny vertices A, u32 glb vertices G,
        u32 bones B, u32 nodes N, f32 metres a unit;
        the preset's muscle, weight, height (f32 x 3);
        three axes, each u32 count then its anchors (f32);
        u32[G] the Anny vertex of each glb vertex (the glb splits at UV seams);
        i16[N][A][3] each node's offset from the preset, glTF frame, in units;
        f32[N][B][3] each node's bone heads, glTF frame, metres.
    Nodes run muscle, then weight, then height (the last fastest). Version 2
    goes on with the local changes (export_locals) and the keypoints
    (export_keypoints)."""
    faces = model.faces.numpy().astype(np.int64)
    ft = model.face_texture_coordinate_indices.numpy().astype(np.int64)
    pos_idx, _, _ = split_by_uv(faces, ft)
    v0, _ = rest_model(model, phenotype)
    v0y = (C[:3, :3] @ v0.T).T
    offsets, heads = [], []
    axes = [values for _, values in GRID]
    for m in axes[0]:
        for w in axes[1]:
            for h in axes[2]:
                v, b = rest_model(model, {**phenotype, "muscle": m, "weight": w, "height": h})
                vy = (C[:3, :3] @ v.T).T
                by = np.einsum("ij,bjk->bik", C, b)
                q = np.rint((vy - v0y) / QUANT)
                assert np.abs(q).max() < 32767, "offsets fit 16 bits"
                offsets.append(q.astype("<i2"))
                heads.append(by[:, :3, 3].astype("<f4"))
    n_bones = heads[0].shape[0]
    out = bytearray(b"GSHP")
    out += struct.pack("<IIIIIf", 2, v0y.shape[0], len(pos_idx), n_bones, len(offsets), QUANT)
    out += struct.pack("<fff", phenotype["muscle"], phenotype["weight"], phenotype["height"])
    for values in axes:
        out += struct.pack("<I", len(values)) + struct.pack(f"<{len(values)}f", *values)
    out += np.asarray(pos_idx, dtype="<u4").tobytes()
    out += np.stack(offsets).tobytes()
    out += np.stack(heads).tobytes()
    out += export_locals(model, phenotype, v0y, by0=np.einsum("ij,bjk->bik", C, rest_model(model, phenotype)[1]))
    out += export_keypoints(model)
    path = os.path.join(out_dir, f"anny-{name}-shapes.bin")
    with open(path, "wb") as f:
        f.write(out)
    print(f"{path}: {len(offsets)} nodes, {len(LOCALS)} local changes, {v0y.shape[0]} vertices, {len(out)} bytes")


# The local changes the photo wizard fits (F8): MakeHuman's measures and two
# volumes, by the short name a block gives them. Each is a fixed offset on
# top of the phenotype (checked: 0.000 mm apart on two far bodies), one shape
# for its positive values and one for its negative ones.
LOCALS = (
    ("neck", "measure-neck-circ-incr"),
    ("neck_length", "measure-neck-height-incr"),
    ("shoulders", "measure-shoulder-dist-incr"),
    ("bust", "measure-bust-circ-incr"),
    ("underbust", "measure-underbust-circ-incr"),
    ("waist", "measure-waist-circ-incr"),
    ("hips", "measure-hips-circ-incr"),
    ("belly", "stomach-pregnant-incr"),
    ("buttocks", "buttocks-volume-incr"),
    ("torso_length", "measure-napetowaist-dist-incr"),
    ("waist_to_hip", "measure-waisttohip-dist-incr"),
    ("upperarm", "measure-upperarm-circ-incr"),
    ("upperarm_length", "measure-upperarm-length-incr"),
    ("forearm_length", "measure-lowerarm-length-incr"),
    ("thigh", "measure-thigh-circ-incr"),
    ("thigh_length", "measure-upperleg-height-incr"),
    ("calf", "measure-calf-circ-incr"),
    ("shin_length", "measure-lowerleg-height-incr"),
)
LOCAL_QUANT = 0.0001  # metres a unit of the local changes' offsets


def export_locals(model, phenotype, v0y, by0):
    """The local changes, after the grid:
        u32 count L, f32 metres a unit;
        each: u8 name length, the name (UTF-8), then for +1 and for -1:
            u32 vertices moved n, u16[n] the Anny vertices, i16[n][3] their
            offsets in units, f32[B][3] the bones' heads' offsets (metres)."""
    out = bytearray(struct.pack("<If", len(LOCALS), LOCAL_QUANT))
    for short, label in LOCALS:
        assert label in model.local_change_labels, label
        out += struct.pack("<B", len(short)) + short.encode()
        for value in (1.0, -1.0):
            v, b = rest_model(model, phenotype, {label: value})
            d = (C[:3, :3] @ v.T).T - v0y
            q = np.rint(d / LOCAL_QUANT)
            moved = np.nonzero(np.abs(q).max(1) > 0)[0]
            assert moved.max() < 65536 and np.abs(q).max() < 32767
            heads = np.einsum("ij,bjk->bik", C, b)[:, :3, 3] - by0[:, :3, 3]
            out += struct.pack("<I", len(moved))
            out += moved.astype("<u2").tobytes() + q[moved].astype("<i2").tobytes()
            out += heads.astype("<f4").tobytes()
    return bytes(out)


def export_keypoints(model):
    """Anny's COCO keypoints, as blends of Anny vertices, after the locals:
        u32 count K; each: u8 name length, the name, u32 vertices n,
        u16[n] the vertices, f32[n] their weights (adding up to one)."""
    from anny.keypoints import KeypointsRegressor

    kp = KeypointsRegressor.coco(model)
    w = kp.regression_weights.double().numpy()
    out = bytearray(struct.pack("<I", w.shape[0]))
    for label, row in zip(kp.labels, w):
        idx = np.nonzero(row > 1e-7)[0]
        out += struct.pack("<B", len(label)) + label.encode()
        out += struct.pack("<I", len(idx)) + idx.astype("<u2").tobytes()
        out += (row[idx] / row[idx].sum()).astype("<f4").tobytes()
    return bytes(out)


def region_map(uv, faces, jb, wq, labels, path, size=1024):
    """Placeholder muscle map for spike S1: each triangle painted with the region of
    its dominant bone. Spike S2 replaces it with BodyParts3D's muscles."""
    from PIL import Image, ImageDraw

    def region(label):
        for key, rid in (("upperleg", 1), ("lowerleg", 2), ("foot", 3), ("toe", 3),
                         ("pelvis", 4), ("spine05", 4), ("spine04", 5), ("spine03", 5),
                         ("spine02", 6), ("spine01", 6), ("clavicle", 7), ("shoulder", 7),
                         ("upperarm", 8), ("lowerarm", 9), ("wrist", 10), ("finger", 10),
                         ("metacarpal", 10), ("neck", 11), ("head", 12), ("eye", 12)):
            if label.startswith(key):
                side = 0 if label.endswith(".L") or not label.endswith(".R") else 16
                return rid + side
        return 0

    img = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(img)
    dominant = jb[:, 0]  # strongest first
    for f in faces:
        rid = region(labels[int(dominant[f[0]])])
        pts = [(float(uv[i, 0] * size), float(uv[i, 1] * size)) for i in f]
        draw.polygon(pts, fill=rid, outline=rid)
    img.save(path)
    print(f"{path}: placeholder region map {size}x{size}")


def main():
    out_dir = sys.argv[1]
    shapes = "--shapes" in sys.argv[2:]
    names = [a for a in sys.argv[2:] if a != "--shapes"] or list(PRESETS)
    os.makedirs(out_dir, exist_ok=True)
    model = anny.Anny(local_changes="default").to(dtype=torch.float32)
    if shapes:
        for name in names:
            export_shapes(model, name, preset_phenotype(model, name), out_dir)
        return
    for name in names:
        position, uv, faces, jb, wq, labels = export(model, name, preset_phenotype(model, name), out_dir)
        if name == names[0]:
            region_map(uv, faces, jb, wq, labels, os.path.join(out_dir, "regions-placeholder.png"))


if __name__ == "__main__":
    main()
