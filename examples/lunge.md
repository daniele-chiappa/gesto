---
type: gesto
title: Affondo sul posto, mani sui fianchi
---
# Affondo sul posto, mani sui fianchi

Gamba sinistra avanti, il piede destro poggia sull'avampiede. Scendi finché il ginocchio dietro arriva vicino al pavimento, busto dritto, mani sui fianchi.

```gesto
preset: male
poses:
  top:
    trunk: -6
    hip_l: 33
    knee_l: 5
    ankle_l: -23
    hip_r: {flexion: -22, abduction: 2}
    knee_r: 10
    ankle_r: -5
  bottom:
    trunk: -6
    hip_l: 85
    knee_l: 90
    ankle_l: 8
    hip_r: {flexion: 10, abduction: 4}
    knee_r: 98
    ankle_r: 20
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {hold: bottom}
  - {from: bottom, to: top, kind: concentric}
  - {hold: top}
tempo: 2-0-1-0
reps: 8
contacts: {foot_l: floor, toes_r: floor, hand_l: hip_l, hand_r: hip_r}
```
