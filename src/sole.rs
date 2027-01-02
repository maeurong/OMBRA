//! Where the sun is: upstream's solar position algorithm, ported into OMBRA.
//!
//! The position is the SPA of Reda and Andreas (NREL/TP-560-34302) as upstream's
//! Python layer computes it, `solweig@41840b7 pysrc/solweig/physics/sun_position.py`,
//! ported function by function in `f64`, keeping each expression's operations
//! and their grouping, and checked against the wheel at the pin
//! (`tests/sole.rs`). Two departures: the periodic series are summed in
//! sequence where numpy's `np.sum` sums pairwise, and the whole port stays
//! within 1.3e-13 relative of the record on the zenith; and only the Gregorian
//! calendar is ported, so a year before 1583 has no position. The vendored
//! kernel only ever receives the two angles.
//!
//! Bare `:N-M` references point into that `sun_position.py`. `U:` ones point
//! into `umep-solweig@ff5bc5c src/umep_solweig/util/SEBESOLWEIGCommonFiles/sun_position.py`,
//! whose sixteen functions match upstream's by syntax tree except
//! `sun_topocentric_zenith_angle_calculate`, which takes the scalar out of a
//! one-element array with `[0]` (U:1205, U:1221): the same numbers. Python's
//! names are kept on purpose, so each line can be found upstream.
//!
//! The Verifica del Motore, in the Giornale, compares the shadow the Motore
//! casts with the angles the Motore was given: it verifies the direction of the
//! rows and the azimuth convention, and says nothing about whether the sun
//! itself is right. An error shared by the wheel and this port escapes both
//! that check and the record; only the NREL reference case in `tests/sole.rs`
//! catches it, and only above about 0.005 degrees.
//!
//! Azimuth is degrees clockwise, and [`posizione`] counts it from true north. A
//! Corsa subtracts the rotation of the Griglia from it, and from there on the
//! same [`PosizioneSolare`] carries the azimuth counted from the `y` axis of the
//! Griglia (ADR 0007).

use std::f64::consts::PI;

use crate::dominio::Data;

/// Where the sun of a Corsa is computed: what `posizione` and the weather
/// scalars take from the place.
#[derive(Debug, Clone, Copy)]
pub struct Luogo {
    pub latitudine: f64,
    pub longitudine: f64,
    pub fuso_ore: f64,
    pub quota_m: f64,
}

/// The date `giorni` days after `data`, or `None` when `data` is not a date.
pub fn giorni_dopo(data: Data, giorni: u32) -> Option<Data> {
    data.giorno_dell_anno()?;
    let (anno, mese, giorno) = data_del_giorno(giorni_dal_1970(data) + i64::from(giorni));
    Some(Data {
        anno: anno.try_into().ok()?,
        mese: mese.try_into().ok()?,
        giorno: giorno.try_into().ok()?,
    })
}

/// The two angles the Motore needs, and the only two anyone here asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PosizioneSolare {
    /// Degrees above the horizon, refraction included. Negative at night.
    pub altezza_gradi: f64,
    /// Degrees clockwise, 0 to 360. From true north as [`posizione`] gives it:
    /// 90 is east, 180 south, 270 west. From the `y` axis of the Griglia once the
    /// Corsa has subtracted its rotation.
    pub azimut_gradi: f64,
}

/// The sun over a place at a moment of the local clock.
///
/// `ora_locale_h` is the hour of the local clock, `fuso_ore` the offset of that
/// clock from UTC, longitude is positive east and `altitudine_m` is the height
/// of the observer above sea level. An hour past 24 is an hour of a later day:
/// it is carried into the calendar date before the Julian day, as upstream's
/// `datetime` does (`weather.py:173-181`), so the Julian day is summed from
/// the same terms.
///
/// `None` when the Data is not a date (it is deserialised from a file a user
/// may edit by hand), when a number is not finite, or when the instant falls
/// before 1583, where upstream switches to the Julian calendar.
pub fn posizione(
    data: Data,
    ora_locale_h: f64,
    fuso_ore: f64,
    latitudine_gradi: f64,
    longitudine_gradi: f64,
    altitudine_m: f64,
) -> Option<PosizioneSolare> {
    data.giorno_dell_anno()?;
    if !finiti(&[
        ora_locale_h,
        fuso_ore,
        latitudine_gradi,
        longitudine_gradi,
        altitudine_m,
    ]) {
        return None;
    }
    // Whole seconds, as the time dict upstream builds from a `datetime`.
    let secondi = (ora_locale_h * 3600.0).round() as i64;
    let (anno, mese, giorno) =
        data_del_giorno(giorni_dal_1970(data) + secondi.div_euclid(SECONDI_AL_GIORNO));
    if anno < PRIMO_ANNO_GREGORIANO {
        return None;
    }
    let giuliano = giorno_giuliano(
        anno,
        mese,
        giorno,
        secondi.rem_euclid(SECONDI_AL_GIORNO),
        fuso_ore,
    );
    let (zenit, azimut) = sun_position(giuliano, latitudine_gradi, longitudine_gradi, altitudine_m);
    // solweig@41840b7 pysrc/solweig/models/weather.py:191. umep-solweig
    // diverges: it lowers a zenith in (89, 90] to 89 and keeps both angles in
    // `f32` (U:…/SEBESOLWEIGCommonFiles/Solweig_v2015_metdata_noload.py:83-87).
    Some(PosizioneSolare {
        altezza_gradi: 90.0 - zenit,
        azimut_gradi: azimut,
    })
}

/// The highest the sun gets on `data`, never below zero: upstream's `altmax`,
/// sampled every 15 minutes from midnight of the local clock.
///
/// `None` in the cases `posizione` refuses: a Data that is not a date, a number
/// that is not finite, a year before 1583.
// solweig@41840b7 pysrc/solweig/models/weather.py:197-232, and the same loop in
// pysrc/solweig/timeseries.py:91-119. umep-solweig diverges: it starts at 10:15
// and climbs in 15-minute steps while the altitude grows, and keeps the value in
// `f32` (U:…/SEBESOLWEIGCommonFiles/Solweig_v2015_metdata_noload.py:53-69, :45).
// Its samples are a subset of these, so the maximum is the same, up to that
// `f32`, when the highest sample falls after 10:15 and the day has one peak.
pub fn altezza_massima_del_giorno(
    data: Data,
    fuso_ore: f64,
    latitudine_gradi: f64,
    longitudine_gradi: f64,
    altitudine_m: f64,
) -> Option<f64> {
    data.giorno_dell_anno()?;
    if !finiti(&[fuso_ore, latitudine_gradi, longitudine_gradi, altitudine_m])
        || i64::from(data.anno) < PRIMO_ANNO_GREGORIANO
    {
        return None;
    }
    let (anno, mese, giorno) = (
        i64::from(data.anno),
        i64::from(data.mese),
        i64::from(data.giorno),
    );
    let massimo = (0..96)
        .map(|passo| {
            let giuliano = giorno_giuliano(anno, mese, giorno, passo * 15 * 60, fuso_ore);
            let (zenit, _) =
                sun_position(giuliano, latitudine_gradi, longitudine_gradi, altitudine_m);
            90.0 - zenit
        })
        .fold(-90.0, f64::max);
    Some(massimo.max(0.0))
}

const SECONDI_AL_GIORNO: i64 = 86_400;

/// The first whole year of the Gregorian calendar. Upstream takes the Julian
/// calendar before 15 October 1582 (`:200-218`, U:223-247), and that branch is
/// not ported: an earlier instant gets no position rather than a wrong one.
pub(crate) const PRIMO_ANNO_GREGORIANO: i64 = 1583;

fn finiti(valori: &[f64]) -> bool {
    valori.iter().all(|x| x.is_finite())
}

/// Days from 1 January 1970 to a valid date, proleptic Gregorian. Howard
/// Hinnant, "chrono-Compatible Low-Level Date Algorithms", `days_from_civil`.
fn giorni_dal_1970(data: Data) -> i64 {
    let (mese, giorno) = (i64::from(data.mese), i64::from(data.giorno));
    let anno = i64::from(data.anno) - i64::from(mese <= 2);
    let era = anno.div_euclid(400);
    let anno_dell_era = anno - era * 400;
    let giorno_dell_anno = (153 * ((mese + 9) % 12) + 2) / 5 + giorno - 1;
    let giorno_dell_era =
        anno_dell_era * 365 + anno_dell_era / 4 - anno_dell_era / 100 + giorno_dell_anno;
    era * 146_097 + giorno_dell_era - 719_468
}

/// Year, month and day of a count of `giorni_dal_1970`. Hinnant, as above,
/// `civil_from_days`.
fn data_del_giorno(giorni: i64) -> (i64, i64, i64) {
    let giorni = giorni + 719_468;
    let era = giorni.div_euclid(146_097);
    let giorno_dell_era = giorni - era * 146_097;
    let anno_dell_era = (giorno_dell_era - giorno_dell_era / 1460 + giorno_dell_era / 36_524
        - giorno_dell_era / 146_096)
        / 365;
    let giorno_dell_anno =
        giorno_dell_era - (365 * anno_dell_era + anno_dell_era / 4 - anno_dell_era / 100);
    let mese_da_marzo = (5 * giorno_dell_anno + 2) / 153;
    let giorno = giorno_dell_anno - (153 * mese_da_marzo + 2) / 5 + 1;
    let mese = if mese_da_marzo < 10 {
        mese_da_marzo + 3
    } else {
        mese_da_marzo - 9
    };
    (
        anno_dell_era + era * 400 + i64::from(mese <= 2),
        mese,
        giorno,
    )
}

/// The Julian day of a local clock reading, `secondi` into the day, in a year
/// from `PRIMO_ANNO_GREGORIANO` on.
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:164-233; U:181-267
fn giorno_giuliano(anno: i64, mese: i64, giorno: i64, secondi: i64, fuso_ore: f64) -> f64 {
    let (y, m) = if mese <= 2 {
        (anno - 1, mese + 12)
    } else {
        (anno, mese)
    };
    let (ora, minuto, secondo) = (secondi / 3600, secondi % 3600 / 60, secondi % 60);
    // :195-198; U:213-220
    let ut_time = ((ora as f64 - fuso_ore) / 24.0)
        + (minuto as f64 / (60.0 * 24.0))
        + (secondo as f64 / (60.0 * 60.0 * 24.0));
    let d = giorno as f64 + ut_time;
    // :220-222; U:248-250
    let a = (y as f64 / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    // :225; U:253-259
    d + b + (365.25 * (y + 4716) as f64).floor() + (30.6001 * (m + 1) as f64).floor() - 1524.5
}

/// Zenith and azimuth, in degrees, of the sun at Julian day `jd` (UT).
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:8 and :108-161; U:7, U:107-178
fn sun_position(jd: f64, latitude: f64, longitude: f64, altitude: f64) -> (f64, f64) {
    // :227-231; U:261-265. delta_t is 0, so the ephemeris day is the day itself.
    let jc = (jd - 2451545.0) / 36525.0;
    let jce = jc;
    let jme = jce / 10.0;

    let (helio_longitude, helio_latitude, radius) = earth_heliocentric_position(jme);
    // :584-596; U:640-660
    let geo_longitude = set_to_range(helio_longitude + 180.0);
    let geo_latitude = set_to_range(-helio_latitude);
    let (nutation_longitude, nutation_obliquity) = nutation(jce);
    // :799-828; U:891-934
    let u = jme / 10.0;
    let mean_obliquity = OBLIQUITY_POLY
        .iter()
        .enumerate()
        .map(|(i, p)| p * u.powf((10 - i) as f64))
        .fold(0.0, |s, t| s + t);
    let true_obliquity = (mean_obliquity / 3600.0) + nutation_obliquity;
    // :839; U:945-947
    let aberration_correction = -20.4898 / (3600.0 * radius);
    // :852; U:962-966
    let apparent_sun_longitude = geo_longitude + nutation_longitude + aberration_correction;
    // :870-880; U:984-996
    let mean_stime = set_to_range(
        280.46061837 + (360.98564736629 * (jd - 2451545.0)) + (0.000387933 * jc.powf(2.0))
            - (jc.powf(3.0) / 38710000.0),
    );
    let apparent_stime = mean_stime + (nutation_longitude * (true_obliquity * PI / 180.0).cos());
    // :893-899; U:1011-1024
    let numerator = ((apparent_sun_longitude * PI / 180.0).sin()
        * (true_obliquity * PI / 180.0).cos())
        - ((geo_latitude * PI / 180.0).tan() * (true_obliquity * PI / 180.0).sin());
    let denominator = (apparent_sun_longitude * PI / 180.0).cos();
    let right_ascension = set_to_range(numerator.atan2(denominator) * 180.0 / PI);
    // :912-918; U:1039-1048
    let argument = ((geo_latitude * PI / 180.0).sin() * (true_obliquity * PI / 180.0).cos())
        + ((geo_latitude * PI / 180.0).cos()
            * (true_obliquity * PI / 180.0).sin()
            * (apparent_sun_longitude * PI / 180.0).sin());
    let declination = argument.asin() * 180.0 / PI;
    // :932-934; U:1064-1070
    let local_hour = set_to_range(apparent_stime + longitude - right_ascension);

    // :953-986; U:1094-1146, the topocentric position. `y` goes into the
    // denominator of the declination where Reda and Andreas have `x` (:982-984;
    // U:1141-1143): ported as upstream has it.
    let eq_horizontal_parallax = 8.794 / (3600.0 * radius);
    let u = (0.99664719 * (latitude * PI / 180.0).tan()).atan();
    let x = u.cos() + ((altitude / 6378140.0) * (latitude * PI / 180.0).cos());
    let y = (0.99664719 * u.sin()) + ((altitude / 6378140.0) * (latitude * PI / 180.0).sin());
    let numerator =
        -x * (eq_horizontal_parallax * PI / 180.0).sin() * (local_hour * PI / 180.0).sin();
    let denominator = (declination * PI / 180.0).cos()
        - (x * (eq_horizontal_parallax * PI / 180.0).sin() * (local_hour * PI / 180.0).cos());
    let ascension_parallax = numerator.atan2(denominator);
    let numerator = ((declination * PI / 180.0).sin()
        - (y * (eq_horizontal_parallax * PI / 180.0).sin()))
        * ascension_parallax.cos();
    let denominator = (declination * PI / 180.0).cos()
        - (y * (eq_horizontal_parallax * PI / 180.0).sin()) * (local_hour * PI / 180.0).cos();
    let topocentric_declination = numerator.atan2(denominator) * 180.0 / PI;
    // :998; U:1161-1164
    let topocentric_local_hour = local_hour - ascension_parallax * 180.0 / PI;

    // :1014-1049; U:1183-1222, which differs only by the `[0]` of U:1205 and
    // U:1221. Refraction at 1010 mbar and 283 K, by night too.
    let argument = ((latitude * PI / 180.0).sin() * (topocentric_declination * PI / 180.0).sin())
        + ((latitude * PI / 180.0).cos()
            * (topocentric_declination * PI / 180.0).cos()
            * (topocentric_local_hour * PI / 180.0).cos());
    let true_elevation = argument.asin() * 180.0 / PI;
    let argument = true_elevation + (10.3 / (true_elevation + 5.11));
    let refraction_corr = 1.02 / (60.0 * (argument * PI / 180.0).tan());
    let zenith = 90.0 - (true_elevation + refraction_corr);
    let numerator = (topocentric_local_hour * PI / 180.0).sin();
    let denominator = ((topocentric_local_hour * PI / 180.0).cos() * (latitude * PI / 180.0).sin())
        - ((topocentric_declination * PI / 180.0).tan() * (latitude * PI / 180.0).cos());
    let azimuth = set_to_range((numerator.atan2(denominator) * 180.0 / PI) + 180.0);
    (zenith, azimuth)
}

/// Heliocentric longitude and latitude of the Earth, in degrees, and its
/// distance from the sun, in AU.
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:236-581; U:270-637
fn earth_heliocentric_position(jme: f64) -> (f64, f64, f64) {
    let polinomio = |serie: &[&[[f64; 3]]]| {
        serie
            .iter()
            .enumerate()
            .map(|(potenza, termini)| periodic_terms(termini, jme) * jme.powf(potenza as f64))
            .fold(0.0, |s, t| s + t)
            / 1e8
    };
    // :422-442; U:456-483
    let longitude = set_to_range(
        polinomio(&[
            &L0_TERMS, &L1_TERMS, &L2_TERMS, &L3_TERMS, &L4_TERMS, &L5_TERMS,
        ]) * 180.0
            / PI,
    );
    // :460-469; U:507-520
    let latitude = set_to_range(polinomio(&[&B0_TERMS, &B1_TERMS]) * 180.0 / PI);
    // :577-579, on the sums of :570-574; U:629-635, on U:622-626
    let radius = polinomio(&[&R0_TERMS, &R1_TERMS, &R2_TERMS, &R3_TERMS, &R4_TERMS]);
    (longitude, latitude, radius)
}

/// `np.sum(A * np.cos(B + (C * JME)))`, with the terms added in sequence:
/// numpy adds them pairwise. Measured on the record, the whole port stays
/// within 1.3e-13 relative of upstream on the zenith.
fn periodic_terms(termini: &[[f64; 3]], jme: f64) -> f64 {
    termini
        .iter()
        .map(|[a, b, c]| a * (b + (c * jme)).cos())
        .fold(0.0, |s, t| s + t)
}

/// Nutation in longitude and in obliquity, in degrees. The two sums run in
/// sequence too, where numpy's `np.sum` is pairwise.
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:599-796; U:663-888
fn nutation(jce: f64) -> (f64, f64) {
    let x = NUTATION_POLY.map(|p| p[0] * jce.powf(3.0) + p[1] * jce.powf(2.0) + p[2] * jce + p[3]);
    let (mut longitude, mut obliquity) = (0.0, 0.0);
    for (y, n) in Y_TERMS.iter().zip(&NUTATION_TERMS) {
        // :784; U:872, the row of `Y_terms.dot(Xi)`, then into radians.
        let argument =
            (y[0] * x[0] + y[1] * x[1] + y[2] * x[2] + y[3] * x[3] + y[4] * x[4]) * (PI / 180.0);
        longitude += (n[0] + (n[1] * jce)) * argument.sin();
        obliquity += (n[2] + (n[3] * jce)) * argument.cos();
    }
    (longitude / 36000000.0, obliquity / 36000000.0)
}

/// Into [0, 360).
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:1052-1065; U:1225-1238
fn set_to_range(var: f64) -> f64 {
    let var = var - 360.0 * (var / 360.0).floor();
    if var < 0.0 {
        var + 360.0
    } else {
        var
    }
}

/// The five polynomials of the nutation arguments, highest power first.
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:611, :619, :625, :631, :638;
// U:675, U:687, U:698, U:709, U:721
const NUTATION_POLY: [[f64; 4]; 5] = [
    [1.0 / 189474.0, -0.0019142, 445267.11148, 297.85036],
    [-(1.0 / 300000.0), -0.0001603, 35999.05034, 357.52772],
    [1.0 / 56250.0, 0.0086972, 477198.867398, 134.96298],
    [1.0 / 327270.0, -0.0036825, 483202.017538, 93.27191],
    [1.0 / 450000.0, 0.0020708, -1934.136261, 125.04452],
];

/// The mean obliquity, in arc seconds, as a polynomial of `JME / 10`, highest
/// power first.
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:808; U:900
const OBLIQUITY_POLY: [f64; 11] = [
    2.45, 5.79, 27.87, 7.12, -39.05, -249.67, -51.38, 1999.25, -1.55, -4680.93, 84381.448,
];

// solweig@41840b7 pysrc/solweig/physics/sun_position.py:246; U:280
const L0_TERMS: [[f64; 3]; 64] = [
    [175347046.0, 0.0, 0.0],
    [3341656.0, 4.6692568, 6283.07585],
    [34894.0, 4.6261, 12566.1517],
    [3497.0, 2.7441, 5753.3849],
    [3418.0, 2.8289, 3.5231],
    [3136.0, 3.6277, 77713.7715],
    [2676.0, 4.4181, 7860.4194],
    [2343.0, 6.1352, 3930.2097],
    [1324.0, 0.7425, 11506.7698],
    [1273.0, 2.0371, 529.691],
    [1199.0, 1.1096, 1577.3435],
    [990.0, 5.233, 5884.927],
    [902.0, 2.045, 26.298],
    [857.0, 3.508, 398.149],
    [780.0, 1.179, 5223.694],
    [753.0, 2.533, 5507.553],
    [505.0, 4.583, 18849.228],
    [492.0, 4.205, 775.523],
    [357.0, 2.92, 0.067],
    [317.0, 5.849, 11790.629],
    [284.0, 1.899, 796.298],
    [271.0, 0.315, 10977.079],
    [243.0, 0.345, 5486.778],
    [206.0, 4.806, 2544.314],
    [205.0, 1.869, 5573.143],
    [202.0, 2.4458, 6069.777],
    [156.0, 0.833, 213.299],
    [132.0, 3.411, 2942.463],
    [126.0, 1.083, 20.775],
    [115.0, 0.645, 0.98],
    [103.0, 0.636, 4694.003],
    [102.0, 0.976, 15720.839],
    [102.0, 4.267, 7.114],
    [99.0, 6.21, 2146.17],
    [98.0, 0.68, 155.42],
    [86.0, 5.98, 161000.69],
    [85.0, 1.3, 6275.96],
    [85.0, 3.67, 71430.7],
    [80.0, 1.81, 17260.15],
    [79.0, 3.04, 12036.46],
    [71.0, 1.76, 5088.63],
    [74.0, 3.5, 3154.69],
    [74.0, 4.68, 801.82],
    [70.0, 0.83, 9437.76],
    [62.0, 3.98, 8827.39],
    [61.0, 1.82, 7084.9],
    [57.0, 2.78, 6286.6],
    [56.0, 4.39, 14143.5],
    [56.0, 3.47, 6279.55],
    [52.0, 0.19, 12139.55],
    [52.0, 1.33, 1748.02],
    [51.0, 0.28, 5856.48],
    [49.0, 0.49, 1194.45],
    [41.0, 5.37, 8429.24],
    [41.0, 2.4, 19651.05],
    [39.0, 6.17, 10447.39],
    [37.0, 6.04, 10213.29],
    [37.0, 2.57, 1059.38],
    [36.0, 1.71, 2352.87],
    [36.0, 1.78, 6812.77],
    [33.0, 0.59, 17789.85],
    [30.0, 0.44, 83996.85],
    [30.0, 2.74, 1349.87],
    [25.0, 3.16, 4690.48],
];
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:315; U:349
const L1_TERMS: [[f64; 3]; 34] = [
    [628331966747.0, 0.0, 0.0],
    [206059.0, 2.678235, 6283.07585],
    [4303.0, 2.6351, 12566.1517],
    [425.0, 1.59, 3.523],
    [119.0, 5.796, 26.298],
    [109.0, 2.966, 1577.344],
    [93.0, 2.59, 18849.23],
    [72.0, 1.14, 529.69],
    [68.0, 1.87, 398.15],
    [67.0, 4.41, 5507.55],
    [59.0, 2.89, 5223.69],
    [56.0, 2.17, 155.42],
    [45.0, 0.4, 796.3],
    [36.0, 0.47, 775.52],
    [29.0, 2.65, 7.11],
    [21.0, 5.34, 0.98],
    [19.0, 1.85, 5486.78],
    [19.0, 4.97, 213.3],
    [17.0, 2.99, 6275.96],
    [16.0, 0.03, 2544.31],
    [16.0, 1.43, 2146.17],
    [15.0, 1.21, 10977.08],
    [12.0, 2.83, 1748.02],
    [12.0, 3.26, 5088.63],
    [12.0, 5.27, 1194.45],
    [12.0, 2.08, 4694.0],
    [11.0, 0.77, 553.57],
    [10.0, 1.3, 3286.6],
    [10.0, 4.24, 1349.87],
    [9.0, 2.7, 242.73],
    [9.0, 5.64, 951.72],
    [8.0, 5.3, 2352.87],
    [6.0, 2.65, 9437.76],
    [6.0, 4.67, 4690.48],
];
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:354; U:388
const L2_TERMS: [[f64; 3]; 20] = [
    [52919.0, 0.0, 0.0],
    [8720.0, 1.0721, 6283.0758],
    [309.0, 0.867, 12566.152],
    [27.0, 0.05, 3.52],
    [16.0, 5.19, 26.3],
    [16.0, 3.68, 155.42],
    [10.0, 0.76, 18849.23],
    [9.0, 2.06, 77713.77],
    [7.0, 0.83, 775.52],
    [5.0, 4.66, 1577.34],
    [4.0, 1.03, 7.11],
    [4.0, 3.44, 5573.14],
    [3.0, 5.14, 796.3],
    [3.0, 6.05, 5507.55],
    [3.0, 1.19, 242.73],
    [3.0, 6.12, 529.69],
    [3.0, 0.31, 398.15],
    [3.0, 2.28, 553.57],
    [2.0, 4.38, 5223.69],
    [2.0, 3.75, 0.98],
];
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:379; U:413
const L3_TERMS: [[f64; 3]; 7] = [
    [289.0, 5.844, 6283.076],
    [35.0, 0.0, 0.0],
    [17.0, 5.49, 12566.15],
    [3.0, 5.2, 155.42],
    [1.0, 4.72, 3.52],
    [1.0, 5.3, 18849.23],
    [1.0, 5.97, 242.73],
];
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:390; U:424
#[expect(
    clippy::approx_constant,
    reason = "the phase of a periodic term as upstream tabulates it, not a rounded pi"
)]
const L4_TERMS: [[f64; 3]; 3] = [
    [114.0, 3.142, 0.0],
    [8.0, 4.13, 6283.08],
    [1.0, 3.84, 12566.15],
];
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:392; U:428
#[expect(
    clippy::approx_constant,
    reason = "the phase of a periodic term as upstream tabulates it, not a rounded pi"
)]
const L5_TERMS: [[f64; 3]; 1] = [[1.0, 3.14, 0.0]];
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:446; U:487
const B0_TERMS: [[f64; 3]; 5] = [
    [280.0, 3.199, 84334.662],
    [102.0, 5.422, 5507.553],
    [80.0, 3.88, 5223.69],
    [44.0, 3.7, 2352.87],
    [32.0, 4.0, 1577.34],
];
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:450; U:497
const B1_TERMS: [[f64; 3]; 2] = [[9.0, 3.9, 5507.55], [6.0, 1.73, 5223.69]];
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:473; U:524
const R0_TERMS: [[f64; 3]; 40] = [
    [100013989.0, 0.0, 0.0],
    [1670700.0, 3.0984635, 6283.07585],
    [13956.0, 3.05525, 12566.1517],
    [3084.0, 5.1985, 77713.7715],
    [1628.0, 1.1739, 5753.3849],
    [1576.0, 2.8469, 7860.4194],
    [925.0, 5.453, 11506.77],
    [542.0, 4.564, 3930.21],
    [472.0, 3.661, 5884.927],
    [346.0, 0.964, 5507.553],
    [329.0, 5.9, 5223.694],
    [307.0, 0.299, 5573.143],
    [243.0, 4.273, 11790.629],
    [212.0, 5.847, 1577.344],
    [186.0, 5.022, 10977.079],
    [175.0, 3.012, 18849.228],
    [110.0, 5.055, 5486.778],
    [98.0, 0.89, 6069.78],
    [86.0, 5.69, 15720.84],
    [86.0, 1.27, 161000.69],
    [85.0, 0.27, 17260.15],
    [63.0, 0.92, 529.69],
    [57.0, 2.01, 83996.85],
    [56.0, 5.24, 71430.7],
    [49.0, 3.25, 2544.31],
    [47.0, 2.58, 775.52],
    [45.0, 5.54, 9437.76],
    [43.0, 6.01, 6275.96],
    [39.0, 5.36, 4694.0],
    [38.0, 2.39, 8827.39],
    [37.0, 0.83, 19651.05],
    [37.0, 4.9, 12139.55],
    [36.0, 1.67, 12036.46],
    [35.0, 1.84, 2942.46],
    [33.0, 0.24, 7084.9],
    [32.0, 0.18, 5088.63],
    [32.0, 1.78, 398.15],
    [28.0, 1.21, 6286.6],
    [28.0, 1.9, 6279.55],
    [26.0, 4.59, 10447.39],
];
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:518; U:569
#[expect(
    clippy::approx_constant,
    reason = "the phase of a periodic term as upstream tabulates it, not a rounded pi"
)]
const R1_TERMS: [[f64; 3]; 10] = [
    [103019.0, 1.10749, 6283.07585],
    [1721.0, 1.0644, 12566.1517],
    [702.0, 3.142, 0.0],
    [32.0, 1.02, 18849.23],
    [31.0, 2.84, 5507.55],
    [25.0, 1.32, 5223.69],
    [18.0, 1.42, 1577.34],
    [10.0, 5.91, 10977.08],
    [9.0, 1.42, 6275.96],
    [9.0, 0.27, 5486.78],
];
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:533; U:584
#[expect(
    clippy::approx_constant,
    reason = "the phase of a periodic term as upstream tabulates it, not a rounded pi"
)]
const R2_TERMS: [[f64; 3]; 6] = [
    [4359.0, 5.7846, 6283.0758],
    [124.0, 5.579, 12566.152],
    [12.0, 3.14, 0.0],
    [9.0, 3.63, 77713.77],
    [6.0, 1.87, 5573.14],
    [3.0, 5.47, 18849.0],
];
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:544; U:595
const R3_TERMS: [[f64; 3]; 2] = [[145.0, 4.273, 6283.076], [7.0, 3.92, 12566.15]];
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:546; U:597
const R4_TERMS: [[f64; 3]; 1] = [[4.0, 2.56, 6283.08]];
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:644; U:732
const Y_TERMS: [[f64; 5]; 63] = [
    [0.0, 0.0, 0.0, 0.0, 1.0],
    [-2.0, 0.0, 0.0, 2.0, 2.0],
    [0.0, 0.0, 0.0, 2.0, 2.0],
    [0.0, 0.0, 0.0, 0.0, 2.0],
    [0.0, 1.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0, 0.0],
    [-2.0, 1.0, 0.0, 2.0, 2.0],
    [0.0, 0.0, 0.0, 2.0, 1.0],
    [0.0, 0.0, 1.0, 2.0, 2.0],
    [-2.0, -1.0, 0.0, 2.0, 2.0],
    [-2.0, 0.0, 1.0, 0.0, 0.0],
    [-2.0, 0.0, 0.0, 2.0, 1.0],
    [0.0, 0.0, -1.0, 2.0, 2.0],
    [2.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0, 1.0],
    [2.0, 0.0, -1.0, 2.0, 2.0],
    [0.0, 0.0, -1.0, 0.0, 1.0],
    [0.0, 0.0, 1.0, 2.0, 1.0],
    [-2.0, 0.0, 2.0, 0.0, 0.0],
    [0.0, 0.0, -2.0, 2.0, 1.0],
    [2.0, 0.0, 0.0, 2.0, 2.0],
    [0.0, 0.0, 2.0, 2.0, 2.0],
    [0.0, 0.0, 2.0, 0.0, 0.0],
    [-2.0, 0.0, 1.0, 2.0, 2.0],
    [0.0, 0.0, 0.0, 2.0, 0.0],
    [-2.0, 0.0, 0.0, 2.0, 0.0],
    [0.0, 0.0, -1.0, 2.0, 1.0],
    [0.0, 2.0, 0.0, 0.0, 0.0],
    [2.0, 0.0, -1.0, 0.0, 1.0],
    [-2.0, 2.0, 0.0, 2.0, 2.0],
    [0.0, 1.0, 0.0, 0.0, 1.0],
    [-2.0, 0.0, 1.0, 0.0, 1.0],
    [0.0, -1.0, 0.0, 0.0, 1.0],
    [0.0, 0.0, 2.0, -2.0, 0.0],
    [2.0, 0.0, -1.0, 2.0, 1.0],
    [2.0, 0.0, 1.0, 2.0, 2.0],
    [0.0, 1.0, 0.0, 2.0, 2.0],
    [-2.0, 1.0, 1.0, 0.0, 0.0],
    [0.0, -1.0, 0.0, 2.0, 2.0],
    [2.0, 0.0, 0.0, 2.0, 1.0],
    [2.0, 0.0, 1.0, 0.0, 0.0],
    [-2.0, 0.0, 2.0, 2.0, 2.0],
    [-2.0, 0.0, 1.0, 2.0, 1.0],
    [2.0, 0.0, -2.0, 0.0, 1.0],
    [2.0, 0.0, 0.0, 0.0, 1.0],
    [0.0, -1.0, 1.0, 0.0, 0.0],
    [-2.0, -1.0, 0.0, 2.0, 1.0],
    [-2.0, 0.0, 0.0, 0.0, 1.0],
    [0.0, 0.0, 2.0, 2.0, 1.0],
    [-2.0, 0.0, 2.0, 0.0, 1.0],
    [-2.0, 1.0, 0.0, 2.0, 1.0],
    [0.0, 0.0, 1.0, -2.0, 0.0],
    [-1.0, 0.0, 1.0, 0.0, 0.0],
    [-2.0, 1.0, 0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 2.0, 0.0],
    [0.0, 0.0, -2.0, 2.0, 2.0],
    [-1.0, -1.0, 1.0, 0.0, 0.0],
    [0.0, 1.0, 1.0, 0.0, 0.0],
    [0.0, -1.0, 1.0, 2.0, 2.0],
    [2.0, -1.0, -1.0, 2.0, 2.0],
    [0.0, 0.0, 3.0, 2.0, 2.0],
    [2.0, -1.0, 0.0, 2.0, 2.0],
];
// solweig@41840b7 pysrc/solweig/physics/sun_position.py:712; U:800
const NUTATION_TERMS: [[f64; 4]; 63] = [
    [-171996.0, -174.2, 92025.0, 8.9],
    [-13187.0, -1.6, 5736.0, -3.1],
    [-2274.0, -0.2, 977.0, -0.5],
    [2062.0, 0.2, -895.0, 0.5],
    [1426.0, -3.4, 54.0, -0.1],
    [712.0, 0.1, -7.0, 0.0],
    [-517.0, 1.2, 224.0, -0.6],
    [-386.0, -0.4, 200.0, 0.0],
    [-301.0, 0.0, 129.0, -0.1],
    [217.0, -0.5, -95.0, 0.3],
    [-158.0, 0.0, 0.0, 0.0],
    [129.0, 0.1, -70.0, 0.0],
    [123.0, 0.0, -53.0, 0.0],
    [63.0, 0.0, 0.0, 0.0],
    [63.0, 0.1, -33.0, 0.0],
    [-59.0, 0.0, 26.0, 0.0],
    [-58.0, -0.1, 32.0, 0.0],
    [-51.0, 0.0, 27.0, 0.0],
    [48.0, 0.0, 0.0, 0.0],
    [46.0, 0.0, -24.0, 0.0],
    [-38.0, 0.0, 16.0, 0.0],
    [-31.0, 0.0, 13.0, 0.0],
    [29.0, 0.0, 0.0, 0.0],
    [29.0, 0.0, -12.0, 0.0],
    [26.0, 0.0, 0.0, 0.0],
    [-22.0, 0.0, 0.0, 0.0],
    [21.0, 0.0, -10.0, 0.0],
    [17.0, -0.1, 0.0, 0.0],
    [16.0, 0.0, -8.0, 0.0],
    [-16.0, 0.1, 7.0, 0.0],
    [-15.0, 0.0, 9.0, 0.0],
    [-13.0, 0.0, 7.0, 0.0],
    [-12.0, 0.0, 6.0, 0.0],
    [11.0, 0.0, 0.0, 0.0],
    [-10.0, 0.0, 5.0, 0.0],
    [-8.0, 0.0, 3.0, 0.0],
    [7.0, 0.0, -3.0, 0.0],
    [-7.0, 0.0, 0.0, 0.0],
    [-7.0, 0.0, 3.0, 0.0],
    [-7.0, 0.0, 3.0, 0.0],
    [6.0, 0.0, 0.0, 0.0],
    [6.0, 0.0, -3.0, 0.0],
    [6.0, 0.0, -3.0, 0.0],
    [-6.0, 0.0, 3.0, 0.0],
    [-6.0, 0.0, 3.0, 0.0],
    [5.0, 0.0, 0.0, 0.0],
    [-5.0, 0.0, 3.0, 0.0],
    [-5.0, 0.0, 3.0, 0.0],
    [-5.0, 0.0, 3.0, 0.0],
    [4.0, 0.0, 0.0, 0.0],
    [4.0, 0.0, 0.0, 0.0],
    [4.0, 0.0, 0.0, 0.0],
    [-4.0, 0.0, 0.0, 0.0],
    [-4.0, 0.0, 0.0, 0.0],
    [-4.0, 0.0, 0.0, 0.0],
    [3.0, 0.0, 0.0, 0.0],
    [-3.0, 0.0, 0.0, 0.0],
    [-3.0, 0.0, 0.0, 0.0],
    [-3.0, 0.0, 0.0, 0.0],
    [-3.0, 0.0, 0.0, 0.0],
    [-3.0, 0.0, 0.0, 0.0],
    [-3.0, 0.0, 0.0, 0.0],
    [-3.0, 0.0, 0.0, 0.0],
];
