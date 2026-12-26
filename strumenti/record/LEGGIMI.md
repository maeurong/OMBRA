# Il generatore dei record di monte

`genera.py` scrive in `tests/record/` i valori che restituisce la wheel
`solweig==0.1.0b101`, cioè il commit `41840b7` copiato in `vendor/solweig/`.
I test Rust confrontano con quei record le parti portate in OMBRA.

Lo lancia Mario, a mano. Non entra in CI e non lo lancia un agente.

## L'ambiente

Python 3.12: la wheel chiede `>=3.11,<3.14`, e il `python3` di sistema può
essere più nuovo. L'ambiente sta fuori dal repository:

```bash
uv venv --python 3.12 ~/.cache/ombra-record
uv pip sync --no-build --require-hashes --python ~/.cache/ombra-record/bin/python strumenti/record/requisiti.txt
```

Senza `uv`: `python3.12 -m venv ~/.cache/ombra-record`, poi
`~/.cache/ombra-record/bin/pip install --only-binary=:all: --require-hashes -r strumenti/record/requisiti.txt`.

`requisiti.txt` fissa ogni pacchetto a una versione e a un hash esatti, `numpy`
compreso: i record dipendono anche da quella, e ogni record la riporta.
L'installazione accetta solo wheel, senza compilare niente. Le versioni sono
risolte per macOS arm64 soltanto.

## Il lancio

Dalla radice del repository:

```bash
~/.cache/ombra-record/bin/python -I strumenti/record/genera.py tutto
export PATH=/opt/homebrew/bin:$HOME/.cargo/bin:$PATH
cargo test -p ombra --test record
```

Su questo Mac `cargo` sta in `/opt/homebrew/bin`, altrove di solito in
`~/.cargo/bin`: l'`export` copre i due casi. Dopo il giro, i file nuovi in
`tests/record/` li committa il controller, non Mario.

Per una parte sola, al posto di `tutto`: `sole`, `scalari`, `suolo`, `muri`,
`svfalfa`, `stato` o `bastia`. Il generatore si ferma se manca `-I`, se la wheel
installata non è la 0.1.0b101 o se `vendor/solweig/PROVENIENZA.toml` indica un
altro commit.

## Cosa scrive

| Parte | File | Funzione di monte |
|---|---|---|
| `sole` | `sole.toml` | `sun_position`, e `altmax` da `_precompute_weather` |
| `scalari` | `scalari.toml` | `Weather` con radiazione misurata e `_precompute_weather`, più le righe di `computation.py` |
| `suolo` | `suolo.toml` | `SurfaceData.get_land_cover_properties` |
| `muri` | `muri-<caso>.toml` e `.f32`, sette casi | `findwalls` e `filter1Goodwin_as_aspect_v3` |
| `svfalfa` | `svfalfa.toml` e `.f32` | `resolve_svf` |
| `stato` | `stato.toml` | `ThermalState.initial`, più il `timestep_dec` ricomposto da `timeseries.py:465-466` e `:588` |
| `bastia` | `bastia-<periodo>-<postura>.toml` e `.f32`, tre Corse | `solweig.calculate`, e `compute_utci_grid` per i Punti |

Ogni record porta il pin, la wheel, la versione di `numpy`, il comando che lo
rigenera e le righe di monte da cui viene. Gli ingressi stanno accanto alle
uscite. Un `.f32` contiene gli strati elencati in `strati`, in `f32`
little-endian, riga per riga, con la riga 0 a nord.

Quattro parti non si limitano a chiamare una funzione intera di monte.

`scalari`: `dectime`, `snup`, `rad_g0`, `zen_deg`, `is_daytime` e `jday` sono variabili
locali di `calculate_core_fused` (`computation.py:308`, `:340-364`,
`:384-385`): il generatore chiama `daylen`, `clearnessindex_2013b` e
`diffusefraction` con gli argomenti di quelle righe, e le cita una per una. Le
ore EPW di questa parte sono sintetiche e stanno nel generatore.

`stato`: `ThermalState.initial` lascia `timestep_dec` a 0
(`models/state.py:82`). Il valore 1/24 lo assegna la serie, calcolato da due
ore consecutive (`timeseries.py:465-466`) e scritto nello stato a `:588`: il
generatore ripete quelle righe e scrive i due valori.

`muri`: lo strato `costruite`, l'altezza degli Edifici sul suolo, non viene da
monte. Lo definisce il generatore insieme al DSM di ogni caso, perché i
conteggi dei Muri di OMBRA lo chiedono come ingresso.

`bastia`: la wheel orienta male i Muri vicino al bordo della Griglia, 7 su 116,
perché lì scambia gli argomenti di `atan2`
([L'orientamento dei Muri vicino al bordo della Griglia](https://github.com/maeurong/OMBRA/issues/82)).
Il generatore ne ricalcola l'orientamento con l'ordine di `umep-solweig`, lo stesso
di OMBRA. Tutto il resto del calcolo è della wheel.

## Se si ferma

Un controllo dice quale caso del piano non si è prodotto: l'ora d'alba, la sera
coperta, l'ora 24 del 31 dicembre, l'indice infinito. Le ore sintetiche che
devono produrre l'alba e la sera coperta vengono da una stima a mano del sole:
se il controllo si ferma lì, è sbagliata la stima nel generatore, non
l'ambiente. Si corregge il generatore e si rilancia. I file in `tests/record/` non si correggono a mano.
