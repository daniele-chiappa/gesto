# Changelog

All notable changes to Gesto. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions
follow [Semantic Versioning](https://semver.org/). The image
`ghcr.io/daniele-chiappa/gesto` carries the same version.

## [0.1.0] — 2026-12-14

The first public release.

### The format

- An exercise is a ` ```gesto ` block of YAML in a Markdown note. It holds
  poses by joint angles, then phases (eccentric, concentric, holds), tempo,
  repetitions, contacts, equipment, and the muscles to show. It can also
  carry the body: `preset` (`male`, `female`) and `build` (height, weight,
  muscle, and 18 local proportions under `shape`).
- `gesto catalog` prints the whole format: the guide and every name it can
  use. That covers the joints with their degrees of freedom and limits, the
  muscles and their groups (Italian and English names), the contact sites,
  the equipment and the phase kinds.

### The engine

- **Bodies:** two adult presets from Anny/MakeHuman (CC0), skinned glTF.
  Any build reshapes them exactly, from a grid of 18 bodies for each
  preset.
- **Motion:** anatomical joints with their limits, interpolation between
  key poses, IK that holds contacts and grips, collisions with the floor and
  the equipment, and balance.
- **Loads and muscles:** segment masses (de Leva 1996) against the
  contacts' pushes give the joints' loads. Each muscle's effort is the share
  of its action's sourced maximum strength. Muscles are named as in wger and
  free-exercise-db for links.
- **Equipment, drawn from its parameters:** mat, pull-up bar, bench, chair,
  step box, dumbbells, kettlebell, elastic bands (the pull follows the
  stretch), and suspension straps (the hands stay on a sphere round the
  anchor).
- **Girths:** the circumferences a tape would give.
- **The photo fit:** a body's build, proportions and skin from photos.

### The command

- `gesto catalog`, `exercises [name]`, `validate`, `render`.
- `render` draws a sheet of views and moments on Mesa's lavapipe, with no
  GPU.
- The image `gesto` holds the command, lavapipe and the viewer's web
  package. The gosidian plugin builds on it.

### The viewer and editor

- WebGPU, with WebGL2 as the fallback: two wasm packages, and the loader
  picks one.
- **Editing:** IK handles on the hands, feet, pelvis and head; joints held
  to their limits; a timeline with phases, tempo and repetitions; contacts;
  undo and redo; a library of poses. Every change is written back into the
  block's text.
- **Showing the work:** muscles coloured by effort on a scale that reads in
  every colour vision, light and dark; a legend; skin or muscles.
- **The «Corpo» tab:** the preset and one person's build, for every
  exercise.
- **The photo wizard:** MediaPipe in the browser finds the person in a front
  photo, a side photo and an optional back photo. The fit gives the build,
  the proportions and the girths, and the photos give the skin. Photos never
  leave the page. The skin stays in the browser.
- **Inside gosidian:** the app of the notes `type: gesto`, through the
  bridge `block/1`; `view=inline` plays the block inside the note.

### The library

- 49 exercises (CC0) that validate with no warning: bodyweight and mat
  work, bands, suspension straps, a pull-up bar, dumbbells, a kettlebell.
