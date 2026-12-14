---
type: gesto
title: Squat a corpo libero
tags: [esercizio, corpo-libero, forza]
---

# Squat a corpo libero

In piedi, piedi poco più larghi dei fianchi e punte in avanti. Braccia tese davanti all'altezza delle spalle, palmi in basso. Peso distribuito su tutta la pianta, schiena neutra.

- **Discesa (3 s):** porta indietro il bacino e piega le ginocchia finché le cosce sono parallele al pavimento; il busto si inclina un poco in avanti, le braccia restano avanti, le ginocchia seguono la direzione delle punte.
- **Tenuta (1 s):** fermo in basso, talloni a terra e schiena neutra.
- **Risalita (1 s):** spingi col pavimento attraverso tutta la pianta e torna in piedi, ginocchia distese ma non bloccate.

10–15 ripetizioni, tempo 3-1-1-0. Lavora quadricipiti e glutei, con gli erettori della colonna che tengono il busto.

```gesto
preset: male
poses:
  top: {hip: {flexion: 0, abduction: 6}, shoulder: 90, forearm: 85, hand: open}
  bottom: {hip: {flexion: 100, abduction: 14}, knee: 110, ankle: 28, trunk: 22, shoulder: 125, forearm: 85, hand: open}
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {hold: bottom}
  - {from: bottom, to: top, kind: concentric}
  - {hold: top}
tempo: 3-1-1-0
reps: 12
contacts: {foot_l: floor, foot_r: floor}
```
