# 07 — K↓ e K↑ negativi all'alba: da dove vengono nel passo di monte

Ticket: maeurong/OMBRA#70, «K↓ e K↑ negativi all'alba: da dove vengono nel passo di monte», parte
della mappa #29. Ricerche d'ingresso: `01-passo-fuso.md:157-182` (`direct_rad` è DNI, e nel ramo
misurato non si azzera di notte), `01-passo-fuso.md:186-207` (il passo di notte),
`06-strato-python-monte.md:184-187` (il taglio dello zenit a 89° di `umep-solweig`),
`04-stato-termico.md:109` (il sole al centro dell'intervallo del record).

**Fonti.** Codice di monte `UMEP-dev/solweig` al commit pinnato
`41840b74cd7c003f88dbde0c30fff736cb51bd5d` (tag `v0.1.0b101`), in un clone fuori dal repository.
Ogni `percorso:riga` di monte senza altra indicazione è relativo a quel commit; gli estratti
verbatim stanno in `fonti/solweig-41840b7-k-alba.md`. `UMEP-dev/umep-solweig` al commit
`ff5bc5c1dc2512740e02fc5ae81d23cd2bd5e91e`, prefisso `U:`, estratti in
`fonti/umep-solweig-ff5bc5c-k-notte.md`. OMBRA al commit `60419bc` (ramo della PR #69, 0.5.0):
ogni `src/…` e `vendor/…` è relativo a quel commit.

Tag: `[V]` letto nella fonte · `[M]` misurato con comando · `[INF]` inferenza · `[NON TROVATO]` ·
`[LETTO, NON ESEGUITO]` codice letto e non fatto girare.

**Banco di misura.** Tre strumenti, tutti fuori dal repository.

1. **Le quattro Corse di Bastia su OMBRA.** Worktree usa e getta a `60419bc`, con un aggancio
   aggiunto in `src/corsa.rs` dentro `marcia`. L'aggancio fa due cose. Se c'è la variabile
   `OMBRA_R07_DUMP`, scrive per ogni Ora altezza e azimut del sole, GHI, DNI, DHI e clearness index
   passati al passo, e i raster K↓, K↑, Tmrt, UTCI e la frazione illuminata del passo, tutto in `f32`.
   Con `OMBRA_R07_VARIANTE=dni0` mette a zero `direct_rad` nelle Ore col sole al centro a 0° o
   sotto. Con `k0` mette a zero, nelle stesse Ore, anche `diffuse_rad` e `global_rad`. Con `base`,
   o senza la variabile, il passo riceve ciò che riceve la 0.5.0. Progetto: `casi/bastia/progetto` copiato,
   con il `meteo` dei due Periodi che punta al file di Perugia
   (`ITA_Perugia.161810_IGDG.epw`, sha256 `45d3fd76d7b4748b3c2506c637b2aa67f8cfb12308491f5c91f1d5e31361d4e1`;
   il file non è nel repository e non ne ho copiato righe). Comandi, `cargo 1.99.1`, macOS arm64:

   ```
   cargo build --release --bin ombra
   OMBRA_R07_VARIANTE=<base|dni0|k0> OMBRA_R07_DUMP=<cartella> target/release/ombra esegui <progetto>
   python3 -I analizza.py <radice delle tre cartelle>
   ```

   Le Corse escono nell'ordine stato-di-fatto estate, stato-di-fatto inverno, interventi estate,
   interventi inverno (`esegui` le stampa in quell'ordine). Griglia 50 × 50, 48 Ore per Corsa,
   quindi 120.000 celle-Ora per Corsa.
2. **Lo strato Python di `solweig` al pin.** La wheel `solweig==0.1.0b101` di PyPI in un virtualenv
   Python 3.12.13 creato con `uv 0.12.9` nella cartella di lavoro, come in `04-stato-termico.md`.
   DSM 40 × 40 a 1 m con un blocco 10 × 10 alto 12 m; `Weather.from_epw` sul file di Perugia per il
   15 e 16 luglio, `Location(43.07, 12.56, utc_offset=1)`; una spia su
   `solweig.api._calculate_single` legge K↓, K↑ e Tmrt dopo ogni passo. Comando:
   `SOLWEIG_NO_GPU=1 <venv>/bin/python -I monte.py <file.epw>`.
3. **L'anno intero del file.** Per ogni record, l'altezza del sole al centro dell'ora con lo
   `sun_position` della wheel (lo stesso SPA che OMBRA porta dalla 0.4.0), a 43,07 N, 12,56 E,
   UTC+1, anno 2021. Comando: `<venv>/bin/python -I anno.py <file.epw>`.

Gli script e l'aggancio restano nella cartella di lavoro della sessione e non entrano nel
repository. Chi rifà le misure li riscrive dalla descrizione sopra: sono poche righe ciascuno.

---

## Premesse del brief, verificate

- `src/corsa.rs:84-93`: tolleranza `0.1` e intervallo `(-0.1, 1410.0)` ai Punti, con la misura
  K↓ −0,0434 e K↑ −0,0101 all'Ora `2021-07-15T04:00`. Rifatta e confermata (§1). `[V]`, `[M]`
- `src/corsa.rs:1702-1708`: la nota del Giornale. Il controllo guarda solo i Punti, e il campo K
  non arriva nemmeno fra i risultati: `Campi` porta Tmrt e UTCI per cella, K solo nella
  `SerieDiPunto` (`src/corsa.rs:223-245`, `:268-271`). `[V]`
- `01-passo-fuso.md:164-172`: `diffusefraction` divide per sin(h) e il Rust moltiplica per sin(h).
  Vero, ma qui non è la causa: `diffusefraction` non entra nel ramo misurato, che è quello di
  OMBRA (`src/scalari.rs:6-11`, `pysrc/solweig/models/weather.py:236-238`). Entra solo in `rad_g0`,
  che a sole sotto l'orizzonte vale 0 (`src/scalari.rs:392-396`). Il colpevole è la moltiplicazione
  per sin(h) e non la divisione (§1). `[V]`
- **Correzione marginale a `06-strato-python-monte.md:184`.** Il taglio «altitude < 1.0» non è dello
  strato Python di `solweig`: è di `umep-solweig`, ed è un taglio dello **zenit**, che porta a 89°
  ogni zenit fra 89° e 90° (`U:src/umep_solweig/util/SEBESOLWEIGCommonFiles/Solweig_v2015_metdata_noload.py:81-84`).
  Agisce solo col sole fra 0° e 1°. A −2,45° non tocca niente. La ricerca 06 lo dice già, alla
  riga 185. `[V]`
- **Correzione marginale a `src/corsa.rs:53-56`.** «The step shades from 3° up» non descrive
  il passo. `min_sun_altitude = 3.0` (`rust/src/pipeline.rs:671`) fissa soltanto la portata
  orizzontale dell'ombra, `altezza massima / tan 3°` (`rust/src/shadowing.rs:421-422`). Fra 0° e 3°
  il passo traccia le ombre, accorciate a quella portata. Sotto 0° non ne traccia nessuna e
  restituisce tutto al sole (`rust/src/shadowing.rs:222`). Per #70 conta solo il secondo caso,
  perché all'Ora in esame il sole è a −2,49°. Il primo riguarda #71: lo segnalo e non lo
  approfondisco. `[V]`

---

## 1. Quale termine porta K sotto zero

**Il termine diretto, `DNI · shadow · sin h`, con `sin h < 0` e `shadow = 1`.** Riga di monte:
`rust/src/pipeline_radiation.rs:173` per K↓ (`*kd = rad_i * shadow[[r, c]] * sin_alt`) e `:63` per
K↑ (`let rad_i_sin_alt = rad_i * (altitude * PI / 180.0).sin();`, usato a `:89`). Nella copia
vendorata le righe sono le stesse (`vendor/solweig/src/pipeline_radiation.rs:63`, `:89`, `:173`).
`[V]`

**Il record.** L'Ora `2021-07-15T04:00+01:00/PT1H` è la quinta del Periodo estivo (Ora 4 contando da
zero) e legge il record EPW del 15/7 ore 5. Valori passati al passo dalla 0.5.0, letti dall'aggancio:
GHI 0, DNI 1, DHI 0 W/m², Ta 19,9 °C, clearness index 0,6977 (portato dalla sera prima). Il sole al
centro dell'Ora, alle 04:30, è a **h = −2,4879°**, azimut 56,54°; sin h = −0,043408. All'inizio
dell'Ora il sole è a −7,50°, alla fine a +2,00°. `[M]`

**Perché DNI vale 1 con il sole sotto l'orizzonte.** Il record EPW è la media dell'ora: il sole
sorge verso le 04:48 e dà luce negli ultimi minuti. Il passo valuta invece il sole al centro
dell'ora (`04-stato-termico.md:109`), quando è ancora sotto. OMBRA passa DNI e DHI del file come
sono, anche col sole sotto l'orizzonte (`src/scalari.rs:451`): è la decisione del 2026-11-23 scritta in
`src/scalari.rs:6-11`. `[V]` sul codice, `[INF]` sull'ora del sorgere,
interpolata fra −7,50° e +2,00°.

**Gli addendi di K↓** (`rust/src/pipeline_radiation.rs:173-176`), all'Ora 4, in ogni cella:

| Addendo | Espressione | Valore | Perché |
|---|---|---|---|
| diretto | `rad_i · shadow · sin_alt` | 1 · 1 · (−0,043408) = **−0,043408** | `shadow = 1`: sotto 0° le ombre non si tracciano e tutto è al sole (`shadowing.rs:222`, `pipeline.rs:676-683`) |
| diffuso | `drad = ani_lum · rad_d` | 0 | `rad_d = DHI = 0` (`pipeline.rs:1637-1639`) |
| riflesso dai muri | `albedo_wall · (1 − svfbuveg) · (rad_g · (1 − F_sh) + rad_d · F_sh)` | 0 | `rad_g = rad_d = 0` |
| **K↓** | | **−0,043408** | |

Misura: K↓ vale −0,043408 in **tutte** le 2500 celle, in entrambe le Corse estive, e la frazione
illuminata del passo è 1,0 in ogni cella. `[M]`

**Gli addendi di K↑** (`rust/src/pipeline_radiation.rs:63`, `:88-89`):

| Addendo | Espressione | Valore |
|---|---|---|
| diretto riflesso | `gvfalb · rad_i · sin h` | `gvfalb` · (−0,043408) |
| diffuso e riflesso | `ct · gvfalbnosh`, con `ct = rad_d · sv + albedo_b · (1 − sv) · (rad_g · (1 − F_sh) + rad_d · F_sh)` | 0, perché `ct = 0` |

Sul campo K↑ va da −0,010641 a −0,006701 W/m² (stato-di-fatto) e da −0,010641 a −0,004624
(interventi). Ai Punti 1, 2, 3 vale −0,0074, −0,0074 e −0,0101, quindi `gvfalb` vale circa 0,171,
0,171 e 0,233. `gvfalb` non è mai negativo, e il segno viene tutto da sin h. `[M]`, `gvfalb`
ricavato per divisione.

**Perché nessuno lo ferma.** Il passo ha un'altra guardia sul sole sotto l'orizzonte, ma non la
applica a K↓ e K↑:

- le componenti laterali di K del cielo anisotropo si sommano solo con `solar_altitude > 0.0`
  (`rust/src/sky.rs:593-600`; vendorato `sky.rs:470`); anche la luminanza del cielo `lum_chi` si
  azzera sotto l'orizzonte (`rust/src/pipeline.rs:1458-1472`);
- K↓ (`pipeline.rs:1683-1694`) e K↑ (`pipeline.rs:1330-1352`, `compute_kup`) non hanno condizione;
- il commento dell'ombra dà per scontato che qualcun altro azzeri: «shortwave is zeroed at night,
  so the shadow value does not affect any output» (`rust/src/shadowing.rs:219-220`); lo stesso dice
  la docstring del test `tests/test_night_shadow_skip.py:6-7`;
- quel qualcun altro è lo strato Python, ma solo nel ramo calcolato: `self.direct_rad = 0.0` a
  `pysrc/solweig/models/weather.py:280`. Nel ramo misurato `direct_rad = measured_direct_rad`
  senza condizione (`weather.py:236-238`);
- il test di monte che controlla K nullo di notte (`tests/test_api.py:623-659`, «Shortwave must be
  zero at night») usa un `Weather` senza radiazione misurata, cioè il ramo calcolato. Il caso del
  ramo misurato non è coperto. `[V]`

**Nella Tmrt.** K↓ e K↑ entrano come `(kdown + kup) · f_up`, moltiplicati per `abs_k`
(`rust/src/tmrt.rs:151-154`). Le componenti laterali valgono zero per la guardia di `sky.rs:593`.
L'effetto sulla Tmrt è quindi solo quello del termine verticale, e abbassa la Tmrt (§4). `[V]`,
`[M]`

## 2. Viene da ciò che OMBRA passa, o dal passo?

**Da tutti e due, e lo strato Python di `solweig` passa la stessa cosa.** Il passo non ha guardia
(§1). L'ingresso ha DNI > 0 con h < 0, ed è esattamente l'ingresso che il Python di `solweig` al
pin costruisce per lo stesso record. `[V]`, `[M]`

**`solweig` al pin, eseguito.** Con `Weather.from_epw` sul file di Perugia, il record con
l'etichetta 07-15 05:00 (sole a −2,4512°, DNI 1, DHI 0, GHI 0) dà K↓ = **−0,042769** in 1600 celle
su 1600 e K↑ fra −0,009105 e −0,008390, anche qui in tutte le celle. Il risultato è lo stesso col
cielo anisotropo e con quello isotropo. Il record dopo, 16/7 05:00 (sole a −2,64°, GHI = DNI =
DHI = 1), ha K↓ positivo, fra 0,58 e 0,95. Nessun altro record dei due giorni scende sotto zero.
`[M]` con `monte.py`. L'altezza differisce da quella di OMBRA (−2,4879°) di 0,037°: `from_epw`
data i record con l'anno del file, il 2005, e il Periodo di OMBRA è nel 2021. `[INF]`

Cosa fa lo strato Python, voce per voce, su quel record:

| Grandezza | `solweig` al pin (`S:`) | OMBRA 0.5.0 | `umep-solweig` (`U:`) |
|---|---|---|---|
| altezza del sole | al centro dell'ora, nessun taglio (`weather.py:164-191`) | al centro dell'Ora, nessun taglio (`src/corsa.rs:1311-1319`) | al centro dell'ora; zenit fra 89° e 90° portato a 89° (`U:…/Solweig_v2015_metdata_noload.py:81-85`), quindi a −2,45° nessun taglio |
| `direct_rad` | DNI del file, senza condizione (`weather.py:236-238`) | DNI del file (`src/scalari.rs:451`) | `radI` dal file meteo (`U:…/Solweig_run.py:281-283`) |
| `diffuse_rad`, `global_rad` | DHI e GHI del file | gli stessi | gli stessi |
| clearness index | riportato dalla sera prima, non entra in K | lo stesso | non entra in K |
| l'Ora | calcolata per intero, nessun salto (`01-passo-fuso.md:186-191`) | calcolata per intero | **ramo di notte: K↓, K↑ e tutte le K a zero** (`U:…/Solweig_2026a_calc_forprocessing.py:233`, `:581-600`) |

`[V]` sulle tre colonne.

- **`umep-solweig`** non dà valori negativi su questo record: con `altitude > 0` falso prende il
  ramo di notte, «Nocturnal K fluxes set to 0». Il runner chiama `Solweig_2026a_calc`
  (`U:…/Solweig_run.py:19`, `:742`), e quel calcolo ha la stessa forma di `Solweig_2025a_calc`
  (`U:…/Solweig_2025a_calc_forprocessing.py:219`, `:481-495`). `[LETTO, NON ESEGUITO]`:
  `umep-solweig` vuole l'ambiente di QGIS, e non l'ho installato.
- **UMEP-processing**, il SOLWEIG originale di cui monte dichiara la parità, fa lo stesso: K a zero
  nel ramo di notte (`fonti/umep-processing-a7798db-stato-notturno.md:112-119`, catturato per la
  ricerca 04). `[V]`
- Il clearness index non c'entra: non compare in nessun addendo di K↓ e K↑
  (`pipeline_radiation.rs:63`, `:88-89`, `:173-176`). Perez non c'entra: entra in `drad`
  moltiplicato per `rad_d`, che vale 0. `[V]`

**Lettura.** Monte ha spostato in Rust il passo di UMEP e ha tolto il ramo di notte: il passo è
uno solo, e calcola anche di notte (`01-passo-fuso.md:188-191`). L'azzeramento di K a sole sotto
l'orizzonte è rimasto affidato a due guardie parziali: lo strato Python, solo nel ramo calcolato, e
`sky.rs`, solo per le K laterali. Con radiazione misurata e sole sotto l'orizzonte non scatta
nessuna delle due. `[V]` sulle righe citate. Che sia andata così nella storia di monte è
`[INF]`: non ho letto i commit che hanno tolto il ramo.

## 3. Il campo: il valore negativo c'è anche fuori dai Punti?

**Sì: all'Ora 4 è negativo in ogni cella, e solo all'Ora 4.** Quattro Corse di Bastia col file di
Perugia, 120.000 celle-Ora ciascuna. `[M]` con `analizza.py`.

| Corsa | celle-Ora con K↓ < 0 | minimo K↓ e dove | celle-Ora con K↑ < 0 | minimo K↑ e dove |
|---|---|---|---|---|
| stato-di-fatto estate | **2500** (tutte all'Ora 4) | −0,043408, uguale in ogni cella (la prima trovata è in riga 0, colonna 0), Ora 4 | **2500** (tutte all'Ora 4) | −0,010641 in (22, 0), Ora 4 |
| stato-di-fatto inverno | 0 | — | 0 | — |
| interventi estate | **2500** (tutte all'Ora 4) | −0,043408, uguale in ogni cella, Ora 4 | **2500** (tutte all'Ora 4) | −0,010641 in (22, 0), Ora 4 |
| interventi inverno | 0 | — | 0 | — |

Nessun NaN in K↓ e K↑ su nessuna cella-Ora. L'Ora 4 è il 2,08 % delle celle-Ora di una Corsa
estiva. `[M]`

**Le altre Ore dell'alba e del tramonto.** Ho cercato ogni Ora col sole al centro a 0° o sotto e
radiazione nel record. Fuori dall'Ora 4 nessuna va sotto zero. Il termine diretto negativo però
c'è in due di esse, coperto dal diffuso. `[M]`

| Ora | sole al centro | GHI / DNI / DHI | K↓ sul campo | termine diretto nascosto |
|---|---|---|---|---|
| estate, Ora 28 (16/7 04:00) | −2,675° | 1 / 1 / 1 | da 0,2385 a 0,8663 (stato-di-fatto); da 0,2048 a 0,8277 (interventi) | −0,046672 in ogni cella |
| inverno, Ora 7 (15/1 07:00) | −1,462° | 2 / 0 / 2 | da 0,6208 a 1,8516; da 0,5874 a 1,8052 | nessuno: DNI = 0 |
| inverno, Ora 31 (16/1 07:00) | −1,375° | 2 / 2 / 2 | da 0,5728 a 1,8036; da 0,5394 a 1,7572 | −0,047994 in ogni cella |

Al tramonto nessuna Ora dei due Periodi ha il sole al centro sotto l'orizzonte con radiazione. Le
ultime Ore con luce hanno il sole sopra (estate: Ora 19 a +2,17°, Ora 43 a +2,07°; inverno: Ora 16
a +4,11°, Ora 40 a +4,30°); le Ore dopo hanno GHI = DNI = DHI = 0. `[M]`

**Perché il Giornale non lo vede.** La verifica della notte buia (`src/corsa.rs:1417-1427`)
richiede zero esatto, ma solo nelle Ore col sole sotto l'orizzonte all'inizio **e** alla fine.
L'Ora 4 finisce col sole a +2,00°, quindi non è notte piena e la verifica non la guarda. Il
controllo dei Punti la vede, e la tolleranza la lascia passare. `[V]`, `[M]`

**Sull'anno intero del file**, sempre a Bastia. `[M]` con `anno.py`; il segno di K è `[V]` sul codice.

- 161 record hanno il sole al centro a 0° o sotto e DNI > 0: 110 all'alba, 51 al tramonto, con DNI
  fra 1 e 8 W/m² e il sole fra −3,99° e −0,02°.
- **13 record hanno GHI = DHI = 0.** Lì K↓ vale esattamente `DNI · sin h` in ogni cella, come
  all'Ora 4: da −0,0434 a **−0,0723** W/m². Il minimo è il 29/10 ore 7 (DNI 2, sole a −2,07°). I
  13 record sono il 3, 4, 5 e 6/5 ore 20; il 15/7 ore 5 e il 17/7 ore 5; il 14, 15 e 16/8 ore 20;
  l'11/9 ore 6; il 22/10 ore 18; il 29/10 e il 31/10 ore 7.
- **2 record hanno GHI = 1, DHI = 0** (9/9 e 10/9, ore 6). Lì K↓ è negativo dove il cielo è aperto,
  perché il solo termine positivo è il riflesso dai muri, `albedo_wall · (1 − svfbuveg) · GHI`.
  `[INF]`: questi due record non li ho fatti girare.
- Negli altri 146 il diffuso copre il termine diretto. Il termine diretto più negativo è −0,104 W/m² il 13/8 ore 20
  (DNI 2, DHI 1, sole a −2,98°). Il minimo K↓ dell'Ora 28 suggerisce che diffuso e riflesso valgano
  almeno 0,285 · DHI nella cella meno favorita di Bastia. Con questa stima nessuno dei 146 andrebbe
  sotto zero. `[INF]`: la stima vale per questa geometria.

## 4. Le vie d'uscita, e cosa cambia nei campi

Misurate sulle quattro Corse, contro la 0.5.0 così com'è. «Ovunque» vuol dire in tutte le 2500 celle;
nessun'altra Ora cambia, e lo stato termico non porta l'effetto alle Ore dopo, perché K non entra
nel ritardo termico (`rust/src/pipeline.rs:1289-1291`, che legge `gvf_lup` e `tg_temp`). `[M]`

### a. Tenere la tolleranza

Nei campi non cambia niente. Restano:

- K↓ −0,0434 e K↑ fino a −0,0106 su tutto il campo all'Ora 4 delle due Corse estive (§3);
- la Tmrt di quell'Ora più bassa al massimo di 0,00046 K, la UTCI al massimo di 0,00017 °C (lo
  scarto fra la 0.5.0 e la variante `dni0`, sotto);
- il termine diretto negativo nascosto nelle Ore 28 d'estate e 31 d'inverno: −0,047 W/m² su K↓,
  0,0005-0,0006 K sulla Tmrt.

La tolleranza di 0,1 è un margine scelto e non legato a `DNI · sin h`. Su questo file regge in
tutti i 13 record a campo negativo dell'anno (minimo −0,0723). Il 13/8 ore 20 ha già un termine
diretto di −0,104, coperto dal diffuso. Un file con DNI ≥ 3 W/m² e DHI = 0 col sole fra −2° e −3°
la supererebbe. `[M]` sui numeri, `[INF]` sul file ipotetico. La tolleranza guarda solo i Punti, e
il campo resta senza controllo (`src/corsa.rs:1702-1720`). `[V]`

### b. Portare a zero i negativi, dichiarandolo nel Giornale

Tre modi distinti, con effetti diversi.

**b1. Tagliare a zero K↓ e K↑ dopo il passo.** Cambia solo il valore scritto ai Punti all'Ora 4:
+0,0434 su K↓, da +0,0074 a +0,0101 su K↑. La Tmrt e la UTCI non cambiano, perché il passo le
calcola dentro di sé dalle K negative (`rust/src/pipeline.rs:1831`, prima di restituire).
Il Giornale mostrerebbe K = 0 accanto a una Tmrt calcolata con K < 0: lo scarto vale meno di
0,0005 K, ma il Giornale dichiarerebbe un ingresso che il passo non ha usato. Il termine nascosto delle Ore 28 e 31 resta. `[V]`
sul codice, `[M]` sui valori ai Punti.

**b2. Mettere a zero DNI quando il sole al centro è a 0° o sotto** (variante `dni0`). Cambia
l'ingresso del passo, e con esso la decisione del 2026-11-23 (`src/scalari.rs:6-11`), solo per la
diretta. `[M]`:

| Corsa | Ora | K↓ | K↑ (massimo) | Tmrt (massimo \|Δ\|) | UTCI (massimo \|Δ\|) |
|---|---|---|---|---|---|
| estate, entrambe | 4 | +0,043408 ovunque | +0,010641 | +0,000458 K | +0,000162 °C (s.d.f.), +0,000166 (int.) |
| estate, entrambe | 28 | +0,046672 ovunque | +0,011441 | +0,000519 K | +0,000180 °C |
| inverno, entrambe | 31 | +0,047994 ovunque | +0,011765 | +0,000610 K | +0,000201 °C |

Dopo, nessuna cella-Ora ha K < 0. Il diffuso del record resta: all'Ora 28 K↓ è ancora fra 0,24 e
0,87 W/m², all'Ora 7 d'inverno fra 0,59 e 1,85. Il segno è sempre «Tmrt più alta», perché la variante toglie
un contributo negativo.

**b3. Mettere a zero DNI, DHI e GHI quando il sole al centro è a 0° o sotto** (variante `k0`).
È quello che fa il ramo di notte di UMEP per le K. Non è il ramo di notte intero, perché UMEP lì
cambia anche L↑ (`04-stato-termico.md`, §1). `[M]`:

| Corsa | Ora | K↓ (massimo \|Δ\|) | Tmrt (massimo \|Δ\|) | UTCI (massimo \|Δ\|) |
|---|---|---|---|---|
| estate, entrambe | 4 | +0,043408 | +0,000458 K | +0,000166 °C |
| estate, stato-di-fatto | 28 | −0,866 | −0,009064 K | −0,003053 °C |
| estate, interventi | 28 | −0,828 | −0,008606 K | −0,002897 °C |
| inverno, stato-di-fatto | 7 / 31 | −1,852 / −1,804 | −0,024048 / −0,022675 K | −0,008633 / −0,007000 °C |
| inverno, interventi | 7 / 31 | −1,805 / −1,757 | −0,023285 / −0,021942 K | −0,008376 / −0,006794 °C |

Il segno è quello atteso: dove c'era diffuso la variante lo toglie e la Tmrt scende. Ai Punti gli
scarti sono più piccoli dei massimi sul campo, che stanno sul bordo della Griglia (righe 48-49,
colonne 0-1).

### c. Segnalare a monte

Nei campi di OMBRA non cambia niente finché il pin non si sposta. Che cosa si segnalerebbe, tutto
`[V]` al pin:

- nel ramo misurato `direct_rad` resta il DNI del file col sole sotto l'orizzonte
  (`weather.py:236-238`), mentre il ramo calcolato lo azzera (`:280`);
- il passo moltiplica per sin h < 0 senza guardia (`pipeline_radiation.rs:63`, `:173`), con
  `shadow = 1` forzato (`shadowing.rs:222`);
- il commento di `shadowing.rs:219-220` e la docstring di `tests/test_night_shadow_skip.py:6-7`
  dicono il contrario;
- le K laterali hanno la guardia `solar_altitude > 0.0` (`sky.rs:593`), K↓ e K↑ no;
- il test di `tests/test_api.py:623-659` copre la notte solo col ramo calcolato.

Stato di monte. `main` è a `245e8d5` (`v0.1.0b106`, 2026-12-09). Fra il pin e `245e8d5` non cambia
nessuna riga di `rust/src/pipeline_radiation.rs`, `shadowing.rs`, `pipeline.rs`, `sky.rs` e
`pysrc/solweig/computation.py`. Cambiano `weather.py` e `timeseries.py`, ma non su questo punto:
il clearness index di giorno tagliato a 1, e un controllo dello spazio su disco
(`git diff --stat 41840b7 245e8d5 -- <quei file>`). `[M]` Nessuna issue di `UMEP-dev/solweig`
parla di K negativo o della radiazione misurata di notte (`gh issue list --repo UMEP-dev/solweig
--state all --limit 40`, 15 issue, e `gh search issues --repo UMEP-dev/solweig` con `negative`,
`kdown`, `night`, `sunrise`, `horizon`, `direct`). `[M]`

Dove monte potrebbe correggere, e cosa vorrebbe dire per OMBRA. `[INF]`:

- **nello strato Python**, azzerando la diretta misurata col sole sotto l'orizzonte come fa il ramo
  calcolato. OMBRA porta lo strato Python a mano in `src/scalari.rs`, quindi dovrebbe portare
  anche la correzione: è la variante b2;
- **nel passo**, mettendo su K↓ e K↑ la guardia di `sky.rs:593`. Arriverebbe con il prossimo
  `estrai.py` sul pin nuovo, senza toccare `src/scalari.rs`. L'effetto dipende da dove va la
  guardia: sul solo termine diretto è b2, su tutto K è b3.

---

## Riferimenti

- **URL** https://github.com/UMEP-dev/solweig/tree/41840b74cd7c003f88dbde0c30fff736cb51bd5d · [V]
  (estratti in `fonti/solweig-41840b7-k-alba.md`, sidecar accanto)
  **perché conta qui** è il codice che OMBRA vendora; contiene la riga che porta K sotto zero e le
  due guardie che non scattano
  **cosa se ne prende** la riga colpevole (`pipeline_radiation.rs:173` per K↓, `:63` per K↑), il
  `shadow = 1` forzato sotto 0° (`shadowing.rs:222`), la guardia che c'è solo sulle K laterali
  (`sky.rs:593`), il ramo misurato senza azzeramento (`weather.py:236-238` contro `:280`) e i due
  test che danno per scontato l'azzeramento
- **URL** https://github.com/UMEP-dev/umep-solweig/tree/ff5bc5c1dc2512740e02fc5ae81d23cd2bd5e91e · [V]
  (estratti in `fonti/umep-solweig-ff5bc5c-k-notte.md`, sidecar accanto)
  **perché conta qui** è la seconda implementazione Python di riferimento (`06-strato-python-monte.md`),
  ed è quella che conserva il ramo di notte
  **cosa se ne prende** che col sole al centro sotto l'orizzonte UMEP mette a zero ogni K
  (`Solweig_2026a_calc_forprocessing.py:581-600`), e che il taglio dello zenit a 89° non tocca un
  sole a −2,45°: è il termine di confronto della variante b3
- **URL** https://github.com/UMEP-dev/UMEP-processing/tree/a7798db1698c29fa5ba667e082e7ad564c20e8e8/functions/SOLWEIGpython · [V]
  (già catturato per la ricerca 04: `fonti/umep-processing-a7798db-stato-notturno.md:105-119`)
  **perché conta qui** è il SOLWEIG originale di cui monte dichiara la parità
  **cosa se ne prende** che anche l'originale azzera K nel ramo di notte: il K negativo nasce dove
  monte ha unito i due rami, ed esiste solo lì
- **URL** https://pypi.org/project/solweig/0.1.0b101/ · [M]
  (non catturata di nuovo: `fonti/pypi-solweig.md` è il JSON del 2026-11-11, già a `0.1.0b102`;
  la wheel `0.1.0b101` è la stessa delle misure di `04-stato-termico.md`)
  **perché conta qui** è il binario con cui ho fatto girare lo strato Python di monte sul record
  **cosa se ne prende** che `solweig` stesso, dato lo stesso record, dà K↓ −0,042769 e K↑ negativo
  in tutte le celle: OMBRA non introduce il difetto, lo eredita
- **URL** https://github.com/UMEP-dev/solweig/commit/245e8d5 · [M]
  (letto con `gh api repos/UMEP-dev/solweig/commits` e `git diff --stat`, non catturato)
  **perché conta qui** è `main` di monte il giorno della ricerca, due versioni dopo il pin
  **cosa se ne prende** che a `v0.1.0b106` il difetto è ancora lì e nessuna issue lo segnala:
  un aggiornamento del pin, oggi, non lo toglierebbe

## Cosa resta incerto

- **I due record con GHI = 1 e DHI = 0** (9 e 10/9, ore 6): K↓ negativo nelle celle aperte è
  dedotto dalla formula, non misurato. `[INF]`
- **La soglia 0,285 · DHI** per il diffuso più il riflesso nella cella meno favorita viene da una
  sola Ora di una sola geometria. In un canyon più chiuso il diffuso può essere più piccolo, e un
  record coperto dal diffuso a Bastia può andare sotto zero altrove. `[INF]`
- **`umep-solweig` non eseguito.** Il ramo di notte è letto nel codice. `[LETTO, NON ESEGUITO]`
- **Il ramo di notte intero di UMEP** cambia anche L↑ e il ritardo termico, e la variante `k0` non
  lo riproduce: dice solo cosa fanno le K. `[V]` su `04-stato-termico.md` §1, effetto in kelvin
  non misurato. `[NON TROVATO]`
- **Isotropo in OMBRA.** Le Corse di Bastia usano il cielo anisotropo, il predefinito
  (`src/dominio.rs:240-242`). Con quello isotropo `solweig` dà lo stesso K↓ (§2). In OMBRA non
  l'ho misurato, e la formula di K↓ non cambia (`pipeline.rs:1788`). `[INF]`
- **Gli script di misura** non stanno nel repository. Chi rifà le misure li riscrive dalla
  descrizione del banco.

## Raccomandazione (non decisione)

Il difetto è di monte, e OMBRA lo eredita tale e quale: lo stesso record dà K↓ negativo anche dentro
`solweig` (−0,042769 contro −0,043408, §2). L'effetto su Tmrt e UTCI è sotto il millesimo di kelvin. Pesano di più un K negativo
pubblicato e una tolleranza scelta a occhio, che un file diverso può superare.

Le tre vie non si escludono. Quella che vedo:

1. segnalare a monte, con le cinque prove di §4c e il record del 15/7 ore 5 come caso minimo;
2. nel frattempo b2, cioè la diretta a zero col sole al centro a 0° o sotto, dichiarata nel
   Giornale come scostamento da monte. Rende K ≥ 0 in ogni cella-Ora misurata, sposta la Tmrt di
   meno di 0,001 K e lascia il diffuso del record. Riapre però la decisione del 2026-11-23
   (`src/scalari.rs:6-11`), che va ripresa in modo esplicito e non per comodità;
3. la tolleranza a quel punto si toglie e il limite inferiore torna 0. Il controllo può passare dai
   Punti al campo, dato che la causa è la stessa in ogni cella.

b1 la sconsiglio: rende K e Tmrt incoerenti fra loro. b3 segue UMEP più da vicino ma toglie anche
il diffuso, che c'è davvero nel record, e lascia comunque L↑ diverso da UMEP: è una scelta di
fedeltà a UMEP più che una correzione del difetto.

## Cosa ne prende OMBRA

- La riga colpevole e il motivo, da citare accanto a qualunque scelta: `rust/src/pipeline_radiation.rs:173`
  e `:63` al pin, con `shadow = 1` da `rust/src/shadowing.rs:222` e la diretta misurata non azzerata
  da `pysrc/solweig/models/weather.py:236-238`.
- I numeri per scegliere: 2500 celle-Ora negative per Corsa estiva, nessuna d'inverno; 13 record
  all'anno a campo intero negativo su questo file, minimo −0,0723; effetto di ogni via su Tmrt e
  UTCI sotto 0,001 K per b2, fino a 0,024 K per b3.
- Per #71: il commento di `src/corsa.rs:53-56` descrive il passo in modo impreciso. Fra 0° e 3° il
  passo traccia le ombre con una portata limitata, non le salta.
