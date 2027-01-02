# 11 — La rotazione della Griglia: che cosa significa, se a Bastia c'è, quanto sposta Tmrt e UTCI

Ticket: maeurong/OMBRA#73, «La rotazione della Griglia non entra nel calcolo del sole», parte della
mappa #29. Ricerche d'ingresso: `08-secondo-modo-ombra.md`, `09-verifica-geometria.md` e
`10-geometria-nelle-corse.md` (se l'azimut è sbagliato in modo uguale nel Motore e nella geometria,
nessuna verifica se ne accorge), `07-k-negativo-alba.md:20-41` (il metodo dell'aggancio usa e
getta).

**Risposta breve.**

1. In ENVI-met `modelRotation = +R` dice che il modello è ruotato di R gradi **in senso orario**
   rispetto al nord. L'asse `y` della Griglia punta quindi al rilevamento +R, e l'azimut del sole
   visto dalla Griglia è **azimut vero − R**.
2. La Griglia di Bastia è ruotata davvero: due misure indipendenti danno +20,6° e +20,1°. I 21° del
   file sono **confermati**, segno compreso.
3. I valori pubblicati nella relazione vengono da simulazioni fatte sul modello ruotato. Che ne
   risentano è dedotto, di quanto non si sa.
4. Con l'azimut corretto, cioè spostato di **−21°**, nelle Ore di sole cambia stato d'ombra dal 18
   al 22% delle celle-Ora. La Tmrt media su Griglia e Ore di sole si muove di meno di 0,1 °C, ma in
   una singola cella-Ora la Tmrt cambia fino a 31,5 °C e la UTCI fino a 8,2 °C. Al Punto 2 l'effetto
   estivo degli interventi sulla UTCI si riduce a meno della metà, da −2,3 a −1,0 °C.
5. Basta spostare l'azimut del sole: nessuna grandezza del passo resta legata al nord vero. Con la
   Postura `seduta` la Tmrt dipende però da come è girata la Griglia (§5). Raccomando di farlo una
   volta sola, subito dopo `sole::posizione`. La scelta resta a Mario.

**Fonti.** OMBRA al commit `c2500b1`: ogni `src/…` e `vendor/…` è relativo a quel commit. Le pagine
di ENVI-met e del suo forum sono state lette il 2026-12-23 e il 2026-12-24; per quelle che decidono
il verso, lo sha256 della cattura sta fra i Riferimenti. Il materiale del corso resta fuori dal
repository: qui entrano solo i numeri ricavati. `LAB1.INX` ha sha256 `8bc18f92…` e il file di
Perugia `45d3fd76…`, gli stessi di `casi/bastia/valori-di-riferimento.toml:21` e `:24`.

Tag: `[V]` letto nella fonte · `[M]` misurato con comando · `[INF]` inferenza · `[NON TROVATO]`.

**Parole.** *Ore di sole*: quelle in cui il sole, al centro dell'Ora, sta sopra l'orizzonte. Sono 30
d'estate e 18 d'inverno. *Il passo*: la funzione del Motore che calcola un'Ora, dalle ombre alla
Tmrt. *Le ombre di OMBRA*: quelle che OMBRA chiede al Motore a parte, prima del passo
(`src/motore.rs:248`). *Spostamento*: i gradi sommati all'azimut del sole.

**Banco di misura.** Tutto fuori dal repository. `cargo 1.99.1`, macOS arm64, Apple A18 Pro.

1. **Le quattro Corse di Bastia.** Worktree usa e getta a `c2500b1`, con un aggancio in
   `src/corsa.rs` dentro `marcia`. `OMBRA_R11_DAZ` somma i gradi dati a `sole.azimut_gradi` subito
   dopo `sole::posizione` e riporta il risultato fra 0 e 360. `OMBRA_R11_SOLO=ombre|passo` lo fa per
   uno solo dei due posti che leggono l'azimut. `OMBRA_R11_RUOTA=R` lascia l'azimut vero e porta i
   raster a nord in alto: a ogni cella nuova va il valore della cella della Griglia in cui cade il
   suo centro, sul più piccolo rettangolo che contiene la Griglia. `OMBRA_R11_DUMP` scrive per Ora,
   in `f32`, le due ombre, Tmrt, UTCI e i quattro Flussi radiativi. Progetto:
   `casi/bastia/progetto`, con `meteo` che punta al file di Perugia.

   ```
   cargo build --release --bin ombra
   OMBRA_R11_DAZ=<0|-21|21|-90|-180> OMBRA_R11_DUMP=<cartella> target/release/ombra esegui <progetto>
   OMBRA_R11_RUOTA=<21|90|180>       OMBRA_R11_DUMP=<cartella> target/release/ombra esegui <progetto>
   python3 -I analizza.py            # anche tabelle.py, simmetria.py, controllo.py, orient.py
   ```

   **Controllo a spostamento zero:** i quattro Giornali sono identici, byte per byte, a quelli del
   binario non modificato. `[M]`
2. **Gli angoli.** Per ortofoto, sfondo del modello e tavole: la direzione che rende massima
   l'energia dei gradienti proiettati sui due assi del riquadro, a passi di 0,1°. Per OpenStreetMap:
   la direzione media dei lati, pesata con la lunghezza, e la sovrapposizione (intersezione su
   unione) fra il poligono e la matrice `z_top` ruotata di un grado alla volta.

Script e aggancio restano nella cartella di lavoro della sessione. Chi rifà le misure li riscrive da
questa descrizione.

Un'Ora si conta da zero dall'inizio del Periodo: l'Ora 33 è la decima del secondo giorno. Una cella
è al sole se la frazione illuminata è almeno 0,5. Le chiome estive lasciano passare una frazione
0,03 della radiazione diretta e contano come ombra; quelle spoglie d'inverno ne lasciano passare 0,5
e contano come sole.

---

## Premesse del brief, verificate

- «Né il sole né il Motore usano la rotazione» (#73): vero. `rotazione_gradi` vale 21 in
  `casi/bastia/progetto/progetto.toml:11`, arriva da `src/da_inx.rs:321`, sta in `src/dominio.rs:64`
  senza commento, e nessuna riga di `src/` la dà al sole, al Motore o a una verifica. Entra solo
  nell'Impronta della Corsa, con il resto della Griglia. `[V]`
- «Nessuna verifica del Giornale può accorgersene» (#73): vero. Oggi nessuna alza la bandiera, e
  Motore e geometria ricevono lo stesso `sole` (`src/corsa.rs:2383-2391`). `[M]`
- «Il nord dei commenti di `scenario-lab1.toml` può essere quello del disegno»: lo è (§2). `[M]`
- «Le coordinate del file sono arrotondate»: vero, e non orientano la Griglia (§2). `[M]`

## 1. Che cosa significa `modelRotation`

| Domanda | Risposta | Dove |
|---|---|---|
| Che cosa ruota | il modello, con i suoi bordi. Il sole e il vento restano riferiti al nord | KB07 [E1] e «Surrounding area» [E3] sul modello; descrizione dei file di uscita [E12] sul sole e sul vento `[V]` |
| Rispetto a che cosa | al nord vero, con riserva (sotto) | «Surrounding area» [E3], contro l'etichetta del campo [E2] `[INF]` |
| In che verso | positivo = orario. Lo schizzo della KB07 lo scrive: «Direction of rotation= +25° = clockwise» | KB07 [E1] `[V]` |
| Che cosa fa il sole | nei file di uscita la sua posizione è riferita al nord, e la simulazione la adatta alla rotazione | descrizione dei file di uscita [E12]; forum, risposta di ENVI-met del 2021-02-01 [E4] `[V]` |
| Che cosa fa il vento | si inserisce riferito al nord; in un modello ruotato entra da un'altra direzione rispetto ai bordi | KB07 [E1]; `basic_settings` [E5]; forum 2019 e 2022 [E6] `[V]` |
| Attorno a quale punto ruota | all'angolo in basso a sinistra, secondo il plugin QGIS. Al sole non serve | plugin [E7], `Worker.py:454-455` `[V]`; `[NON TROVATO]` in KB07, nell'aiuto in linea V3, in quello attuale e nella descrizione dei file di uscita |

**Quale nord.** L'etichetta del campo nell'editor dice che la rotazione è rispetto al «grid north»
[E2], che in cartografia è il nord della carta. L'aiuto in linea attuale usa però quelle parole per
il bordo alto della mappa del modello, e dice che in un modello ruotato i bordi non guardano il nord
**vero** [E3]. Letti insieme, l'angolo è quello fra il disegno e il nord vero. `[INF]`

**Il verso ha una seconda conferma nel codice.** Il plugin QGIS Geodata2ENVI-met ricava la rotazione
dal rettangolo che l'utente disegna: misura il rilevamento del lato lungo `x`, toglie 90° e scrive
il risultato in `<modelRotation>` con due cambi di segno che si annullano (`Worker.py:457-468` e
`:2163`, commit `a23fee2`) [E7]. Un rettangolo ruotato di 25° in senso orario dà
`modelRotation = +25`. `[V]`

**Una fonte dice il contrario.** Nel forum, il 2025-03-25, una risposta di ENVI-met su un sito
ruotato di 35° in senso orario indica −35° [E8]. Un'altra risposta della stessa persona, il
2025-06-03, assegna −15° a un sito inclinato di 15° in senso antiorario, d'accordo con lo schizzo
[E9]. Seguo schizzo e codice, che sono due e concordano con la misura di Bastia (§2). `[V]` sui
testi, `[INF]` sulla scelta.

**In formula.** Se l'asse `y` della Griglia punta al rilevamento R, una direzione di azimut vero A
ha azimut A − R rispetto all'asse `y`. A Bastia, quando il sole è a sud (180°), nella Griglia sta a
159°: non è ancora arrivato al sud del disegno. Una rotazione di +21° chiede quindi uno spostamento
dell'azimut di **−21°**. Lo spostamento di +21° è l'errore di segno, e nelle tabelle c'è per
confronto.

## 2. La Griglia di Bastia è ruotata di 21°?

| Via | Angolo misurato, orario da nord | Incertezza | Indipendente dal modello? |
|---|---|---|---|
| Ortofoto Esri World Imagery del 2025-10-10, nord in alto | **+20,6 / +20,7 / +20,6°**, gli edifici, in tre ritagli di grandezza diversa | circa 1° (sotto) | sì |
| OpenStreetMap, way `354112828`, contro `z_top` | **+20,1°** dai lati, **+20°** dalla sovrapposizione | circa 1°: sovrapposizione entro 0,02 dal massimo fra 19 e 21°; singoli lati fra −2,5 e +2,9° dalla media | sì |
| Tavole di rilievo 9a, 9b, 9c | +26,7° (edificio a −5,6° sul foglio, freccia del nord a −32,3°) | almeno 6°: la freccia è un simbolo di 2 mm `[INF]` | sì |
| Frecce del nord nelle 16 mappe della relazione | +21,1° in media, da +20,4 a +21,8° | 0,4° | no: è la rotazione del modello, riletta dalla figura |

Tutto `[M]`, salvo dove è scritto.

**Edifici e Griglia non sono paralleli al decimo di grado.** L'ortofoto dà la direzione degli
edifici. Nello sfondo che chi ha fatto il modello ha messo sotto la Griglia, un'altra foto già
girata, gli edifici stanno a −0,6, −1,1 e −1,2° dai bordi. L'asse `y` della Griglia starebbe allora
fra 21,2 e 21,8°. `[M]`

**L'ambiguità di 90° e 180° è sciolta.** Un edificio rettangolare non distingue +21 da −69 o da
−159; la Casa Evolutiva sì, perché il simplex sporge da un lato solo della fila dei duplex. La
sovrapposizione fra il poligono OSM e `z_top` vale 0,931 a +20° e 0,918 a +21°. Con il modello
ruotato di 21° in senso antiorario vale 0,414, e nelle altre orientazioni a passi di 90° da queste
due non supera 0,541. Senza rotazione vale 0,556. Prima del confronto ho riempito in `z_top` le due
corti fra i duplex, perché il poligono OSM le comprende. Senza riempimento le sovrapposizioni sono
più basse e il risultato è lo stesso: 0,746 a +20°, 0,738 a +21°, al più 0,409 nelle orientazioni
rivali e 0,417 senza rotazione; entro 0,02 dal massimo stanno gli angoli fra 18 e 21°. `[M]`

**Il «nord» del disegno non è il nord.** `src/dominio.rs:95-96` dice che `x` corre a est e `y` a
nord, e la tabella degli estremi a terminale chiama «riga (da nord)» l'indice di riga
(`src/lingua.rs:253`). Con una rotazione diversa da zero, quel nord è quello del disegno. `[V]`

**Le coordinate non aiutano.** Il centro del poligono OSM è a 43,0677 N, 12,5595 E, mentre il file
dichiara 43,07 e 12,56, cioè le stesse coordinate arrotondate al centesimo. Collocano il sito, non
lo orientano. `[M]`

**Conclusione: i 21° sono confermati, con segno positivo e verso orario.** Le due vie indipendenti e
precise se ne scostano di 0,4 e 0,9°, dentro la loro incertezza.

## 3. La relazione tiene conto della rotazione?

Sì, in tutte e quattro le simulazioni. Ogni mappa di `LA01.pdf` alle pagine 3, 4 e 5 porta la
freccia del nord ruotata di circa 21° rispetto al disegno. Il testo non nomina mai la rotazione.
`[M]`

| Valori | Pagina | Dipendono dalla rotazione? |
|---|---|---|
| Temperatura dell'aria, estate, ore 6 e 15 | 3 | sì: il sole della simulazione è adattato alla rotazione (§1) |
| Temperatura dell'aria, inverno, ore 6 e 16 | 4 | sì, come sopra |
| Vento, estate, ore 6 e 15 | 4 e 5 | sì: il vento da 45° entra a 24° dall'asse `y` |
| Vento, inverno, ore 6 e 16 | 5 | sì: il vento da 180° entra a 159° dall'asse `y` |
| Altezze degli Edifici, 6 e 3 m | 2 | no: dato d'ingresso |
| Periodi di 48 ore e direzione del vento, 45° e 180° | 2 | no: dato d'ingresso, riferito al nord vero |
| Coordinate dei tre Punti di osservazione | 6 | no: indici di cella, seguono il disegno |
| Serie ai tre Punti di osservazione | 6–15 | sì: escono dalle stesse simulazioni. In `valori-di-riferimento.toml` non ci sono |

Che dipendano dalla rotazione è `[V]` per il meccanismo e `[INF]` per il caso: il file di
configurazione della simulazione non c'è, e le mappe del vento lo mostrano solo a occhio, con le
scie inclinate rispetto al disegno. Di quanto dipendano `[NON TROVATO]`: servirebbe rifare le
simulazioni con ENVI-met.

**Conseguenza per OMBRA.** Un confronto futuro con quei valori ha senso solo con l'azimut corretto.
Oggi OMBRA non calcola né temperatura dell'aria né vento, quindi nessun confronto già scritto
cambia.

**Trovato per strada: le legende sciolgono tre ambiguità** di `valori-di-riferimento.toml:179-186`,
al commit `4b878c5`.
Minimi e massimi sono presi sull'intera mappa, al livello `k = 5`, cioè a 1,5 m, e nel **secondo**
giorno simulato (16 luglio e 16 gennaio). La legenda estiva delle 6 dà 19,05 °C di massimo per gli
interventi, mentre il testo della relazione e il TOML dicono 19,50. Le legende danno anche i minimi
estivi, che il TOML dà per mancanti. I campi `giorno` del TOML portano il primo giorno, cioè
l'inizio della simulazione. `[M]` Va corretto a parte: fatto il 2026-12-26.

## 4. Quanto cambia

Differenza fra la Corsa con l'azimut spostato e quella di oggi, nelle sole Ore di sole: 75.000
celle-Ora d'estate e 45.000 d'inverno. Temperature in °C. `[M]`

| Spostamento | Corsa | ombra → sole | sole → ombra | ΔTmrt media | \|ΔTmrt\| media | \|ΔTmrt\| p95 | ΔTmrt min / max |
|---|---|---|---|---|---|---|---|
| −21° | stato-di-fatto estate | 8.295 (11,1%) | 8.155 (10,9%) | +0,06 | 3,01 | 16,05 | −30,2 / +30,7 |
| −21° | stato-di-fatto inverno | 4.813 (10,7%) | 3.894 (8,7%) | −0,02 | 1,27 | 6,27 | −13,5 / +13,1 |
| −21° | interventi estate | 6.695 (8,9%) | 6.875 (9,2%) | −0,09 | 2,84 | 17,62 | −31,5 / +30,8 |
| −21° | interventi inverno | 4.813 (10,7%) | 3.894 (8,7%) | +0,04 | 1,03 | 5,17 | −13,1 / +13,2 |
| +21° | stato-di-fatto estate | 7.624 (10,2%) | 7.816 (10,4%) | −0,11 | 2,92 | 16,32 | −29,2 / +29,9 |
| +21° | stato-di-fatto inverno | 3.977 (8,8%) | 4.697 (10,4%) | +0,00 | 1,28 | 6,34 | −13,4 / +12,7 |
| +21° | interventi estate | 6.467 (8,6%) | 7.131 (9,5%) | −0,23 | 2,86 | 17,61 | −30,0 / +30,0 |
| +21° | interventi inverno | 3.977 (8,8%) | 4.697 (10,4%) | −0,01 | 1,00 | 4,95 | −11,5 / +13,0 |

| Spostamento | Corsa | ΔUTCI media | \|ΔUTCI\| media | \|ΔUTCI\| p95 | ΔUTCI min / max |
|---|---|---|---|---|---|
| −21° | stato-di-fatto estate | +0,02 | 0,86 | 4,56 | −7,8 / +8,1 |
| −21° | stato-di-fatto inverno | −0,01 | 0,45 | 2,16 | −4,7 / +4,6 |
| −21° | interventi estate | −0,03 | 0,81 | 4,81 | −8,1 / +8,2 |
| −21° | interventi inverno | +0,01 | 0,36 | 1,79 | −4,6 / +4,6 |
| +21° | stato-di-fatto estate | −0,03 | 0,84 | 4,62 | −8,0 / +7,8 |
| +21° | stato-di-fatto inverno | +0,00 | 0,45 | 2,18 | −4,6 / +4,4 |
| +21° | interventi estate | −0,06 | 0,82 | 4,80 | −8,2 / +8,1 |
| +21° | interventi inverno | −0,00 | 0,35 | 1,72 | −4,0 / +4,5 |

D'inverno i conteggi d'ombra sono uguali nei due Scenari, e non è un refuso: le chiome aggiunte
dagli interventi sono spoglie, lasciano passare metà della radiazione diretta e contano come sole.
`[M]`

La media su Griglia e Ore di sole quasi non si muove, perché le ombre cambiano posto più che
estensione. In una singola Ora la media sulla Griglia si sposta al più di 1,5 °C (interventi estate,
Ora 15). Il campo invece cambia. D'estate, con lo spostamento di −21°, la Tmrt cambia di oltre 5 °C
nel 19,6% delle celle-Ora di sole (stato-di-fatto) e nel 16,3% (interventi); la UTCI di oltre 1 °C
nel 21,1% e nel 17,1%. Su tutto il Periodo, fra il 36 e il 48% delle celle resta al sole almeno due
Ore in più o in meno. `[M]`

**I due segni non si distinguono dai totali.** Lo spostamento sbagliato, +21°, produce cambiamenti
della stessa taglia. Una mappa col segno sbagliato sembra plausibile quanto quella giusta.

Ai tre Punti di osservazione, con lo spostamento di **−21°**: medie sulle Ore di sole, massimi
sull'intero Periodo. «ΔTmrt più grande» è la differenza maggiore in valore assoluto, col suo segno e
la sua Ora. La stessa tabella per +21° sta in fondo. `[M]`

| Corsa | Punto | Ore passate al sole / all'ombra | ΔTmrt media | ΔTmrt più grande | Tmrt massima | ΔUTCI media | ΔUTCI più grande | UTCI massima |
|---|---|---|---|---|---|---|---|---|
| stato-di-fatto estate | 1 | 4 / 0 | +1,52 | +14,3 (Ora 16) | 55,0 → 54,8 | +0,45 | +3,9 (Ora 16) | 30,3 → 30,2 |
| stato-di-fatto estate | 2 | 2 / 8 | −2,55 | −19,8 (Ora 14) | 50,5 → 50,0 | −0,71 | +5,3 (Ora 10) | 30,0 → 30,3 |
| stato-di-fatto estate | 3 | 4 / 6 | −2,68 | −21,3 (Ora 9) | 56,2 → 56,9 | −0,78 | −6,0 (Ora 9) | 31,4 → 31,1 |
| stato-di-fatto inverno | 1 | 0 / 3 | −1,36 | −5,9 (Ora 36) | 18,8 → 16,7 | −0,49 | −2,1 (Ora 36) | 3,3 → 2,3 |
| stato-di-fatto inverno | 2 | 2 / 4 | −0,64 | −11,2 (Ora 36) | 14,9 → 8,6 | −0,23 | −3,8 (Ora 36) | 1,4 → 0,1 |
| stato-di-fatto inverno | 3 | 2 / 1 | +0,60 | +11,4 (Ora 36) | 20,0 → 21,1 | +0,23 | +4,0 (Ora 36) | 3,3 → 3,9 |
| interventi estate | 1 | 4 / 4 | +0,17 | −18,8 (Ora 9) | 54,1 → 53,9 | +0,05 | −5,4 (Ora 9) | 30,0 → 29,7 |
| interventi estate | 2 | 4 / 0 | +1,81 | +19,1 (Ora 9) | 29,4 → 46,5 | +0,54 | +5,4 (Ora 9) | 24,5 → 29,9 |
| interventi estate | 3 | 2 / 2 | −0,75 | −14,6 (Ora 16) | 55,4 → 56,2 | −0,22 | −4,0 (Ora 16) | 31,0 → 30,9 |
| interventi inverno | 1 | 0 / 3 | −0,78 | −4,6 (Ora 34) | 11,6 → 11,4 | −0,28 | −1,5 (Ora 34) | 1,5 → 1,3 |
| interventi inverno | 2 | 2 / 4 | −0,21 | +5,5 (Ora 35) | 7,9 → 7,7 | −0,07 | +1,8 (Ora 35) | −0,2 → −0,7 |
| interventi inverno | 3 | 2 / 1 | +0,03 | −5,5 (Ora 35) | 18,5 → 18,1 | +0,01 | −1,9 (Ora 35) | 2,7 → 2,9 |

**Il confronto fra Scenari cambia ai Punti, non sulla Griglia.** Differenza fra interventi e
stato-di-fatto, media sulle Ore di sole, in °C: `[M]`

| Periodo | Dove | Tmrt, oggi | Tmrt, spostamento −21° | UTCI, oggi | UTCI, spostamento −21° |
|---|---|---|---|---|---|
| estate | Griglia | −3,45 | −3,60 | −0,98 | −1,02 |
| estate | Punto 1 | −3,05 | −4,40 | −0,88 | −1,27 |
| estate | Punto 2 | −8,04 | −3,68 | −2,28 | −1,04 |
| estate | Punto 3 | −3,36 | −1,44 | −0,97 | −0,41 |
| inverno | Griglia | −1,29 | −1,23 | −0,47 | −0,45 |
| inverno | Punto 1 | −2,28 | −1,71 | −0,83 | −0,62 |
| inverno | Punto 2 | −1,29 | −0,86 | −0,46 | −0,31 |
| inverno | Punto 3 | −1,36 | −1,94 | −0,50 | −0,71 |

Al Punto 2 il massimo estivo di Tmrt con gli interventi passa da 29,4 a 46,5 °C: oggi OMBRA lo tiene
all'ombra in quattro Ore in cui è al sole.

## 5. Le grandezze direzionali: basta spostare il sole?

Il sole è l'unica direzione che entra nel passo dall'esterno. Tutto il resto si misura dagli assi
della Griglia, quindi con il sole espresso in quel riferimento i conti tornano.

| Grandezza | Dove | Da che cosa dipende | Basta l'azimut? |
|---|---|---|---|
| Ombre di OMBRA, per Strato di chioma | `src/motore.rs:248` | azimut del sole | sì |
| Ombre del passo | `src/scalari.rs:457`, `vendor/solweig/src/pipeline.rs:307` | azimut del sole | sì, se si sposta anche qui |
| Orientamento dei Muri | `src/motore.rs:442-444`, `wall_aspect.rs:144` | raster, dagli assi della Griglia | sì |
| Facce dei Muri al sole | `shadowing.rs:554-612` | orientamento del Muro contro azimut del sole | sì |
| Ground view factor e facce viste dalla cella | `gvf_geometry.rs:289`, `:119-160`, `:339-348`; `gvf.rs:162-177`, `:364-380` | 18 direzioni fisse, da 5° a passi di 20° dall'asse `y` | sì |
| Schema del suolo a 20 direzioni | `ground_surface.rs:336` | direzioni fisse dagli assi della Griglia | non conta: OMBRA lo tiene spento (`src/motore.rs:1097`) |
| Sky view factor N, E, S, O | `skyview.rs:121-140` | direzione della patch di cielo, dall'asse `y` | sì |
| Matrici d'ombra del cielo | `skyview.rs:196`, `:525` | come sopra | sì |
| Luminanza di Perez | `pipeline.rs:1065-1071`, `perez.rs:340-345` | angolo fra patch e sole | sì |
| Muri al sole visti in ogni patch | `sunlit_shaded_patches.rs:20`, `sky.rs:266`, `:318`, `:360` | differenza d'azimut fra sole e patch | sì |
| Flussi laterali, cielo anisotropo | `patch_radiation.rs:12-40`, `sky.rs:224`, `:389` | patch contro le quattro facce della Griglia | sì |
| Flussi laterali, cielo isotropo | `vegetation.rs:102-110`, `:432-454`, `pipeline.rs:1393`, `:1421` | azimut del sole contro le quattro facce | sì |
| Stato termico per direzione | `src/motore.rs:811-814` | le quattro facce della Griglia | sì |
| Facce del corpo | `tmrt.rs:41-42`, `sky.rs:446-466` | le quattro facce della Griglia | sì; con la Postura `seduta` le facce seguono la Griglia e non il nord (sotto) |
| Verifiche del Giornale | `src/corsa.rs:1490`, `:1523`, `:1649`, `:1918` | lo stesso `sole` della Corsa | sì |
| Altezza, zenit, clearness index, DNI, DHI | `src/scalari.rs:453-455`, `:462-472`, `:300`; `src/corsa.rs:2557` | non hanno direzione | non si toccano |
| Direzione del vento | `src/dominio.rs:233`, `src/meteo.rs:591`, `src/corsa.rs:2982` | arriva solo al Giornale: la UTCI usa la velocità | non si tocca. Un calcolo futuro del vento avrà bisogno della stessa sottrazione |

I percorsi senza cartella sono in `vendor/solweig/src/`. `[V]` sul codice.

**La prova: due strade che devono dare lo stesso campo.** Con R = 90° o 180° i raster si girano
senza ricampionare. Se nel passo restasse una grandezza legata al nord vero, girare i raster (azimut
vero) e spostare l'azimut (raster fermi) darebbero campi diversi. `[M]`

| Confronto sulle Ore di sole | Celle-Ora con ombra diversa | \|ΔTmrt\| media, sulle quattro Corse (°C) | \|ΔTmrt\| massima (°C) |
|---|---|---|---|
| 90°, cielo anisotropo, in piedi | 0 | 0,10–0,15 | 3,8 |
| 180°, cielo anisotropo, in piedi | 0 | 0,07–0,09 | 4,1 |
| 90°, cielo isotropo, in piedi | 0 | 0,11–0,15 | 4,5 |
| 90°, cielo anisotropo, seduta | 0 | 0,09–0,13 | 3,6 |
| 90°, cielo isotropo, seduta | 0 | 0,09–0,12 | 4,0 |
| 90°, azimut spostato di −90° nelle sole ombre di OMBRA | da 14.225 a 24.055 nell'ombra del passo | 2,7–5,2 | 32,9 |
| 90°, azimut spostato di −90° nel solo passo | da 17.489 a 32.711 nell'ombra di OMBRA | 0,8–3,5 | 31,8 |

Le ultime due righe sono il controllo: quando qualcosa resta indietro, la prova se ne accorge.

**Il residuo delle prime cinque righe sta attorno ai Muri.** Con lo stato-di-fatto estivo la Tmrt si
scosta di oltre 1 °C in 61 celle su 2.500 a 90° e in 39 a 180°. I Muri sono gli stessi nelle due
strade, il loro orientamento no: il filtro che lo ricava dal raster non dà risultati simmetrici. A
90° l'orientamento cambia di 7–9° in 104 delle 116 celle di Muro, e in più le 18 direzioni del
ground view factor, che partono da 5°, non tornano su sé stesse. A 180° cambia in 7 celle sole, di
circa 90°. `[M]` sugli orientamenti, `[INF]` che il residuo venga da lì.

**Quelle 7 celle di Muro oggi sono sbagliate, e non per la rotazione.** Sono la parete est del
duplex a est (righe 18–24, colonna 44, contate da zero): guardano a 90° dall'asse `y` e ricevono
180°. Con celle di 1 m il filtro salta le prime quattro righe e colonne della Griglia e le ultime
sei. Lì l'orientamento viene dal gradiente del modello di superficie, e nel calcolarlo il porting in
Rust scambia gli argomenti di `atan2` (`wall_aspect.rs:358-365`: il commento dice `atan2(fx, fy)`,
il codice calcola `atan2(fy, fx)`). Il Python di UMEP li ha nell'ordine del commento (`umep-solweig`
a `ff5bc5c`, `wallalgorithms.py:208-225`), e `UMEP-dev/solweig` ha lo stesso scambio ancora il
2026-12-24. `[V]` È un difetto a parte: vale con qualunque rotazione, e questa ricerca non lo
corregge.

**La persona seduta.** Il corpo ha quattro facce, e quattro facce girate di 90° sono le stesse: la
prova sopra non le vede. L'ho isolata su un sito vuoto, senza Edifici né Alberi, nella cella al
centro, dove spostare l'azimut non dovrebbe cambiare nulla. Con lo spostamento di −21°, in piedi la
Tmrt cambia al più di 0,01 °C. Seduta cambia in media di 0,57 °C d'estate e di 0,31 d'inverno, al
più di 1,6; a −45° arriva a 2,2. `[M]` Il motivo è che da seduta la radiazione diretta si divide
sulle quattro facce, e il totale dipende da come sono girate rispetto al sole (`sky.rs:446-466`).
Una persona seduta non ha un orientamento giusto: con l'azimut corretto guarda lungo gli assi della
Griglia, e il Giornale dovrebbe dirlo.

## 6. Dove entra la correzione

**Via A, l'azimut.** Si sottrae `rotazione_gradi` all'azimut una volta sola, in `marcia`, subito
dopo `sole::posizione` (`src/corsa.rs:2383-2391`), e si riporta il risultato fra 0 e 360.

**Via B, il modello.** Si porta il modello a nord in alto e si lascia il sole com'è. Ha due forme.
Nella B1 si ricampionano i raster già derivati. Nella B2 si ruotano gli oggetti prima della
Derivazione.

| Criterio | Via A: azimut | Via B: modello ruotato |
|---|---|---|
| Coerenza con l'[ADR 0001](../adr/0001-oggetti-e-raster.md) | piena | B1 no; B2 sì, ma servono i poligoni (`src/dominio.rs:102-107`) |
| Errore di ricampionamento | zero | l'ombra cambia nel 2,1–4,9% delle celle-Ora di sole |
| Tempo, quattro Corse, mediana di cinque | 2,80 s, contro 2,79 a spostamento zero | 4,67 s |
| Verifiche del Giornale | valgono ancora; una alza la bandiera | due alzano la bandiera finché le impronte non ruotano |
| Progetti che non vengono da un `.INX` | ogni rotazione; a 0° nulla cambia (misurato) | ogni rotazione, col ricampionamento `[INF]` |
| Definizione di `rotazione_gradi` | rilevamento dell'asse `y`, orario dal nord (§1; oggi `src/dominio.rs:64` non ne ha una) | la stessa |

Tutto `[M]` dove c'è un numero, `[V]` sul codice.

**ADR 0001.** Con la via A oggetti e raster restano com'erano: la rotazione è una proprietà della
Griglia che si applica al sole. Con la B1 il raster del Motore non è più quello che la Derivazione
ricava dagli oggetti. La B2 rispetta l'ADR, ma l'impronta di un Edificio è fatta di rettangoli
paralleli agli assi (`src/dominio.rs:102-107`): ruotati di 21° non si possono scrivere. Servono i
poligoni, che quel commento rinvia all'importazione da OpenStreetMap.

**Ricampionamento.** Misurato sulla B1 contro la via A, compreso il ritorno alle 50 × 50 celle:
\|ΔTmrt\| media fra 0,29 e 1,14 °C, massima 31,9. I Muri passano da 116 a 108 celle e da 588 a 555
m². Al Punto 1, interventi estate, quattro Ore cambiano ombra e la Tmrt si scosta fino a 18,5 °C. La
B2 darebbe gli stessi raster, se copre le celle con la regola del centro `[INF]`.

**Tempo.** La Griglia ruotata di 21° diventa 65 × 65, e il calcolo dura 1,67 volte tanto. A 45°
diventa 71 × 71, il doppio delle celle. Il limite di 60 s non è in gioco in nessuna delle due vie.

**Verifiche.** Con la via A leggono lo stesso `sole` del Motore: `[verifica_ombra]`,
`[verifica_lunghezza_ombra]`, `[verifica_due_ombre]` e `[verifica_notte_buia]` non alzano la
bandiera in nessuna Corsa, `[verifica_cielo_aperto]` la alza in una (sotto). Con la B1 leggono le
impronte dagli oggetti, non ruotati: `[verifica_lunghezza_ombra]` alza la bandiera in quattro Corse
su quattro e `[verifica_ombra]` nelle due estive. L'azimut si legge in due punti, le ombre di OMBRA
e il passo: chi ne correggesse uno solo lo scoprirebbe da `[verifica_due_ombre]`, che alza la
bandiera in quattro Corse su quattro. Le due ombre differirebbero nell'8,0–14,2% delle celle-Ora,
contro una soglia dell'1%.

**Progetti disegnati a mano.** Una Griglia si ruota per disegnare lungo gli edifici, quindi con la
via B ogni Progetto disegnato così paga il ricampionamento. Con la via A una rotazione di 0° dà il
risultato di oggi, byte per byte. In tutte e due manca un controllo: `valida` non guarda il campo
(`src/progetto.rs:171`), e un `nan` nel TOML passerebbe e darebbe un azimut `nan`.

**Definizione.** È la stessa per le due vie. La A sottrae R all'azimut, la B ruota il contenuto di R
gradi in senso orario.

**La bandiera nuova.** Con lo spostamento di −21° `[verifica_cielo_aperto]` la alza in interventi
estate: lo scarto massimo sale da 35,70 a 42,85 W/m², sopra la soglia di 40 (`src/corsa.rs:102`). In
stato-di-fatto estate si ferma a 39,98. La soglia era stata scelta sulle otto Corse di Bastia,
quattro col file di Perugia e quattro col meteo sintetico (`src/corsa.rs:89-101`), tutte con
l'azimut non corretto. Chi applica la correzione deve rimisurarla. La bandiera non prova un errore
del passo: la cella più aperta vede comunque i Muri, e la loro parte al sole è cambiata. `[M]` sui
valori, `[INF]` sul motivo.

**Corretto il 2026-12-24: il motivo è un altro.** Lo scarto viene dalla diffusa. Il cielo è più
luminoso vicino al sole, e lì lo coprono le chiome e gli Edifici; la riflessione dei Muri riduce lo
scarto. `[M]` I numeri stanno nella risoluzione di
[Come entra la rotazione della Griglia nel calcolo del sole](https://github.com/maeurong/OMBRA/issues/81).

**Due casi limite della via A.** L'azimut va riportato fra 0 e 360: il Motore sceglie come avanzare
lungo il raggio con intervalli scritti per angoli positivi (`shadowing.rs:332-341`) e a −80°
prenderebbe il ramo sbagliato senza dirlo. A Bastia non succede, con una Griglia ruotata di 90° sì.
`[V]` E la versione deve salire: l'Impronta di una Corsa contiene la Griglia e la versione
(`src/corsa.rs:2879-2888`), quindi senza un numero nuovo la stessa Impronta indicherebbe due
risultati diversi. `[V]`

**La Verifica del Motore decisa in #75 non cambia forma.** Riceve lo stesso `sole` delle altre, già
nel riferimento della Griglia. Continuerà a non vedere una rotazione applicata col segno sbagliato,
perché Motore e geometria sbaglierebbero insieme. Quel caso lo chiude un test sul verso, non una
verifica della Corsa (vedi la Raccomandazione).

---

## Riferimenti

| | Fonte | Perché conta qui | Cosa se ne prende |
|---|---|---|---|
| E1 | KB07, https://envi-met.info/doku.php?id=kb:rotation (sha256 `40a21375…`; schizzo `11740c11…`) e versione V3, https://envi-met.info/documents/onlinehelpv3/hs770.htm (`9b12aa35…`) | È la pagina di ENVI-met dedicata alla rotazione | Il verso orario, che cosa ruota, il vento riferito al nord |
| E2 | https://envi-met.info/documents/onlinehelpv3/hs230.htm (`95a3f23f…`) | L'etichetta del campo nell'editor | Il riferimento, da leggere con E3 |
| E3 | https://help.envi-met.com/en/articles/878011-surrounding-area | Aiuto in linea attuale | Che cosa ENVI-met chiama «grid north», e i bordi del modello ruotato che non guardano il nord vero |
| E4 | https://www.envi-hq.com/viewtopic.php?t=3747 (`8c643dae…`) | Risposta di ENVI-met sul sole nella simulazione | La simulazione adatta il sole alla rotazione |
| E5 | https://envi-met.info/doku.php?id=basic_settings | Come si scrive la direzione del vento | Il vento si dà riferito alla terra |
| E6 | https://www.envi-hq.com/viewtopic.php?t=2834 (`402d94cc…`) e https://www.envi-hq.com/viewtopic.php?t=4663 (`64afb2ad…`) | Conferme successive sul vento | La rotazione sta nel `.INX` e la simulazione la usa |
| E7 | https://github.com/One-Click-LCA/geodata2ENVI-met, commit `a23fee20555ffeb829565a5cae109caa5164db2e` | Codice che scrive il campo | Il segno, ricavato dalla formula |
| E8 | https://www.envi-hq.com/viewtopic.php?t=6500 (`3ad3361c…`) | Dice il contrario | La contraddizione, registrata al §1 |
| E9 | https://www.envi-hq.com/viewtopic.php?t=6600 (`e1afb0c2…`) | Stesso autore, segno concorde con lo schizzo | Una conferma |
| E10 | https://www.openstreetmap.org/way/354112828, versione 1, letta il 2026-12-24 | Il poligono della Casa Evolutiva | L'orientamento, contro `z_top` |
| E11 | Esri World Imagery, tessere al livello 19, ripresa del 2025-10-10 | Ortofoto con il nord in alto | L'orientamento, per una seconda via |
| E12 | https://envi-met.info/doku.php?id=filereference:edx_edi (`6c1b62a4…`) | Descrive i file di uscita | Sole e vento riferiti al nord, da correggere su un modello ruotato |

## Cosa resta incerto

- **Quale nord.** Che sia quello vero è una lettura di due pagine di ENVI-met, non una definizione
  (§1). Se fosse il nord di una carta, a Bastia starebbe circa 1,7° a ovest di quello vero in UTM 33
  e circa 2,4° a est in UTM 32 (convergenza dei meridiani, `[INF]`): dal nord vero i 21° sarebbero
  19,3 o 23,4. Le misure del §2 sono sul nord vero e, tavole a parte, stanno fra 20 e 22°.
- **Il verso secondo il forum.** Una risposta di ENVI-met contraddice lo schizzo (§1).
- **Un solo caso.** Le quantità del §4 valgono per Bastia e per il file di Perugia. La prova del §5
  riguarda invece il codice, e la sua conclusione non dipende dal caso.
- **I valori pubblicati.** So che dipendono dalla rotazione, non di quanto.
- **La soglia di `[verifica_cielo_aperto]`** non è stata rimisurata col meteo sintetico. Fatto dopo,
  sulle otto Corse, in maeurong/OMBRA#81.
- **Le 7 celle di Muro con l'orientamento sbagliato** ci sono in tutte le Corse di questa ricerca.
  Quanto pesino da soli non è misurato. Misurato dopo, in maeurong/OMBRA#81: ombre e K↓ non
  cambiano, la Tmrt con l'azimut corretto cambia al più di 3,2 °C.
- **Il DWG del corso** non è stato aperto: al suo posto ho usato lo sfondo del modello e le tavole
  in PDF.

## Raccomandazione (non decisione)

**Via A.** Non ricampiona, non costa tempo, lascia intatti oggetti e raster e raggiunge con una
sottrazione le ombre, il passo e le verifiche. La via B introduce un errore che da solo vale da un
decimo a poco più di un quarto delle celle-Ora che vuole correggere, e chiede i poligoni.

In concreto, per chi la scriverà:

1. `sole::posizione` continua a restituire l'azimut vero. In `marcia`, una volta sola: azimut nella
   Griglia = azimut vero − `rotazione_gradi`, riportato fra 0 e 360.
2. `src/dominio.rs:64` riceve la definizione: rilevamento dell'asse `y` della Griglia, in gradi in
   senso orario dal nord vero, se Mario conferma quel riferimento. Il commento di `Posizione`
   (`:95-96`) dovrà dire che `x` e `y` seguono gli assi della Griglia. `valida` rifiuta una
   rotazione non finita.
3. Un test fissa il verso: con `rotazione_gradi = 90` e il sole a sud, l'azimut nella Griglia è 90°
   e l'ombra di una torre va verso l'ovest del disegno. Un secondo test ripete la prova del §5: un
   modello non simmetrico, girato di 90° in senso orario e con rotazione zero, dà le stesse celle in
   ombra dopo averle riportate nella Griglia di partenza.
4. Il Giornale scrive la rotazione applicata in `[sole]`, e dice che la persona seduta guarda lungo
   gli assi della Griglia. La nota `src/corsa.rs:1164-1166` smette di citare #73.
5. La soglia di `[verifica_cielo_aperto]` si rimisura; se alzarla o cambiare la verifica lo decide
   Mario. La versione sale.

**La decisione è di Mario.** Restano da scegliere la via, che cosa fare della soglia di 40 W/m² e se
il nord di riferimento è quello vero.

**Deciso il 2026-12-24** in
[Come entra la rotazione della Griglia nel calcolo del sole](https://github.com/maeurong/OMBRA/issues/81):
via A, nord vero, e due limiti fisici al posto della soglia. L'[ADR
0007](../adr/0007-rotazione-sottratta-all-azimut.md) dice perché la via A.

## Cosa ne prende OMBRA

- `docs/formato-inx.md:89-90` può passare da «Inferito» a «Verificato», con E1 ed E7 come fonti.
  Le fonti sono entrate con l'ADR 0007. Il marchio resta «Inferito», perché in quel documento
  «verificato» vuol dire letto nel file.
- `casi/bastia/valori-di-riferimento.toml` può perdere tre ambiguità e correggere, o annotare, il
  massimo estivo delle 6 con gli interventi (§3).
- Ogni numero di Tmrt e UTCI di Bastia pubblicato fino alla 0.5.0 usa un azimut del sole più grande
  di 21° di quello che gli edifici vedono.
- L'orientamento dei Muri vicino al bordo della Griglia è un difetto da trattare a parte (§5).

## Appendice: i tre Punti con lo spostamento di segno sbagliato, +21°

| Corsa | Punto | Ore passate al sole / all'ombra | ΔTmrt media | ΔTmrt più grande | Tmrt massima | ΔUTCI media | ΔUTCI più grande | UTCI massima |
|---|---|---|---|---|---|---|---|---|
| stato-di-fatto estate | 1 | 0 / 4 | −2,04 | −18,0 (Ora 15) | 55,0 → 54,7 | −0,58 | −4,9 (Ora 15) | 30,3 → 30,4 |
| stato-di-fatto estate | 2 | 0 / 4 | −2,03 | −18,9 (Ora 9) | 50,5 → 51,1 | −0,59 | −5,4 (Ora 9) | 30,0 → 28,8 |
| stato-di-fatto estate | 3 | 6 / 2 | +1,66 | −21,3 (Ora 12) | 56,2 → 55,4 | +0,49 | +5,5 (Ora 14) | 31,4 → 31,4 |
| stato-di-fatto inverno | 1 | 0 / 2 | +0,06 | −9,0 (Ora 37) | 18,8 → 19,8 | +0,03 | −3,1 (Ora 37) | 3,3 → 3,5 |
| stato-di-fatto inverno | 2 | 2 / 4 | −0,30 | −11,2 (Ora 36) | 14,9 → 14,0 | −0,11 | −3,8 (Ora 36) | 1,4 → 0,4 |
| stato-di-fatto inverno | 3 | 0 / 2 | −1,54 | −10,3 (Ora 37) | 20,0 → 19,5 | −0,55 | −3,6 (Ora 37) | 3,3 → 2,6 |
| interventi estate | 1 | 0 / 0 | +0,03 | −1,1 (Ora 39) | 54,1 → 53,9 | +0,02 | −0,3 (Ora 39) | 30,0 → 30,1 |
| interventi estate | 2 | 4 / 0 | +2,11 | +19,4 (Ora 14) | 29,4 → 48,3 | +0,56 | +5,1 (Ora 14) | 24,5 → 28,2 |
| interventi estate | 3 | 4 / 4 | +0,03 | −21,0 (Ora 12) | 55,4 → 54,5 | +0,02 | +5,7 (Ora 9) | 31,0 → 31,2 |
| interventi inverno | 1 | 0 / 2 | −0,11 | −4,4 (Ora 37) | 11,6 → 12,0 | −0,04 | −1,5 (Ora 37) | 1,5 → 1,5 |
| interventi inverno | 2 | 2 / 4 | −0,30 | −5,7 (Ora 36) | 7,9 → 7,4 | −0,10 | −1,9 (Ora 36) | −0,2 → −0,6 |
| interventi inverno | 3 | 0 / 2 | −1,17 | −11,0 (Ora 37) | 18,5 → 18,6 | −0,41 | −3,8 (Ora 37) | 2,7 → 1,9 |
