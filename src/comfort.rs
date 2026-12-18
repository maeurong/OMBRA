//! UTCI: the comfort index, and the range outside which it is an extrapolation.
//!
//! The polynomial itself is not written here. It is the sixth-order fit of
//! Bröde et al., vendored in `vendor/solweig/src/utci.rs` and reused verbatim,
//! for the reason the [choice of index](https://github.com/maeurong/OMBRA/issues/3)
//! gives: UTCI has **one** authoritative polynomial, which is what makes a
//! number produced by OMBRA comparable with a number produced by anything
//! else. Two hundred and ten coefficients retyped would be two hundred and ten
//! chances to produce an index that is nobody's.
//!
//! What this module adds is the part the polynomial cannot state about itself.

use crate::derivazione::Raster;
use serde::Serialize;

/// UTCI, in degrees Celsius, from the air temperature, the relative humidity,
/// the mean radiant temperature and the wind at ten metres.
///
/// The value comes back for any physical input: it is a polynomial and it
/// evaluates everywhere. Whether it *means* anything is
/// [`estrapolata`]'s answer, and the two are kept apart on purpose —
/// a function that returned a sentinel for an input outside the fit would put
/// a magic number into a raster, which is the mistake the weather reader
/// refuses to make with 9999 W/m2.
///
/// One sentinel does survive from upstream: an argument at or below -999
/// returns -999, which is how the reference implementation marks an input it
/// will not evaluate. Nothing in OMBRA can produce such an argument — a
/// missing weather value is `None` and never a number — and
/// [`estrapolata`] reports it as outside the fit, but the behaviour is
/// pinned by a test rather than assumed away.
pub fn utci(
    temperatura_c: f64,
    umidita_relativa: f64,
    temperatura_media_radiante_c: f64,
    vento_ms: f64,
) -> f64 {
    f64::from(solweig_vendorato::utci::utci_single(
        temperatura_c as f32,
        umidita_relativa as f32,
        temperatura_media_radiante_c as f32,
        vento_ms as f32,
    ))
}

/// The bounds the polynomial was fitted inside, from Bröde et al. (2012).
///
/// Air temperature, the difference between mean radiant temperature and air
/// temperature, and the wind at ten metres. The humidity enters as a vapour
/// pressure, capped at 5 kPa, which at these temperatures is only reachable
/// above about 33 degrees.
const TEMPERATURA_C: (f64, f64) = (-50.0, 50.0);
const SCARTO_RADIANTE_K: (f64, f64) = (-30.0, 70.0);
const VENTO_MS: (f64, f64) = (0.5, 17.0);

/// The bound of the fit an input falls outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiteSuperato {
    TemperaturaDellAria,
    ScartoRadiante,
    Vento,
}

/// Which bound of the fit the inputs fall outside, or `None` when they are
/// inside it.
///
/// **Nothing is clamped.** The common remedy for a wind below half a metre per
/// second is to raise it to half a metre per second, and it is the remedy that
/// makes a still summer courtyard — the case a mitigation study is *about* —
/// come back cooler than it is, without leaving a trace. Here the value is
/// computed on the wind that was measured, and the Giornale will say how many
/// hours stood outside the fit.
///
/// A NaN input is "no value" and returns `None`: a missing wind is not an
/// extrapolation.
pub fn estrapolata(
    temperatura_c: f64,
    temperatura_media_radiante_c: f64,
    vento_ms: f64,
) -> Option<LimiteSuperato> {
    if temperatura_c.is_nan() || temperatura_media_radiante_c.is_nan() || vento_ms.is_nan() {
        return None;
    }
    if !(TEMPERATURA_C.0..=TEMPERATURA_C.1).contains(&temperatura_c) {
        return Some(LimiteSuperato::TemperaturaDellAria);
    }
    let scarto = temperatura_media_radiante_c - temperatura_c;
    if !(SCARTO_RADIANTE_K.0..=SCARTO_RADIANTE_K.1).contains(&scarto) {
        return Some(LimiteSuperato::ScartoRadiante);
    }
    if !(VENTO_MS.0..=VENTO_MS.1).contains(&vento_ms) {
        return Some(LimiteSuperato::Vento);
    }
    None
}

/// The ten Categorie di stress UTCI is read in, from Bröde et al. (2012), from
/// the hottest to the coldest.
///
/// A number without its Categoria is a number a reader has to look up, and the
/// Categorie are what a mitigation study actually argues about: moving a
/// courtyard out of *forte stress da caldo* is the claim, not moving it by
/// 2,3 gradi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CategoriaDiStress {
    CaldoEstremo,
    CaldoMoltoForte,
    CaldoForte,
    CaldoModerato,
    Nessuno,
    FreddoLeggero,
    FreddoModerato,
    FreddoForte,
    FreddoMoltoForte,
    FreddoEstremo,
}

/// The lower bound of each Categoria but the coldest, hottest first. The bound
/// is **excluded**: a UTCI of exactly 46 is `CaldoMoltoForte`, and 46,01 is
/// `CaldoEstremo`. It is the single source of the thresholds, and the one the
/// Giornale will report.
pub const SOGLIE_DELLE_CATEGORIE: [(CategoriaDiStress, f64); 9] = [
    (CategoriaDiStress::CaldoEstremo, 46.0),
    (CategoriaDiStress::CaldoMoltoForte, 38.0),
    (CategoriaDiStress::CaldoForte, 32.0),
    (CategoriaDiStress::CaldoModerato, 26.0),
    (CategoriaDiStress::Nessuno, 9.0),
    (CategoriaDiStress::FreddoLeggero, 0.0),
    (CategoriaDiStress::FreddoModerato, -13.0),
    (CategoriaDiStress::FreddoForte, -27.0),
    (CategoriaDiStress::FreddoMoltoForte, -40.0),
];

/// The Categoria di stress of a UTCI value. A NaN falls to the coldest, as the
/// comparisons are all false: the callers in the Corsa will keep NaN out
/// before asking.
pub fn categoria_di_stress(utci_c: f64) -> CategoriaDiStress {
    SOGLIE_DELLE_CATEGORIE
        .iter()
        .find(|(_, minimo)| utci_c > *minimo)
        .map_or(CategoriaDiStress::FreddoEstremo, |(categoria, _)| {
            *categoria
        })
}

/// UTCI over a whole field of mean radiant temperature, with the air
/// temperature, humidity and wind of one hour.
///
/// The three meteorological values are uniform over the Griglia, as the
/// [seam between the providers](https://github.com/maeurong/OMBRA/issues/10)
/// prescribes: today they come from one weather file for the whole domain, and
/// the day one of them becomes a field per cell, this signature is the one that
/// changes.
pub fn utci_sul_campo(
    temperatura_media_radiante: &Raster,
    temperatura_c: f64,
    umidita_relativa: f64,
    vento_ms: f64,
) -> Raster {
    temperatura_media_radiante
        .mapv(|tmrt| utci(temperatura_c, umidita_relativa, f64::from(tmrt), vento_ms) as f32)
}
