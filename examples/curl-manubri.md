---
type: gesto
title: Curl con manubri
---
# Curl con manubri

In piedi, un manubrio per mano, palmi in avanti e gomiti vicini ai fianchi;
piega i gomiti portando i manubri verso le spalle senza muovere le braccia,
poi scendi piano fino a braccia distese.

```gesto
preset: male
equipment:
  - {id: manubrio_sx, kind: dumbbell, mass: 8}
  - {id: manubrio_dx, kind: dumbbell, mass: 8}
poses:
  down: {forearm: -80}
  up: {elbow: 125, forearm: -80, shoulder: 10}
phases:
  - {from: down, to: up, kind: concentric}
  - {from: up, to: down, kind: eccentric}
tempo: 2-2
reps: 10
contacts: {foot_l: floor, foot_r: floor, hand_l: manubrio_sx, hand_r: manubrio_dx}
```
