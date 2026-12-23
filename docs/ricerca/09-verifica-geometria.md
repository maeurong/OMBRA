# 09 — La verifica del Motore quando sbaglia la geometria

Ticket: maeurong/OMBRA#76, «La verifica del Motore quando sbaglia la geometria», sulla mappa #29.
Blocca maeurong/OMBRA#75, «Il controllo del Motore: quale errore d'azimut la verifica può vedere»,
che decide la verifica e la sua soglia.
Ricerche d'ingresso: [`08-secondo-modo-ombra.md`](08-secondo-modo-ombra.md), che ha misurato
l'errore dentro il Motore e da cui vengono il banco, le Corse e lo script d'analisi.

**Fonti.** Codice di OMBRA su `main` al commit `3d9f1bf5d42468478f692eec7d18bc0f43b0f0c3` (merge
della PR #74), estratto con `git archive`, con la strumentazione descritta in fondo. Ogni `src/…`
senza altra indicazione è relativo a quel commit. Misure del 23 dicembre 2026, `cargo` 1.99.1 in
release su macOS, 6 core.

Tag: `[V]` letto nel codice · `[M]` misurato con comando · `[INF]` inferenza. I numeri di questa
ricerca sono tutti `[M]`, salvo dove è segnato altro.

**In breve.** Un azimut del prisma sbagliato di δ sposta lo scarto di −δ, coppia per coppia: al
centesimo di grado in almeno il 99,98% delle coppie guardate. In media dà lo stesso scarto di un
errore del Motore di −δ. L'errore minimo visto nel 95% delle coppie è lo stesso dell'errore dentro
il Motore, casella per casella: 7,5° in tutte le fasce e a tutte le soglie, tranne 10° in [12,20)
alla soglia 6 e 5° in [40,70] alla soglia 4. A Bastia e sulle 117 posizioni la bandiera di #75 si
alza in tutte le Corse con |δ| da 7,5° in su, a tutte e tre le soglie. Dallo scarto non si capisce
quale delle due parti sbagli.

Una lunghezza sbagliata non sposta lo scarto: lo sparpaglia, con media vicina a zero. Con k = 1,25
non cambia quasi nulla, perché la ricerca della lunghezza arriva comunque a quella giusta: lo scarto
non supera mai 4° con `K_PRISMA`, e li supera in due sole coppie con `K_ATTESA`. Con k = 0,8 li
supera al più nel 2,08% delle coppie di una fascia. Con k = 0,5 e 2 le coppie sono molte: fino al
43,1% di una fascia con `K_PRISMA`, fino al 53,8% con `K_ATTESA`. Nelle Corse vere gli errori di
lunghezza alzano la bandiera di #75 solo a Bastia: in 2 Corse su 4 con `K_PRISMA` 0,5 alla soglia 4,
e in 4, 2 e 0 Corse con `K_ATTESA` 2 alle soglie 4, 5 e 6. Sulle posizioni non la alzano mai.

`[verifica_lunghezza_ombra]` non vede gli errori del prisma. Vede `K_ATTESA` 0,5, 0,8 e 2 su tutte
le coppie del banco e in tutte le Corse. Non vede `K_ATTESA` 1,25 su nessuna coppia del banco, e
nelle Corse lo vede solo d'estate a Bastia e a luglio sulle posizioni.

Per l'errore dentro il Motore uso il modello della Corsa di un edificio della ricerca 08. Senza
errore, con la verifica di #75, nessuno dei 3.870 edifici dà un falso allarme, a nessuna delle tre
soglie. Con un errore di 5° la bandiera si alza nel 100%, 97,7% e 41,8% dei casi alle soglie 4, 5 e
6. Da 7,5° in su si alza sempre.

---

## Che cosa ho misurato

**La verifica.** La Verifica del Motore confronta l'ombra che il Motore proietta per un Edificio
preso da solo con quella di un prisma alto quanto l'Edificio, calcolata sulla geometria continua da
`percorri_l_ombra` (`src/corsa.rs:1291`). `verso_geometrico` (`src/corsa.rs:1453`) cerca il giro
dell'azimut del prisma che sovrappone meglio le due ombre, fino a ±45°; quel giro è lo *scarto*.
La misuro nella forma che #76 descrive come decisa in #75 e non ancora nel codice. La verifica
guarda le coppie (Edificio, Ora) con l'ombra attesa di almeno 12 celle e con N ≥ 20, e alza la
bandiera quando il valore assoluto dello scarto supera la soglia. Provo le soglie 4, 5 e 6°. N è il
disaccordo, in celle, che l'ombra del prisma aggiunge quando la si gira di 12°, preso nel verso che
ne aggiunge meno (`src/corsa.rs:1532-1535`). Sotto le 20 celle (`CELLE_PER_IL_VERSO`,
`src/corsa.rs:1414`) `verso_geometrico` non misura la coppia già a `3d9f1bf` (`src/corsa.rs:1536`).
`[V]`

**Gli errori.** Il Motore resta sano; sbaglia la geometria, cioè il prisma o la lunghezza attesa.
Ciascun errore si legge da una variabile d'ambiente, uno per volta.

| variabile | dove agisce | valori |
|---|---|---|
| `DELTA_A` | gradi sommati all'azimut del prisma dentro `percorri_l_ombra`, in senso orario come l'azimut | 0, ±2,5, ±5, ±7,5, ±10, ±15, ±20, ±30 |
| `K_PRISMA` | lunghezza del prisma moltiplicata per k dentro `percorri_l_ombra` | 0,5, 0,8, 1,25, 2 |
| `K_ATTESA` | valore restituito da `ombra_attesa_m` (`src/corsa.rs:1816`) moltiplicato per k | 0,5, 0,8, 1,25, 2 |

Nel banco le tre variabili diventano un valore per coppia, impostato prima di ogni chiamata; nelle
Corse valgono per tutta la Corsa. I nomi sono miei, sul modello della ricerca 08, che chiamava
`DELTA_B` l'errore dentro il Motore (errore b) e *errore a* quello dalla parte della geometria.

Gli ultimi due errori toccano cose diverse. `K_PRISMA` cambia solo il prisma: la lunghezza attesa,
la finestra dell'ombra isolata e `[verifica_lunghezza_ombra]` restano al valore vero.
`ombra_attesa_m` invece ha una sola chiamata fuori dai test, in `marcia` (`src/corsa.rs:2467`), e
il suo valore entra in quattro punti:

- la lunghezza L che la verifica legge, quindi quali coppie guarda e in quale fascia cadono;
- la finestra dell'ombra isolata, che si allarga oltre l'impronta di 1,15 volte l'attesa più una
  cella (`src/corsa.rs:1863`);
- la ricerca della lunghezza del prisma, da 0,65 a 1,15 volte l'attesa (`src/corsa.rs:1481-1483`);
- il rapporto di `[verifica_lunghezza_ombra]`, che divide per l'attesa la lunghezza misurata.

`percorri_l_ombra`, fuori dai test, ha due chiamate soltanto, tutte e due in `verso_geometrico`
(`src/corsa.rs:1486` e `1519`): un errore iniettato lì tocca la sola Verifica del Motore. `[V]`

**Le fasce.** L è l'ombra attesa in celle, `ombra_attesa_m` diviso per il passo: quella che la
verifica legge, quindi con `K_ATTESA` è k volte quella vera. Le fasce sono [12,20), [20,40) e
[40,70]. Con k = 2, L arriva a 140 celle, e le coppie oltre le 70 stanno in una fascia a parte,
«oltre 70».

**Il banco.** È il banco della potenza della ricerca 08 (`08-secondo-modo-ombra.md:54-58`): 167
forme, altezze 3, 6, 10, 20 e 40 m, passo 1 e 2 m, sole da 10 a 75° ogni 5°, un azimut ogni 15°
con lo sfalsamento della ricerca 08. Una coppia entra se, con il prisma e il Motore sani, l'ombra
del Motore non è vuota e `[verifica_lunghezza_ombra]` ne misura il rapporto, come nella ricerca 08.
Le coppie vanno da 6 a 70 celle di ombra vera invece che da 4: con k = 2 servono le ombre vere da
6 celle per riempire la fascia [12,20). Per ogni coppia il banco calcola una volta l'ombra del
Motore e la confronta con il prisma sbagliato da ciascuno dei 23 errori. Sono 300.600 coppie:
184.368 con almeno 12 celle d'ombra vera e 116.232 fra 6 e 12. Il banco ha girato in 12.513 s.

**Le Corse.** Per ciascuno dei 23 errori ho rifatto le quattro Corse di Bastia (due Scenari per
due Periodi, sul file EPW di Perugia) e le 117 posizioni di `temp_rumore_reale` per gennaio e
luglio, un Edificio basso attorno a uno alto: 238 Corse per errore, 5.474 in tutto, con una riga
per ogni coppia di cui la Corsa calcola lo scarto. I 22 errori diversi da zero sono girati due alla
volta, accanto al banco, in 5.267 s: per ciascun errore da 11 a 14 s per Bastia e da 447 a 508 s per
le posizioni.

**Lo scarto con il segno.** Il segno del giro dice da che parte il prisma va girato per coprire
l'ombra del Motore. Con `DELTA_A` = +δ il prisma è già girato di δ in senso orario, e il giro che lo
riporta sull'ombra è circa −δ. Un errore della geometria di +δ dà quindi, in media, lo stesso scarto
di un errore del Motore di −δ.

## Verifiche fatte prima dei giri lunghi

Tutte superate. Senza errore, il codice a `3d9f1bf` con la strumentazione doveva ridare i numeri
della ricerca 08 prima che mi fidassi del resto.

1. **Il banco a errore zero.** Su sei forme, cinque delle quali nel banco della potenza della
   ricerca 08, le 5.520 coppie comuni con almeno 12 celle d'ombra danno gli stessi L, rapporto,
   scarto e N del file della ricerca 08. Sul banco intero tornano tutte e 184.368 le coppie con
   almeno 12 celle: stesse coppie, e per ciascuna gli stessi quattro valori. Il rumore massimo con
   il criterio delle 20 celle è 3,5° in [12,20), come nella ricerca 08.
2. **Bastia a errore zero.** Nel Giornale, i campi `coppie_geometriche` e
   `scarto_geometrico_massimo_gradi` di `[verifica_ombra]` danno 20 coppie e 2,0° d'estate, 26
   coppie e 2,5° d'inverno, nei due Scenari, come nella ricerca 08; `[verifica_lunghezza_ombra]` non
   alza la bandiera. Le 140 righe per coppia e il Giornale coincidono riga per riga con quelli della
   ricerca 08.
3. **Le posizioni a errore zero.** Le 3.510 righe per coppia e le 234 righe del Giornale coincidono
   con quelle della ricerca 08.
4. **Le Corse con l'errore.** Su tutte le 5.474 Corse, le righe per coppia riproducono il numero di
   coppie e il massimo dello scarto che il Giornale riporta in quei due campi.
5. **Il livello di Corsa della ricerca 08.** Lo script, sui due file di banco della ricerca 08,
   ridà la riga «solo L ≥ 12, soglia 4, N ≥ 0» (`08-secondo-modo-ombra.md:214`): 3.870 edifici,
   nessun falso allarme, 0,5% a 2,5° e 100% da 5° in su.
6. **Lo script d'analisi** ha una prova della propria logica (`--selftest`), estesa alle parti
   nuove: la lettura del banco con gli errori, le fasce lette dalla verifica, le quote, l'errore
   minimo visto, le Corse.

## 1. L'azimut del prisma sbagliato di δ

**Lo scarto si sposta di −δ, coppia per coppia.** Prendo le coppie che la verifica guarda sia senza
errore sia con `DELTA_A` = δ. Per ogni δ, in almeno il 99,98% di queste coppie lo scarto con
l'errore è lo scarto senza errore meno δ, al centesimo di grado. Con ±15 e ±30° vale per tutte le
184.368.

Il guadagno è quindi −1. Calcolato come nella ricerca 08 (`08-secondo-modo-ombra.md:271`), media
con segno divisa per l'errore, va da −1,048 a −0,952 a 2,5° in [12,20) e si stringe verso −1 con
l'ampiezza e con la fascia: a 30° in [40,70] è fra −1,001 e −0,999. La differenza fra i due segni
viene dalla media senza errore, che è −0,12° in [12,20), −0,08° in [20,40) e −0,02° in [40,70].
Tolta questa, (media a +δ − media a −δ) / 2δ vale −1,000 in tutte le fasce e a tutte le ampiezze.

**La distribuzione, per errore e per fascia.** Senza errore la verifica guarda tutte le coppie
delle tre fasce: 64.128, 80.160 e 40.080. p50, p95, p99 e massimo sono dello scarto in valore
assoluto, in gradi; la media è con il segno; le quote oltre soglia sono sulle coppie guardate. Le
quote sono arrotondate al centesimo, qui e nelle tabelle dei reperti 2 e 3: 0,00% può nascondere
qualche coppia, e allora il massimo supera la soglia.

| δ | fascia | guardate | media con segno | p50 | p95 | p99 | max | > 4° | > 5° | > 6° |
|---|---|---|---|---|---|---|---|---|---|---|
| −30 | [12,20) | 64.128 | 29,88 | 30,0 | 31,5 | 32,0 | 33,5 | 100,00% | 100,00% | 100,00% |
| −30 | [20,40) | 80.160 | 29,92 | 30,0 | 30,5 | 31,0 | 31,5 | 100,00% | 100,00% | 100,00% |
| −30 | [40,70] | 40.080 | 29,98 | 30,0 | 30,5 | 30,5 | 30,5 | 100,00% | 100,00% | 100,00% |
| −20 | [12,20) | 64.126 | 19,88 | 20,0 | 21,5 | 22,0 | 24,0 | 100,00% | 100,00% | 100,00% |
| −20 | [20,40) | 80.160 | 19,92 | 20,0 | 20,5 | 21,0 | 21,5 | 100,00% | 100,00% | 100,00% |
| −20 | [40,70] | 40.080 | 19,98 | 20,0 | 20,5 | 20,5 | 20,5 | 100,00% | 100,00% | 100,00% |
| −15 | [12,20) | 64.128 | 14,88 | 15,0 | 16,5 | 17,0 | 18,5 | 100,00% | 100,00% | 100,00% |
| −15 | [20,40) | 80.160 | 14,92 | 15,0 | 15,5 | 16,0 | 16,5 | 100,00% | 100,00% | 100,00% |
| −15 | [40,70] | 40.080 | 14,98 | 15,0 | 15,5 | 15,5 | 15,5 | 100,00% | 100,00% | 100,00% |
| −10 | [12,20) | 64.122 | 9,88 | 10,0 | 11,5 | 12,0 | 13,5 | 100,00% | 100,00% | 100,00% |
| −10 | [20,40) | 80.160 | 9,92 | 10,0 | 10,5 | 11,0 | 11,5 | 100,00% | 100,00% | 100,00% |
| −10 | [40,70] | 40.080 | 9,98 | 10,0 | 10,5 | 10,5 | 10,5 | 100,00% | 100,00% | 100,00% |
| −7,5 | [12,20) | 64.124 | 7,38 | 7,5 | 9,0 | 9,5 | 10,5 | 100,00% | 99,96% | 84,38% |
| −7,5 | [20,40) | 80.160 | 7,42 | 7,5 | 8,0 | 8,5 | 9,0 | 100,00% | 100,00% | 99,80% |
| −7,5 | [40,70] | 40.080 | 7,48 | 7,5 | 8,0 | 8,0 | 8,0 | 100,00% | 100,00% | 100,00% |
| −5 | [12,20) | 64.126 | 4,88 | 5,0 | 6,5 | 7,0 | 9,0 | 68,17% | 38,37% | 7,84% |
| −5 | [20,40) | 80.160 | 4,92 | 5,0 | 5,5 | 6,0 | 6,5 | 94,32% | 21,91% | 0,00% |
| −5 | [40,70] | 40.080 | 4,98 | 5,0 | 5,5 | 5,5 | 5,5 | 100,00% | 6,65% | 0,00% |
| −2,5 | [12,20) | 64.124 | 2,38 | 2,5 | 4,0 | 4,5 | 6,0 | 1,95% | 0,00% | 0,00% |
| −2,5 | [20,40) | 80.160 | 2,42 | 2,5 | 3,0 | 3,5 | 4,0 | 0,00% | 0,00% | 0,00% |
| −2,5 | [40,70] | 40.080 | 2,48 | 2,5 | 3,0 | 3,0 | 3,0 | 0,00% | 0,00% | 0,00% |
| 0 | [12,20) | 64.128 | −0,12 | 1,0 | 1,5 | 2,0 | 3,5 | 0,00% | 0,00% | 0,00% |
| 0 | [20,40) | 80.160 | −0,08 | 0,5 | 1,0 | 1,0 | 1,5 | 0,00% | 0,00% | 0,00% |
| 0 | [40,70] | 40.080 | −0,02 | 0,0 | 0,5 | 0,5 | 0,5 | 0,00% | 0,00% | 0,00% |
| +2,5 | [12,20) | 64.128 | −2,62 | 2,5 | 4,0 | 4,0 | 5,0 | 0,16% | 0,00% | 0,00% |
| +2,5 | [20,40) | 80.160 | −2,58 | 2,5 | 3,5 | 3,5 | 4,0 | 0,00% | 0,00% | 0,00% |
| +2,5 | [40,70] | 40.080 | −2,52 | 2,5 | 3,0 | 3,0 | 3,0 | 0,00% | 0,00% | 0,00% |
| +5 | [12,20) | 64.122 | −5,12 | 5,0 | 6,5 | 6,5 | 7,5 | 74,79% | 49,90% | 15,62% |
| +5 | [20,40) | 80.160 | −5,08 | 5,0 | 6,0 | 6,0 | 6,5 | 95,24% | 35,79% | 0,20% |
| +5 | [40,70] | 40.080 | −5,02 | 5,0 | 5,5 | 5,5 | 5,5 | 100,00% | 10,52% | 0,00% |
| +7,5 | [12,20) | 64.124 | −7,62 | 7,5 | 9,0 | 9,0 | 10,0 | 100,00% | 100,00% | 92,16% |
| +7,5 | [20,40) | 80.160 | −7,58 | 7,5 | 8,5 | 8,5 | 9,0 | 100,00% | 100,00% | 100,00% |
| +7,5 | [40,70] | 40.080 | −7,52 | 7,5 | 8,0 | 8,0 | 8,0 | 100,00% | 100,00% | 100,00% |
| +10 | [12,20) | 64.126 | −10,12 | 10,0 | 11,5 | 11,5 | 12,5 | 100,00% | 100,00% | 99,99% |
| +10 | [20,40) | 80.160 | −10,08 | 10,0 | 11,0 | 11,0 | 11,5 | 100,00% | 100,00% | 100,00% |
| +10 | [40,70] | 40.080 | −10,02 | 10,0 | 10,5 | 10,5 | 10,5 | 100,00% | 100,00% | 100,00% |
| +15 | [12,20) | 64.128 | −15,12 | 15,0 | 16,5 | 16,5 | 17,5 | 100,00% | 100,00% | 100,00% |
| +15 | [20,40) | 80.160 | −15,08 | 15,0 | 16,0 | 16,0 | 16,5 | 100,00% | 100,00% | 100,00% |
| +15 | [40,70] | 40.080 | −15,02 | 15,0 | 15,5 | 15,5 | 15,5 | 100,00% | 100,00% | 100,00% |
| +20 | [12,20) | 64.122 | −20,12 | 20,0 | 21,5 | 21,5 | 22,5 | 100,00% | 100,00% | 100,00% |
| +20 | [20,40) | 80.160 | −20,08 | 20,0 | 21,0 | 21,0 | 21,5 | 100,00% | 100,00% | 100,00% |
| +20 | [40,70] | 40.080 | −20,02 | 20,0 | 20,5 | 20,5 | 20,5 | 100,00% | 100,00% | 100,00% |
| +30 | [12,20) | 64.128 | −30,12 | 30,0 | 31,5 | 31,5 | 32,5 | 100,00% | 100,00% | 100,00% |
| +30 | [20,40) | 80.160 | −30,08 | 30,0 | 31,0 | 31,0 | 31,5 | 100,00% | 100,00% | 100,00% |
| +30 | [40,70] | 40.080 | −30,02 | 30,0 | 30,5 | 30,5 | 30,5 | 100,00% | 100,00% | 100,00% |

Il prisma girato cambia N di poco: in [12,20) le coppie guardate scendono al più di sei, a 64.122;
nelle altre due fasce restano tutte. Con nessuno dei 23 errori una coppia guardata resta senza
stima.

**L'errore minimo visto nel 95% delle coppie**, con il segno peggiore: fra +δ e −δ conta quello
che la soglia vede in meno coppie. Fra parentesi c'è la quota al punto della griglia che precede il
minimo.

| fascia | soglia 4 | soglia 5 | soglia 6 |
|---|---|---|---|
| [12,20) | 7,5° (a 5°: 68,2%) | 7,5° (a 5°: 38,4%) | 10° (a 7,5°: 84,4%) |
| [20,40) | 7,5° (a 5°: 94,3%) | 7,5° (a 5°: 21,9%) | 7,5° (a 5°: 0,0%) |
| [40,70] | 5° (a 2,5°: 0,0%) | 7,5° (a 5°: 6,7%) | 7,5° (a 5°: 0,0%) |

Casella per casella sono i valori dell'errore dentro il Motore con la stessa verifica (reperto 5).
A 2,5°, con il segno peggiore (+2,5), la verifica vede lo 0,2% delle coppie in [12,20) alla soglia
4, e nessuna coppia altrove.

**I due segni non danno la stessa quota.** A 5° in [12,20), alla soglia 5, lo scarto supera la
soglia nel 49,90% delle coppie con +5 e nel 38,37% con −5. La tabella dell'errore minimo prende
sempre il segno peggiore.

**Dallo scarto non si capisce chi sbaglia.** Con guadagno −1 un errore della geometria di +δ dà in
media lo scarto che darebbe un errore del Motore di −δ, che ha guadagno 1,00
(`08-secondo-modo-ombra.md:175`). Una Corsa che alza la bandiera sa che Motore e prisma non
concordano, e non sa quale dei due sbagli. `[INF]` dai guadagni; coppia per coppia no (ricerca 10).

## 2. La lunghezza del prisma sbagliata di k

`K_PRISMA` cambia solo il prisma: L, le fasce, la finestra e `[verifica_lunghezza_ombra]` restano
quelli veri, e la base delle fasce è la stessa dell'errore zero. Accanto alle coppie guardate c'è la
loro quota sulla base.

| k | fascia | guardate | media con segno | p50 | p95 | p99 | max | > 4° | > 5° | > 6° |
|---|---|---|---|---|---|---|---|---|---|---|
| 0,5 | [12,20) | 58.297 (90,9%) | −0,22 | 3,0 | 15,0 | 26,0 | 46,0 | 43,14% | 36,83% | 31,66% |
| 0,5 | [20,40) | 79.798 (99,5%) | 0,02 | 1,5 | 13,5 | 23,5 | 48,0 | 24,49% | 20,42% | 15,95% |
| 0,5 | [40,70] | 40.080 (100,0%) | 0,04 | 0,5 | 8,0 | 17,0 | 43,5 | 9,48% | 8,35% | 7,03% |
| 0,8 | [12,20) | 63.917 (99,7%) | −0,16 | 1,0 | 3,5 | 5,0 | 13,5 | 2,08% | 0,78% | 0,44% |
| 0,8 | [20,40) | 80.160 (100,0%) | −0,00 | 0,5 | 2,0 | 4,5 | 12,0 | 1,02% | 0,40% | 0,23% |
| 0,8 | [40,70] | 40.080 (100,0%) | −0,01 | 0,0 | 1,0 | 2,5 | 7,0 | 0,30% | 0,17% | 0,01% |
| 1,25 | [12,20) | 64.128 (100,0%) | −0,13 | 1,0 | 1,5 | 2,0 | 3,5 | 0,00% | 0,00% | 0,00% |
| 1,25 | [20,40) | 80.160 (100,0%) | −0,07 | 0,5 | 1,0 | 1,0 | 2,5 | 0,00% | 0,00% | 0,00% |
| 1,25 | [40,70] | 40.080 (100,0%) | −0,01 | 0,0 | 0,5 | 0,5 | 0,5 | 0,00% | 0,00% | 0,00% |
| 2 | [12,20) | 60.679 (94,6%) | −0,21 | 2,0 | 15,5 | 28,0 | 47,5 | 25,85% | 23,18% | 18,86% |
| 2 | [20,40) | 77.668 (96,9%) | −0,06 | 1,0 | 11,0 | 22,5 | 44,5 | 15,33% | 12,70% | 10,21% |
| 2 | [40,70] | 39.902 (99,6%) | −0,02 | 0,0 | 3,5 | 12,5 | 37,5 | 4,35% | 3,79% | 3,45% |

**Con k = 1,25 non cambia quasi nulla.** Nessuna coppia supera 4°, e la distribuzione è quella senza
errore, con il massimo al più 1° più alto. `verso_geometrico` prova prismi lunghi da 0,65 a 1,15
volte l'attesa (`src/corsa.rs:1481-1483`). Con k = 1,25 ne prova da 0,81 a 1,44 volte l'ombra vera,
e fra questi c'è quello della lunghezza giusta. Per la stessa ragione l'errore dovrebbe sparire per
ogni k da 1/1,15 = 0,87 a 1/0,65 = 1,54. `[INF]` dal codice: fra 0,8 e 1,25 non ho misurato nessun
altro valore. La ricerca 10, per `K_PRISMA`, trova scarti oltre 4° già a 1,5.

**Con k = 0,8 la ricerca non arriva alla lunghezza giusta**, perché si ferma a 0,92 volte l'ombra
vera. Il centro della distribuzione resta dov'era: p50 di 1,0, 0,5 e 0,0° nelle tre fasce, come
senza errore. La coda invece si allunga. Lo scarto supera 4° nel 2,08% delle coppie in [12,20),
nell'1,02% in [20,40) e nello 0,30% in [40,70], con massimi di 13,5, 12,0 e 7,0°.

**Con k = 0,5 e 2 gli scarti spuri sono molti.** Superano 4° il 43,14%, il 24,49% e il 9,48% delle
coppie con k = 0,5, il 25,85%, il 15,33% e il 4,35% con k = 2. I massimi arrivano a 48°, cioè al
limite della ricerca del giro più un passo grosso (`src/corsa.rs:1401-1403`, `[INF]`). La media con
segno resta fra −0,22 e +0,04°, perché gli scarti cadono da tutte e due le parti. Un prisma di
lunghezza sbagliata non somiglia quindi a un azimut sbagliato, che sposta tutte le coppie dalla
stessa parte.

**N si calcola sul prisma sbagliato**, e l'errore cambia anche le coppie guardate. Con k = 0,5 la
verifica guarda il 90,9% delle coppie in [12,20), con k = 2 il 94,6%, con k = 0,8 il 99,7%.

**`[verifica_lunghezza_ombra]` non vede l'errore.** Con tutti e quattro i k nessuna coppia del
banco ha il rapporto fuori da [0,65; 1,15]. La verifica della lunghezza confronta l'ombra del
Motore con `ombra_attesa_m` (`src/corsa.rs:1895`) e il prisma non lo usa. `[V]`

## 3. La lunghezza attesa sbagliata di k

`K_ATTESA` sposta L, quindi anche le fasce: con k = 2 una coppia cade nella fascia del doppio della
sua ombra vera. La base cambia con k. Con 0,5 la verifica guarda le ombre vere da 24 celle in su, e
le fasce [40,70] e «oltre 70» restano vuote. Con 2 entrano tutte le 300.600 coppie del banco, da 6
celle in su, e 48.096 cadono oltre le 70. La colonna «fuori da [0,65; 1,15]» è la quota della base
con il rapporto di `[verifica_lunghezza_ombra]` fuori da quel campo.

| k | fascia (L letta) | guardate | fuori da [0,65; 1,15] | media con segno | p50 | p95 | p99 | max | > 4° | > 5° | > 6° |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0,5 | [12,20) | 48.092 | 100,0% | 0,07 | 1,5 | 12,0 | 21,5 | 47,0 | 21,92% | 17,61% | 12,54% |
| 0,5 | [20,40) | 40.080 | 100,0% | 0,04 | 0,5 | 8,0 | 17,0 | 43,5 | 9,48% | 8,35% | 7,03% |
| 0,5 | [40,70] | 0 | — | — | — | — | — | — | — | — | — |
| 0,5 | oltre 70 | 0 | — | — | — | — | — | — | — | — | — |
| 0,8 | [12,20) | 68.136 | 100,0% | −0,07 | 1,0 | 2,5 | 4,5 | 12,5 | 1,19% | 0,48% | 0,28% |
| 0,8 | [20,40) | 64.128 | 100,0% | 0,01 | 0,5 | 2,0 | 3,5 | 11,5 | 0,76% | 0,30% | 0,12% |
| 0,8 | [40,70] | 24.048 | 100,0% | −0,00 | 0,0 | 1,0 | 2,5 | 5,0 | 0,07% | 0,00% | 0,00% |
| 0,8 | oltre 70 | 0 | — | — | — | — | — | — | — | — | — |
| 1,25 | [12,20) | 72.136 | 0,0% | −0,03 | 1,0 | 2,0 | 2,5 | 5,5 | 0,00% | 0,00% | 0,00% |
| 1,25 | [20,40) | 92.184 | 0,0% | −0,05 | 0,5 | 1,5 | 1,5 | 2,5 | 0,00% | 0,00% | 0,00% |
| 1,25 | [40,70] | 48.096 | 0,0% | −0,05 | 0,0 | 0,5 | 0,5 | 1,0 | 0,00% | 0,00% | 0,00% |
| 1,25 | oltre 70 | 16.032 | 0,0% | 0,01 | 0,0 | 0,5 | 0,5 | 0,5 | 0,00% | 0,00% | 0,00% |
| 2 | [12,20) | 72.130 | 100,0% | −0,28 | 5,0 | 22,0 | 34,0 | 47,5 | 53,83% | 48,94% | 43,53% |
| 2 | [20,40) | 108.216 | 100,0% | −0,17 | 2,5 | 17,0 | 29,5 | 48,0 | 35,08% | 30,81% | 25,74% |
| 2 | [40,70] | 72.144 | 100,0% | −0,07 | 1,0 | 11,0 | 22,5 | 44,5 | 18,54% | 15,29% | 11,50% |
| 2 | oltre 70 | 48.096 | 100,0% | −0,04 | 0,0 | 4,5 | 13,5 | 41,5 | 5,45% | 4,63% | 4,29% |

**`[verifica_lunghezza_ombra]` vede tre errori su quattro.** Con k = 0,5, 0,8 e 2 tutte le coppie
del banco hanno il rapporto fuori da [0,65; 1,15], in ogni fascia. Con k = 1,25 non ne ha fuori
nessuna. Il rapporto si divide per k, e per scendere sotto 0,65 servirebbe un rapporto senza errore
sotto 0,81. `[INF]`

**La Verifica del Motore vede poco con k = 1,25 e 0,8, di più con 0,5 e 2.** Con k = 1,25 la ricerca
della lunghezza copre quella giusta, come con `K_PRISMA` 1,25. Solo due coppie su 72.136 in [12,20)
superano 4 e 5°. Sono lo stesso edificio, `rett 2x100` alto 10 m a passo 2 m, con il sole a 25°
d'altezza e a due azimut opposti. L'ombra vera è di 10,7 celle, l'errore la porta a 13,4 e la fa
entrare in [12,20), e lo scarto è 5,5°.

Con k = 0,8 gli scarti oltre 4° sono l'1,19%, lo 0,76% e lo 0,07% delle coppie, meno che con
`K_PRISMA` 0,8. Con k = 0,5 sono il 21,92% e il 9,48%. La fascia [20,40) di `K_ATTESA` 0,5 contiene
le stesse coppie della fascia [40,70] di `K_PRISMA` 0,5, e lo scarto coincide su 40.077 coppie su
40.080. Su quelle coppie conta solo che il prisma provato sia corto: la finestra più stretta non
sposta lo scarto. `[INF]`

Con k = 2 gli scarti sono i più grandi: oltre 4° nel 53,83% delle coppie in [12,20), con p50 di
5,0°, e nel 5,45% oltre le 70 celle. Sono più che con `K_PRISMA` 2 perché la fascia [12,20) letta
contiene le ombre vere da 6 a 10 celle. `[INF]`

## 4. Le Corse: Bastia e le posizioni

**Bastia.** Il massimo dello scarto fra le coppie guardate, con il numero di coppie guardate fra
parentesi, e quante delle quattro Corse alzano la bandiera. I due Scenari danno gli stessi numeri, e
ciascuna casella del massimo vale per tutti e due. L'ultima colonna è la bandiera di
`[verifica_lunghezza_ombra]` letta dal Giornale.

| errore | estate | inverno | > 4° | > 5° | > 6° | `[verifica_lunghezza_ombra]` |
|---|---|---|---|---|---|---|
| δ −30 | 30,5 (8) | 30,5 (22) | 4 | 4 | 4 | 0 |
| δ −20 | 20,5 (8) | 20,5 (22) | 4 | 4 | 4 | 0 |
| δ −15 | 15,5 (8) | 15,5 (22) | 4 | 4 | 4 | 0 |
| δ −10 | 10,5 (8) | 12,0 (22) | 4 | 4 | 4 | 0 |
| δ −7,5 | 8,0 (8) | 9,5 (22) | 4 | 4 | 4 | 0 |
| δ −5 | 5,5 (8) | 5,5 (22) | 4 | 4 | 0 | 0 |
| δ −2,5 | 3,0 (8) | 3,0 (22) | 0 | 0 | 0 | 0 |
| nessuno | 1,0 (8) | 2,0 (22) | 0 | 0 | 0 | 0 |
| δ +2,5 | 3,5 (8) | 4,5 (22) | 2 | 0 | 0 | 0 |
| δ +5 | 6,0 (8) | 6,5 (22) | 4 | 4 | 2 | 0 |
| δ +7,5 | 8,5 (8) | 9,5 (22) | 4 | 4 | 4 | 0 |
| δ +10 | 11,0 (8) | 12,0 (22) | 4 | 4 | 4 | 0 |
| δ +15 | 16,0 (8) | 17,0 (22) | 4 | 4 | 4 | 0 |
| δ +20 | 21,0 (8) | 21,5 (20) | 4 | 4 | 4 | 0 |
| δ +30 | 31,0 (8) | 32,0 (20) | 4 | 4 | 4 | 0 |
| `K_PRISMA` 0,5 | 5,0 (8) | 0,5 (3) | 2 | 0 | 0 | 0 |
| `K_PRISMA` 0,8 | 1,0 (8) | 2,0 (22) | 0 | 0 | 0 | 0 |
| `K_PRISMA` 1,25 | 1,0 (8) | 2,0 (22) | 0 | 0 | 0 | 0 |
| `K_PRISMA` 2 | 3,0 (8) | 3,5 (22) | 0 | 0 | 0 | 0 |
| `K_ATTESA` 0,5 | 1,5 (2) | 0,5 (2) | 0 | 0 | 0 | 4 |
| `K_ATTESA` 0,8 | 1,0 (4) | 1,0 (8) | 0 | 0 | 0 | 4 |
| `K_ATTESA` 1,25 | 1,5 (12) | 2,0 (24) | 0 | 0 | 0 | 2 |
| `K_ATTESA` 2 | 5,0 (22) | 5,5 (34) | 4 | 2 | 0 | 4 |

Senza errore la verifica guarda 8 coppie d'estate e 22 d'inverno: le altre coppie che la Corsa
misura hanno l'ombra sotto le 12 celle o N sotto 20. Il massimo è 1,0° d'estate e 2,0° d'inverno.
Con `DELTA_A` il massimo supera |δ| di 0,5–2,0°, quanto il rumore senza errore. La bandiera si
alza in tutte e quattro le Corse da |δ| = 7,5° alle tre soglie, e da 5° alle soglie 4 e 5. A +2,5°
la alzano alla soglia 4 le due Corse d'inverno.

`K_PRISMA` 0,5 abbassa N: d'inverno restano 3 coppie guardate su 22. `K_ATTESA` sposta le coppie
guardate, perché sposta L: con k = 0,5 ne restano 2 per stagione, con k = 2 diventano 22 e 34.

**`[verifica_lunghezza_ombra]` con `K_ATTESA`.** Senza errore Bastia misura rapporti da 0,796 a
1,004 d'estate, su 36 coppie, e da 0,866 a 0,982 d'inverno, su 34. Con l'errore:

| `K_ATTESA` | estate: coppie, rapporti | inverno: coppie, rapporti | bandiera |
|---|---|---|---|
| 0,5 | 16, da 1,380 a 1,547 | 28, da 1,448 a 1,923 | 4 Corse su 4 |
| 0,8 | 30, da 0,995 a 1,255 | 34, da 1,083 a 1,227 | 4 su 4 |
| 1,25 | 42, da 0,490 a 0,803 | 34, da 0,693 a 0,785 | 2 su 4, d'estate |
| 2 | 60, da 0,306 a 0,502 | 34, da 0,433 a 0,491 | 4 su 4 |

D'inverno le coppie restano 34 per k da 0,8 a 2, e i rapporti estremi sono quelli senza errore
divisi per k, alla terza cifra. Con k = 0,5 non lo sono: le coppie scendono a 28, e il rapporto più
basso è 1,448 invece di 0,866 / 0,5 = 1,732. `[INF]` dall'aritmetica sui rapporti misurati. Con
k = 0,5 la finestra dell'ombra isolata si allarga oltre l'impronta di 0,575 volte l'ombra vera più
una cella, e può tagliare l'ombra del Motore; non l'ho verificato.

D'estate le coppie cambiano perché la Corsa misura solo le ombre attese di almeno 4 celle
(`coppie_corte`). Con k = 1,25 entrano sei ombre vere più corte, con k = 0,5 ne escono venti. Con k
= 1,25 la bandiera d'estate si alzerebbe anche senza le sei coppie nuove, perché il rapporto più
basso senza errore diventa 0,796 / 1,25 = 0,637, sotto 0,65. `[INF]` dall'aritmetica sui rapporti
misurati.

**Le posizioni.** 234 Corse per errore, tutte con almeno una coppia guardata. Per la verifica sono
due Corse distinte, gennaio e luglio.

| errore | massimo, gennaio | massimo, luglio | > 4° | > 5° | > 6° | `[verifica_lunghezza_ombra]` |
|---|---|---|---|---|---|---|
| δ −30 | 30,0 | 31,0 | 234 | 234 | 234 | 0 |
| δ −20 | 20,0 | 21,0 | 234 | 234 | 234 | 0 |
| δ −15 | 15,0 | 16,0 | 234 | 234 | 234 | 0 |
| δ −10 | 10,0 | 11,0 | 234 | 234 | 234 | 0 |
| δ −7,5 | 7,5 | 8,5 | 234 | 234 | 234 | 0 |
| δ −5 | 5,0 | 6,0 | 234 | 117 | 0 | 0 |
| δ −2,5 | 2,5 | 3,5 | 0 | 0 | 0 | 0 |
| nessuno | 0,0 | 1,0 | 0 | 0 | 0 | 0 |
| δ +2,5 | 2,5 | 2,5 | 0 | 0 | 0 | 0 |
| δ +5 | 5,0 | 5,0 | 234 | 0 | 0 | 0 |
| δ +7,5 | 7,5 | 7,5 | 234 | 234 | 234 | 0 |
| δ +10 | 10,0 | 10,0 | 234 | 234 | 234 | 0 |
| δ +15 | 15,0 | 15,0 | 234 | 234 | 234 | 0 |
| δ +20 | 20,0 | 20,0 | 234 | 234 | 234 | 0 |
| δ +30 | 30,0 | 30,0 | 234 | 234 | 234 | 0 |
| `K_PRISMA` 0,5 | 1,5 | 0,5 | 0 | 0 | 0 | 0 |
| `K_PRISMA` 0,8 | 0,5 | 1,5 | 0 | 0 | 0 | 0 |
| `K_PRISMA` 1,25 | 0,0 | 2,0 | 0 | 0 | 0 | 0 |
| `K_PRISMA` 2 | 0,0 | 2,0 | 0 | 0 | 0 | 0 |
| `K_ATTESA` 0,5 | 1,5 | 0,5 | 0 | 0 | 0 | 234 |
| `K_ATTESA` 0,8 | 0,5 | 1,0 | 0 | 0 | 0 | 234 |
| `K_ATTESA` 1,25 | 0,5 | 2,0 | 0 | 0 | 0 | 117 |
| `K_ATTESA` 2 | 3,0 | 4,0 | 0 | 0 | 0 | 234 |

Con `K_ATTESA` 1,25 la bandiera di `[verifica_lunghezza_ombra]` si alza a luglio e non a gennaio. Il
rapporto più basso è 0,639 a luglio e 0,693 a gennaio, contro 0,852 e 0,866 senza errore. Lo 0,639
viene da una coppia che entra solo con l'errore: l'edificio basso con il sole a 38,8°, la cui ombra
vera di 3,7 celle diventa di 4,7 e passa il minimo di 4. Le altre coppie di luglio si fermano a
0,852 / 1,25 = 0,682, dentro il campo.

In nessuna delle 5.474 Corse si alza la bandiera che `[verifica_ombra]` ha a `3d9f1bf`.

## 5. L'errore dentro il Motore, a livello di Corsa

È il modello della Corsa di un edificio della ricerca 08 (`08-secondo-modo-ombra.md:195-202`): un
edificio del banco visto sotto 12 soli estratti a caso fra i suoi. Il falso allarme viene dal banco
del rumore, la potenza dal banco della potenza, con il segno peggiore. Lo ricavo dai due file di
banco della ricerca 08, senza rifare il calcolo. La prima riga è quella della ricerca 08, senza
criterio su N, e torna uguale; le altre sono la verifica di #75.

| verifica | edifici | con un falso allarme | falso allarme, 1 / 3 / 10 edifici | errore 2,5° | 5° | 7,5° | da 10° in su |
|---|---|---|---|---|---|---|---|
| L ≥ 12, soglia 4, ogni N (ricerca 08) | 3.870 | 0 | 0 / 0 / 0 | 0,5% | 100% | 100% | 100% |
| L ≥ 12, N ≥ 20, soglia 4 | 3.870 | 0 | 0 / 0 / 0 | 0,5% | 100% | 100% | 100% |
| L ≥ 12, N ≥ 20, soglia 5 | 3.870 | 0 | 0 / 0 / 0 | 0,0% | 97,7% | 100% | 100% |
| L ≥ 12, N ≥ 20, soglia 6 | 3.870 | 0 | 0 / 0 / 0 | 0,0% | 41,8% | 100% | 100% |

Il criterio delle 20 celle non cambia nulla alla soglia 4, perché sopra le 12 celle guarda quasi
tutte le coppie (`08-secondo-modo-ombra.md:297-298`). I 3.870 edifici sono quelli del banco del
rumore con almeno 12 coppie guardate. Zero edifici con un falso allarme su 3.870 danno, con la
regola del tre, un limite superiore dello 0,08% per edificio. `[INF]`

Per coppia, con la stessa verifica, l'errore del Motore minimo visto nel 95% delle coppie guardate
e i falsi allarmi senza errore sono:

| fascia | soglia 4 | soglia 5 | soglia 6 | falsi allarmi |
|---|---|---|---|---|
| [12,20) | 7,5° | 7,5° | 10° | 0 su 495.352 |
| [20,40) | 7,5° | 7,5° | 7,5° | 0 su 619.200 |
| [40,70] | 5° | 7,5° | 7,5° | 0 su 309.600 |

I falsi allarmi sono zero a tutte e tre le soglie, perché il rumore massimo delle tre fasce è 3,5°.

## Assunzioni e scelte dichiarate

- **I nomi delle variabili e il segno di δ** sono miei, e sono quelli della tabella de «Gli
  errori». δ positivo gira il prisma in senso orario.
- **Come `K_PRISMA` allunga il prisma.** `verso_geometrico` chiede a `percorri_l_ombra` un prisma
  lungo 1,15 volte l'attesa e ne divide i punti in intervalli di lunghezza, a partire dalla
  distanza oltre l'impronta che `percorri_l_ombra` riporta. Ho moltiplicato per k ogni lunghezza
  chiesta, e ho diviso per k la distanza riportata, che torna così nella scala del chiamante. Ogni
  lunghezza provata diventa k volte quella che `verso_geometrico` crede di provare, e la ricerca
  copre da 0,65k a 1,15k volte l'ombra vera. L'alternativa era allungare solo il prisma più lungo.
  Avrebbe ammucchiato i punti in più nell'ultimo intervallo, che `verso_geometrico` tronca: un
  errore diverso da quello che il ticket chiede, prodotto dalla strumentazione.
- **N si calcola sul prisma sbagliato.** `verso_geometrico` ricava N con la stessa
  `percorri_l_ombra` (`src/corsa.rs:1519-1535`), quindi ogni errore del prisma entra anche nel
  criterio che decide quali coppie guardare. Non è una scelta mia: viene dal punto in cui il
  ticket chiede di iniettare l'errore.
- **Il banco parte da 6 celle d'ombra vera**, non da 4 come quello della ricerca 08, e ha la fascia
  «oltre 70», che il ticket non chiede. Servono tutte e due a `K_ATTESA` 2.
- **Visto vuol dire |scarto| > soglia**, in senso stretto, come nella ricerca 08.
- **L'errore minimo visto** è definito come nella ricerca 08: la più piccola ampiezza della griglia
  dalla quale in su, per tutte le ampiezze più grandi e per entrambi i segni, almeno il 95% delle
  coppie guardate della fascia supera la soglia. Per ogni ampiezza conta il segno peggiore.
- **La base di una fascia** sono le coppie del banco che cadono nella fascia con il rapporto di
  `[verifica_lunghezza_ombra]` misurato. *Guardate* sono quelle con N ≥ 20; le quote oltre soglia
  sono sulle guardate.
- **La bandiera di una Corsa** si alza alla prima coppia guardata oltre la soglia, come quella di
  #75. Le Corse con la bandiera le conto dalle righe per coppia, e non da un Giornale, perché la
  verifica di #75 non è nel codice. La bandiera di `[verifica_lunghezza_ombra]` invece la legge il
  Giornale, così com'è a `3d9f1bf`.

## Limiti, e in che direzione spingono

- **Le griglie degli errori sono rade.** Fra 7,5 e 10° e fra 10 e 15° non c'è nessun punto, come
  nella ricerca 08. Per k ci sono quattro valori. Secondo il codice le verifiche lasciano passare da
  0,87 a 1,54 (reperto 2, `[INF]`): 0,8 sta appena sotto, 1,25 dentro, 0,5 e 2 lontano. La ricerca
  10 misura i bordi: per `K_PRISMA` quello in alto è più in basso.
- **Il banco ha i limiti della ricerca 08** (`08-secondo-modo-ombra.md:368-372`): unioni di
  rettangoli allineate alla Griglia, terreno piano, nessun vicino, un azimut ogni 15° su 167 forme.
  Uno scarto spurio da un prisma di lunghezza sbagliata dipende dalla forma, e forme che il banco
  non ha possono darne di più grandi.
- **Un errore per volta.** Non ho provato un errore della geometria insieme a uno del Motore. Dai
  guadagni, +1 per l'errore del Motore e −1 per quello della geometria, due errori d'azimut uguali
  e dello stesso verso si annullano. Un azimut sbagliato a monte di tutte e due, nel calcolo del
  sole, non si vede, come dice già il commento di `verso_geometrico` (`src/corsa.rs:1449-1452`).
  `[INF]`
- **Le Corse distinte sono quattro per errore.** I due Scenari di Bastia danno alla verifica le
  stesse coppie, e le 117 posizioni di un mese danno tutte le stesse coppie, perché l'ombra isolata
  di un Edificio non dipende da dove sta l'altro. Restano Bastia d'estate e d'inverno e le
  posizioni a gennaio e a luglio, come nella ricerca 08.
- **Nessun modello di Corsa per gli errori della geometria.** Il ticket chiede il livello di Corsa
  solo per l'errore dentro il Motore. Per la geometria do le quote per coppia del banco e le Corse
  vere. Il modello della Corsa di un edificio si può ricavare dal file del banco di questa ricerca
  senza rifare il calcolo, ma non l'ho fatto.
- **Con k = 0,5 le fasce [40,70] e «oltre 70» di `K_ATTESA` sono vuote.** Servirebbero ombre vere
  da 80 celle in su, e il banco si ferma a 70.
- **Nessuna pagina in `fonti/`.** I riferimenti sono il codice e i ticket del progetto, a un commit
  fissato, come nella ricerca 08.
- **Il banco e gli script non stanno nel repository**, come quelli della ricerca 08.

## Strumentazione, rispetto a `3d9f1bf`

Nessuna di queste modifiche è nel repository. Sopra una copia di `3d9f1bf` estratta con
`git archive` ho applicato la strumentazione della ricerca 08 (`08-secondo-modo-ombra.md:399-410`),
senza cambiarla: il modulo del banco, `verso_geometrico` che registra N, le righe per coppia di
`marcia` con `NOTTE_DUMP`, `DELTA_B` in `src/motore.rs`, il pool da un thread per chiamante e il
test `temp_rumore_reale`. Il diff della ricerca 08, scritto su `b4aca6c`, si applica a `3d9f1bf`
senza conflitti. Le aggiunte di questa ricerca:

- `src/corsa.rs`, `percorri_l_ombra`: somma `DELTA_A` all'azimut e moltiplica per `K_PRISMA` la
  lunghezza, dividendo per `K_PRISMA` la distanza riportata;
- `src/corsa.rs`, `ombra_attesa_m`: moltiplica il risultato per `K_ATTESA`;
- il modulo del banco: le tre variabili, lette dall'ambiente in una variabile per thread, e il banco
  `sweep_geo`;
- `tests/corsa.rs`, `temp_rumore_reale`: un prefisso per le cartelle di prova, così due errori
  girano in parallelo, e tre campi in più nella riga del Giornale, la bandiera e i rapporti estremi
  di `[verifica_lunghezza_ombra]`.

## Provenienza

Base: `3d9f1bf5d42468478f692eec7d18bc0f43b0f0c3`, `main` dopo la PR #74, preso dal worktree del ramo
`docs/ricerca-09-verifica-geometria` ed estratto con `git archive`. `cargo` e `rustc` 1.99.1 di
Homebrew, in release, su un Apple A18 Pro con 6 core (2 di prestazione e 4 di efficienza), macOS
27.2.1. I comandi girano in una cartella di lavoro fuori dal repository, `$R`, dove `rifai.sh` li
rilancia in ordine, da capo. I file della ricerca 08 si leggono dalla sua cartella di lavoro, `$N`,
senza scriverci. `$R/progetto` è il Progetto di Bastia della ricerca 08, cioè `casi/bastia/progetto`
con il percorso del file meteo reso assoluto.

| uscita | sha256 (inizio) | comando, in `$R` |
|---|---|---|
| strumentazione di questa ricerca | `7ccf71d5` | `strumentazione-09.diff`, applicata dopo `08/strumentazione.diff` (`33289f4a`) e `08/esperimento_notte.rs` (`70850022`) della ricerca 08 |
| binario del banco | `76171fc3` | `CARGO_TARGET_DIR=$R/target cargo test --release --manifest-path ombra/Cargo.toml -p ombra --no-run`: `target/release/deps/ombra-78682db9fb0c6adb` |
| binario delle posizioni | `9d91826b` | lo stesso comando: `target/release/deps/corsa-3eaa28411a38d6a5` |
| binario di Bastia | `3283e8ac` | `CARGO_TARGET_DIR=$R/target-misura cargo build --release --manifest-path misura/Cargo.toml`: `target-misura/release/misura-dec` |
| banco a errore zero su sei forme (verifica 1, 5.520 coppie con `python3 analisi.py confronta08 geo-prova0.tsv $N/banco-potenza.tsv`) | `10e04290` | `FORME="rett 5x100,Lasim 100x10 braccio 2,L 90 braccio 16,T 6 braccio 2,corte 16 anello 4,rett 3x3" TERZI=1 AZ_PASSO=15 AZ_RUOTA=1 ERRORI=d0 OUT=geo-prova0.tsv <binario del banco> --ignored esperimento_notte::banco::sweep_geo --nocapture` |
| banco con gli errori, `banco-geo.tsv`, 179.108.001 byte | `1ddd9c22` | `TERZI=1 AZ_PASSO=15 AZ_RUOTA=1 OUT=banco-geo.tsv <binario del banco> --ignored esperimento_notte::banco::sweep_geo --nocapture`; la durata, 12.512,97 s, sta in `banco-geo.log` (`09cde10f`) |
| Corse: 46 file `corse/bastia_<errore>.txt` e `corse/posizioni_<errore>.txt`, elencati nel manifesto `corse.sha256` | `f23143f5` (manifesto) | `corse.sh <errore>`, prima con `d0`, poi con gli altri 22 errori attraverso `xargs -P 2`; l'ora d'inizio e di fine e le durate per errore stanno in `corse.log` (`4fb3382f`) |
| verifiche 2 e 3 | — | i quattro `diff` del passo 2 di `rifai.sh`, fra `corse/*_d0.txt` e `$N/corse/*_0.txt`, che non stampano nulla |
| verifica 1 sul banco intero | `ef335e1d` | `python3 analisi.py confronta08 banco-geo.tsv $N/banco-potenza.tsv > tabelle/confronta08.txt` |
| reperti 1, 2 e 3 | `6889b2aa` | `python3 analisi.py geo banco-geo.tsv > tabelle/banco-geo.md` |
| reperto 4, verifica 4 | `9d3b61e6` | `python3 analisi.py corsegeo corse > tabelle/corse-geo.md` |
| reperto 5, verifica 5 | `9ca5534d` | `python3 analisi.py livello $N/banco-rumore.tsv $N/banco-potenza.tsv > tabelle/livello-motore.md` |
| guadagno e spostamento coppia per coppia (reperto 1); coppie oltre soglia di `K_ATTESA` 1,25 e confronto con `K_PRISMA` 0,5 (reperto 3); coppie e rapporti di `[verifica_lunghezza_ombra]` nelle Corse (reperto 4) | `25ee2a04` | `python3 extra.py banco-geo.tsv corse > tabelle/extra.txt` |
| banchi della ricerca 08, letti | `226eb48d` potenza, 178.630.922 byte; `18bdac4c` rumore, 295.999.336 byte | — |
| script | `063309da` `analisi.py`, `4609715f` `extra.py`, `0828ac5a` `corse.sh`, `5106472a` `rifai.sh` | — |

Il banco ha girato accanto alle Corse per i primi 5.267 s, la differenza fra l'ora d'inizio e
quella di fine in `corse.log`, quindi la sua durata include la contesa. Lo script d'analisi stampa
`selftest ok` con `python3 analisi.py --selftest` (verifica 6).

## Riferimenti

- **URL** https://github.com/maeurong/OMBRA/tree/3d9f1bf · [V]
  **perché conta qui** è il codice misurato, `main` dopo la ricerca 08
  **cosa se ne prende** `percorri_l_ombra` (`src/corsa.rs:1291`) e `ombra_attesa_m`
  (`src/corsa.rs:1816`), dove gli errori sono iniettati; la ricerca del giro e della lunghezza in
  `verso_geometrico` (`src/corsa.rs:1401-1403`, `1453-1568`) e il calcolo di N
  (`src/corsa.rs:1414-1419`, `1519-1536`); la finestra dell'ombra isolata (`src/corsa.rs:1863`);
  la lunghezza e la bandiera di `[verifica_lunghezza_ombra]` (`src/corsa.rs:1895`, `1986-2019`); le
  chiamate in `marcia` (`src/corsa.rs:2462-2543`)
- **URL** https://github.com/maeurong/OMBRA/issues/76 · [V]
  **perché conta qui** è la domanda, e descrive la verifica decisa in #75
  **cosa se ne prende** gli errori da iniettare, i loro valori, le fasce, le soglie e le misure da
  riportare
- **URL** https://github.com/maeurong/OMBRA/issues/75 · [V]
  **perché conta qui** è il ticket che decide la verifica, e che questa ricerca blocca
  **cosa se ne prende** il perimetro: i numeri vanno a #75, la decisione resta lì
- **URL** https://github.com/maeurong/OMBRA/blob/3d9f1bf/docs/ricerca/08-secondo-modo-ombra.md · [V]
  **perché conta qui** ha misurato l'errore dentro il Motore, sullo stesso banco e sulle stesse
  Corse
  **cosa se ne prende** il banco della potenza (righe 54-58) e il banco del rumore (59-61), il
  guadagno dell'errore del Motore (175) e la sua definizione (271), il modello della Corsa di un
  edificio (195-202), la riga «solo L ≥ 12, soglia 4» (214) da riprodurre, la strumentazione
  (399-410); i due file di banco, letti senza rifare il calcolo

## Cosa ne prende OMBRA

Letture per #75, non decisioni.

- **Per il messaggio della bandiera.** La bandiera dice che Motore e prisma non concordano, e non
  quale dei due sbagli. Un azimut del prisma sbagliato di +δ e uno del Motore sbagliato di −δ danno
  in media lo stesso scarto, a giudicare dai due guadagni (reperto 1, `[INF]`). Un messaggio che
  desse la colpa al Motore direbbe più di quanto la verifica sa.
- **Per la soglia.** A 4, 5 e 6° l'errore minimo visto nel 95% delle coppie è lo stesso per un
  azimut sbagliato nel Motore e per uno sbagliato nel prisma (reperti 1 e 5). A livello di Corsa i
  falsi allarmi sono zero a tutte e tre le soglie, e con un errore di 5° nel Motore la potenza
  scende dal 100% della soglia 4 al 41,8% della soglia 6 (reperto 5).
- **Per la lunghezza del prisma.** Secondo il codice, un prisma lungo da 0,87 a 1,54 volte il vero
  non dà scarti spuri, perché la ricerca della lunghezza assorbe l'errore. La ricerca 10 non ne
  trova da 0,85 a 1,45, e ne trova già a 1,5. Fuori dà scarti sparsi da tutte e due le parti, che
  con k = 0,5 e 2 superano 4° in un quarto delle coppie di [12,20) o più (reperto 2).
- **Per `[verifica_lunghezza_ombra]`.** Prende `K_ATTESA` 0,5, 0,8 e 2 su tutte le coppie del
  banco e in tutte le Corse, compresi 0,5 e 0,8, che la Verifica del Motore non segnala in nessuna
  Corsa. `K_ATTESA` 1,25 sul banco sfugge a tutte e due, salvo due coppie che la Verifica del Motore
  manda oltre 5°; nelle Corse lo prende solo `[verifica_lunghezza_ombra]`, d'estate e a luglio
  (reperti 3 e 4). `[verifica_lunghezza_ombra]` non vede mai gli errori del prisma.
- **Per il criterio su N.** N ≥ 20 non cambia il livello di Corsa dell'errore del Motore alla
  soglia 4 rispetto alla ricerca 08 (reperto 5). Con un prisma di lunghezza sbagliata N cambia, e
  con k = 0,5 la verifica guarda il 9,1% di coppie in meno in [12,20) (reperto 2).
