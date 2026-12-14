---
type: gesto
title: Gatto-mucca
tags: [esercizio, corpo-libero, mobilita]
---

# Gatto-mucca

In quadrupedia: mani a terra sotto le spalle, ginocchia sotto le anche, dorso dei piedi appoggiato, schiena neutra. Il movimento parte dal bacino e sale lungo la colonna fino alla testa, lento e senza forzare.

- **Gatto (2 s):** espira, arrotonda la schiena verso l'alto, porta il bacino in dentro e il mento verso il petto.
- **Tenuta (1 s):** schiena arrotondata, spingi il pavimento lontano con le mani.
- **Mucca (3 s):** inspira, lascia scendere la pancia, inarca la schiena e porta lo sguardo in avanti.
- **Tenuta (1 s):** schiena inarcata, spalle lontane dalle orecchie.
- **Ritorno (2 s):** torna alla schiena neutra.

8–10 cicli, tempo 2-1-3-1-2, seguendo il respiro. Mobilizza la colonna, dal bacino al collo; utile come riscaldamento.

```gesto
preset: male
poses:
  quad: {body: {pitch: 72.4}, hip: {flexion: 80, abduction: -7}, knee: 104, ankle: -50, shoulder: {flexion: 71, abduction: -6}, elbow: 30, forearm: 90, wrist: {flexion: -60, deviation: -1}}
  cat: {body: {pitch: 58}, trunk: 19, neck: 40, hip: {flexion: 67, abduction: -7}, knee: 109, ankle: -50, shoulder: {flexion: 86, abduction: -6}, elbow: 8, forearm: 90, wrist: {flexion: -68, deviation: -1}}
  cow: {body: {pitch: 83}, trunk: -14, neck: -40, hip: {flexion: 91, abduction: -7}, knee: 104, ankle: -50, shoulder: {flexion: 64, abduction: -6}, elbow: 40, forearm: 90, wrist: {flexion: -58, deviation: 1}}
phases:
  - {from: quad, to: cat, kind: concentric}
  - {hold: cat}
  - {from: cat, to: cow, kind: concentric}
  - {hold: cow}
  - {from: cow, to: quad, kind: concentric}
tempo: 2-1-3-1-2
reps: 8
contacts: {hand_l: floor, hand_r: floor, knee_l: floor, knee_r: floor}
```
