---
type: gesto
title: Curl per i bicipiti alle cinghie (TRX)
tags: [esercizio, trx, forza]
---

# Curl per i bicipiti alle cinghie (TRX)

Di fronte all'ancoraggio, una maniglia per mano con i palmi rivolti verso l'alto. Talloni a terra e punte in su, corpo dritto e inclinato all'indietro, braccia tese in avanti verso l'ancoraggio. Più ti inclini, più è difficile: comincia con poca inclinazione e aumentala quando il movimento è pulito.

- **Piegata (2 s):** piega i gomiti portando le mani verso la fronte; i gomiti restano alti e fermi, puntati verso l'ancoraggio, e il corpo sale restando rigido.
- **Tenuta (1 s):** in alto, mani vicino alla fronte, senza cedere con il bacino.
- **Ritorno (2 s):** distendi le braccia piano fino a tornare inclinato.

8–12 ripetizioni, tempo 2-1-2. Lavora i flessori del gomito (bicipite, brachiale, brachioradiale) e gli avambracci; addome e glutei tengono il corpo in linea.

```gesto
preset: male
equipment:
  - {id: trx, kind: suspension, anchor: front, height: 2.7, length: 1.3}
poses:
  low: {body: {pitch: -50}, shoulder: 115, forearm: -80, ankle: -10}
  high: {body: {pitch: -27}, shoulder: 105, elbow: 128, forearm: -80, ankle: 5}
phases:
  - {from: low, to: high, kind: concentric}
  - {hold: high}
  - {from: high, to: low, kind: eccentric}
tempo: 2-1-2
reps: 10
contacts: {heel_l: floor, heel_r: floor, hand_l: trx, hand_r: trx}
```
