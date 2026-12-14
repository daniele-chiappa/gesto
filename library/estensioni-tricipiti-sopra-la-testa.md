---
type: gesto
title: Estensioni dei tricipiti sopra la testa
tags: [esercizio, manubri, forza]
---

# Estensioni dei tricipiti sopra la testa

In piedi, piedi alla larghezza delle anche (oppure seduti su una sedia, schiena dritta). Tieni un solo manubrio con entrambe le mani, i palmi sotto il disco superiore e il manubrio verticale, e portalo sopra la testa a braccia tese. Addome contratto, schiena senza inarcarsi, gomiti vicini alla testa.

- **Discesa (3 s):** piega i gomiti e lascia scendere il manubrio dietro la testa, verso la nuca; la parte alta delle braccia resta quasi ferma, i gomiti puntano in alto.
- **Spinta (1 s):** distendi i gomiti e riporta il manubrio sopra la testa.
- **Pausa (1 s):** braccia tese, senza bloccare di colpo i gomiti.

10–12 ripetizioni, tempo 3-1-1. Lavora il tricipite, soprattutto il capo lungo che in questa posizione è allungato; la presa e le spalle tengono il manubrio in linea.

```gesto
preset: male
equipment:
  - {id: manubrio, kind: dumbbell, mass: 10}
poses:
  alto: {shoulder: {flexion: 170, abduction: -10}}
  basso: {shoulder: {flexion: 160, abduction: -10, rotation: 20}, elbow: 130}
phases:
  - {from: alto, to: basso, kind: eccentric}
  - {from: basso, to: alto, kind: concentric}
  - {hold: alto}
tempo: 3-1-1
reps: 10
contacts: {foot_l: floor, foot_r: floor, hand_l: manubrio, hand_r: manubrio}
```
