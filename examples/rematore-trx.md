---
type: gesto
title: Rematore alle cinghie (TRX)
---
# Rematore alle cinghie (TRX)

Di fronte all'ancoraggio, una maniglia per mano, talloni a terra e corpo
dritto inclinato all'indietro; tira il petto verso le maniglie piegando i
gomiti, poi torna giù piano a braccia tese. Più avanti metti i piedi, più è
difficile.

```gesto
preset: male
equipment:
  - {id: trx, kind: suspension, anchor: front, height: 2.4, length: 1.5}
poses:
  low: {body: {pitch: -30}, shoulder: 95, forearm: 0, ankle: -10}
  high: {body: {pitch: -10}, shoulder: 18, elbow: 85, forearm: 20, ankle: -10}
phases:
  - {from: low, to: high, kind: concentric}
  - {from: high, to: low, kind: eccentric}
tempo: 2-2
reps: 10
contacts: {heel_l: floor, heel_r: floor, hand_l: trx, hand_r: trx}
```
