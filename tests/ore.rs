//! How an Ora is written: as an ISO 8601 interval for the Giornale, and as a
//! day column and an hour column for a view.

use ombra::dominio::Data;
use ombra::lingua::{INGLESE, ITALIANO};
use ombra::ore::{fuso_utc, giorno_dell_ora, intervallo_iso, vista};

fn d(anno: i32, mese: u32, giorno: u32) -> Data {
    Data { anno, mese, giorno }
}

fn iso(inizio: Data, ora: u32, fuso: f64) -> String {
    intervallo_iso(inizio, ora, fuso).expect("a real date")
}

#[test]
fn la_prima_ora_del_periodo() {
    assert_eq!(iso(d(2026, 6, 21), 0, 1.0), "2026-06-21T00:00+01:00/PT1H");
}

#[test]
fn l_ora_dodici() {
    assert_eq!(iso(d(2026, 6, 21), 12, 1.0), "2026-06-21T12:00+01:00/PT1H");
}

#[test]
fn l_ora_dopo_mezzanotte_cambia_giorno() {
    assert_eq!(iso(d(2026, 6, 21), 24, 1.0), "2026-06-22T00:00+01:00/PT1H");
}

#[test]
fn l_ultima_ora_dell_anno_passa_all_anno_dopo() {
    assert_eq!(iso(d(2026, 12, 31), 23, 1.0), "2026-12-31T23:00+01:00/PT1H");
    assert_eq!(iso(d(2026, 12, 31), 24, 1.0), "2027-01-01T00:00+01:00/PT1H");
}

#[test]
fn il_ventinove_febbraio() {
    assert_eq!(iso(d(2028, 2, 28), 24, 1.0), "2028-02-29T00:00+01:00/PT1H");
    assert_eq!(iso(d(2024, 2, 28), 24, 1.0), "2024-02-29T00:00+01:00/PT1H");
    assert_eq!(iso(d(2026, 2, 28), 24, 1.0), "2026-03-01T00:00+01:00/PT1H");
}

#[test]
fn un_fuso_non_intero() {
    let inizio = d(2026, 6, 21);
    assert_eq!(iso(inizio, 0, 5.5), "2026-06-21T00:00+05:30/PT1H");
    assert_eq!(iso(inizio, 0, 5.75), "2026-06-21T00:00+05:45/PT1H");
    assert_eq!(iso(inizio, 0, -3.5), "2026-06-21T00:00-03:30/PT1H");
    assert_eq!(iso(inizio, 0, 0.0), "2026-06-21T00:00+00:00/PT1H");
}

#[test]
fn la_vista() {
    let inizio = d(2026, 6, 21);
    assert_eq!(
        vista(inizio, 12, &ITALIANO),
        Some(("21 giu".into(), "12–13".into()))
    );
    assert_eq!(
        vista(inizio, 12, &INGLESE),
        Some(("21 Jun".into(), "12–13".into()))
    );
    assert_eq!(
        vista(inizio, 23, &ITALIANO),
        Some(("21 giu".into(), "23–24".into()))
    );
}

#[test]
fn la_vista_dell_ora_ventiquattro_e_del_giorno_dopo() {
    assert_eq!(
        vista(d(2026, 6, 21), 24, &ITALIANO),
        Some(("22 giu".into(), "0–1".into()))
    );
}

#[test]
fn una_data_che_non_esiste_non_ha_scrittura() {
    for falsa in [
        d(2026, 4, 31),
        d(2026, 13, 1),
        d(2026, 2, 29),
        d(2026, 1, 0),
    ] {
        assert_eq!(intervallo_iso(falsa, 0, 1.0), None);
        assert_eq!(vista(falsa, 0, &ITALIANO), None);
        assert_eq!(giorno_dell_ora(falsa, 0), None);
    }
}

#[test]
fn il_giorno_dell_ora() {
    let inizio = d(2026, 12, 31);
    assert_eq!(giorno_dell_ora(inizio, 0), Some(inizio));
    assert_eq!(giorno_dell_ora(inizio, 23), Some(inizio));
    assert_eq!(giorno_dell_ora(inizio, 24), Some(d(2027, 1, 1)));
    assert_eq!(giorno_dell_ora(inizio, 47), Some(d(2027, 1, 1)));
    assert_eq!(giorno_dell_ora(inizio, 48), Some(d(2027, 1, 2)));
}

#[test]
fn un_fuso_che_non_e_un_fuso_non_ha_scrittura() {
    let inizio = d(2026, 6, 21);
    for fuso in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        24.5,
        -24.5,
        f64::MIN,
    ] {
        assert_eq!(intervallo_iso(inizio, 0, fuso), None, "fuso {fuso}");
    }
    assert_eq!(iso(inizio, 0, 24.0), "2026-06-21T00:00+24:00/PT1H");
}

#[test]
fn il_fuso_di_una_vista_ha_i_minuti_solo_quando_ci_sono() {
    for (fuso, atteso) in [
        (1.0, "UTC+1"),
        (0.0, "UTC+0"),
        (-3.0, "UTC-3"),
        (5.5, "UTC+5:30"),
        (5.75, "UTC+5:45"),
        (-9.5, "UTC-9:30"),
        (-0.5, "UTC-0:30"),
    ] {
        assert_eq!(fuso_utc(fuso).as_deref(), Some(atteso), "fuso {fuso}");
    }
}

#[test]
fn un_fuso_che_non_e_un_fuso_non_ha_scrittura_nella_vista() {
    for fuso in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        24.5,
        -24.5,
        f64::MIN,
    ] {
        assert_eq!(fuso_utc(fuso), None, "fuso {fuso}");
    }
}

#[test]
fn il_segno_resta_con_zero_ore() {
    assert_eq!(iso(d(2026, 6, 21), 0, -0.5), "2026-06-21T00:00-00:30/PT1H");
}

#[test]
fn il_fuso_si_arrotonda_non_si_tronca() {
    assert_eq!(
        iso(d(2026, 6, 21), 0, 1.0 / 3.0),
        "2026-06-21T00:00+00:20/PT1H"
    );
}
