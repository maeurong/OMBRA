//! The ground properties against upstream's wheel at the pin:
//! `tests/record/suolo.toml`, written once by `strumenti/record/genera.py suolo`.
//! The record carries upstream's classes 0, 1, 2, 5, 6 and 7 only.

mod comune;

use ndarray::{arr2, Array2};
use ombra::derivazione::{
    CLASSE_ACQUA, CLASSE_ERBA, CLASSE_NESSUNA, CLASSE_PAVIMENTATO, CLASSE_TERRENO_NUDO,
};
use ombra::suolo::{
    classe_di_monte, proprieta_del_suolo, ClasseDiMonte, RIEMPIMENTO, SOTTO_EDIFICIO,
};

fn numero(caso: &toml::Table, chiave: &str) -> f64 {
    match caso.get(chiave) {
        Some(toml::Value::Float(x)) => *x,
        altro => panic!("record suolo: `{chiave}` non è un float: {altro:?}"),
    }
}

/// The class of upstream a record case belongs to, as OMBRA has it.
fn nostra(codice: i64) -> ClasseDiMonte {
    match codice {
        0 => classe_di_monte(CLASSE_NESSUNA),
        1 => classe_di_monte(CLASSE_PAVIMENTATO),
        2 => SOTTO_EDIFICIO,
        5 => classe_di_monte(CLASSE_ERBA),
        6 => classe_di_monte(CLASSE_TERRENO_NUDO),
        7 => classe_di_monte(CLASSE_ACQUA),
        altro => panic!("record suolo: classe {altro} fuori dalle sei attese"),
    }
}

#[test]
fn le_classi_di_ombra_vanno_nelle_classi_di_monte() {
    assert_eq!(classe_di_monte(CLASSE_NESSUNA).codice, 0);
    assert_eq!(classe_di_monte(CLASSE_PAVIMENTATO).codice, 1);
    assert_eq!(classe_di_monte(CLASSE_ERBA).codice, 5);
    assert_eq!(classe_di_monte(CLASSE_TERRENO_NUDO).codice, 6);
    assert_eq!(classe_di_monte(CLASSE_ACQUA).codice, 7);
    assert_eq!(SOTTO_EDIFICIO.codice, 2);
}

#[test]
fn i_valori_del_suolo_coincidono_con_monte() {
    let record = comune::leggi_casi("suolo");
    let casi = record["caso"].as_array().expect("manca `[[caso]]`");
    // Pinned: a generator that drops a class must not pass for one that agrees.
    assert_eq!(casi.len(), 6, "record suolo: numero di casi");
    for voce in casi {
        let c = voce.as_table().expect("ogni caso è una tabella");
        let codice = c["classe"].as_integer().expect("`classe`");
        let n = nostra(codice);
        assert_eq!(i64::from(n.codice), codice);
        // Exact: the record is the f32 grid widened to f64, and so are ours.
        assert_eq!(f64::from(n.albedo), numero(c, "albedo"), "albedo {codice}");
        assert_eq!(
            f64::from(n.emissivita),
            numero(c, "emissivita"),
            "emissività {codice}"
        );
        assert_eq!(f64::from(n.tgk), numero(c, "tgk"), "tgk {codice}");
        assert_eq!(f64::from(n.tstart), numero(c, "tstart"), "tstart {codice}");
        assert_eq!(
            f64::from(n.tmaxlst),
            numero(c, "tmaxlst"),
            "tmaxlst {codice}"
        );
        // The line cited is the line of the class, as the table of upstream
        // numbers its rows: class 0 at 1959, class 7 at 1966.
        let riga = format!("pysrc/solweig/models/surface.py:{}", 1959 + codice);
        assert_eq!(n.riga, riga, "riga di monte della classe {codice}");
    }
}

#[test]
fn un_valore_fuori_dalla_tabella_prende_i_valori_di_riempimento_di_monte() {
    // The Derivazione never produces it. Upstream's fill (surface.py:1970-1974)
    // is what a cell no id matches keeps; the class 3 and 4 of upstream, the
    // record's blind spot, are not reached from OMBRA's side at all.
    for fuori in [5, 100, 255] {
        let n = classe_di_monte(fuori);
        assert_eq!(n.codice, 255);
        assert_eq!(
            (n.albedo, n.emissivita, n.tgk, n.tstart, n.tmaxlst),
            (0.15, 0.95, 0.37, -3.41, 15.0)
        );
    }
}

#[test]
fn le_celle_senza_classe_si_contano_sotto_riempimento() {
    let classi = arr2(&[[CLASSE_ERBA, 9, 255]]);
    let (suolo, conteggio) = proprieta_del_suolo(&classi, &Array2::zeros((1, 3)));
    assert_eq!(conteggio.per_classe.get(RIEMPIMENTO), Some(&2));
    assert_eq!(conteggio.per_classe.get("5"), Some(&1));
    assert_eq!(conteggio.per_classe.len(), 2);
    assert_eq!(suolo.albedo[[0, 1]], 0.15);
    assert_eq!(suolo.albedo[[0, 2]], 0.15);
}

#[test]
fn sotto_un_edificio_vale_la_classe_due() {
    // Two rows, three columns, and the built cell off the diagonal: a transposed
    // read would take the wrong cell, or fall off the grid.
    let classi = arr2(&[
        [CLASSE_ACQUA, CLASSE_ERBA, CLASSE_NESSUNA],
        [CLASSE_ACQUA, CLASSE_ERBA, CLASSE_TERRENO_NUDO],
    ]);
    let costruite = arr2(&[[0.0f32, 0.0, 0.0], [0.0, 0.1, 0.0]]);
    let (suolo, conteggio) = proprieta_del_suolo(&classi, &costruite);
    assert_eq!(suolo.albedo[[1, 1]], SOTTO_EDIFICIO.albedo);
    assert_eq!(suolo.emissivita[[1, 1]], SOTTO_EDIFICIO.emissivita);
    assert_eq!(suolo.tgk[[1, 1]], SOTTO_EDIFICIO.tgk);
    assert_eq!(suolo.tstart[[1, 1]], SOTTO_EDIFICIO.tstart);
    assert_eq!(suolo.tmaxlst[[1, 1]], SOTTO_EDIFICIO.tmaxlst);
    // The same class one row up, not built: grass, class 5.
    assert_eq!(suolo.albedo[[0, 1]], classe_di_monte(CLASSE_ERBA).albedo);
    assert_eq!(suolo.tmaxlst[[0, 0]], 12.0);
    let attesa: Vec<(&str, usize)> = vec![("0", 1), ("2", 1), ("5", 1), ("6", 1), ("7", 2)];
    let trovata: Vec<(&str, usize)> = conteggio
        .per_classe
        .iter()
        .map(|(k, v)| (k.as_str(), *v))
        .collect();
    assert_eq!(trovata, attesa);
}

#[test]
fn le_cinque_griglie_hanno_la_forma_delle_classi() {
    let classi = Array2::from_elem((3, 4), CLASSE_PAVIMENTATO);
    let (suolo, conteggio) = proprieta_del_suolo(&classi, &Array2::zeros((3, 4)));
    for g in [
        &suolo.albedo,
        &suolo.emissivita,
        &suolo.tgk,
        &suolo.tstart,
        &suolo.tmaxlst,
    ] {
        assert_eq!(g.dim(), (3, 4));
    }
    assert_eq!(conteggio.per_classe.get("1"), Some(&12));
}
