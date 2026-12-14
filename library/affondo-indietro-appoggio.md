---
type: gesto
title: Affondo indietro con appoggio alla sedia
tags: [esercizio, sedia, forza]
---

# Affondo indietro con appoggio alla sedia

In piedi accanto a una sedia stabile, la mano sinistra appoggiata sopra lo schienale e la destra sul fianco. Fai un passo lungo indietro con il piede destro e appoggialo sull'avampiede: il piede sinistro resta davanti, tutta la pianta a terra. Busto dritto, bacino in linea con le spalle.

- **Discesa (2 s):** piega entrambe le ginocchia e scendi in verticale finché il ginocchio dietro arriva vicino al pavimento; il ginocchio davanti resta sopra la caviglia, la mano sulla sedia aiuta solo l'equilibrio.
- **Risalita (1 s):** spingi col tallone del piede davanti e torna su, ginocchia quasi distese.

8–10 ripetizioni per gamba, tempo 2-0-1-0; puoi restare nella posizione divaricata, come nell'animazione, oppure riportare il piede destro accanto al sinistro dopo ogni ripetizione. Lavora quadricipiti e glutei, con i polpacci che stabilizzano.

```gesto
preset: male
equipment:
  - {id: sedia, kind: chair}
poses:
  top:
    trunk: -6
    hip_l: 33
    knee_l: 5
    ankle_l: -23
    hip_r: {flexion: -22, abduction: 2}
    knee_r: 10
    ankle_r: -5
    shoulder_l: {abduction: 33, flexion: -12, rotation: -10}
    elbow_l: 30
    forearm_l: 25
    wrist_l: {flexion: -51, deviation: -5}
  bottom:
    trunk: -6
    hip_l: 80
    knee_l: 85
    ankle_l: 7
    hip_r: {flexion: 10, abduction: 4}
    knee_r: 98
    ankle_r: 20
    shoulder_l: {abduction: 38, flexion: -51, rotation: -48}
    elbow_l: 96
    forearm_l: 32
    wrist_l: {flexion: -6, deviation: -10}
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {hold: bottom}
  - {from: bottom, to: top, kind: concentric}
  - {hold: top}
tempo: 2-0-1-0
reps: 8
contacts: {foot_l: floor, toes_r: floor, hand_l: sedia, hand_r: hip_r}
```
