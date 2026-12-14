"""Spike S2: the muscle map in Anny's UV space, projected from BodyParts3D.

    python -I /t/bp3d_map.py <bp3d obj dir> <anny .glb> <out dir> [size]

1. Landmarks (shoulder, elbow, wrist, hip, knee, ankle, neck) from BodyParts3D's
   bones and from Anny's skeleton.
2. Each muscle vertex goes from BodyParts3D's anatomical pose to Anny's rest
   pose through the frames of the body segments it may lie on (muscles.yaml,
   region), blended by distance as in skinning: length along each segment
   scales to Anny's, girth by the body's scale.
3. Every texel of Anny's UV map, as a point of the body's surface, takes the
   muscle found beneath it, within a few centimetres along the inward normal.
4. Regions BodyParts3D lacks, drawn by rule (ours, CC0): rectus abdominis
   and latissimus dorsi; the serratus only below the armpit; no muscle on the
   head, hands and feet.
5. Clean-up in UV space: majority filter, small islands out, cracks of skin
   between muscles filled, padding.

Writes muscles.png (red: one id a texel, 0 = skin; green: texels to bare
skin, up to 8), muscles.json (the catalogue with the ids and the
attribution), and preview images. Runs in gesto-assets.
"""
import json
import os
import sys

import numpy as np
import yaml
from PIL import Image, ImageDraw
from scipy import ndimage
from scipy.spatial import cKDTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glbio import read_glb  # noqa: E402

ATTRIBUTION = (
    "Muscle map derived from BodyParts3D, (c) The Database Center for Life Science, "
    "licensed under CC Attribution 4.0 International (https://creativecommons.org/licenses/by/4.0/); "
    "projected onto Anny/MakeHuman (CC0) by gesto's tools/assets/bp3d_map.py."
)

SIDES = {"R": "", "L": "M"}
REGION_SEGMENTS = {
    "arm": ["upperarm", "forearm"],
    "shoulder": ["torso_upper", "upperarm", "neck"],
    "trunk": ["torso_lower", "torso_upper", "neck", "thigh"],
    "neck": ["torso_upper", "neck"],
    "hip": ["torso_lower", "thigh"],
    "thigh": ["torso_lower", "thigh", "shin"],
    "leg": ["thigh", "shin"],
}


def read_obj(path):
    v, f = [], []
    with open(path) as fh:
        for line in fh:
            if line.startswith("v "):
                v.append([float(x) for x in line.split()[1:4]])
            elif line.startswith("f "):
                f.append([int(x.split("/")[0]) - 1 for x in line.split()[1:4]])
    return np.array(v, np.float64), np.array(f, np.int64)


def end_centroid(verts, up, top, frac=0.08, medial=None):
    """Centroid of the bone's end along its long axis (top or bottom)."""
    c = verts.mean(0)
    _, _, vt = np.linalg.svd(verts - c, full_matrices=False)
    axis = vt[0] if np.dot(vt[0], up) > 0 else -vt[0]
    t = (verts - c) @ axis
    sel = verts[t >= np.quantile(t, 1 - frac)] if top else verts[t <= np.quantile(t, frac)]
    if medial is not None:  # femur head: the medial half of the top end
        m = np.abs(sel[:, 0] - medial)
        sel = sel[m <= np.median(m)]
    return sel.mean(0)


def bp3d_landmarks(d):
    load = lambda fj: read_obj(os.path.join(d, fj + ".obj"))[0]  # noqa: E731
    up = np.array([0.0, 0.0, 1.0])
    bones = {
        "R": dict(humerus="FJ3368", radius="FJ3349", ulna="FJ3391", femur="FJ3365", tibia="FJ3387", fibula="FJ3366"),
        "L": dict(humerus="FJ3262", radius="FJ3277", ulna="FJ3286", femur="FJ3259", tibia="FJ3282", fibula="FJ3260"),
    }
    lm = {}
    femurs = {s: load(b["femur"]) for s, b in bones.items()}
    midline = (femurs["R"][:, 0].mean() + femurs["L"][:, 0].mean()) / 2
    for s, b in bones.items():
        hum, rad, uln = load(b["humerus"]), load(b["radius"]), load(b["ulna"])
        tib, fib = load(b["tibia"]), load(b["fibula"])
        lm[f"shoulder.{s}"] = end_centroid(hum, up, True)
        lm[f"elbow.{s}"] = end_centroid(hum, up, False)
        lm[f"wrist.{s}"] = (end_centroid(rad, up, False) + end_centroid(uln, up, False)) / 2
        lm[f"thumbside.{s}"] = end_centroid(rad, up, False) - end_centroid(uln, up, False)
        lm[f"hip.{s}"] = end_centroid(femurs[s], up, True, frac=0.1, medial=midline)
        lm[f"knee.{s}"] = end_centroid(femurs[s], up, False)
        lm[f"ankle.{s}"] = (end_centroid(tib, up, False, 0.05) + end_centroid(fib, up, False, 0.05)) / 2
    lm["neck"] = load("FJ3172").mean(0)  # C7
    skull = np.concatenate([load(f) for f in ("FJ1282", "FJ1285", "FJ1286", "FJ1289")])
    lm["head"] = skull.mean(0)
    sternum = np.concatenate([load(f) for f in ("FJ3153", "FJ3178", "FJ3290")])
    fwd = sternum.mean(0) - lm["neck"]
    fwd[2] = 0
    lm["forward"] = fwd / np.linalg.norm(fwd)
    lm["up"] = up
    return {k: np.asarray(v, np.float64) for k, v in lm.items()}


def anny_landmarks(body):
    pos = {b["name"]: b["head"] for b in body["bones"]}
    lm = {}
    for s in ("R", "L"):
        lm[f"shoulder.{s}"] = pos[f"upperarm01.{s}"]
        lm[f"elbow.{s}"] = pos[f"lowerarm01.{s}"]
        lm[f"wrist.{s}"] = pos[f"wrist.{s}"]
        lm[f"thumbside.{s}"] = pos[f"finger1-1.{s}"] - pos[f"finger5-1.{s}"]
        lm[f"hip.{s}"] = pos[f"upperleg01.{s}"]
        lm[f"knee.{s}"] = pos[f"lowerleg01.{s}"]
        lm[f"ankle.{s}"] = pos[f"foot.{s}"]
    lm["neck"] = pos["neck01"]
    lm["up"] = np.array([0.0, 1.0, 0.0])
    toes = (pos["toe2-1.L"] + pos["toe2-1.R"]) / 2 - (lm["ankle.L"] + lm["ankle.R"]) / 2
    toes[1] = 0
    lm["forward"] = toes / np.linalg.norm(toes)
    # Anny's head bone starts at the skull base; BodyParts3D's landmark is the skull's centre.
    lm["head"] = pos["head"] + lm["up"] * 0.09
    return lm


def segments(lm):
    """name -> (head, tail, lateral reference) for both sides and the trunk."""
    pelvis = (lm["hip.R"] + lm["hip.L"]) / 2
    waist = pelvis + 0.45 * (lm["neck"] - pelvis)
    seg = {
        "torso_lower": (pelvis, waist, lm["hip.R"] - lm["hip.L"]),
        "torso_upper": (waist, lm["neck"], lm["shoulder.R"] - lm["shoulder.L"]),
        "neck": (lm["neck"], lm["head"], lm["shoulder.R"] - lm["shoulder.L"]),
    }
    for s in ("R", "L"):
        seg[f"upperarm.{s}"] = (lm[f"shoulder.{s}"], lm[f"elbow.{s}"], None)
        seg[f"forearm.{s}"] = (lm[f"elbow.{s}"], lm[f"wrist.{s}"], lm[f"thumbside.{s}"])
        seg[f"thigh.{s}"] = (lm[f"hip.{s}"], lm[f"knee.{s}"], None)
        seg[f"shin.{s}"] = (lm[f"knee.{s}"], lm[f"ankle.{s}"], None)
    return seg


def frame(head, tail, lateral, forward):
    y = tail - head
    length = np.linalg.norm(y)
    y = y / length
    if lateral is None:  # limbs: the body's forward, square to the bone
        z = forward - np.dot(forward, y) * y
        z /= np.linalg.norm(z)
        x = np.cross(y, z)
    else:
        x = lateral - np.dot(lateral, y) * y
        x /= np.linalg.norm(x)
        z = np.cross(x, y)
    return head, np.stack([x, y, z]), length


def seg_distance(p, a, b):
    ab = b - a
    t = np.clip(((p - a) @ ab) / np.dot(ab, ab), 0, 1)
    return np.linalg.norm(p - (a + t[:, None] * ab), axis=1)


def map_points(points, names, seg_b, seg_a, lm_b, lm_a, girth, sigma):
    """BodyParts3D points (mm) to Anny's rest pose (m), blended over the segments."""
    outs, dists = [], []
    for name in names:
        hb, tb, rb = seg_b[name]
        ha, ta, ra = seg_a[name]
        ob, rb_, lb = frame(hb, tb, rb, lm_b["forward"])
        oa, ra_, la = frame(ha, ta, ra, lm_a["forward"])
        local = (points - ob) @ rb_.T  # x, y (along), z in mm
        local[:, 1] *= la / lb
        local[:, [0, 2]] *= girth
        outs.append(oa + local @ ra_)
        dists.append(seg_distance(points, hb, tb))
    d = np.stack(dists, 1)
    w = np.exp(-(((d - d.min(1, keepdims=True)) / sigma) ** 2))
    w /= w.sum(1, keepdims=True)
    return np.einsum("ns,nsk->nk", w, np.stack(outs, 1))


def sample_surface(v, f, spacing):
    """Vertices plus extra points on large triangles, so gaps stay under `spacing`."""
    tri = v[f]
    area = 0.5 * np.linalg.norm(np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0]), axis=1)
    n = np.ceil(area / (spacing**2)).astype(int)
    big = n > 1
    rng = np.random.default_rng(0)
    reps = np.repeat(np.nonzero(big)[0], n[big])
    r1, r2 = rng.random(len(reps)), rng.random(len(reps))
    s = np.sqrt(r1)
    extra = (1 - s)[:, None] * tri[reps, 0] + (s * (1 - r2))[:, None] * tri[reps, 1] + (s * r2)[:, None] * tri[reps, 2]
    return np.concatenate([v, extra])


def rasterize(uv, faces, size):
    """Per texel: triangle index and barycentrics (UV origin top-left, as glTF)."""
    tri_of = np.full((size, size), -1, np.int64)
    bary = np.zeros((size, size, 3), np.float32)
    px = uv * size - 0.5
    for t, (a, b, c) in enumerate(faces):
        pa, pb, pc = px[a], px[b], px[c]
        x0, y0 = np.floor(np.minimum(np.minimum(pa, pb), pc)).astype(int)
        x1, y1 = np.ceil(np.maximum(np.maximum(pa, pb), pc)).astype(int)
        x0, y0, x1, y1 = max(x0, 0), max(y0, 0), min(x1, size - 1), min(y1, size - 1)
        if x1 < x0 or y1 < y0:
            continue
        xs, ys = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1))
        p = np.stack([xs.ravel(), ys.ravel()], 1).astype(np.float64)
        m = np.array([[pb[0] - pa[0], pc[0] - pa[0]], [pb[1] - pa[1], pc[1] - pa[1]]])
        det = np.linalg.det(m)
        if abs(det) < 1e-12:
            continue
        l12 = np.linalg.solve(m, (p - pa).T).T
        l0 = 1 - l12.sum(1)
        inside = (l0 >= -1e-4) & (l12[:, 0] >= -1e-4) & (l12[:, 1] >= -1e-4)
        xi, yi = xs.ravel()[inside], ys.ravel()[inside]
        tri_of[yi, xi] = t
        bary[yi, xi] = np.stack([l0[inside], l12[inside, 0], l12[inside, 1]], 1)
    return tri_of, bary


def drawn_regions(ids, p, n, tri, body, lm, cat):
    """Our own regions (CC0) where BodyParts3D has no muscle, and the masks."""
    ids = ids.copy()
    key_id = {m["key"]: i for i, m in enumerate(cat)}
    mid = lambda key, right: 1 + 2 * key_id[key] + (0 if right else 1)  # noqa: E731
    up, fwd = lm["up"], lm["forward"]
    centre = (lm["hip.R"] + lm["hip.L"]) / 2
    lateral = lm["shoulder.R"] - lm["shoulder.L"]
    lateral /= np.linalg.norm(lateral)
    x = (p - centre) @ lateral  # > 0 on the right
    y = (p - centre) @ up
    h = (lm["neck"] - centre) @ up
    facing = n @ fwd
    right = x > 0

    # Rectus abdominis: the front band from the pubis to the xiphoid, 3.5 cm each side
    # at the pubis widening to 7.5 cm halfway up, then straight.
    up_frac = np.clip((y + 0.06) / (0.6 * h + 0.06), 0.0, 1.0)
    half = 0.035 + 0.04 * np.minimum(up_frac / 0.5, 1.0)
    ra = (facing > 0.35) & (np.abs(x) < half) & (y > -0.06) & (y < 0.6 * h)
    ids[ra] = np.where(right[ra], mid("rectus_abdominis", True), mid("rectus_abdominis", False))

    # Latissimus dorsi: the back's flanks below the scapula, outside the erectors, under
    # whatever lies over it (trapezius, deltoid, the rotator cuff).
    over = {mid(k, r) for k in ("trapezius_middle", "trapezius_lower", "trapezius_upper", "deltoid_posterior",
                                "deltoid_lateral", "infraspinatus", "teres_major") for r in (True, False)}
    shoulder_y = ((lm["shoulder.R"] + lm["shoulder.L"]) / 2 - centre) @ up
    names = [b["name"] for b in body["bones"]]
    faces = body["indices"][tri]
    dom = body["joints"][faces[:, 0], body["weights"][faces[:, 0]].argmax(1)]
    trunk = np.array([nm.startswith(("spine", "clavicle", "shoulder01", "pelvis", "root")) for nm in names])
    ld = (facing < 0.1) & (np.abs(x) > 0.06) & (y > 0.3 * h) & (y < shoulder_y - 0.07) & trunk[dom]
    ld &= ~np.isin(ids, list(over))
    ids[ld] = np.where(right[ld], mid("latissimus_dorsi", True), mid("latissimus_dorsi", False))

    # Serratus anterior: only on the side of the chest below the armpit. Its upper
    # slips lie deep, on the first ribs, and came through at the base of the neck.
    sa = np.isin(ids, [mid("serratus_anterior", True), mid("serratus_anterior", False)]) & (y > shoulder_y - 0.08)
    ids[sa] = 0

    # No muscle where the head, a hand or a foot moves the skin.
    bare = np.array([nm.startswith(("head", "eye", "finger", "metacarpal", "toe", "foot")) for nm in names])
    ids[bare[dom]] = 0
    return ids


def clean(ids, covered, n_ids, min_island):
    # Majority over 5x5 among covered texels with a muscle or skin.
    votes = np.zeros((n_ids + 1,) + ids.shape, np.float32)
    for k in range(n_ids + 1):
        votes[k] = ndimage.uniform_filter((ids == k).astype(np.float32), size=5)
    out = np.where(covered, votes.argmax(0), 0).astype(np.uint8)
    # Islands smaller than min_island texels become skin, but a muscle's largest: a
    # small muscle (the tensor fasciae latae) keeps its place on the map.
    for k in range(1, n_ids + 1):
        lab, n = ndimage.label(out == k)
        if n == 0:
            continue
        sizes = ndimage.sum(np.ones_like(lab), lab, index=np.arange(1, n + 1))
        largest = int(np.argmax(sizes)) + 1
        for i, sz in enumerate(sizes, start=1):
            if sz < min_island and i != largest:
                out[lab == i] = 0
    # Cracks: skin narrower than 5 texels, between muscles, takes the nearest muscle:
    # the map's gaps between two muscles lying side by side.
    skin = covered & (out == 0)
    disk = np.hypot(*np.mgrid[-2:3, -2:3]) <= 2.0
    crack = skin & ~ndimage.binary_opening(skin, structure=disk)
    if crack.any():
        _, (my, mx) = ndimage.distance_transform_edt(~(covered & (out > 0)), return_indices=True)
        out[crack] = out[my[crack], mx[crack]]
    # Padding: uncovered texels take the nearest covered texel's id (up to 6 px).
    dist, (iy, ix) = ndimage.distance_transform_edt(~covered, return_indices=True)
    pad = (~covered) & (dist <= 6)
    out[pad] = out[iy[pad], ix[pad]]
    return out


EDGE_CAP = 8


def edge_distance(ids, covered, cap=EDGE_CAP):
    """Texels from each muscle texel to bare skin: the muscles' outline, not the seams
    between two muscles. Uncovered texels, between UV islands, are no skin; the padding
    takes its nearest covered texel's value, like the ids. Capped: the renderer fades a
    muscle's colour over its outer few texels only."""
    skin = covered & (ids == 0)
    dist = ndimage.distance_transform_edt(~skin).astype(np.float32)
    dist[skin] = 0
    _, (iy, ix) = ndimage.distance_transform_edt(~covered, return_indices=True)
    pad = ~covered
    dist[pad] = dist[iy[pad], ix[pad]]
    return np.clip(np.rint(dist), 0, cap).astype(np.uint8)


def main():
    bp3d_dir, glb_path, out_dir = sys.argv[1:4]
    size = int(sys.argv[4]) if len(sys.argv) > 4 else 1024
    os.makedirs(out_dir, exist_ok=True)
    cat = yaml.safe_load(open(os.path.join(HERE, "muscles.yaml")))["muscles"]

    body = read_glb(glb_path)
    lm_b, lm_a = bp3d_landmarks(bp3d_dir), anny_landmarks(body)
    seg_b, seg_a = segments(lm_b), segments(lm_a)
    shoulder_ratio = np.linalg.norm(lm_a["shoulder.R"] - lm_a["shoulder.L"]) / np.linalg.norm(lm_b["shoulder.R"] - lm_b["shoulder.L"])
    torso_ratio = np.linalg.norm(lm_a["neck"] - (lm_a["hip.R"] + lm_a["hip.L"]) / 2) / np.linalg.norm(
        lm_b["neck"] - (lm_b["hip.R"] + lm_b["hip.L"]) / 2
    )
    # Not the hips: MakeHuman's hip joint sits well outside the femoral head (221 mm apart
    # against BodyParts3D's 155), so their ratio says nothing about build.
    girth = (shoulder_ratio + torso_ratio) / 2
    report = {"girth_m_per_mm": girth, "landmarks_bp3d_mm": {k: np.round(v, 1).tolist() for k, v in lm_b.items()},
              "landmarks_anny_m": {k: np.round(v, 4).tolist() for k, v in lm_a.items()}}

    # Muscles to Anny space.
    points, labels, entries = [], [], []
    for i, m in enumerate(cat):
        for side, suffix in SIDES.items():
            mid = 1 + 2 * i + (0 if side == "R" else 1)
            files = m.get("left") if (side == "L" and m.get("left")) else [e + suffix for e in m["elements"]]
            entries.append({"id": mid, "key": m["key"], "side": side, "en": m["en"], "it": m["it"],
                            "wger": m.get("wger", []), "source": "BodyParts3D " + " ".join(files) if files else "gesto (to draw)"})
            if not files:
                continue
            names = [s if s.startswith(("torso", "neck")) else f"{s}.{side}" for s in REGION_SEGMENTS[m["region"]]]
            for fj in files:
                v, f = read_obj(os.path.join(bp3d_dir, fj + ".obj"))
                pts = sample_surface(v, f, spacing=4.0)
                mapped = map_points(pts, names, seg_b, seg_a, lm_b, lm_a, girth, sigma=30.0)
                points.append(mapped)
                labels.append(np.full(len(mapped), mid, np.uint8))
    points, labels = np.concatenate(points), np.concatenate(labels)
    tree = cKDTree(points)
    report["muscle_points"] = int(len(points))

    # Texels to body surface points.
    pos, nor, uv, faces = body["position"], body["normal"], body["uv"], body["indices"]
    tri_of, bary = rasterize(uv, faces, size)
    covered = tri_of >= 0
    t = tri_of[covered]
    b = bary[covered].astype(np.float64)
    p = np.einsum("nk,nkd->nd", b, pos[faces[t]])
    n = np.einsum("nk,nkd->nd", b, nor[faces[t]])
    n /= np.linalg.norm(n, axis=1, keepdims=True)

    # The muscle beneath: nearest point within reach that lies inward of the skin.
    reach = 0.045
    dist, idx = tree.query(p, k=12, distance_upper_bound=reach)
    ok = np.isfinite(dist)
    idx_safe = np.where(ok, idx, 0)
    depth = np.einsum("nkd,nd->nk", points[idx_safe] - p[:, None, :], n)
    ok &= depth <= 0.008
    score = np.where(ok, dist, np.inf)
    best = score.argmin(1)
    hit = np.isfinite(score[np.arange(len(p)), best])
    raw = np.zeros((size, size), np.uint8)
    vals = np.where(hit, labels[idx_safe[np.arange(len(p)), best]], 0).astype(np.uint8)
    raw[covered] = vals
    raw[covered] = drawn_regions(raw[covered], p, n, t, body, lm_a, cat)

    ids = clean(raw, covered, 2 * len(cat), min_island=max(30, size * size // 20000))
    # Red: the muscle id. Green: texels to bare skin. Blue: unused. No alpha,
    # so a browser canvas cannot premultiply the ids away.
    edge = edge_distance(ids, covered)
    rgb = np.stack([ids, edge, np.zeros_like(ids)], axis=-1)
    Image.fromarray(rgb, "RGB").save(os.path.join(out_dir, "muscles.png"), optimize=True)

    counts = np.bincount(ids[covered].ravel(), minlength=2 * len(cat) + 1)
    raw_counts = np.bincount(raw[covered].ravel(), minlength=2 * len(cat) + 1)
    for e in entries:
        e["texels"] = int(counts[e["id"]])
        e["texels_raw"] = int(raw_counts[e["id"]])
    # Side check: right muscles should lie on Anny's right (its .R bones).
    right_x = lm_a["shoulder.R"][0]
    side_ok = {}
    for e in entries:
        mask = ids == e["id"]
        if not mask.any():
            continue
        tt = tri_of[mask & covered]
        cx = pos[faces[tt]].mean((0, 1))[0]
        side_ok[e["key"] + "." + e["side"]] = bool(np.sign(cx) == np.sign(right_x)) == (e["side"] == "R")
    report["coverage"] = {"covered_texels": int(covered.sum()), "muscle_texels": int((ids[covered] > 0).sum()),
                          "raw_muscle_texels": int((raw[covered] > 0).sum())}
    report["side_mismatches"] = [k for k, v in side_ok.items() if not v]
    json.dump({"attribution": ATTRIBUTION, "size": size, "muscles": entries}, open(os.path.join(out_dir, "muscles.json"), "w"), indent=1)
    json.dump(report, open(os.path.join(out_dir, "report.json"), "w"), indent=1)

    # Previews: the map in false colours, and the mapped muscles over Anny's silhouette.
    rng = np.random.default_rng(7)
    pal = rng.integers(60, 255, (256, 3)).astype(np.uint8)
    pal[0] = (30, 30, 30)
    Image.fromarray(pal[ids]).resize((512, 512), Image.NEAREST).save(os.path.join(out_dir, "preview-map.png"))
    img = Image.new("RGB", (900, 900), (20, 20, 24))
    d = ImageDraw.Draw(img)
    lo, hi = pos.min(0), pos.max(0)
    sc = 800 / (hi[1] - lo[1])
    def to_px(q, axis, off):  # noqa: E306
        return np.stack([off + (q[:, axis] - (lo[axis] + hi[axis]) / 2) * sc, 850 - (q[:, 1] - lo[1]) * sc], 1)
    for axis, off in ((0, 225), (2, 675)):
        for q in to_px(pos[::3], axis, off):
            d.point(tuple(q), fill=(90, 90, 90))
        sel = np.arange(0, len(points), 7)
        for q, l in zip(to_px(points[sel], axis, off), labels[sel]):
            d.point(tuple(q), fill=tuple(int(c) for c in pal[l]))
    img.save(os.path.join(out_dir, "preview-fit.png"))
    print(json.dumps({k: report[k] for k in ("muscle_points", "coverage", "side_mismatches", "girth_m_per_mm")}))
    print("empty:", [e["key"] + "." + e["side"] for e in entries if e["texels"] == 0])


if __name__ == "__main__":
    main()
