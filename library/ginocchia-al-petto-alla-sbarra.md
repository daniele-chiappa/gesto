---
type: gesto
title: Ginocchia al petto alla sbarra
tags: [esercizio, sbarra, forza]
---

# Ginocchia al petto alla sbarra

Appeso alla sbarra a braccia tese, mani alla larghezza delle spalle e palmi in avanti, piedi staccati da terra. Il corpo è fermo e dritto sotto la sbarra; prima di partire smorza ogni oscillazione.

- **Salita (2 s):** porta le ginocchia verso il petto piegando anche e ginocchia, e arrotola il bacino verso l'alto alla fine del movimento; le braccia restano tese.
- **Tenuta (1 s):** ginocchia all'altezza del petto, addome contratto.
- **Discesa (2 s):** distendi le gambe piano fino a tornare appeso, senza slanciarle.
- **Pausa (1 s):** fermo in basso, corpo dritto, poi riparti senza sfruttare il dondolio.

6–12 ripetizioni, tempo 2-1-2-1. Lavora il retto dell'addome e gli obliqui, i flessori dell'anca e la presa.

```gesto
preset: male
equipment:
  - {id: sbarra, kind: pullup_bar, height: 2.3}
poses:
  appeso: {shoulder: 180, forearm: 85}
  su: {shoulder: 180, forearm: 85, hip: 125, knee: 120, ankle: -20, trunk: 30}
phases:
  - {from: appeso, to: su, kind: concentric}
  - {hold: su}
  - {from: su, to: appeso, kind: eccentric}
  - {hold: appeso}
tempo: 2-1-2-1
reps: 8
contacts: {hand_l: sbarra, hand_r: sbarra}
muscles:
  triceps_brachii: 0.1
```
