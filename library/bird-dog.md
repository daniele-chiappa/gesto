---
type: gesto
title: Bird dog
tags: [esercizio, corpo-libero, forza]
---

# Bird dog

In quadrupedia: mani a terra sotto le spalle, ginocchia sotto le anche, dorso dei piedi appoggiato. Schiena neutra, sguardo verso il pavimento, addome contratto.

- **Estensione a destra (2 s):** allunga in avanti il braccio destro e indietro la gamba sinistra, fino ad averli in linea con il busto; il bacino resta livellato.
- **Tenuta (2 s):** fermo, senza inarcare la schiena né ruotare le anche.
- **Ritorno (2 s):** riporta mano e ginocchio a terra.
- **Estensione a sinistra (2 s):** stesso movimento con il braccio sinistro e la gamba destra.
- **Tenuta (2 s):** fermo, bacino livellato.
- **Ritorno (2 s):** torna in quadrupedia.

6–8 ripetizioni per lato, tempo 2-2-2-2-2-2. Lavora glutei e muscoli lungo la schiena, con gli addominali e le spalle che tengono il corpo stabile.

```gesto
preset: male
poses:
  quad: {body: {pitch: 71}, hip: {flexion: 80, abduction: -7}, knee: 106, ankle: -50, shoulder: {flexion: 76, abduction: -6}, elbow: 20, forearm: 90, wrist: {flexion: -65, deviation: -5}}
  reach_a: {lift: [hand_r, knee_l], body: {pitch: 71}, hip_r: {flexion: 80, abduction: -7}, knee_r: 106, ankle_r: -50, hip_l: -18, knee_l: 0, ankle_l: -30, shoulder_l: {flexion: 76, abduction: -6}, elbow_l: 20, forearm_l: 90, wrist_l: {flexion: -65, deviation: -5}, shoulder_r: 160, forearm_r: 0}
  reach_b: {lift: [hand_l, knee_r], body: {pitch: 71}, hip_l: {flexion: 80, abduction: -7}, knee_l: 106, ankle_l: -50, hip_r: -18, knee_r: 0, ankle_r: -30, shoulder_r: {flexion: 76, abduction: -6}, elbow_r: 20, forearm_r: 90, wrist_r: {flexion: -65, deviation: -5}, shoulder_l: 160, forearm_l: 0}
phases:
  - {from: quad, to: reach_a, kind: concentric}
  - {hold: reach_a}
  - {from: reach_a, to: quad, kind: eccentric}
  - {from: quad, to: reach_b, kind: concentric}
  - {hold: reach_b}
  - {from: reach_b, to: quad, kind: eccentric}
tempo: 2-2-2-2-2-2
reps: 6
contacts: {hand_l: floor, hand_r: floor, knee_l: floor, knee_r: floor}
```
