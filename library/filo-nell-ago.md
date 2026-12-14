---
type: gesto
title: Filo nell'ago
tags: [esercizio, tappetino, mobilita]
---

# Filo nell'ago

In quadrupedia sul tappetino: mani sotto le spalle, ginocchia sotto le anche, dorso dei piedi a terra, schiena neutra. Il bacino resta fermo sopra le ginocchia per tutto l'esercizio: ruota solo la parte alta del busto.

- **Infilata (3 s):** stacca la mano destra e falla scivolare sotto il corpo verso sinistra, palmo in su; il busto ruota, il braccio sinistro si piega e la spalla destra scende verso il tappetino, finché la testa vi si appoggia di lato.
- **Tenuta (2 s):** testa appoggiata, sguardo verso sinistra; respira e lascia andare la spalla.
- **Ritorno (3 s):** spingi con la mano sinistra, riporta il braccio destro indietro e appoggia di nuovo la mano sotto la spalla.

6 ripetizioni per lato, tempo 3-2-3: prima tutte con il braccio destro, poi lo stesso con il braccio sinistro che passa verso destra. Mobilizza la colonna in rotazione, soprattutto nel tratto dorsale, e allunga spalle e parte alta della schiena.

```gesto
preset: male
poses:
  quad: {lift: [head], body: {pitch: 72.4}, hip: {flexion: 80, abduction: -7}, knee: 104, ankle: -50, shoulder: {flexion: 71, abduction: -6}, elbow: 30, forearm: 90, wrist: {flexion: -60, deviation: -1}}
  thread: {lift: [hand_r], body: {pitch: 115}, trunk: {rotation: -45}, neck: {rotation: -35, lateral: 15}, hip: {flexion: 95, abduction: -7}, knee: 76, ankle: -50, shoulder_l: {flexion: 39, abduction: -26, rotation: 43}, elbow_l: 112, forearm_l: 90, wrist_l: {flexion: -47, deviation: -1}, shoulder_r: {flexion: 70, abduction: -40}, forearm_r: -80}
phases:
  - {from: quad, to: thread, kind: eccentric}
  - {hold: thread}
  - {from: thread, to: quad, kind: concentric}
tempo: 3-2-3
reps: 6
contacts: {hand_l: floor, hand_r: floor, knee_l: floor, knee_r: floor, head: floor}
```
