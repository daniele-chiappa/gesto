# Gesto

A 3D editor for describing exercises. You write key poses on a parametric
human body, and Gesto generates the movement in between. Muscles are
coloured by how hard they work, and gym equipment hangs, pulls and holds as
it should. Agents can write and check exercises too, through
[gosidian](https://github.com/daniele-chiappa/gosidian)'s MCP tools.

![The viewer: a row on suspension straps, the muscles at work and the editor of its phases](docs/gesto.png)

The name is Italian for *gesture*. Gesto is not a gesture-recognition
library: the npm and PyPI packages called `gesto` are other projects.

- **Text first.** An exercise is a ` ```gesto ` block of YAML in a Markdown
  note. It names poses by joint angles, then the phases, the tempo, the
  repetitions, the contacts and the equipment. The editor edits that text,
  and so can an agent.
- **One engine everywhere.** It is Rust on [wgpu](https://wgpu.rs/). In the
  browser it runs as wasm, on WebGPU or with WebGL2 as the fallback. On a
  server, the `gesto` command validates and renders with no GPU (Mesa's
  lavapipe).
- **A body that works.** Two adult presets, a man and a woman, from
  [Anny](https://github.com/naver/anny) and MakeHuman. Anatomical joints
  have their limits, and IK holds the contacts. The joints' loads come from
  segment masses against the contacts' pushes, and give each muscle's
  effort. The colour scale reads in every colour vision.
- **Anyone's build.** Height, weight and muscle reshape a preset into one
  person's body. So can 18 local proportions, which the photo wizard fits
  from three photos in the browser.
- **A library.** [`library/`](library/) holds 49 exercises (CC0): bodyweight
  and mat work, bands, suspension straps, a pull-up bar, dumbbells and a
  kettlebell. All of them validate with no warning.

**Status: 0.1.0, the first public release.** The exercise format's keys
are English. The viewer's interface, the library and the catalogue's guide
are in Italian for now.

## Quick start

The image `ghcr.io/daniele-chiappa/gesto` holds the `gesto` command,
lavapipe and the viewer's web package.

```sh
IMG=ghcr.io/daniele-chiappa/gesto:0.1.0
docker run --rm $IMG catalog                    # how to write an exercise, and every name it can use
docker run --rm $IMG exercises                  # the library
docker run --rm -i $IMG validate - < examples/squat.md
docker run --rm -i -v "$PWD:/out" $IMG render - --out /out/squat.png --views front,side < examples/squat.md
```

`validate` reports errors with their place (`poses.bottom.hip_l.flexion`),
then what the body does: the pelvis, contacts and balance of each pose, the
timing of the phases, and the muscles at work. `render` draws a sheet, with
a column for each moment and a row for each view, in about a second on four
CPUs. `--body female` and `--build height=1.70,weight=60,muscle=0.4` change
the body.

## An exercise

```gesto
preset: male
poses:
  top: {}
  bottom: {hip: 100, knee: 110, ankle: 28, trunk: 22, shoulder: 110, forearm: 85}
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {hold: bottom}
  - {from: bottom, to: top, kind: concentric}
  - {hold: top}
tempo: 3-1-1-0
reps: 10
contacts: {foot_l: floor, foot_r: floor}
```

A joint written once (`hip`) means both sides. `hip_l` and `hip_r` set one
side, and `{flexion: 5, abduction: 50}` sets more than one degree of
freedom. Equipment has parameters, not meshes: a dumbbell has a mass, a
band has its anchor and the force it pulls with, the straps have an anchor
and a length.
`gesto catalog` prints the whole format. [`examples/`](examples/) has more,
including [one with suspension straps](examples/rematore-trx.md).

## In gosidian

The `gesto` plugin of
[gosidian-plugins](https://github.com/daniele-chiappa/gosidian-plugins)
builds on this image. gosidian's agents get the tools `gesto_catalog`,
`gesto_validate`, `gesto_render`, `gesto_preview` (the note's picture) and
`gesto_exercise` (the library). People get the viewer as the app of the
notes `type: gesto`: it plays the block, edits it, and saves it back into
the note.

## The viewer

`dist/web` (built below, or `/usr/share/gesto/web` in the image) is a
static site. Serve it, and open `/app/`:

```sh
python3 -I tools/serve.py dist/web 8121    # then http://localhost:8121/app/
```

The viewer has five tabs:

- «Posa»: the IK handles on the hands, feet, pelvis and head.
- «Movimento»: the timeline with its phases.
- «Libreria»: the library.
- «Corpo»: the body and its build.
- «Testo»: the block itself.

WebGPU needs a secure context (https or localhost); elsewhere the WebGL2
package loads. `app/about` lists every source and licence.

**The photo wizard** («Corpo» → «Dalle foto…») takes a front photo and a
side photo, optionally a back one, and the person's height. MediaPipe finds
the person in each photo, in the browser. Gesto then fits the build and the
proportions to the outlines and landmarks, and projects the photos onto the
body as its skin. The photos never leave the page. The skin stays in the
browser's IndexedDB. Only the numbers can be written into a note. On
synthetic subjects the girths come within 1–3 cm on average. The weight
comes within about 2 kg, or 1 kg when it is given.

## Building

Everything runs in Docker; nothing is installed on the host. The toolchain
is the `toolchain` stage of [`docker/Dockerfile`](docker/Dockerfile). The
tools build it the first time, then run in it with two volumes for the
crates and the build caches.

```sh
tools/web-build.sh fetch    # the crates of Cargo.lock (network)
tools/web-build.sh check    # rustfmt, clippy and the tests, no network
tools/vendor-fetch.sh       # MediaPipe and its pose model, pinned by hash (network)
tools/image-build.sh        # the command, both wasm packages, the licences, dist/web, the image gesto:<version>
python3 -I tools/crate-age.py   # every crate at least 14 days old
```

The CI builds the same image with no tools at all:

```sh
docker build -f docker/Dockerfile --build-arg BUILD=source -t gesto .
```

The assets (`assets/`) are generated from sources kept outside the
repository: the Anny checkout and BodyParts3D. [`tools/assets/`](tools/assets/)
holds the pipeline: Python in its own image, with no network.

## Layout

| Path | What |
|---|---|
| `crates/gesto-core` | The engine, with no GPU. Body model from glTF, anatomical joints, the exercise format, motion (phases, tempo, contacts, IK, collisions, checks). Also joint loads and muscle work (`load`), equipment, the catalogue, the pose and exercise libraries, bodies of any build (`shape`), girths (`measure`), and the photo fit and skin (`photo`). For the editor: changes written back into the block's text (`edit`) and the handles' IK (`handles`, `editor`). |
| `crates/gesto-render` | The wgpu renderer. Skinning in the vertex shader, the muscle map in the fragment shader, the floor, the equipment's meshes made each frame. Palettes tested against Machado 2009's colour vision simulation. |
| `crates/gesto-web` | wasm bindings for the viewer and for the photo wizard. |
| `crates/gesto-cli` | The `gesto` command: `catalog`, `exercises`, `validate`, `render`. |
| `web/` | The viewer and pose editor (`viewer/`), and the loader that picks the WebGPU or the full package. |
| `library/`, `examples/` | Exercises, CC0. |
| `assets/` | The bodies (CC0) and the muscle map (CC BY 4.0), each with its licence. |
| `docker/Dockerfile` | The toolchain, the checks, and the image built from the sources or from the tools' outputs. |
| `tools/` | Builds in Docker (`build/` runs inside the toolchain), the MediaPipe download, the licences page, the two-week check on `Cargo.lock`, and the asset pipeline (`assets/`). |

## Licences

Code: MIT ([LICENSE](LICENSE)). Bodies: CC0 1.0, from MakeHuman data via
Anny. Muscle map: CC BY 4.0, derived from BodyParts3D, © The Database
Center for Life Science. Library and examples: CC0 1.0. MediaPipe (in the
image only): Apache-2.0. [NOTICE.md](NOTICE.md) lists every source, along
with the literature the loads and the colours come from.
SMPL-family models, and the datasets built on them, are never used.
