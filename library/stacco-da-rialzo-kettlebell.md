---
type: gesto
title: Stacco del kettlebell da un rialzo
tags: [esercizio, kettlebell, forza]
---

# Stacco del kettlebell da un rialzo

Metti un rialzo basso e stabile, di circa 20 cm (un gradino, un blocco), fra i piedi, con il kettlebell sopra. Piedi un po' più larghi delle anche, ai lati del rialzo. Il rialzo accorcia il movimento: si arriva al kettlebell senza scendere fino a terra.

- **Discesa (2 s):** spingi il bacino indietro e piegati dalle anche con la schiena neutra, ginocchia piegate quanto basta e tibie quasi verticali, finché le mani arrivano al kettlebell sul rialzo; afferralo per le due corna, braccia tese.
- **Appoggio (1 s):** appoggia il kettlebell sul rialzo senza lasciarlo, schiena sempre dritta, peso su tutta la pianta.
- **Salita (1 s):** spingi i piedi a terra e porta il bacino in avanti fino a tornare in piedi, kettlebell davanti alle cosce e braccia tese.
- **Pausa (1 s):** in piedi, glutei contratti, senza inarcare la schiena.

8–12 ripetizioni, tempo 2-1-1-1. Lavora grande gluteo, muscoli posteriori della coscia ed erettori della colonna, con la presa che tiene il kettlebell.

```gesto
preset: male
equipment:
  - {id: kb, kind: kettlebell, mass: 16}
poses:
  su: {hip: {abduction: 8}, shoulder: {flexion: 18, abduction: -6}, forearm: 85}
  giu: {hip: {flexion: 80, abduction: 8}, knee: 40, ankle: 8, trunk: 0, shoulder: {flexion: 42, abduction: -6}, forearm: 85}
phases:
  - {from: su, to: giu, kind: eccentric}
  - {hold: giu}
  - {from: giu, to: su, kind: concentric}
  - {hold: su}
tempo: 2-1-1-1
reps: 10
contacts: {foot_l: floor, foot_r: floor, hand_l: kb, hand_r: kb}
```
