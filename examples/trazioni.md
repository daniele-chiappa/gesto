---
type: gesto
title: Trazioni alla sbarra
---
# Trazioni alla sbarra

Appeso alla sbarra con le mani poco più larghe delle spalle, palmi in avanti;
tira finché il mento supera la sbarra portando i gomiti verso i fianchi,
poi scendi piano fino a braccia tese.

```gesto
preset: male
equipment:
  - {id: sbarra, kind: pullup_bar}
poses:
  hang: {shoulder: 175, forearm: 85}
  top: {shoulder: {flexion: 80, abduction: 50, rotation: 30}, elbow: 120, forearm: 85}
phases:
  - {from: hang, to: top, kind: concentric}
  - {from: top, to: hang, kind: eccentric}
tempo: 2-2
reps: 6
contacts: {hand_l: sbarra, hand_r: sbarra}
```
