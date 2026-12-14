"""Print what an Anny model holds: mesh, UVs, rig, skinning, shape parameters.

Spike S1/S2 helper; runs in gesto-assets with Anny mounted at /anny.
"""
import json
import sys

sys.path.insert(0, "/t")

import anny_env  # noqa: E402,F401  (before anny)
import torch  # noqa: E402
import anny  # noqa: E402


def main():
    model = anny.Anny(local_changes="default").to(dtype=torch.float32)
    info = {
        "vertices": list(model.template_vertices.shape),
        "faces": list(model.faces.shape),
        "texture_coordinates": None
        if model.texture_coordinates is None
        else list(model.texture_coordinates.shape),
        "face_texture_coordinate_indices": None
        if model.face_texture_coordinate_indices is None
        else list(model.face_texture_coordinate_indices.shape),
        "bone_count": model.bone_count,
        "bones": [
            [label, int(parent)]
            for label, parent in zip(model.bone_labels, model.bone_parents)
        ],
        "vertex_bone_weights": list(model.vertex_bone_weights.shape),
        "vertex_bone_indices": list(model.vertex_bone_indices.shape),
        "phenotype_labels": list(model.phenotype_labels),
        "local_change_labels": len(model.local_change_labels),
        "blendshapes": list(model.blendshapes.shape),
        "template_bone_heads": list(model.template_bone_heads.shape),
        "bbox_min": model.template_vertices.min(0).values.tolist(),
        "bbox_max": model.template_vertices.max(0).values.tolist(),
    }
    json.dump(info, sys.stdout, indent=1)


if __name__ == "__main__":
    main()
