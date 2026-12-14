---
type: gesto
title: Dead bug
tags: [esercizio, corpo-libero, forza]
---

# Dead bug

Sdraiato sulla schiena, braccia tese verso il soffitto, anche e ginocchia piegate a 90° con le tibie parallele al pavimento. La zona lombare resta appoggiata a terra per tutto l'esercizio, addome contratto.

- **Allungamento a destra (2 s):** porta il braccio destro dietro la testa e allunga in avanti la gamba sinistra, fino a sfiorare il pavimento senza toccarlo.
- **Tenuta (1 s):** fermo un istante, schiena sempre appoggiata.
- **Ritorno (2 s):** riporta braccio e gamba nella posizione di partenza.
- **Allungamento a sinistra (2 s):** stesso movimento con il braccio sinistro e la gamba destra.
- **Tenuta (1 s):** fermo un istante.
- **Ritorno (2 s):** torna alla posizione di partenza.

6–8 ripetizioni per lato, tempo 2-1-2-2-1-2, respirando con calma. Lavora gli addominali, che tengono il bacino fermo mentre braccia e gambe si allontanano, con i flessori dell'anca.

```gesto
preset: male
poses:
  start: {body: {pitch: -90}, hip: 90, knee: 90, shoulder: 90}
  reach_a: {body: {pitch: -93.5}, hip_r: 90, knee_r: 90, hip_l: 12, knee_l: 0, shoulder_l: 90, shoulder_r: 170}
  reach_b: {body: {pitch: -93.5}, hip_l: 90, knee_l: 90, hip_r: 12, knee_r: 0, shoulder_r: 90, shoulder_l: 170}
phases:
  - {from: start, to: reach_a, kind: eccentric}
  - {hold: reach_a}
  - {from: reach_a, to: start, kind: concentric}
  - {from: start, to: reach_b, kind: eccentric}
  - {hold: reach_b}
  - {from: reach_b, to: start, kind: concentric}
tempo: 2-1-2-2-1-2
reps: 8
contacts: {back: floor}
```
