"""Spike S4 (time-boxed): recover Anny's shape from two silhouettes and joints.

    python -I /t/fit_spike.py <out dir> [subjects] [seed]

Synthetic subjects only (never photos of people): a body with known phenotype
in A-pose, seen from the front and the side as a binary silhouette, plus 2D
joints with noise like a pose detector's (sigma 1.5 cm). The fit starts from
the average body and optimises the six phenotype values, each view's offset,
and its scale unless the height is declared (which then fixes the scale), against the silhouettes (vertices kept inside, outline
covered) and the joints, in two cases: with the height declared (as the
wizard will ask) and without. Reports parameter, height and surface errors.
Orthographic views: real photos add perspective, lens and clothing.
"""
import json
import os
import sys
import time

sys.path.insert(0, "/t")

import anny_env  # noqa: E402,F401  (before anny)
import numpy as np  # noqa: E402
import torch  # noqa: E402
from PIL import Image, ImageDraw  # noqa: E402
from scipy import ndimage  # noqa: E402

import anny  # noqa: E402

LABELS = ["gender", "age", "muscle", "weight", "height", "proportions"]
JOINTS = ["upperarm01.L", "upperarm01.R", "lowerarm01.L", "lowerarm01.R", "wrist.L", "wrist.R",
          "upperleg01.L", "upperleg01.R", "lowerleg01.L", "lowerleg01.R", "foot.L", "foot.R", "neck01", "head"]
W, H, PPM = 320, 480, 240.0  # image size, pixels per metre of the synthetic camera
# Anny: Z up, X lateral, Y front-back. Front view sees (x, z), side view (y, z).
VIEWS = {"front": (0, 2), "side": (1, 2)}


def forward(model, pheno):
    pose = torch.eye(4)[None, None].repeat(1, model.bone_count, 1, 1)
    out = model(pose_parameters=pose, phenotype_kwargs={k: pheno[i:i + 1] for i, k in enumerate(LABELS)})
    verts = out["vertices"][0]
    heads = out["bone_poses"][0][:, :3, 3]
    return verts, heads


def project(points, view, scale, offset):
    a, b = VIEWS[view]
    u = points[:, a] * scale + offset[0]
    v = -points[:, b] * scale + offset[1]  # image rows grow downwards
    return torch.stack([u, v], 1)


def silhouette(verts, faces, view):
    px = project(verts, view, PPM, torch.tensor([W / 2, H / 2])).numpy()
    img = Image.new("L", (W, H), 0)
    d = ImageDraw.Draw(img)
    for f in faces:
        d.polygon([tuple(px[i]) for i in f], fill=255)
    return np.array(img) > 0


def height_of(verts):
    return verts[:, 2].max() - verts[:, 2].min()


def fit(model, faces, joint_idx, target, declared_height, steps=250):
    logits = torch.zeros(6, requires_grad=True)  # sigmoid(0) = 0.5: the average body
    with torch.no_grad():
        v0, _ = forward(model, torch.sigmoid(logits))
    params = {"logits": logits}
    for view, t in target.items():
        rows = np.nonzero(t["mask"].any(1))[0]
        if declared_height is None:
            s0 = (rows[-1] - rows[0]) / float(height_of(v0))
            params[view + "_scale"] = torch.tensor(float(s0), requires_grad=True)
        else:  # the declared height fixes the picture's scale
            params[view + "_scale"] = torch.tensor(float(rows[-1] - rows[0] + 1) / declared_height)
        cols = np.nonzero(t["mask"].any(0))[0]
        params[view + "_offset"] = torch.tensor([float(cols.mean()), float(rows.mean())], requires_grad=True)
    opt = torch.optim.Adam([
        {"params": [logits], "lr": 0.08},
        {"params": [p for k, p in params.items() if k.endswith("_scale") and p.requires_grad], "lr": 2.0},
        {"params": [p for k, p in params.items() if k.endswith("_offset")], "lr": 1.0},
    ])
    for step in range(steps):
        opt.zero_grad()
        pheno = torch.sigmoid(logits)
        verts, heads = forward(model, pheno)
        loss = 0.0
        for view, t in target.items():
            scale, offset = params[view + "_scale"], params[view + "_offset"]
            p = project(verts, view, scale, offset)
            # Vertices outside the silhouette: distance to it, sampled bilinearly.
            grid = torch.stack([p[:, 0] / (W - 1) * 2 - 1, p[:, 1] / (H - 1) * 2 - 1], 1)[None, None]
            outside = torch.nn.functional.grid_sample(t["dist_out"], grid, align_corners=True)[0, 0, 0]
            loss = loss + (outside ** 2).mean() * 0.05
            # Silhouette outline covered by the body's vertices.
            dmin = torch.cdist(t["outline"], p).min(1).values
            loss = loss + (dmin ** 2).mean() * 0.05
            # Joints.
            j = project(heads[joint_idx], view, scale, offset)
            loss = loss + ((j - t["joints"]) ** 2).sum(1).mean() * 0.02
        loss.backward()
        opt.step()
    with torch.no_grad():
        pheno = torch.sigmoid(logits)
        verts, _ = forward(model, pheno)
    return pheno, verts, float(loss.detach())


def main():
    out_dir = sys.argv[1]
    subjects = int(sys.argv[2]) if len(sys.argv) > 2 else 5
    rng = np.random.default_rng(int(sys.argv[3]) if len(sys.argv) > 3 else 11)
    os.makedirs(out_dir, exist_ok=True)
    torch.manual_seed(0)
    model = anny.Anny().to(dtype=torch.float32)
    faces = model.faces.numpy()
    joint_idx = [model.bone_labels.index(j) for j in JOINTS]
    results = []
    for s in range(subjects):
        truth = rng.uniform([0, 0.35, 0.15, 0.15, 0.1, 0.2], [1, 0.75, 0.85, 0.85, 0.9, 0.8]).astype(np.float32)
        with torch.no_grad():
            tv, th = forward(model, torch.tensor(truth))
        target = {}
        for view in VIEWS:
            mask = silhouette(tv, faces, view)
            dist_out = ndimage.distance_transform_edt(~mask).astype(np.float32)
            edge = mask & ~ndimage.binary_erosion(mask)
            ys, xs = np.nonzero(edge)
            pick = rng.choice(len(xs), size=min(1500, len(xs)), replace=False)
            joints = project(th[joint_idx], view, PPM, torch.tensor([W / 2, H / 2]))
            joints = joints + torch.tensor(rng.normal(0, 0.015 * PPM, joints.shape), dtype=torch.float32)
            target[view] = {"mask": mask, "dist_out": torch.tensor(dist_out)[None, None],
                            "outline": torch.tensor(np.stack([xs[pick], ys[pick]], 1), dtype=torch.float32),
                            "joints": joints}
            if s == 0:
                Image.fromarray((mask * 255).astype(np.uint8)).save(os.path.join(out_dir, f"subject0-{view}.png"))
        true_h = float(height_of(tv))
        row = {"subject": s, "truth": dict(zip(LABELS, np.round(truth, 3).tolist())), "height_cm": round(true_h * 100, 1)}
        for case, declared in (("declared_height", true_h), ("no_height", None)):
            t0 = time.time()
            pheno, fv, loss = fit(model, faces, joint_idx, target, declared)
            err = (fv - tv).norm(dim=1)
            row[case] = {
                "phenotype": dict(zip(LABELS, np.round(pheno.numpy(), 3).tolist())),
                "abs_param_error": dict(zip(LABELS, np.round(np.abs(pheno.numpy() - truth), 3).tolist())),
                "height_error_cm": round((float(height_of(fv)) - true_h) * 100, 2),
                "surface_error_mm_mean": round(float(err.mean()) * 1000, 1),
                "surface_error_mm_p95": round(float(err.quantile(0.95)) * 1000, 1),
                "seconds": round(time.time() - t0, 1),
            }
        results.append(row)
        print(json.dumps(row), flush=True)
    summary = {}
    for case in ("declared_height", "no_height"):
        summary[case] = {
            "height_error_cm_abs_mean": round(float(np.mean([abs(r[case]["height_error_cm"]) for r in results])), 2),
            "surface_error_mm_mean": round(float(np.mean([r[case]["surface_error_mm_mean"] for r in results])), 1),
            "surface_error_mm_p95_mean": round(float(np.mean([r[case]["surface_error_mm_p95"] for r in results])), 1),
            "param_error_mean": {k: round(float(np.mean([r[case]["abs_param_error"][k] for r in results])), 3) for k in LABELS},
        }
    json.dump({"results": results, "summary": summary}, open(os.path.join(out_dir, "s4.json"), "w"), indent=1)
    print(json.dumps(summary, indent=1))


if __name__ == "__main__":
    main()
