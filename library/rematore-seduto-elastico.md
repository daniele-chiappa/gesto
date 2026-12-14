---
type: gesto
title: Rematore seduto con elastico
tags: [esercizio, elastico, forza]
---

# Rematore seduto con elastico

Seduto a terra con le gambe tese davanti, ginocchia appena morbide e punte in su. Passa l'elastico sotto la pianta dei piedi e tieni un capo per mano, presa neutra con i pollici in alto, braccia tese verso i piedi. Busto dritto, schiena neutra, l'elastico già un poco in tensione.

- **Tirata (1 s):** porta le mani verso l'addome piegando i gomiti e tenendoli vicino ai fianchi, spalle basse e scapole che si avvicinano.
- **Tenuta (1 s):** fermo con le mani all'addome, busto dritto, senza inclinarti indietro.
- **Ritorno (2 s):** distendi le braccia piano verso i piedi senza lasciare andare l'elastico.

10–15 ripetizioni, tempo 1-1-2. Lavora dorsali, romboidi e bicipiti, con gli erettori della colonna che tengono il busto.

```gesto
preset: male
equipment:
  - {id: elastico, kind: band, anchor: feet, force: 5, rest: 0.35}
poses:
  avanti: {hip: {flexion: 95, abduction: 4}, knee: 8, trunk: 5, shoulder: 75, forearm: 0}
  tirato: {hip: {flexion: 90, abduction: 4}, knee: 8, shoulder: -30, elbow: 118, forearm: 0}
phases:
  - {from: avanti, to: tirato, kind: concentric}
  - {hold: tirato}
  - {from: tirato, to: avanti, kind: eccentric}
tempo: 1-1-2
reps: 12
contacts: {seat: floor, heel_l: floor, heel_r: floor, hand_l: elastico, hand_r: elastico}
muscles: {medial_hamstrings: 0.05, biceps_femoris: 0.05, gluteus_maximus: 0.05, adductors: 0}
```
