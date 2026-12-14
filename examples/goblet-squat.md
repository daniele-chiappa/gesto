---
type: gesto
title: Squat goblet con kettlebell
---
# Squat goblet con kettlebell

Tieni la kettlebell per le corna davanti al petto, gomiti in basso;
scendi in squat col busto alto finché le cosce sono parallele al pavimento,
poi spingi coi talloni fino in piedi.

```gesto
preset: male
equipment:
  - {id: kb, kind: kettlebell, mass: 16}
poses:
  top: {shoulder: {flexion: 30, rotation: 40}, elbow: 145}
  bottom: {hip: 100, knee: 110, ankle: 28, trunk: 22, shoulder: {flexion: 44, abduction: 2, rotation: 39}, elbow: 128}
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {from: bottom, to: top, kind: concentric}
tempo: 3-1
reps: 10
contacts: {foot_l: floor, foot_r: floor, hand_l: kb, hand_r: kb}
```
