---
type: gesto
title: Marcia sul posto
tags: [esercizio, corpo-libero, riscaldamento]
---

# Marcia sul posto

In piedi, piedi alla larghezza dei fianchi, busto dritto e sguardo avanti. Gomiti piegati a circa 90°, braccia rilassate lungo i fianchi.

- **Ginocchio sinistro su (0,5 s):** sposta il peso sul piede destro, stacca il sinistro dal pavimento e porta il ginocchio in alto, coscia quasi parallela al pavimento; il braccio destro va avanti e il sinistro indietro.
- **Giù (0,5 s):** riappoggia il piede sinistro con controllo, prima l'avampiede poi il tallone.
- **Ginocchio destro su (0,5 s):** stesso movimento con l'altra gamba, braccia invertite.
- **Giù (0,5 s):** riappoggia il piede destro e riparti col sinistro.

1–2 minuti o 20–30 passi per gamba, circa un passo al secondo, come riscaldamento generale. Scalda flessori dell'anca, glutei e polpacci e allena l'equilibrio su una gamba.

```gesto
preset: male
poses:
  base: {elbow: 80}
  stacco_sx:
    hip_l: {flexion: 20, abduction: 6}
    knee_l: 35
    ankle_l: -15
    hip_r: {abduction: -9}
    trunk: {lateral: 4}
    shoulder_r: 15
    shoulder_l: -12
    elbow: 80
    lift: [foot_l]
  su_sx:
    hip_l: {flexion: 75, abduction: 6}
    knee_l: 80
    ankle_l: -10
    hip_r: {abduction: -9}
    trunk: {lateral: 4}
    shoulder_r: 40
    elbow_r: 80
    shoulder_l: {flexion: -35, abduction: 4}
    elbow_l: 65
    lift: [foot_l]
  stacco_dx:
    hip_r: {flexion: 20, abduction: 6}
    knee_r: 35
    ankle_r: -15
    hip_l: {abduction: -9}
    trunk: {lateral: -4}
    shoulder_l: 15
    shoulder_r: -12
    elbow: 80
    lift: [foot_r]
  su_dx:
    hip_r: {flexion: 75, abduction: 6}
    knee_r: 80
    ankle_r: -10
    hip_l: {abduction: -9}
    trunk: {lateral: -4}
    shoulder_l: 40
    elbow_l: 80
    shoulder_r: {flexion: -35, abduction: 4}
    elbow_r: 65
    lift: [foot_r]
phases:
  - {from: base, to: stacco_sx, kind: concentric}
  - {from: stacco_sx, to: su_sx, kind: concentric}
  - {from: su_sx, to: stacco_sx, kind: eccentric}
  - {from: stacco_sx, to: base, kind: eccentric}
  - {from: base, to: stacco_dx, kind: concentric}
  - {from: stacco_dx, to: su_dx, kind: concentric}
  - {from: su_dx, to: stacco_dx, kind: eccentric}
  - {from: stacco_dx, to: base, kind: eccentric}
tempo: 0.2-0.3-0.3-0.2-0.2-0.3-0.3-0.2
reps: 20
contacts: {foot_l: floor, foot_r: floor}
```
