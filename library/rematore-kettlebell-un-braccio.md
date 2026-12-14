---
type: gesto
title: Rematore a un braccio con kettlebell
tags: [esercizio, kettlebell, forza]
---

# Rematore a un braccio con kettlebell

Mano sinistra e ginocchio sinistro appoggiati su una panca o un rialzo stabile, piede destro a terra un po' indietro e di lato, ginocchio morbido. Schiena dritta e inclinata in avanti, collo in linea. Il kettlebell pende dalla mano destra, braccio teso sotto la spalla.

- **Tirata (1 s):** porta il gomito indietro e in alto vicino al fianco, fino ad avere il kettlebell all'altezza delle costole; il busto non ruota.
- **Tenuta (1 s):** stringi la scapola verso la colonna.
- **Discesa (2 s):** distendi il braccio piano fino in basso, senza far cadere la spalla.

8–12 ripetizioni per lato, tempo 1-1-2; poi cambia lato. Lavora gran dorsale, romboidi, trapezio medio e flessori del gomito; addome e obliqui tengono il busto fermo.

```gesto
preset: male
equipment:
  - {id: panca, kind: bench, height: 0.45}
  - {id: kb, kind: kettlebell, mass: 16, hold: hang}
poses:
  giu: {body: {pitch: 60}, shoulder_l: {flexion: 66, abduction: -3}, wrist_l: -88, hip_l: 90, knee_l: 90, ankle_l: -30, hip_r: {flexion: 100, abduction: 10}, knee_r: 45, ankle_r: 6, shoulder_r: 90, forearm_r: 0}
  su: {body: {pitch: 60}, shoulder_l: {flexion: 66, abduction: -3}, wrist_l: -88, hip_l: 90, knee_l: 90, ankle_l: -30, hip_r: {flexion: 100, abduction: 10}, knee_r: 45, ankle_r: 6, shoulder_r: 20, elbow_r: 90, forearm_r: 0}
phases:
  - {from: giu, to: su, kind: concentric}
  - {hold: su}
  - {from: su, to: giu, kind: eccentric}
tempo: 1-1-2
reps: 10
contacts: {hand_l: panca, knee_l: panca, foot_r: floor, hand_r: kb}
muscles:
  latissimus_dorsi: {concentric: 0.8, isometric: 0.7, eccentric: 0.6}
  rhomboids: {concentric: 0.6, isometric: 0.55, eccentric: 0.45}
  trapezius_middle: {concentric: 0.55, isometric: 0.5, eccentric: 0.4}
  elbow_flexors: {concentric: 0.6, isometric: 0.55, eccentric: 0.45}
  deltoid_anterior: 0.2
```
