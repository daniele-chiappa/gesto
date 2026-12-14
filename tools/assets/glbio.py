"""Read the skinned .glb that export_anny.py writes: mesh arrays and bone positions."""
import json
import struct

import numpy as np

COMPONENT = {5126: np.float32, 5125: np.uint32, 5123: np.uint16, 5121: np.uint8}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def read_glb(path):
    data = open(path, "rb").read()
    magic, _, _ = struct.unpack_from("<III", data, 0)
    assert magic == 0x46546C67, "not a glb"
    jlen, _ = struct.unpack_from("<II", data, 12)
    doc = json.loads(data[20 : 20 + jlen])
    blen, _ = struct.unpack_from("<II", data, 20 + jlen)
    blob = data[28 + jlen : 28 + jlen + blen]

    def acc(i):
        a = doc["accessors"][i]
        v = doc["bufferViews"][a["bufferView"]]
        dt = COMPONENT[a["componentType"]]
        n = a["count"] * WIDTH[a["type"]]
        arr = np.frombuffer(blob, dt, n, v.get("byteOffset", 0) + a.get("byteOffset", 0))
        if a.get("normalized"):
            arr = arr / np.iinfo(dt).max
        return arr.reshape(a["count"], -1) if WIDTH[a["type"]] > 1 else arr

    def sets(name):
        # JOINTS_0, JOINTS_1, ... side by side: strongest influence first
        found = [attr[f"{name}_{k}"] for k in range(8) if f"{name}_{k}" in attr]
        return np.concatenate([acc(i) for i in found], axis=1)

    prim = doc["meshes"][0]["primitives"][0]
    attr = prim["attributes"]
    skin = doc["skins"][0]
    ibm = acc(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)  # column-major
    world = np.linalg.inv(ibm.astype(np.float64))
    bones = [{"name": doc["nodes"][j]["name"], "head": world[k][:3, 3]} for k, j in enumerate(skin["joints"])]
    return {
        "position": acc(attr["POSITION"]).astype(np.float64),
        "normal": acc(attr["NORMAL"]).astype(np.float64),
        "uv": acc(attr["TEXCOORD_0"]).astype(np.float64),
        "indices": acc(prim["indices"]).reshape(-1, 3).astype(np.int64),
        "joints": sets("JOINTS").astype(np.int64),
        "weights": sets("WEIGHTS").astype(np.float64),
        "bones": bones,
    }
