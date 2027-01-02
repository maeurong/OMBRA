# OMBRA

Calcola il comfort termico all'aperto in uno spazio urbano — dove cade l'ombra,
quanta radiazione riceve una persona, quanto caldo sente — in modo riproducibile
e citabile.

Sarà un'applicazione da scaricare: un doppio clic e funziona, anche senza rete, su
Windows e macOS. Nessun account, nessuna licenza da chiedere. Oggi si usa da riga
di comando.

## Perché

Sostituisce [ENVI-met](https://envi-met.com) per il caso d'uso più comune in una
tesi o in un corso. ENVI-met è closed source e solo per Windows, non riprende una
simulazione interrotta, non ha un'API pubblica documentata, e dal febbraio 2025
richiede un account con autenticazione centralizzata per essere aperto — dopo che
il suo sviluppatore è stato acquisito da un'azienda terza nel settembre 2024. I
prezzi non sono pubblici.

Ma il motivo per cui il progetto esiste è un altro, ed è più scomodo.

La relazione di laboratorio da cui nasce OMBRA concludeva che un intervento di
mitigazione funzionava. Alle 15:00 d'estate la temperatura dell'aria più alta
nell'area studiata scendeva di **0,21 °C**, e la differenza più grande fra i due
scenari citata nel testo era di 1,29 °C. Su quella stessa grandezza l'errore medio
assoluto di ENVI-met è di **1,34 °C**, mediana di 52 studi: la conclusione stava
per intero dentro la barra d'errore del modello che l'aveva prodotta.

La differenza di **temperatura media radiante** fra sole e ombra vale invece fra
20 e 35 °C, un intervallo
[ricavato dalla letteratura](research/mrt-indici-comfort.md). SOLWEIG, da cui
viene il nucleo radiativo di OMBRA, su quella grandezza ha un errore (RMSE) di
2,4-7,3 °C, misurato in tre siti di Göteborg: anche nel confronto meno favorevole,
20 contro 7,3, la differenza è quasi tre volte l'errore. Per giunta, la
temperatura media radiante è la grandezza che descrive cosa sente davvero una
persona ferma all'aperto.

OMBRA calcola quella. E dichiara da dove vengono le altezze di Edifici e Alberi:
il Giornale, il registro che accompagna ogni calcolo, conta quante vengono da un
rilievo, da un modello di superficie, dal numero di piani o da un valore
predefinito.

## Dove guardare

- **[`docs/spec.md`](docs/spec.md)** — cosa si costruisce e in che forma.
- **[`PRODUCT.md`](PRODUCT.md)** — a chi serve, cosa deve fare, cosa è fuori.
- **[`GLOSSARY.md`](GLOSSARY.md)** — come si chiamano le cose. Progetto, Griglia,
  Scenario, Periodo, Corsa, Giornale.
- **[`DESIGN.md`](DESIGN.md)** — che faccia ha, e perché il colore è un'unità di
  misura invece che una decorazione.
- **[`research/`](research/)** — i rapporti che hanno istruito le prime
  decisioni: come funziona ENVI-met, cosa offre il panorama libero, quanto costa
  davvero il calcolo, quale indice di comfort ha senso. Le ricerche successive
  stanno in **[`docs/ricerca/`](docs/ricerca/index.md)**, con un indice.
- **Le mappe delle decisioni** — che cosa si è deciso e perché, sotto forma di
  issue chiuse. Le elencano la [#1](https://github.com/maeurong/OMBRA/issues/1)
  per il prodotto e il nucleo, e la
  [#29](https://github.com/maeurong/OMBRA/issues/29) per la catena radiativa, cioè
  il calcolo fino alla temperatura media radiante e all'indice di comfort UTCI. Le
  decisioni costose da invertire stanno anche in [`docs/adr/`](docs/adr/): dove un
  ADR contraddice la #1 o un suo ticket, vale l'ADR.

## Stato

**In costruzione, ma il nucleo calcola.** Il piano del nucleo di calcolo è
chiuso; la catena radiativa è venuta dopo, con un piano suo.

Esiste: il lettore dei file `.INX` di ENVI-met, con la
[documentazione del formato](docs/formato-inx.md) che non era mai stata pubblica;
il [caso di riferimento](casi/bastia/) estratto e versionato; il Progetto su
disco con il suo modello a oggetti; la Derivazione da oggetti a raster; il
[motore radiativo vendorato](vendor/solweig/) e collegato; l'ombra degli
Edifici e quella degli Alberi, con le chiome che attenuano invece di spegnere;
lo **sky view factor**, con e senza le chiome; il lettore dei file meteo EPW;
i quattro flussi radiativi, la **temperatura media radiante** e la
**UTCI** in ogni cella e in ogni Ora; il Giornale della Corsa; e la riga di
comando, in italiano e in inglese. Come la catena radiativa è cucita al motore
di monte sta nell'[ADR 0003](docs/adr/0003-catena-radiativa-e-cucitura-a-monte.md).

**Il caso di riferimento completo gira in meno di tre secondi**, contro un budget
di sessanta: due Scenari per due Periodi, 50 × 50 celle a un metro, 48 Ore, su
sola CPU. Misure del 27 dicembre 2026 alla 0.8.0, in release su un Mac: da 2,5 a
2,7 s, sia con i file meteo sintetici sia con il file EPW di Perugia. Il tetto di
progetto, 200 × 200 m a 2 m per 24 Ore, sta in 1,3 s contro un budget di dieci
minuti.

Non esistono ancora l'applicazione con l'interfaccia grafica, le mappe e le
figure da portare via, l'import da OpenStreetMap e dai file GIS, il calcolo delle
altezze mancanti da un modello di superficie o dal numero di piani, l'indice di
comfort PET e la validazione contro le misure di campo. Di una Corsa oggi resta su
disco il solo Giornale, con minimo, massimo e media dei campi calcolati e le serie
ai Punti di osservazione. L'ordine di costruzione è nella [spec](docs/spec.md),
dove il PET non ha ancora un passo.

Il caso di riferimento è la Casa Evolutiva di Renzo Piano a Bastia Umbra: 50 × 50
celle a un metro, 616 alberi di cinque specie nello stato di fatto, due scenari,
due stagioni. Il materiale del corso da cui deriva resta fuori dal repository
perché non è ridistribuibile; i numeri che ne discendono sono qui.

## Uso

Per ora `ombra` si compila dal sorgente: servono Rust, che si installa da
[rustup.rs](https://rustup.rs), e un linker C ([Verifica](#verifica)). Dalla
radice del repository, al posto di `ombra` si scrive
`cargo run --release --bin ombra --`.

```bash
ombra costruisci modello.INX progetto/   # un Progetto da un file .INX
ombra esegui progetto/                   # tutte le Corse
ombra interroga progetto/corse/…/giornale.toml
```

Un file `.INX` non porta il meteo: fra il primo comando e il secondo va aggiunto
almeno un Periodo, che nomina un file meteo EPW del luogo. Nel Progetto si crea la
cartella `periodi/`, vi si scrive un file TOML come
[quello estivo del caso di riferimento](casi/bastia/progetto/periodi/estate.toml)
e se ne aggiunge il nome, lì `estate`, all'elenco `periodi` del manifesto
`progetto.toml`. Il `nome` scritto dentro il file dev'essere lo stesso; vale anche
per gli Scenari, in `scenari/`.

Da un `.INX` OMBRA non legge nemmeno i Punti di osservazione, e senza Punti il
Giornale non ha serie. I Punti si scrivono nel manifesto, al posto della riga
`punti = []`, come nel [caso di riferimento](casi/bastia/progetto/progetto.toml).

Nei file del Progetto, OMBRA accetta solo i nomi che conosce: con `[verifica]` al
posto di `[verifiche]` il Progetto non si apre, e il messaggio dice il file, la riga
e il nome. Le annotazioni si scrivono come commenti, dopo un `#`. Il passo della
Griglia dev'essere di almeno 0,1 m.

`--lingua it` o `--lingua en`; senza, la decide l'ambiente. Il codice di uscita
distingue un comando scritto male (2) da un comando giusto che non è riuscito (1).

Il percorso `meteo` di un Periodo, se relativo, parte dalla cartella da cui si
lancia `ombra`, non da quella del Progetto. Su Windows non può essere un percorso
di rete, `//server/…` o `\\server\…`: un Progetto può venire da altri, e aprire un
file in rete può consegnare l'hash della propria password al computer che lo
ospita. Chi tiene i file meteo su un server ci arriva da un disco con una lettera,
`Z:/…`. Sempre su Windows, il percorso non può passare da un collegamento simbolico
o da una giunzione, che possono portare in rete.

I due Periodi del caso di riferimento leggono il file EPW di Perugia in
`materiale università/`, che non è nel repository. Da un clone il caso gira con i
due file meteo sintetici di 48 ore, `casi/bastia/meteo-48-ore-estate.epw` e
`casi/bastia/meteo-48-ore-inverno.epw`: si copia il Progetto e nella copia si
cambia il percorso `meteo` dei due Periodi. Dalla radice del repository, su macOS
o Linux:

```bash
cp -R casi/bastia/progetto /tmp/bastia
sed -i.bak 's|^meteo = .*|meteo = "casi/bastia/meteo-48-ore-estate.epw"|' /tmp/bastia/periodi/estate.toml
sed -i.bak 's|^meteo = .*|meteo = "casi/bastia/meteo-48-ore-inverno.epw"|' /tmp/bastia/periodi/inverno.toml
ombra esegui /tmp/bastia
```

## Verifica

```bash
export PATH=$HOME/.cargo/bin:$PATH
cargo test
```

Serve un linker C, perché le macro di `serde` si compilano per la macchina su cui
gira il compilatore. Su macOS lo portano gli strumenti a riga di comando di Xcode;
su Debian o Ubuntu:

```bash
sudo apt-get install -y gcc libc6-dev
```

Su Windows il linker è quello di Visual Studio: lo installa il carico di lavoro
«Sviluppo di applicazioni desktop con C++», anche nei soli Build Tools. Da
PowerShell basta `cargo test`. Otto test creano collegamenti simbolici:
Windows li permette da un terminale aperto come amministratore, o con la
modalità sviluppatore attiva. Altrimenti quegli otto falliscono.

La CI esegue i test su Ubuntu e Windows Server, entrambi x64, e su macOS arm64.

## Licenza

GPL-3 o successiva per il codice di OMBRA; solo GPL-3 per il nucleo radiativo, e
quindi per il programma intero. La scelta non è soltanto etica: è la promessa
credibile che a OMBRA non accadrà mai ciò che è appena accaduto a ENVI-met.

Il nucleo radiativo viene da [`UMEP-dev/solweig`](https://github.com/UMEP-dev/solweig),
e riscriverlo sarebbe stato uno spreco: la fisica è già scritta, validata contro
misure di campo e citata in letteratura. Quello che mancava, e che OMBRA
costruisce, è tutto il resto.
