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
uv pip sync --python ~/.cache/ombra-record/bin/python strumenti/record/requisiti.txt
```

Senza `uv`: `python3.12 -m venv ~/.cache/ombra-record`, poi
`~/.cache/ombra-record/bin/pip install -r strumenti/record/requisiti.txt`.

`requisiti.txt` fissa ogni pacchetto a una versione esatta, `numpy` compreso:
i record dipendono anche da quella, e ogni record la riporta.

## Il lancio

Dalla radice del repository:

```bash
~/.cache/ombra-record/bin/python -I strumenti/record/genera.py tutto
cargo test -p ombra --test record
```

Per una parte sola, al posto di `tutto`: `sole`, `scalari`, `suolo`, `muri`,
`svfalfa` o `stato`. Il generatore si ferma se manca `-I`, se la wheel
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
| `stato` | `stato.toml` | `ThermalState.initial` |

Ogni record porta il pin, la wheel, la versione di `numpy`, il comando che lo
rigenera e le righe di monte da cui viene. Gli ingressi stanno accanto alle
uscite. Un `.f32` contiene gli strati elencati in `strati`, in `f32`
little-endian, riga per riga, con la riga 0 a nord.

`scalari` è l'unica parte che non chiama una sola funzione intera.
`dectime`, `snup`, `rad_g0`, `zen_deg`, `is_daytime` e `jday` sono variabili
locali di `calculate_core_fused` (`computation.py:308`, `:340-364`,
`:384-385`): il generatore chiama `daylen`, `clearnessindex_2013b` e
`diffusefraction` con gli argomenti di quelle righe, e le cita una per una. Le
ore EPW di questa parte sono sintetiche e stanno nel generatore.

## Se si ferma

Un controllo dice quale caso del piano non si è prodotto: l'ora d'alba, la sera
coperta, l'ora 24 del 31 dicembre, l'indice infinito. Si corregge il
generatore e si rilancia. I file in `tests/record/` non si correggono a mano.
