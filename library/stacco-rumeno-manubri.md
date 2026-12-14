---
type: gesto
title: Stacco rumeno con manubri
tags: [esercizio, manubri, forza]
---

# Stacco rumeno con manubri

In piedi, piedi alla larghezza delle anche, un manubrio per mano davanti alle cosce, palmi verso il corpo. Ginocchia appena piegate, petto aperto, schiena neutra dal bacino alla testa. Lo sguardo segue il busto, senza alzare la testa.

- **Discesa (3 s):** spingi il bacino indietro e inclina il busto in avanti piegandoti dalle anche, con la schiena dritta; le ginocchia si piegano poco e restano ferme, i manubri scendono vicini alle gambe fino a sotto le ginocchia, dove senti tirare il retro delle cosce.
- **Risalita (1 s):** spingi i piedi a terra e porta il bacino in avanti fino a tornare in piedi, senza inarcare la schiena in alto.
- **Pausa (1 s):** in piedi, glutei contratti.

8–12 ripetizioni, tempo 3-1-1. Lavora i muscoli posteriori della coscia, il grande gluteo e gli erettori della colonna, con la presa impegnata a tenere i manubri.

```gesto
preset: male
equipment:
  - {id: manubrio_sx, kind: dumbbell, mass: 10}
  - {id: manubrio_dx, kind: dumbbell, mass: 10}
poses:
  su: {hip: 5, knee: 10, ankle: 5, shoulder: {flexion: 18, abduction: -6}, forearm: 85}
  giu: {hip: 95, knee: 28, ankle: 0, shoulder: 67, forearm: 85}
phases:
  - {from: su, to: giu, kind: eccentric}
  - {from: giu, to: su, kind: concentric}
  - {hold: su}
tempo: 3-1-1
reps: 10
contacts: {foot_l: floor, foot_r: floor, hand_l: manubrio_sx, hand_r: manubrio_dx}
```
