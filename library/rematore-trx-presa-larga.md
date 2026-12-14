---
type: gesto
title: Rematore alle cinghie a presa larga (TRX)
tags: [esercizio, trx, forza]
---

# Rematore alle cinghie a presa larga (TRX)

Di fronte all'ancoraggio, una maniglia per mano con i palmi rivolti verso i piedi (presa prona). Talloni a terra e punte in su, corpo dritto dalla testa ai talloni, inclinato all'indietro di circa 30°, braccia tese verso l'ancoraggio.

- **Tirata (2 s):** piega i gomiti portandoli in fuori, all'altezza delle spalle, e avvicina il petto alle maniglie; il corpo resta rigido.
- **Tenuta (1 s):** in alto, gomiti larghi, stringi le scapole senza alzare le spalle.
- **Ritorno (2 s):** distendi le braccia piano e torna inclinato.

8–12 ripetizioni, tempo 2-1-2. Rispetto al rematore a presa neutra sposta il lavoro sul deltoide posteriore e sulla parte alta della schiena (romboidi, trapezio medio).

```gesto
preset: male
equipment:
  - {id: trx, kind: suspension, anchor: front, height: 2.0, length: 1.3}
poses:
  low: {body: {pitch: -30}, shoulder: 95, forearm: 85, ankle: -10}
  high: {body: {pitch: -8}, shoulder: {flexion: 0, abduction: 78, rotation: 15}, elbow: 75, forearm: 0, ankle: 0}
phases:
  - {from: low, to: high, kind: concentric}
  - {hold: high}
  - {from: high, to: low, kind: eccentric}
tempo: 2-1-2
reps: 10
contacts: {heel_l: floor, heel_r: floor, hand_l: trx, hand_r: trx}
muscles:
  rhomboids: {concentric: 0.5, isometric: 0.45, eccentric: 0.35}
  trapezius_middle: {concentric: 0.5, isometric: 0.45, eccentric: 0.35}
  deltoid_posterior: {concentric: 0.55, isometric: 0.4, eccentric: 0.4}
  elbow_flexors: {concentric: 0.3, isometric: 0.25, eccentric: 0.2}
```
