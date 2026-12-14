---
type: gesto
title: Curl a martello con manubri
tags: [esercizio, manubri, forza]
---

# Curl a martello con manubri

In piedi, piedi alla larghezza delle anche, un manubrio per mano con le braccia distese lungo i fianchi. Presa neutra: i palmi guardano le cosce e i pollici puntano in avanti, come se tenessi un martello. Gomiti vicini al busto, spalle basse.

- **Salita (2 s):** piega i gomiti e porta i manubri verso le spalle tenendo i pollici in su; i gomiti restano fermi accanto ai fianchi, al massimo avanzano appena.
- **Discesa (2 s):** distendi i gomiti piano fino a braccia tese, senza dondolare con il busto.

8–12 ripetizioni, tempo 2-2. Lavora i flessori del gomito: con la presa neutra lavorano di più il brachioradiale e il brachiale, insieme al bicipite.

```gesto
preset: male
equipment:
  - {id: manubrio_sx, kind: dumbbell, mass: 8}
  - {id: manubrio_dx, kind: dumbbell, mass: 8}
poses:
  giu: {}
  su: {elbow: 125, shoulder: 10}
phases:
  - {from: giu, to: su, kind: concentric}
  - {from: su, to: giu, kind: eccentric}
tempo: 2-2
reps: 10
contacts: {foot_l: floor, foot_r: floor, hand_l: manubrio_sx, hand_r: manubrio_dx}
muscles:
  brachioradialis: {concentric: 0.8, eccentric: 0.6}
  brachialis: {concentric: 0.8, eccentric: 0.6}
  biceps_brachii: {concentric: 0.7, eccentric: 0.5}
```
