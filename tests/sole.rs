//! The sun of an Ora against upstream's wheel at the pin: `tests/record/sole.toml`,
//! written once by `strumenti/record/genera.py sole`. Azimuth in degrees from
//! north, clockwise, as everywhere else in the project.

mod comune;

use ombra::dominio::Data;
use ombra::sole::{altezza_massima_del_giorno, posizione, PosizioneSolare};

/// Relative on the zenith and on `altmax`, absolute in degrees on the azimuth.
const TOLLERANZA: f64 = 1e-9;

/// One `[[caso]]` of the record, as OMBRA asks for it and as upstream answered.
struct Caso {
    luogo: String,
    data: Data,
    ora_locale_h: f64,
    fuso_ore: f64,
    latitudine: f64,
    longitudine: f64,
    quota_m: f64,
    /// The calendar day of the instant upstream was asked for: the day after
    /// `data` when `ora_locale_h` reaches 24. `altmax` belongs to this day.
    giorno_della_chiamata: Data,
    zenit: f64,
    azimut: f64,
    altmax: f64,
}

fn numero(tabella: &toml::Table, chiave: &str) -> f64 {
    match tabella.get(chiave) {
        Some(toml::Value::Float(x)) => *x,
        Some(toml::Value::Integer(n)) => *n as f64,
        altro => panic!("record sole: `{chiave}` non è un numero: {altro:?}"),
    }
}

fn intero(tabella: &toml::Table, chiave: &str) -> i64 {
    tabella
        .get(chiave)
        .and_then(toml::Value::as_integer)
        .unwrap_or_else(|| panic!("record sole: `{chiave}` non è un intero"))
}

fn data(anno: i64, mese: i64, giorno: i64) -> Data {
    Data {
        anno: anno.try_into().unwrap(),
        mese: mese.try_into().unwrap(),
        giorno: giorno.try_into().unwrap(),
    }
}

fn casi() -> Vec<Caso> {
    let record = comune::leggi_casi("sole");
    let casi: Vec<Caso> = record["caso"]
        .as_array()
        .expect("record sole: manca `[[caso]]`")
        .iter()
        .map(|voce| {
            let c = voce.as_table().expect("ogni caso è una tabella");
            let chiamata = c["chiamata"].as_table().expect("`chiamata` è una tabella");
            Caso {
                luogo: c["luogo"].as_str().expect("`luogo`").to_owned(),
                data: data(intero(c, "anno"), intero(c, "mese"), intero(c, "giorno")),
                ora_locale_h: numero(c, "ora_locale_h"),
                fuso_ore: numero(c, "fuso_ore"),
                latitudine: numero(c, "latitudine"),
                longitudine: numero(c, "longitudine"),
                quota_m: numero(c, "quota_m"),
                giorno_della_chiamata: data(
                    intero(chiamata, "year"),
                    intero(chiamata, "month"),
                    intero(chiamata, "day"),
                ),
                zenit: numero(c, "zenit"),
                azimut: numero(c, "azimut"),
                altmax: numero(c, "altmax"),
            }
        })
        .collect();
    // Pinned: a generator that drops cases must not pass for one that agrees.
    assert_eq!(casi.len(), 153, "record sole: numero di casi");
    casi
}

fn sole_del_caso(caso: &Caso) -> PosizioneSolare {
    posizione(
        caso.data,
        caso.ora_locale_h,
        caso.fuso_ore,
        caso.latitudine,
        caso.longitudine,
        caso.quota_m,
    )
    .expect("le date del record sono date")
}

fn relativo(nostro: f64, atteso: f64) -> f64 {
    ((nostro - atteso) / atteso).abs()
}

/// Near 0 and 360 the same direction has two spellings: Tromsø at midnight.
fn angolare(nostro: f64, atteso: f64) -> f64 {
    ((nostro - atteso + 180.0).rem_euclid(360.0) - 180.0).abs()
}

/// The three gaps of a case: zenith (relative), azimuth (degrees), `altmax`
/// (relative). The elevation goes through the zenith the record carries:
/// near the horizon a relative tolerance on the elevation is tighter than the
/// arithmetic.
fn scarti(caso: &Caso) -> [f64; 3] {
    let sole = sole_del_caso(caso);
    let altmax = altezza_massima_del_giorno(
        caso.giorno_della_chiamata,
        caso.fuso_ore,
        caso.latitudine,
        caso.longitudine,
        caso.quota_m,
    )
    .expect("le date del record sono date");
    [
        relativo(90.0 - sole.altezza_gradi, caso.zenit),
        angolare(sole.azimut_gradi, caso.azimut),
        relativo(altmax, caso.altmax),
    ]
}

#[test]
fn il_sole_coincide_con_monte() {
    let mut massimi = [0.0f64; 3];
    let mut fuori = Vec::new();
    for caso in casi() {
        let s = scarti(&caso);
        let azimut = sole_del_caso(&caso).azimut_gradi;
        assert!(
            (0.0..360.0).contains(&azimut),
            "{} {:?} ore {}: azimut {azimut} fuori da [0, 360)",
            caso.luogo,
            caso.data,
            caso.ora_locale_h
        );
        for (m, x) in massimi.iter_mut().zip(s) {
            *m = m.max(x);
        }
        if !s.iter().all(|&x| x < TOLLERANZA) {
            fuori.push(format!(
                "{} {:?} ore {}: zenit {:e}, azimut {:e}, altmax {:e}",
                caso.luogo, caso.data, caso.ora_locale_h, s[0], s[1], s[2]
            ));
        }
    }
    eprintln!(
        "scarti massimi: zenit {:e} relativo, azimut {:e} gradi, altmax {:e} relativo",
        massimi[0], massimi[1], massimi[2]
    );
    assert!(fuori.is_empty(), "fuori tolleranza:\n{}", fuori.join("\n"));
}

/// An Ora past the twenty-fourth is an instant of a later day, and it reaches
/// the Julian day as that day's date and clock, as upstream's `datetime` does
/// (`weather.py:173-181`): across a month, a year and a leap day.
///
/// Only the record case is an oracle independent of `src/sole.rs`, and for one
/// crossing. The four pairs after it compare two spellings of one instant: the
/// later date is written here by hand, but both sides go through the same date
/// helpers, so they pin that carrying the hours lands on the date named, and
/// trust that a date with nothing to carry comes back unchanged.
#[test]
fn l_ora_oltre_la_ventiquattresima_e_un_ora_del_giorno_dopo() {
    let casi = casi();
    let oltre = casi
        .iter()
        .find(|c| c.ora_locale_h > 24.0)
        .expect("il record porta un'ora oltre la ventiquattresima");
    assert_eq!(oltre.giorno_della_chiamata, data(2026, 3, 20));
    assert!(scarti(oltre).iter().all(|&x| x < TOLLERANZA));

    for (prima, ora, dopo) in [
        (data(2026, 3, 19), 24.5, data(2026, 3, 20)),
        (data(2026, 12, 31), 24.5, data(2027, 1, 1)),
        (data(2024, 2, 28), 48.5, data(2024, 3, 1)),
        (data(2026, 7, 15), 30.5 + 24.0 * 40.0, data(2026, 8, 25)),
    ] {
        let a = posizione(prima, ora, 1.0, 43.07, 12.55, 213.0).unwrap();
        let b = posizione(dopo, ora.rem_euclid(24.0), 1.0, 43.07, 12.55, 213.0).unwrap();
        assert_eq!(a, b, "{prima:?} ore {ora} contro {dopo:?}");
    }
}

#[test]
fn la_quota_sposta_il_sole() {
    let casi = casi();
    let a_quota = |nome: &str| {
        casi.iter()
            .find(|c| c.luogo == nome)
            .unwrap_or_else(|| panic!("il record porta il caso {nome}"))
    };
    let (alto, basso) = (a_quota("bastia-1830"), a_quota("bastia-0"));
    assert_eq!((alto.quota_m, basso.quota_m), (1830.0, 0.0));
    // The two records differ by more than the tolerance, so a quota that
    // does not reach the parallax fails one of the two comparisons below.
    assert!(relativo(alto.zenit, basso.zenit) > 10.0 * TOLLERANZA);
    assert!(scarti(alto).iter().all(|&x| x < TOLLERANZA));
    assert!(scarti(basso).iter().all(|&x| x < TOLLERANZA));
}

/// The worked example of Reda and Andreas, "Solar Position Algorithm for Solar
/// Radiation Applications", NREL/TP-560-34302, revised January 2008, page A-16:
/// Golden, Colorado, 17 October 2003 at 12:30:30 local time, UTC-7.
/// <https://digital.library.unt.edu/ark:/67531/metadc1416160/m2/1/high_res_d/15003974.pdf>
/// The one check left that does not come from upstream, and so the only one an
/// error shared by upstream and this port can fail, above about 0.005 degrees.
#[test]
fn il_sole_di_riferimento_nrel() {
    const ZENIT_NREL: f64 = 50.11162;
    const AZIMUT_NREL: f64 = 194.34024;
    let sole = posizione(
        data(2003, 10, 17),
        12.0 + 30.0 / 60.0 + 30.0 / 3600.0,
        -7.0,
        39.742476,
        -105.1786,
        1830.14,
    )
    .unwrap();
    // The report runs with delta T = 67 s, 820 mbar and 11 °C; upstream fixes
    // delta T = 0 (sun_position.py:227) and the refraction at 1010 mbar and
    // 283 K (:1024-1030). Measured: zenith 50.107576, 0.0040 degrees under the
    // report, 0.0039 of it the refraction; azimuth 194.341237, 0.0010 over.
    // Dropping the refraction altogether would move the zenith by 0.02.
    let zenit = 90.0 - sole.altezza_gradi;
    assert!((zenit - ZENIT_NREL).abs() < 0.005, "zenit {zenit}");
    assert!(
        angolare(sole.azimut_gradi, AZIMUT_NREL) < 0.002,
        "azimut {}",
        sole.azimut_gradi
    );
}

/// The cases `posizione` and `altezza_massima_del_giorno` refuse rather than
/// answer wrong: a Data that is not a date, a number that is not finite, and a
/// year before 1583, whose Julian-calendar branch upstream has and the port
/// does not.
#[test]
fn il_sole_non_risponde_fuori_dal_suo_dominio() {
    let bastia = |data: Data, ora: f64, latitudine: f64| {
        (
            posizione(data, ora, 1.0, latitudine, 12.55, 213.0),
            altezza_massima_del_giorno(data, 1.0, latitudine, 12.55, 213.0),
        )
    };
    assert_eq!(bastia(data(2026, 4, 31), 12.0, 43.07), (None, None));
    assert_eq!(bastia(data(1582, 12, 31), 12.0, 43.07), (None, None));
    assert_eq!(bastia(data(2026, 4, 30), 12.0, f64::NAN), (None, None));
    assert_eq!(bastia(data(2026, 4, 30), f64::INFINITY, 43.07).0, None);
    // The first day of the Gregorian years is in, and so is the last instant
    // of 1582 carried into it.
    let (sole, altmax) = bastia(data(1583, 1, 1), 12.0, 43.07);
    assert!(sole.is_some() && altmax.is_some());
    assert!(bastia(data(1582, 12, 31), 36.0, 43.07).0.is_some());
}
