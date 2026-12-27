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
simulazione interrotta, non ha un'API, e dal febbraio 2025 richiede un account con
autenticazione centralizzata per essere aperto — dopo che il suo sviluppatore è
stato acquisito da un'azienda terza nel settembre 2024. I prezzi non sono
pubblici.

Ma il motivo per cui il progetto esiste è un altro, ed è più scomodo.

La relazione di laboratorio da cui nasce OMBRA concludeva che un intervento di
mitigazione funzionava, sulla base di una differenza di temperatura dell'aria di
**0,21 °C** fra i due scenari. L'errore validato di ENVI-met su quella stessa
grandezza è di **1,34 °C** di errore medio assoluto: la conclusione stava per
intero dentro la barra d'errore del modello che l'aveva prodotta.

Nella stessa corte, la differenza di **temperatura media radiante** fra sole e
ombra vale fra 20 e 35 °C, contro un errore del modello di 2,4-7,3 °C. Da tre a
dieci volte il rumore, e per giunta è la grandezza che descrive cosa sente
davvero una persona ferma lì.

OMBRA misura quella. E dichiara, oggetto per oggetto, quanto di ciò che mostra
è stato rilevato e quanto stimato.

## Dove guardare

- **[`docs/spec.md`](docs/spec.md)** — cosa si costruisce e in che forma.
- **[`PRODUCT.md`](PRODUCT.md)** — a chi serve, cosa deve fare, cosa è fuori.
- **[`CONTEXT.md`](CONTEXT.md)** — come si chiamano le cose. Progetto, Griglia,
  Scenario, Periodo, Corsa, Giornale.
- **[`DESIGN.md`](DESIGN.md)** — che faccia ha, e perché il colore è un'unità di
  misura invece che una decorazione.
- **[`research/`](research/)** — i sei rapporti che hanno istruito le decisioni:
  come funziona ENVI-met, cosa offre il panorama libero, quanto costa davvero il
  calcolo, quale indice di comfort ha senso.
- **[Mappa del progetto](https://github.com/maeurong/OMBRA/issues/1)** — ogni
  decisione presa, con la sua motivazione, sotto forma di issue chiuse.

## Stato

**In costruzione, ma il nucleo calcola.** Il progetto è stato progettato per
intero prima di essere scritto, e il piano del nucleo di calcolo è chiuso.

Esiste: il lettore dei file `.INX` di ENVI-met, con la
[documentazione del formato](docs/formato-inx.md) che non era mai stata pubblica;
il [caso di riferimento](casi/bastia/) estratto e versionato; il Progetto su
disco con il suo modello a oggetti; la Derivazione da oggetti a raster; il
[motore radiativo vendorato](vendor/solweig/) e collegato; l'ombra degli
Edifici e quella degli Alberi, con le chiome che attenuano invece di spegnere;
lo **sky view factor**, con e senza le chiome; il lettore dei file meteo EPW;
le quattro componenti di radiazione, la **temperatura media radiante** e la
**UTCI** in ogni cella e in ogni Ora; il Giornale della Corsa; e la riga di
comando, in italiano e in inglese. Come la catena radiativa è cucita al motore
di monte sta nell'[ADR 0003](docs/adr/0003-catena-radiativa-e-cucitura-a-monte.md).

**Il caso di riferimento completo gira in circa due secondi e mezzo**, contro un
budget di sessanta: due Scenari per due Periodi, 50 × 50 celle a un metro, 48
Ore, su sola CPU. Misure del 20 dicembre 2026, in release su un Mac, come tempo
totale del Rapporto: 2,53 s con i file meteo sintetici; il tetto di progetto,
200 × 200 m a 2 m per 24 Ore, 1,19 s contro un budget di dieci minuti. Con il
file EPW di Perugia il binario impiega in tutto 2,63 s, nel giro di Mario dello
stesso giorno.

Non esistono ancora l'applicazione con l'interfaccia grafica e la validazione
contro le misure di campo. L'ordine in cui arrivano è nella [spec](docs/spec.md).

Il caso di riferimento è la Casa Evolutiva di Renzo Piano a Bastia Umbra: 50 × 50
celle a un metro, 616 alberi di cinque specie, due scenari, due stagioni. Il
materiale del corso da cui deriva resta fuori dal repository perché non è
ridistribuibile; i numeri che ne discendono sono qui.

## Uso

```bash
ombra costruisci modello.INX progetto/   # un Progetto da un file .INX
ombra esegui progetto/                   # tutte le Corse
ombra interroga progetto/corse/…/giornale.toml
```

`--lingua it` o `--lingua en`; senza, la decide l'ambiente. Il codice di uscita
distingue un comando scritto male (2) da un comando giusto che non è riuscito (1).

Il percorso `meteo` di un Periodo, se relativo, parte dalla cartella da cui si
lancia `ombra`, non da quella del Progetto.

I due Periodi del caso di riferimento leggono il file EPW di Perugia in
`materiale università/`, che non è nel repository. Da un clone il caso gira con i
due file meteo sintetici di 48 ore, `casi/bastia/meteo-48-ore-estate.epw` e
`casi/bastia/meteo-48-ore-inverno.epw`: si copia il Progetto e nella copia si
cambia il percorso `meteo` dei due Periodi. Dalla radice del repository:

```bash
cp -R casi/bastia/progetto /tmp/bastia
sed -i.bak 's|^meteo = .*|meteo = "casi/bastia/meteo-48-ore-estate.epw"|' /tmp/bastia/periodi/estate.toml
sed -i.bak 's|^meteo = .*|meteo = "casi/bastia/meteo-48-ore-inverno.epw"|' /tmp/bastia/periodi/inverno.toml
ombra esegui /tmp/bastia
```

Senza `ombra` nel PATH, al suo posto va `cargo run --release --bin ombra --`.

## Verifica

```bash
export PATH=$HOME/.cargo/bin:$PATH
cargo test
```

Su una macchina senza linker C, come quella su cui il progetto è nato:

```bash
CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld \
  cargo test --target x86_64-unknown-linux-musl
```

## Licenza

GPL-3. Non è solo una scelta etica: è la promessa credibile che a OMBRA non
accadrà mai ciò che è appena accaduto a ENVI-met.

Il nucleo radiativo è riusato da [`UMEP-dev/solweig`](https://github.com/UMEP-dev/solweig),
anch'esso GPL-3, e riscriverlo sarebbe stato uno spreco: la fisica è già scritta,
validata contro misure di campo e citata in letteratura. Quello che mancava, e
che OMBRA costruisce, è tutto il resto.
