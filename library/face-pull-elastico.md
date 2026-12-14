---
type: gesto
title: Face pull con elastico
tags: [esercizio, elastico, forza]
---

# Face pull con elastico

Elastico leggero fissato davanti a te all'altezza del viso, un capo per mano con presa neutra. In piedi a circa un metro dall'ancoraggio, piedi alla larghezza dei fianchi, ginocchia morbide, braccia tese in avanti e un poco in alto, l'elastico già in tensione.

- **Tirata (1 s):** porta le mani verso il viso aprendo i gomiti in fuori e in alto, all'altezza delle spalle; a fine movimento gli avambracci sono verticali e le mani ai lati della testa.
- **Tenuta (1 s):** fermo con i gomiti alti e le scapole unite, collo rilassato, senza inarcare la schiena.
- **Ritorno (2 s):** distendi le braccia in avanti piano, controllando l'elastico.

12–15 ripetizioni, tempo 1-1-2, con un elastico leggero. Lavora cuffia dei rotatori (extrarotatori) e deltoidi posteriori, con trapezio e romboidi che lavorano sulle scapole.

```gesto
preset: male
equipment:
  - {id: elastico, kind: band, anchor: front, height: 1.6, distance: 1.0, rest: 0.85}
poses:
  avanti: {hip: {flexion: 0, abduction: 5}, knee: 5, shoulder: 105, forearm: 0, ankle: 0}
  tirato: {hip: {flexion: 0, abduction: 5}, knee: 5, shoulder: {flexion: 85, abduction: 60, rotation: 20}, elbow: 100, forearm: 0, ankle: -8}
phases:
  - {from: avanti, to: tirato, kind: concentric}
  - {hold: tirato}
  - {from: tirato, to: avanti, kind: eccentric}
tempo: 1-1-2
reps: 15
contacts: {foot_l: floor, foot_r: floor, hand_l: elastico, hand_r: elastico}
```
