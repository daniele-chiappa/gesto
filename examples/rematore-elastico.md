---
type: gesto
title: Rematore con elastico
---
# Rematore con elastico

Elastico fissato davanti a te all'altezza della vita, un capo per mano;
parti a braccia tese e tira i gomiti indietro vicino ai fianchi, scapole
unite, poi torna avanti piano senza lasciare andare l'elastico.

```gesto
preset: male
equipment:
  - {id: elastico, kind: band, anchor: front, height: 1.1, distance: 0.9, force: 6, rest: 0.75}
poses:
  reach: {shoulder: 80, forearm: 0, ankle: -6}
  pull: {shoulder: {flexion: 30}, elbow: 100, forearm: 0, ankle: -6}
phases:
  - {from: reach, to: pull, kind: concentric}
  - {from: pull, to: reach, kind: eccentric}
tempo: 2-2
reps: 12
contacts: {foot_l: floor, foot_r: floor, hand_l: elastico, hand_r: elastico}
```
