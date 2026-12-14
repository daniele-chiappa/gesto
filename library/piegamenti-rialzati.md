---
type: gesto
title: Piegamenti con le mani su un rialzo
tags: [esercizio, rialzo, forza]
---

# Piegamenti con le mani su un rialzo

Mani su un rialzo stabile alto circa 60 cm (una panca, un tavolino basso, un gradino alto), poco più larghe delle spalle; piedi indietro sulle punte, corpo in linea dalla testa ai talloni. Più il rialzo è alto, più l'esercizio è facile.

- **Discesa (2 s):** piega i gomiti, a circa 45° dal busto, e porta il petto verso il bordo del rialzo.
- **Spinta (1 s):** spingi fino a braccia tese, senza piegarti alle anche.
- **Pausa in alto (1 s):** braccia tese, addome e glutei contratti.

10–15 ripetizioni, tempo 2-0-1-1. Lavora tricipiti, pettorali e deltoidi anteriori, con gli addominali che tengono il corpo in linea; è il passo che precede i piegamenti a terra.

```gesto
preset: male
equipment:
  - {id: rialzo, kind: box, height: 0.6, length: 1.0, width: 0.4}
poses:
  top: {body: {pitch: 42.6}, shoulder: 76, forearm: 90, wrist: -55}
  bottom: {body: {pitch: 56}, shoulder: {flexion: 24, abduction: 42, rotation: 15}, elbow: 116, forearm: 64, wrist: -19}
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {hold: bottom}
  - {from: bottom, to: top, kind: concentric}
  - {hold: top}
tempo: 2-0-1-1
reps: 12
contacts: {hand_l: rialzo, hand_r: rialzo, toes_l: floor, toes_r: floor}
```
