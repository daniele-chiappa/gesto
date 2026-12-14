"""Synthetic phone photos of Anny bodies, with their truth, for the F8 photo fit.

    python -I /t/photo_fixtures.py <out dir> [--only s01,s07]

Twelve subjects, s01-s06 male and s07-s12 female, drawn from a fixed seed and
wider than the model the fit will use: the whole phenotype, the fit's 18 local
changes and ten it does not model (left and right drawn apart). Each stands in
an A-pose and is photographed three times, front, side (its left or right,
three of each sex each way) and back, by a pinhole camera like a phone's main one, portrait 1512 x 2016. No
person is ever photographed: the bodies are Anny's and the pictures come from
the z-buffer rasterizer below (numpy, the depth test a torch scatter-min), at
2x and box-downscaled for antialiased edges. Lambert shading from a point light
near the camera, a softer wrapped fill from above and a hemispheric ambient,
per-pixel (perspective-correct) interpolated normals and albedo; a skin tone a
subject with low-frequency noise, dark shorts on everybody and a sports top on
the women, as per-vertex colours and coverage (the hems sharpened per pixel,
see albedo); a plain wall with a gentle vertical gradient and a floor with a
soft contact shadow, ray cast with the same camera; Gaussian noise sigma 2.

Writes to <out>:
    <s>-front.jpg <s>-side.jpg <s>-back.jpg   JPEG q90; EXIF Make "gesto",
                    Model "synthetic", FocalLengthIn35mmFilm (0xA405) the f35
    <s>.json        the truth (below)
    <s>-rest.bin    rest (unposed) vertices, little-endian f32 [13718][3], glTF
                    frame, metres, Anny's vertex order and Anny's own origin
    <s>-posed.bin   posed vertices, same layout, in the cameras' frame
    contact.jpg     the 36 photos as labelled thumbnails, two subjects a row

Frames. Anny is Z-up with X to the body's left and its face towards -Y; the
glTF frame (C, from export_anny.py: (x, y, z) -> (x, z, -y)) is Y-up, X to the
body's left, and the body faces +Z. The cameras use the glTF frame, metres,
with the posed body's lowest vertex at y = 0 (the floor) and its root joint on
the vertical axis x = z = 0. A camera at yaw psi stands at
(d sin psi, h, d cos psi): front 0, back 180, side +90 on the body's left
(+X) or -90 on its right, each with +-5 degrees of jitter. Pixels: u right, v
down, (0, 0) the image's top-left corner, so pixel (i, j) covers
[j, j+1) x [i, i+1) and the principal point is the image centre.

The pose. Anny's rest (identity deltas in its default 'local-ref'
parameterisation) is not the anatomical position: the arms hang about 40
degrees out with the elbows bent about 42 degrees forward and the thighs stand
3 to 6 degrees out, by body. So the angles drawn are absolute, from the
anatomical position as gesto's joints.rs has it (shoulder and hip pointing
down, elbow straight), and each joint takes the delta from its rest angle:
  - upper arm 30-45 degrees out from hanging: the shoulder -> elbow segment
    (upperarm01 -> lowerarm01 heads) in the frontal plane;
  - elbow 0-10 degrees bent: the angle between that segment and the forearm
    (lowerarm01 -> wrist heads), unbent about its own bending axis
    (upper arm x forearm at rest, per subject and side);
  - thigh 3-8 degrees out from vertical: the hip -> knee segment
    (upperleg01 -> lowerleg01 heads) in the frontal plane;
  - everything else at rest (identity), knees and feet included: the feet's
    tilt is the thigh's delta, a few degrees at most.
The abduction axes are found numerically (find_abduction_axes): a 10 degree
delta about each axis on the average body, keeping the one that swings the
segment out in the frontal plane with the hand or foot moving outward and no
forward motion. In 'local-ref' the deltas are rotations about world-aligned
axes at the joint (Anny's frame), so the four come out as Anny's Y axis (the
front-back axis): upperarm01.L and upperleg01.L abduct with a negative angle
about +Y, upperarm01.R and upperleg01.R with a positive one; X swings the limb
forward or back, Z turns it about the vertical. The script measures the result on the posed
bones and stops if it misses the drawn angle by more than 0.05 degrees.

The truth, <s>.json: the preset, the phenotype (height set by two evaluations,
as preset_phenotype does, with the local changes in), every local change used
and the fit's alone, the labels skipped (not in this Anny), the pose (drawn,
measured, rest, and the deltas fed to Anny), the side of the side view, skin
tone and clothes, height_m (rest, Y extent), mass_kg (rest-mesh volume x 1010
kg/m^3; the mesh is closed, and its four shells, the body and three small
inner ones, all count), the 23 COCO keypoints in 3D, and per view the camera (position,
target, up, roll, yaw, f35, f_px, size, world-to-camera) and the keypoints
projected to pixels. Runs in gesto-assets with Anny at /anny, offline.
"""
import json
import math
import os
import sys
import time

sys.path.insert(0, "/t")

import anny_env  # noqa: E402,F401  (before anny)
import numpy as np  # noqa: E402
import torch  # noqa: E402
from PIL import Image, ImageDraw, ImageFont  # noqa: E402

import anny  # noqa: E402
from anny.keypoints import KeypointsRegressor  # noqa: E402
from export_anny import C  # noqa: E402

SEED = 812  # F8
W, H = 1512, 2016  # portrait, 3:4, like a phone's 12 MP main camera binned down
SS = 2  # supersampling: render at 2x, then a 2x2 box filter
DIAG35 = 43.2666  # mm, the 35 mm frame's diagonal
DENSITY = 1010.0  # kg/m^3
MARGIN = 0.03  # of the image height, above and below the body

FIT_LOCALS = [
    "measure-neck-circ-incr", "measure-neck-height-incr", "measure-shoulder-dist-incr",
    "measure-bust-circ-incr", "measure-underbust-circ-incr", "measure-waist-circ-incr",
    "measure-hips-circ-incr", "stomach-pregnant-incr", "buttocks-volume-incr",
    "measure-napetowaist-dist-incr", "measure-waisttohip-dist-incr",
    "measure-upperarm-circ-incr", "measure-upperarm-length-incr",
    "measure-lowerarm-length-incr", "measure-thigh-circ-incr",
    "measure-upperleg-height-incr", "measure-calf-circ-incr", "measure-lowerleg-height-incr",
]
FIT_RANGE = (-0.7, 0.7)
FIT_RANGES = {"stomach-pregnant-incr": (-0.3, 0.6)}
EXTRA_LOCALS = [
    "torso-vshape-incr", "torso-scale-depth-incr", "torso-muscle-pectoral-incr",
    "hip-scale-horiz-incr", "neck-double-incr", "l-upperleg-fat-incr", "r-upperleg-fat-incr",
    "l-upperarm-fat-incr", "r-upperarm-fat-incr", "head-scale-incr",
]
EXTRA_RANGE = (-0.4, 0.4)
HEIGHTS = {"male": (1.55, 1.95), "female": (1.48, 1.82)}

# sRGB skin tones, light to dark; a subject takes a point along the line.
SKIN = [(241, 214, 196), (230, 194, 168), (218, 176, 144), (200, 154, 118), (178, 130, 96),
        (150, 104, 74), (122, 82, 58), (96, 64, 46), (76, 53, 40), (62, 44, 35)]
SHORTS = [(26, 26, 30), (30, 34, 56), (46, 46, 50), (42, 30, 32)]  # black, navy, charcoal, dark brown
TOPS = [(26, 26, 30), (34, 40, 66), (64, 26, 40), (28, 54, 58), (46, 46, 50)]
WALLS = [(232, 228, 218), (212, 214, 212), (226, 214, 196), (200, 208, 216), (208, 214, 198),
         (238, 234, 228)]
FLOORS = [(150, 118, 88), (126, 124, 120), (178, 160, 134), (108, 88, 70), (162, 160, 154)]

VIEWS = ("front", "side", "back")
ARM_BONES = ("shoulder01", "upperarm", "lowerarm", "wrist", "finger", "metacarpal")
HEAD_BONES = ("neck", "head", "eye")


# ---------------------------------------------------------------- small maths

def rotation(axis, deg):
    """Right-handed rotation by deg about a unit axis (Rodrigues), 3x3."""
    a = np.asarray(axis, dtype=np.float64)
    a = a / np.linalg.norm(a)
    t = math.radians(deg)
    k = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    return np.eye(3) + math.sin(t) * k + (1 - math.cos(t)) * (k @ k)


def unit(v):
    return v / np.linalg.norm(v)


def frontal(d, side):
    """A segment's angle out from straight down in Anny's frontal (X-Z) plane,
    degrees, positive away from the body's midline; side +1 left, -1 right."""
    return math.degrees(math.atan2(side * d[0], -d[2]))


def bend(u, f):
    return math.degrees(math.acos(np.clip(u @ f / np.linalg.norm(u) / np.linalg.norm(f), -1, 1)))


def to_srgb(lin):
    lin = np.clip(lin, 0, 1)
    return np.where(lin <= 0.0031308, 12.92 * lin, 1.055 * np.power(lin, 1 / 2.4) - 0.055)


def to_linear(srgb):
    s = np.asarray(srgb, dtype=np.float64) / 255.0
    return np.where(s <= 0.04045, s / 12.92, np.power((s + 0.055) / 1.055, 2.4))


def rnd(x, n=6):
    if isinstance(x, dict):
        return {k: rnd(v, n) for k, v in x.items()}
    if isinstance(x, (list, tuple)):
        return [rnd(v, n) for v in x]
    if isinstance(x, np.ndarray):
        return rnd(x.tolist(), n)
    if isinstance(x, (float, np.floating)):
        return round(float(x), n)
    if isinstance(x, np.integer):
        return int(x)
    return x


# ---------------------------------------------------------------- Anny

class Body:
    def __init__(self):
        self.model = anny.Anny(local_changes="default").to(dtype=torch.float32)
        self.labels = list(self.model.bone_labels)
        self.idx = {n: i for i, n in enumerate(self.labels)}
        self.faces = self.model.faces.numpy().astype(np.int64)
        self.local_labels = set(self.model.local_change_labels)
        self.kp = KeypointsRegressor.coco(self.model)
        w9 = self.model.vertex_bone_weights.numpy().astype(np.float64)
        j9 = self.model.vertex_bone_indices.numpy()
        w9 = w9 / w9.sum(1, keepdims=True)

        def share(prefixes):
            on = np.array([lab.startswith(prefixes) for lab in self.labels])
            return (w9 * on[j9]).sum(1)

        self.arm_weight = share(ARM_BONES)  # each vertex's skinning weight on the arm and hand
        self.head_weight = share(HEAD_BONES)

    def run(self, ph, lc, deltas=None):
        pose = torch.eye(4, dtype=torch.float32)[None, None].repeat(1, self.model.bone_count, 1, 1)
        for bone, r in (deltas or {}).items():
            pose[0, self.idx[bone], :3, :3] = torch.tensor(r, dtype=torch.float32)
        with torch.no_grad():
            out = self.model(pose_parameters=pose, phenotype_kwargs=ph, local_changes_kwargs=lc)
            kp = self.kp(out)[0].double().numpy()
        return {"rest": out["rest_vertices"][0].double().numpy(),
                "posed": out["vertices"][0].double().numpy(),
                "rest_heads": out["rest_bone_poses"][0, :, :3, 3].double().numpy(),
                "heads": out["bone_poses"][0, :, :3, 3].double().numpy(),
                "keypoints": kp}

    def head(self, out, bone, key="heads"):
        return out[key][self.idx[bone]]

    def angles(self, out):
        """The pose's measured angles, degrees, from the posed bone heads."""
        a = {"upperarm_abduction_deg": {}, "elbow_flexion_deg": {}, "thigh_abduction_deg": {},
             "hip_ankle_abduction_deg": {}}
        for s, side, name in (("L", 1, "left"), ("R", -1, "right")):
            sh, el, wr = (self.head(out, f"{b}.{s}") for b in ("upperarm01", "lowerarm01", "wrist"))
            hp, kn, an = (self.head(out, f"{b}.{s}") for b in ("upperleg01", "lowerleg01", "foot"))
            a["upperarm_abduction_deg"][name] = frontal(el - sh, side)
            a["elbow_flexion_deg"][name] = bend(el - sh, wr - el)
            a["thigh_abduction_deg"][name] = frontal(kn - hp, side)
            a["hip_ankle_abduction_deg"][name] = frontal(an - hp, side)
        return a


LIMBS = (("upperarm01.L", "lowerarm01.L", "wrist.L", 1), ("upperarm01.R", "lowerarm01.R", "wrist.R", -1),
         ("upperleg01.L", "lowerleg01.L", "foot.L", 1), ("upperleg01.R", "lowerleg01.R", "foot.R", -1))


def find_abduction_axes(body):
    """For upperarm01.L/R and upperleg01.L/R: the delta axis (Anny's frame,
    'local-ref') and sign that abduct the limb. Each axis gets a 10 degree
    delta on the average body; the one that turns the segment furthest in the
    frontal plane wins, and the sign is the one that moves the hand or foot
    outward. Returns {bone: (axis, sign, table)}."""
    ph = {k: 0.5 for k in ("gender", "age", "muscle", "weight", "height", "proportions")}
    base = body.run(ph, {})
    found = {}
    for bone, end, tip, side in LIMBS:
        table = []
        a0 = frontal(body.head(base, end) - body.head(base, bone), side)
        for ax in range(3):
            e = np.zeros(3)
            e[ax] = 1.0
            out = body.run(ph, {}, {bone: rotation(e, 10.0)})
            d = body.head(out, tip) - body.head(base, tip)
            table.append({"axis": "XYZ"[ax], "tip": tip,
                          "tip_outward_mm": side * d[0] * 1000, "tip_up_mm": d[2] * 1000,
                          "tip_forward_mm": -d[1] * 1000,
                          "frontal_change_deg": frontal(body.head(out, end) - body.head(out, bone), side) - a0})
        best = max(range(3), key=lambda k: abs(table[k]["frontal_change_deg"]))
        t = table[best]
        sign = 1.0 if t["tip_outward_mm"] > 0 else -1.0
        assert abs(t["tip_forward_mm"]) < 0.05 * abs(t["tip_outward_mm"]), (bone, table)
        assert sign * t["frontal_change_deg"] > 9.0, (bone, table)
        axis = np.zeros(3)
        axis[best] = 1.0
        found[bone] = (axis, sign, table)
        print(f"  {bone}: abducts about {'+' if sign > 0 else '-'}{'XYZ'[best]} "
              f"(+10 deg about +{'XYZ'[best]}: {tip} {t['tip_outward_mm']:+.0f} mm out, "
              f"{t['tip_forward_mm']:+.1f} mm forward, segment {t['frontal_change_deg']:+.2f} deg)")
    return found


def solve_height(body, ph, lc, target):
    """The height parameter that gives a rest body target metres tall
    (linear in it with the rest fixed)."""
    tall = [np.ptp(body.run({**ph, "height": x}, lc)["rest"][:, 2]) for x in (0.0, 1.0)]
    return (target - tall[0]) / (tall[1] - tall[0]), tall


# ---------------------------------------------------------------- the subject

def draw_subject(body, k, rng, tone_t, side_view, height_t):
    sid = f"s{k + 1:02d}"
    preset = "male" if k < 6 else "female"
    ph = {"gender": rng.uniform(0.0, 0.15) if preset == "male" else rng.uniform(0.85, 1.0),
          "age": rng.uniform(0.77, 0.83), "proportions": rng.uniform(0.2, 0.8),
          "muscle": rng.uniform(0.1, 0.9), "weight": rng.uniform(0.1, 0.9)}
    lo, hi = HEIGHTS[preset]
    target_h = lo + height_t * (hi - lo)
    fit = {lab: rng.uniform(*FIT_RANGES.get(lab, FIT_RANGE)) for lab in FIT_LOCALS}
    extra = {lab: rng.uniform(*EXTRA_RANGE) for lab in EXTRA_LOCALS}
    skipped = [lab for lab in FIT_LOCALS + EXTRA_LOCALS if lab not in body.local_labels]
    fit = {k_: v for k_, v in fit.items() if k_ not in skipped}
    extra = {k_: v for k_, v in extra.items() if k_ not in skipped}
    lc = {**fit, **extra}
    redraws = 0
    while True:
        x, tall = solve_height(body, ph, lc, target_h)
        if 0.0 <= x <= 1.0 or redraws >= 50:
            break
        redraws += 1
        target_h = rng.uniform(*HEIGHTS[preset])
    ph["height"] = float(np.clip(x, 0.0, 1.0))
    pose_target = {
        "upperarm_abduction_deg": {"left": rng.uniform(30, 45), "right": rng.uniform(30, 45)},
        "elbow_flexion_deg": {"left": rng.uniform(0, 10), "right": rng.uniform(0, 10)},
        "thigh_abduction_deg": {"left": rng.uniform(3, 8), "right": rng.uniform(3, 8)},
    }
    skin = np.array([np.interp(tone_t * (len(SKIN) - 1), np.arange(len(SKIN)), [c[i] for c in SKIN])
                     for i in range(3)])
    look = {
        "skin_srgb": skin,
        "skin_tone_t": tone_t,  # 0 the lightest of SKIN, 1 the darkest
        "shorts_srgb": np.array(SHORTS[rng.integers(len(SHORTS))], float),
        "top_srgb": np.array(TOPS[rng.integers(len(TOPS))], float) if preset == "female" else None,
        "wall_srgb": np.array(WALLS[rng.integers(len(WALLS))], float),
        "floor_srgb": np.array(FLOORS[rng.integers(len(FLOORS))], float),
        "wall_gradient": rng.uniform(-0.08, 0.08),  # relative change per metre up
        "wall_distance_m": rng.uniform(0.6, 1.4),  # behind the body's axis
        "noise_seed": int(rng.integers(1 << 31)),
    }
    return {"id": sid, "preset": preset, "phenotype": ph, "fit": fit, "extra": extra, "lc": lc,
            "skipped": skipped, "target_height": target_h, "height_redraws": redraws,
            "height_at_0_1": tall, "pose_target": pose_target, "side_view": side_view, "look": look}


def pose_subject(body, subj, axes):
    """Rest, identity and posed outputs; the deltas that give the drawn angles."""
    ph, lc = subj["phenotype"], subj["lc"]
    ident = body.run(ph, lc)
    rest_angles = body.angles(ident)
    tgt = subj["pose_target"]
    deltas, record = {}, {}
    for s, name in (("L", "left"), ("R", "right")):
        # elbow: unbend about its own axis, at rest, by rest - target
        sh, el, wr = (body.head(ident, f"{b}.{s}") for b in ("upperarm01", "lowerarm01", "wrist"))
        axis = unit(np.cross(el - sh, wr - el))
        ang = -(rest_angles["elbow_flexion_deg"][name] - tgt["elbow_flexion_deg"][name])
        deltas[f"lowerarm01.{s}"] = rotation(axis, ang)
        record[f"lowerarm01.{s}"] = {"axis": axis, "angle_deg": ang}
        for bone, key in ((f"upperarm01.{s}", "upperarm_abduction_deg"), (f"upperleg01.{s}", "thigh_abduction_deg")):
            ax, sign, _ = axes[bone]
            ang = sign * (tgt[key][name] - rest_angles[key][name])
            deltas[bone] = rotation(ax, ang)
            record[bone] = {"axis": ax, "angle_deg": ang}
    posed = body.run(ph, lc, deltas)
    got = body.angles(posed)
    for key in tgt:
        for name in ("left", "right"):
            err = got[key][name] - tgt[key][name]
            assert abs(err) < 0.05, (subj["id"], key, name, err)
    return ident, posed, rest_angles, got, record


# ---------------------------------------------------------------- appearance

def lowfreq(rng, p, n=8, wl=(0.07, 0.35)):
    """Smooth noise of unit-ish variance over 3D points: a sum of plane waves."""
    acc = np.zeros(len(p))
    for _ in range(n):
        d = unit(rng.normal(size=3))
        acc += np.sin(2 * np.pi * (p @ d) / rng.uniform(*wl) + rng.uniform(0, 2 * np.pi))
    return acc / math.sqrt(n / 2)


def ramp(d, width=0.06):
    """0 to 1 across a band edge, linear over width metres, 0.5 on the edge."""
    return np.clip(0.5 + d / width, 0.0, 1.0)


def albedo(body, subj, out):
    """Per-vertex colours, decided on the rest mesh (Anny's frame): the skin
    (linear albedo with low-frequency noise), the clothes' colour and their
    coverage. Shorts from below the navel to the upper thighs; for the women a
    sports top from under the bust to the armpits, with straps over the
    shoulders. The bands are planes relative to the hip, knee and shoulder
    joints; the arms and hands (skinning weight on them over a half) and the
    neck and head never take clothes. Coverage ramps linearly over 6 cm across
    each edge, wider than a triangle, so its per-pixel interpolation crosses
    0.5 right on the edge and shade() sharpens it there: straight hems from
    per-vertex values."""
    look = subj["look"]
    rng = np.random.default_rng(look["noise_seed"])
    rest = out["rest"]
    z = rest[:, 2]
    ax = np.abs(rest[:, 0])
    hd = lambda b: body.head(out, b, "rest_heads")  # noqa: E731
    hip_z = (hd("upperleg01.L")[2] + hd("upperleg01.R")[2]) / 2
    knee_z = (hd("lowerleg01.L")[2] + hd("lowerleg01.R")[2]) / 2
    sh_z = (hd("upperarm01.L")[2] + hd("upperarm01.R")[2]) / 2
    sh_x = (hd("upperarm01.L")[0] - hd("upperarm01.R")[0]) / 2
    torso = sh_z - hip_z
    thigh = hip_z - knee_z
    n1, n2, n3 = (lowfreq(rng, rest) for _ in range(3))
    skin = to_linear(look["skin_srgb"])[None] * (1 + 0.05 * n1[:, None])
    skin[:, 0] *= 1 + 0.025 * n2  # blotches of red
    skin[:, 2] *= 1 - 0.02 * n2
    free = np.minimum(ramp(0.5 - body.arm_weight, 0.3), ramp(0.5 - body.head_weight, 0.3))
    edges = {"shorts_low_z": hip_z - 0.42 * thigh, "shorts_high_z": hip_z + 0.17 * torso}
    shorts = np.minimum.reduce([ramp(z - edges["shorts_low_z"]), ramp(edges["shorts_high_z"] - z), free])
    fabric = (1 + 0.04 * n3)[:, None]
    cloth = to_linear(look["shorts_srgb"])[None] * fabric
    cover = shorts
    if look["top_srgb"] is not None:
        edges.update(top_low_z=sh_z - 0.42 * torso, top_high_z=sh_z - 0.13 * torso,
                     strap_inner_x=0.40 * sh_x, strap_outer_x=0.62 * sh_x)
        band = np.minimum(ramp(z - edges["top_low_z"]), ramp(edges["top_high_z"] - z))
        straps = np.minimum.reduce([ramp(z - edges["top_low_z"]), ramp(ax - edges["strap_inner_x"], 0.03),
                                    ramp(edges["strap_outer_x"] - ax, 0.03)])
        top = np.minimum(np.maximum(band, straps), free)
        cloth = np.where((top > shorts)[:, None], to_linear(look["top_srgb"])[None] * fabric, cloth)
        cover = np.maximum(shorts, top)
    edges.update(hip_joint_z=hip_z, knee_joint_z=knee_z, shoulder_joint_z=sh_z, shoulder_joint_x=sh_x)
    return np.clip(skin, 0, 1), np.clip(cloth, 0, 1), cover, edges


# ---------------------------------------------------------------- camera

def make_camera(rng, view, side_view):
    nominal = {"front": 0.0, "back": 180.0, "side": 90.0 if side_view == "left" else -90.0}[view]
    yaw = nominal + rng.uniform(-5, 5)
    f35 = float(rng.choice([24, 26, 28]))
    dist = rng.uniform(2.3, 3.2)
    cam_h = rng.uniform(0.9, 1.3)
    aim_h = rng.uniform(0.8, 1.0)
    jitter = rng.uniform(-0.05, 0.05)
    roll = rng.uniform(-2, 2)
    p = math.radians(yaw)
    h = np.array([math.sin(p), 0.0, math.cos(p)])  # axis -> camera, horizontal
    pos = h * dist + np.array([0.0, cam_h, 0.0])
    side = np.cross(-h, [0.0, 1.0, 0.0])  # the camera's right, horizontal
    target = np.array([0.0, aim_h, 0.0]) + jitter * side
    f = unit(target - pos)
    r = unit(np.cross(f, [0.0, 1.0, 0.0]))
    u = np.cross(r, f)
    rr = rotation(f, roll)
    r, u = rr @ r, rr @ u
    f_px = f35 / DIAG35 * math.hypot(W, H)
    R = np.stack([r, -u, f])  # world -> camera: x right, y down, z forward (OpenCV)
    return {"view": view, "nominal_yaw_deg": nominal, "yaw_deg": yaw, "f35_mm": f35, "f_px": f_px,
            "distance_m": dist, "height_m": cam_h, "aim_height_m": aim_h, "aim_sideways_m": jitter,
            "roll_deg": roll, "position": pos, "target": target, "up": u, "right": r, "forward": f,
            "R": R, "t": -R @ pos, "wall_normal": h}


def project(cam, pts, scale=1):
    pc = pts @ cam["R"].T + cam["t"]
    fp = cam["f_px"] * scale
    return np.stack([fp * pc[:, 0] / pc[:, 2] + W * scale / 2,
                     fp * pc[:, 1] / pc[:, 2] + H * scale / 2], 1), pc[:, 2]


def fits(cam, verts):
    uv, z = project(cam, verts)
    return (z.min() > 0.3 and uv[:, 1].min() >= MARGIN * H and uv[:, 1].max() <= (1 - MARGIN) * H
            and uv[:, 0].min() >= 0.01 * W and uv[:, 0].max() <= 0.99 * W)


# ---------------------------------------------------------------- rendering

KEY_FILL = 1 << 62


def rasterize(x, y, z, faces, w, h, budget=4_000_000, eps=1e-9):
    """Z-buffer: for each pixel (centre at +0.5) the nearest triangle, or -1.
    Candidates are each triangle's bounding-box pixels, in chunks; the depth
    test is a scatter-min on (depth << 16 | triangle)."""
    tx, ty, tz = x[faces], y[faces], z[faces]
    x0 = np.ceil(tx.min(1) - 0.5).clip(0, w - 1).astype(np.int64)
    x1 = np.floor(tx.max(1) - 0.5).clip(-1, w - 1).astype(np.int64)
    y0 = np.ceil(ty.min(1) - 0.5).clip(0, h - 1).astype(np.int64)
    y1 = np.floor(ty.max(1) - 0.5).clip(-1, h - 1).astype(np.int64)
    e1x, e1y = tx[:, 1] - tx[:, 0], ty[:, 1] - ty[:, 0]
    e2x, e2y = tx[:, 2] - tx[:, 0], ty[:, 2] - ty[:, 0]
    area = e1x * e2y - e1y * e2x
    ok = (x1 >= x0) & (y1 >= y0) & (np.abs(area) > 1e-12)
    ids = np.nonzero(ok)[0]
    bw = x1[ids] - x0[ids] + 1
    n = bw * (y1[ids] - y0[ids] + 1)
    cum = np.cumsum(n)
    cuts = np.searchsorted(cum, np.arange(budget, cum[-1] + budget, budget), side="right")
    cuts = np.unique(np.concatenate([[0], cuts.clip(1, len(ids)), [len(ids)]]))
    zbuf = torch.full((w * h,), KEY_FILL, dtype=torch.int64)
    for s, e in zip(cuts[:-1], cuts[1:]):
        cn = n[s:e]
        rep = np.repeat(np.arange(e - s), cn)
        off = np.arange(cn.sum()) - np.repeat(np.cumsum(cn) - cn, cn)
        t = ids[s:e][rep]
        cw = bw[s:e][rep]
        px = x0[t] + off % cw
        py = y0[t] + off // cw
        dx = px + 0.5 - tx[t, 0]
        dy = py + 0.5 - ty[t, 0]
        l1 = (dx * e2y[t] - dy * e2x[t]) / area[t]
        l2 = (e1x[t] * dy - e1y[t] * dx) / area[t]
        l0 = 1 - l1 - l2
        m = (l0 >= -eps) & (l1 >= -eps) & (l2 >= -eps)
        depth = 1 / (l0[m] / tz[t[m], 0] + l1[m] / tz[t[m], 1] + l2[m] / tz[t[m], 2])
        key = (np.rint(depth * 1e5).astype(np.int64) << 16) | t[m]
        zbuf.scatter_reduce_(0, torch.from_numpy(py[m] * w + px[m]), torch.from_numpy(key), reduce="amin")
    zb = zbuf.numpy()
    tri = np.where(zb == KEY_FILL, -1, zb & 0xFFFF)
    return tri, (tx, ty, tz, e1x, e1y, e2x, e2y, area)


def vertex_normals(verts, faces):
    n = np.zeros_like(verts)
    tri = verts[faces]
    fn = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
    for c in range(3):
        np.add.at(n, faces[:, c], fn)
    return n / np.linalg.norm(n, axis=1, keepdims=True).clip(1e-12)


def background(cam, look, w, h, scale, verts):
    """Wall and floor, ray cast through each pixel: the floor y = 0 in front of
    a vertical wall facing the camera, wall_distance_m behind the body's axis,
    with a soft contact shadow round the soles (the body's vertices within
    2 cm of the floor). Linear RGB."""
    fp = cam["f_px"] * scale
    jj, ii = np.meshgrid((np.arange(w, dtype=np.float32) + 0.5 - w / 2) / fp,
                         (np.arange(h, dtype=np.float32) + 0.5 - h / 2) / fp)
    R = cam["R"].astype(np.float32)
    d = jj[..., None] * R[0] + ii[..., None] * R[1] + R[2]  # camera rays in the world
    c = cam["position"].astype(np.float32)
    hn = cam["wall_normal"].astype(np.float32)
    t_wall = (-look["wall_distance_m"] - c @ hn) / np.minimum(d @ hn, -1e-6)
    with np.errstate(divide="ignore", invalid="ignore"):
        t_floor = np.where(d[..., 1] < -1e-6, -c[1] / d[..., 1], np.inf)
    floor = t_floor < t_wall
    t = np.where(floor, t_floor, t_wall)
    p = c + d * t[..., None]
    wall_lin = to_linear(look["wall_srgb"]).astype(np.float32)
    floor_lin = to_linear(look["floor_srgb"]).astype(np.float32)
    # the corner where wall meets floor is a little darker on both
    gap = np.where(floor, p @ hn + look["wall_distance_m"], p[..., 1])  # to the corner
    corner = 1 - 0.18 * np.exp(-np.abs(gap) / 0.25)
    grad = 1 + look["wall_gradient"] * (p[..., 1] - 1.2)
    falloff = 1 / (1 + 0.04 * np.maximum(t - 2.5, 0))  # the farther floor a touch darker
    shadow = np.ones(floor.shape, np.float32)
    soles = verts[verts[:, 1] < 0.02][:, [0, 2]]
    lo, hi = soles.min(0) - 0.12, soles.max(0) + 0.12
    near = floor & (p[..., 0] > lo[0]) & (p[..., 0] < hi[0]) & (p[..., 2] > lo[1]) & (p[..., 2] < hi[1])
    if near.any():
        from scipy.spatial import cKDTree
        d, _ = cKDTree(soles).query(p[near][:, [0, 2]].astype(np.float64))
        shadow[near] = 1 - 0.45 * np.exp(-(d / 0.035) ** 2) - 0.12 * np.exp(-(d / 0.10) ** 2)
    img = np.where(floor[..., None], floor_lin * (0.82 * falloff * corner * shadow)[..., None],
                   wall_lin * (0.78 * grad * corner)[..., None])
    return img.astype(np.float32)


def shade(cam, verts, normals, colours, tri, geom, w, h, scale, light):
    """Per-pixel Lambert for the covered pixels, perspective-correct."""
    tx, ty, tz, e1x, e1y, e2x, e2y, area = geom
    pix = np.nonzero(tri.reshape(-1) >= 0)[0]
    t = tri.reshape(-1)[pix]
    px = (pix % w) + 0.5
    py = (pix // w) + 0.5
    dx, dy = px - tx[t, 0], py - ty[t, 0]
    l1 = (dx * e2y[t] - dy * e2x[t]) / area[t]
    l2 = (e1x[t] * dy - e1y[t] * dx) / area[t]
    lam = np.stack([1 - l1 - l2, l1, l2], 1).clip(0, 1) / tz[t]
    lam /= lam.sum(1, keepdims=True)
    tri_v = FACES[t]
    interp = lambda a: np.einsum("nk,nkc->nc", lam, a[tri_v])  # noqa: E731
    p = interp(verts)
    n = interp(normals)
    n /= np.linalg.norm(n, axis=1, keepdims=True).clip(1e-9)
    skin, cloth, cover = colours
    c = interp(cover[:, None])[:, 0]
    c = np.clip((c - 0.42) / 0.16, 0, 1)
    c = c * c * (3 - 2 * c)  # the hem: sharp, a pixel or two wide at 2x
    a = interp(skin) * (1 - c[:, None]) + interp(cloth) * c[:, None]
    lk = light["key_position"] - p
    lk /= np.linalg.norm(lk, axis=1, keepdims=True)
    key = np.maximum((n * lk).sum(1), 0)
    wrap = 0.35
    fill = np.maximum(((n @ light["fill_direction"]) + wrap) / (1 + wrap), 0)
    amb = 0.75 + 0.25 * n[:, 1]
    e = light["key"] * key + light["fill"] * fill + light["ambient"] * amb
    return pix, a * e[:, None]


FACES = None


def render(cam, verts, normals, colours, look, rng):
    """One photo: linear render at SS x, box-downscaled, sRGB, noise; uint8."""
    w2, h2 = W * SS, H * SS
    uv, z = project(cam, verts, SS)
    tri, geom = rasterize(uv[:, 0], uv[:, 1], z, FACES, w2, h2)
    img = background(cam, look, w2, h2, SS, verts).reshape(-1, 3)
    side = 1 if rng.uniform() < 0.5 else -1
    light = {"key_position": cam["position"] + 0.35 * cam["up"] + side * 0.3 * cam["right"],
             "fill_direction": unit(-side * 0.7 * cam["right"] + 0.9 * np.array([0, 1.0, 0]) - 0.4 * cam["forward"]),
             "key": 0.72, "fill": 0.26, "ambient": 0.16}
    pix, col = shade(cam, verts, normals, colours, tri, geom, w2, h2, SS, light)
    img[pix] = col
    img = img.reshape(H, SS, W, SS, 3).mean((1, 3))
    out = to_srgb(img) * 255 + rng.normal(0, 2.0, img.shape)
    covered = (tri.reshape(H, SS, W, SS) >= 0).any((1, 3))
    return np.clip(np.rint(out), 0, 255).astype(np.uint8), covered, light


def save_jpeg(path, arr, f35):
    im = Image.fromarray(arr, "RGB")
    exif = Image.Exif()
    exif[0x010F] = "gesto"  # Make
    exif[0x0110] = "synthetic"  # Model
    exif[0x0112] = 1  # Orientation: as stored
    exif.get_ifd(0x8769)[0xA405] = int(f35)  # FocalLengthIn35mmFilm
    im.save(path, "JPEG", quality=90, exif=exif)


def contact_sheet(out_dir, entries):
    tw, th, lab = W // 6, H // 6, 22
    cols = 6
    rows = (len(entries) + cols - 1) // cols
    sheet = Image.new("RGB", (cols * tw, rows * (th + lab)), (24, 24, 24))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.load_default(size=16)
    except Exception:  # no FreeType
        font = ImageFont.load_default()
    for i, (path, text) in enumerate(entries):
        r, c = divmod(i, cols)
        im = Image.open(path)
        im.thumbnail((tw, th), Image.LANCZOS)
        sheet.paste(im, (c * tw, r * (th + lab) + lab))
        draw.text((c * tw + 4, r * (th + lab) + 2), text, fill=(235, 235, 235), font=font)
    path = os.path.join(out_dir, "contact.jpg")
    sheet.save(path, "JPEG", quality=90)
    return path


# ---------------------------------------------------------------- main

def main():
    global FACES
    out_dir = sys.argv[1]
    only = None
    if "--only" in sys.argv:
        only = set(sys.argv[sys.argv.index("--only") + 1].split(","))
    os.makedirs(out_dir, exist_ok=True)
    torch.set_num_threads(6)
    t0 = time.time()
    body = Body()
    FACES = body.faces
    print(f"Anny loaded in {time.time() - t0:.0f} s: {body.model.template_vertices.shape[0]} vertices, "
          f"{len(FACES)} triangles")
    print("abduction axes ('local-ref' deltas, Anny's frame):")
    axes = find_abduction_axes(body)
    master = np.random.default_rng(SEED)
    # Stratified within each sex (still uniform, one draw in each sixth):
    # skin tones light to dark and heights short to tall; and the side views,
    # three on the left and three on the right. Twelve plain draws left five
    # of the six men under 1.65 m and eleven side views on the left.
    def strata():
        return (master.permutation(6) + master.uniform(0, 1, 6)) / 6
    tones = np.concatenate([strata(), strata()])
    sides = [str(x) for lo in (0, 6) for x in master.permutation(["left"] * 3 + ["right"] * 3)]
    heights = np.concatenate([strata(), strata()])
    Cr = C[:3, :3]
    sheet, view_times = [], []
    skipped_all = set()
    for k in range(12):
        rng = np.random.default_rng([SEED, k])
        subj = draw_subject(body, k, rng, float(tones[k]), sides[k], float(heights[k]))
        skipped_all |= set(subj["skipped"])
        if only and subj["id"] not in only:
            continue
        ident, posed, rest_angles, got, deltas = pose_subject(body, subj, axes)
        rest_y = ident["rest"] @ Cr.T
        posed_y = posed["posed"] @ Cr.T
        kp_y = posed["keypoints"] @ Cr.T
        floor = posed_y[:, 1].min()
        posed_y[:, 1] -= floor
        kp_y[:, 1] -= floor
        height = float(np.ptp(rest_y[:, 1]))
        tri = rest_y[FACES]
        volume = float(np.einsum("ij,ij->i", tri[:, 0], np.cross(tri[:, 1], tri[:, 2])).sum() / 6)
        colours = albedo(body, subj, ident)
        edges = colours[3]
        normals = vertex_normals(posed_y, FACES)
        sid = subj["id"]
        rest_y.astype("<f4").tofile(os.path.join(out_dir, f"{sid}-rest.bin"))
        posed_y.astype("<f4").tofile(os.path.join(out_dir, f"{sid}-posed.bin"))
        views = {}
        for view in VIEWS:
            for tries in range(200):
                cam = make_camera(rng, view, subj["side_view"])
                if fits(cam, posed_y):
                    break
            else:
                raise RuntimeError(f"{sid} {view}: no camera framing the body")
            t1 = time.time()
            img, covered, light = render(cam, posed_y, normals, colours[:3], subj["look"], rng)
            name = f"{sid}-{view}.jpg"
            save_jpeg(os.path.join(out_dir, name), img, cam["f35_mm"])
            dt = time.time() - t1
            view_times.append(dt)
            kp_px, kp_z = project(cam, kp_y)
            uv, _ = project(cam, posed_y)
            views[view] = {
                "image": name,
                "camera": {
                    "position": cam["position"], "target": cam["target"], "up": cam["up"],
                    "right": cam["right"], "forward": cam["forward"], "roll_deg": cam["roll_deg"],
                    "yaw_deg": cam["yaw_deg"], "nominal_yaw_deg": cam["nominal_yaw_deg"],
                    "f35_mm": cam["f35_mm"], "f_px": cam["f_px"], "image_size": [W, H],
                    "principal_point_px": [W / 2, H / 2], "distance_m": cam["distance_m"],
                    "height_m": cam["height_m"], "aim_height_m": cam["aim_height_m"],
                    "aim_sideways_m": cam["aim_sideways_m"],
                    "world_to_camera": np.concatenate([cam["R"], cam["t"][:, None]], 1),
                    "redraws": tries,
                },
                "keypoints_note": "Anny's COCO regressor on the posed mesh, projected; occluded ones too",
                "keypoints_px": {lab: kp_px[i] for i, lab in enumerate(body.kp.labels)},
                "keypoints_depth_m": {lab: kp_z[i] for i, lab in enumerate(body.kp.labels)},
                "body_bbox_px": [uv[:, 0].min(), uv[:, 1].min(), uv[:, 0].max(), uv[:, 1].max()],
                "body_pixels": int(covered.sum()),
                "light": {"key_position": light["key_position"], "fill_direction": light["fill_direction"],
                          "key": light["key"], "fill": light["fill"], "ambient": light["ambient"]},
            }
            label = {"front": "front", "back": "back", "side": f"side ({subj['side_view'][0].upper()})"}[view]
            sheet.append((os.path.join(out_dir, name), f"{sid} {subj['preset'][0].upper()} {label}"))
            print(f"  {name}: {dt:.1f} s, f35 {cam['f35_mm']:.0f}, d {cam['distance_m']:.2f} m, "
                  f"yaw {cam['yaw_deg']:+.1f}, camera redraws {tries}")
        look = subj["look"]
        truth = {
            "subject": sid, "preset": subj["preset"],
            "generator": {"script": "tools/assets/photo_fixtures.py", "seed": [SEED, k],
                          "anny": anny_env.ANNY_VERSION, "synthetic": True},
            "frame": {"cameras": "glTF: Y up, metres; the posed body's lowest vertex at y = 0 (the floor), "
                                 "its root joint on the axis x = z = 0",
                      "facing": "+Z", "left": "+X",
                      "camera_axes": "world_to_camera [R|t] maps the world to x right, y down, z forward (OpenCV)",
                      "pixels": "u right, v down, (0, 0) the image's top-left corner; pixel (i, j) covers "
                                "[j, j+1) x [i, i+1); principal point the image centre; no distortion",
                      "rest_bin": "glTF frame, Anny's own origin (not floor-shifted)",
                      "posed_bin": "glTF frame, the cameras' frame"},
            "phenotype": subj["phenotype"],
            "height_parameter_solve": {"target_m": subj["target_height"],
                                       "rest_height_at_0_and_1_m": subj["height_at_0_1"],
                                       "redraws": subj["height_redraws"]},
            "local_changes": subj["lc"],
            "fit_local_changes": subj["fit"],
            "unmodelled_local_changes": subj["extra"],
            "skipped_labels": subj["skipped"],
            "height_m": height,
            "posed_height_m": float(posed_y[:, 1].max()),
            "volume_m3": volume,
            "mass_kg": volume * DENSITY,
            "pose": {
                "convention": "degrees from the anatomical position (arm hanging, thigh vertical, elbow straight); "
                              "abduction is the shoulder->elbow or hip->knee segment's angle out from straight "
                              "down in the frontal plane, elbow flexion the angle between upper arm and forearm; "
                              "every other bone at rest (identity delta)",
                "drawn": subj["pose_target"],
                "measured": got,
                "rest": rest_angles,
                "deltas": {b: {"axis_anny": d["axis"], "angle_deg": d["angle_deg"]} for b, d in deltas.items()},
                "deltas_note": "Anny pose_parameters, default 'local-ref' parameterisation: a rotation about "
                               "the axis (Anny's frame, Z up) at the bone's head",
            },
            "side_view": subj["side_view"],
            "skin_tone_srgb": look["skin_srgb"],
            "skin_tone_t": look["skin_tone_t"],
            "clothes": {"shorts_srgb": look["shorts_srgb"], "top_srgb": look["top_srgb"],
                        "rest_edges_anny": edges},
            "scene": {"wall_srgb": look["wall_srgb"], "floor_srgb": look["floor_srgb"],
                      "wall_distance_behind_axis_m": look["wall_distance_m"],
                      "wall_gradient_per_m": look["wall_gradient"], "image_noise_sigma": 2.0,
                      "supersampling": SS},
            "keypoints_3d": {lab: kp_y[i] for i, lab in enumerate(body.kp.labels)},
            "views": views,
        }
        with open(os.path.join(out_dir, f"{sid}.json"), "w") as f:
            json.dump(rnd(truth), f, indent=1)
        print(f"{sid} {subj['preset']}: height {height:.3f} m (target {subj['target_height']:.3f}), "
              f"mass {volume * DENSITY:.1f} kg, side {subj['side_view']}, tone {look['skin_tone_t']:.2f}")
    if skipped_all:
        print("skipped labels (not in this Anny):", ", ".join(sorted(skipped_all)))
    if sheet and not only:
        print(contact_sheet(out_dir, sheet))
    if view_times:
        print(f"{len(view_times)} views, {np.mean(view_times):.1f} s a view (render and save); "
              f"total {time.time() - t0:.0f} s")


if __name__ == "__main__":
    main()
