# Spec — OMBRA

Questo documento dice **cosa si costruisce e in che forma**. Non ripete il
perché: quello sta altrove e va letto prima.

| Per | Leggi |
|---|---|
| a chi serve, cosa deve fare, cosa è fuori | [`PRODUCT.md`](../PRODUCT.md) |
| come si chiamano le cose | [`GLOSSARY.md`](../GLOSSARY.md) |
| che faccia ha, e la regola della stampa | [`DESIGN.md`](../DESIGN.md) |
| oggetti contro raster, e perché | [`adr/0001-oggetti-e-raster.md`](adr/0001-oggetti-e-raster.md) |
| ogni decisione, con la sua motivazione | mappe wayfinder, issue **#1** (prodotto e nucleo) e **#29** (catena radiativa); le decisioni costose da invertire in [`adr/`](adr/) |

Le decisioni qui sotto sono già state prese e istruite. Questo file le mette in
una forma che si può implementare, e descrive anche ciò che è ancora da
costruire: che cosa esiste oggi lo dice il [`README.md`](../README.md), alla voce
*Stato*.

---

## 1. Cosa si costruisce

Un **binario Rust singolo** che, dato un modello urbano e un file meteo, calcola
ombreggiamento, radiazione, temperatura media radiante e indici di comfort su una
griglia, e ne produce mappe, serie temporali e un Giornale.

Due superfici sullo stesso nucleo: una **riga di comando** headless e una
**applicazione locale**, da scaricare e aprire con un doppio clic
([ADR 0008](adr/0008-app-locale.md)). La riga di comando è la base, non un ripiego: gli
studi parametrici e l'integrazione continua passano da lì.

Il nucleo radiativo **non si riscrive**: si riusa quello in Rust di
[`UMEP-dev/solweig`](https://github.com/UMEP-dev/solweig), GPL-3, come copia
vendorata in `vendor/solweig/`, pinnata a un commit
([ADR 0002](adr/0002-vendoring-del-motore.md)).

## 2. Ambito

**Dentro.** Radiazione a onda corta e lunga, ombreggiamento, sky view factor,
temperatura media radiante, UTCI come indice primario e PET come secondario.
Import da OpenStreetMap più modelli di elevazione, da shapefile e GeoPackage, e
lettura sola dei file `.INX` di ENVI-met. Mappe raster georeferenziate, serie
temporali nei Punti di osservazione, figure, Giornale.

**Fuori, deciso.** Inquinanti e particolato; modello indoor ed energetico degli
edifici; simulazione a grandi vortici e fluidodinamica risolta; import IFC e BIM;
scrittura di `.INX`; plugin QGIS; qualunque componente solo per Windows.

**Temperatura dell'aria, umidità e vento sono ingressi**, letti dal file meteo e
uniformi sulla Griglia. Le uscite che ne dipendono lo devono dichiarare.

## 3. I pezzi e i loro confini

Sei responsabilità distinte. Non sei moduli con interfacce astratte: sei cose che
sanno fare una cosa, di cui almeno tre stanno bene in un file solo finché non
crescono.

```
ingresso            dominio              calcolo              uscita
─────────           ────────             ────────             ────────
lettore EPW   ───────────────────────────────────────────────┐
lettore .INX  ─┐                                             ▼
import OSM    ─┼─→  Progetto  ─────→  Derivazione  ────→  Motore  ─→  campi
import GIS    ─┘   (oggetti)                                            │
                        │                                               ▼
                        └──────────────→  Giornale  ←───────────────  verifiche
                                              │
                                              ▼
                                   app · CLI · foglio di stampa
```

**Lettori di ingresso** — quelli della geometria producono oggetti, mai raster;
fa eccezione il terreno, che resta un valore per cella. Il lettore `.INX` esiste
già ([`src/inx.rs`](../src/inx.rs) legge il file,
[`src/da_inx.rs`](../src/da_inx.rs) lo converte in oggetti; formato in
[`formato-inx.md`](formato-inx.md)), e così quello del file meteo EPW
([`src/meteo.rs`](../src/meteo.rs)).

**Il Progetto** — cartella su disco, manifesto di testo, oggetti. È la verità.

**La Derivazione** — trasforma oggetti in raster co-registrati. Ha parametri e
scelte di modellazione, e per questo finisce nel Giornale.

**Il Motore** — il nucleo riusato. Consuma raster e meteo, produce campi.

**Le verifiche** — leggono i campi, i raster della Derivazione, gli oggetti e il
file meteo, in parte richiamano il Motore per rifare un'ombra, e producono numeri
per il Giornale.

**Le superfici** — CLI, applicazione, foglio di stampa. Non contengono logica di
dominio: rendono ciò che le altre cinque producono.

## 4. Il Progetto su disco

Una cartella. La verità sono il manifesto e i file degli Scenari e dei Periodi
che nomina, insieme ai file meteo dei Periodi, che possono stare anche altrove;
tutto il resto è rigenerabile o è un risultato.

```
progetto/
├── progetto.toml           il manifesto: Griglia, nomi di Scenari e Periodi,
│                           Punti, scelte, verifiche
├── scenari/
│   ├── stato-di-fatto.toml terreno e oggetti: Edifici, Alberi, Superfici,
│   │                       Provenienza
│   └── interventi.toml
├── periodi/
│   └── luglio-2021.toml    riferimento all'EPW, intervallo, forcing
├── derivati/               da costruire: cache dei raster, cancellabile senza
│                           perdite
└── corse/
    └── <impronta>/         giornale.toml; da costruire: campi e figure
```

**La Griglia sta sul Progetto**, non sullo Scenario: due Scenari con griglie
diverse non sarebbero confrontabili, e confrontarli è l'unica cosa che l'utente
vuole fare.

**Ogni Scenario è autonomo.** Contiene la lista completa dei propri oggetti; il
suo file annota da quale altro è stato creato, e l'annotazione resta
un'annotazione. Nessuna ereditarietà viva: una modifica al padre che cambia in
silenzio i figli farebbe cambiare un risultato già pubblicato.

**Ogni oggetto porta la propria Provenienza**: da dove viene e quali attributi
sono rilevati anziché stimati. Oggi ne hanno una lo Scenario e, quando serve dire
qualcosa di diverso, un singolo Edificio o Albero; fra gli attributi riguarda la
sola altezza. Le Superfici prendono quella dello Scenario.

## 5. La Derivazione

Da oggetti a raster co-registrati sulla Griglia, tutti con stessa estensione e
stesso passo, che è ciò che il Motore pretende.

| Raster | Da |
|---|---|
| modello di superficie | terreno più Edifici |
| modello di terreno | terreno |
| chiome, uno Strato di chioma per trasmissività | Alberi, con l'altezza di ciascuno; la specie dice se perde le foglie |
| zona-tronco | frazione dichiarata dell'altezza di chioma |
| classi di superficie | Superfici, elenco chiuso di tipi |

Dagli Strati di chioma la Derivazione ricava anche le Chiome riunite
([ADR 0006](adr/0006-chiome-riunite.md)). Le due Trasmissività vengono da ciò che
il Motore restituisce: dalle ombre quella lungo il raggio, dal calcolo dello Sky
view factor quella verso il cielo ([ADR 0004](adr/0004-psi-per-cella.md)).

**Altezze mancanti: catena di ripiego dichiarata.** Differenza fra modello di
superficie e modello di terreno dove un DSM copre il sito; altrimenti numero di
piani per altezza di interpiano; altrimenti valore predefinito dichiarato. La
modifica manuale vince su ogni anello. **Ogni Edificio e ogni Albero ha l'anello
da cui viene la sua altezza**, proprio o ereditato dallo Scenario; anche il
rilievo conta come anello. Il Giornale riporta quante altezze vengono da ciascun
anello, Edifici e Alberi insieme.

**Nella stagione senza foglie le latifoglie restano nel calcolo come chiome
spoglie**, in uno Strato di chioma a parte che lascia passare metà della radiazione
diretta. A monte il Motore accetta una sola trasmissività fogliare per tutta la
Griglia; nella copia di OMBRA entra per cella
([ADR 0004](adr/0004-psi-per-cella.md)). La specie vive sull'oggetto Albero e la
Derivazione lavora per pixel: è la ragione concreta per cui la regola dell'ADR 0001
esiste, e il Giornale registra quante chiome sono state spogliate.

**Lo sky view factor dipende dalla geometria e, con le chiome, dalla loro
trasmissività nella stagione del Periodo**, non dall'ora: si calcola una volta
per Corsa e vale per tutte le sue ore. Questa spec prevedeva di metterlo in cache
per Scenario, e diceva che era la differenza fra rispettare il budget dei 60
secondi e sforarlo. **Misurato, non lo è**: 32-63 ms per Corsa sul caso di
riferimento alla 0.2.0, e da 33 a 42 ms in più nelle Corse invernali dalla 0.3.0,
contro i 29-36 s che avevano motivato la cache e che venivano dal percorso Python
con il pool rayon predefinito. La cache non è stata costruita, e non si
costruisce finché una Griglia più grande non la chiede — vedi
[ADR 0003](adr/0003-catena-radiativa-e-cucitura-a-monte.md).

## 6. Il Motore

Copia **vendorata e pinnata a un commit**, estratta da uno script e dichiarata in
[`PROVENIENZA.toml`](../vendor/solweig/PROVENIENZA.toml). A monte hanno accolto la
richiesta di `rlib` e di un'API Rust nativa, ma il loro crate si lega ancora a
Python e una dipendenza romperebbe il binario singolo: vedi
[ADR 0002](adr/0002-vendoring-del-motore.md) e
[ADR 0003](adr/0003-catena-radiativa-e-cucitura-a-monte.md).

Si prende la catena completa fino a temperatura media radiante e UTCI; il PET non
è nella copia. Tagliare più in basso farebbe riscrivere i pezzi dove il rischio è
alto e il guadagno nullo, e farebbe perdere i test di parità contro
l'implementazione di riferimento, che sono la ragione principale per cui quel
codice merita fiducia. Ciò che a monte prepara uno strato Python, come la
posizione del sole, le proprietà del suolo e l'altezza dei Muri, OMBRA lo ha
portato in Rust, in `src/`.

**OMBRA calcola su sola CPU.** Il percorso GPU di monte nella copia non si
compila: sarebbe un'accelerazione, mai un requisito. L'utente di riferimento è su
un portatile.

## 7. Il Giornale

Un file TOML nella cartella della Corsa. La vista nell'applicazione e l'appendice
stampata sono **rese** di quel file, mai artefatti paralleli.

**Registra** gli ingressi con le loro somme di controllo, compreso il file meteo,
marcato come ingresso e non come risultato; la versione del binario e quella
pinnata del Motore; la Griglia; Scenario e Periodo; le scelte della Derivazione;
luogo, fuso e rotazione usati per la posizione del sole; in quante Ore, con il
sole a 0° o sotto, la radiazione diretta del file è stata portata a zero; il
Modello di cielo e la Postura; le proprietà del suolo e dei Muri; lo Stato termico
iniziale; le soglie delle Categorie di stress e quante celle-Ora hanno la UTCI
estrapolata; le Ore, e le serie ai Punti di osservazione.

**Riporta le verifiche per Corsa**, che costano poco:

- direzione dell'ombra di ogni Edificio nella Corsa, contro quella che il Motore
  proietta per lo stesso Edificio preso da solo;
- ombra in ogni cella nelle Ore di notte, cioè quando al centro dell'Ora il sole è
  a 0° o sotto;
- lunghezza dell'ombra dell'Edificio da solo, contro quella attesa dalla sua
  altezza e dall'altezza del sole;
- **Verifica del Motore**: direzione dell'ombra dell'Edificio da solo, contro
  quella che la geometria prevede, con la soglia scelta nel Progetto;
- ombra che il Motore usa per la radiazione, contro quella da cui vengono le ore
  di sole;
- onda corta nulla in ogni cella nelle Ore di notte piena, cioè quando il sole è a
  0° o sotto sia all'inizio sia alla fine dell'Ora;
- K↓ delle celle al sole, fra due limiti ricavati dal file meteo e dallo Sky view
  factor;
- conteggio della Provenienza per anello della catena;
- inviluppo di ogni campo — minimo, massimo, media; di L↓ e L↑ solo ai Punti di
  osservazione — con una bandiera se esce da un intervallo fisicamente plausibile;
  la UTCI non ha un intervallo, e la sua estrapolazione si conta a parte;
- frazione di celle senza dato.

**Cita le verifiche per rilascio**, che costano tanto: parità contro
l'implementazione di riferimento e confronto con le misure di Göteborg non si
rieseguono a ogni Corsa. Il Giornale dice *questo binario è la versione X, la cui
validazione riporta Y*. È la ragione tecnica per cui il Motore è pinnato: se la
versione cambiasse sotto i piedi, la citazione non varrebbe niente.

**Si apre all'inizio e si scrive man mano**, così una Corsa fallita lascia un
Giornale che dice fin dove è arrivata. **Nessun checkpoint del calcolo**: a 60
secondi il rimedio è premere di nuovo. Se il budget saltasse, questa decisione va
riaperta insieme a quello.

**Contratto di riproducibilità a due livelli.** Gli esiti **discreti** — quali
celle sono in ombra, i conteggi, l'ordine di qualunque cosa — sono identici su
qualunque macchina, e un esito discreto che dipende dalla piattaforma è un
difetto da correggere. Le grandezze **continue** rientrano entro una tolleranza
dichiarata. La promessa dell'identità bit a bit sarebbe falsa: il Motore usa seno,
coseno e tangente della libreria matematica del sistema, e da una piattaforma
all'altra gli ultimi bit possono cambiare.

**Ogni Corsa ha due nomi**: un'impronta calcolata dal contenuto — somme di
controllo, versioni, parametri — per cui due Corse con la stessa impronta *sono*
la stessa Corsa; e un'etichetta scelta dall'utente, perché nessuno chiama una
corsa `a3f9c1`. Oggi l'etichetta la compone il programma, con i nomi dello
Scenario e del Periodo. Il Giornale porta una riga di citazione già scritta.

## 8. Le superfici

**Riga di comando.** Costruire un Progetto da un `.INX` o da un'area; eseguire
una o più Corse; interrogare un Giornale. Headless, adatta a uno studio
parametrico e all'integrazione continua.

**Applicazione locale**, che funziona senza rete. Una vista sola: le mappe degli
Scenari affiancate come celle dello stesso oggetto rigato, i Punti di
osservazione sovrapposti alle mappe, le serie temporali come figure, il Giornale
come indice. Comandi per Periodo, grandezza e ora.

**Foglio di stampa.** Non una seconda interfaccia: è la stessa vista, stampata.
Regole in [`DESIGN.md`](../DESIGN.md) sotto *La stampa*, scritte per una pagina
HTML: si rivedranno se la finestra non lo sarà.

**Lingua**: italiano e inglese dal primo giorno, nessuna stringa dell'interfaccia
annidata nel codice. Il Giornale si scrive in italiano, qualunque lingua si
chieda. *Sky view factor*, *Tmrt* e *UTCI* restano uguali in entrambe; le parole
di [`GLOSSARY.md`](../GLOSSARY.md), come Progetto, Corsa e Giornale, restano italiane
in entrambe. Si traducono soltanto i Punti di osservazione, che in inglese sono
*observation points*, e i nomi delle dieci Categorie di stress.

**Accessibilità**: obiettivo WCAG 2.2 AA. Una mappa termica è un'immagine di
dati, quindi ogni campo calcolato deve avere una vista tabellare alternativa dei
propri valori, e nessuna informazione può stare sul solo colore.

## 9. Criteri di accettazione

Numeri, non intenzioni. Un'opzione che non li rispetta è fuori.

| Criterio | Soglia |
|---|---|
| Caso di riferimento completo, sola CPU | **< 60 s** |
| Tetto di progetto: 200 × 200 m a 2 m, 24 h | < 10 min |
| Verifiche dell'ombra di ogni Edificio | direzione dell'ombra nella Corsa entro 45° da quella dell'ombra che l'Edificio fa da solo; lunghezza dell'ombra dell'Edificio da solo fra 0,65 e 1,15 volte quella attesa; Verifica del Motore entro la soglia scelta nel Progetto, 5° se nessuno la cambia |
| Parità contro l'implementazione di riferimento | il passo del Motore identico bit per bit a quello di monte, a trasmissività costanti; le parti portate dal Python di monte entro le tolleranze scritte nei test, salvo gli scostamenti voluti, che i test fissano. Tutto fissato su versione **e** percorso di calcolo |
| Confronto con le misure di Göteborg | non peggiore dei numeri pubblicati dal Motore, riportato e non gated |
| Installazione | scaricare un file, doppio clic; funziona senza rete, su Windows e macOS |

Il caso di riferimento completo sono due Scenari per due Periodi, cioè quattro
Corse, su 50 × 50 celle a 1 m per 48 ore. Materiale in
[`casi/bastia/`](../casi/bastia/).

## 10. Ordine di costruzione

Ogni passo produce qualcosa di verificabile, e nessuno richiede il successivo.

1. **Progetto su disco** — manifesto, Scenari, Periodi; scrittura e rilettura.
   Il lettore `.INX` diventa un costruttore di Progetto.
2. **Derivazione** — oggetti in raster; nella stagione senza foglie le latifoglie
   vanno in uno Strato di chioma a parte. Verificabile senza Motore: i raster si
   ispezionano.
3. **Motore collegato** — con il sorgente vendorato
   ([ADR 0002](adr/0002-vendoring-del-motore.md)). Prima Corsa che produce campi
   sul caso di riferimento. **Qui si è controllato il budget dei 60 secondi**: il
   caso completo gira in pochi secondi, e l'architettura resta.
4. **Giornale** — verifiche per Corsa, impronta, contratto di riproducibilità.
5. **Riga di comando** — costruire, eseguire, interrogare.
6. **Catena radiativa** — temperatura media radiante e UTCI in ogni cella e in
   ogni Ora ([spec](superpowers/specs/2026-10-29-catena-radiativa.md)).
7. **Applicazione e foglio di stampa** — mappe, figure, Giornale, stampa.
8. **Validazione** — la parità gira già in integrazione continua; resta il
   confronto di Göteborg, recuperato dal repository del Motore a un tag pinnato,
   **mai copiato** nel nostro.
9. **Import da OpenStreetMap**, con la catena delle altezze, e subito dopo da
   shapefile e GeoPackage. È l'ultimo passo, perché è quello che dipende di più da
   fatti esterni e meno dagli altri passi.

Il passo 3 è il vero cancello. Tutto ciò che lo precede è verificabile da solo;
tutto ciò che lo segue presuppone che il budget regga.

## 11. Questioni aperte

Registrate, non risolte. Nessuna blocca l'inizio.

- **Come è costruita la finestra dell'applicazione** — HTML e CSS in una finestra
  propria, o un toolkit grafico ([ADR 0008](adr/0008-app-locale.md)).
- **Il valore predefinito dell'altezza** quando ogni anello della catena fallisce,
  e con quale avviso.
- **Il protocollo di confronto** con i risultati pubblicati del caso di
  riferimento, dato che OMBRA produce comfort radiativo e la relazione riporta
  temperatura dell'aria, umidità e vento.
- **Il sistema di coordinate della Griglia**: il passo è in metri e l'origine in
  gradi (EPSG:4326). Va deciso prima della prima mappa georeferenziata.
- **Packaging e distribuzione**: formato del pacchetto, firma, rilasci,
  versionamento. Le piattaforme sono Windows e macOS.
- **Che cosa dichiara il Giornale vicino al bordo della Griglia**, dove la Tmrt può
  essere sbagliata e oggi niente lo segnala
  ([issue #88](https://github.com/maeurong/OMBRA/issues/88)).
- **Quando arriva il PET**: sta nell'ambito come indice secondario, ma la catena
  radiativa si ferma alla UTCI e l'ordine di costruzione non gli dà un passo.
- **La tolleranza numerica** del contratto di riproducibilità, che va misurata e
  non decisa a tavolino. Ogni Giornale dichiara già 1e-6 relativo, ma quel valore
  non è ancora stato misurato fra macchine diverse.
