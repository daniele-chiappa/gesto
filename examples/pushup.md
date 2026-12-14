---
type: gesto
title: Piegamenti sulle braccia
---
# Piegamenti sulle braccia

Mani poco più larghe delle spalle, corpo in linea dalla testa ai talloni;
scendi finché il petto è vicino al pavimento, gomiti a circa 45° dal busto,
poi spingi fino a braccia tese.

```gesto
preset: male
poses:
  top: {body: {pitch: 72}, shoulder: 75, forearm: 85, wrist: -85}
  bottom: {body: {pitch: 84}, shoulder: {flexion: 17, abduction: 46, rotation: 12}, elbow: 114, forearm: 83, wrist: -50}
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {hold: bottom}
  - {from: bottom, to: top, kind: concentric}
  - {hold: top}
tempo: 2-0-1-1
reps: 12
contacts: {hand_l: floor, hand_r: floor, toes_l: floor, toes_r: floor}
```
