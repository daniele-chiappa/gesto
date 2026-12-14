---
type: gesto
title: Squat con elastico
tags: [esercizio, elastico, forza]
---

# Squat con elastico

In piedi sull'elastico con i piedi poco più larghi dei fianchi, punte in avanti, l'elastico sotto l'avampiede. Tieni un capo per mano all'altezza delle spalle, gomiti piegati e rivolti in basso, presa neutra. In piedi l'elastico è teso; schiena neutra.

- **Discesa (3 s):** porta indietro il bacino e piega le ginocchia finché le cosce sono parallele al pavimento, mani ferme davanti alle spalle, ginocchia nella direzione delle punte.
- **Tenuta (1 s):** fermo in basso, talloni a terra.
- **Risalita (1 s):** spingi col pavimento e torna in piedi contro la resistenza dell'elastico, che cresce verso l'alto.
- **In alto (1 s):** in piedi, anche e ginocchia distese, mani sempre alle spalle.

10–15 ripetizioni, tempo 3-1-1-1. Lavora quadricipiti e glutei, con gli erettori della colonna che tengono il busto; braccia e spalle lavorano per tenere l'elastico.

```gesto
preset: male
equipment:
  - {id: elastico, kind: band, anchor: feet, force: 8, rest: 0.75}
poses:
  top: {hip: {flexion: 0, abduction: 6}, shoulder: 20, elbow: 130, forearm: 0}
  bottom: {hip: {flexion: 100, abduction: 14}, knee: 110, ankle: 28, trunk: 18, shoulder: 20, elbow: 130, forearm: 0}
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {hold: bottom}
  - {from: bottom, to: top, kind: concentric}
  - {hold: top}
tempo: 3-1-1-1
reps: 12
contacts: {foot_l: floor, foot_r: floor, hand_l: elastico, hand_r: elastico}
```
