---
type: gesto
title: Distensioni su panca con manubri
---
# Distensioni su panca con manubri

Sdraiato sulla panca, piedi a terra, un manubrio per mano sopra il petto a
braccia tese; scendi aprendo i gomiti finché sono all'altezza del petto,
poi spingi fino a braccia tese.

```gesto
preset: male
equipment:
  - {id: panca, kind: bench}
  - {id: manubrio_sx, kind: dumbbell, mass: 10}
  - {id: manubrio_dx, kind: dumbbell, mass: 10}
poses:
  top: {body: {pitch: -90}, hip: -5, knee: 92, ankle: 7, shoulder: 90, forearm: 85}
  bottom: {body: {pitch: -90}, hip: -5, knee: 92, ankle: 7, shoulder: {flexion: 20, abduction: 70}, elbow: 90, forearm: 85}
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {from: bottom, to: top, kind: concentric}
tempo: 2-1
reps: 10
contacts: {back: panca, foot_l: floor, foot_r: floor, hand_l: manubrio_sx, hand_r: manubrio_dx}
```
