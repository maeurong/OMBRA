# 08 — Il secondo modo di `[verifica_ombra]`: che cosa vede e quanto costa

Ticket: maeurong/OMBRA#75, «Il controllo del Motore: quale errore d'azimut la verifica può
vedere», sulla mappa #29. La domanda nasce da maeurong/OMBRA#71, «La verifica dell'ombra sulle
Corse estive: cosa conta come ombra», che ha lasciato il secondo modo nel Giornale come numero,
senza bandiera.
Ricerche d'ingresso: nessuna di quelle in `index.md` tratta l'ombra del Motore.

**Fonti.** Codice di OMBRA al commit `b4aca6c61fdba04b39c476dc1f0542553592c00b` (ramo della PR #69),
estratto con `git archive`, con la strumentazione descritta in fondo. Ogni `src/…` senza altra
indicazione è relativo a quel commit. Misure del 22 e 23 dicembre 2026, `cargo` in release su
macOS arm64.

**Da `b4aca6c` a `85b746b`**, l'ultimo commit della PR #69, il secondo modo cambia per una sola
guardia (`0e88ca1`, `src/corsa.rs:1469` a `85b746b`). `verso_geometrico` non misura più una coppia la
cui ombra attesa supera righe più colonne della finestra divise per 0,65. La finestra si allarga
oltre l'impronta di 1,15 volte l'ombra attesa più una cella, fermandosi al bordo della Griglia
(`src/corsa.rs:1856-1868` a `85b746b`): se la Griglia non la taglia, la guardia non scatta mai.
`[INF]` dal codice; sul banco non l'ho rimisurata. Le quattro Corse di Bastia rifatte a `85b746b`
danno lo stesso secondo modo di `b4aca6c`: 20 coppie e 2,0° d'estate, 26 coppie e 2,5° d'inverno,
in tutti e due gli Scenari. `[M]`

Tag: `[V]` letto nel codice · `[M]` misurato con comando · `[INF]` inferenza. I numeri di questa
ricerca sono tutti `[M]`, salvo dove è segnato altro.

**In breve.** Con lo stimatore attuale e una soglia unica di 9°, la più bassa che non dà falsi
allarmi sul banco ed è pari al suo rumore massimo, l'errore d'azimut minimo che si vede nel 95%
delle coppie è 20° sotto le 5 celle, 15° fra 5 e 40 celle e 10° oltre le 40. Soglie diverse per
fascia lo portano a 5° oltre le 20 celle e a 7,5° fra 12 e 20, ma ogni soglia sta a 0–1° dal rumore
massimo della sua fascia.

---

## Che cosa ho misurato

**L'errore cercato.** È l'errore b: l'azimut del sole sbagliato di δ dentro il Motore
(`src/motore.rs:248`), mentre la geometria, la lunghezza attesa e il filtro di lunghezza restano al
sole vero. Ho provato δ = 0, ±2,5, ±5, ±7,5, ±10, ±15, ±20 e ±30°. L'errore a, quello dalla parte
della geometria, non è stato misurato.

**Le fasce.** L è la lunghezza attesa dell'ombra in celle, h / tan(altezza solare) / passo, la stessa
che il secondo modo confronta con l'ombra del Motore. Le fasce sono [4,5), [5,6), [6,8), [8,12),
[12,20), [20,40) e [40,70].

**Il banco.** Un modulo di test aggiunto a `src/corsa.rs` prende una coppia (forma, altezza
dell'edificio, passo, altezza solare, azimut), calcola l'ombra del Motore con l'azimut sbagliato di δ
e ne ricava tre stime del verso. Le forme sono unioni di rettangoli in celle: rettangoli, L, L
asimmetriche, T, U, Z, corti e una forma in due pezzi. Le altezze sono 3, 6, 10, 20 e 40 m, il passo
1 e 2 m, l'altezza solare da 10 a 75° ogni 5°. Un *edificio* del banco è una terna (forma, altezza,
passo): 4.300 in tutto. Le 430 forme sono quelle del banco con cui, durante #71, è stato scelto lo
stimatore per allineamento, descritto nella nota del Giornale (`src/corsa.rs:1099-1119` a
`85b746b`); da qui in poi lo chiamo *il banco di #71*. Il banco è girato in due configurazioni.

- Il *banco della potenza* usa 167 forme su 430: tutti i 20 rettangoli, tutte le 8 L asimmetriche,
  la forma in due pezzi, circa un terzo delle L, T, U, Z e corti, e le forme dei casi peggiori
  noti. Prende un azimut ogni 15°, sui punti della griglia di 5° del banco di #71, con uno
  sfalsamento che cambia con altezza, passo e altezza solare; prova tutti i 15 errori. Sono
  368.736 coppie, in 10.077 s.
- Il *banco del rumore* usa tutte le 430 forme, un azimut ogni 5° e il solo errore zero. Sono
  2.848.320 coppie, in 4.988 s. Rumore e falsi allarmi vengono da qui; la potenza dal banco della
  potenza.

**Le Corse.** Ho rifatto con l'errore b, ai 15 valori di δ, le quattro Corse di Bastia (due Scenari
per due Periodi, sul file EPW di Perugia) e le 117 posizioni di `temp_rumore_reale` per due mesi,
con una riga per coppia verificata: 3.570 Corse in tutto. `temp_rumore_reale` è un test usato durante #71 e non
entrato nel repository: mette un Edificio basso in 117 posizioni attorno a uno alto. Con l'errore b
le 117 posizioni sono misurate qui per la prima volta.

**Le misure confrontate.** Ogni misura è uno stimatore più un criterio che decide quali coppie
guardare.

| misura | stimatore | coppie guardate |
|---|---|---|
| A20 | allineamento (`verso_geometrico`, `src/corsa.rs:1441`) | N ≥ 20, il criterio attuale |
| A0, A30 | allineamento | N ≥ 0, N ≥ 30 |
| AL6, AL8, AL12 | allineamento | N ≥ 0 e L ≥ 6, 8, 12 celle |
| C6 | angolo fra i centri, lo stimatore scartato durante #71 | centri distanti almeno 6 celle, il criterio precedente |
| C20 | angolo fra i centri | N ≥ 20 |
| V20 | leva (nuovo) | N ≥ 20 |

N è il disaccordo, in celle, che l'ombra geometrica aggiunge quando la si gira di 12°
(`CELLE_PER_IL_VERSO`, `src/corsa.rs:1405`). Dipende dalla sola geometria, quindi è lo stesso a ogni
errore. La leva è lo spostamento laterale del baricentro dell'ombra del Motore rispetto a quello
dell'ombra geometrica, diviso per la distanza media dell'ombra oltre l'impronta. Come terzo
candidato è il più economico che ho trovato: riusa le due ombre già calcolate e non chiede una
distanza minima fra i centri.

## Verifiche fatte prima dei giri lunghi

Tutte superate. Le elenco perché ogni numero già noto doveva tornare prima di fidarsi del resto.

1. Il banco a errore zero su sei forme, ogni 5°, riproduce il banco di #71 forma per forma. Per
   N ≥ 0, 2, 4, 6, 8, 10, 12, 16, 20 e 30 tornano il numero di coppie, il massimo e i superamenti
   di 6, 8, 10 e 12°; per N ≥ 0, numero e massimo per fascia di L.
2. I casi singoli noti tornano: centri 12,49, 16,06 e 17,63°; allineamento 8,5° con N 93,87, 9,0°
   con N 26,51 e 9,0° con N 26,71.
3. Bastia, per gli 11 errori già provati durante #71 (0, ±5, ±10, ±15, ±20, ±30): il numero di coppie
   e il massimo del secondo modo, nelle quattro Corse, coincidono con quelle misure; la nota del
   Giornale riporta quelle dello stato di fatto (`src/corsa.rs:1122-1128` a `85b746b`). Per ±2,5
   e ±7,5 non c'è riferimento.
4. Le 234 righe del Giornale delle posizioni a errore zero coincidono con le misure di #71.
5. Su tutte le 3.570 Corse, le coppie scritte riproducono il numero di coppie e il massimo del
   secondo modo riportati dal Giornale.
6. Il banco del rumore riproduce il banco di #71, con lo stesso confronto del punto 1, su tutte le
   430 forme.
7. Le 368.736 coppie a errore zero del banco della potenza sono identiche, bit per bit, alle coppie
   con la stessa chiave del banco del rumore.

## 1. Il rumore senza errore, per fascia

Allineamento con il criterio attuale (A20), banco del rumore. La copertura è la quota delle coppie
della fascia che il secondo modo guarda; le altre restano fuori qualunque sia l'errore.

| fascia | coppie | guardate | p50 | p95 | p99 | max |
|---|---|---|---|---|---|---|
| [4,5) | 216.720 | 49,2% | 2,5 | 8,0 | 8,5 | 8,5 |
| [5,6) | 309.600 | 70,8% | 2,5 | 5,0 | 6,0 | 7,5 |
| [6,8) | 278.640 | 89,1% | 2,0 | 4,0 | 5,0 | 6,0 |
| [8,12) | 619.200 | 98,6% | 1,5 | 3,0 | 3,5 | 9,0 |
| [12,20) | 495.360 | 100,0% | 1,0 | 1,5 | 2,0 | 3,5 |
| [20,40) | 619.200 | 100,0% | 0,5 | 1,0 | 1,5 | 1,5 |
| [40,70] | 309.600 | 100,0% | 0,0 | 0,5 | 0,5 | 1,0 |

Due massimi vanno guardati da vicino, perché da essi dipendono le soglie.

- **Il 9,0° di [8,12) viene da sei coppie soltanto**, tutte delle due forme peggiori già note nel
  banco di #71: `rett 5x100` e `Lasim 100x10 braccio 2`, a 20 m con passo 1 e a 40 m con passo 2 (la
  stessa geometria in celle). L'altezza solare è 65°, L 9,33, N fra 26,5 e 26,7, appena sopra il
  criterio. Senza quelle sei coppie, nessuna coppia della fascia supera 6,0°.
- **L'8,5° di [4,5) non dipende dalla forma.** Le 2.168 coppie a 8,5° stanno tutte a tre lunghezze
  precise (L 4,28 con il sole a 35°, 4,20 a 55°, 4,195 a 50°) e attraversano tutte le famiglie: anche
  un quadrato 30 × 30 dà −8,5° a 35°, a quattro azimut distanti 90° l'uno dall'altro. Lo leggo come
  la discretizzazione dell'ombra in celle a quella lunghezza e a quegli azimut, non come la geometria
  dell'edificio. `[INF]`

Per famiglia, A20 ha p95 fra 3,0 e 3,5° e massimo 8,5° in L, T, U, Z e corti, 9,0° in rettangoli e
L asimmetriche, 3,0° nella forma in due pezzi (che conta 6.624 coppie). Le famiglie concordano, salvo
le due forme del 9,0°.

## 2. L'errore minimo visibile, per fascia e soglia

Stimatore attuale (A20). In ogni casella, l'errore minimo visibile nel 95% delle coppie guardate,
con il segno peggiore, e fra parentesi i falsi allarmi per coppia senza errore. «0 su n» vuol dire
nessun falso allarme su n coppie; il limite superiore al 95% è 3/n: 0,0028% in [4,5), 0,0014% in
[5,6), 0,0012% in [6,8), 0,0005% in [8,12), 0,0006% in [12,20), 0,0005% in [20,40), 0,001% in
[40,70].

| fascia | soglia 6 | soglia 8 | soglia 9 | soglia 10 | soglia 12 |
|---|---|---|---|---|---|
| [4,5) | 15° (8,30%) | 20° (2,03%) | 20° (0 su 106.703) | 20° (0) | 20° (0) |
| [5,6) | 15° (0,36%) | 15° (0 su 219.156) | 15° (0) | 20° (0) | 20° (0) |
| [6,8) | 10° (0 su 248.205) | 15° (0) | 15° (0) | 15° (0) | 20° (0) |
| [8,12) | 10° (6 su 610.359) | 15° (6 su 610.359) | 15° (0) | 15° (0) | 20° (0) |
| [12,20) | 10° (0 su 495.352) | 10° (0) | 15° (0) | 15° (0) | 15° (0) |
| [20,40) | 7,5° (0 su 619.200) | 10° (0) | 15° (0) | 15° (0) | 15° (0) |
| [40,70] | 7,5° (0 su 309.600) | 10° (0) | 10° (0) | 15° (0) | 15° (0) |

Gli intervalli bootstrap delle quote non nulle sono stretti: 8,30% [8,0–8,5] e 2,03% [1,9–2,1] in
[4,5), 0,36% [0,3–0,4] in [5,6).

**La griglia degli errori salta da 10 a 15°**, quindi un «15» vuol dire «fra 10 e 15». Al punto di
griglia che precede il minimo, la quota rilevata è:

| fascia | soglia 6 | soglia 9 |
|---|---|---|
| [4,5) | 10°: 78,8% | 15°: 84,0% |
| [5,6) | 10°: 79,1% | 10°: 44,6% |
| [6,8) | 7,5°: 61,4% | 10°: 62,6% |
| [8,12) | 7,5°: 63,2% | 10°: 52,4% |
| [12,20) | 7,5°: 90,3% | 10°: 65,6% |
| [20,40) | 5°: 0,0% | 10°: 87,4% |
| [40,70] | 5°: 0,0% | 7,5°: 0,0% |

**Nelle ombre lunghe la soglia è l'errore.** Oltre le 12 celle il rumore resta sotto i 3,5° e il
guadagno dello stimatore è 1,00: un errore si vede appena sta circa 1° sopra la soglia, e sotto la
soglia non si vede mai. Nelle ombre corte la stima si sparpaglia: a soglia 9 e con un errore di 10°,
in [4,5) la supera solo il 49,1% delle coppie.

**Le soglie più basse senza falsi allarmi**, fascia per fascia, sono le seguenti. Il margine è la
distanza fra soglia e rumore massimo, e lo stimatore procede a passi di 0,5°.

| fascia | soglia | margine | errore visibile al 95% | al punto precedente |
|---|---|---|---|---|
| [4,5) | 9 | 0,5° | 20° | 15°: 84,0% |
| [5,6) | 8 | 0,5° | 15° | 10°: 60,4% |
| [6,8) | 6 | 0° | 10° | 7,5°: 61,4% |
| [8,12) | 9 | 0° | 15° | 10°: 52,4% |
| [12,20) | 4 | 0,5° | 7,5° | 5°: 64,9% |
| [20,40) | 2 | 0,5° | 5° | 2,5°: 60,9% |
| [40,70] | 2 | 1,0° | 5° | 2,5°: 85,2% |

Margine 0° vuol dire che il rumore massimo è pari alla soglia: basta un caso non provato che dia
mezzo grado in più per un falso allarme.

## 3. Il livello di Corsa

**Le Corse non bastano per stimarlo.** Le 238 Corse a errore zero sono 4 Corse distinte per il
secondo modo (vedi i limiti), e con 4 Corse non si stima una probabilità di falso allarme. Ho quindi
usato un modello costruito sul banco, la *Corsa di un edificio*: un edificio del banco visto sotto
12 soli estratti a caso fra i suoi. La probabilità che alzi la bandiera, mediata sui 4.295 edifici
con almeno 12 coppie guardate, è il falso allarme senza errore e la potenza con l'errore (segno
peggiore). Per più edifici uso 1 − (1 − p)^E, come se fossero indipendenti.

| opzione | soglie per fascia | edifici con un falso allarme | falso allarme, 1 edificio | 3 edifici | 10 edifici | errore 2,5° | 5° | 7,5° | 10° | 15° |
|---|---|---|---|---|---|---|---|---|---|---|
| A20 soglia 6 | 6 ovunque | 2.162 su 4.295 | 6,55% | 18,40% | 49,23% | 26,5% | 80,9% | 99,9% | 100% | 100% |
| A20 soglia 8 | 8 ovunque | 779 su 4.295 | 1,51% | 4,46% | 14,11% | 3,8% | 37,4% | 92,5% | 100% | 100% |
| A20 soglia 9 | 9 ovunque | 0 su 4.295 | 0 | 0 | 0 | 0,1% | 21,5% | 71,6% | 100% | 100% |
| A20 soglia 10 | 10 ovunque | 0 su 4.295 | 0 | 0 | 0 | 0,0% | 2,2% | 42,1% | 99,2% | 100% |
| A20 soglia 12 | 12 ovunque | 0 su 4.295 | 0 | 0 | 0 | 0,0% | 0,0% | 6,5% | 44,8% | 100% |
| A20 per fascia | 9/8/6/9/4/2/2 | 0 su 4.295 | 0 | 0 | 0 | 70,5% | 97,2% | 99,9% | 100% | 100% |
| A0 per fascia | —/—/—/9/4/2/2 | 0 su 4.300 | 0 | 0 | 0 | 65,2% | 88,5% | 99,6% | 100% | 100% |
| solo L ≥ 8, soglia 6, N ≥ 0 | —/—/—/6/6/6/6 | 14 su 4.300 | 0,02% | 0,05% | 0,16% | 0,2% | 59,8% | 99,7% | 100% | 100% |
| solo L ≥ 12, soglia 4, N ≥ 0 | —/—/—/—/4/4/4 | 0 su 3.870 | 0 | 0 | 0 | 0,5% | 100% | 100% | 100% | 100% |

«—» vuol dire che la fascia non è guardata. Zero edifici con un falso allarme su 4.295 dà, con la
regola del tre, un limite superiore dello 0,07% per edificio. Nell'ultima riga il modello conta 3.870
edifici, perché 430 non hanno 12 coppie con ombra di almeno 12 celle; nelle Corse vere quegli edifici
verrebbero guardati solo sulle poche ombre lunghe che hanno.

**Le soglie per fascia, provate fuori campione.** Ho scelto le soglie sul solo banco della potenza e
le ho misurate sulle 2.479.584 coppie del banco del rumore che quel banco non conteneva. Per A20 la
scelta è stata 9/8/6/6/4/2/2, con 6° in [8,12) invece di 9°, perché il banco della potenza non
conteneva i soli delle sei coppie a 9,0°. Fuori campione sono comparsi 6 falsi allarmi su 532.993
coppie in [8,12), in 4 edifici su 4.294; nel modello della Corsa di un edificio pesano circa lo
0,002%, perché quegli edifici hanno 1 o 2 soli cattivi su circa 700. Per A0 la scelta è stata
—/—/8/9/4/2/2, e sono comparsi 10 falsi allarmi su 242.550 coppie in [6,8), in 4 edifici su 4.300
(0,01%). Le fasce da 12 celle in su hanno retto in entrambi i casi: 0 falsi allarmi su 1.239.784
coppie.

**Bastia.** Il massimo del secondo modo nelle Corse, con lo stimatore attuale, per errore. I due
Scenari danno gli stessi numeri; fra parentesi le coppie guardate.

| Periodo | −15 | −10 | −7,5 | −5 | −2,5 | 0 | +2,5 | +5 | +7,5 | +10 | +15 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| estate | 17,0 (18) | 13,0 (18) | 10,0 (18) | 8,5 (18) | 6,5 (18) | 2,0 (20) | 4,5 (20) | 7,5 (20) | 9,5 (20) | 10,5 (20) | 18,0 (20) |
| inverno | 18,0 (24) | 12,0 (26) | 9,5 (26) | 6,0 (26) | 4,0 (26) | 2,5 (26) | 4,5 (27) | 7,5 (27) | 8,5 (24) | 12,0 (24) | 17,5 (24) |

Il Giornale verifica 36 coppie d'estate e 34 d'inverno (`coppie_verificate`); il secondo modo
guarda solo quelle con N ≥ 20. Agli errori di ±20 e ±30° il massimo è fra 21,5 e 33,0. Con questi
massimi, le opzioni alzano la bandiera così (Corse con la bandiera su 4):

| opzione | −10 | −7,5 | −5 | −2,5 | 0 | +2,5 | +5 | +7,5 | +10 |
|---|---|---|---|---|---|---|---|---|---|
| A20 soglia 6 | 4 | 4 | 2 | 2 | 0 | 0 | 4 | 4 | 4 |
| A20 soglia 8 | 4 | 4 | 2 | 0 | 0 | 0 | 0 | 4 | 4 |
| A20 soglia 9 | 4 | 4 | 0 | 0 | 0 | 0 | 0 | 2 | 4 |
| A20 soglia 10 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 4 |
| A20 soglia 12 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| A20 per fascia | 4 | 4 | 4 | 4 | 0 | 4 | 4 | 4 | 4 |
| solo L ≥ 12, soglia 4 | 4 | 4 | 4 | 2 | 0 | 2 | 4 | 4 | 4 |
| solo L ≥ 8, soglia 6 | 4 | 4 | 0 | 0 | 0 | 0 | 4 | 4 | 4 |

Da ±15° in su, tutte le opzioni alzano la bandiera in tutte e quattro le Corse. Senza errore, Bastia
sta lontana dalle soglie per fascia: d'estate il massimo è 2,0° in [6,8), 1,0° in [8,12) e in
[12,20), 0,5° in [20,40); d'inverno 2,5° in [8,12), 2,0° in [12,20), 0,5° in [20,40).

**Le 117 posizioni** non hanno nessuna coppia guardata sotto le 8 celle, e senza errore il loro
massimo è 0,0° a gennaio e 1,0° a luglio. A soglia 9 alzano la bandiera in tutte le 234 Corse da
±10° in su e in nessuna a ±7,5°; a soglia 6, a −5° la alza solo uno dei due mesi, a +5° nessuno. Con
le soglie per fascia la alzano a ogni errore da ±2,5° in su, e mai senza errore.

**Il falso allarme atteso se le coppie fossero indipendenti** (il prodotto, sulle coppie di
ciascuna Corsa, dei tassi per fascia del banco) è quasi nullo con il criterio attuale: per Bastia 0,1% a soglia
5 e 0,0% da 6 in su. Sulle 36 e 34 coppie che Bastia verifica a N ≥ 0 (A0) è 21,3% a soglia 6, 3,5%
a 8 e 0,2% a 9. Osservato: il 50% a soglia 6 (Bastia d'estate, massimo 7,5°) e zero dalla soglia 8.
Le quattro Corse non bastano a dire se le coppie siano più o meno indipendenti di così.

## 4. Tre stimatori a confronto

Stesse coppie, stesso banco. Il guadagno è la media della stima con segno divisa per l'errore.

| | allineamento (A20) | angolo fra i centri (C6) | leva (V20) |
|---|---|---|---|
| guadagno, da 2,5 a 30° | 0,98–1,02 | 0,90–0,94 | da 1,75 a 1,17 |
| p95 del rumore, da [4,5) a [40,70] | 8,0 / 5,0 / 4,0 / 3,0 / 1,5 / 1,0 / 0,5 | 7,9 / 6,4 / 5,1 / 3,6 / 2,3 / 1,2 / 0,4 | 39,7 / 28,3 / 19,6 / 9,4 / 3,8 / 1,5 / 0,4 |
| massimo del rumore | 9,0 | 41,4 (in [20,40)) | 75,0 |
| copertura, da [4,5) a [8,12) | 49,2 / 70,8 / 89,1 / 98,6% | 42,4 / 48,2 / 61,2 / 86,5% | come A20 |
| fasce con una soglia ≤ 12° senza falsi allarmi | tutte e sette | solo [40,70], a 10° (errore visibile 20°) | [20,40) a 10° (30°) e [40,70] a 2° (5°) |

Le code lunghe dell'angolo fra i centri stanno nelle L: il massimo è 36,2° nelle L e 41,4° nelle L
asimmetriche, contro 7,9° nelle corti e nei rettangoli. La leva amplifica gli errori piccoli più di
quelli grandi, quindi una sua soglia non corrisponde a un errore fisso. Su questo banco
l'allineamento non perde in nessuna fascia contro gli altri due.

## 5. Il criterio di misurabilità

Stesso stimatore (allineamento), criteri diversi.

| criterio | copertura [4,5) / [5,6) / [6,8) / [8,12) | rumore massimo [4,5) / [5,6) / [6,8) / [8,12) | che cosa cambia rispetto a N ≥ 20 |
|---|---|---|---|
| N ≥ 0 | 96,3 / 99,5 / 100 / 100% | 17,5 / 14,0 / 15,0 / 9,0 | guarda quasi tutto, ma sotto le 8 celle nessuna soglia fino a 12° è senza falsi allarmi: in [4,5) restano 22 su 208.604 a soglia 12 |
| N ≥ 20 | 49,2 / 70,8 / 89,1 / 98,6% | 8,5 / 7,5 / 6,0 / 9,0 | il riferimento |
| N ≥ 30 | 33,7 / 53,1 / 74,0 / 94,2% | 8,5 / 7,5 / 5,5 / 5,0 | esclude le sei coppie a 9,0°: in [8,12) basta la soglia 5 (errore visibile 10° invece di 15°); costa 15–18 punti di copertura sotto le 8 celle |
| L ≥ 8, 12 (N ≥ 0) | 0 sotto la soglia di L, 100% sopra | come N ≥ 0 sopra la soglia di L | rinuncia alle ombre corte; da 12 celle in su il rumore massimo è 3,5° anche senza criterio su N |

Da 12 celle in su i criteri quasi coincidono: N ≥ 20 guarda il 100,0% delle coppie, N ≥ 30 il 99,9%,
e il rumore massimo è 3,5° con tutti e tre, N ≥ 0 compreso.

## Le opzioni, con i loro numeri

Le elenco senza sceglierne una. Gli errori visibili sono al 95% delle coppie guardate, i falsi
allarmi sono quelli del banco.

1. **Nessuna bandiera sul secondo modo**, come oggi. Il secondo modo resta nel Giornale. Quanto
   dell'errore b veda il primo modo non l'ho misurato.
2. **Soglia unica 9°, criterio attuale.** Nessun falso allarme sul banco, con margine 0°. Errore
   visibile 20° sotto le 5 celle, 15° fra 5 e 40, 10° oltre le 40. Corsa di un edificio: 21,5% a 5°,
   71,6% a 7,5°, 100% a 10°. Bastia: bandiera a ±10° in tutte le Corse, a ±5° in nessuna.
3. **Soglia unica 10°.** Margine 1°. Errore visibile 20° sotto le 6 celle, 15° sopra. Corsa di un
   edificio: 42,1% a 7,5°, 99,2% a 10°.
4. **Soglia unica 8°.** Errore visibile un passo più in basso nelle fasce lunghe, ma un falso allarme
   in 779 edifici su 4.295: 1,51% per una Corsa di un edificio, 14,11% per dieci.
5. **Soglie per fascia, 9/8/6/9/4/2/2.** Nessun falso allarme sul banco, per costruzione; margini fra
   0 e 1°. Corsa di un edificio: 70,5% a 2,5°, 97,2% a 5°. Bastia e posizioni: bandiera a ogni
   errore da ±2,5°. Quando sono state scelte su un campione più piccolo, hanno sbagliato la fascia
   [8,12).
6. **Solo ombre lunghe, L ≥ 12 a soglia 4, ogni N.** Nessun falso allarme sul banco su 1.424.160
   coppie, margine 0,5°. Errore visibile 7,5° fra 12 e 40 celle, 5° oltre le 40. Corsa di un
   edificio: 100% a 5°, 0,5% a 2,5°. Le ombre sotto le 12 celle non sono guardate affatto: in un
   Progetto con edifici bassi o con il sole alto, il secondo modo resta muto.

**Che cosa resta invisibile, in ogni caso.** Le coppie che il criterio non guarda: con N ≥ 20, metà
delle coppie in [4,5) e il 29% in [5,6). E gli errori sotto la soglia della propria fascia, che nelle
ombre lunghe non si vedono mai e nelle corte si vedono a caso.

## Raccomandazione (non decisione)

L'opzione che regge meglio i numeri, letta dal solo banco, è la 6, o una sua variante a soglia 5
(errore visibile 7,5° in tutte e tre le fasce lunghe, margine 1,5°). La ragione: da 12 celle in su
il rumore è piccolo, non dipende dalla forma e il guadagno è 1, quindi la soglia dice da sola quale
errore si vede. È anche l'unica parte delle soglie per fascia che ha retto fuori campione. Sotto le
12 celle il rumore massimo coincide con la soglia che servirebbe, ed è prodotto dalla
discretizzazione dell'ombra (reperto 1): una soglia lì è una scommessa sul fatto che il banco abbia
già trovato il caso peggiore.

È una lettura, non una decisione: la 6 rinuncia a tutte le ombre corte, e il costo di quella rinuncia
dipende dai Progetti che OMBRA dovrà servire, che questa analisi non conosce.

## Assunzioni dichiarate

- **Visibile vuol dire |stima| > soglia**, in senso stretto, come fa il codice. Un errore pari alla
  soglia è quindi visto o no a seconda del rumore: a soglia 10, un errore di 10° è visto nell'1,2%
  delle coppie [40,70].
- **Il segno peggiore.** Per ogni ampiezza prendo il peggiore fra +δ e −δ.
- **La potenza si conta sulle coppie guardate a quell'errore.** Nel banco il filtro di lunghezza,
  letto sull'ombra sbagliata come nella Corsa, non ha mai escluso una coppia: 0 su 368.736 per
  ciascuno dei 14 errori. Nelle Corse invece sì: Bastia passa da 20 a 18 coppie guardate d'estate con
  gli errori da −2,5 a −20°, e d'inverno oscilla fra 22 e 27.
- **«Errore minimo visibile»** è la più piccola ampiezza della griglia dalla quale in su, per tutte le
  ampiezze più grandi e per entrambi i segni, almeno il 95% delle coppie guardate della fascia supera
  la soglia.
- **Gli intervalli** sono bootstrap al 95% che ricampionano le forme dentro la fascia, seme 20261223,
  300 repliche. Dove non c'è nessun falso allarme non do un intervallo bootstrap, che sarebbe [0–0],
  ma il limite superiore della regola del tre, 3/n.
- **La Corsa di un edificio** estrae 12 soli senza reinserimento fra quelli dell'edificio. Conserva il
  fatto che i falsi allarmi si concentrano su pochi edifici; per più edifici, tratta gli edifici come
  indipendenti fra loro.
- **Le soglie per fascia** sono le più basse, fra 2, 3, 4, 5, 6, 8, 9, 10 e 12°, senza falsi allarmi
  sul banco del rumore.

## Limiti, e in che direzione spingono

- **La griglia degli errori è rada.** Fra 7,5 e 10° e fra 10 e 15° non c'è nessun punto. Quando la
  tabella dice «15», l'errore minimo vero sta fra 10 (escluso, perché non arriva al 95%) e 15. Il
  limite fa sembrare il secondo modo meno sensibile di quanto sia; per questo accanto al minimo do la
  quota vista al punto precedente.
- **Il banco ha solo unioni di rettangoli allineate alla Griglia, su terreno piano e senza vicini.**
  Non contiene impronte ruotate, curve, rilievo né ombre che cadono su altri edifici, e prova l'azimut
  ogni 5°. Ognuna di queste cose può dare rumore che il banco non vede, quindi i falsi allarmi
  misurati qui sono un limite inferiore. Il limite pesa di più dove il margine è 0°: [6,8) e [8,12)
  nelle soglie per fascia, e la soglia unica 9°.
- **Le soglie per fascia sono scelte sui dati che poi le giudicano.** La prova fuori campione ha
  mostrato che cosa succede quando il campione è più piccolo del banco: in [8,12) la soglia scelta era
  troppo bassa. Il banco del rumore potrebbe essere, rispetto ai Progetti veri, quello che il banco
  della potenza è stato rispetto a lui. Il limite spinge verso l'ottimismo.
- **Il banco della potenza è un terzo delle forme, a 15°.** La potenza non viene dalle 430 forme. Le
  famiglie hanno lo stesso rumore e il guadagno è lo stesso a ogni errore, quindi non mi aspetto uno
  scarto grande, ma non l'ho misurato. La direzione non è determinata.
- **Le Corse vere sono quattro, non 238.** I due Scenari di Bastia danno al secondo modo le stesse
  coppie, perché i loro Edifici sono gli stessi. Le 117 posizioni danno tutte le stesse coppie, perché
  l'ombra isolata di un Edificio non dipende da dove sta l'altro. Restano Bastia d'estate e d'inverno
  e le posizioni a gennaio e a luglio. Servono a controllare il modello, non a sostituirlo.
- **Il modello della Corsa di un edificio estrae i soli a caso** da tutta la semisfera del banco, non
  lungo il percorso di un giorno vero. Un giorno vero ripete soli vicini fra loro: se l'edificio ha un
  sole cattivo sul percorso, il falso allarme sale; se non lo ha, scende. La direzione non è
  determinata. Trattare gli edifici come indipendenti, invece, sovrastima il falso allarme di una
  Corsa con edifici uguali, come i due gemelli di Bastia.
- **Il bootstrap ricampiona le forme come indipendenti**, mentre le forme di una famiglia si
  somigliano. Gli intervalli sono quindi più stretti del vero. Nessuna conclusione di questa ricerca
  dipende da una differenza piccola quanto la loro ampiezza.
- **Gli errori oltre 30° non sono stati provati**, e `verso_geometrico` cerca solo fino a ±45°. Non
  sono stati provati nemmeno l'errore a e gli errori che cambiano la lunghezza dell'ombra invece del
  verso.
- **Il banco e gli script non stanno nel repository.** Fra i rimandati, la PR #69 elenca l'aggiunta
  del banco come test `#[ignore]`. Fino ad allora chi rifà le misure riscrive il banco dalla
  descrizione sopra, e non sono poche righe. **Dalla 0.8.0 il banco del rumore e della potenza sta
  in `src/corsa/prove/banco_del_motore.rs`** e cerca il giro ogni 0,5°. I numeri di questo documento
  vengono invece da una ricerca del giro in due passate, prima ogni 3° e poi ogni 0,5°, che sotto
  gli edifici lunghi e stretti poteva fermarsi lontano dal minimo. Rifatto con la ricerca nuova, lo
  scarto massimo senza errore è 8,5° sotto le 5 celle, 7,5° fra 5 e 6, 5,5° fra 6 e 12 e 3,5° da 12
  in su.

## Strumentazione, rispetto a `b4aca6c`

Nessuna di queste modifiche è nel repository.

- `src/corsa.rs`: il modulo del banco; `verso_geometrico` registra N e salta il ritorno anticipato
  solo dentro il banco; `marcia` scrive una riga per coppia se la variabile `NOTTE_DUMP` è definita.
- `src/motore.rs:248` aggiunge all'azimut l'errore letto dalla variabile `DELTA_B`.
- `src/motore.rs`, `pool_a_un_thread`: un pool da un thread per ciascun thread chiamante invece di uno
  per processo. Con un solo pool per processo il banco parallelo si serializzava, e i worker di rayon
  in attesa annidavano i compiti fino allo stack overflow, che ha ucciso il primo giro. La verifica 1 è stata
  rifatta dopo la modifica, con gli stessi bit.
- `tests/corsa.rs`: il test `temp_rumore_reale` usato durante #71.

## Provenienza

Base: `b4aca6c feat(corsa): check shadow length, direction per Edificio without relief`, estratto con
`git archive`. Binario di test del banco con sha256 `6da258fe…`. Seme del bootstrap 20261223, 300
repliche. I comandi girano in una cartella di lavoro fuori dal repository, dove uno script li
rilancia in ordine, da capo.

| uscita | sha256 (inizio) | comando |
|---|---|---|
| banco di verifica | `23fb8212` | `FORME="L 90 braccio 16,rett 5x100,Lasim 100x10 braccio 2,T 6 braccio 2,corte 16 anello 4,L 12 braccio 4" AZ_PASSO=5 AZ_RUOTA=0 DELTE=0 <binario> --ignored esperimento_notte::banco::sweep_notte --nocapture` |
| banco della potenza | `226eb48d` | `TERZI=1 AZ_PASSO=15 AZ_RUOTA=1 <binario> --ignored esperimento_notte::banco::sweep_notte --nocapture` |
| banco del rumore | `18bdac4c` | `TERZI=0 AZ_PASSO=5 AZ_RUOTA=0 DELTE=0 <binario> --ignored esperimento_notte::banco::sweep_notte --nocapture` |
| Corse | | per ogni δ: `DELTA_B=<δ> NOTTE_DUMP=1 ombra esegui` sulle quattro Corse di Bastia, e `DELTA_B=<δ> NOTTE_DUMP=1 cargo test --release --test corsa -- --ignored temp_rumore_reale` per le posizioni |
| tabelle dei reperti 1, 2, 3 (banco), 4, 5 | `b9b0410c` | script d'analisi in Python sui banchi del rumore e della potenza |
| prova fuori campione | `e98f6410` | lo stesso script, sui due banchi scambiati |
| Bastia, posizioni, falso allarme atteso | `3cf953fd` | lo stesso script, sulle Corse e sul banco del rumore |

Lo script d'analisi ha una prova della propria logica (`--selftest`). Le cifre sulle sei coppie a
9,0°, sulle 2.168 coppie a 8,5° e sui margini di Bastia per fascia vengono da `awk` sul banco del
rumore e sulla Corsa di Bastia a errore zero.

## Riferimenti

- **URL** https://github.com/maeurong/OMBRA/tree/b4aca6c61fdba04b39c476dc1f0542553592c00b · [V]
  **perché conta qui** è il codice misurato: lo stimatore per allineamento, il criterio delle 20
  celle e il punto in cui il Motore riceve l'azimut
  **cosa se ne prende** `verso_geometrico` (`src/corsa.rs:1441`), `CELLE_PER_IL_VERSO`
  (`src/corsa.rs:1405`), l'azimut passato a `calculate_shadows_rust` (`src/motore.rs:248`), dove
  l'errore b è iniettato
- **URL** https://github.com/maeurong/OMBRA/tree/85b746b85748d87f226baa093c929a528ce17f8d · [V], [M]
  **perché conta qui** è l'ultimo commit della PR #69, quello che arriva su `main`
  **cosa se ne prende** la guardia di `0e88ca1` (`src/corsa.rs:1469`) e la finestra dell'ombra
  isolata (`src/corsa.rs:1856-1868`), lette per sapere se cambiano i numeri; la nota del Giornale
  (`src/corsa.rs:1099-1128`), con il banco di #71, i suoi casi peggiori e i numeri di Bastia che le
  verifiche dovevano ritrovare; le quattro Corse di Bastia rifatte, con lo stesso secondo modo
- **URL** https://github.com/maeurong/OMBRA/issues/71 · [V]
  **perché conta qui** è la decisione che ha lasciato il secondo modo nel Giornale come numero,
  senza bandiera
  **cosa se ne prende** la domanda di questa ricerca: se la bandiera deve esistere, e quale errore
  d'azimut resta invisibile

## Cosa ne prende OMBRA

- Per la soglia: il rumore per fascia del reperto 1 e le soglie più basse senza falsi allarmi del
  reperto 2. Oltre le 12 celle il rumore massimo è 3,5°. Sotto le 5 celle arriva a 8,5° in tutte le
  famiglie di forme; in [8,12) arriva a 9,0°, ma solo su due forme.
- Per lo stimatore: l'allineamento resta, perché sul banco non perde in nessuna fascia contro l'angolo
  fra i centri e la leva (reperto 4).
- Per il criterio: N ≥ 20 e N ≥ 30 differiscono solo sotto le 12 celle; oltre, il criterio su N quasi
  non conta (reperto 5).
- Per la Corsa: senza errore Bastia sta a 2,0° d'estate e 2,5° d'inverno, anche a `85b746b`; con
  ±10° tutte le opzioni a soglia unica fino a 10° alzano la bandiera in tutte e quattro le Corse.
