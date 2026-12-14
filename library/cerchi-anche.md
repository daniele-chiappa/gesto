---
type: gesto
title: Cerchi con le anche
tags: [esercizio, corpo-libero, riscaldamento]
---

# Cerchi con le anche

In piedi, piedi un po' più larghi delle anche e ben appoggiati, ginocchia morbide, mani sui fianchi. Le spalle restano più o meno sopra i piedi: è il bacino a disegnare il cerchio, il busto lo accompagna appena.

- **Avanti (1 s):** spingi il bacino in avanti, il busto va leggermente indietro.
- **Destra (1 s):** porta il bacino a destra, il busto si inclina un poco a sinistra.
- **Dietro (1 s):** porta il bacino indietro, il busto va leggermente in avanti.
- **Sinistra (1 s):** porta il bacino a sinistra, il busto si inclina un poco a destra, poi torna avanti e prosegui senza fermarti.

5–10 cerchi in un senso, poi altrettanti nell'altro, ampliandoli piano piano. Mobilizza anche e zona lombare e attiva in modo leggero adduttori, medio gluteo e addome.

```gesto
preset: male
poses:
  avanti: {hip: -10, knee: 8, ankle: 5}
  destra: {hip_l: {abduction: 8}, hip_r: {abduction: -8}, trunk: {lateral: -8}, knee: 8, ankle: 5}
  dietro: {hip: 15, knee: 8, ankle: 5}
  sinistra: {hip_l: {abduction: -8}, hip_r: {abduction: 8}, trunk: {lateral: 8}, knee: 8, ankle: 5}
phases:
  - {from: avanti, to: destra, kind: concentric}
  - {from: destra, to: dietro, kind: concentric}
  - {from: dietro, to: sinistra, kind: concentric}
  - {from: sinistra, to: avanti, kind: concentric}
tempo: 1-1-1-1
reps: 5
contacts: {foot_l: floor, foot_r: floor, hand_l: hip_l, hand_r: hip_r}
```
