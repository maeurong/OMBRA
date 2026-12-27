# La rotazione della Griglia si sottrae all'azimut del sole

Una [Griglia](../../GLOSSARY.md) si può ruotare rispetto al nord, per disegnare lungo gli edifici:
quella di Bastia lo è di 21°. Fino alla 0.5.0 il binario leggeva `rotazione_gradi` ma dava al Motore
l'azimut vero, e il Motore lo conta dall'asse `y` della Griglia. A Bastia il sole stava quindi 21°
fuori posto, e nelle Ore di sole il 18–22% delle celle-Ora aveva lo stato d'ombra sbagliato. La
misura è in [`docs/ricerca/11-rotazione-griglia.md`](../ricerca/11-rotazione-griglia.md), la
decisione è stata presa nel ticket
[Come entra la rotazione della Griglia nel calcolo del sole](https://github.com/maeurong/OMBRA/issues/81).

Si decide:

- **`rotazione_gradi` dice a quanti gradi dal nord vero, contati in senso orario, punta l'asse `y`
  della Griglia.** Vale ogni numero finito, anche negativo.
- **L'azimut del sole nella Griglia è quello vero meno `rotazione_gradi`, riportato fra 0 e 360.**
  La sottrazione si fa una volta sola, subito dopo il calcolo della posizione del sole. Oggetti e
  raster restano come sono, e tutto ciò che nel Motore ha una direzione si conta dagli assi della
  Griglia.

La sottrazione è nel binario dalla 0.6.0.

## Perché non le alternative

**Girare i raster già derivati** vuol dire ricampionarli. Sul caso di riferimento quel passaggio da
solo cambia l'ombra nel 2,1–4,9% delle celle-Ora di sole e allunga il calcolo di due terzi. Il
Motore riceverebbe inoltre un raster diverso da quello che la Derivazione ricava dagli oggetti,
contro l'[ADR 0001](0001-oggetti-e-raster.md).

**Girare gli oggetti prima della Derivazione** rispetta l'ADR 0001, ma un'impronta è fatta di
rettangoli paralleli agli assi, e ruotata di 21° non si può scrivere. Servirebbero i poligoni, e gli
edifici disegnati lungo la Griglia finirebbero comunque a gradini nei raster.

## Cosa comporta

**`x` e `y` sono gli assi del disegno.** Puntano a est e a nord solo con rotazione zero. Anche «da
nord», detto delle righe di un raster, vuol dire dal nord del disegno, che a Bastia sta 21° a est di
quello vero.

**I risultati di un Progetto con la Griglia ruotata cambiano fra la 0.5.0 e la 0.6.0.** Con
rotazione zero i campi calcolati restano gli stessi. L'Impronta prende la versione del binario, e la
versione è salita nel commit che ha aggiunto la sottrazione, come per gli ADR
[0005](0005-il-sole-al-centro-dell-ora.md) e [0006](0006-chiome-riunite.md). Le Corse di Bastia
calcolate fino alla 0.5.0 hanno il sole fuori posto di 21°.

**Nessuna verifica della Corsa vede una rotazione sbagliata.** Motore e geometria leggono lo stesso
azimut, quindi sbagliano insieme. Che la sottrazione abbia il segno giusto lo provano i test con la
Griglia ruotata di 90°. Una rotazione scritta male nel Progetto resta invisibile al calcolo: il
Giornale scrive quella applicata, e il controllo tocca a chi legge.

**Con la [Postura](../../GLOSSARY.md) `seduta` la persona guarda lungo gli assi della Griglia.** Il
Motore dà al corpo quattro facce e le allinea agli assi. Su un sito vuoto, con il meteo di Perugia
nelle 48 Ore dal 15 luglio, guardare in una direzione diversa dagli assi di Bastia sposta la Tmrt al
più di 2,3 °C. Il Giornale lo dichiara.

**Il vento resta riferito al nord.** Oggi la sua direzione arriva solo al Giornale. Un calcolo che la
usasse dovrà sottrarre la rotazione anche lì.

**Che il nord sia quello vero è una lettura** di due pagine di ENVI-met, che non lo definiscono. Se
fosse il nord di una carta, a Bastia i 21° diventerebbero circa 19,3 o 23,4, secondo il fuso.
