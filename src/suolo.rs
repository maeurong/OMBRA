//! The ground under a Scenario: OMBRA's classes translated into upstream's, and
//! the five properties each class gives the step.
//!
//! The values sit in a table in the code, like the species in `specie.rs`
//! (ticket #19 of `maeurong/OMBRA`). Upstream's codes are not OMBRA's: 0 cobble,
//! 1 asphalt, 2 roofs, 5 grass, 6 bare soil, 7 water. OMBRA's `CLASSE_*` in
//! `derivazione.rs` run 0 to 4, so the step would read the wrong class if the
//! number went across unchanged.
//!
//! Water stays at upstream's class 7 without its own temperature: the step looks
//! it up at class 3 (umep-dev/umep-solweig#4). A known divergence, declared and
//! not corrected.

use crate::derivazione::{
    Raster, CLASSE_ACQUA, CLASSE_ERBA, CLASSE_NESSUNA, CLASSE_PAVIMENTATO, CLASSE_TERRENO_NUDO,
};
use crate::motore::ProprietaDelSuolo;
use ndarray::Array2;
use std::collections::BTreeMap;

/// One upstream ground class: its code and the five values the step reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClasseDiMonte {
    pub codice: u8,
    pub albedo: f32,
    pub emissivita: f32,
    pub tgk: f32,
    pub tstart: f32,
    pub tmaxlst: f32,
    /// The upstream line the five values come from, `solweig@41840b7`.
    pub riga: &'static str,
}

// solweig@41840b7 pysrc/solweig/models/surface.py:1959. With a land-cover grid
// umep-solweig gives these numbers through its parameter file
// (U:src/umep_solweig/functions/SOLWEIGpython/Tgmaps_v1.py:17-33 and
// UMEP-processing's parametersforsolweig.json, which carries the same values for
// classes 0, 1, 2, 5, 6 and 7). It diverges elsewhere: classes 100 and above go
// to 2 (Tgmaps_v1.py:8), classes 3 and 4 raise `KeyError`, water and cobble
// collide in its table, and with no grid its Tstart is `Knight - param`, that is
// +3.41 where this is -3.41 (Solweig_run.py:478).
const CIOTTOLATO: ClasseDiMonte = ClasseDiMonte {
    codice: 0,
    albedo: 0.20,
    emissivita: 0.95,
    tgk: 0.37,
    tstart: -3.41,
    tmaxlst: 15.0,
    riga: "pysrc/solweig/models/surface.py:1959",
};
// surface.py:1960
const ASFALTO: ClasseDiMonte = ClasseDiMonte {
    codice: 1,
    albedo: 0.18,
    emissivita: 0.95,
    tgk: 0.58,
    tstart: -9.78,
    tmaxlst: 15.0,
    riga: "pysrc/solweig/models/surface.py:1960",
};
/// Upstream class 2, roofs: what a cell under an Edificio gets.
// surface.py:1961
pub const SOTTO_EDIFICIO: ClasseDiMonte = ClasseDiMonte {
    codice: 2,
    albedo: 0.18,
    emissivita: 0.95,
    tgk: 0.58,
    tstart: -9.78,
    tmaxlst: 15.0,
    riga: "pysrc/solweig/models/surface.py:1961",
};
// surface.py:1964
const ERBA: ClasseDiMonte = ClasseDiMonte {
    codice: 5,
    albedo: 0.16,
    emissivita: 0.94,
    tgk: 0.21,
    tstart: -3.38,
    tmaxlst: 14.0,
    riga: "pysrc/solweig/models/surface.py:1964",
};
// surface.py:1965
const TERRENO_NUDO: ClasseDiMonte = ClasseDiMonte {
    codice: 6,
    albedo: 0.25,
    emissivita: 0.94,
    tgk: 0.33,
    tstart: -3.01,
    tmaxlst: 14.0,
    riga: "pysrc/solweig/models/surface.py:1965",
};
// surface.py:1966
const ACQUA: ClasseDiMonte = ClasseDiMonte {
    codice: 7,
    albedo: 0.05,
    emissivita: 0.98,
    tgk: 0.0,
    tstart: 0.0,
    tmaxlst: 12.0,
    riga: "pysrc/solweig/models/surface.py:1966",
};

/// Every upstream class a cell can be given, by code: the table the count's
/// keys are looked up in.
pub const CLASSI_DI_MONTE: [ClasseDiMonte; 6] = [
    CIOTTOLATO,
    ASFALTO,
    SOTTO_EDIFICIO,
    ERBA,
    TERRENO_NUDO,
    ACQUA,
];

/// What a cell holds when no class of the table matches it: the grids upstream
/// fills before it looks at any class (surface.py:1970-1974). The code 255 is
/// ours, not upstream's, and is never counted: the count calls these cells
/// [`RIEMPIMENTO`].
const SENZA_CLASSE: ClasseDiMonte = ClasseDiMonte {
    codice: 255,
    albedo: 0.15,
    emissivita: 0.95,
    tgk: 0.37,
    tstart: -3.41,
    tmaxlst: 15.0,
    riga: "pysrc/solweig/models/surface.py:1970-1974",
};

/// The upstream class of one of OMBRA's, from `CLASSE_NESSUNA` to
/// `CLASSE_TERRENO_NUDO`.
///
/// A value outside that range cannot come out of the Derivazione. It gets the
/// fill values and the code 255, as a cell that no id of upstream's table
/// matches does (the grids are `np.full` at surface.py:1970-1974, and the loop
/// that overwrites them tests `mask = lc == lc_id` at :1976-1978): no panic and no guess at a neighbouring class.
pub fn classe_di_monte(classe: u8) -> ClasseDiMonte {
    match classe {
        CLASSE_NESSUNA => CIOTTOLATO,
        CLASSE_PAVIMENTATO => ASFALTO,
        CLASSE_ERBA => ERBA,
        CLASSE_TERRENO_NUDO => TERRENO_NUDO,
        CLASSE_ACQUA => ACQUA,
        _ => SENZA_CLASSE,
    }
}

/// The key of the cells that got the fill values in the count.
pub const RIEMPIMENTO: &str = "riempimento";

/// How many cells went to each upstream class, by its code as text (a TOML
/// table takes only string keys), and under [`RIEMPIMENTO`] the cells that no
/// class matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConteggioDelSuolo {
    pub per_classe: BTreeMap<String, usize>,
}

/// The upstream class of every cell. A cell under an Edificio (`costruite > 0`)
/// is class 2 whatever its own class; the others go through [`classe_di_monte`].
///
/// `classi` and `costruite` come from the same Derivazione and have one shape.
/// The result takes the shape of `classi`: cells that `costruite` lacks are
/// unbuilt, and cells of `costruite` beyond `classi` are ignored.
pub fn classi_di_monte(classi: &Array2<u8>, costruite: &Raster) -> Array2<ClasseDiMonte> {
    Array2::from_shape_fn(classi.dim(), |ix| {
        if costruite.get(ix).is_some_and(|&h| h > 0.0) {
            SOTTO_EDIFICIO
        } else {
            classe_di_monte(classi[ix])
        }
    })
}

/// The five property rasters of a Scenario, and the cell count per upstream
/// class, from [`classi_di_monte`].
pub fn proprieta_del_suolo(
    classi: &Array2<u8>,
    costruite: &Raster,
) -> (ProprietaDelSuolo, ConteggioDelSuolo) {
    let per_cella = classi_di_monte(classi, costruite);
    let mut per_classe = BTreeMap::new();
    for c in &per_cella {
        let chiave = if c.codice == SENZA_CLASSE.codice {
            RIEMPIMENTO.to_owned()
        } else {
            c.codice.to_string()
        };
        *per_classe.entry(chiave).or_insert(0) += 1;
    }
    let campo = |f: fn(&ClasseDiMonte) -> f32| per_cella.mapv(|c| f(&c));
    (
        ProprietaDelSuolo {
            albedo: campo(|c| c.albedo),
            emissivita: campo(|c| c.emissivita),
            tgk: campo(|c| c.tgk),
            tstart: campo(|c| c.tstart),
            tmaxlst: campo(|c| c.tmaxlst),
        },
        ConteggioDelSuolo { per_classe },
    )
}
