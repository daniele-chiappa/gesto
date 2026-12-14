# Offline asset tools for gesto: Anny (body, rig, UVs) and BodyParts3D (muscles) to
# the engine's files, and the photo-fit spike. CPU only. Built with the network;
# the scripts run with --network none, the upstream sources mounted read-only:
#   docker build -t gesto-assets:1 tools/assets
#   docker run --rm --network none -u 1400:1400 -v <anny>:/anny:ro -v <out>:/out \
#     -v "$PWD/tools/assets":/t:ro gesto-assets:1 python -I /t/<script>.py ...
# Every version is at least 14 days old when pinned (2026-12-11).
FROM python:3.13-slim-trixie

RUN pip install --no-cache-dir --index-url https://download.pytorch.org/whl/cpu "torch==2.15.0" \
 && pip install --no-cache-dir \
      "roma==1.8.0" "numpy==2.5.5" "pyyaml==6.0.4" "pillow==13.0.0" "safetensors==0.8.0" \
      "trimesh==5.2.2" "warp-lang==1.19.0" "scipy==1.18.1" \
 && pip check

# Anny is read from /anny/src (mounted): its version is unknown to pip, which it tolerates.
ENV PYTHONPATH=/anny/src HOME=/tmp WARP_CACHE_PATH=/tmp/warp
