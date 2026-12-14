---
type: gesto
title: Goblet squat alla sedia
tags: [esercizio, kettlebell, sedia, forza]
---

# Goblet squat alla sedia

Seduto sul bordo di una sedia stabile, piedi a terra alla larghezza delle spalle e un po' indietro rispetto alle ginocchia. Il kettlebell sta al petto, tenuto per le corna con tutte e due le mani, gomiti in basso vicino al busto. La sedia segna la profondità e dà sicurezza nella discesa.

- **Stacco (1 s):** porta il busto in avanti con la schiena dritta finché il peso passa sui piedi e i glutei si staccano dalla sedia.
- **Salita (1 s):** spingi sui talloni e distendi anche e ginocchia fino in piedi, kettlebell sempre al petto.
- **In piedi (1 s):** busto eretto, glutei contratti.
- **Discesa (2 s + 1 s):** porta indietro il bacino, piega le ginocchia nella direzione delle punte e scendi controllando fino a sfiorare la sedia.
- **Seduto (1 s):** appoggia il peso un attimo senza abbandonarti, poi riparti.

8–12 ripetizioni, tempo 1-1-1-2-1-1. Lavora quadricipiti e grande gluteo; gli erettori della schiena tengono il busto e le braccia reggono il peso al petto.

```gesto
preset: male
equipment:
  - {id: sedia, kind: chair, height: 0.45}
  - {id: kb, kind: kettlebell, mass: 12}
poses:
  seduto: {body: {pitch: 15}, hip: 95, knee: 95, ankle: 10, shoulder: {flexion: 40, rotation: 40}, elbow: 130}
  stacco: {lift: [seat], body: {pitch: 40}, hip: 110, knee: 95, ankle: 15, shoulder: {flexion: 44, abduction: 2, rotation: 39}, elbow: 128}
  in_piedi: {lift: [seat], shoulder: {flexion: 30, rotation: 40}, elbow: 145}
phases:
  - {from: seduto, to: stacco, kind: concentric}
  - {from: stacco, to: in_piedi, kind: concentric}
  - {hold: in_piedi}
  - {from: in_piedi, to: stacco, kind: eccentric}
  - {from: stacco, to: seduto, kind: eccentric}
  - {hold: seduto}
tempo: 1-1-1-2-1-1
reps: 10
contacts: {seat: sedia, foot_l: floor, foot_r: floor, hand_l: kb, hand_r: kb}
muscles:
  quadriceps_femoris: {concentric: 0.8, eccentric: 0.65, isometric: 0.1}
  gluteus_maximus: {concentric: 0.7, eccentric: 0.55, isometric: 0.1}
  tensor_fasciae_latae: 0.3
  gluteus_medius: 0.35
```
