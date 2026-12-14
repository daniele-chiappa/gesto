---
type: gesto
title: Pallof press con elastico
tags: [esercizio, elastico, forza]
---

# Pallof press con elastico

Elastico fissato di lato all'altezza del petto, alla tua sinistra. In piedi di fianco all'ancoraggio, a circa un metro, piedi poco più larghi dei fianchi e ginocchia morbide. Le due mani tengono insieme il capo dell'elastico contro lo sterno; l'elastico è già in tensione e tende a ruotarti verso l'ancoraggio. Bacino e spalle rivolti in avanti, addome contratto.

- **Spinta (1 s):** distendi le braccia in avanti all'altezza del petto, senza lasciarti ruotare verso l'elastico.
- **Tenuta (2 s):** braccia tese davanti allo sterno, busto e bacino fermi.
- **Ritorno (2 s):** riporta le mani al petto piano, sempre senza ruotare.

8–12 ripetizioni per lato, tempo 1-2-2-0; poi girati e ripeti con l'ancoraggio dall'altra parte. Lavora gli obliqui e il resto del tronco che resiste alla rotazione, con spalle e petto che tengono le braccia avanti.

```gesto
preset: male
equipment:
  - {id: elastico, kind: band, anchor: left, distance: 1.0, force: 4, rest: 0.6}
poses:
  petto: {hip: {flexion: 0, abduction: 8}, knee: 8, ankle: 4, shoulder: {flexion: 25, rotation: 38}, elbow: 125}
  avanti: {hip: {flexion: 0, abduction: 8}, knee: 8, ankle: 4, shoulder: {flexion: 85, abduction: -16}, forearm: 0}
phases:
  - {from: petto, to: avanti, kind: concentric}
  - {hold: avanti}
  - {from: avanti, to: petto, kind: eccentric}
  - {hold: petto}
tempo: 1-2-2-0
reps: 10
contacts: {foot_l: floor, foot_r: floor, hand_l: elastico, hand_r: elastico}
```
