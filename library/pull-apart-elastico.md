---
type: gesto
title: Pull-apart con elastico
tags: [esercizio, elastico, forza]
---

# Pull-apart con elastico

In piedi, piedi alla larghezza dei fianchi. Tieni un elastico leggero con le due mani, palmi in basso e mani poco più larghe delle spalle, braccia tese davanti all'altezza delle spalle. L'elastico è appena in tensione; spalle basse, lontane dalle orecchie.

- **Apertura (1 s):** apri le braccia di lato tenendole tese e all'altezza delle spalle, avvicinando le scapole, finché l'elastico arriva vicino al petto.
- **Tenuta (1 s):** fermo con le braccia aperte, scapole unite, senza inarcare la schiena.
- **Ritorno (2 s):** riporta le mani avanti piano, controllando l'elastico.

12–15 ripetizioni, tempo 1-1-2. Lavora deltoidi posteriori, cuffia dei rotatori, romboidi e trapezio medio.

```gesto
preset: male
equipment:
  - {id: elastico, kind: band, anchor: hands, force: 2, rest: 0.55}
poses:
  chiuso: {shoulder: {flexion: 90, abduction: 12}, forearm: 85}
  aperto: {shoulder: {flexion: 90, abduction: 78}, forearm: 85}
phases:
  - {from: chiuso, to: aperto, kind: concentric}
  - {hold: aperto}
  - {from: aperto, to: chiuso, kind: eccentric}
tempo: 1-1-2
reps: 15
contacts: {foot_l: floor, foot_r: floor, hand_l: elastico, hand_r: elastico}
```
