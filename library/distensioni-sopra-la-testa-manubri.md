---
type: gesto
title: Distensioni sopra la testa con manubri
tags: [esercizio, manubri, forza]
---

# Distensioni sopra la testa con manubri

In piedi, piedi alla larghezza delle anche, ginocchia distese ma non bloccate. Porta un manubrio per mano all'altezza delle orecchie, palmi in avanti: i gomiti stanno un po' sotto le spalle e appena avanti al busto, gli avambracci sono verticali. Addome e glutei contratti, schiena neutra.

- **Spinta (2 s):** distendi le braccia e porta i manubri sopra la testa, avvicinandoli un poco tra loro, fino a braccia quasi tese.
- **Tenuta (1 s):** manubri sopra le spalle, senza inarcare la schiena all'indietro.
- **Discesa (2 s):** riporta i manubri piano all'altezza delle orecchie, avambracci sempre verticali.

8–12 ripetizioni, tempo 2-1-2. Lavora i deltoidi (laterale e anteriore) e il tricipite, con trapezio superiore e dentato anteriore che accompagnano le scapole.

```gesto
preset: male
equipment:
  - {id: manubrio_sx, kind: dumbbell, mass: 8}
  - {id: manubrio_dx, kind: dumbbell, mass: 8}
poses:
  basso: {shoulder: {flexion: 15, abduction: 60, rotation: -70}, elbow: 115}
  alto: {shoulder: {flexion: 10, abduction: 165, rotation: -60}, elbow: 10}
phases:
  - {from: basso, to: alto, kind: concentric}
  - {hold: alto}
  - {from: alto, to: basso, kind: eccentric}
tempo: 2-1-2
reps: 10
contacts: {foot_l: floor, foot_r: floor, hand_l: manubrio_sx, hand_r: manubrio_dx}
muscles:
  triceps_brachii: {concentric: 0.5, eccentric: 0.35, isometric: 0.2}
```
