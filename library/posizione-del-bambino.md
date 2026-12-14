---
type: gesto
title: Posizione del bambino
tags: [esercizio, tappetino, mobilita]
---

# Posizione del bambino

In quadrupedia sul tappetino: ginocchia sotto le anche, mani appoggiate poco più avanti delle spalle, dorso dei piedi a terra. Le mani restano ferme per tutto l'esercizio: è il bacino che va indietro.

- **Discesa (3 s):** porta i glutei verso i talloni, il petto scende verso le cosce, le braccia restano distese in avanti e la fronte si appoggia al tappetino.
- **Tenuta (5 s):** resta giù con la fronte appoggiata, respira lentamente e allunga le mani lontano per sentire l'allungamento della schiena e dei fianchi.
- **Risalita (3 s):** spingi leggermente sulle mani e torna in quadrupedia con la schiena neutra.

5 ripetizioni, tempo 3-5-3; in alternativa una sola tenuta più lunga, 20–30 s. Allunga la schiena, i glutei e le spalle; utile come defaticamento o fra un esercizio e l'altro.

```gesto
preset: male
poses:
  quad: {lift: [head], body: {pitch: 77}, hip: {flexion: 78, abduction: -7}, knee: 97, ankle: -50, shoulder: {flexion: 99, abduction: -6}, elbow: 18, forearm: 90, wrist: {flexion: -50, deviation: 5}}
  child: {body: {pitch: 88}, trunk: 16, neck: 20, hip: {flexion: 134, abduction: -7}, knee: 145, ankle: -50, shoulder: {flexion: 178, abduction: -6}, elbow: 3, forearm: 90, wrist: {flexion: -14, deviation: 2}}
phases:
  - {from: quad, to: child, kind: eccentric}
  - {hold: child, seconds: 5}
  - {from: child, to: quad, kind: concentric}
tempo: 3-5-3
reps: 5
contacts: {hand_l: floor, hand_r: floor, knee_l: floor, knee_r: floor, head: floor}
```
