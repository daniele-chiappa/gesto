---
type: gesto
title: Mobilità del collo
tags: [esercizio, corpo-libero, mobilita]
---

# Mobilità del collo

In piedi (va bene anche da seduti), piedi alla larghezza delle anche, braccia rilassate lungo i fianchi, spalle basse. Si parte con la testa dritta e lo sguardo avanti. Ogni movimento è lento e si ferma dove la tensione è ancora comoda, senza molleggiare.

- **Flessione (2 s + 2 s):** porta il mento verso lo sterno, poi torna al centro.
- **Estensione (2 s + 2 s):** guarda in alto portando la testa indietro senza schiacciare la nuca, poi torna al centro.
- **Inclinazione a destra e a sinistra (2 s + 2 s per lato):** avvicina l'orecchio alla spalla senza alzarla, poi torna al centro.
- **Rotazione a destra e a sinistra (2 s + 2 s per lato):** gira la testa come per guardare oltre la spalla, mento all'altezza di sempre, poi torna al centro.

3 giri completi, tempo 2 s all'andata e 2 s al ritorno. Mobilizza il tratto cervicale e scioglie trapezio superiore e muscoli laterali del collo.

```gesto
preset: male
poses:
  centro: {}
  flessione: {neck: {flexion: 40}}
  estensione: {neck: {flexion: -35}}
  inclinazione_dx: {neck: {lateral: 30}}
  inclinazione_sx: {neck: {lateral: -30}}
  rotazione_dx: {neck: {rotation: 60}}
  rotazione_sx: {neck: {rotation: -60}}
phases:
  - {from: centro, to: flessione, kind: concentric}
  - {from: flessione, to: centro, kind: eccentric}
  - {from: centro, to: estensione, kind: concentric}
  - {from: estensione, to: centro, kind: eccentric}
  - {from: centro, to: inclinazione_dx, kind: concentric}
  - {from: inclinazione_dx, to: centro, kind: eccentric}
  - {from: centro, to: inclinazione_sx, kind: concentric}
  - {from: inclinazione_sx, to: centro, kind: eccentric}
  - {from: centro, to: rotazione_dx, kind: concentric}
  - {from: rotazione_dx, to: centro, kind: eccentric}
  - {from: centro, to: rotazione_sx, kind: concentric}
  - {from: rotazione_sx, to: centro, kind: eccentric}
tempo: 2-2-2-2-2-2-2-2-2-2-2-2
reps: 3
contacts: {foot_l: floor, foot_r: floor}
```
