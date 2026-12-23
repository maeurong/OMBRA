//! The weather scalars of an Ora against upstream's wheel at the pin:
//! `tests/record/scalari.toml`, written once by `strumenti/record/genera.py scalari`.
//! Every field of `WeatherScalars` but `psi`; `patch_option` is not in the record
//! (upstream takes it from the shadow matrices) and is compared with the 2 that
//! upstream builds them with (`surface.py:1413`), not with the constant under test.
//!
//! One field departs from upstream on purpose: `direct_rad` is 0 where the sun at
//! the centre of the Ora is at 0 degrees or below and the record has direct
//! radiation, where upstream passes the record's through (maeurong/OMBRA#70).
//! Those cases are expected at 0, not at upstream's value.

mod comune;

use ombra::dominio::Data;
use ombra::meteo::{Epw, MeseGiornoOra, ValoriOrari};
use ombra::motore::WeatherScalars;
use ombra::scalari::{
    clearness_della_prima_notte, data_dell_etichetta, scalari_dell_ora, valori_in_f64,
    ClearnessPortato,
};
use ombra::sole::{altezza_massima_del_giorno, giorni_dopo, posizione, Luogo};
use std::path::Path;

/// Relative, on every `f32` field but the azimuth. Measured on this record, 52
/// cases, with `cargo test -p ombra --test scalari -- --nocapture`: the largest
/// gap is 5.7e-8 (`clearness_index`), the rounding of one `f32` (half a unit in
/// the last place is up to 6e-8). The bound is 2.4e-7, a little over four
/// roundings, 2^-22: a gap that size is not a rounding.
const TOLLERANZA: f64 = 2.4e-7;

/// The azimuth, in degrees, compared modulo 360 (Tromsø at midnight has 0 and
/// 360 for one direction). Measured: the largest gap is 1.4e-5 degrees, the
/// rounding of an `f32` near 360 (up to 1.5e-5). The bound is twice that.
const TOLLERANZA_AZIMUT_GRADI: f64 = 3e-5;

struct Caso {
    serie: String,
    data: Data,
    ora_epw: u32,
    luogo: Luogo,
    record: ValoriOrari,
    atteso: toml::Table,
}

fn numero(t: &toml::Table, chiave: &str) -> f64 {
    match t.get(chiave) {
        Some(toml::Value::Float(x)) => *x,
        Some(toml::Value::Integer(n)) => *n as f64,
        altro => panic!("record scalari: `{chiave}` non è un numero: {altro:?}"),
    }
}

fn intero(t: &toml::Table, chiave: &str) -> i64 {
    t.get(chiave)
        .and_then(toml::Value::as_integer)
        .unwrap_or_else(|| panic!("record scalari: `{chiave}` non è un intero"))
}

fn casi() -> Vec<Caso> {
    let record = comune::leggi_casi("scalari");
    let casi: Vec<Caso> = record["caso"]
        .as_array()
        .expect("manca `[[caso]]`")
        .iter()
        .map(|voce| {
            let c = voce.as_table().expect("ogni caso è una tabella");
            let (mese, giorno, ora) = (
                intero(c, "mese") as u32,
                intero(c, "giorno") as u32,
                intero(c, "ora") as u32,
            );
            Caso {
                serie: c["serie"].as_str().expect("`serie`").to_owned(),
                data: Data {
                    anno: intero(c, "anno") as i32,
                    mese,
                    giorno,
                },
                ora_epw: ora,
                luogo: Luogo {
                    latitudine: numero(c, "latitudine"),
                    longitudine: numero(c, "longitudine"),
                    fuso_ore: numero(c, "fuso_ore"),
                    quota_m: numero(c, "quota_m"),
                },
                record: ValoriOrari {
                    mese,
                    giorno,
                    ora,
                    temperatura_c: Some(numero(c, "temperatura_c")),
                    umidita_relativa: Some(numero(c, "umidita_relativa")),
                    globale_orizzontale_wm2: Some(numero(c, "globale_orizzontale_wm2")),
                    diretta_normale_wm2: Some(numero(c, "diretta_normale_wm2")),
                    diffusa_orizzontale_wm2: Some(numero(c, "diffusa_orizzontale_wm2")),
                    vento_ms: None,
                    direzione_vento_gradi: None,
                    pressione_hpa: Some(numero(c, "pressione_pa") / 100.0),
                },
                atteso: c.clone(),
            }
        })
        .collect();
    // Pinned: a generator that drops cases must not pass for one that agrees.
    assert_eq!(casi.len(), 52, "record scalari: numero di casi");
    casi
}

/// What one case yields, with the series it belongs to carried as upstream does:
/// each series starts from 1.0 (`timeseries.py:138`).
struct Risultato {
    scalari: WeatherScalars,
    portato_dopo: ClearnessPortato,
}

fn esegui(casi: &[Caso]) -> Vec<Risultato> {
    let da_capo = ClearnessPortato {
        valore: 1.0,
        da: None,
    };
    let mut portato = da_capo;
    // The series starts at the date of its first case.
    let mut serie: Option<(&str, Data)> = None;
    casi.iter()
        .map(|c| {
            let (_, inizio) = match serie {
                Some((nome, inizio)) if nome == c.serie => (nome, inizio),
                _ => {
                    portato = da_capo;
                    serie = Some((c.serie.as_str(), c.data));
                    (c.serie.as_str(), c.data)
                }
            };
            let r = esegui_ora(c, inizio, &portato);
            portato = r.portato_dopo;
            r
        })
        .collect()
}

fn ora_del_periodo(c: &Caso, inizio: Data) -> u32 {
    assert_eq!(
        (c.data.anno, c.data.mese),
        (inizio.anno, inizio.mese),
        "il record non attraversa i mesi"
    );
    (c.data.giorno - inizio.giorno) * 24 + c.ora_epw - 1
}

fn esegui_ora(c: &Caso, inizio: Data, portato: &ClearnessPortato) -> Risultato {
    let k = ora_del_periodo(c, inizio);
    let l = &c.luogo;
    let giorno_dell_ora = giorni_dopo(inizio, k / 24).expect("data valida");
    let sole = posizione(
        giorno_dell_ora,
        f64::from(k % 24) + 0.5,
        l.fuso_ore,
        l.latitudine,
        l.longitudine,
        l.quota_m,
    )
    .expect("sole");
    let etichetta = data_dell_etichetta(inizio, k).expect("data valida");
    let altmax = altezza_massima_del_giorno(
        etichetta,
        l.fuso_ore,
        l.latitudine,
        l.longitudine,
        l.quota_m,
    )
    .expect("altmax");
    let (scalari, portato_dopo) =
        scalari_dell_ora(&c.record, inizio, k, l, sole, altmax, portato).expect("scalari");
    Risultato {
        scalari,
        portato_dopo,
    }
}

/// Relative gap; infinities compare by equality first, because `inf - inf` is
/// NaN; a zero expected value compares absolutely.
fn scarto(nostro: f64, atteso: f64) -> f64 {
    if nostro == atteso {
        return 0.0;
    }
    if atteso.is_infinite() || nostro.is_infinite() || nostro.is_nan() {
        return f64::INFINITY;
    }
    let d = (nostro - atteso).abs();
    if atteso == 0.0 {
        d
    } else {
        d / atteso.abs()
    }
}

fn angolare(nostro: f64, atteso: f64) -> f64 {
    ((nostro - atteso + 180.0).rem_euclid(360.0) - 180.0).abs()
}

fn campi_f32(s: &WeatherScalars) -> [(&'static str, f32); 13] {
    [
        ("sun_altitude", s.sun_altitude),
        ("sun_zenith", s.sun_zenith),
        ("ta", s.ta),
        ("rh", s.rh),
        ("global_rad", s.global_rad),
        ("direct_rad", s.direct_rad),
        ("diffuse_rad", s.diffuse_rad),
        ("altmax", s.altmax),
        ("clearness_index", s.clearness_index),
        ("dectime", s.dectime),
        ("snup", s.snup),
        ("rad_g0", s.rad_g0),
        ("zen_deg", s.zen_deg),
    ]
}

#[test]
fn gli_scalari_coincidono_con_monte() {
    let casi = casi();
    let risultati = esegui(&casi);
    let mut massimi: std::collections::BTreeMap<&str, f64> = Default::default();
    let mut diretta_azzerata = 0;
    for (c, r) in casi.iter().zip(&risultati) {
        let dove = format!(
            "{} {}/{} ora {}",
            c.serie, c.data.giorno, c.data.mese, c.ora_epw
        );
        // Upstream's own sun decides the case, not the code under test.
        let sotto_l_orizzonte = numero(&c.atteso, "sun_altitude") <= 0.0
            && numero(&c.atteso, "diretta_normale_wm2") > 0.0;
        for (nome, valore) in campi_f32(&r.scalari) {
            if nome == "direct_rad" && sotto_l_orizzonte {
                diretta_azzerata += 1;
                assert_eq!(valore, 0.0, "{dove}: direct_rad non portata a zero (#70)");
                continue;
            }
            let s = scarto(f64::from(valore), numero(&c.atteso, nome));
            let m = massimi.entry(nome).or_insert(0.0);
            *m = m.max(s);
            assert!(
                s <= TOLLERANZA,
                "{dove}: {nome} {valore} contro {} (scarto {s:e})",
                numero(&c.atteso, nome)
            );
        }
        let az = angolare(
            f64::from(r.scalari.sun_azimuth),
            numero(&c.atteso, "sun_azimuth"),
        );
        let m = massimi.entry("sun_azimuth (gradi)").or_insert(0.0);
        *m = m.max(az);
        assert!(az <= TOLLERANZA_AZIMUT_GRADI, "{dove}: azimut, scarto {az}");
        assert_eq!(
            i64::from(r.scalari.jday),
            intero(&c.atteso, "jday"),
            "{dove}: jday"
        );
        assert_eq!(
            r.scalari.is_daytime,
            c.atteso["is_daytime"].as_bool().expect("is_daytime"),
            "{dove}: is_daytime"
        );
        assert_eq!(r.scalari.patch_option, 2);
    }
    // Pinned: the dawn of 15 and of 16 July, both with 30 W/m2 direct normal
    // and the sun at -2.50 and -2.68 degrees. A record that loses them must not
    // pass for one where OMBRA agrees with upstream.
    assert_eq!(diretta_azzerata, 2, "casi con la diretta portata a zero");
    for (nome, m) in massimi {
        eprintln!("scarto massimo {nome}: {m:e}");
    }
}

#[test]
fn l_alba_tiene_la_diffusa_e_azzera_la_diretta() {
    // Estate, hour 5: the sun is 2.5 degrees under the horizon at the centre of
    // the Ora, and the file has 12 W/m2 global, 30 direct normal, 10 diffuse.
    // The diffuse and the global are the file's; the direct is not (#70).
    let casi = casi();
    let risultati = esegui(&casi);
    let i = casi
        .iter()
        .position(|c| c.serie == "estate" && c.data.giorno == 15 && c.ora_epw == 5)
        .expect("l'ora d'alba");
    let (c, r) = (&casi[i], &risultati[i]);
    assert!(r.scalari.sun_altitude < 0.0);
    assert_eq!(f64::from(r.scalari.global_rad), 12.0);
    assert_eq!(f64::from(r.scalari.direct_rad), 0.0);
    assert_eq!(f64::from(r.scalari.diffuse_rad), 10.0);
    assert_eq!(c.record.diretta_normale_wm2, Some(30.0));
    assert!(!r.scalari.is_daytime);
    // Not daytime for the index either: the one the Ora carries is 1.0.
    assert_eq!(r.scalari.clearness_index, 1.0);
}

#[test]
fn dopo_mezzanotte_resta_l_ultimo_clearness_del_giorno() {
    let casi = casi();
    let risultati = esegui(&casi);
    let ora = |giorno: u32, ora_epw: u32| {
        casi.iter()
            .position(|c| c.serie == "estate" && c.data.giorno == giorno && c.ora_epw == ora_epw)
            .expect("il caso")
    };
    let sera = &risultati[ora(15, 20)];
    let notte = &risultati[ora(16, 1)];
    assert!(sera.scalari.clearness_index < 0.95, "la sera è coperta");
    assert_eq!(notte.scalari.clearness_index, sera.scalari.clearness_index);
    assert_ne!(notte.scalari.clearness_index, 1.0);
    assert_eq!(
        notte.portato_dopo.da,
        Some(MeseGiornoOra {
            mese: 7,
            giorno: 15,
            ora: 20
        })
    );
}

#[test]
fn l_ora_ventiquattro_e_il_giorno_dopo() {
    let casi = casi();
    let risultati = esegui(&casi);
    let i = casi
        .iter()
        .position(|c| c.serie == "fine-anno")
        .expect("il 31/12 ora 24");
    let (c, r) = (&casi[i], &risultati[i]);
    assert_eq!((c.data.mese, c.data.giorno, c.ora_epw), (12, 31, 24));
    assert_eq!(r.scalari.jday, 1);
    assert_eq!(r.scalari.dectime, 0.0);
    // The altmax of 1 January, not of 31 December.
    let l = &c.luogo;
    let del = |data| {
        altezza_massima_del_giorno(data, l.fuso_ore, l.latitudine, l.longitudine, l.quota_m)
            .expect("altmax")
    };
    let capodanno = Data {
        anno: 2022,
        mese: 1,
        giorno: 1,
    };
    assert_eq!(r.scalari.altmax, del(capodanno) as f32);
    assert_ne!(r.scalari.altmax, del(c.data) as f32);
    // And the Ora 24 of an ordinary day: dectime 0 and the day after's jday.
    let i = casi
        .iter()
        .position(|c| c.serie == "estate" && c.data.giorno == 15 && c.ora_epw == 24)
        .expect("il caso");
    assert_eq!(risultati[i].scalari.jday, 197);
    assert_eq!(risultati[i].scalari.dectime, 0.0);
}

#[test]
fn il_clearness_infinito_passa_nella_notte() {
    let casi = casi();
    let risultati = esegui(&casi);
    let infiniti: Vec<usize> = casi
        .iter()
        .enumerate()
        .filter(|(_, c)| c.serie == "clearness-infinito")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(infiniti.len(), 3);
    // Hour 20: the sun at 0.0057 degrees, under the 0.01 of upstream.
    let primo = &risultati[infiniti[0]];
    assert!(primo.scalari.is_daytime);
    assert!(primo.scalari.clearness_index.is_infinite());
    for &i in &infiniti[1..] {
        assert!(!risultati[i].scalari.is_daytime);
        assert_eq!(risultati[i].scalari.clearness_index, f32::INFINITY);
        assert_eq!(risultati[i].portato_dopo.valore, f64::INFINITY);
    }
}

/// The three values computed in `f64` against the record, before the cut to
/// `f32`, which the record writes with 16-17 digits. Measured on the 52 cases
/// with `--nocapture`: the largest gaps are 2.9e-13 (`clearness_index`), 4.3e-13
/// (`rad_g0`) and 0 (`snup`). The bound is 1e-9.
const TOLLERANZA_F64: f64 = 1e-9;

#[test]
fn i_valori_in_f64_coincidono_con_monte_a_nove_cifre() {
    let casi = casi();
    let mut portato = ClearnessPortato {
        valore: 1.0,
        da: None,
    };
    let mut serie: Option<(&str, Data)> = None;
    let mut massimi = [0.0f64; 3];
    for c in &casi {
        let inizio = match serie {
            Some((nome, inizio)) if nome == c.serie => inizio,
            _ => {
                portato = ClearnessPortato {
                    valore: 1.0,
                    da: None,
                };
                serie = Some((c.serie.as_str(), c.data));
                c.data
            }
        };
        let k = ora_del_periodo(c, inizio);
        let l = &c.luogo;
        let sole = posizione(
            giorni_dopo(inizio, k / 24).expect("data"),
            f64::from(k % 24) + 0.5,
            l.fuso_ore,
            l.latitudine,
            l.longitudine,
            l.quota_m,
        )
        .expect("sole");
        let (v, dopo) = valori_in_f64(&c.record, inizio, k, l, sole, &portato).expect("valori");
        portato = dopo;
        for (i, (nome, nostro)) in [
            ("clearness_index", v.clearness_index),
            ("rad_g0", v.rad_g0),
            ("snup", v.snup),
        ]
        .into_iter()
        .enumerate()
        {
            let s = scarto(nostro, numero(&c.atteso, nome));
            massimi[i] = massimi[i].max(s);
            assert!(
                s <= TOLLERANZA_F64,
                "{} ora {}: {nome} scarto {s:e}",
                c.serie,
                c.ora_epw
            );
        }
    }
    for (nome, m) in ["clearness_index", "rad_g0", "snup"].iter().zip(massimi) {
        eprintln!("scarto massimo f64 {nome}: {m:e}");
    }
}

#[test]
fn senza_inizio_valido_o_con_un_altro_record_non_ci_sono_scalari() {
    let casi = casi();
    let c = &casi[0];
    let l = &c.luogo;
    let sole = posizione(
        c.data,
        0.5,
        l.fuso_ore,
        l.latitudine,
        l.longitudine,
        l.quota_m,
    )
    .expect("sole");
    let da_capo = ClearnessPortato {
        valore: 1.0,
        da: None,
    };
    let buono = scalari_dell_ora(&c.record, c.data, 0, l, sole, 60.0, &da_capo);
    assert!(buono.is_some());
    // 31 April is not a date.
    let falsa = Data {
        anno: 2021,
        mese: 4,
        giorno: 31,
    };
    assert!(scalari_dell_ora(&c.record, falsa, 0, l, sole, 60.0, &da_capo).is_none());
    // The record of hour 1 is not the record of the Ora 5.
    assert!(scalari_dell_ora(&c.record, c.data, 5, l, sole, 60.0, &da_capo).is_none());
}

#[test]
fn la_diretta_va_a_zero_col_sole_a_zero_gradi_e_non_sopra() {
    let casi = casi();
    let c = &casi[0];
    let mut record = c.record.clone();
    record.diretta_normale_wm2 = Some(30.0);
    let da_capo = ClearnessPortato {
        valore: 1.0,
        da: None,
    };
    let diretta = |altezza_gradi: f64| {
        let sole = ombra::sole::PosizioneSolare {
            altezza_gradi,
            azimut_gradi: 60.0,
        };
        let (s, _) =
            scalari_dell_ora(&record, c.data, 0, &c.luogo, sole, 60.0, &da_capo).expect("scalari");
        s.direct_rad
    };
    assert_eq!(diretta(0.0), 0.0, "a 0 gradi");
    assert_eq!(diretta(-0.01), 0.0, "sotto l'orizzonte");
    assert_eq!(diretta(0.01), 30.0, "appena sopra resta quella del file");
}

const INTESTAZIONE: &str = "LOCATION,Bastia Umbra,-,ITA,IGDG,161810,43.07,12.55,1.0,213.0\n\
    r2,ignorata\nr3,ignorata\nr4,ignorata\nr5,ignorata\nr6,ignorata\nr7,ignorata\nr8,ignorata\n";

fn luogo_di_bastia() -> Luogo {
    Luogo {
        latitudine: 43.07,
        longitudine: 12.55,
        fuso_ore: 1.0,
        quota_m: 213.0,
    }
}

/// Close to Tromsø, where on 14 July the sun is still over the horizon at the
/// centre of hour 24.
fn luogo_del_sole_di_mezzanotte() -> Luogo {
    Luogo {
        latitudine: 69.65,
        longitudine: 18.96,
        fuso_ore: 1.0,
        quota_m: 0.0,
    }
}

/// A record whose global radiation is always 50 W/m2: day or night is then the
/// sun's alone. `pressione` is the field as the file writes it.
fn riga(mese: u32, giorno: u32, ora: u32, pressione: &str) -> String {
    format!(
        "2005,{mese},{giorno},{ora},0,?9?9,10.0,7.2,70,{pressione},9999,9999,290,50,0,50,\
         999900,999900,999900,99990,45,4.0,1,1,999.0,999,9,999999999,0,0.0000,0,88,999.000,999.0,99.0\n"
    )
}

/// `senza_pressione` says which records the file leaves without a pressure.
fn epw_con(giorni: &[(u32, u32)], senza_pressione: impl Fn(u32, u32, u32) -> bool) -> Epw {
    let mut testo = String::from(INTESTAZIONE);
    for &(mese, giorno) in giorni {
        for ora in 1..=24 {
            let pressione = if senza_pressione(mese, giorno, ora) {
                "999999"
            } else {
                "101300"
            };
            testo.push_str(&riga(mese, giorno, ora, pressione));
        }
    }
    Epw::da_testo(Path::new("prova.epw"), &testo).expect("EPW di prova")
}

fn epw(giorni: &[(u32, u32)]) -> Epw {
    epw_con(giorni, |_, _, _| false)
}

fn anno() -> Vec<(u32, u32)> {
    let lunghezze = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    (1..=12u32)
        .flat_map(|m| (1..=lunghezze[m as usize - 1]).map(move |g| (m, g)))
        .collect()
}

/// The clearness index `scalari_dell_ora` gives the Ora of record `da`, in a
/// Periodo that starts on `inizio_del_giorno` (the day of that record, in the
/// year the search has to give it), with the sun computed as the Corsa does.
fn clearness_dell_ora(f: &Epw, inizio_del_giorno: Data, da: MeseGiornoOra, luogo: &Luogo) -> f64 {
    assert_eq!(
        (inizio_del_giorno.mese, inizio_del_giorno.giorno),
        (da.mese, da.giorno)
    );
    let record = f
        .ore_dal(inizio_del_giorno, 24)
        .expect("il giorno intero")
        .into_iter()
        .find(|r| r.ora == da.ora)
        .expect("il record");
    let k = da.ora - 1;
    let sole = posizione(
        inizio_del_giorno,
        f64::from(k) + 0.5,
        luogo.fuso_ore,
        luogo.latitudine,
        luogo.longitudine,
        luogo.quota_m,
    )
    .expect("sole");
    let da_capo = ClearnessPortato {
        valore: 1.0,
        da: None,
    };
    let (s, _) = scalari_dell_ora(record, inizio_del_giorno, k, luogo, sole, 0.0, &da_capo)
        .expect("scalari");
    f64::from(s.clearness_index)
}

fn vicini(a: f64, b: f64) -> bool {
    a == b || ((a - b) / b).abs() <= TOLLERANZA
}

#[test]
fn senza_una_sera_il_clearness_e_uno() {
    let f = epw(&[(7, 15)]);
    let inizio = Data {
        anno: 2021,
        mese: 7,
        giorno: 15,
    };
    let p = clearness_della_prima_notte(&f, inizio, &luogo_di_bastia());
    assert_eq!(p.valore, 1.0);
    assert_eq!(p.da, None);
}

#[test]
fn la_sera_si_cerca_sul_cerchio_solo_per_un_anno_intero() {
    let inizio = Data {
        anno: 2021,
        mese: 1,
        giorno: 1,
    };
    let l = luogo_di_bastia();
    let intero = epw(&anno());
    let p = clearness_della_prima_notte(&intero, inizio, &l);
    let da = p.da.expect("la sera del 31 dicembre");
    assert_eq!((da.mese, da.giorno), (12, 31));
    assert!((14..=17).contains(&da.ora), "ora {}", da.ora);
    // The evening is of 2020: the file closes the circle on the year before.
    let dicembre = Data {
        anno: 2020,
        mese: 12,
        giorno: 31,
    };
    let atteso = clearness_dell_ora(&intero, dicembre, da, &l);
    assert!(vicini(p.valore, atteso), "{} contro {atteso}", p.valore);
    // The same file cut at 30 December: the hour before 1 January is not in it.
    let mut giorni = anno();
    giorni.pop();
    let troncato = epw(&giorni);
    let p = clearness_della_prima_notte(&troncato, inizio, &l);
    assert_eq!((p.valore, p.da), (1.0, None));
}

#[test]
fn la_sera_prima_dentro_il_file_si_trova_senza_cerchio() {
    // Not the circle: 15 July is in the file, and so is the evening before 16 July.
    let f = epw(&[(7, 15), (7, 16)]);
    let inizio = Data {
        anno: 2021,
        mese: 7,
        giorno: 16,
    };
    let l = luogo_di_bastia();
    let p = clearness_della_prima_notte(&f, inizio, &l);
    // The latest record of the day with the sun up at its centre: hour 20, as the
    // record of the series says (altitude 2.2 degrees at 19:30; hour 21 is under).
    assert_eq!(
        p.da,
        Some(MeseGiornoOra {
            mese: 7,
            giorno: 15,
            ora: 20
        })
    );
    let quindici = Data {
        anno: 2021,
        mese: 7,
        giorno: 15,
    };
    let atteso = clearness_dell_ora(&f, quindici, p.da.expect("da"), &l);
    assert!(vicini(p.valore, atteso), "{} contro {atteso}", p.valore);
}

#[test]
fn l_ora_ventiquattro_della_sera_porta_il_giorno_dopo() {
    // Midnight sun: the latest day record before 15 July is hour 24 of the 14th,
    // whose jday, dectime and altmax are those of the 15th.
    let f = epw(&[(7, 14), (7, 15)]);
    let l = luogo_del_sole_di_mezzanotte();
    let inizio = Data {
        anno: 2021,
        mese: 7,
        giorno: 15,
    };
    let p = clearness_della_prima_notte(&f, inizio, &l);
    let da = p.da.expect("la sera del 14 luglio");
    assert_eq!((da.mese, da.giorno, da.ora), (7, 14, 24));
    let quattordici = Data {
        anno: 2021,
        mese: 7,
        giorno: 14,
    };
    let atteso = clearness_dell_ora(&f, quattordici, da, &l);
    assert!(p.valore.is_finite());
    assert!(vicini(p.valore, atteso), "{} contro {atteso}", p.valore);
}

#[test]
fn una_sera_senza_pressione_non_e_una_sera() {
    // From hour 15 to hour 24 of the 15th the file has no pressure: the evening
    // record the search can use is hour 14, and `da` says so.
    let f = epw_con(&[(7, 15), (7, 16)], |m, g, o| (m, g) == (7, 15) && o >= 15);
    let inizio = Data {
        anno: 2021,
        mese: 7,
        giorno: 16,
    };
    let l = luogo_di_bastia();
    let p = clearness_della_prima_notte(&f, inizio, &l);
    let da = p.da.expect("una sera piu' presto");
    assert_eq!((da.mese, da.giorno, da.ora), (7, 15, 14));
    let quindici = Data {
        anno: 2021,
        mese: 7,
        giorno: 15,
    };
    let atteso = clearness_dell_ora(&f, quindici, da, &l);
    assert!(vicini(p.valore, atteso), "{} contro {atteso}", p.valore);
}
