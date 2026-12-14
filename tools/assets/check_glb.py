"""Load each .glb given and print what a generic loader sees (trimesh)."""
import sys

import numpy as np
import trimesh

for path in sys.argv[1:]:
    scene = trimesh.load(path, force="scene")
    for name, geom in scene.geometry.items():
        uv = getattr(geom.visual, "uv", None)
        print(f"{path}: {name} {len(geom.vertices)} v, {len(geom.faces)} f, "
              f"watertight={geom.is_watertight}, uv={None if uv is None else (np.round(uv.min(0), 3).tolist(), np.round(uv.max(0), 3).tolist())}, "
              f"extent={np.round(scene.extents, 3).tolist()}")
