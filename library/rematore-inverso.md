---
type: gesto
title: Rematore inverso alla sbarra
tags: [esercizio, sbarra, forza]
---

# Rematore inverso alla sbarra

Sbarra bassa, all'altezza dei fianchi. Mettiti sotto la sbarra a pancia in su e afferrala con le mani poco più larghe delle spalle, palmi verso i piedi. Talloni a terra e gambe distese: il corpo è dritto come una tavola dalla testa ai talloni, appeso alle braccia tese.

- **Tirata (2 s):** porta il petto alla sbarra piegando i gomiti, che si aprono di circa 45° dal busto; il corpo sale in blocco, ruotando sui talloni, senza far cadere il bacino.
- **Tenuta (1 s):** con il petto vicino alla sbarra, stringi le scapole.
- **Discesa (2 s):** distendi le braccia piano fino a tornare appeso, corpo sempre in linea.

6–12 ripetizioni, tempo 2-1-2. Più il corpo è orizzontale, più è difficile: per facilitarlo usa una sbarra più alta o piega le ginocchia. Lavora la parte alta della schiena (gran dorsale, grande rotondo, romboidi), il deltoide posteriore e i flessori del gomito.

```gesto
preset: male
equipment:
  - {id: sbarra, kind: pullup_bar, height: 1.0}
poses:
  basso: {body: {pitch: -72}, shoulder: 75, forearm: 85, ankle: -5}
  alto: {body: {pitch: -60}, shoulder: {flexion: 22, abduction: 32, rotation: 24}, elbow: 115, forearm: 85, ankle: -6}
phases:
  - {from: basso, to: alto, kind: concentric}
  - {hold: alto}
  - {from: alto, to: basso, kind: eccentric}
tempo: 2-1-2
reps: 8
contacts: {heel_l: floor, heel_r: floor, hand_l: sbarra, hand_r: sbarra}
muscles:
  triceps_brachii: 0.15
```
