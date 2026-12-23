# 10 — Gli errori della geometria nelle Corse: livello di Corsa, k intermedi, errori combinati

Ticket: maeurong/OMBRA#78, «Gli errori della geometria nelle Corse: livello di Corsa, k intermedi,
errori combinati», sulla mappa #29. Blocca maeurong/OMBRA#75, «Il controllo del Motore: quale
errore d'azimut la verifica può vedere», che decide la verifica e la sua soglia.
Ricerche d'ingresso: [`09-verifica-geometria.md`](09-verifica-geometria.md), che ha misurato gli
errori della geometria uno per volta e da cui vengono il banco, la strumentazione e lo script
d'analisi; [`08-secondo-modo-ombra.md`](08-secondo-modo-ombra.md), da cui vengono il modello della
Corsa di un edificio e il banco della potenza.

**Fonti.** Codice di OMBRA su `main` al commit `3d9f1bf5d42468478f692eec7d18bc0f43b0f0c3` (merge
della PR #74), estratto con `git archive`, con la strumentazione della ricerca 09 senza modifiche.
Ogni `src/…` senza altra indicazione è relativo a quel commit. Misure del 23 dicembre 2026, `cargo`
1.99.1 in release su macOS, 6 core.

Tag: `[V]` letto nel codice · `[M]` misurato con comando · `[INF]` inferenza. I numeri di questa
ricerca sono tutti `[M]`, salvo dove è segnato altro.

**In breve.** A livello di Corsa un azimut sbagliato nel prisma si vede quasi quanto uno sbagliato
nel Motore. Sul banco della ricerca 09, su 1.503 edifici visti ciascuno sotto 12 soli, i falsi
allarmi sono zero a tutte e tre le soglie. Un azimut del prisma sbagliato di 5° alza la bandiera di
#75 nel 100,00%, nel 95,83% e nel 35,96% delle Corse alle soglie 4, 5 e 6; l'errore del Motore nel
100,00%, nel 97,73% e nel 41,75%. Da 7,5° in su la alzano sempre tutti e due. Gli errori di
lunghezza con k = 0,5 e 2 la alzano in più di un terzo delle Corse, con k = 0,8 fra l'1,19% e il
10,11%, con k = 1,25 quasi mai.

Con una lunghezza sbagliata la Verifica del Motore non arriva, con nessun k misurato, a vedere
l'errore nel 95% delle coppie di una fascia: la quota più alta è il 72,63%, con `K_PRISMA` 0,25.
Comincia a vedere l'errore in qualche coppia da 0,75-0,8 in giù e da 1,35-1,65 in su, secondo
l'errore, la fascia e la soglia; con `K_ATTESA` ce ne sono poche, isolate, già fra 1,05 e 1,2. Con
`K_PRISMA` da 0,85 a 1,45 non vede niente. `[verifica_lunghezza_ombra]` vede `K_ATTESA` nel 95%
delle coppie da 0,8-0,85 in giù e da 1,55 in su, vicino ai bordi che il codice dà, 0,87 e 1,54. Non
vede mai `K_PRISMA`.

Due errori d'azimut insieme, B nel Motore e A nel prisma, danno coppia per coppia lo scarto del solo
B meno A, al centesimo in tutte le coppie del banco tranne al più 15 per combinazione, su circa
61.450, e in 1.644 coppie su 1.660 a Bastia. Con A = B la bandiera di #75 non si alza mai, né sul
banco né a Bastia, a nessuna soglia. Alla soglia s, con |B − A| = s la bandiera di #75 si alza fra
l'87,69% e il 98,62% delle Corse, con |B − A| = s + 1 nel 100,00% alle soglie 4 e 5. Lo scarto con i
due errori non è invece quello senza errori più B − A: lo è in una coppia su tre, perché il Motore
girato cambia il rumore. Per la stessa ragione un prisma sbagliato di +δ e un Motore sbagliato di −δ
danno lo stesso scarto in media e non coppia per coppia: al centesimo nel 28,89-37,94% delle coppie,
con differenze fino a 5°.

---

## Che cosa ho misurato

**La verifica.** È la Verifica del Motore nella forma che la ricerca 09 ha misurato
(`09-verifica-geometria.md:46-56`) e che #75 decide: guarda le coppie (Edificio, Ora) con l'ombra
attesa di almeno 12 celle e con N ≥ 20, e alza la bandiera di #75 quando il valore assoluto dello
scarto supera la soglia. Le soglie sono 4, 5 e 6°. Accanto c'è `[verifica_lunghezza_ombra]` così
com'è a `3d9f1bf`: alza la propria bandiera alla prima coppia con il rapporto fra l'ombra misurata e
quella attesa fuori da [0,65; 1,15], e anche quando non misura nessuna coppia (`src/corsa.rs:69`,
`1986-2019`). Le due bandiere restano distinte in tutto il documento: la bandiera di #75 e la
bandiera di `[verifica_lunghezza_ombra]`. `[V]`

**Gli errori.** Sono quelli della ricerca 09, letti dalle stesse variabili d'ambiente
(`09-verifica-geometria.md:61-69`): `DELTA_B` gira l'azimut del sole dentro il Motore, `DELTA_A`
quello del prisma, `K_PRISMA` moltiplica la lunghezza del prisma, `K_ATTESA` quella attesa. Lo
scarto cresce di B con `DELTA_B` = B (`08-secondo-modo-ombra.md:175`) e cala di A con `DELTA_A` = A
(`09-verifica-geometria.md:139-149`). Con i due errori d'azimut insieme lo scarto atteso è quindi
lo scarto senza errori più B − A, e due errori uguali e nello stesso verso, A = B, si annullano.
Questa ricerca misura quanto l'attesa regge.

**Il livello di Corsa.** È il modello della Corsa di un edificio della ricerca 08
(`08-secondo-modo-ombra.md:195-202`), con il codice della ricerca 09. Un edificio del banco, cioè
una forma con un'altezza e un passo, è visto sotto 12 soli estratti senza ripetizione fra le sue
coppie guardate. Se ne ha n e m sono oltre la soglia, la Corsa alza la bandiera di #75 con
probabilità 1 − C(n − m, 12) / C(n, 12). Il livello è la media sugli edifici con almeno 12 coppie
guardate; per E edifici diventa 1 − (1 − p)^E. Per un errore d'azimut conta il segno peggiore, come
nella ricerca 09. Per la bandiera di `[verifica_lunghezza_ombra]` il modello è lo stesso, con n le
coppie della base e m quelle con il rapporto fuori campo.

**Le fasce e i bordi di k.** Le fasce sono quelle della ricerca 09, sulla L letta: [12,20),
[20,40), [40,70] e «oltre 70» (`09-verifica-geometria.md:85-88`). L'errore minimo visto nel 95%
delle coppie ha la definizione della ricerca 09 (`09-verifica-geometria.md:477-479`), che per k dà
due bordi per fascia. Il bordo «da k in su» è il più piccolo k > 1 misurato tale che, a quel k e a
tutti i k misurati più grandi, la verifica vede l'errore nel 95% delle coppie della fascia. Il bordo
«da k in giù» è il più grande k < 1 con la stessa proprietà verso il basso. Per la Verifica del
Motore la quota è sulle coppie guardate, per `[verifica_lunghezza_ombra]` sulla base. Accanto al
95% riporto lo stesso bordo con il criterio «almeno una coppia».

**I banchi.** Hanno tutti le forme, le altezze, i passi e i soli del banco della ricerca 09
(`09-verifica-geometria.md:90-97`):

- il banco della ricerca 09, `banco-geo.tsv`, letto senza ricalcolo per il punto 1: 300.600 coppie
  con un azimut ogni 15°, 184.368 con almeno 12 celle d'ombra vera;
- il banco dei k, con un azimut ogni 45°: 100.200 coppie, tutte del banco della ricerca 09, e 37
  valori di k che la ricerca 09 non aveva, più 1,65 per i due errori in un secondo giro;
- il banco degli errori combinati, sulle stesse coppie del banco dei k: un giro per ciascun
  `DELTA_B` (−10, 5, 10 e 20°), con da 7 a 10 valori di `DELTA_A` per giro, 33 combinazioni in
  tutto.

Un azimut ogni 45° vuol dire un terzo delle coppie, e la scelta è di costo. Il banco della ricerca
09 ha calcolato 23 colonne di errore, lo zero compreso, su tutte le coppie in 12.513 s
(`09-verifica-geometria.md:96-97`); i due banchi nuovi ne calcolano 74 su un terzo, come 25 su
tutte. Gli azimut ogni 45° sono un sottoinsieme di quelli ogni 15°, e per i k della ricerca 09
(0,5, 0,8, 1,25 e 2) riuso le sue colonne, ristrette alle stesse coppie: in una tabella tutti i k
stanno sulle stesse coppie.

**I valori di k.** `K_PRISMA` ne ha 22: 0,25; 0,5 e 0,6; da 0,7 a 0,95 ogni 0,05; da 1,25 a 1,7
ogni 0,05; 1,8, 2 e 4. `K_ATTESA` ne ha 25: gli stessi sotto 1 e da 1,25 a 2, più da 1,05 a 1,2
ogni 0,05, e non 4. La griglia è fitta dove la ricerca 09 e il codice mettevano i bordi: fra
0,8 e 0,9 e fra 1,25 e 1,55 (`09-verifica-geometria.md:252-257`, 305-308).

**La griglia degli errori combinati.** Per ogni B prendo A = B − D, con D = 0, ±4, ±5 e ±6, più D =
±2,5 con B = 10, e A = 0, che è l'errore del Motore da solo. D = 0 sono due errori uguali nello
stesso verso; ±4, ±5 e ±6 stanno sulle tre soglie. B = −10 prova il segno, B = 20 un errore grande.

**Le Corse.** Le quattro Corse di Bastia (due Scenari per due Periodi, sul file EPW di Perugia), per
ciascuna delle 33 combinazioni e senza errori: 136 Corse, con una riga per ogni coppia di cui la
Corsa calcola lo scarto. Le 117 posizioni di `temp_rumore_reale` non le ho rifatte: il ticket non
dice su quali Corse misurare gli errori combinati, e la ricerca 09 le ha girate con un errore per
volta (`09-verifica-geometria.md:99-104`).

## Verifiche

Tutte superate.

1. **I binari.** Ho rifatto da capo il codice e i binari. Il binario del banco è identico, byte per
   byte, a quello della ricerca 09. Quello di Bastia no (sha256 `9117f04f` contro `3283e8ac`,
   `09-verifica-geometria.md:550`), e per questo serve la verifica 3.
2. **I banchi a errore zero.** Le 100.200 coppie del banco dei k, in tutti e due i giri, sono quelle
   del banco della ricerca 09 sugli azimut ogni 45°, e per ciascuna rapporto, scarto e N senza
   errore hanno gli stessi caratteri del file della ricerca 09. Nel banco degli errori combinati,
   con `DELTA_A` = 0, ogni giro ridà per 61.456 coppie con L ≥ 12 il rapporto, lo scarto e N del
   banco della potenza della ricerca 08 all'errore B.
3. **Bastia a errore zero.** Le 140 righe per coppia e il Giornale, tolti i tempi, coincidono riga
   per riga con quelli della ricerca 09.
4. **Il livello di Corsa a errore zero.** Sul banco della ricerca 09 senza errore, lo script nuovo
   dà gli stessi 1.503 edifici e la stessa media del codice della ricerca 09 sul banco della potenza
   della ricerca 08, a tutte e tre le soglie; lo controlla un'asserzione dello script. Le righe
   dell'errore dentro il Motore ridanno il reperto 5 della ricerca 09
   (`09-verifica-geometria.md:438-440`): 0,5% a 2,5° alla soglia 4, 97,7% e 41,8% a 5° alle soglie 5
   e 6.
5. **Le Corse con l'errore.** Su tutte le 136 Corse le righe per coppia riproducono il numero di
   coppie e il massimo dello scarto che il Giornale riporta in `[verifica_ombra]`.
6. **Lo script d'analisi** ha una prova della propria logica (`--selftest`), estesa alle parti
   nuove: le quote per fascia e per edificio, il livello di Corsa, la lettura dei due giri del banco
   dei k, i bordi di k, il confronto coppia per coppia, i residui degli errori combinati.

## 1. Il livello di Corsa degli errori della geometria

Dal banco della ricerca 09, senza ricalcolo. Le righe del prisma vengono dal suo file, quelle del
Motore dal banco della potenza della ricerca 08: le coppie con almeno 12 celle sono le stesse, con
gli stessi bit a errore zero (`09-verifica-geometria.md:116-120`), e gli edifici con almeno 12
coppie guardate sono 1.503 in tutti e due. Le colonne degli errori danno la quota di Corse di un
edificio che alzano la bandiera di #75, con il segno peggiore.

| errore | soglia | edifici | con un falso allarme | 2,5° | 5° | da 7,5 a 30° | edifici con una coppia oltre soglia a 2,5°, segno peggiore |
|---|---|---|---|---|---|---|---|
| prisma | 4 | 1.503 | 0 | 0,89% | 100,00% | 100,00% | 74 |
| Motore | 4 | 1.503 | 0 | 0,50% | 100,00% | 100,00% | 66 |
| prisma | 5 | 1.503 | 0 | 0,00% | 95,83% | 100,00% | 0 |
| Motore | 5 | 1.503 | 0 | 0,00% | 97,73% | 100,00% | 0 |
| prisma | 6 | 1.503 | 0 | 0,00% | 35,96% | 100,00% | 0 |
| Motore | 6 | 1.503 | 0 | 0,00% | 41,75% | 100,00% | 0 |

**Una quota di 0,00% può nascondere qualche coppia.** La quota è una media sugli edifici. Un
edificio con una sola coppia oltre soglia su 300 guardate vale 12/300, il 4%, e su 1.503 edifici
alza la media di 0,003 punti, che a due decimali non si vedono. Per questo l'ultima colonna conta
gli edifici con almeno una coppia oltre soglia: a 2,5°, con il segno peggiore, lo 0,00% delle soglie
5 e 6 è davvero zero, per tutti e due gli errori. Con l'altro segno il prisma ha 3 coppie oltre 5°,
in 2 edifici, e nessuna oltre 6°; il Motore nessuna. Allo stesso modo 100,00% può nascondere qualche
Corsa senza la bandiera di #75. La colonna dei falsi allarmi conta gli edifici, e sono zero: nessuno
ha una coppia oltre 4° senza errore, quindi la bandiera di #75 non si alza nemmeno con 3 o 10
edifici per Corsa.

**Senza errore, nessun falso allarme.** A errore zero il prisma e il Motore sono lo stesso calcolo,
quindi vale anche il banco del rumore della ricerca 09: nessun falso allarme su 3.870 edifici, a
tutte e tre le soglie (`09-verifica-geometria.md:437-440`).

**L'errore del prisma si vede quasi quanto quello del Motore.** Da 7,5° in su la bandiera di #75 si
alza sempre, per tutti e due. A 5° la differenza è di qualche punto: 95,83% contro 97,73% alla
soglia 5, 35,96% contro 41,75% alla soglia 6. A 2,5° alla soglia 4 il prisma si vede un po' di più,
0,89% contro 0,50%. I due errori non danno lo stesso numero perché danno lo stesso scarto in media e
non coppia per coppia (reperto 3).

**Gli errori di lunghezza.** Stesso modello; gli edifici sono quelli con almeno 12 coppie guardate
con quell'errore. Le due colonne di `[verifica_lunghezza_ombra]` sono sulla base: la quota di Corse
con la sua bandiera e gli edifici con almeno una coppia fuori da [0,65; 1,15].

| errore | edifici | bandiera di #75, soglia 4 | soglia 5 | soglia 6 | edifici con una coppia oltre 4 / 5 / 6° | edifici, base | bandiera di `[verifica_lunghezza_ombra]` | edifici con una coppia fuori |
|---|---|---|---|---|---|---|---|---|
| `K_PRISMA` 0,5 | 1.481 | 77,30% | 71,86% | 66,57% | 1.313 / 1.248 / 1.179 | 1.503 | 0,00% | 0 |
| `K_PRISMA` 0,8 | 1.503 | 10,11% | 3,61% | 1,81% | 374 / 198 / 109 | 1.503 | 0,00% | 0 |
| `K_PRISMA` 1,25 | 1.503 | 0,00% | 0,00% | 0,00% | 0 / 0 / 0 | 1.503 | 0,00% | 0 |
| `K_PRISMA` 2 | 1.499 | 60,43% | 55,84% | 50,20% | 1.097 / 1.043 / 976 | 1.503 | 0,00% | 0 |
| `K_ATTESA` 0,5 | 1.169 | 52,94% | 48,27% | 39,52% | 722 / 685 / 582 | 1.169 | 100,00% | 1.169 |
| `K_ATTESA` 0,8 | 1.503 | 6,82% | 2,67% | 1,19% | 236 / 105 / 44 | 1.503 | 100,00% | 1.503 |
| `K_ATTESA` 1,25 | 1.503 | 0,02% | 0,02% | 0,00% | 1 / 1 / 0 | 1.503 | 0,00% | 0 |
| `K_ATTESA` 2 | 1.670 | 87,93% | 84,74% | 80,64% | 1.639 / 1.617 / 1.603 | 1.670 | 100,00% | 1.670 |

Con 0,5 e 2 la bandiera di #75 si alza in più di un terzo delle Corse a tutte le soglie, dal 39,52%
di `K_ATTESA` 0,5 alla soglia 6 all'87,93% di `K_ATTESA` 2 alla soglia 4. Con 0,8 si alza fra
l'1,19% e il 10,11% delle Corse. Con `K_PRISMA` 1,25 non si alza mai. Con `K_ATTESA` 1,25 si alza
nello 0,02% delle Corse, alle soglie 4 e 5, per un solo edificio: `rett 2x100` alto 10 m a passo 2
m, le cui due coppie oltre 5° sono quelle del reperto 3 della ricerca 09
(`09-verifica-geometria.md:310-314`).

Gli edifici cambiano con l'errore. Con `K_PRISMA` 0,5 e 2 N scende sotto 20 in più coppie, e 22 e 4
edifici restano sotto le 12 coppie guardate. Con `K_ATTESA` 0,5 la L letta è metà di quella vera, e
solo 1.169 edifici hanno 12 coppie con almeno 12 celle lette; con 2 sono tutti i 1.670.

La bandiera di `[verifica_lunghezza_ombra]` si alza in ogni Corsa con `K_ATTESA` 0,5, 0,8 e 2,
perché ogni edificio ha tutte le coppie fuori campo. Non si alza mai con `K_PRISMA`, né con
`K_ATTESA` 1,25.

## 2. I k intermedi

Sul banco dei k: 100.200 coppie, un terzo di quelle della ricerca 09, e 1.169 edifici con almeno 12
coppie guardate senza errore. I k sono quelli elencati sopra. L'1,65 viene da un secondo giro, per
`K_PRISMA` e per `K_ATTESA`, perché il primo aveva lasciato fra 1,6 e 1,7 cinque bordi distanti
0,10.

**Con nessun k la Verifica del Motore arriva a vedere un errore di lunghezza nel 95% delle coppie.**
Vale per i due errori, in ogni fascia e a ogni soglia: il bordo del 95% quindi non esiste, né verso
il basso né verso l'alto. La tabella dà la quota alla soglia 4, dove è più alta: alle soglie 5 e 6 è
minore o uguale. In ogni casella è anche la quota più alta fra i k misurati da quella parte di 1, ed
è sempre quella del k più lontano.

| errore | k | [12,20) | [20,40) | [40,70] | oltre 70 |
|---|---|---|---|---|---|
| `K_PRISMA` | 0,25 | 72,63% | 56,30% | 28,01% | — |
| `K_PRISMA` | 4 | 57,49% | 45,27% | 26,12% | — |
| `K_ATTESA` | il più piccolo con coppie nella fascia | 22,60% (0,25) | 9,47% (0,5) | 1,87% (0,6) | — |
| `K_ATTESA` | 2 | 47,07% | 35,22% | 18,78% | 5,05% |

Le caselle vuote sono fasce senza coppie: `K_PRISMA` non cambia L, e il banco non ha ombre oltre le
70 celle; con `K_ATTESA` sotto 1 la L letta si accorcia, e le fasce lunghe si svuotano. A differenza
di un azimut sbagliato, un errore di lunghezza non sposta tutte le coppie dalla stessa parte
(`09-verifica-geometria.md:267-269`): in una parte delle coppie la ricerca del giro trova ancora
l'azimut giusto, e più l'ombra è lunga, più sono. `[INF]`

**Da dove la Verifica del Motore vede almeno una coppia.** Ogni casella dà il bordo «da k in giù» e
quello «da k in su». Il k vicino verso 1, dove nessuna coppia supera la soglia, dista sempre 0,05.

| errore | soglia | [12,20) | [20,40) | [40,70] | oltre 70 |
|---|---|---|---|---|---|
| `K_PRISMA` | 4 | 0,8 / 1,5 | 0,8 / 1,5 | 0,8 / 1,6 | — |
| `K_PRISMA` | 5 | 0,8 / 1,5 | 0,8 / 1,55 | 0,8 / 1,65 | — |
| `K_PRISMA` | 6 | 0,8 / 1,5 | 0,8 / 1,55 | 0,8 / 1,65 | — |
| `K_ATTESA` | 4 | 0,8 / 1,35 | 0,8 / 1,5 | 0,8 / 1,6 | — / 1,65 |
| `K_ATTESA` | 5 | 0,8 / 1,45 | 0,8 / 1,55 | 0,75 / 1,6 | — / 1,65 |
| `K_ATTESA` | 6 | 0,8 / 1,45 | 0,8 / 1,55 | 0,75 / 1,6 | — / 1,65 |

Con `K_PRISMA`, a ogni k misurato da 0,85 a 1,45, nessuna coppia guardata supera 4°, in nessuna
fascia, e nessuno dei 1.169 edifici ha una Corsa con la bandiera di #75. La ricerca 09 aveva dedotto
dal codice che l'errore sparisse da 0,87 a 1,54 (`09-verifica-geometria.md:252-257`). In basso
l'errore sparisce già da 0,85, poco sotto lo 0,87 previsto. In alto il bordo non torna: già con 1,5
lo scarto supera 4° nello 0,29% delle coppie in [12,20). A 1,5 il prisma più corto che la ricerca
prova è lungo 0,975 volte l'ombra vera, e sulle ombre corte una cella in più o in meno basta a
uscire. `[INF]`

Con `K_ATTESA` da 0,85 a 1 nessuna coppia supera 4°. Sopra 1 ne compaiono alcune, sporadiche: con
1,05, 1,15, 1,2 e 1,35 da uno a due edifici hanno una coppia oltre 4°, con 1,1, 1,25 e 1,3 nessuno.
Il bordo «da k in su» di [12,20) alla soglia 4 è quindi 1,35, e non 1,05, perché da 1,35 in su ogni
k misurato ha coppie oltre soglia. Con 1,45 gli edifici con una coppia oltre 4° diventano 181 su
1.503. Le due coppie che con 1,25 superano 5° nel reperto 1 hanno un azimut che questo banco non ha.

**`[verifica_lunghezza_ombra]` vede `K_ATTESA` con bordi vicini a quelli del codice, e non vede
mai `K_PRISMA`.** Con `K_PRISMA` nessuna coppia ha il rapporto fuori campo, per nessun k da 0,25 a
4, come nella ricerca 09 (`09-verifica-geometria.md:274-276`). Con `K_ATTESA`:

| criterio | [12,20) | [20,40) | [40,70] | oltre 70 |
|---|---|---|---|---|
| 95% delle coppie | 0,8 / 1,55 | 0,8 / 1,55 | 0,85 / 1,55 | — / 1,55 |
| almeno una coppia | 0,85 / 1,4 | 0,85 / 1,45 | 0,85 / 1,5 | — / 1,55 |

Anche qui il k vicino verso 1 dista sempre 0,05. Il rapporto si divide per k
(`09-verifica-geometria.md:305-308`), quindi esce dal campo per k sotto 1/1,15 = 0,87 e sopra 1/0,65
= 1,54. Il bordo del 95% «da k in su» è 1,55 in tutte e quattro le fasce, il primo k misurato sopra
1,54. In basso il bordo del 95% è 0,85 solo in [40,70]: nelle due fasce corte, con 0,85, è fuori
campo il 33,33% e il 73,53% delle coppie. Con 0,85 un rapporto di 1 senza errore diventa 1/0,85 =
1,18, appena sopra 1,15, e sulle ombre corte il rapporto misurato oscilla di più. `[INF]` La fascia
«oltre 70» non ha coppie sotto k = 1.

**Il livello di Corsa vicino ai bordi.** Nelle righe di questa tabella gli edifici sono 1.169 per
`K_PRISMA` e per `K_ATTESA` sotto 1, 1.503 per `K_ATTESA` sopra 1, perché una L letta più lunga
porta più coppie sopra le 12 celle.

| errore | k | bandiera di #75, soglia 4 / 5 / 6 | bandiera di `[verifica_lunghezza_ombra]` |
|---|---|---|---|
| `K_PRISMA` | 0,75 | 28,25% / 21,58% / 11,07% | 0,00% |
| `K_PRISMA` | 0,8 | 6,36% / 3,94% / 2,08% | 0,00% |
| `K_PRISMA` | da 0,85 a 1,45 | 0,00% / 0,00% / 0,00% | 0,00% |
| `K_PRISMA` | 1,5 | 1,07% / 0,57% / 0,54% | 0,00% |
| `K_PRISMA` | 1,55 | 7,54% / 5,56% / 1,99% | 0,00% |
| `K_PRISMA` | 1,6 | 13,90% / 11,09% / 9,14% | 0,00% |
| `K_PRISMA` | 1,65 | 32,57% / 17,17% / 12,97% | 0,00% |
| `K_ATTESA` | 0,8 | 5,63% / 3,37% / 1,11% | 100,00% |
| `K_ATTESA` | 0,85 | 0,00% / 0,00% / 0,00% | 99,99% |
| `K_ATTESA` | 0,9 | 0,00% / 0,00% / 0,00% | 0,00% |
| `K_ATTESA` | 1,35 | 0,05% / 0,05% / 0,00% | 0,00% |
| `K_ATTESA` | 1,4 | 0,09% / 0,00% / 0,00% | 28,95% |
| `K_ATTESA` | 1,45 | 4,98% / 4,20% / 0,07% | 79,73% |
| `K_ATTESA` | 1,5 | 14,91% / 9,54% / 7,81% | 99,78% |
| `K_ATTESA` | 1,55 | 27,23% / 19,70% / 14,94% | 100,00% |

Con `K_ATTESA` la bandiera di `[verifica_lunghezza_ombra]` si alza con k più vicini a 1 di quella di
#75, da tutte e due le parti, salvo i pochi edifici fra 1,05 e 1,35: a 0,85 quasi in ogni Corsa, a
1,45 in quattro Corse su cinque. Con `K_PRISMA` si alza solo quella di #75, e da 0,85 a 1,45 nessuna
delle due.

## 3. Gli errori combinati

**Un azimut del prisma sbagliato di +δ e uno del Motore sbagliato di −δ non danno lo stesso scarto
coppia per coppia.** La ricerca 09 aveva dedotto dai due guadagni che lo dessero in media
(`09-verifica-geometria.md:226-229`, `[INF]`). Qui lo misuro coppia per coppia, sulle coppie con L ≥
12 che la verifica guarda con tutti e due gli errori: lo scarto del banco della ricerca 09 con
`DELTA_A` = δ contro quello del banco della potenza della ricerca 08 con `DELTA_B` = −δ, sulla
stessa coppia. L'ultima colonna conta le coppie che superano la soglia con un errore e non con
l'altro.

| δ | coppie | uguali al centesimo | entro 0,5° | entro 1° | differenza massima | oltre soglia con uno solo dei due, soglia 4 / 5 / 6 |
|---|---|---|---|---|---|---|
| −30 | 184.368 | 33,44% | 65,55% | 82,00% | 4,5 | 0 / 0 / 0 |
| −20 | 184.366 | 32,05% | 63,20% | 78,41% | 5,0 | 0 / 0 / 0 |
| −15 | 184.368 | 35,27% | 69,38% | 83,39% | 4,5 | 0 / 0 / 0 |
| −10 | 184.362 | 31,57% | 65,66% | 85,80% | 4,5 | 0 / 0 / 0 |
| −7,5 | 184.364 | 37,94% | 65,75% | 80,97% | 4,0 | 0 / 30 / 13.100 |
| −5 | 184.366 | 34,95% | 66,12% | 83,02% | 4,5 | 29.164 / 70.343 / 10.317 |
| −2,5 | 184.364 | 31,54% | 65,64% | 82,55% | 4,0 | 1.317 / 3 / 0 |
| +2,5 | 184.368 | 34,85% | 66,88% | 81,41% | 4,0 | 198 / 0 / 0 |
| +5 | 184.362 | 31,61% | 63,58% | 79,34% | 4,5 | 39.933 / 76.446 / 17.046 |
| +7,5 | 184.364 | 34,81% | 66,39% | 81,84% | 3,5 | 0 / 3 / 10.541 |
| +10 | 184.366 | 33,64% | 65,78% | 84,11% | 5,0 | 0 / 0 / 4 |
| +15 | 184.368 | 35,26% | 69,38% | 83,39% | 4,5 | 0 / 0 / 0 |
| +20 | 184.362 | 28,89% | 60,87% | 77,32% | 4,0 | 0 / 0 / 0 |
| +30 | 184.368 | 33,43% | 65,55% | 82,00% | 4,5 | 0 / 0 / 0 |

Lo scarto è uguale al centesimo in una coppia su tre, fra il 28,89% e il 37,94%, ed entro 1° in
quattro su cinque. La differenza arriva a 5°. Dove |δ| sta vicino a una soglia, la differenza decide
da che parte della soglia cade la coppia: con δ = +5, alla soglia 5, 76.446 coppie su 184.362
superano la soglia con un errore e non con l'altro. Da |δ| = 15 in su nessuna coppia cambia parte.
In media i due errori si equivalgono: il guadagno è −1 per il prisma
(`09-verifica-geometria.md:144-148`) e 1,00 per il Motore (`08-secondo-modo-ombra.md:175`), e
l'errore minimo visto nel 95% delle coppie coincide casella per casella
(`09-verifica-geometria.md:212-218`). Il livello di Corsa differisce di qualche punto (reperto 1).

La ragione sta in cosa ciascun errore sposta. Il prisma girato lascia com'è l'ombra del Motore, e lo
scarto si sposta di −δ esatto in almeno il 99,98% delle coppie (`09-verifica-geometria.md:139-142`).
Il Motore girato proietta un'altra ombra raster, con un altro rumore di rasterizzazione, e lo scarto
cambia anche di quello. I residui del banco e di Bastia, qui sotto, lo confermano. `[INF]`

**Sul banco.** Ogni combinazione ha da 61.452 a 61.456 coppie guardate, e 1.169 edifici con almeno
12 coppie guardate. Il residuo 1 confronta lo scarto con i due errori con lo scarto senza errori
più B − A, preso dal banco della ricerca 09. Il residuo 2 lo confronta con lo scarto con il solo B
meno A, preso dallo stesso giro. Nullo vuol dire sotto 0,005°.

| B | A | B − A | residuo 1 nullo | residuo 1 massimo | residuo 2 diverso da zero, coppie | residuo 2 massimo | livello di Corsa, soglia 4 / 5 / 6 | edifici con una coppia oltre 4 / 5 / 6 |
|---|---|---|---|---|---|---|---|---|
| −10 | 0 | −10 | 31,82% | 5,0 | 0 | 0,0 | 100,00% / 100,00% / 100,00% | 1.169 / 1.169 / 1.169 |
| −10 | −16 | 6 | 31,82% | 5,0 | 10 | 4,0 | 100,00% / 100,00% / 97,14% | 1.169 / 1.169 / 1.169 |
| −10 | −15 | 5 | 31,82% | 5,0 | 0 | 0,0 | 100,00% / 97,13% / 28,23% | 1.169 / 1.169 / 563 |
| −10 | −14 | 4 | 31,82% | 5,0 | 9 | 5,5 | 97,14% / 28,25% / 0,24% | 1.169 / 563 / 6 |
| −10 | −10 | 0 | 31,82% | 5,0 | 10 | 4,0 | 0,00% / 0,00% / 0,00% | 0 / 0 / 0 |
| −10 | −6 | −4 | 31,82% | 5,0 | 0 | 0,0 | 98,41% / 44,91% / 0,43% | 1.169 / 784 / 18 |
| −10 | −5 | −5 | 31,82% | 5,0 | 9 | 5,5 | 100,00% / 98,41% / 44,91% | 1.169 / 1.169 / 784 |
| −10 | −4 | −6 | 31,82% | 5,0 | 10 | 4,0 | 100,00% / 100,00% / 98,41% | 1.169 / 1.169 / 1.169 |
| 5 | 0 | 5 | 36,88% | 4,5 | 0 | 0,0 | 100,00% / 96,01% / 11,11% | 1.169 / 1.167 / 221 |
| 5 | −1 | 6 | 36,88% | 4,5 | 10 | 4,0 | 100,00% / 100,00% / 96,01% | 1.169 / 1.169 / 1.167 |
| 5 | 1 | 4 | 36,88% | 4,5 | 5 | 4,0 | 96,01% / 11,12% / 0,36% | 1.167 / 221 / 8 |
| 5 | 5 | 0 | 36,88% | 4,5 | 10 | 4,0 | 0,00% / 0,00% / 0,00% | 0 / 0 / 0 |
| 5 | 9 | −4 | 36,88% | 4,5 | 0 | 0,0 | 96,98% / 47,22% / 0,00% | 1.169 / 726 / 0 |
| 5 | 10 | −5 | 36,88% | 4,5 | 5 | 4,0 | 100,00% / 96,98% / 47,22% | 1.169 / 1.169 / 726 |
| 5 | 11 | −6 | 36,88% | 4,5 | 10 | 4,0 | 100,00% / 100,00% / 96,98% | 1.169 / 1.169 / 1.169 |
| 10 | 0 | 10 | 31,76% | 4,0 | 0 | 0,0 | 100,00% / 100,00% / 100,00% | 1.169 / 1.169 / 1.169 |
| 10 | 4 | 6 | 31,75% | 4,5 | 15 | 5,5 | 100,00% / 100,00% / 97,90% | 1.169 / 1.169 / 1.169 |
| 10 | 5 | 5 | 31,76% | 4,0 | 3 | 2,0 | 100,00% / 97,90% / 37,88% | 1.169 / 1.169 / 638 |
| 10 | 6 | 4 | 31,76% | 4,0 | 0 | 0,0 | 97,90% / 37,88% / 0,00% | 1.169 / 638 / 0 |
| 10 | 7,5 | 2,5 | 31,75% | 4,5 | 12 | 4,5 | 2,42% / 0,17% / 0,00% | 54 / 3 / 0 |
| 10 | 10 | 0 | 31,75% | 4,5 | 15 | 5,5 | 0,00% / 0,00% / 0,00% | 0 / 0 / 0 |
| 10 | 12,5 | −2,5 | 31,76% | 4,0 | 5 | 4,5 | 1,02% / 0,07% / 0,00% | 47 / 4 / 0 |
| 10 | 14 | −4 | 31,76% | 4,0 | 3 | 2,0 | 87,73% / 36,93% / 0,10% | 1.095 / 744 / 6 |
| 10 | 15 | −5 | 31,76% | 4,0 | 0 | 0,0 | 100,00% / 87,74% / 36,95% | 1.169 / 1.095 / 744 |
| 10 | 16 | −6 | 31,75% | 4,5 | 15 | 5,5 | 100,00% / 100,00% / 87,69% | 1.169 / 1.169 / 1.095 |
| 20 | 0 | 20 | 32,26% | 3,5 | 0 | 0,0 | 100,00% / 100,00% / 100,00% | 1.169 / 1.169 / 1.169 |
| 20 | 14 | 6 | 32,26% | 3,5 | 12 | 2,5 | 100,00% / 100,00% / 98,62% | 1.169 / 1.169 / 1.169 |
| 20 | 15 | 5 | 32,26% | 3,5 | 0 | 0,0 | 100,00% / 98,61% / 34,69% | 1.169 / 1.169 / 572 |
| 20 | 16 | 4 | 32,26% | 3,5 | 4 | 1,0 | 98,61% / 34,73% / 0,00% | 1.169 / 572 / 0 |
| 20 | 20 | 0 | 32,26% | 3,5 | 12 | 2,5 | 0,00% / 0,00% / 0,00% | 0 / 0 / 0 |
| 20 | 24 | −4 | 32,26% | 3,5 | 0 | 0,0 | 93,88% / 15,69% / 0,11% | 1.169 / 369 / 2 |
| 20 | 25 | −5 | 32,26% | 3,5 | 4 | 1,0 | 100,00% / 93,88% / 15,69% | 1.169 / 1.169 / 369 |
| 20 | 26 | −6 | 32,26% | 3,5 | 12 | 2,5 | 100,00% / 100,00% / 93,87% | 1.169 / 1.169 / 1.169 |

**Due errori uguali nello stesso verso non si vedono.** Con A = B il livello di Corsa è 0,00% a
tutte e tre le soglie e per tutti e quattro i B, e nessuno dei 1.169 edifici ha una coppia oltre 4°.
Il massimo dello scarto per fascia resta fra 3,0 e 3,5° in [12,20), 1,5° in [20,40) e 0,5° in
[40,70]. Senza errori, sulle stesse coppie, il banco dei k dà 2,5, 1,5 e 0,5°: due errori uguali
lasciano il rumore del Motore girato, che in [12,20) vale fino a 1° in più.

**Coppia per coppia, lo scarto è quello del solo B meno A.** Il residuo 2 è nullo in tutte le coppie
guardate tranne al più 15 per combinazione, con un massimo di 5,5°. Il residuo 1 invece è nullo solo
nel 31,75-36,88% delle coppie e arriva a 5,0°, con una media fra 0,107 e 0,275°; a B fisso la quota
cambia al più di un centesimo da un A all'altro. Lo scarto con i due errori si ricava quindi
togliendo A da quello con il solo B. Da quello senza errori non si ricava, perché il Motore girato
cambia il rumore. Per lo stesso motivo, a B fisso e salvo quelle poche coppie, una riga alla soglia
s vale la riga con |B − A| più grande di 1, nello stesso verso, alla soglia s + 1: con B = 5, B − A
= 4 alla soglia 4, B − A = 5 alla soglia 5 e B − A = 6 alla soglia 6 danno tutte 96,01%.

**Il residuo 2 è diverso da zero solo con A non multiplo di 3.** Con A = −15, −6, 6, 9, 15 e 24 è
nullo in tutte le coppie; con tutti gli altri A diversi da zero non lo è in un numero di coppie da 3
a 15. La ricerca del giro parte dall'azimut del prisma e prova un passo grosso ogni 3°
(`src/corsa.rs:1558-1562`): con A multiplo di 3 prova gli stessi azimut assoluti di prima, con un
altro A ne prova altri, e dove il disaccordo ha due minimi vicini può fermarsi nell'altro. `[INF]`

**La bandiera di #75 segue |B − A| e il rumore del Motore.** Alla soglia s:

- con |B − A| = s, il livello di Corsa va dall'87,69 al 98,62%;
- con |B − A| = s + 1 è 100,00% in tutte le combinazioni misurate, alle soglie 4 e 5;
- con |B − A| = s − 1, alle soglie 5 e 6, va dall'11,11 al 47,22%;
- con |B − A| = 4 alla soglia 6 va dallo 0,00 allo 0,43%;
- con B − A = ±2,5 (B = 10) è 2,42 e 1,02% alla soglia 4, 0,17 e 0,07% alla soglia 5, zero alla
  soglia 6.

Il valore dentro ciascun intervallo dipende da B, cioè dal rumore che l'errore del Motore porta con
sé, e dal verso di B − A. Con B = 10, B − A = 4 dà 97,90% alla soglia 4, e B − A = −4 dà 87,73%.

**Bastia.** Il massimo dello scarto fra le coppie guardate, con il loro numero fra parentesi, e
quante delle quattro Corse alzano la bandiera di #75, come nel reperto 4 della ricerca 09
(`09-verifica-geometria.md:328-331`). I due Scenari danno gli stessi numeri. La bandiera di
`[verifica_lunghezza_ombra]` non si alza in nessuna delle 136 Corse, e non ha una colonna.

| B | A | B − A | estate | inverno | > 4° | > 5° | > 6° |
|---|---|---|---|---|---|---|---|
| 0 | 0 | 0 | 1,0 (8) | 2,0 (22) | 0 | 0 | 0 |
| −10 | 0 | −10 | 10,0 (6) | 12,0 (22) | 4 | 4 | 4 |
| −10 | −16 | 6 | 7,5 (6) | 7,0 (22) | 4 | 4 | 4 |
| −10 | −15 | 5 | 6,5 (6) | 6,0 (22) | 4 | 4 | 2 |
| −10 | −14 | 4 | 5,5 (6) | 5,0 (22) | 4 | 2 | 0 |
| −10 | −10 | 0 | 1,5 (6) | 2,0 (22) | 0 | 0 | 0 |
| −10 | −6 | −4 | 4,0 (6) | 6,0 (22) | 2 | 2 | 0 |
| −10 | −5 | −5 | 5,0 (6) | 7,0 (22) | 4 | 2 | 2 |
| −10 | −4 | −6 | 6,0 (6) | 8,0 (22) | 4 | 4 | 2 |
| 5 | 0 | 5 | 6,5 (8) | 6,5 (23) | 4 | 4 | 4 |
| 5 | −1 | 6 | 7,5 (8) | 7,5 (23) | 4 | 4 | 4 |
| 5 | 1 | 4 | 5,5 (8) | 5,5 (23) | 4 | 4 | 0 |
| 5 | 5 | 0 | 1,5 (8) | 1,5 (23) | 0 | 0 | 0 |
| 5 | 9 | −4 | 5,5 (8) | 5,5 (23) | 4 | 4 | 0 |
| 5 | 10 | −5 | 6,5 (8) | 6,5 (23) | 4 | 4 | 4 |
| 5 | 11 | −6 | 7,5 (8) | 7,5 (23) | 4 | 4 | 4 |
| 10 | 0 | 10 | 10,5 (8) | 12,0 (20) | 4 | 4 | 4 |
| 10 | 4 | 6 | 6,5 (8) | 8,0 (20) | 4 | 4 | 4 |
| 10 | 5 | 5 | 5,5 (8) | 6,0 (20) | 4 | 4 | 0 |
| 10 | 6 | 4 | 4,5 (8) | 6,0 (20) | 4 | 2 | 0 |
| 10 | 7,5 | 2,5 | 3,0 (8) | 4,5 (20) | 2 | 0 | 0 |
| 10 | 10 | 0 | 1,5 (8) | 2,0 (20) | 0 | 0 | 0 |
| 10 | 12,5 | −2,5 | 4,0 (8) | 4,0 (20) | 0 | 0 | 0 |
| 10 | 14 | −4 | 5,5 (8) | 6,0 (20) | 4 | 4 | 0 |
| 10 | 15 | −5 | 6,5 (8) | 6,5 (20) | 4 | 4 | 4 |
| 10 | 16 | −6 | 7,5 (8) | 7,5 (20) | 4 | 4 | 4 |
| 20 | 0 | 20 | 21,5 (8) | 22,0 (20) | 4 | 4 | 4 |
| 20 | 14 | 6 | 7,5 (8) | 8,0 (20) | 4 | 4 | 4 |
| 20 | 15 | 5 | 6,5 (8) | 7,0 (20) | 4 | 4 | 4 |
| 20 | 16 | 4 | 5,5 (8) | 6,0 (20) | 4 | 4 | 0 |
| 20 | 20 | 0 | 1,5 (8) | 2,0 (20) | 0 | 0 | 0 |
| 20 | 24 | −4 | 4,5 (8) | 5,5 (20) | 4 | 2 | 0 |
| 20 | 25 | −5 | 5,5 (8) | 6,5 (20) | 4 | 4 | 2 |
| 20 | 26 | −6 | 6,5 (8) | 7,5 (20) | 4 | 4 | 4 |

**Con A = B la bandiera di #75 non si alza mai.** Nessuna delle 16 Corse con due errori uguali e
nello stesso verso la alza, a nessuna soglia. Il massimo resta fra 1,5 e 2,0°; senza errori è 1,0°
d'estate e 2,0° d'inverno. Con B = 20 e A = 20 è 1,5 e 2,0°, mentre il solo B = 20 dà 21,5 e 22,0°.

**La bandiera di #75 segue B − A, con il rumore del Motore sopra.** Con |B − A| = 6 la bandiera
si alza alla soglia 6 in 30 Corse su 32; con |B − A| = 5, alla soglia 5, in 30 su 32;
con |B − A| = 4, alla soglia 4, in 30 su 32. Una differenza di 4° la alza anche alla soglia 5 in 24
Corse su 32, perché il rumore porta il massimo a 5,5 o 6,0°. Con B − A = ±2,5 si alza solo alla
soglia 4, in 2 Corse su 8.

**Coppia per coppia lo scarto è quello del solo B, meno A.** Sulle coppie guardate sia con la
combinazione sia con il solo B, lo scarto con i due errori è lo scarto con il solo B meno A, al
centesimo, in 1.644 coppie su 1.660 con A diverso da zero. Non è invece lo scarto senza errori più B
− A: quello vale in 258 coppie su 1.572, le sole guardate anche senza errori, con residui fino a
3,5°. Il residuo dipende quasi solo da B, come sul banco: il Motore girato cambia il rumore, il
prisma girato no.

Le 16 coppie con il residuo 2 diverso da zero sono le stesse otto coppie d'inverno, gli Edifici 0 e
1 alle Ore 11 e 35 del Periodo nei due Scenari, con B = 10 e A = 5 o 14. Con il solo B lo scarto è
12,0°; con A = 5 è 3,0° invece di 7,0, con A = 14 è −6,0° invece di −2,0. Con gli altri sette valori
di A diversi da zero le stesse coppie danno 12,0 − A. Né 5 né 14 sono multipli di 3, come sul banco,
e il meccanismo è quello del passo grosso detto sopra. `[INF]`

## Assunzioni e scelte dichiarate

- **Un azimut ogni 45° nei due banchi nuovi.** Sono un terzo delle coppie della ricerca 09, sugli
  stessi soli e sulle stesse forme, con gli stessi bit a errore zero (verifica 2). La scelta tiene
  il costo vicino a quello del banco della ricerca 09.
- **I k della ricerca 09 entrano con le sue colonne**, ristrette alle stesse coppie e non
  ricalcolate.
- **Il livello di Corsa dei banchi nuovi sta su altri edifici.** Con un azimut ogni 45° un edificio
  ha al più 112 coppie invece di 336, e quelli con almeno 12 coppie guardate sono 1.169 invece di
  1.503. Nei reperti 2 e 3 il livello di Corsa si confronta quindi con quello dello stesso banco
  senza errore, che è zero, o con il solo errore del Motore, non con il reperto 1.
- **Nessun `K_ATTESA` oltre 2.** Il banco parte da 6 celle d'ombra vera
  (`09-verifica-geometria.md:94-95`). Con k = 2 la fascia [12,20) letta contiene le ombre vere da 6
  a 10 celle; con k più grande ne conterrebbe solo una parte, e da 3,33 in su resterebbe vuota.
  `K_PRISMA` 4 invece non cambia L, e la base resta quella senza errore.
- **Nessun `K_PRISMA` fra 1 e 1,25.** Con 1,25 nessuna coppia supera 4°
  (`09-verifica-geometria.md:245-247`), e il bordo «da k in su» si legge dal k più grande verso 1:
  un valore fra 1 e 1,25 non lo può spostare. Per `K_ATTESA` quei valori ci sono, perché con 1,25
  due coppie superano la soglia.
- **I due criteri per i bordi di k sono miei.** Il ticket chiede dove ciascuna verifica comincia a
  vedere l'errore, e non dà un criterio. Il 95% delle coppie è quello che #76 usa per l'azimut.
  «Almeno una coppia» dice da dove la verifica comincia a vedere qualcosa, e per la Verifica del
  Motore è l'unico dei due che esiste (reperto 2).
- **La bandiera di `[verifica_lunghezza_ombra]` sta sulle coppie con L letta ≥ 12.** Il banco
  registra il rapporto solo da 12 celle in su, mentre una Corsa vera lo misura da 4
  (`src/corsa.rs:59`, `1915`). Il suo livello di Corsa qui è quindi sulle coppie che guarda anche la
  Verifica del Motore.
- **Il falso allarme del reperto 1 viene dal banco della potenza** a errore zero, 1.503 edifici. A
  errore zero il prisma e il Motore sono lo stesso calcolo, e vale anche il banco del rumore della
  ricerca 09, 3.870 edifici.
- **La griglia degli errori combinati è mia**: D = 0, ±4, ±5 e ±6, più ±2,5 con B = 10, su quattro
  valori di B. Fra 0 e 2,5° e fra 2,5 e 4° di |B − A| non c'è nessun punto: dove la verifica
  comincia a vedere due errori quasi uguali non è misurato. Due errori di verso opposto sono una
  combinazione sola, B = 5 e A = −1.
- **Uguale vuol dire al centesimo**, con una differenza sotto 0,005°. Lo scarto sta su una griglia
  di 0,5° (`PASSO_FINE_GRADI`, `src/corsa.rs:1403`), quindi due scarti o coincidono o distano almeno
  0,5°.
- **Il segno peggiore** vale per il livello di Corsa e per i bordi di un errore solo. Negli errori
  combinati ogni coppia (B, A) ha la sua riga, e non scelgo un segno.

## Limiti, e in che direzione spingono

- **Un terzo delle coppie.** I bordi per fascia stanno su un terzo delle coppie della ricerca 09.
  Dove una quota passa vicino al 95% fra due k della griglia, con tutte le coppie il bordo potrebbe
  cadere un passo più in là. `[INF]`
- **La griglia di k è fitta solo dove servono i bordi.** Altrove i passi sono più larghi, da 0,25 a
  0,5 e da 2 a 4, e lì una quota può non crescere in modo regolare. Nessun bordo cade in quei passi
  (reperto 2).
- **Gli errori combinati sono solo d'azimut.** Non ho provato una lunghezza sbagliata insieme a un
  azimut sbagliato, né `K_ATTESA` insieme a `DELTA_B`.
- **Le Corse degli errori combinati sono quelle di Bastia.** Le 117 posizioni non le ho rifatte. Le
  quattro Corse di Bastia danno due insiemi di coppie distinti, uno per stagione, perché i due
  Scenari danno le stesse coppie (`09-verifica-geometria.md:503-506`).
- **Il modello della Corsa di un edificio estrae i soli a caso** da tutta la semisfera del banco, e
  non lungo un giorno vero; per i soli la direzione dell'errore non è determinata. Con più edifici
  li tratta come indipendenti, e questo sovrastima il falso allarme di una Corsa con edifici uguali
  (`08-secondo-modo-ombra.md:384-388`).
- **Il banco ha i limiti della ricerca 09** (`09-verifica-geometria.md:494-497`): unioni di
  rettangoli allineate alla Griglia, terreno piano, nessun vicino.
- **Nessuna pagina in `fonti/`.** I riferimenti sono il codice, i ticket e le ricerche del progetto,
  a un commit fissato, come nelle ricerche 08 e 09.
- **I banchi e gli script non stanno nel repository**, come quelli delle ricerche 08 e 09.

## Strumentazione, rispetto a `3d9f1bf`

Nessuna modifica nuova al codice. Sopra una copia di `3d9f1bf` estratta con `git archive` ho
applicato la strumentazione della ricerca 08 e quella della ricerca 09, nell'ordine e senza
cambiarle (`09-verifica-geometria.md:517-533`). I tre errori della geometria si leggono già
dall'ambiente in una variabile per thread, `DELTA_B` dentro `src/motore.rs` a ogni chiamata del
Motore, e il banco `sweep_geo` accetta qualunque lista di errori: gli errori combinati sono
`DELTA_B` nell'ambiente insieme alla lista dei `DELTA_A`. Il nuovo sta solo negli script d'analisi,
fuori dal repository.

## Provenienza

Base: `3d9f1bf5d42468478f692eec7d18bc0f43b0f0c3`, `main` dopo la PR #74, preso dal worktree del ramo
`docs/ricerca-09-verifica-geometria` ed estratto con `git archive`. `cargo` e `rustc` 1.99.1 di
Homebrew, in release, su un Apple A18 Pro con 6 core (2 di prestazione e 4 di efficienza), macOS
27.2.1; Python 3.15.2. I comandi girano in una cartella di lavoro fuori dal repository, `$T`, dove
`rifai.sh` li rilancia in ordine, da capo. I file della ricerca 09 si leggono dalla sua cartella di
lavoro, `$R`, e quelli della ricerca 08 dalla sua, `$N`, senza scriverci. `$T/progetto` è una copia
di `$R/progetto`, il Progetto di Bastia della ricerca 08 con il percorso del file meteo reso
assoluto, e `diff -r` non vi trova differenze. `provenienza.sh` stampa l'impronta e la dimensione di
ogni file della tabella.

| uscita | sha256 (inizio) | comando, in `$T` |
|---|---|---|
| strumentazione | `7ccf71d5` | `strumentazione-09.diff` della ricerca 09, applicata dopo `08/strumentazione.diff` (`33289f4a`) e `08/esperimento_notte.rs` (`70850022`) della ricerca 08, senza modifiche, al passo 0 di `rifai.sh` |
| binario del banco (verifica 1) | `76171fc3` | `CARGO_TARGET_DIR=$T/target cargo test --release --manifest-path ombra/Cargo.toml -p ombra --no-run`: `target/release/deps/ombra-78682db9fb0c6adb`, lo stesso sha256 del binario in `$R` |
| binario di Bastia (verifica 1) | `9117f04f` | `CARGO_TARGET_DIR=$T/target-misura cargo build --release --manifest-path misura/Cargo.toml`: `target-misura/release/misura-dec` |
| banco dei k, `banco-k.tsv`, 97.270.899 byte | `c6d860f4` | `TERZI=1 AZ_PASSO=45 AZ_RUOTA=1 ERRORI=$ERRORI_K OUT=banco-k.tsv <binario del banco> --ignored esperimento_notte::banco::sweep_geo --nocapture`, con `ERRORI_K` in `rifai.sh`; 12.441,9 s nella riga `#FINE`, log in `banco-k.log` (`dc362377`) |
| banco dei k, secondo giro, `banco-k2.tsv`, 12.347.125 byte | `cacdab6d` | lo stesso comando con `ERRORI=d0,p1.65,a1.65 OUT=banco-k2.tsv`; 688,1 s, log in `banco-k2.log` (`84b2d3a1`) |
| banco degli errori combinati, `banco-ab_<B>.tsv` | `ac0dbbd4` (B = −10), `5e4e645f` (5), `634dc16e` (10), `c683406b` (20) | `DELTA_B=<B> TERZI=1 AZ_PASSO=45 AZ_RUOTA=1 ERRORI=<A di quel B, in rifai.sh> OUT=banco-ab_<B>.tsv <binario del banco> --ignored esperimento_notte::banco::sweep_geo --nocapture`, uno dopo l'altro; 2.413,2, 2.348,7, 2.956,0 e 2.482,7 s, log in `banco-ab_<B>.log` |
| Corse: 34 file `corse/b<B>/bastia_d<A>.txt`, elencati nel manifesto `corse.sha256` | `0bb44aef` (manifesto) | `corse-ab.sh <B> <A>`, prima con 0 e 0, poi con le 33 combinazioni; la durata di ogni giro, da 10 a 15 s, sta in `corse-ab.log` (`b5f27935`) |
| verifica 3 | — | i due `diff` del passo 4 di `rifai.sh`, fra `corse/b0/bastia_d0.txt` e `$R/corse/bastia_d0.txt`, che non stampano nulla |
| reperto 1, verifica 4 | `c972eabd` | `python3 analisi10.py livello $R/banco-geo.tsv $N/banco-potenza.tsv > tabelle/livello-geo.md` |
| reperto 2, verifica 2 per il banco dei k | `b2982c30` | `python3 analisi10.py k banco-k.tsv,banco-k2.tsv $R/banco-geo.tsv > tabelle/k.md` |
| reperto 3 sul banco, confronto fra prisma e Motore, verifica 2 per il banco degli errori combinati | `a8c1580d` | `python3 analisi10.py ab $T $R/banco-geo.tsv $N/banco-potenza.tsv > tabelle/ab.md` |
| reperto 3 a Bastia, con le 16 coppie fuori, verifica 5 | `a6470b3b` | `python3 analisi10.py corseab $T $R > tabelle/corse-ab.md` |
| verifica 6 | `d849cad2` | `python3 analisi10.py --selftest > tabelle/selftest.txt`, che stampa `selftest ok` e `selftest 10 ok` |
| banchi letti | `1ddd9c22` `$R/banco-geo.tsv`, 179.108.001 byte; `226eb48d` `$N/banco-potenza.tsv`, 178.630.922 byte | — |
| script | `fc6c0728` `analisi10.py`, `063309da` `analisi.py` (la copia di `$R/analisi.py`, stesso sha256), `c27a8ca9` `rifai.sh`, `fd7ac5b5` `corse-ab.sh`, `c660cc10` `provenienza.sh` | — |

`analisi10.py` esegue `analisi.py` della ricerca 09 e ne usa le funzioni. Il primo giro del banco
dei k ha girato accanto al banco degli errori combinati e alle Corse, quindi i suoi 12.441,9 s
includono la contesa; il secondo giro ha girato da solo. I due banchi nuovi insieme, 74 colonne
di errore su un terzo delle coppie, valgono circa 25 colonne su tutte, contro le 23 del banco della
ricerca 09.

## Riferimenti

- **URL** https://github.com/maeurong/OMBRA/tree/3d9f1bf · [V]
  **perché conta qui** è il codice misurato, lo stesso della ricerca 09
  **cosa se ne prende** il campo di `[verifica_lunghezza_ombra]` (`src/corsa.rs:69`) e la sua
  bandiera (`src/corsa.rs:1986-2019`); il minimo di 4 celle per misurare il rapporto
  (`src/corsa.rs:59`, `1915`); i due passi della ricerca del giro (`src/corsa.rs:1399-1403`) e la
  ricerca stessa, grossa dall'azimut del prisma e poi fine (`src/corsa.rs:1558-1567`); il commento
  che dice che cosa la verifica controlla (`src/corsa.rs:1449-1452`); la ricerca della lunghezza
  (`src/corsa.rs:1480-1483`); il calcolo di N (`src/corsa.rs:1530-1536`); l'azimut passato al
  Motore (`src/motore.rs:244-250`), dove entra `DELTA_B`
- **URL** https://github.com/maeurong/OMBRA/issues/78 · [V]
  **perché conta qui** è la domanda di questa ricerca
  **cosa se ne prende** i tre punti da misurare e la verifica a cui applicarli
- **URL** https://github.com/maeurong/OMBRA/issues/75 · [V]
  **perché conta qui** è il ticket che decide la verifica, e che questa ricerca blocca
  **cosa se ne prende** il perimetro: i numeri vanno a #75, la decisione resta lì
- **URL** [`09-verifica-geometria.md`](09-verifica-geometria.md) · [V]
  **perché conta qui** ha misurato gli errori della geometria uno per volta, sullo stesso codice
  **cosa se ne prende** il banco `banco-geo.tsv`, letto senza ricalcolo; la verifica e le fasce
  (righe 46-56, 85-88); gli errori e le loro variabili (61-69); le forme e i soli del banco (90-97,
  94-95); le Corse (99-104, 503-506); gli stessi bit a errore zero (116-120); il guadagno −1 del
  prisma (139-149); l'errore minimo visto (208-218, 477-479); l'uguaglianza fra prisma e Motore
  dedotta dai guadagni (226-229), che il reperto 3 misura; i bordi di k dedotti dal codice (252-257,
  305-308) e le quote di `K_PRISMA` 1,25 (245-247); l'errore di lunghezza che non sposta tutte le
  coppie (267-269); `[verifica_lunghezza_ombra]` cieca a `K_PRISMA` (274-276); `rett 2x100`
  (310-314); il reperto 4 (328-331); il reperto 5 (437-440), da riprodurre a errore zero; i limiti
  del banco (494-497), la strumentazione (517-533) e il binario di Bastia (550)
- **URL** https://github.com/maeurong/OMBRA/blob/3d9f1bf/docs/ricerca/08-secondo-modo-ombra.md · [V]
  **perché conta qui** ha misurato l'errore dentro il Motore sullo stesso banco, e ha costruito il
  modello della Corsa di un edificio
  **cosa se ne prende** il banco della potenza, letto senza ricalcolo; il guadagno dell'errore del
  Motore (riga 175); il modello della Corsa di un edificio (195-202) e il suo limite (384-388)

## Cosa ne prende OMBRA

Letture per #75, non decisioni.

- **Per la soglia.** Senza errore i falsi allarmi sono zero a tutte e tre le soglie. Con un azimut
  del prisma sbagliato di 5° la potenza è 100,00%, 95,83% e 35,96% alle soglie 4, 5 e 6: come
  l'errore del Motore alla soglia 4, qualche punto sotto alle altre due (reperto 1). Con due errori,
  alla soglia 5, |B − A| = 6 alza la bandiera di #75 nel 100,00% delle Corse, |B − A| = 5 fra
  l'87,74 e il 98,61%, |B − A| = 4 fra l'11,12 e il 47,22% (reperto 3).
- **Per il messaggio della bandiera di #75.** Un errore d'azimut comune al Motore e al prisma, A =
  B, non si vede a nessuna soglia (reperto 3). «Il Motore e la geometria non concordano» dice ciò
  che la verifica confronta: il Motore con la geometria, non con il sole vero, come il codice
  dichiara (`src/corsa.rs:1449-1452`).
- **Per la nota del Giornale sugli errori di lunghezza.** Dire che li prende
  `[verifica_lunghezza_ombra]` vale per la lunghezza attesa, `K_ATTESA`. Da 0,85 in giù e da 1,5 in
  su la bandiera di `[verifica_lunghezza_ombra]` si alza in almeno il 99,78% delle Corse, con 1,4 e
  1,45 nel 28,95 e nel 79,73%; da 0,9 a 1,35 non si alza, e la bandiera di #75 si alza al più nello
  0,05% delle Corse (reperto 2). Non vale per la lunghezza del prisma, `K_PRISMA`: la vede solo la
  Verifica del Motore, da 0,8 in giù e da 1,5 in su, mai nel 95% delle coppie di una fascia, e da
  0,85 a 1,45 non la vede nessuna delle due (reperto 2).
- **Per l'errore minimo nella nota.** L'errore minimo visto nel 95% delle coppie, 7,5° salvo 10° in
  [12,20) alla soglia 6 e 5° in [40,70] alla soglia 4 (`09-verifica-geometria.md:212-216`), vale per
  un errore solo. Con due errori conta |B − A|, con il rumore che porta B: lo stesso |B − A| dà
  quote diverse secondo B e il verso, e alla soglia 5, con |B − A| = 4, il livello di Corsa va
  dall'11,12 al 47,22% (reperto 3).
- **Per l'uguaglianza fra prisma e Motore.** La ricerca 09 l'aveva dedotta in media, e in media
  vale. Coppia per coppia no: con il prisma a +5° e il Motore a −5°, alla soglia 5, 76.446 coppie su
  184.362 superano la soglia con un errore e non con l'altro (reperto 3). Dallo scarto resta
  impossibile dire chi sbagli. In una prova su singole coppie, iniettare l'errore nel prisma non
  equivale a iniettarlo nel Motore. `[INF]`
