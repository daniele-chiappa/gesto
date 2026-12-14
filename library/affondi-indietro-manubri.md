---
type: gesto
title: Affondi indietro con manubri
tags: [esercizio, manubri, forza]
---

# Affondi indietro con manubri

In piedi, piedi alla larghezza delle anche, un manubrio per mano con le braccia distese lungo i fianchi e i palmi verso le cosce. Busto dritto, spalle basse, sguardo avanti. Il piede sinistro resta fermo per tutta la serie: è la gamba che lavora di più.

- **Passo indietro e discesa (2 s):** porta il piede destro un passo lungo indietro e appoggialo sull'avampiede, poi piega entrambe le ginocchia e scendi in verticale finché il ginocchio dietro arriva vicino al pavimento; il ginocchio davanti resta sopra la caviglia.
- **Risalita (2 s):** spingi con il tallone del piede davanti, torna su e riporta il piede destro accanto al sinistro.
- **Pausa (1 s):** in piedi, a piedi pari, prima del passo successivo.

8–10 ripetizioni per gamba, tempo 2-0-2-1; poi cambia lato. Lavora quadricipiti e grande gluteo, con i polpacci che stabilizzano e la presa che tiene i manubri.

```gesto
preset: male
equipment:
  - {id: manubrio_sx, kind: dumbbell, mass: 8}
  - {id: manubrio_dx, kind: dumbbell, mass: 8}
poses:
  in_piedi: {shoulder: {abduction: 5}, lift: [toes_r]}
  giu: {ankle_l: 10, ankle_r: 25, hip_l: 85, hip_r: {abduction: 4, flexion: -5}, knee_l: 95, knee_r: 95, trunk: 0, shoulder: {abduction: 10}, lift: [foot_r]}
phases:
  - {from: in_piedi, to: giu, kind: eccentric}
  - {hold: giu}
  - {from: giu, to: in_piedi, kind: concentric}
  - {hold: in_piedi}
tempo: 2-0-2-1
reps: 8
contacts: {foot_l: floor, foot_r: floor, toes_r: floor, hand_l: manubrio_sx, hand_r: manubrio_dx}
```
