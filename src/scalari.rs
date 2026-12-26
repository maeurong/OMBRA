//! The weather scalars of one Ora: what upstream's Python layer computes between
//! an EPW record and the fused step, ported in `f64` and cut to `f32` where the
//! step takes them (`WeatherScalars`), and checked against the wheel at the pin
//! (`tests/scalari.rs`).
//!
//! Only the branch with measured radiation is ported, because an EPW always
//! carries the direct normal and diffuse horizontal radiations
//! (`solweig@41840b7 pysrc/solweig/models/weather.py:494-495`): the diffuse of
//! the Ora is the file's, even with the sun below the horizon at the centre of
//! the Ora (decision of Mario, 2026-11-23). The direct is the file's only with
//! the sun above the horizon at the centre of the Ora, and 0 at 0 degrees or
//! below: for the direct, the decision on maeurong/OMBRA#70 supersedes the one
//! of 2026-11-23, because the step multiplies it by the sine of the altitude
//! without a guard and returns negative K↓ and K↑. Upstream passes it through,
//! so here OMBRA departs from it. The other branch, that splits the global
//! radiation with the Reindl model, is not ported.
//!
//! `U:` is `umep-solweig@ff5bc5c src/umep_solweig/util/SEBESOLWEIGCommonFiles`;
//! the files in it that this module ports diverge from upstream's, and each
//! divergence is noted where the code takes the upstream side.
//!
//! **A value the file declares missing should not get here.** The Corsa stops
//! first (`corsa::record_delle_ore`). If one arrives anyway it
//! becomes NaN and not a default (upstream fills 20 degrees, 50 per cent,
//! 0 W/m2 and 1013.25 hPa, `weather.py:488-493`), and what follows from the NaN
//! is not uniform:
//!
//! - a missing air temperature, humidity, direct radiation with the sun above
//!   the horizon, or diffuse radiation leaves that field NaN in the
//!   `WeatherScalars`;
//! - a missing air temperature, humidity or pressure in an Ora with sun and
//!   global radiation turns the clearness index into infinity (the NaN rule of
//!   `clearnessindex_2013b.py:117-118`), which reads as a clear sky and is
//!   carried into the night;
//! - a missing global radiation makes the Ora a night one (`NaN > 0` is false):
//!   the clearness index is the one carried, and `rad_g0` is still computed.

use crate::dominio::Data;
use crate::meteo::{Epw, MeseGiornoOra, ValoriOrari};
use crate::motore::{WeatherScalars, PATCH_DEL_CIELO};
use crate::sole::{self, giorni_dopo, Luogo, PosizioneSolare};
use std::f64::consts::PI;

// solweig@41840b7 pysrc/solweig/constants.py:28 (Crawford and Duchon, 1999)
const COSTANTE_SOLARE: f64 = 1370.0;

/// The clearness index carried into the night, and where it came from.
///
/// Upstream carries the index of the last Ora with the sun above the horizon and
/// a global radiation above zero into the Ore that follow
/// (`solweig@41840b7 pysrc/solweig/timeseries.py:138-143`), because the cloud
/// correction of the downwelling longwave reads it at night.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClearnessPortato {
    pub valore: f64,
    /// The record it was computed from. `None` is the 1.0 fallback, where no
    /// such record exists.
    pub da: Option<MeseGiornoOra>,
}

/// Where the series starts upstream: index 1.0, no record
/// (`timeseries.py:138`).
const SENZA_SERA: ClearnessPortato = ClearnessPortato {
    valore: 1.0,
    da: None,
};

/// The date a record of the Ora `ora` (from zero, counted from `inizio`) is
/// labelled with. Hour 24 of an EPW is midnight of the day after
/// (`solweig@41840b7 pysrc/solweig/io_epw.py:376-378`): `jday`, `dectime` and
/// `altmax` come from that date, and so must the `altmax` the caller passes.
pub fn data_dell_etichetta(inizio: Data, ora: u32) -> Option<Data> {
    giorni_dopo(inizio, ora.saturating_add(1) / 24)
}

// solweig@41840b7 pysrc/solweig/physics/sun_distance.py:6-13. U:src/umep_solweig/util/
// SEBESOLWEIGCommonFiles/sun_distance.py:5-21 is the same with `np.dot(c, x)` for `c * x`,
// the same number for a scalar.
fn sun_distance(jday: u32) -> f64 {
    let b = 2.0 * PI * f64::from(jday) / 365.0;
    (1.00011
        + 0.034221 * b.cos()
        + 0.001280 * b.sin()
        + 0.000719 * (2.0 * b).cos()
        + 0.000077 * (2.0 * b).sin())
    .sqrt()
}

/// Sunrise, in decimal hours.
// solweig@41840b7 pysrc/solweig/physics/daylen.py:6-35. U:src/umep_solweig/functions/
// SOLWEIGpython/daylen.py:4-22 is the same expressions.
fn daylen_snup(doy: u32, latitudine: f64) -> f64 {
    let rad = PI / 180.0;
    let dec = -23.45 * (2.0 * PI * (f64::from(doy) + 10.0) / 365.0).cos();
    let soc = ((rad * dec).tan() * (rad * latitudine).tan()).clamp(-1.0, 1.0);
    let dayl = 12.0 + 24.0 * soc.asin() / PI;
    12.0 - dayl / 2.0
}

/// `(I0, CI, Kt)` of upstream's `clearnessindex_2013b`: `zen` in radians,
/// `rh` as a fraction, `p` in hPa or -999 for the standard 1013.
///
/// The index is infinite with the sun under 0.01 degrees or `I0 == 0`, and NaN
/// becomes infinite too.
// solweig@41840b7 pysrc/solweig/physics/clearnessindex_2013b.py:11-118.
// U:clearnessindex_2013b.py diverges: it multiplies the pressure by 10 (`:22-25`),
// has neither the guard on `RH` nor the early return under the horizon, and picks
// the coefficients by the signed latitude (`:37-53`) where this takes the
// absolute value as S: does (`clearnessindex_2013b.py:55`).
fn clearnessindex_2013b(
    zen: f64,
    jday: u32,
    ta: f64,
    rh: f64,
    rad_g: f64,
    latitudine: f64,
    pressione_hpa: f64,
) -> (f64, f64, f64) {
    const SOTTO_L_ORIZZONTE: (f64, f64, f64) = (0.0, f64::INFINITY, 0.0);
    // :34
    let p = if pressione_hpa == -999.0 {
        1013.0
    } else {
        pressione_hpa
    };
    // :36-37
    let rh = if rh <= 0.0 { 0.01 } else { rh };
    // :43-45
    if 90.0 - zen / PI * 180.0 < 0.01 {
        return SOTTO_L_ORIZZONTE;
    }
    let d = sun_distance(jday); // :48
    let m = 35.0 * zen.cos() * (1224.0 * zen.cos().powi(2) + 1.0).powf(-1.0 / 2.0); // :49
    let trpg = 1.021 - 0.084 * (m * (0.000949 * p + 0.051)).powf(0.5); // :50-52
                                                                       // :55-73
    let abs_latitudine = latitudine.abs();
    let coefficienti = if abs_latitudine < 10.0 {
        [3.37, 2.85, 2.80, 2.64]
    } else if abs_latitudine < 20.0 {
        [2.99, 3.02, 2.70, 2.93]
    } else if abs_latitudine < 30.0 {
        [3.60, 3.00, 2.98, 2.93]
    } else if abs_latitudine < 40.0 {
        [3.04, 3.11, 2.92, 2.94]
    } else if abs_latitudine < 50.0 {
        [2.70, 2.95, 2.77, 2.71]
    } else if abs_latitudine < 60.0 {
        [2.52, 3.07, 2.67, 2.93]
    } else if abs_latitudine < 70.0 {
        [1.76, 2.69, 2.61, 2.61]
    } else if abs_latitudine < 80.0 {
        [1.60, 1.67, 2.24, 2.63]
    } else {
        [1.11, 1.44, 1.94, 2.02]
    };
    // :75-83
    let g: f64 = if !(61..=335).contains(&jday) {
        coefficienti[0]
    } else if jday <= 152 {
        coefficienti[1]
    } else if jday <= 244 {
        coefficienti[2]
    } else {
        coefficienti[3]
    };
    // :85-87: dewpoint
    let (a2, b2) = (17.27, 237.7);
    let td =
        (b2 * (((a2 * ta) / (b2 + ta)) + rh.ln())) / (a2 - (((a2 * ta) / (b2 + ta)) + rh.ln()));
    let td = (td * 1.8) + 32.0; // :88
    let u = (0.1133 - (g + 1.0).ln() + 0.0393 * td).exp(); // :89
    let tw = 1.0 - 0.077 * (u * m).powf(0.3); // :90
    let tar = 0.935_f64.powf(m); // :91
    let i0 = COSTANTE_SOLARE * zen.cos() * trpg * tw * d * tar; // :93
    let i0 = if zen.abs() > PI / 2.0 { 0.0 } else { i0 }; // :94-95
    let log_arg = 90.0 - zen / PI * 180.0; // :102-103
    if log_arg < 0.01 {
        return SOTTO_L_ORIZZONTE; // :104-106
    }
    let corr = 0.1473 * log_arg.ln() + 0.3454; // :108
    if i0 == 0.0 {
        return SOTTO_L_ORIZZONTE; // :110-111
    }
    let ci_uncorr = rad_g / i0; // :113
    let ci = ci_uncorr + (1.0 - corr); // :114
    let i0et = COSTANTE_SOLARE * zen.cos() * d; // :115
    let kt = if i0et != 0.0 { rad_g / i0et } else { 0.0 }; // :116
    (i0, if ci.is_nan() { f64::INFINITY } else { ci }, kt) // :117-118
}

/// `(radI, radD)` of upstream's `diffusefraction`, Reindl et al. (1990), with
/// the air temperature and the humidity (per cent) both present.
///
/// The branch without them (`:21-27`) is not ported: the Ora has them.
// solweig@41840b7 pysrc/solweig/physics/diffusefraction.py:6-50. U:diffusefraction.py
// diverges at `:50`: no guard on a sine under 0.01.
fn diffusefraction(rad_g: f64, altitudine: f64, kt: f64, ta: f64, rh: f64) -> (f64, f64) {
    let alfa = altitudine * (PI / 180.0); // :19
    let rh = rh / 100.0; // :29
    let mut rad_d = if kt <= 0.3 {
        rad_g * (1.0 - 0.232 * kt + 0.0239 * alfa.sin() - 0.000682 * ta + 0.0195 * rh)
    } else if kt < 0.78 {
        rad_g * (1.329 - 1.716 * kt + 0.267 * alfa.sin() - 0.00357 * ta + 0.106 * rh)
    } else {
        rad_g * (0.426 * kt - 0.256 * alfa.sin() + 0.00349 * ta + 0.0734 * rh)
    }; // :30-35
    let sin_alfa = alfa.sin(); // :37
    let mut rad_i = if sin_alfa < 0.01 {
        0.0
    } else {
        (rad_g - rad_d) / sin_alfa
    }; // :38
    if rad_i < 0.0 {
        rad_i = 0.0; // :41-42
    }
    if altitudine < 1.0 && rad_i > rad_g {
        rad_i = rad_g; // :44-45
    }
    if rad_d > rad_g {
        rad_d = rad_g; // :47-48
    }
    (rad_i, rad_d)
}

/// The clearness index of a record of the measured branch, with the sun at
/// `zenit_gradi`: infinite when the sun is under 0.01 degrees.
// solweig@41840b7 pysrc/solweig/models/weather.py:241-251
fn clearness_misurato(
    zenit_gradi: f64,
    jday: u32,
    ta: f64,
    rh_percento: f64,
    globale: f64,
    latitudine: f64,
    pressione_hpa: f64,
) -> f64 {
    let (_, ci, _) = clearnessindex_2013b(
        zenit_gradi * (PI / 180.0),
        jday,
        ta,
        rh_percento / 100.0,
        globale,
        latitudine,
        pressione_hpa,
    );
    ci
}

/// Day for the carry: the sun above the horizon and a global radiation above
/// zero, which is not the same as the sun above the horizon alone.
// solweig@41840b7 pysrc/solweig/timeseries.py:140
fn e_giorno(altitudine: f64, globale: f64) -> bool {
    altitudine > 0.0 && globale > 0.0
}

/// The clearness index the first Ora of a Periodo carries when it begins at
/// night: the one of the last record before `inizio` with the sun above the
/// horizon and a global radiation above zero, read in the file.
///
/// Upstream starts its series at 1.0 (`solweig@41840b7 pysrc/solweig/timeseries.py:138`)
/// and OMBRA does not: a Periodo that begins at midnight would otherwise have a
/// night with no memory of the evening before, and the Corsa that comes after
/// it would not agree with one that covers both. The search runs back through
/// the file, and round the circle only if the file is a whole year
/// (`Epw::ore_prima_di`). Without such a record the value is 1.0 and `da` is
/// `None`; the Giornale says so (`[stato_termico]`, `ripiego`).
///
/// A record the file leaves without a value the index needs (air temperature,
/// humidity, global radiation or pressure) is not an evening: the search goes on
/// past it, and `da` names the record the value really comes from.
pub fn clearness_della_prima_notte(epw: &Epw, inizio: Data, luogo: &Luogo) -> ClearnessPortato {
    epw.ore_prima_di(inizio)
        .find_map(|r| {
            clearness_della_sera(r, inizio, luogo).map(|valore| ClearnessPortato {
                valore,
                da: Some(MeseGiornoOra {
                    mese: r.mese,
                    giorno: r.giorno,
                    ora: r.ora,
                }),
            })
        })
        .unwrap_or(SENZA_SERA)
}

/// The clearness index of a record before `inizio`, if it is a day record.
fn clearness_della_sera(r: &ValoriOrari, inizio: Data, luogo: &Luogo) -> Option<f64> {
    // A record that comes before `inizio` in the file but after it in the
    // calendar belongs to the year before.
    let anno = if (r.mese, r.giorno) > (inizio.mese, inizio.giorno) {
        inizio.anno - 1
    } else {
        inizio.anno
    };
    let data = Data {
        anno,
        mese: r.mese,
        giorno: r.giorno,
    };
    let sole = sole::posizione(
        data,
        f64::from(r.ora) - 0.5,
        luogo.fuso_ore,
        luogo.latitudine,
        luogo.longitudine,
        luogo.quota_m,
    )?;
    let globale = r.globale_orizzontale_wm2?;
    if !e_giorno(sole.altezza_gradi, globale) {
        return None;
    }
    let etichetta = if r.ora == 24 {
        giorni_dopo(data, 1)?
    } else {
        data
    };
    Some(clearness_misurato(
        90.0 - sole.altezza_gradi,
        etichetta.giorno_dell_anno()?,
        r.temperatura_c?,
        r.umidita_relativa?,
        globale,
        luogo.latitudine,
        r.pressione_hpa?,
    ))
}

/// The three values of an Ora that are cut to `f32` on their way into the
/// `WeatherScalars`, as computed in `f64`: exposed so the record can be compared
/// before the cut, where a gap of a rounding does not hide a wrong formula.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValoriInF64 {
    pub clearness_index: f64,
    pub rad_g0: f64,
    pub snup: f64,
}

/// `None` when the record is not the one of the Ora, or `inizio` is not a date.
fn controlla(record: &ValoriOrari, inizio: Data, ora: u32) -> Option<u32> {
    if record.ora != ora % 24 + 1 {
        return None;
    }
    data_dell_etichetta(inizio, ora)?.giorno_dell_anno()
}

/// What [`scalari_dell_ora`] computes in `f64` for the clearness index, `rad_g0`
/// and `snup`, and the clearness index the next Ora carries. Same arguments
/// minus `altmax_gradi`, same `None`.
pub fn valori_in_f64(
    record: &ValoriOrari,
    inizio: Data,
    ora: u32,
    luogo: &Luogo,
    sole: PosizioneSolare,
    portato: &ClearnessPortato,
) -> Option<(ValoriInF64, ClearnessPortato)> {
    let jday = controlla(record, inizio, ora)?;
    let manca = f64::NAN;
    let ta = record.temperatura_c.unwrap_or(manca);
    let rh = record.umidita_relativa.unwrap_or(manca);
    let globale = record.globale_orizzontale_wm2.unwrap_or(manca);
    let pressione = record.pressione_hpa.unwrap_or(manca);
    let altitudine = sole.altezza_gradi;
    let zenit = 90.0 - altitudine;

    // weather.py:241-258, and the carry at timeseries.py:139-143
    let (clearness_index, portato_dopo) = if e_giorno(altitudine, globale) {
        let ci = clearness_misurato(zenit, jday, ta, rh, globale, luogo.latitudine, pressione);
        (
            ci,
            ClearnessPortato {
                valore: ci,
                da: Some(MeseGiornoOra {
                    mese: record.mese,
                    giorno: record.giorno,
                    ora: record.ora,
                }),
            },
        )
    } else {
        (portato.valore, *portato)
    };

    // solweig@41840b7 pysrc/solweig/computation.py:340-364. The humidity enters
    // `clearnessindex_2013b` as a fraction (`:355`) and `diffusefraction` in
    // per cent (`:361`, which divides by 100 inside).
    let snup = daylen_snup(jday, luogo.latitudine); // :340
    let zen_rad = zenit * (PI / 180.0); // :342, :345
    let (i0, _, _) = clearnessindex_2013b(
        zen_rad,
        jday,
        ta,
        rh / 100.0,
        globale,
        luogo.latitudine,
        -999.0,
    ); // :351-359
    let rad_g0 = if i0 > 0.0 && altitudine > 0.0 {
        let (rad_i0, rad_d0) = diffusefraction(i0, altitudine, 1.0, ta, rh); // :361
        rad_i0 * (altitudine * PI / 180.0).sin() + rad_d0 // :362
    } else {
        0.0
    };
    Some((
        ValoriInF64 {
            clearness_index,
            rad_g0,
            snup,
        },
        portato_dopo,
    ))
}

/// Whether the direct of the record goes to zero before the step: the sun at
/// the centre of the Ora at or under the horizon (maeurong/OMBRA#70).
pub(crate) fn diretta_a_zero(sole: PosizioneSolare) -> bool {
    sole.altezza_gradi <= 0.0
}

/// The `WeatherScalars` of one Ora, and the clearness index the next one
/// carries.
///
/// `ora` counts from zero from the first Ora of the Periodo that starts on
/// `inizio`, and `record` is the EPW record of that Ora: record `ora + 1`,
/// counted from hour 1 of the first day. `sole` is the sun at the centre of
/// the Ora, its azimuth counted from the `y` axis of the Griglia as the step
/// wants it, and `altmax_gradi` the highest the sun gets on
/// [`data_dell_etichetta`], which is the day after for hour 24.
///
/// `psi` is not here: the step no longer takes it. `patch_option` is the
/// sky division the Motore uses, [`PATCH_DEL_CIELO`], because upstream sets it
/// from the shadow matrices (`solweig@41840b7 pysrc/solweig/computation.py:519`,
/// built with 2 at `pysrc/solweig/models/surface.py:1413`) and the record cannot
/// carry it.
///
/// `dectime` takes the minute as 0, because the Ora is labelled on the hour.
/// Upstream adds `minute / 60` (`computation.py:341`); its reader raises on
/// minute 60 and skips the record (`io_epw.py:374-380`, `:408`), while ours
/// accepts 0 and 60 and takes the hour from the hour field.
///
/// `None` when `inizio` is not a date or `record` is not the record of `ora`.
pub fn scalari_dell_ora(
    record: &ValoriOrari,
    inizio: Data,
    ora: u32,
    luogo: &Luogo,
    sole: PosizioneSolare,
    altmax_gradi: f64,
    portato: &ClearnessPortato,
) -> Option<(WeatherScalars, ClearnessPortato)> {
    let jday = controlla(record, inizio, ora)?;
    let (v, portato_dopo) = valori_in_f64(record, inizio, ora, luogo, sole, portato)?;
    let manca = f64::NAN;
    let altitudine = sole.altezza_gradi;
    let zenit = 90.0 - altitudine; // weather.py:191, computation.py:342
    let dectime = f64::from(ora.saturating_add(1) % 24) / 24.0; // computation.py:341
    let scalari = WeatherScalars {
        sun_azimuth: sole.azimut_gradi as f32,
        sun_altitude: altitudine as f32,
        sun_zenith: zenit as f32,
        ta: record.temperatura_c.unwrap_or(manca) as f32,
        rh: record.umidita_relativa.unwrap_or(manca) as f32,
        global_rad: record.globale_orizzontale_wm2.unwrap_or(manca) as f32,
        // With the sun at or under the horizon the step multiplies the direct by
        // a negative sine and returns negative shortwave (maeurong/OMBRA#70).
        direct_rad: if diretta_a_zero(sole) {
            0.0
        } else {
            record.diretta_normale_wm2.unwrap_or(manca) as f32
        },
        diffuse_rad: record.diffusa_orizzontale_wm2.unwrap_or(manca) as f32,
        altmax: altmax_gradi as f32,
        clearness_index: v.clearness_index as f32,
        dectime: dectime as f32,
        snup: v.snup as f32,
        rad_g0: v.rad_g0 as f32,
        zen_deg: zenit as f32,
        is_daytime: altitudine > 0.0, // computation.py:384
        jday: i32::try_from(jday).ok()?,
        patch_option: i32::from(PATCH_DEL_CIELO),
    };
    Some((scalari, portato_dopo))
}
