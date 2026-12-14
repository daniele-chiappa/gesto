---
type: gesto
title: Alzate laterali con manubri
tags: [esercizio, manubri, forza]
---

# Alzate laterali con manubri

In piedi, piedi alla larghezza delle anche, un manubrio leggero per mano con le braccia lungo i fianchi, appena davanti alle cosce. Palmi verso il corpo, gomiti leggermente piegati e fermi in quell'angolo per tutto l'esercizio. Busto dritto, spalle basse.

- **Salita (2 s):** solleva le braccia di lato, un poco in avanti, fino all'altezza delle spalle; i palmi guardano il pavimento e i gomiti salgono insieme alle mani.
- **Tenuta (1 s):** braccia all'altezza delle spalle, senza alzare le spalle verso le orecchie.
- **Discesa (2 s):** riporta le braccia giù piano, senza lasciarle cadere.

10–15 ripetizioni con un peso leggero, tempo 2-1-2. Lavora il deltoide laterale, con il deltoide anteriore, il trapezio superiore e i muscoli che stabilizzano la spalla.

```gesto
preset: male
equipment:
  - {id: manubrio_sx, kind: dumbbell, mass: 5}
  - {id: manubrio_dx, kind: dumbbell, mass: 5}
poses:
  giu: {shoulder: {flexion: 10, abduction: 10}, elbow: 15}
  su: {shoulder: {flexion: 15, abduction: 85}, elbow: 15}
phases:
  - {from: giu, to: su, kind: concentric}
  - {hold: su}
  - {from: su, to: giu, kind: eccentric}
tempo: 2-1-2
reps: 12
contacts: {foot_l: floor, foot_r: floor, hand_l: manubrio_sx, hand_r: manubrio_dx}
```
