# L'interfaccia sarà un'applicazione locale, non una pagina nel browser

La [spec](../spec.md) e [`PRODUCT.md`](../../PRODUCT.md) prevedevano una pagina servita dal binario
e aperta nel browser dell'utente. Il 2026-12-19 Mario ha cambiato l'obiettivo: probabilmente
useranno OMBRA degli studenti, sul proprio computer, anche senza connessione, e il programma va
presentato all'università. Un'applicazione da scaricare è più presentabile e più facile da usare.

Si decide:

- **OMBRA si distribuirà come applicazione da scaricare.** Con un doppio clic si installa e
  funziona subito, senza altro da installare a parte.
- **Girerà sul computer dell'utente e senza rete.** Ciò che serve all'interfaccia, compresi font e
  librerie, starà nel pacchetto.
- **Le piattaforme sono Windows e macOS.** Windows viene per primo, perché lo usa la maggior parte
  degli studenti.
- **La riga di comando resta la base.** L'applicazione si appoggia sugli stessi pezzi e non
  contiene logica di dominio.

Restano aperte:

- **La tecnologia della finestra.** HTML e CSS dentro una finestra propria conserverebbero
  [`DESIGN.md`](../../DESIGN.md) e il foglio di stampa `@media print`; un toolkit grafico
  chiederebbe di rivederli. La prima via si appoggia a un componente del sistema operativo
  (WebView2 su Windows, WKWebView su macOS): prima di sceglierla va verificato che sui computer
  degli studenti ci sia.
- **La firma del pacchetto.** Senza certificati, che si pagano, Windows e macOS avvisano o
  bloccano alla prima apertura, e «funziona subito» non è garantito.
- **Il formato del pacchetto** e come si costruisce per le due piattaforme.

Conseguenza: l'import da OpenStreetMap ha bisogno della rete. Sarà facoltativo, e il resto del
programma funzionerà senza.
