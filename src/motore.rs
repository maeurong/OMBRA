//! Where the program meets the vendored kernel: shadows, the sky pass and the
//! fused timestep.
//!
//! One other module names the copy in `vendor/solweig/`: `src/comfort.rs`,
//! for the UTCI of one point. Everything else asks this module and gets
//! Rasters back. The step's own scalar inputs, [`WeatherScalars`] and
//! [`HumanScalars`], are upstream's types re-exported as they are, so a field
//! added or removed upstream shows up at every caller.

use crate::derivazione::{trasmissivita_lungo_il_raggio, ChiomeRiunite, Raster, StratoDiChioma};
use crate::dominio::Postura;
use crate::lingua::{Messaggi, ITALIANO};
use crate::sole::PosizioneSolare;
use ndarray::{Array2, Array3, Zip};
use serde::Deserialize;
use solweig_vendorato::api::{
    compute_timestep_rust, precompute_gvf_geometry_cpu, ConfigScalars, GvfGeometryCache,
    PropertyViews, SurfaceViews, SvfIntermediate, SvfViews, ThermalStateViews, TimestepInputs,
    OUT_ALL,
};
use solweig_vendorato::wall_aspect::compute_wall_aspect_pure;
use std::fmt;
use std::sync::OnceLock;

pub use solweig_vendorato::api::{HumanScalars, WeatherScalars};

/// A raster the step reads, named for the message that says its shape is wrong.
/// The text of each is in `src/lingua.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RasterDelPasso {
    Costruite,
    MuriAltezza,
    MuriOrientamentoGradi,
    Svfalfa,
    SuoloAlbedo,
    SuoloEmissivita,
    SuoloTgk,
    SuoloTstart,
    SuoloTmaxlst,
    TrasmissivitaVersoIlCielo,
    SvfSenzaChiome,
    SvfConLeChiome,
    SvfN,
    SvfE,
    SvfS,
    SvfW,
    SvfVeg,
    SvfVegN,
    SvfVegE,
    SvfVegS,
    SvfVegW,
    SvfAveg,
    SvfAvegN,
    SvfAvegE,
    SvfAvegS,
    SvfAvegW,
    TrasmissivitaLungoIlRaggio,
    StatoTgmap1,
    StatoTgmap1E,
    StatoTgmap1S,
    StatoTgmap1W,
    StatoTgmap1N,
    StatoTgout1,
    /// The canopy tops of the Strato with this name.
    ChiomeDelloStrato(&'static str),
    /// The trunk zone of the Strato with this name.
    ZonaTroncoDelloStrato(&'static str),
}

/// Why the Motore refused. The text of each variant is in `src/lingua.rs`:
/// [`fmt::Display`] speaks Italian, [`MotoreError::messaggio`] any language.
#[derive(Debug, Clone, PartialEq)]
pub enum MotoreError {
    /// More canopy layers than the sky view factor can tell apart.
    TroppiStratiDiChioma { strati: usize },
    /// A raster of the step that does not have the surface model's shape.
    FormaDiversa {
        raster: RasterDelPasso,
        trovata: (usize, usize),
        attesa: (usize, usize),
    },
    /// The anisotropic sky was asked for and the sky pass kept no shadow matrices.
    AnisotropoSenzaMatrici,
    /// A field `OUT_ALL` asks for and the step did not return.
    CampoMancante,
    /// The kernel stopped a sky pass, with its own message.
    Cielo(String),
    /// The kernel stopped the wall aspect, with its own message.
    Muri(String),
    /// The kernel stopped the step, with its own message.
    Passo(String),
}

impl MotoreError {
    /// The message in the language of `m`.
    pub fn messaggio(&self, m: &Messaggi) -> String {
        match self {
            Self::TroppiStratiDiChioma { strati } => (m.motore_troppi_strati)(*strati),
            Self::FormaDiversa {
                raster,
                trovata,
                attesa,
            } => (m.motore_forma_diversa)(&m.raster(*raster), *trovata, *attesa),
            Self::AnisotropoSenzaMatrici => m.motore_anisotropo_senza_matrici.to_owned(),
            Self::CampoMancante => m.motore_campo_mancante.to_owned(),
            Self::Cielo(e) => (m.motore_cielo_rifiutato)(e),
            Self::Muri(e) => (m.motore_muri_rifiutati)(e),
            Self::Passo(e) => (m.motore_passo_rifiutato)(e),
        }
    }
}

impl fmt::Display for MotoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.messaggio(&ITALIANO))
    }
}

impl std::error::Error for MotoreError {}

/// The person the Tmrt is computed for: the Corsa calls this with the Postura
/// of the Progetto.
///
/// `height` is the centre of gravity of the Postura, not the stature
/// (`pipeline_scalars.rs:103-105`). 1.1 m standing is UMEP's; the 0.75 m seated
/// is the upstream constant `POSTURE_HEIGHT_SITTING`
/// (`pysrc/solweig/constants.py:57`) and upstream cites no source for it.
///
/// `abs_k` 0.70 and `abs_l` 0.97 are the upstream defaults
/// (`pysrc/solweig/models/config.py:289-290`). `abs_l` departs from UMEP-QGIS,
/// whose parameter file carries 0.95 (`tests/tests_data/solweig_parameters.json:311`
/// in umep-solweig@ff5bc5c).
pub fn persona(postura: Postura) -> HumanScalars {
    HumanScalars {
        height: match postura {
            Postura::InPiedi => 1.1,
            Postura::Seduta => 0.75,
        },
        abs_k: 0.70,
        abs_l: 0.97,
        is_standing: postura == Postura::InPiedi,
    }
}

/// Which copy of the kernel produced a result. The Giornale cites it.
///
/// Deserialised straight from `PROVENIENZA.toml`: the keys the file carries and
/// this struct does not are ignored, so a second struct to map across would be
/// two names for one thing.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct VersioneMotore {
    pub commit: String,
    pub data_presa: String,
}

/// The provenance of the vendored copy, read at compile time from the file the
/// vendoring wrote. Reading it at run time would make the answer depend on the
/// working directory, and the answer is a property of the binary.
const PROVENIENZA: &str = include_str!("../vendor/solweig/PROVENIENZA.toml");

pub fn versione() -> VersioneMotore {
    toml::from_str(PROVENIENZA).expect("PROVENIENZA.toml della copia vendorata illeggibile")
}

/// Below this solar elevation the Motore calls the whole domain shaded.
///
/// Not the horizon: at 2 degrees the beam crosses about twenty-five air masses,
/// the direct normal irradiance left is a few W/m2, and the shortwave a comfort
/// model cares about is already carried by the diffuse. The ray march, meanwhile,
/// gets more expensive the lower the sun: at a grazing elevation it walks the
/// whole domain from every cell, and it does it to decide the shading of a beam
/// that is not there.
pub const ALTEZZA_MINIMA_GRADI: f64 = 2.0;

/// The lit fraction of every cell of the surface model: 1 in the sun, 0 in the
/// shadow of a building or of the terrain, and the transmissivity of a canopy
/// under a tree.
///
/// Buildings and terrain are opaque, so their shadow is 0 and nothing a canopy
/// does can lighten it. A canopy is not: it lets [`StratoDiChioma::trasmissivita`]
/// of the beam through, and two canopies over the same cell let through the
/// product of the two. Which is why the layers are marched one at a time — the
/// kernel says whether a cell is shaded by vegetation, never by which
/// vegetation.
///
/// At or below [`ALTEZZA_MINIMA_GRADI`] everything comes back in shadow. That is
/// ours and not the kernel's: with the sun that low the kernel's ray meets no
/// obstruction worth the name and it reports every cell lit, which is
/// geometrically true and says nothing about a place at night. Where the
/// shortwave goes to zero the lit fraction must go with it.
pub fn ombre(
    modello_di_superficie: &Raster,
    passo_m: f64,
    sole: PosizioneSolare,
    strati: &[StratoDiChioma],
) -> Raster {
    ombre_per_strato(modello_di_superficie, passo_m, sole, strati).illuminata
}

/// [`ombre`], with the shade of each canopy layer kept apart.
#[derive(Debug, Clone, PartialEq)]
pub struct OmbreDellOra {
    /// What [`ombre`] returns.
    pub illuminata: Raster,
    /// One raster per layer, in the order of the layers: 1 where the layer
    /// shades the cell, 0 where it does not. Empty with no layer. Under a
    /// building's shadow it is 0 even beneath a canopy: the vendored kernel
    /// clears the canopy shade wherever a building already shades
    /// (solweig@41840b7 rust/src/shadowing.rs:543-549).
    pub ombra_per_strato: Vec<Raster>,
}

/// [`ombre`] with the per-layer shade exposed: `illuminata` is the building
/// shadow times [`trasmissivita_lungo_il_raggio`] of `ombra_per_strato`, so the
/// attenuation of a layer is written once, in the Derivazione.
///
/// At or below [`ALTEZZA_MINIMA_GRADI`] no layer shades and every layer's raster
/// is 0, which makes the beam Trasmissività 1 while the lit fraction stays 0.
pub fn ombre_per_strato(
    modello_di_superficie: &Raster,
    passo_m: f64,
    sole: PosizioneSolare,
    strati: &[StratoDiChioma],
) -> OmbreDellOra {
    if sole.altezza_gradi <= ALTEZZA_MINIMA_GRADI {
        return OmbreDellOra {
            illuminata: Raster::zeros(modello_di_superficie.dim()),
            ombra_per_strato: strati
                .iter()
                .map(|_| Raster::zeros(modello_di_superficie.dim()))
                .collect(),
        };
    }

    let rilievo = rilievo(modello_di_superficie, strati);

    // The kernel treats vegetation as present only when canopy, trunk zone *and*
    // bushes are all there: with one of the three missing it computes a canopy
    // shadow and then skips the pass that normalises it, and the array that
    // comes back means something else. OMBRA has no Cespuglio in its
    // vocabulary, so the third raster is zeros — the kernel calls a bush a bush
    // above one metre, and zero is below it everywhere.
    let cespugli: Raster = Array2::zeros(modello_di_superficie.dim());

    let marcia = |strato: Option<&StratoDiChioma>| {
        pool_a_un_thread().install(|| {
            solweig_vendorato::shadowing::calculate_shadows_rust(
                sole.azimut_gradi as f32,
                sole.altezza_gradi as f32,
                passo_m as f32,
                rilievo,
                modello_di_superficie.view(),
                strato.map(|s| s.chiome.view()),
                strato.map(|s| s.zona_tronco.view()),
                strato.map(|_| cespugli.view()),
                // Muri, aspects and the two schemes: the kernel wants them for
                // the shadow on the Muri, and this asks only for the one on the
                // ground. The step works out the other by itself.
                None,
                None,
                None,
                None,
                false, // need_full_wall_outputs
                // No floor under the sun elevation: the guard above has already
                // ended the day. No cap on the shadow either, because the march
                // stops when it walks off the domain and the domain is what we were
                // asked about.
                //
                // Which leaves the kernel with `rilievo / tan(0)` for its index
                // bound: infinite when there is relief, and 0/0 when the domain is
                // flat. The march still ends, on `rilievo >= dz` and on walking off
                // the domain — but the flat case ends only because `f32::min` hands
                // back the operand that is not NaN, so the infinite cap survives the
                // NaN and the cast to a pixel count saturates instead of trapping.
                // That is a property of `f32::min`, not a decision anybody took: if
                // a future release of the kernel or of the standard library
                // propagated the NaN instead, the bound would silently become zero
                // and every shadow would disappear. `un_dominio_piatto_col_sole_alto`
                // in `tests/motore.rs` is what notices.
                0.0,
                f32::INFINITY,
            )
        })
    };

    let Some((primo, resto)) = strati.split_first() else {
        return OmbreDellOra {
            illuminata: marcia(None).bldg_sh,
            ombra_per_strato: Vec::new(),
        };
    };
    // `veg_sh` is 1 where lit: the layer's shade is its complement.
    let ombra = |veg_sh: &Raster| veg_sh.mapv(|illuminata| 1.0 - illuminata);
    let esito = marcia(Some(primo));
    let mut ombra_per_strato = vec![ombra(&esito.veg_sh)];
    for strato in resto {
        ombra_per_strato.push(ombra(&marcia(Some(strato)).veg_sh));
    }
    let mut illuminata = esito.bldg_sh;
    illuminata *=
        &trasmissivita_lungo_il_raggio(modello_di_superficie.dim(), strati, &ombra_per_strato);
    OmbreDellOra {
        illuminata,
        ombra_per_strato,
    }
}

/// The `max_local_dsm_ht` every march of the kernel climbs: the relief, not the
/// maximum, with the canopies included.
///
/// The relief is the height the ray has to climb before it is above every
/// obstacle. Handing over the maximum marches further than needed on any
/// terrain that does not sit at zero, and on terrain below the datum it is
/// negative and no shadow is cast at all.
///
/// Every obstacle includes the canopies, which stand above the surface model
/// and are not in it. Leaving them out is not a march cut short by a little:
/// over flat ground the relief is zero, the ray stops at the first step, and no
/// canopy casts anything at all. `una_chioma_lascia_passare_la_sua_
/// trasmissivita_e_non_spegne_la_cella` in `tests/motore.rs` is what notices.
fn rilievo(modello_di_superficie: &Raster, strati: &[StratoDiChioma]) -> f32 {
    let (minimo, massimo) = modello_di_superficie.iter().fold(
        (f32::INFINITY, f32::NEG_INFINITY),
        |(minimo, massimo), &quota| (minimo.min(quota), massimo.max(quota)),
    );
    let cima_delle_chiome = strati
        .iter()
        .flat_map(|strato| strato.chiome.iter())
        .copied()
        .filter(|quota| quota.is_finite())
        .fold(f32::NEG_INFINITY, f32::max);
    let rilievo = massimo.max(cima_delle_chiome) - minimo;
    // A model with no finite cell gives -inf; upstream says 0 there, and so
    // for any relief that is not positive.
    // solweig@41840b7 pysrc/solweig/models/surface.py:257-258, :268-269
    if rilievo.is_finite() && rilievo > 0.0 {
        rilievo
    } else {
        0.0
    }
}

/// How much of the sky hemisphere a cell can see, with and without the canopies.
///
/// Two fields and not one because they answer two questions, and a mitigation
/// study needs both: masonry is permanent and a tree is a decision.
#[derive(Debug, Clone, PartialEq)]
pub struct SkyViewFactor {
    /// What buildings and terrain leave. 1 on open flat ground. `svf` upstream.
    pub senza_chiome: Raster,
    /// The same, less the part of the sky the canopies cover and do not let
    /// through. Sky covered by one layer lets through that layer's
    /// transmissivity; sky covered by two lets through the product of the two.
    /// `svfbuveg` upstream.
    pub con_le_chiome: Raster,
}

/// The sky is divided into 153 patches: option 2 of the kernel, and the number
/// SOLWEIG's own callers pass.
///
/// A finer division (option 3 or 4) costs a march per patch and buys a
/// resolution the rest of the chain does not use.
pub const PATCH_DEL_CIELO: u8 = 2;

/// The sky view factor of every cell of the surface model: [`cielo`] without
/// the shadow matrices, and with only the two published fields kept.
///
/// # Errors
///
/// As [`cielo`].
///
/// # Panics
///
/// As [`cielo`].
pub fn sky_view_factor(
    modello_di_superficie: &Raster,
    passo_m: f64,
    strati: &[StratoDiChioma],
) -> Result<SkyViewFactor, MotoreError> {
    cielo(modello_di_superficie, passo_m, strati, false).map(|c| c.sky_view_factor)
}

/// The step, in metres, from which a cell is a wall.
///
/// A step equal to it is a wall: only `walls < walllimit` is cleared.
// solweig@41840b7 pysrc/solweig/models/surface.py:1163 (`findwalls(dsm_f32, 1.0)`);
// solweig@41840b7 pysrc/solweig/physics/wallalgorithms.py:50
pub const SOGLIA_DEL_MURO_M: f64 = 1.0;

/// What [`muri`] counts, for the Giornale: the Corsa writes it in the section
/// `[muri]`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConteggioDeiMuri {
    /// Side of the aspect filter, in cells.
    pub lato_del_filtro_celle: usize,
    pub celle_muro: usize,
    pub altezza_massima_m: f64,
    /// Wall cells with no Edificio among their four neighbours: a terrain step.
    /// A wall sits on the low cell, outside the footprint, so counting wall cells
    /// outside an Edificio would count them all.
    pub celle_muro_senza_edificio: usize,
    /// Edifici (4-connected `costruite > 0`) touching the first or last row or column.
    pub edifici_sul_bordo: usize,
    /// Wall cells whose aspect the filter does not decide, computed again by [`muri`].
    pub celle_muro_orientate_dal_gradiente: usize,
}

/// The Muri of a Scenario, derived from its surface model: upstream's
/// `findwalls` for the height, then the Goodwin filter for the aspect.
///
/// A step of at least `soglia_m` between a cell and its tallest cardinal
/// neighbour is a wall, and it sits on the LOW cell. The outermost ring of the
/// Griglia is never a wall. The aspect comes from the vendored
/// `compute_wall_aspect_pure`; where its filter does not decide, above all in
/// the band it skips along the edge, it comes from the DSM gradient, computed here.
/// `costruite` only feeds the [`ConteggioDeiMuri`].
///
/// # Errors
///
/// With the message of the kernel if the aspect computation stops, which it
/// does only when cancelled, and nothing here cancels it.
pub fn muri(
    modello_di_superficie: &Raster,
    costruite: &Raster,
    passo_m: f64,
    soglia_m: f64,
) -> Result<(Muri, ConteggioDeiMuri), MotoreError> {
    let dsm = modello_di_superficie;
    let (righe, colonne) = dsm.dim();
    // solweig@41840b7 pysrc/solweig/physics/wallalgorithms.py:36-56
    // (umep-solweig@ff5bc5c src/umep_solweig/functions/wallalgorithms.py:14-50:
    // same rule, it pads the edge instead of leaving the ring to zero).
    let soglia = soglia_m as f32;
    let mut altezza = Raster::zeros((righe, colonne));
    for r in 1..righe.saturating_sub(1) {
        for c in 1..colonne.saturating_sub(1) {
            let piu_alto = dsm[[r - 1, c]]
                .max(dsm[[r + 1, c]])
                .max(dsm[[r, c - 1]].max(dsm[[r, c + 1]]));
            let muro = piu_alto - dsm[[r, c]];
            altezza[[r, c]] = if muro < soglia { 0.0 } else { muro };
        }
    }
    // solweig@41840b7 pysrc/solweig/models/surface.py:1164-1165: scale = 1 / pixel_size, as f32.
    let scala = (1.0 / passo_m) as f32;
    let orienta = |superficie: &Raster| {
        compute_wall_aspect_pure(altezza.view(), scala, superficie.view(), None, None)
            .map_err(|e| MotoreError::Muri(e.to_owned()))
    };
    let mut orientamento_gradi = orienta(dsm)?;

    // The filter side is not returned by the kernel, so the rule is repeated.
    // solweig@41840b7 rust/src/wall_aspect.rs:159-165 (vendored: vendor/solweig/src/wall_aspect.rs:157-163)
    // (umep-solweig@ff5bc5c src/umep_solweig/functions/wallalgorithms.py:109-114: same rule,
    // `filtersize` as a float and the 1e-10 written out).
    let mut lato = ((scala + 1e-10) * 9.0).floor() as usize;
    if lato <= 2 {
        lato = 3;
    } else if lato != 9 && lato.is_multiple_of(2) {
        lato += 1;
    }

    // Where the filter does not decide, the kernel falls back to the DSM gradient with
    // the arguments of `atan2` swapped: 270° minus the right aspect (maeurong/OMBRA#82).
    // vendor/ stays as upstream wrote it, so the right one is computed here.
    // solweig@41840b7 rust/src/wall_aspect.rs:358-365 (vendored: vendor/solweig/src/wall_aspect.rs:356-363)
    // (umep-solweig@ff5bc5c src/umep_solweig/functions/wallalgorithms.py:208-225: the right order).
    //
    // On a flat surface no side is higher and the gradient is zero, so the kernel gives
    // back the angle of its filter alone: 0 in a cell it skips, near the edge, and 180 for
    // a wall exactly east-west, which only a filter of 59 cells or more finds. Where the
    // surface is higher to the south the kernel turns that 180 to 0, and reads the 0 as
    // not decided too.
    let angolo_del_filtro = orienta(&Raster::zeros((righe, colonne)))?;
    let mezzo = lato / 2;
    let mut dal_gradiente = 0;
    for ((r, c), &h) in altezza.indexed_iter() {
        let quota = |r: usize, c: usize| f64::from(dsm[[r, c]]);
        let somma = |da: usize| (da..da + mezzo).map(|r| quota(r, c)).sum::<f64>();
        let angolo = angolo_del_filtro[[r, c]];
        // The kernel's own choice of the higher side: rust/src/wall_aspect.rs:242-258.
        let verso_nord = angolo == 180.0 && somma(r + 1) > somma(r - mezzo);
        // Under 0.5 m the kernel sees no wall and leaves 0: rust/src/wall_aspect.rs:308.
        if h >= 0.5 && (angolo == 0.0 || verso_nord) {
            // How much the surface falls towards the east and the north: a wall looks downhill.
            let a_est = quota(r, c - 1) - quota(r, c + 1);
            let a_nord = quota(r + 1, c) - quota(r - 1, c);
            // `% 360`: a hair west of north rounds to 360 in f32.
            let gradi = a_est.atan2(a_nord).to_degrees().rem_euclid(360.0) as f32;
            orientamento_gradi[[r, c]] = gradi % 360.0;
            dal_gradiente += 1;
        }
    }

    let e_edificio = |r: usize, c: usize| costruite[[r, c]] > 0.0;
    let mut celle_muro = 0;
    let mut senza_edificio = 0;
    for ((r, c), &h) in altezza.indexed_iter() {
        if h > 0.0 {
            celle_muro += 1;
            let vicini = [
                (r.wrapping_sub(1), c),
                (r + 1, c),
                (r, c.wrapping_sub(1)),
                (r, c + 1),
            ];
            if !vicini
                .iter()
                .any(|&(a, b)| a < righe && b < colonne && e_edificio(a, b))
            {
                senza_edificio += 1;
            }
        }
    }

    let mut visto = Array2::<bool>::default((righe, colonne));
    let mut sul_bordo = 0;
    for r in 0..righe {
        for c in 0..colonne {
            if visto[[r, c]] || !e_edificio(r, c) {
                continue;
            }
            let mut tocca = false;
            let mut da_visitare = vec![(r, c)];
            visto[[r, c]] = true;
            while let Some((a, b)) = da_visitare.pop() {
                tocca |= a == 0 || b == 0 || a + 1 == righe || b + 1 == colonne;
                for (x, y) in [
                    (a.wrapping_sub(1), b),
                    (a + 1, b),
                    (a, b.wrapping_sub(1)),
                    (a, b + 1),
                ] {
                    if x < righe && y < colonne && !visto[[x, y]] && e_edificio(x, y) {
                        visto[[x, y]] = true;
                        da_visitare.push((x, y));
                    }
                }
            }
            sul_bordo += usize::from(tocca);
        }
    }

    let altezza_massima_m = altezza.iter().copied().fold(0.0_f32, f32::max).into();
    Ok((
        Muri {
            altezza,
            orientamento_gradi,
        },
        ConteggioDeiMuri {
            lato_del_filtro_celle: lato,
            celle_muro,
            altezza_massima_m,
            celle_muro_senza_edificio: senza_edificio,
            edifici_sul_bordo: sul_bordo,
            celle_muro_orientate_dal_gradiente: dal_gradiente,
        },
    ))
}

/// What the sky pass yields beyond the two published Sky view factor fields.
#[derive(Debug, Clone)]
pub struct PassataDelCielo {
    pub sky_view_factor: SkyViewFactor,
    /// The other fields of the pass the step reads, named as in upstream
    /// `SvfViews` (svf_n/e/s/w, svf_veg + n/e/s/w, svf_aveg + n/e/s/w).
    /// `svfbuveg` is `sky_view_factor.con_le_chiome` and is not repeated.
    pub direzionali: Direzionali,
    /// The three bit-packed shadow matrices, (rows, cols, 20); `None` unless asked for.
    pub matrici: Option<MatriciDOmbra>,
    /// Per cell: the opaque part the canopies take off the sky (what
    /// `detrazione` gives for one layer, the three shares by difference for
    /// two), and the vault the Chiome riunite cover, 1 − svf_veg.
    ///
    /// `detrazione` is taken before the floor at zero that `con_le_chiome`
    /// gets: where the floor acts, `senza_chiome − detrazione` is below
    /// `con_le_chiome`.
    pub detrazione: Raster,
    pub volta_coperta: Raster,
}

/// 14 of the 17 fields of upstream's `SvfViews`, one Raster each. The other
/// three are `svf` and `svfbuveg`, which are the two fields of
/// [`SkyViewFactor`], and `svfalfa`, which the caller supplies.
///
/// Not all of them are directional: `svf_veg` and `svf_aveg` cover the whole
/// hemisphere, and only the `_n`, `_e`, `_s`, `_w` fields are directional.
/// The `svf_aveg` fields are the kernel's
/// `svf_veg_blocks_bldg_sh`: the same quantity under two names.
#[derive(Debug, Clone)]
pub struct Direzionali {
    pub svf_n: Raster,
    pub svf_e: Raster,
    pub svf_s: Raster,
    pub svf_w: Raster,
    pub svf_veg: Raster,
    pub svf_veg_n: Raster,
    pub svf_veg_e: Raster,
    pub svf_veg_s: Raster,
    pub svf_veg_w: Raster,
    pub svf_aveg: Raster,
    pub svf_aveg_n: Raster,
    pub svf_aveg_e: Raster,
    pub svf_aveg_s: Raster,
    pub svf_aveg_w: Raster,
}

/// The kernel's shadow matrices: one bit per sky patch, set where the cell
/// sees the patch. Upstream's `shmat`, `vegshmat` and `vbshmat`.
#[derive(Debug, Clone)]
pub struct MatriciDOmbra {
    pub edifici: Array3<u8>,
    pub chiome: Array3<u8>,
    pub chiome_davanti_agli_edifici: Array3<u8>,
}

/// The sky pass over every cell of the surface model: the sky view factor, the
/// directional fields the step reads and, when `conserva_matrici`, the shadow
/// matrices of the anisotropic sky.
///
/// Unlike a shadow this does not depend on the sun: it is a property of the
/// Scenario and of the canopy layers the Periodo leaves on it. A Corsa
/// computes it once, good for every hour. Nothing caches it between Corse, so
/// the reference case computes it four times.
///
/// Every canopy layer costs one pass over the whole sky, because the kernel
/// reports whether a cell's view of a patch is blocked by vegetation, never by
/// which vegetation — the same reason [`ombre`] marches the layers one at a
/// time. Two layers cost a third pass, over their [`ChiomeRiunite`]. The three
/// fields give, by difference, the sky only the first layer covers, the sky
/// only the second covers and the sky both cover; the last lets through the
/// product of the two transmissivities. The building field that comes back is
/// the same on every pass, so one is kept and the rest discarded. The
/// directional fields and the matrices are those of the pass over the
/// [`ChiomeRiunite`], as `docs/adr/0006-chiome-riunite.md` decides.
///
/// # Errors
///
/// With more than two canopy layers, before any pass is run, and with whatever
/// the kernel refuses.
///
/// # Panics
///
/// If two canopy layers differ in shape, which the Derivazione never produces.
pub fn cielo(
    modello_di_superficie: &Raster,
    passo_m: f64,
    strati: &[StratoDiChioma],
    conserva_matrici: bool,
) -> Result<PassataDelCielo, MotoreError> {
    let rilievo = rilievo(modello_di_superficie, strati);

    // One pass over the sky, with a canopy top and a trunk zone or with neither.
    let passata = |chiome: Option<(&Raster, &Raster)>| {
        pool_a_un_thread().install(|| {
            solweig_vendorato::skyview::calculate_svf_inner(
                modello_di_superficie.to_owned(),
                chiome.map_or_else(
                    || Array2::zeros(modello_di_superficie.dim()),
                    |(cime, _)| cime.to_owned(),
                ),
                chiome.map_or_else(
                    || Array2::zeros(modello_di_superficie.dim()),
                    |(_, zona_tronco)| zona_tronco.to_owned(),
                ),
                passo_m as f32,
                chiome.is_some(),
                rilievo,
                PATCH_DEL_CIELO,
                // No floor on the patch elevation and no cap on the march: the
                // kernel's own default of 3 degrees sits below the lowest patch
                // of option 2, which is at 6, so it never truncates a patch that
                // counts. Zero means uncapped, and the domains this program
                // works on are two hundred metres across.
                None,
                None,
                None,
                0.0,
            )
            .map_err(MotoreError::Cielo)
        })
    };

    let Some(riunite) = ChiomeRiunite::da_strati(strati) else {
        // With no vegetation the kernel never runs the pass that fills
        // `svf_veg`: it comes back as the zeros it was allocated with, and the
        // published combination would subtract a hemisphere no tree is
        // blocking. Without a canopy the two fields are the same field.
        //
        // The ten vegetation fields the step reads go to one, as upstream's
        // Python sets them (`pysrc/solweig/models/precomputed.py:143-152`):
        // no canopy, nothing blocked.
        let mut esito = passata(None)?;
        for campo in [
            &mut esito.svf_veg,
            &mut esito.svf_veg_n,
            &mut esito.svf_veg_e,
            &mut esito.svf_veg_s,
            &mut esito.svf_veg_w,
            &mut esito.svf_veg_blocks_bldg_sh,
            &mut esito.svf_veg_blocks_bldg_sh_n,
            &mut esito.svf_veg_blocks_bldg_sh_e,
            &mut esito.svf_veg_blocks_bldg_sh_s,
            &mut esito.svf_veg_blocks_bldg_sh_w,
        ] {
            campo.fill(1.0);
        }
        let con_le_chiome = esito.svf.clone();
        let tolta = Raster::zeros(modello_di_superficie.dim());
        return Ok(dalla_passata(esito, con_le_chiome, tolta, conserva_matrici));
    };

    match strati {
        [strato] => {
            // The Chiome riunite of one layer are that layer, and upstream's
            // formula on its pass is the whole of the answer.
            let esito = passata(Some((&riunite.chiome, &riunite.zona_tronco)))?;
            let tolta = detrazione(&esito.svf_veg, strato.trasmissivita);
            let mut con_le_chiome = esito.svf.clone();
            con_le_chiome -= &tolta;
            // The arithmetic of 0.2.0 down to its floor at zero, so that what
            // a single layer gives does not move by a bit.
            con_le_chiome.mapv_inplace(|v| v.max(0.0));
            Ok(dalla_passata(esito, con_le_chiome, tolta, conserva_matrici))
        }
        [primo, secondo] => {
            let esito = passata(Some((&riunite.chiome, &riunite.zona_tronco)))?;
            let del_primo = passata(Some((&primo.chiome, &primo.zona_tronco)))?.svf_veg;
            let del_secondo = passata(Some((&secondo.chiome, &secondo.zona_tronco)))?.svf_veg;
            let (psi_a, psi_b) = (primo.trasmissivita, secondo.trasmissivita);
            let mut con_le_chiome = esito.svf.clone();
            let mut tolta = Raster::zeros(modello_di_superficie.dim());
            Zip::from(&mut con_le_chiome)
                .and(&mut tolta)
                .and(&del_primo)
                .and(&del_secondo)
                .and(&esito.svf_veg)
                .for_each(|cielo, tolta, &veg_a, &veg_b, &veg_u| {
                    // The sky each pass found covered: by the first layer, by
                    // the second, by the two together. What the union has and
                    // one layer has not is covered by the other alone, and
                    // what the two sum to beyond the union is covered by both.
                    // Each is a sum of patch weights in f32, so a share that
                    // is zero patch by patch can come out slightly negative:
                    // hence the floors.
                    let (a, b, u) = (1.0 - veg_a, 1.0 - veg_b, 1.0 - veg_u);
                    let solo_a = (u - b).max(0.0);
                    let solo_b = (u - a).max(0.0);
                    let entrambi = (a + b - u).max(0.0);
                    // Subtracted term by term and not as `tolta`, so that the
                    // published field keeps the bits of 0.3.0.
                    *cielo = (*cielo
                        - solo_a * (1.0 - psi_a)
                        - solo_b * (1.0 - psi_b)
                        - entrambi * (1.0 - psi_a * psi_b))
                        .clamp(0.0, 1.0);
                    *tolta = solo_a * (1.0 - psi_a)
                        + solo_b * (1.0 - psi_b)
                        + entrambi * (1.0 - psi_a * psi_b);
                });
            Ok(dalla_passata(esito, con_le_chiome, tolta, conserva_matrici))
        }
        // The difference between three fields tells two layers apart and no
        // more. Summing the deductions instead would count twice the sky two
        // layers share, without saying so. The Derivazione produces two layers
        // at most, so no Progetto gets here.
        _ => Err(MotoreError::TroppiStratiDiChioma {
            strati: strati.len(),
        }),
    }
}

/// The pass over the Chiome riunite, or the one pass without canopy, laid out
/// as [`PassataDelCielo`].
fn dalla_passata(
    esito: SvfIntermediate,
    con_le_chiome: Raster,
    detrazione: Raster,
    conserva_matrici: bool,
) -> PassataDelCielo {
    let volta_coperta = esito.svf_veg.mapv(|visibile| 1.0 - visibile);
    let matrici = conserva_matrici.then(|| MatriciDOmbra {
        edifici: esito.bldg_sh_matrix,
        chiome: esito.veg_sh_matrix,
        chiome_davanti_agli_edifici: esito.veg_blocks_bldg_sh_matrix,
    });
    PassataDelCielo {
        sky_view_factor: SkyViewFactor {
            senza_chiome: esito.svf,
            con_le_chiome,
        },
        direzionali: Direzionali {
            svf_n: esito.svf_n,
            svf_e: esito.svf_e,
            svf_s: esito.svf_s,
            svf_w: esito.svf_w,
            svf_veg: esito.svf_veg,
            svf_veg_n: esito.svf_veg_n,
            svf_veg_e: esito.svf_veg_e,
            svf_veg_s: esito.svf_veg_s,
            svf_veg_w: esito.svf_veg_w,
            svf_aveg: esito.svf_veg_blocks_bldg_sh,
            svf_aveg_n: esito.svf_veg_blocks_bldg_sh_n,
            svf_aveg_e: esito.svf_veg_blocks_bldg_sh_e,
            svf_aveg_s: esito.svf_veg_blocks_bldg_sh_s,
            svf_aveg_w: esito.svf_veg_blocks_bldg_sh_w,
        },
        matrici,
        detrazione,
        volta_coperta,
    }
}

/// The sky one canopy layer takes away: nothing where it blocks nothing, and
/// what it blocks weighted by how little it lets through.
///
/// `svf - (1 - svf_veg) * (1 - psi)` is upstream's own formula, in
/// `pysrc/solweig/components/svf_resolution.py`; this is the term it subtracts.
/// `svf_veg` comes back already cleared of the sky the buildings were blocking,
/// so the two deductions do not overlap.
fn detrazione(svf_veg: &Raster, trasmissivita: f32) -> Raster {
    svf_veg.mapv(|visibile| (1.0 - visibile) * (1.0 - trasmissivita))
}

/// The walls of a Scenario as the step reads them: their height above the
/// ground, and their aspect in degrees, which upstream's `wall_aspect` computes
/// or, where its filter does not decide, [`muri`].
#[derive(Debug, Clone)]
pub struct Muri {
    pub altezza: Raster,
    pub orientamento_gradi: Raster,
}

/// The ground properties of every cell, upstream's `PropertyViews`.
#[derive(Debug, Clone)]
pub struct ProprietaDelSuolo {
    pub albedo: Raster,
    pub emissivita: Raster,
    pub tgk: Raster,
    pub tstart: Raster,
    pub tmaxlst: Raster,
}

/// The thermal state one Ora hands to the next, upstream's `ThermalStateViews`.
#[derive(Debug, Clone)]
pub struct StatoTermico {
    pub firstdaytime: i32,
    pub timeadd: f32,
    pub timestep_dec: f32,
    pub tgmap1: Raster,
    pub tgmap1_e: Raster,
    pub tgmap1_s: Raster,
    pub tgmap1_w: Raster,
    pub tgmap1_n: Raster,
    pub tgout1: Raster,
}

/// What one Ora of the fused step yields.
#[derive(Debug, Clone)]
pub struct UscitaDellOra {
    pub temperatura_media_radiante: Raster,
    /// The step's own lit fraction, 1 in the sun.
    pub illuminata: Raster,
    pub k_giu: Raster,
    pub k_su: Raster,
    pub l_giu: Raster,
    pub l_su: Raster,
    /// `timeadd` and the six rasters from the step; `firstdaytime` and
    /// `timestep_dec` carried from the input, since the step does not return
    /// them (upstream `rust/src/pipeline.rs:249-267`). Updating them is not
    /// this module's work.
    pub stato: StatoTermico,
}

/// What one Scenario hands to the step, the same for every Ora.
pub struct IngressiDelloScenario<'a> {
    pub modello_di_superficie: &'a Raster,
    pub passo_m: f64,
    pub strati: &'a [StratoDiChioma],
    /// Building heights above the terrain, > 0 under an Edificio: the
    /// `costruite` of `src/corsa.rs`. The Motore turns it into upstream's
    /// mask, 1 on ground.
    pub costruite: &'a Raster,
    pub muri: &'a Muri,
    pub cielo: &'a PassataDelCielo,
    pub svfalfa: &'a Raster,
    pub suolo: &'a ProprietaDelSuolo,
    pub trasmissivita_verso_il_cielo: &'a Raster,
    pub persona: HumanScalars,
    pub anisotropo: bool,
}

/// The wall material of upstream's defaults, `pysrc/solweig/computation.py:323-327`
/// at the pin; `pysrc/solweig/data/default_materials.json` repeats them under
/// `Walls`.
pub const ALBEDO_DEI_MURI: f32 = 0.20;
pub const EMISSIVITA_DEI_MURI: f32 = 0.90;
pub const TGK_DEI_MURI: f32 = 0.37;
pub const TSTART_DEI_MURI: f32 = -3.41;
pub const TMAXLST_DEI_MURI: f32 = 15.0;

/// Upstream's default reach of a shadow, `pysrc/solweig/computation.py:410` and
/// `pysrc/solweig/models/config.py:89` at the pin. Past the project's 200 m
/// ceiling, so on our domains it caps nothing.
const DISTANZA_MASSIMA_DELL_OMBRA_M: f32 = 1000.0;

/// One Scenario ready to step through its Ore: the inputs checked against the
/// surface model once, and what the step needs that no Ora changes.
pub struct PassoDelloScenario<'a> {
    ingressi: IngressiDelloScenario<'a>,
    config: ConfigScalars,
    edifici: Raster,
    valida: Array2<u8>,
    gvf: GvfGeometryCache,
    riunite: Option<ChiomeRiunite>,
    cespugli: Raster,
}

impl<'a> PassoDelloScenario<'a> {
    /// Checks every raster against the surface model and builds what the step
    /// reuses: the configuration, the building mask, the Chiome riunite and
    /// the ground view factor geometry.
    ///
    /// # Errors
    ///
    /// When a raster or a canopy layer does not have the surface model's
    /// shape, naming it, and when the anisotropic sky is asked for and the sky
    /// pass kept no shadow matrices.
    pub fn nuovo(ingressi: IngressiDelloScenario<'a>) -> Result<Self, MotoreError> {
        let forma = ingressi.modello_di_superficie.dim();
        let cielo = ingressi.cielo;
        let d = &cielo.direzionali;
        let suolo = ingressi.suolo;
        [
            (RasterDelPasso::Costruite, ingressi.costruite),
            (RasterDelPasso::MuriAltezza, &ingressi.muri.altezza),
            (
                RasterDelPasso::MuriOrientamentoGradi,
                &ingressi.muri.orientamento_gradi,
            ),
            (RasterDelPasso::Svfalfa, ingressi.svfalfa),
            (RasterDelPasso::SuoloAlbedo, &suolo.albedo),
            (RasterDelPasso::SuoloEmissivita, &suolo.emissivita),
            (RasterDelPasso::SuoloTgk, &suolo.tgk),
            (RasterDelPasso::SuoloTstart, &suolo.tstart),
            (RasterDelPasso::SuoloTmaxlst, &suolo.tmaxlst),
            (
                RasterDelPasso::TrasmissivitaVersoIlCielo,
                ingressi.trasmissivita_verso_il_cielo,
            ),
            (
                RasterDelPasso::SvfSenzaChiome,
                &cielo.sky_view_factor.senza_chiome,
            ),
            (
                RasterDelPasso::SvfConLeChiome,
                &cielo.sky_view_factor.con_le_chiome,
            ),
            (RasterDelPasso::SvfN, &d.svf_n),
            (RasterDelPasso::SvfE, &d.svf_e),
            (RasterDelPasso::SvfS, &d.svf_s),
            (RasterDelPasso::SvfW, &d.svf_w),
            (RasterDelPasso::SvfVeg, &d.svf_veg),
            (RasterDelPasso::SvfVegN, &d.svf_veg_n),
            (RasterDelPasso::SvfVegE, &d.svf_veg_e),
            (RasterDelPasso::SvfVegS, &d.svf_veg_s),
            (RasterDelPasso::SvfVegW, &d.svf_veg_w),
            (RasterDelPasso::SvfAveg, &d.svf_aveg),
            (RasterDelPasso::SvfAvegN, &d.svf_aveg_n),
            (RasterDelPasso::SvfAvegE, &d.svf_aveg_e),
            (RasterDelPasso::SvfAvegS, &d.svf_aveg_s),
            (RasterDelPasso::SvfAvegW, &d.svf_aveg_w),
        ]
        .into_iter()
        .chain(ingressi.strati.iter().flat_map(|strato| {
            [
                (
                    RasterDelPasso::ChiomeDelloStrato(strato.nome),
                    &strato.chiome,
                ),
                (
                    RasterDelPasso::ZonaTroncoDelloStrato(strato.nome),
                    &strato.zona_tronco,
                ),
            ]
        }))
        .try_for_each(|(nome, raster)| stessa_forma(nome, raster, forma))?;

        if ingressi.anisotropo && cielo.matrici.is_none() {
            return Err(MotoreError::AnisotropoSenzaMatrici);
        }

        let edifici = maschera_degli_edifici(ingressi.costruite);
        let passo_m = ingressi.passo_m as f32;
        // Upstream `rust/src/pipeline.rs:415-416` at the pin, inside the
        // pyfunction `precompute_gvf_cache` that the extraction leaves out.
        // The cap on the second radius is ours: the kernel stops it at the long
        // side of the Griglia, and panics on a step past the short one. Along a
        // side the last step lands one cell before the radius, hence the short
        // side plus one. The cap holds in every direction: the farther ground
        // along the long side is left out too.
        // The first radius stays at 1 m. Where the second ends up with fewer
        // cells, the ground weighs too little and by day Tmrt comes out low, by
        // several degrees on 2 × 30 cells of 0.1 m.
        let altezza = ingressi.persona.height;
        let lato_corto = forma.0.min(forma.1) as f32;
        let (first_ht, second_ht) = (
            altezza.round().max(1.0),
            (altezza * 20.0).min((lato_corto + 1.0) * passo_m),
        );
        let gvf = pool_a_un_thread().install(|| {
            precompute_gvf_geometry_cpu(
                edifici.view(),
                ingressi.muri.orientamento_gradi.view(),
                ingressi.muri.altezza.view(),
                suolo.albedo.view(),
                passo_m,
                first_ht,
                second_ht,
                ALBEDO_DEI_MURI,
            )
        });
        let config = ConfigScalars {
            pixel_size: passo_m,
            max_height: rilievo(ingressi.modello_di_superficie, ingressi.strati),
            albedo_wall: ALBEDO_DEI_MURI,
            emis_wall: EMISSIVITA_DEI_MURI,
            tgk_wall: TGK_DEI_MURI,
            tstart_wall: TSTART_DEI_MURI,
            tmaxlst_wall: TMAXLST_DEI_MURI,
            use_veg: !ingressi.strati.is_empty(),
            has_walls: true,
            use_anisotropic: ingressi.anisotropo,
            max_shadow_distance_m: DISTANZA_MASSIMA_DELL_OMBRA_M,
        };
        Ok(Self {
            valida: ingressi
                .modello_di_superficie
                .mapv(|quota| u8::from(quota.is_finite())),
            riunite: ChiomeRiunite::da_strati(ingressi.strati),
            // Zeros for the reason `ombre` gives: OMBRA has no Cespuglio.
            cespugli: Raster::zeros(forma),
            ingressi,
            config,
            edifici,
            gvf,
        })
    }

    /// One Ora of the fused step, on one thread.
    ///
    /// `meteo.patch_option` is not read: the step gets `PATCH_DEL_CIELO`,
    /// the option of the pass that produced the shadow matrices.
    ///
    /// # Errors
    ///
    /// When `trasmissivita_lungo_il_raggio` or a raster of `stato` does not
    /// have the surface model's shape, and with whatever the step refuses,
    /// unchanged.
    pub fn ora(
        &self,
        meteo: &WeatherScalars,
        trasmissivita_lungo_il_raggio: &Raster,
        stato: &StatoTermico,
    ) -> Result<UscitaDellOra, MotoreError> {
        let i = &self.ingressi;
        let forma = i.modello_di_superficie.dim();
        // Inside the copy a (1, 1) or (1, cols) beam raster broadcasts at the
        // beam expression without complaint.
        [
            (
                RasterDelPasso::TrasmissivitaLungoIlRaggio,
                trasmissivita_lungo_il_raggio,
            ),
            (RasterDelPasso::StatoTgmap1, &stato.tgmap1),
            (RasterDelPasso::StatoTgmap1E, &stato.tgmap1_e),
            (RasterDelPasso::StatoTgmap1S, &stato.tgmap1_s),
            (RasterDelPasso::StatoTgmap1W, &stato.tgmap1_w),
            (RasterDelPasso::StatoTgmap1N, &stato.tgmap1_n),
            (RasterDelPasso::StatoTgout1, &stato.tgout1),
        ]
        .into_iter()
        .try_for_each(|(nome, raster)| stessa_forma(nome, raster, forma))?;

        let meteo = WeatherScalars {
            patch_option: i32::from(PATCH_DEL_CIELO),
            ..meteo.clone()
        };
        let cielo = i.cielo;
        let d = &cielo.direzionali;
        let matrici = cielo.matrici.as_ref();
        let ingressi = TimestepInputs {
            weather: &meteo,
            human: &i.persona,
            config: &self.config,
            gvf_cache: Some(&self.gvf),
            surface: SurfaceViews {
                dsm: i.modello_di_superficie.view(),
                cdsm: self.riunite.as_ref().map(|r| r.chiome.view()),
                tdsm: self.riunite.as_ref().map(|r| r.zona_tronco.view()),
                bush: self.riunite.as_ref().map(|_| self.cespugli.view()),
                wall_ht: Some(i.muri.altezza.view()),
                wall_asp: Some(i.muri.orientamento_gradi.view()),
            },
            svf: SvfViews {
                svf: cielo.sky_view_factor.senza_chiome.view(),
                svf_n: d.svf_n.view(),
                svf_e: d.svf_e.view(),
                svf_s: d.svf_s.view(),
                svf_w: d.svf_w.view(),
                svf_veg: d.svf_veg.view(),
                svf_veg_n: d.svf_veg_n.view(),
                svf_veg_e: d.svf_veg_e.view(),
                svf_veg_s: d.svf_veg_s.view(),
                svf_veg_w: d.svf_veg_w.view(),
                svf_aveg: d.svf_aveg.view(),
                svf_aveg_n: d.svf_aveg_n.view(),
                svf_aveg_e: d.svf_aveg_e.view(),
                svf_aveg_s: d.svf_aveg_s.view(),
                svf_aveg_w: d.svf_aveg_w.view(),
                svfbuveg: cielo.sky_view_factor.con_le_chiome.view(),
                svfalfa: i.svfalfa.view(),
            },
            properties: PropertyViews {
                alb_grid: i.suolo.albedo.view(),
                emis_grid: i.suolo.emissivita.view(),
                tgk_grid: i.suolo.tgk.view(),
                tstart_grid: i.suolo.tstart.view(),
                tmaxlst_grid: i.suolo.tmaxlst.view(),
            },
            buildings: self.edifici.view(),
            lc_grid: None,
            shmat: matrici.map(|m| m.edifici.view()),
            vegshmat: matrici.map(|m| m.chiome.view()),
            vbshmat: matrici.map(|m| m.chiome_davanti_agli_edifici.view()),
            trasmissivita_raggio: trasmissivita_lungo_il_raggio.view(),
            trasmissivita_cielo: i.trasmissivita_verso_il_cielo.view(),
            state: ThermalStateViews {
                firstdaytime: stato.firstdaytime,
                timeadd: stato.timeadd,
                timestep_dec: stato.timestep_dec,
                tgmap1: stato.tgmap1.view(),
                tgmap1_e: stato.tgmap1_e.view(),
                tgmap1_s: stato.tgmap1_s.view(),
                tgmap1_w: stato.tgmap1_w.view(),
                tgmap1_n: stato.tgmap1_n.view(),
                tgout1: stato.tgout1.view(),
            },
            ground_scheme: None,
            valid_mask: self.valida.view(),
            output_mask: OUT_ALL,
        };
        let esito = pool_a_un_thread()
            .install(|| compute_timestep_rust(&ingressi))
            .map_err(MotoreError::Passo)?;
        let (Some(illuminata), Some(k_giu), Some(k_su), Some(l_giu), Some(l_su)) =
            (esito.shadow, esito.kdown, esito.kup, esito.ldown, esito.lup)
        else {
            return Err(MotoreError::CampoMancante);
        };
        Ok(UscitaDellOra {
            temperatura_media_radiante: esito.tmrt,
            illuminata,
            k_giu,
            k_su,
            l_giu,
            l_su,
            stato: StatoTermico {
                firstdaytime: stato.firstdaytime,
                timeadd: esito.timeadd,
                timestep_dec: stato.timestep_dec,
                tgmap1: esito.tgmap1,
                tgmap1_e: esito.tgmap1_e,
                tgmap1_s: esito.tgmap1_s,
                tgmap1_w: esito.tgmap1_w,
                tgmap1_n: esito.tgmap1_n,
                tgout1: esito.tgout1,
            },
        })
    }
}

fn stessa_forma(
    raster: RasterDelPasso,
    valore: &Raster,
    forma: (usize, usize),
) -> Result<(), MotoreError> {
    if valore.dim() == forma {
        return Ok(());
    }
    Err(MotoreError::FormaDiversa {
        raster,
        trovata: valore.dim(),
        attesa: forma,
    })
}

/// Upstream's `buildings`: 1 on the ground and 0 under an Edificio
/// (`rust/src/pipeline_inputs.rs:107` at the pin), the reverse of what the name
/// suggests. A cell with no height to read is ground.
fn maschera_degli_edifici(costruite: &Raster) -> Raster {
    costruite.mapv(|altezza| if altezza > 0.0 { 0.0 } else { 1.0 })
}

/// The kernel parallelises its own inner loops with `rayon`, and on a domain
/// this size the fork-join costs far more than the arithmetic it splits.
///
/// Measured on the reference case, 50x50 cells, one call to [`ombre`]: 35.94 ms
/// with rayon's default pool against 0.39 ms on a single thread with the sun at
/// 45 degrees, and 144.78 ms against 1.49 ms with the sun at 5. A reviewer
/// measured 500x500 at 48.2 ms against 3.8 ms, so the break-even sits well above
/// the 100x100 ceiling this project works to: there is no size we run at where
/// the threads pay for themselves.
///
/// Built once and kept, because building it per call would put back exactly the
/// cost this removes.
fn pool_a_un_thread() -> &'static rayon::ThreadPool {
    static POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();
    POOL.get_or_init(|| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .expect("un pool rayon da un thread")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_maschera_degli_edifici_ha_il_verso_di_monte() {
        let costruite = ndarray::array![[6.0, 0.0, f32::NAN]];
        let maschera = maschera_degli_edifici(&costruite);
        assert_eq!(maschera, ndarray::array![[0.0, 1.0, 1.0]]);
    }

    #[test]
    fn il_rilievo_di_un_modello_tutto_nan_e_zero_come_a_monte() {
        // solweig@41840b7 pysrc/solweig/models/surface.py:257-258
        let nan = Raster::from_elem((3, 3), f32::NAN);
        assert_eq!(rilievo(&nan, &[]), 0.0);
    }
}
