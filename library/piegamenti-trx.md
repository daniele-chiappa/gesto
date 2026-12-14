---
type: gesto
title: Piegamenti alle cinghie (TRX)
tags: [esercizio, trx, forza]
---

# Piegamenti alle cinghie (TRX)

Di spalle all'ancoraggio, una maniglia per mano con i palmi verso il basso e le braccia tese sotto le spalle. Vai in avanti sulle punte dei piedi finché il corpo, dritto dalla testa ai talloni, è inclinato di circa 60° dalla verticale. Più il corpo è vicino all'orizzontale, più è difficile.

- **Discesa (2 s):** piega i gomiti, a circa 45° dal busto, e scendi con il petto fra le maniglie tenendo addome e glutei contratti.
- **Spinta (1 s):** spingi sulle maniglie fino a braccia tese, senza lasciarle allargare.
- **Tenuta (1 s):** in alto, corpo in linea, spalle lontane dalle orecchie.

8–12 ripetizioni, tempo 2-0-1-1. Lavora pettorali, deltoide anteriore e tricipiti; le cinghie instabili chiedono molto anche all'addome e agli stabilizzatori della spalla.

```gesto
preset: male
equipment:
  - {id: trx, kind: suspension, anchor: behind, height: 2.4, length: 2.3}
poses:
  top: {body: {pitch: 60}, shoulder: 85, forearm: 85, ankle: -10}
  bottom: {body: {pitch: 70}, shoulder: {flexion: 10, abduction: 45, rotation: 10}, elbow: 100, forearm: 85, ankle: 0}
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {hold: bottom}
  - {from: bottom, to: top, kind: concentric}
  - {hold: top}
tempo: 2-0-1-1
reps: 10
contacts: {toes_l: floor, toes_r: floor, hand_l: trx, hand_r: trx}
```
