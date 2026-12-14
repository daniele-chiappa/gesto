---
type: gesto
title: Squat a corpo libero
---
# Squat a corpo libero

Piedi alla larghezza delle spalle, scendi fino alle cosce parallele al pavimento.

```gesto
preset: male
poses:
  top: {}
  bottom: {hip: 100, knee: 110, ankle: 28, trunk: 22, shoulder: 110, forearm: 85}
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {hold: bottom}
  - {from: bottom, to: top, kind: concentric}
  - {hold: top}
tempo: 3-1-1-0
reps: 10
contacts: {foot_l: floor, foot_r: floor}
```
