---
type: gesto
title: Squat alla sedia
tags: [esercizio, sedia, forza]
---

# Squat alla sedia

Seduto sulla parte anteriore di una sedia stabile, alta circa 45 cm, piedi a terra alla larghezza dei fianchi e un poco indietro rispetto alle ginocchia. Busto inclinato in avanti dalle anche con la schiena neutra, braccia tese davanti.

- **Stacco (0,4 s):** porta il peso sui piedi e stacca i glutei dalla sedia, senza slanci.
- **Salita (0,8 s):** spingi col pavimento e distendi gambe e anche fino a mezza altezza, il busto ancora inclinato.
- **In piedi (0,8 s + 1 s):** finisci di alzarti col busto dritto e resta fermo un istante.
- **Discesa (2,6 s):** porta indietro il bacino e piega le ginocchia, inclinando il busto in avanti, fino a sfiorare la sedia.
- **Appoggio (0,4 s + 1 s):** siediti piano, senza lasciarti cadere, e riparti.

8–12 ripetizioni, circa 7 s l'una, con la discesa più lenta della salita. Lavora glutei, quadricipiti e muscoli della schiena, con la sedia che dà un punto di arrivo sicuro e una profondità costante.

```gesto
preset: male
equipment:
  - {id: sedia, kind: chair}
poses:
  seduto: {hip: 130, knee: 97, ankle: 10, trunk: 20, shoulder: 125, forearm: 85, hand: open}
  stacco: {hip: 130, knee: 97, ankle: 10, trunk: 20, shoulder: 125, forearm: 85, hand: open, lift: [seat]}
  meta: {hip: 85, knee: 60, ankle: 14, trunk: 15, shoulder: 110, forearm: 85, hand: open, lift: [seat]}
  in_piedi: {shoulder: 90, forearm: 85, hand: open, lift: [seat]}
phases:
  - {from: seduto, to: stacco, kind: concentric}
  - {from: stacco, to: meta, kind: concentric}
  - {from: meta, to: in_piedi, kind: concentric}
  - {hold: in_piedi}
  - {from: in_piedi, to: meta, kind: eccentric}
  - {from: meta, to: stacco, kind: eccentric}
  - {from: stacco, to: seduto, kind: eccentric}
  - {hold: seduto}
tempo: 0.4-0.8-0.8-1-1.3-1.3-0.4-1
reps: 10
contacts: {foot_l: floor, foot_r: floor, seat: sedia}
```
