//! The thermal state one Ora hands to the next, against upstream's wheel at the
//! pin: `tests/record/stato.toml`, written once by `strumenti/record/genera.py stato`.
//! The state after the step has no record (it needs the step to run in the
//! wheel); the unit tests below cover it.

mod comune;

use ombra::motore::StatoTermico;
use ombra::stato_termico::{dopo_il_passo, iniziale};

fn numero(caso: &toml::Table, chiave: &str) -> f64 {
    match caso.get(chiave) {
        Some(toml::Value::Float(x)) => *x,
        altro => panic!("record stato: `{chiave}` non è un float: {altro:?}"),
    }
}

/// A state with every field distinct from the ones `dopo_il_passo` may touch.
fn stato_con_valori(firstdaytime: i32) -> StatoTermico {
    let mut s = iniziale((2, 3));
    s.firstdaytime = firstdaytime;
    s.timeadd = 0.5;
    s.tgmap1.fill(1.0);
    s.tgmap1_e.fill(2.0);
    s.tgmap1_s.fill(3.0);
    s.tgmap1_w.fill(4.0);
    s.tgmap1_n.fill(5.0);
    s.tgout1.fill(6.0);
    s
}

fn raster_uguali(a: &StatoTermico, b: &StatoTermico) {
    assert_eq!(a.tgmap1, b.tgmap1);
    assert_eq!(a.tgmap1_e, b.tgmap1_e);
    assert_eq!(a.tgmap1_s, b.tgmap1_s);
    assert_eq!(a.tgmap1_w, b.tgmap1_w);
    assert_eq!(a.tgmap1_n, b.tgmap1_n);
    assert_eq!(a.tgout1, b.tgout1);
    assert_eq!(a.timestep_dec, b.timestep_dec);
}

#[test]
fn lo_stato_iniziale_coincide_con_monte() {
    let record = comune::leggi_casi("stato");
    let casi = record["caso"].as_array().expect("manca `[[caso]]`");
    assert_eq!(casi.len(), 1, "record stato: numero di casi");
    let c = casi[0].as_table().expect("ogni caso è una tabella");
    let righe = usize::try_from(c["righe"].as_integer().expect("`righe`")).expect("righe >= 0");
    let colonne =
        usize::try_from(c["colonne"].as_integer().expect("`colonne`")).expect("colonne >= 0");
    let s = iniziale((righe, colonne));
    // `firstdaytime` is i32 here and a float in the record: 1.0 is 1.
    assert_eq!(f64::from(s.firstdaytime), numero(c, "firstdaytime"));
    assert_eq!(f64::from(s.timeadd), numero(c, "timeadd"));
    // Not `timestep_dec_di_initial` (0.0): the series assigns 1/24 right after
    // `ThermalState.initial` (timeseries.py:587-588), so that is what the step sees.
    // The field is f32, hence the record cast to f32.
    assert_eq!(s.timestep_dec, numero(c, "timestep_dec") as f32);
    for (nome, raster) in [
        ("tgmap1", &s.tgmap1),
        ("tgmap1_e", &s.tgmap1_e),
        ("tgmap1_s", &s.tgmap1_s),
        ("tgmap1_w", &s.tgmap1_w),
        ("tgmap1_n", &s.tgmap1_n),
        ("tgout1", &s.tgout1),
    ] {
        assert_eq!(raster.dim(), (righe, colonne), "forma di {nome}");
        let atteso = numero(c, nome) as f32;
        assert!(raster.iter().all(|&v| v == atteso), "{nome} uniforme");
    }
}

#[test]
fn di_notte_firstdaytime_torna_a_uno() {
    let s = stato_con_valori(0);
    let dopo = dopo_il_passo(s.clone(), -5.0);
    assert_eq!(dopo.firstdaytime, 1);
    assert_eq!(dopo.timeadd, 0.0);
    raster_uguali(&dopo, &s);
}

#[test]
fn il_sole_esattamente_all_orizzonte_e_notte() {
    // upstream `is_daytime` is `sun_altitude > 0` (weather.py:290-292).
    let dopo = dopo_il_passo(stato_con_valori(0), 0.0);
    assert_eq!(dopo.firstdaytime, 1);
    assert_eq!(dopo.timeadd, 0.0);
}

#[test]
fn un_centesimo_di_grado_decide_il_giorno_dalla_notte() {
    assert_eq!(dopo_il_passo(stato_con_valori(1), 0.01).firstdaytime, 0);
    let notte = dopo_il_passo(stato_con_valori(0), -0.01);
    assert_eq!((notte.firstdaytime, notte.timeadd), (1, 0.0));
}

#[test]
fn un_sole_nan_e_notte_come_a_monte() {
    // `NaN > 0` is false upstream too (weather.py:292).
    let dopo = dopo_il_passo(stato_con_valori(0), f64::NAN);
    assert_eq!((dopo.firstdaytime, dopo.timeadd), (1, 0.0));
}

#[test]
fn di_giorno_firstdaytime_va_a_zero() {
    let s = stato_con_valori(1);
    let dopo = dopo_il_passo(s.clone(), 30.0);
    assert_eq!(dopo.firstdaytime, 0);
    assert_eq!(dopo.timeadd, s.timeadd);
    raster_uguali(&dopo, &s);
}

#[test]
fn sole_di_mezzanotte_non_azzera_mai() {
    let mut s = iniziale((2, 3));
    for ora in 0..24 {
        s = dopo_il_passo(s, 10.0);
        assert_eq!(s.firstdaytime, 0, "dopo l'Ora {ora}");
    }
}
