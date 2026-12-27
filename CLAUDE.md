# CLAUDE.md

OMBRA calcola il comfort termico all'aperto in uno spazio urbano, in modo
riproducibile e citabile. Alternativa libera a ENVI-met.

## Dove stanno le decisioni

**Le decisioni di progetto non sono nel codice.** Vivono nelle mappe wayfinder
di `maeurong/OMBRA`, con i ticket come sub-issue: la **#1** per il prodotto e il
nucleo (chiusa), la **#29** per la catena radiativa fino a Tmrt e UTCI (aperta).
Prima di rispondere a una domanda di progetto, leggi la mappa pertinente:
`gh issue view 1`, `gh issue view 29`. La risposta a un ticket chiuso sta nel suo
commento di risoluzione, non nella mappa, che ne tiene solo il sunto.

Le decisioni costose da invertire stanno anche negli ADR. Dove un ADR contraddice
la #1 o un suo ticket, vale l'ADR: lo
[0002](docs/adr/0002-vendoring-del-motore.md) sul Motore, lo
[0003](docs/adr/0003-catena-radiativa-e-cucitura-a-monte.md) sulla cache dello
*sky view factor*, lo [0004](docs/adr/0004-psi-per-cella.md) sulla trasmissività
delle chiome, lo [0008](docs/adr/0008-app-locale.md) sull'interfaccia.

Quattro documenti, quattro mestieri distinti. Non scriverne uno al posto di un
altro:

| File | Dice | Chi lo scrive |
|---|---|---|
| [`PRODUCT.md`](PRODUCT.md) | a chi serve, cosa deve fare, cosa è fuori | la skill `impeccable`, verbo `init` |
| [`DESIGN.md`](DESIGN.md) | che faccia ha, e perché | la skill `hallmark`, blocco del sistema |
| [`GLOSSARY.md`](GLOSSARY.md) | come si chiamano le cose | la skill `domain-modeling` |
| [`docs/adr/`](docs/adr/) | le decisioni costose da invertire | `domain-modeling`, con parsimonia |

Cosa si costruisce, e in che forma, sta in [`docs/spec.md`](docs/spec.md).

## Il vocabolario è vincolante

Un **Progetto** contiene una **Griglia**, i **Punti di osservazione**, gli
**Scenari** e i **Periodi**; appena costruito da un `.INX` non ha ancora né Punti
né Periodi. Una **Corsa** è uno Scenario calcolato per un Periodo, e porta un
**Giornale**. Dentro uno Scenario stanno il terreno, gli **Edifici**, gli
**Alberi** e le **Superfici**. Lo Scenario ha una **Provenienza**, ed Edifici e
Alberi possono averne una propria. La **Derivazione** trasforma gli oggetti nei
raster che il **Motore** consuma.

Definizioni e termini da evitare in [`GLOSSARY.md`](GLOSSARY.md). Usa quelle parole
nel codice, nei commenti e nell'interfaccia: un sinonimo introdotto per comodità
costa più di quanto risparmia.

**La regola che genera il resto** ([ADR 0001](docs/adr/0001-oggetti-e-raster.md)):
si disegna in oggetti, si calcola in raster. Gli oggetti sono la verità, i raster
sono derivati rigenerabili. Il Motore parla raster, quindi l'istinto sarà di
tenere quelli come verità: è l'errore che l'ADR esiste per prevenire. Fa eccezione
il terreno, che è un campo campionato: lo Scenario lo porta come un valore per
cella.

## Ambiente

Se `cargo` non è nel PATH (con rustup sta in `~/.cargo/bin`, con Homebrew c'è già):

```bash
export PATH=$HOME/.cargo/bin:$PATH
cargo test
```

Serve un linker C (su Debian e Ubuntu `gcc` e `libc6-dev`, su macOS gli strumenti
a riga di comando di Xcode): le macro procedurali di `serde` si compilano sempre
per l'host, quindi senza linker non compila nemmeno un test. Su una macchina
Debian o Ubuntu che non ce l'ha, `sudo apt-get install -y gcc libc6-dev`, da un
terminale vero — un prompt di password non compare dentro un agente.

**Il codice vendorato non si formatta e non si corregge.** `vendor/solweig/` è
codice di altri: `cargo fmt --all` ci entra dentro seguendo la dipendenza di
percorso, quindi si usa `cargo fmt -p ombra`. Riformattarlo o correggerne gli
avvisi renderebbe irriconciliabile il prossimo aggiornamento, e le uniche modifiche
ammesse sono quelle dichiarate in `vendor/solweig/PROVENIENZA.toml`.

**E non si modifica a mano.** L'intera cartella `vendor/solweig/src` è prodotto di
`estrai.py`, `lib.rs` compreso, e il lavoro `Vendor check` riesegue lo script sul
commit pinnato e confronta byte per byte. Una correzione fatta a mano fallisce lì.
Si cambia lo script, mai il file.

## Vincoli che non si negoziano

**Velocità.** Il caso di riferimento completo — 50 × 50 celle a 1 m, 48 ore, due
Scenari per due Periodi — sotto i **60 secondi su sola CPU**. Tetto di progetto
200 × 200 m a 2 m per 24 ore in 10 minuti. Un'opzione che non ci rientra è fuori,
qualunque altro merito abbia.

**Binario singolo, nessuna dipendenza nativa.** L'utente scarica un file e lo
apre. Niente GDAL, niente PROJ, niente NetCDF, niente toolchain da installare.
Prima di aggiungere una dipendenza, controlla su crates.io se tira dietro una
libreria C.

**L'interfaccia sarà un'applicazione locale.** Si scarica, si apre con un doppio
clic e funziona senza rete, su Windows e macOS. Sostituisce la pagina nel browser
([ADR 0008](docs/adr/0008-app-locale.md)).

**Il colore è un'unità di misura.** L'interfaccia è carta, inchiostro, filetti e
un solo inchiostro segnale. Non aggiungere colore alla grafica: ogni pixel
colorato deve essere un dato. Regole in [`DESIGN.md`](DESIGN.md), valori in
[`assets/tokens.css`](assets/tokens.css).

**Niente informazione affidata al solo colore.** Obiettivo dichiarato WCAG 2.2
AA, e una mappa termica è un'immagine di dati: ogni campo calcolato deve avere
una vista tabellare alternativa.

**Le stringhe non si annidano nel codice.** Interfaccia in italiano e inglese dal
primo giorno. Ogni messaggio dell'interfaccia sta in
[`src/lingua.rs`](src/lingua.rs), in un unico struct con due istanze costanti: un
messaggio aggiunto a una lingua e dimenticato nell'altra non compila. Fa eccezione
il Giornale, che è sempre in italiano: i suoi testi, tranne il motivo di una Corsa
fallita, stanno nel codice che lo scrive.

Tmrt, UTCI e *sky view factor* restano uguali in entrambe le lingue: si dice *sky
view factor*, non "fattore di vista del cielo". I nomi del dominio, come Progetto
e Corsa, restano in italiano anche nei messaggi inglesi. Si traducono soltanto i
Punti di osservazione (*observation points*) e i nomi delle dieci Categorie di
stress (*extreme heat stress*). I nomi dei comandi non si traducono affatto,
perché uno script scritto su una macchina deve girare su un'altra.

## Il caso di riferimento

Casa Evolutiva, Bastia Umbra. Modello estratto e valori pubblicati in
[`casi/bastia/`](casi/bastia/), formato di partenza documentato in
[`docs/formato-inx.md`](docs/formato-inx.md).

**Trappola da conoscere prima di toccare una matrice:** le righe corrono da
**nord**. La prima riga è `j = grids-J`, l'ultima è `j = 1`. Sbagliare il verso
produce un modello specchiato che sembra ancora plausibile, e che nessuna
ispezione visiva smaschera.

**`materiale università/` è in `.gitignore` e ci resta.** Contiene rilievi,
tavole e la relazione originale di un corso: non è nostro da ridistribuire. I
numeri che ne derivano sì, i documenti no. Non copiarne il contenuto nel
repository in nessuna forma.

## Convenzioni

Codice, commenti e messaggi di commit in **inglese**, tranne i nomi del dominio,
che sono le parole di [`GLOSSARY.md`](GLOSSARY.md) e restano in italiano.
Documentazione, file di dati, testi di issue e discussione in **italiano**: la
mappa wayfinder e i suoi ticket sono discussione, e così sono sempre stati scritti.

Test prima dell'implementazione. Un test che fallisce se la logica si rompe,
niente framework e niente fixture elaborate. Enumera i casi degeneri prima di
scrivere: sono il grosso del lavoro di correzione successivo.

**Un commento non promette codice che non esiste.** È già successo tre volte in
questo progetto: un commento che difendeva un vincolo TOML inesistente, uno che
prometteva una cache mai implementata, uno che descriveva al presente una
Derivazione non ancora scritta. Se una nota parla di qualcosa che verrà, va al
futuro e dice che verrà; se parla di qualcosa che c'è, deve essere vero adesso.
Un commento falso è peggio di nessun commento, perché chi legge gli crede.

**Mai `git add -A` mentre un subagente sta scrivendo nell'albero.** Sempre percorsi
espliciti: `git add -- src/questo.rs tests/quello.rs`. È già successo due volte che
un commit intitolato a una cosa si portasse dentro il lavoro di un agente in corso —
la seconda volta 49.743 righe sotto un messaggio che parlava di un file di licenza.
Un commit che dichiara meno di quello che contiene è il difetto che questo progetto
contesta agli altri, su un altro piano. La promessa di stare attenti non è bastata:
la regola è meccanica.

**Nessun identificativo inventato.** I codici delle specie, i nomi dei file, gli
identificativi di qualunque cosa provengono da una fonte reale e citabile — la
tabella in `src/specie.rs`, `casi/bastia/valori-di-riferimento.toml`, il file
`.INX`. Un codice che *sembra* un plant-id di ENVI-met ma non lo è finisce in un
Progetto che qualcuno pubblicherà, ed è esattamente il difetto che il progetto
contesta agli altri.

## Agent skills

### Issue tracker

GitHub Issues di `maeurong/OMBRA`, con `gh`. Prima di leggere o scrivere una
issue, e per scegliere il prossimo ticket di una mappa wayfinder:
[`docs/agents/issue-tracker.md`](docs/agents/issue-tracker.md).

### Triage labels

Le cinque etichette predefinite delle skill, con gli stessi nomi. Prima di
etichettare una issue: [`docs/agents/triage-labels.md`](docs/agents/triage-labels.md).

### Domain docs

Single-context. Prima di esplorare un'area del codice leggi le sue voci in
[`GLOSSARY.md`](GLOSSARY.md) e gli ADR che la toccano in [`docs/adr/`](docs/adr/).
Se manca una voce, o se una proposta contraddice un ADR:
[`docs/agents/domain.md`](docs/agents/domain.md). Le issue e le PR precedenti alla
rinomina chiamano il glossario `CONTEXT.md`.
