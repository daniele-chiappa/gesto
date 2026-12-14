---
type: gesto
title: Piegamenti sulle braccia
tags: [esercizio, corpo-libero, forza]
---

# Piegamenti sulle braccia

Mani a terra poco più larghe delle spalle, braccia tese, punte dei piedi appoggiate. Il corpo forma una linea dalla testa ai talloni, addome e glutei contratti, sguardo verso il pavimento.

- **Discesa (2 s):** piega i gomiti, a circa 45° dal busto, e scendi finché il petto è vicino al pavimento, senza fermarti in basso.
- **Spinta (1 s):** spingi il pavimento fino a braccia tese, il corpo sempre in linea.
- **Pausa in alto (1 s):** braccia tese, bacino né alto né basso.

8–12 ripetizioni, tempo 2-0-1-1. Lavora pettorali, tricipiti e deltoidi anteriori, con gli addominali che tengono il corpo in linea.

```gesto
preset: male
poses:
  top: {body: {pitch: 72}, shoulder: 75, forearm: 85, wrist: -85}
  bottom: {body: {pitch: 84}, shoulder: {flexion: 22, abduction: 47, rotation: 13}, elbow: 114, forearm: 79, wrist: {flexion: -46, deviation: 2}, knee: 2}
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {hold: bottom}
  - {from: bottom, to: top, kind: concentric}
  - {hold: top}
tempo: 2-0-1-1
reps: 12
contacts: {hand_l: floor, hand_r: floor, toes_l: floor, toes_r: floor}
```
