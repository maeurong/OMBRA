# OMBRA

Simulazione del microclima urbano per il comfort termico all'aperto: dato un luogo e un file meteo, OMBRA calcola dove cade l'ombra, quanta radiazione riceve una persona e quanto caldo sente, e lo fa in modo che il risultato sia rifacibile e citabile.

## Language

### Il progetto e le sue parti

**Progetto**:
Una cartella che contiene ciò che serve a rispondere a una domanda progettuale su un luogo; solo i file meteo possono stare altrove. La verità sono i suoi file di testo, cioè il manifesto, gli Scenari e i Periodi, insieme ai file meteo che i Periodi nominano; tutto il resto è rigenerabile.
_Avoid_: caso studio, modello, workspace

**Griglia**:
Estensione, passo, origine, orientamento e sistema di coordinate condivisi da tutti i raster del Progetto. L'orientamento è la rotazione: a quanti gradi dal nord vero, contati in senso orario, punta l'asse `y`. Gli assi `x` e `y` sono quelli del disegno, e puntano a est e a nord solo con rotazione zero. Vive sul Progetto e non sullo Scenario, perché due Scenari con griglie diverse non sarebbero confrontabili.
_Avoid_: dominio, mesh, area di calcolo

**Punto di osservazione**:
Un punto del Progetto in cui si vogliono le serie temporali dei risultati, invece della sola mappa.
_Avoid_: POI, sonda, ricettore

**Scenario**:
Il luogo in un certo assetto: geometria, vegetazione e materiali di superficie, cioè tutto ciò che non cambia col tempo. Ogni Scenario è autonomo e contiene la lista completa dei propri oggetti; annota da quale altro Scenario è stato creato, ma l'annotazione non è un legame vivo.
_Avoid_: variante, alternativa, stato

**Periodo**:
Il file meteo più l'intervallo di date e i parametri di forcing. È un oggetto a sé perché è riusabile fra Scenari: nominarlo una volta sola è ciò che impedisce a più Corse di divergere per una svista.
_Avoid_: clima, meteo, condizioni

**Ora**:
Un intervallo di sessanta minuti di un Periodo, mai un istante.
_Avoid_: passo orario, timestep, istante

**Corsa**:
Uno Scenario calcolato per un Periodo. È l'unità che produce risultati e a cui è associato un Giornale.
_Avoid_: run, simulazione, esecuzione

**Giornale**:
Il registro di una Corsa: i parametri usati, la provenienza di ciò che è entrato, le metriche di verifica del risultato. È ciò che rende il risultato citabile.
_Avoid_: log, report, metadati

### Cosa c'è dentro uno Scenario

**Edificio**:
Un volume costruito, con impronta, altezza e Provenienza.
_Avoid_: building, volume, massa

**Albero**:
Un'istanza di vegetazione: posizione, specie, altezza di chioma, zona-tronco e Provenienza. La specie è un attributo dell'Albero anche dove il calcolo non la usa direttamente, perché guida la Derivazione.
_Avoid_: pianta, vegetazione, canopy

**Superficie**:
Una porzione di suolo con un tipo preso da un elenco chiuso, per esempio pavimentato, erba, acqua. L'elenco è chiuso perché di ogni tipo OMBRA deve conoscere le proprietà del suolo che il Motore legge, e un elenco chiuso permette di rifiutare un tipo ignoto prima del calcolo invece che dopo.
_Avoid_: materiale, land cover, copertura

**Provenienza**:
Ciò che un oggetto sa della propria origine: da dove viene e quali dei suoi attributi sono rilevati anziché stimati. Sta sull'oggetto, non sulla Corsa, perché sopravvive a mille Corse. Chi non ne ha una propria prende quella dello Scenario.
_Avoid_: metadati, fonte, origine

### Il calcolo

**Derivazione**:
Il passo che trasforma gli oggetti di uno Scenario, nella stagione di un Periodo, nei raster che il Motore consuma. Ha i suoi parametri e le sue scelte di modellazione, e per questo finisce nel Giornale.
_Avoid_: rasterizzazione, preprocessing, conversione

**Strato di chioma**:
Un raster di chiome, con la trasmissività che le accomuna: quanta radiazione diretta lasciano passare. La Derivazione ne produce al più uno nella stagione con foglie e al più due in quella senza — i sempreverdi, che le foglie le hanno ancora, e le chiome spoglie — perché il Motore risponde se una cella sta all'ombra di *una* chioma, mai di *quale*: due trasmissività chiedono due strati.
_Avoid_: layer, CDSM, canopy raster

**Chiome riunite**:
Il raster che riunisce le chiome di tutti gli Strati di chioma di uno Scenario in una sola geometria, senza trasmissività: dice dove una chioma copre la volta celeste, non quanta radiazione lascia passare.
_Avoid_: strato unico, chiome fuse, CDSM unito

**Trasmissività lungo il raggio**:
Quanta radiazione diretta arriva a una cella attraverso le chiome che il raggio del sole attraversa in quell'ora: il prodotto delle trasmissività degli Strati di chioma incontrati, uno per ogni cella. Cambia ogni ora con il sole. La Derivazione la produce dalle ombre, e il Motore la consuma al posto di un valore unico per tutta la Griglia.
_Avoid_: psi, psi del fascio, trasmissività efficace

**Trasmissività verso il cielo**:
Quanta radiazione diffusa dalla volta celeste arriva a una cella attraverso le chiome che la coprono: la media, sulla parte di volta coperta, di quanto lascia passare ciò che la copre. Dove la copre uno Strato di chioma solo è la sua trasmissività, dove la coprono più Strati è il prodotto delle loro. Non dipende dall'ora, ma dalla stagione: lo stesso Scenario ne ha una con le foglie e una senza, e dentro una Corsa non cambia. Dove nessuna chioma copre la cella vale uno.
_Avoid_: psi del cielo, trasmissività statica

**Sky view factor**:
Quanta parte della volta celeste una cella vede. Resta in inglese, come le sigle Tmrt e UTCI, perché è così che chi lo usa lo conosce. Il Giornale ne riporta due: quello che lasciano Edifici e terreno, e quello con le chiome, che al primo toglie la parte di volta che le chiome coprono e non lasciano passare. Della volta coperta da un solo Strato di chioma passa una quota pari alla sua trasmissività; di quella coperta da due, il prodotto delle due trasmissività. Nessuno dei due Sky view factor dipende dall'ora. Quello senza chiome è una proprietà dello Scenario; quello con le chiome dipende anche dalla stagione del Periodo, perché le chiome spoglie lasciano passare di più.
_Avoid_: fattore di vista del cielo, SVF esteso, apertura del cielo

**Muro**:
La faccia verticale che si trova dove il terreno, con gli Edifici sopra, sale fra due celle adiacenti almeno quanto la soglia del Muro, tranne quando la più bassa delle due sta sul bordo della Griglia. Non si disegna, si ricava: anche un gradino del terreno, senza Edificio, forma un Muro. Ha un'altezza e un orientamento. La soglia del Muro la sceglie l'utente e vale per l'intero Progetto.
_Avoid_: parete, facciata, wall

**Modello di cielo**:
Come il Motore tratta la volta celeste come sorgente di radiazione. Con `anisotropo` il cielo è diviso in patch, ciascuna con la propria luminosità e la propria copertura da Edifici e chiome; con `isotropo` è una sorgente uniforme: conta quanta volta celeste la cella vede, in tutto e verso ciascun lato, e non quali patch. È una scelta di modellazione dell'utente, vale per l'intero Progetto e il Giornale la registra. Il predefinito è `anisotropo`.
_Avoid_: cielo Perez, use_anisotropic, opzione cielo

**Postura**:
Come sta il corpo della persona per cui si calcola la Temperatura media radiante: `in piedi` o `seduta`. Ne dipendono l'altezza a cui la persona riceve la radiazione dal suolo, che è quella del baricentro e non la statura, e il peso di ciascuna direzione da cui la radiazione arriva. È una scelta di modellazione dell'utente, vale per l'intero Progetto e il Giornale la registra. Il predefinito è `in piedi`.
_Avoid_: posizione, posture, is_standing, altezza

**Motore**:
Il nucleo di calcolo radiativo di `UMEP-dev/solweig`, riusato in OMBRA: dai raster e dal meteo produce ombre, radiazione, Temperatura media radiante e UTCI.
_Avoid_: solver, kernel, backend

**Verifica del Motore**:
Il confronto, riportato nel Giornale di una Corsa, fra l'ombra che il Motore proietta per un Edificio preso da solo e quella che la geometria dell'Edificio prevede. Dice di quanti gradi le due ombre divergono in direzione, solo dove l'ombra basta a dirlo, e alza una bandiera quando lo scarto supera la soglia: il Motore e la geometria non concordano, e dallo scarto non si capisce quale dei due sbaglia. La soglia la sceglie l'utente, vale per l'intero Progetto e il Giornale la registra. Il predefinito è 5°. Se nessuna ombra basta a dirlo, il Giornale dice che la verifica non è stata eseguita e la bandiera resta giù. Controlla il Motore, non la posizione del sole che il Motore riceve, e non cambia i risultati della Corsa.
_Avoid_: controllo del Motore, secondo modo, verso geometrico

**Temperatura media radiante**:
La temperatura di un ambiente uniforme con cui una persona scambierebbe per irraggiamento la stessa energia che scambia con l'ambiente reale: riassume in un numero la radiazione a onda corta e a onda lunga che il corpo riceve da ogni direzione. Si scrive anche Tmrt, e dipende dalla Postura.
_Avoid_: mean radiant temperature, MRT, temperatura radiante

**UTCI**:
L'indice di comfort termico di OMBRA: la temperatura dell'aria che, in condizioni di riferimento, darebbe a una persona la stessa risposta fisiologica dell'ambiente reale, ricavata da aria, umidità, vento e Temperatura media radiante. Il polinomio che la dà vale solo entro i limiti su cui è stato adattato: fuori da quelli della temperatura dell'aria, della sua differenza dalla Temperatura media radiante e del vento, la UTCI si dice **estrapolata**, e si dichiara senza correggerla. Il limite sull'umidità non si controlla.
_Avoid_: indice di comfort, temperatura percepita, UTCI fuori intervallo

**Categoria di stress**:
Una delle dieci fasce in cui si legge la UTCI, da «stress da freddo estremo» a «stress da caldo estremo». È il livello a cui argomenta uno studio di mitigazione: spostare un cortile da una Categoria all'altra.
_Avoid_: banda, classe, livello di comfort

**Flusso radiativo**:
La radiazione che arriva a una cella da una direzione, in W/m². Se ne nominano quattro: onda corta dall'alto, onda corta dal basso, onda lunga dall'alto, onda lunga dal basso, con i simboli K↓, K↑, L↓ e L↑. Esistono anche i flussi laterali, che il Motore usa ma non restituisce: per questo i quattro aiutano a capire la Temperatura media radiante, ma non bastano a ricostruirla.
_Avoid_: kdown, kup, ldown, lup, componente, bilancio radiativo

**Stato termico**:
La memoria del suolo che il Motore porta da un'Ora alla successiva dentro una Corsa: il suolo di sera risente ancora del sole del pomeriggio. La notte la azzera, quindi non passa da un giorno all'altro e non esce dalla Corsa: per questo un Periodo non ha bisogno di Ore di avviamento. Dove il sole non tramonta non si azzera mai, e ogni Corsa porta il proprio inizio per qualche Ora.
_Avoid_: stato, memoria termica, thermal state
