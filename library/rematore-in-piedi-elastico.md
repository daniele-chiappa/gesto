---
type: gesto
title: Rematore in piedi con elastico
tags: [esercizio, elastico, forza]
---

# Rematore in piedi con elastico

Elastico fissato davanti a te all'altezza del petto, un capo per mano con presa neutra, pollici in alto. In piedi a circa un metro dal punto di ancoraggio, piedi alla larghezza dei fianchi, ginocchia morbide, braccia tese in avanti e l'elastico già in tensione. Busto dritto, appena inclinato indietro.

- **Tirata (1 s):** porta le mani verso il busto piegando i gomiti e facendoli scorrere vicino ai fianchi, scapole che si avvicinano, spalle basse.
- **Tenuta (1 s):** fermo con le mani al busto, senza inarcare la schiena.
- **Ritorno (2 s):** distendi le braccia in avanti piano, controllando l'elastico.

10–15 ripetizioni, tempo 1-1-2. Lavora dorsali, deltoidi posteriori e bicipiti, con l'avambraccio che tiene la presa.

```gesto
preset: male
equipment:
  - {id: elastico, kind: band, anchor: front, height: 1.25, distance: 1.0, force: 8, rest: 0.85}
poses:
  avanti: {hip: {flexion: 0, abduction: 5}, knee: 5, shoulder: 82, forearm: 0, ankle: -3}
  tirato: {hip: {flexion: 0, abduction: 5}, knee: 5, shoulder: -20, elbow: 110, forearm: 0, ankle: -9}
phases:
  - {from: avanti, to: tirato, kind: concentric}
  - {hold: tirato}
  - {from: tirato, to: avanti, kind: eccentric}
tempo: 1-1-2
reps: 12
contacts: {foot_l: floor, foot_r: floor, hand_l: elastico, hand_r: elastico}
```
