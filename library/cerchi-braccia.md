---
type: gesto
title: Cerchi con le braccia
tags: [esercizio, corpo-libero, riscaldamento]
---

# Cerchi con le braccia

In piedi, piedi alla larghezza delle anche, braccia tese e aperte di lato all'altezza delle spalle, un po' in avanti rispetto alla linea del busto. Spalle basse e rilassate, addome attivo, il busto resta fermo: si muovono solo le braccia.

- **Cerchio (2 s):** con le braccia tese disegna un cerchio medio: le mani salgono, vanno in avanti, scendono e tornano indietro fino alla linea delle spalle, poi risalgono. Il movimento è fluido e continuo, senza strappi.

10 cerchi in avanti, poi 10 nello stesso modo all'indietro; si può cominciare con cerchi piccoli e allargarli poco a poco. Scalda la spalla e attiva deltoidi, trapezio superiore e dentato anteriore.

```gesto
preset: male
poses:
  su: {shoulder: {flexion: 128, abduction: 65}}
  su_avanti: {shoulder: {flexion: 110, abduction: 58}}
  avanti: {shoulder: {flexion: 90, abduction: 55}}
  giu_avanti: {shoulder: {flexion: 70, abduction: 58}}
  giu: {shoulder: {flexion: 52, abduction: 65}}
  giu_dietro: {shoulder: {flexion: 41, abduction: 76}}
  dietro: {shoulder: {flexion: 90, abduction: 85}}
  su_dietro: {shoulder: {flexion: 139, abduction: 76}}
phases:
  - {from: su, to: su_avanti, kind: eccentric}
  - {from: su_avanti, to: avanti, kind: eccentric}
  - {from: avanti, to: giu_avanti, kind: eccentric}
  - {from: giu_avanti, to: giu, kind: eccentric}
  - {from: giu, to: giu_dietro, kind: concentric}
  - {from: giu_dietro, to: dietro, kind: concentric}
  - {from: dietro, to: su_dietro, kind: concentric}
  - {from: su_dietro, to: su, kind: concentric}
tempo: 0.25-0.25-0.25-0.25-0.25-0.25-0.25-0.25
reps: 10
contacts: {foot_l: floor, foot_r: floor}
```
