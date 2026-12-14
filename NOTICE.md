# Notices

Gesto's code is under the MIT licence ([LICENSE](LICENSE)). The rest of
this repository, and of the image built from it, comes under the terms
below. Each asset folder keeps its own licence file.

## In this repository

| What | Where | Licence | Source |
|---|---|---|---|
| The two bodies, their rig and their grids of builds | [`assets/anny/`](assets/anny/LICENSE.md) | CC0 1.0 | [MakeHuman](https://static.makehumancommunity.org/) data adapted from [MPFB2](https://github.com/makehumancommunity/mpfb2/) (CC0 1.0), exported with [Anny](https://github.com/naver/anny) at commit `8f35dc2`, MakeHuman topology only. Anny's code (© 2025 NAVER Corp., Apache-2.0) generated the files and is not part of them. |
| The muscle map and its catalogue | [`assets/muscles/`](assets/muscles/ATTRIBUTION.md) | CC BY 4.0 | Derived from **BodyParts3D**, © The Database Center for Life Science, licensed under [CC Attribution 4.0 International](https://creativecommons.org/licenses/by/4.0/) (BodyParts3D 4.0). The muscles are carried onto the Anny/MakeHuman body, projected onto its UV map as regions, grouped and renamed. |
| The exercise library | [`library/`](library/README.md) | CC0 1.0 | Written for Gesto. |
| The examples | `examples/` | CC0 1.0 | Written for Gesto. |

## In the image only

- **MediaPipe Tasks Vision** 1.2.3 (Google, npm `@mediapipe/tasks-vision`)
  and its **Pose Landmarker** model (BlazePose GHUM, heavy, float16/1),
  under the Apache License 2.0, unchanged. `tools/vendor-fetch.sh`
  downloads them pinned by hash; the viewer serves them under
  `vendor/mediapipe`, and their licence is under `/licenses/gesto/vendor`.
  They run in the browser: photos never leave the page.
- **The Rust crates** the command and the wasm are built from, each under
  its own licence: the viewer's about page (`app/about`) lists them, and
  their texts are under `/licenses/gesto/crates`.
- **Alpine's packages** (Mesa's lavapipe among them): their list is
  `/licenses/PROGRAMS`.

## Data and methods from the literature

- Segment masses and centres of mass: P. de Leva, *Adjustments to
  Zatsiorsky-Seluyanov's segment inertia parameters*, J Biomech 29 (1996)
  1223–1230, [doi:10.1016/0021-9290(95)00178-6](https://doi.org/10.1016/0021-9290(95)00178-6).
- Joint strengths (Nm per kg): D. E. Anderson et al., J Biomech 40 (2007)
  3105–3113; T. Harbo et al., Eur J Appl Physiol 112 (2012) 267–275;
  T. McNeill et al., Spine 5 (1980) 529–538; B. A. M. Goncalves et al.,
  PeerJ 9 (2021) e11521; A. Moraux et al., BMC Musculoskelet Disord 14
  (2013) 104; K. R. S. Holzbaur et al., J Biomech 40 (2007) 2442–2449;
  F. Mayer et al., Int J Sports Med 15 (1994) S19–S25, as collected by
  T. D. Kritzer et al., PeerJ 12 (2024) e16968; R. Lo Martire et al.,
  Sports Med Open 3 (2017) 16. The DOIs are on the viewer's about page.
- The colour scale is checked with the colour vision deficiency simulation
  of G. M. Machado, M. M. Oliveira, L. A. F. Fernandes, IEEE TVCG 15 (2009)
  1291–1298, [doi:10.1109/TVCG.2009.113](https://doi.org/10.1109/TVCG.2009.113).
- Muscle names for links to other databases: [wger](https://wger.de/)'s
  identifiers and [free-exercise-db](https://github.com/yuhonas/free-exercise-db)'s
  names (Unlicense); none of their text or images.
- The photo wizard's landmarks: V. Bazarevsky et al., *BlazePose:
  On-device Real-time Body Pose tracking*, CVPR Workshop 2020,
  [arXiv:2006.10204](https://arxiv.org/abs/2006.10204).

## Never used

SMPL-family models and anything built on them (AMASS, Motion-X…), Mixamo,
free-exercise-db's images, datasets of real people's bodies or photos. The
photo wizard is tested on synthetic subjects, Anny bodies rendered by
`tools/assets/photo_fixtures.py`.
