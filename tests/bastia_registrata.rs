//! The inputs of the Bastia Corse that the upstream wheel must receive
//! identical, exported to `tests/record/ingressi/`. The generator that records
//! upstream against them is `strumenti/record/genera.py`.
//!
//! The export writes into the repository, so it is `#[ignore]`. The test that
//! is not ignored reads every file back and compares it with what the
//! Derivazione gives now: if the Derivazione changes, it goes red and says to
//! export again.

mod comune;

use std::path::PathBuf;

use ndarray::Array2;
use ombra::derivazione::{deriva, ChiomeRiunite, Raster};
use ombra::dominio::Progetto;
use ombra::giornale::somma_di_controllo;
use ombra::suolo::{classe_di_monte, SOTTO_EDIFICIO};

const SCENARIO: &str = "stato-di-fatto";
const COMANDO: &str =
    "cargo test -p ombra --test bastia_registrata -- --ignored esporta_gli_ingressi_per_monte";

/// One raster of one Periodo, with the name of its file under `ingressi/`.
struct Ingresso {
    nome: String,
    nota: String,
    campo: Raster,
}

fn byte_di(campo: &Raster) -> Vec<u8> {
    campo.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// The five rasters for every Periodo of the case. A raster whose bytes are the
/// same in every Periodo is given once, under its bare name.
fn ingressi() -> Vec<Ingresso> {
    let progetto: Progetto = comune::caso_con_meteo_sintetico();
    let scenario = progetto
        .scenari
        .iter()
        .find(|s| s.nome == SCENARIO)
        .expect("lo Scenario com'e' c'e' nel caso di Bastia");
    // (raster name, per-Periodo rasters)
    let mut per_raster: Vec<(&str, Vec<(String, Raster)>)> = [
        "superficie",
        "chiome",
        "zona-tronco",
        "classi-di-monte",
        "costruite",
    ]
    .iter()
    .map(|n| (*n, Vec::new()))
    .collect();
    for periodo in &progetto.periodi {
        let r = deriva(&progetto.griglia, scenario, periodo).expect("la Derivazione di Bastia");
        let costruite = &r.modello_di_superficie - &r.modello_di_terreno;
        let dim = r.modello_di_superficie.dim();
        let (chiome, zona_tronco) = match ChiomeRiunite::da_strati(&r.strati_di_chioma) {
            Some(c) => (c.chiome, c.zona_tronco),
            None => (
                Array2::from_elem(dim, f32::NAN),
                Array2::from_elem(dim, f32::NAN),
            ),
        };
        let classi = Array2::from_shape_fn(dim, |ix| {
            let c = if costruite[ix] > 0.0 {
                SOTTO_EDIFICIO
            } else {
                classe_di_monte(r.classi_di_superficie[ix])
            };
            f32::from(c.codice)
        });
        let campi = [
            r.modello_di_superficie,
            chiome,
            zona_tronco,
            classi,
            costruite,
        ];
        for ((_, lista), campo) in per_raster.iter_mut().zip(campi) {
            lista.push((periodo.nome.clone(), campo));
        }
    }
    let mut fuori = Vec::new();
    for (raster, lista) in per_raster {
        let uguali = lista
            .windows(2)
            .all(|w| byte_di(&w[0].1) == byte_di(&w[1].1));
        if uguali {
            let nomi: Vec<&str> = lista.iter().map(|(p, _)| p.as_str()).collect();
            let campo = lista[0].1.clone();
            fuori.push(Ingresso {
                nome: format!("ingressi/{raster}"),
                nota: format!(
                    "Identical bytes for every Periodo ({}), written once.",
                    nomi.join(", ")
                ),
                campo,
            });
        } else {
            for (periodo, campo) in lista {
                fuori.push(Ingresso {
                    nome: format!("ingressi/{raster}-{periodo}"),
                    nota: format!("Periodo {periodo}."),
                    campo,
                });
            }
        }
    }
    fuori
}

fn percorso(nome: &str, estensione: &str) -> PathBuf {
    comune::cartella().join(format!("{nome}.{estensione}"))
}

#[test]
#[ignore = "writes tests/record/ingressi/ into the repository"]
fn esporta_gli_ingressi_per_monte() {
    std::fs::create_dir_all(comune::cartella().join("ingressi")).expect("cartella ingressi");
    for i in ingressi() {
        let byte = byte_di(&i.campo);
        let (righe, colonne) = i.campo.dim();
        let nota = format!(
            "Input of the upstream wheel, Scenario {SCENARIO} (the uniform variant has the same rasters: it differs only in the transmissivity, which is a scalar and not a raster). {} Rows run from north: row 0 is the northernmost. NaN means no tree on that cell, and upstream wants its own convention for it.",
            i.nota
        );
        let toml = format!(
            "comando = \"{COMANDO}\"\nnota = \"{nota}\"\nforma = [{righe}, {colonne}]\nsha256 = \"{}\"\n",
            somma_di_controllo(&byte)
        );
        std::fs::write(percorso(&i.nome, "f32"), &byte).expect("scrittura .f32");
        std::fs::write(percorso(&i.nome, "toml"), toml).expect("scrittura .toml");
    }
}

#[test]
fn gli_ingressi_registrati_sono_quelli_che_la_derivazione_da_adesso() {
    for i in ingressi() {
        let (_, letto) = comune::leggi_campo(&i.nome);
        assert_eq!(
            letto.shape(),
            [i.campo.nrows(), i.campo.ncols()],
            "{}: forma diversa. Rigenera con: {COMANDO}",
            i.nome
        );
        let attesi = byte_di(&i.campo);
        let trovati: Vec<u8> = letto.iter().flat_map(|v| v.to_le_bytes()).collect();
        assert!(
            attesi == trovati,
            "{}: la Derivazione non da piu' il raster registrato. Rigenera con: {COMANDO}",
            i.nome
        );
    }
}
