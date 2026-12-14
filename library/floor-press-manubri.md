---
type: gesto
title: Floor press con manubri
tags: [esercizio, manubri, forza]
---

# Floor press con manubri

Distensioni da sdraiati a terra. Supino sul pavimento, ginocchia piegate e piedi appoggiati, un manubrio per mano sopra il petto a braccia tese, palmi verso i piedi. La schiena resta appoggiata per tutto l'esercizio, la testa rilassata.

- **Discesa (2 s):** piega i gomiti e aprili a circa 45–50° dal busto, finché la parte alta del braccio tocca il pavimento; gli avambracci restano verticali.
- **Pausa (1 s):** gomiti appoggiati a terra, fermi un istante senza rimbalzare.
- **Spinta (1 s):** spingi i manubri in alto fino a braccia tese sopra il petto.

8–12 ripetizioni, tempo 2-1-1. Il pavimento ferma i gomiti e accorcia il movimento rispetto alla panca. Lavora gran pettorale, deltoide anteriore e tricipite.

```gesto
preset: male
equipment:
  - {id: manubrio_sx, kind: dumbbell, mass: 10}
  - {id: manubrio_dx, kind: dumbbell, mass: 10}
poses:
  alto: {body: {pitch: -90}, hip: 43, knee: 88, ankle: -46, shoulder: 90, forearm: 85}
  basso: {body: {pitch: -90}, hip: 43, knee: 88, ankle: -46, shoulder: {flexion: 5, abduction: 50}, elbow: 90, forearm: 85}
phases:
  - {from: alto, to: basso, kind: eccentric}
  - {hold: basso}
  - {from: basso, to: alto, kind: concentric}
tempo: 2-1-1
reps: 10
contacts: {back: floor, foot_l: floor, foot_r: floor, hand_l: manubrio_sx, hand_r: manubrio_dx}
muscles:
  triceps_brachii: {concentric: 0.55, eccentric: 0.4, isometric: 0.3}
```
