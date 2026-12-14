"""Make the Anny checkout mounted at /anny importable under python -I.

python -I ignores PYTHONPATH, and Anny reads its own version from the package
metadata, which a source checkout lacks: a minimal dist-info in /tmp gives it
the pinned commit's version. Import this module before anny.
"""
import os
import sys

ANNY_SRC = "/anny/src"
ANNY_VERSION = "0.7.0.dev0+g8f35dc2"  # the commit pinned in gesto-build (2026-10-26)

_meta = "/tmp/anny-meta"
_info = os.path.join(_meta, f"anny-{ANNY_VERSION}.dist-info")
os.makedirs(_info, exist_ok=True)
with open(os.path.join(_info, "METADATA"), "w") as f:
    f.write(f"Metadata-Version: 2.1\nName: anny\nVersion: {ANNY_VERSION}\n")
for p in (ANNY_SRC, _meta):
    if p not in sys.path:
        sys.path.insert(0, p)
