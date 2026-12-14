---
type: gesto
title: Squat assistito alle cinghie (TRX)
tags: [esercizio, trx, forza]
---

# Squat assistito alle cinghie (TRX)

In piedi di fronte all'ancoraggio, una maniglia per mano, piedi alla larghezza delle anche e ben appoggiati a terra. Indietreggia finché le cinghie sono tese, poi lasciati andare all'indietro con il corpo dritto, circa 15° dalla verticale, braccia distese verso l'ancoraggio. Le cinghie fanno da appoggio: servono a tenere l'equilibrio, non a tirarsi su.

- **Discesa (3 s):** porta indietro il bacino e piega le ginocchia, le braccia tese salgono seguendo le cinghie, fino a cosce quasi parallele al pavimento.
- **Pausa (1 s):** in basso, talloni a terra e schiena neutra.
- **Risalita (2 s):** spingi con tutta la pianta dei piedi e torna in piedi, di nuovo inclinato all'indietro.

10–12 ripetizioni, tempo 3-1-2. Lavora soprattutto i quadricipiti e i glutei; braccia e avambracci tengono le maniglie.

```gesto
preset: male
equipment:
  - {id: trx, kind: suspension, anchor: front, height: 2.4, length: 1.8}
poses:
  top: {body: {pitch: -15}, ankle: -15, shoulder: 97, elbow: 7, forearm: 0}
  mid: {hip: 41, knee: 53, ankle: 14, shoulder: 94, elbow: 7, forearm: 0}
  bottom: {hip: 88, knee: 100, ankle: 25, shoulder: 124, elbow: 7, forearm: 0}
phases:
  - {from: top, to: mid, kind: eccentric}
  - {from: mid, to: bottom, kind: eccentric}
  - {hold: bottom}
  - {from: bottom, to: mid, kind: concentric}
  - {from: mid, to: top, kind: concentric}
tempo: 1.5-1.5-1-1-1
reps: 12
contacts: {foot_l: floor, foot_r: floor, hand_l: trx, hand_r: trx}
```
