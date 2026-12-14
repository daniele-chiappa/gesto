---
type: gesto
title: Rematore alle cinghie (TRX)
tags: [esercizio, trx, forza]
---

# Rematore alle cinghie (TRX)

Di fronte all'ancoraggio, una maniglia per mano con presa neutra (palmi che si guardano). Talloni a terra e punte in su, corpo dritto dalla testa ai talloni, inclinato all'indietro di circa 30°, braccia tese verso l'ancoraggio. Più avanti metti i piedi, più è difficile.

- **Tirata (2 s):** porta il petto verso le maniglie piegando i gomiti, che scorrono vicino ai fianchi; il corpo resta rigido come una tavola.
- **Tenuta (1 s):** in alto, stringi le scapole senza alzare le spalle.
- **Ritorno (2 s):** distendi le braccia piano e torna inclinato, senza cedere con il bacino.

8–12 ripetizioni, tempo 2-1-2. Lavora la parte alta della schiena (romboidi, trapezio, gran dorsale), il deltoide posteriore e i flessori del gomito.

```gesto
preset: male
equipment:
  - {id: trx, kind: suspension, anchor: front, height: 2.4, length: 1.5}
poses:
  low: {body: {pitch: -30}, shoulder: 95, forearm: 0, ankle: -10}
  high: {body: {pitch: -12}, shoulder: 16, elbow: 87, forearm: 0, ankle: -10}
phases:
  - {from: low, to: high, kind: concentric}
  - {hold: high}
  - {from: high, to: low, kind: eccentric}
tempo: 2-1-2
reps: 10
contacts: {heel_l: floor, heel_r: floor, hand_l: trx, hand_r: trx}
muscles:
  rhomboids: {concentric: 0.5, isometric: 0.45, eccentric: 0.35}
  trapezius_middle: {concentric: 0.45, isometric: 0.4, eccentric: 0.3}
  elbow_flexors: {concentric: 0.45, isometric: 0.4, eccentric: 0.3}
```
