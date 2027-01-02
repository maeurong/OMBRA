//! Builds the whole reference case — Casa Evolutiva, Bastia Umbra — as a
//! Progetto on disk, from the `.INX` of the course material plus the values
//! transcribed in `casi/bastia/valori-di-riferimento.toml`.
//!
//! Usage: `cargo run --bin costruisci_caso -- [cartella-di-uscita] [modello.INX]`
//!
//! Nothing here is written by hand next to what it generates: the generator owns
//! the Scenari and the Periodi, and removes the ones it no longer writes, so a
//! second run leaves the same tree of files as the first. It removes them after
//! the write and never before, because a Progetto deleted by a run that then
//! fails is a Progetto nobody has any more.

use std::collections::HashSet;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ombra::da_inx::{
    celle, centro_cella_m, maschere_superfici, progetto_da_inx, unisci_rettangoli,
};
use ombra::dominio::*;
use ombra::inx::{read_inx, Inx};
use ombra::lingua::per_il_terminale;
use ombra::progetto;
use ombra::specie;
use serde::Deserialize;

const RADICE: &str = env!("CARGO_MANIFEST_DIR");
const RIFERIMENTI: &str = "casi/bastia/valori-di-riferimento.toml";
const USCITA_PREDEFINITA: &str = "casi/bastia/progetto";
const NOME_PROGETTO: &str = "bastia";
/// The Scenario `LAB1.INX` holds, verified by reading the file and not deduced
/// from its name; see `[verifica_scenario]` in the reference values.
const STATO_DI_FATTO: &str = "stato-di-fatto";
const INTERVENTI: &str = "interventi";

/// The parts of `valori-di-riferimento.toml` the generator reads. Everything the
/// file holds beyond these is documentation for a reader, not input.
#[derive(Deserialize)]
struct Riferimenti {
    ingressi: Ingressi,
    punti_di_osservazione: Vec<PuntoDiRiferimento>,
    periodi: Vec<PeriodoDiRiferimento>,
}

#[derive(Deserialize)]
struct Ingressi {
    modello: PathBuf,
    meteo: PathBuf,
}

#[derive(Deserialize)]
struct PuntoDiRiferimento {
    id: u32,
    i: usize,
    j: usize,
}

#[derive(Deserialize)]
struct PeriodoDiRiferimento {
    nome: String,
    giorno: toml::value::Datetime,
    durata_ore: u32,
    direzione_vento_gradi: f64,
}

fn main() -> ExitCode {
    match costruisci() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("errore: {}", per_il_terminale(&e.to_string()));
            ExitCode::FAILURE
        }
    }
}

fn costruisci() -> Result<(), Box<dyn std::error::Error>> {
    let radice = Path::new(RADICE);
    let uscita = match std::env::args().nth(1) {
        Some(percorso) => PathBuf::from(percorso),
        None => radice.join(USCITA_PREDEFINITA),
    };
    let percorso = radice.join(RIFERIMENTI);
    let testo = std::fs::read_to_string(&percorso).map_err(|e| nel_file(&percorso, e))?;
    let riferimenti: Riferimenti = toml::from_str(&testo).map_err(|e| nel_file(&percorso, e))?;
    let modello = match std::env::args().nth(2) {
        Some(percorso) => PathBuf::from(percorso),
        None => radice.join(&riferimenti.ingressi.modello),
    };

    if !modello.exists() {
        eprintln!(
            "{}: non c'è.\n\
             È il modello del corso, che non è ridistribuibile e resta fuori dal repository \
             (vedi «materiale università/» in .gitignore).\n\
             Rimetti il file al suo posto, oppure indicane un altro:\n    \
             cargo run --bin costruisci_caso -- {} percorso/del/modello.INX",
            modello.display(),
            uscita.display()
        );
        std::process::exit(2);
    }
    let letto = read_inx(&modello)?;

    let mut caso = progetto_da_inx(&letto, NOME_PROGETTO, STATO_DI_FATTO)?;
    let passo_m = caso.griglia.passo_m;
    caso.punti = riferimenti
        .punti_di_osservazione
        .iter()
        .map(|p| PuntoDiOsservazione {
            id: p.id,
            posizione_m: centro_cella_m(p.i, p.j, passo_m),
            etichetta: format!("punto {} — cella {};{}", p.id, p.i, p.j),
        })
        .collect();
    caso.periodi = riferimenti
        .periodi
        .iter()
        .map(|p| periodo(p, &riferimenti.ingressi.meteo))
        .collect::<Result<_, _>>()?;
    caso.scenari
        .push(interventi(&caso.scenari[0], &letto, passo_m));

    // The write validates the whole Progetto before it touches the directory, so
    // a case that does not hold together leaves the previous one where it was.
    progetto::scrivi(&uscita, &caso)?;
    togli_orfani(&uscita, "scenari", caso.scenari.iter().map(|s| &s.nome))?;
    togli_orfani(&uscita, "periodi", caso.periodi.iter().map(|p| &p.nome))?;

    println!(
        "{}: {} Scenari, {} Periodi, {} punti di osservazione",
        uscita.display(),
        caso.scenari.len(),
        caso.periodi.len(),
        caso.punti.len()
    );
    let meteo = radice.join(&riferimenti.ingressi.meteo);
    if !meteo.exists() {
        println!(
            "{}: i Periodi scritti nominano questo file, che qui non c'è. Viene dal materiale \
             del corso, che non è ridistribuibile: chi clona il repository trova il percorso e \
             non il file.",
            meteo.display()
        );
    }
    Ok(())
}

/// `errore` with the path it is about: neither `std` nor the TOML reader says it.
fn nel_file(percorso: &Path, errore: impl std::fmt::Display) -> String {
    format!("{}: {errore}", percorso.display())
}

/// Removes the files of `sotto` that the Progetto no longer names.
///
/// After the write and not before, so that a run which fails leaves the previous
/// Progetto whole. Only the `.toml` files of the two directories the generator
/// writes: everything else under the Progetto, the Corse first of all, belongs to
/// whoever put it there. A removal that fails is reported and not swallowed —
/// a Scenario left behind under an old name is the orphan this exists to avoid.
fn togli_orfani<'a>(
    uscita: &Path,
    sotto: &str,
    nomi: impl Iterator<Item = &'a String>,
) -> Result<(), String> {
    let attesi: HashSet<String> = nomi.map(|nome| format!("{nome}.toml")).collect();
    let cartella = uscita.join(sotto);
    let voci = match std::fs::read_dir(&cartella) {
        Ok(voci) => voci,
        Err(errore) if errore.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(errore) => return Err(nel_file(&cartella, errore)),
    };
    for voce in voci {
        let percorso = voce.map_err(|e| nel_file(&cartella, e))?.path();
        let nome = percorso
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();
        if percorso.is_file() && nome.ends_with(".toml") && !attesi.contains(&nome) {
            std::fs::remove_file(&percorso).map_err(|e| nel_file(&percorso, e))?;
        }
    }
    Ok(())
}

/// The forcing lives in the `.SIMX` file, which the course material does not
/// have, so a Periodo comes from the values transcribed from the report.
fn periodo(r: &PeriodoDiRiferimento, meteo: &Path) -> Result<Periodo, String> {
    let giorno = r
        .giorno
        .date
        .ok_or_else(|| format!("periodo «{}»: «giorno» non è una data", r.nome))?;
    Ok(Periodo {
        nome: r.nome.clone(),
        meteo: meteo.to_path_buf(),
        ore: r.durata_ore,
        direzione_vento_gradi: Some(r.direzione_vento_gradi),
        inizio: Data {
            anno: i32::from(giorno.year),
            mese: u32::from(giorno.month),
            giorno: u32::from(giorno.day),
        },
    })
}

/// The pool of the report, in ENVI-met cell indices: its columns and its rows.
///
/// Read off the figure of the ground on page 2, where it is a full rectangle south
/// of the simplex.
const VASCA_I: RangeInclusive<usize> = 29..=41;
const VASCA_J: RangeInclusive<usize> = 7..=15;

/// The species the reconstruction plants where the report has its codes H2 and H4.
/// The `plantID` behind either code is in the ENVI-met plant database, which the
/// course material does not have. Inventing `0000H2` would put a six-character
/// identifier that looks like an ENVI-met one into a Progetto somebody may publish,
/// so the reconstruction uses two species the model itself contains and says, in
/// the Provenienza of the Scenario, that they stand in for the report's.
const AL_POSTO_DI_H2: &str = "020060";
const AL_POSTO_DI_H4: &str = "0000PR";

/// The hedges of the report, in ENVI-met cell indices: the species planted, the
/// columns and the rows of each strip. No two strips share a cell.
///
/// Read off the eight maps on the right of pages 3 to 5, which draw the hedges in
/// green and agree on every one of the 243 cells. The green is the same for both
/// codes: which is which comes from the text, where H4 stands against the
/// buildings and H2 along the boundary and above the duplexes. Above means north
/// on the plan, the strips at j 41-42, and not on the roofs: the plan of the
/// interventions draws those as bare as the plan of the survey does.
const SIEPI: [(&str, RangeInclusive<usize>, RangeInclusive<usize>); 10] = [
    (AL_POSTO_DI_H2, 1..=50, 50..=50),
    (AL_POSTO_DI_H2, 1..=1, 46..=49),
    (AL_POSTO_DI_H2, 11..=24, 41..=42),
    (AL_POSTO_DI_H2, 31..=44, 41..=42),
    (AL_POSTO_DI_H4, 11..=23, 33..=33),
    (AL_POSTO_DI_H4, 32..=44, 33..=33),
    (AL_POSTO_DI_H4, 21..=34, 17..=17),
    (AL_POSTO_DI_H2, 40..=50, 2..=3),
    (AL_POSTO_DI_H2, 3..=26, 2..=2),
    (AL_POSTO_DI_H2, 4..=50, 1..=1),
];

/// The Scenario of the proposed mitigations: the surveyed one, with the hedges and
/// the pool where the figures of the report show them, because its own `.INX` is
/// not in the course material.
///
/// Rebuilt and not surveyed: the figures give the cells, and neither the species,
/// nor the heights, nor the soil profile of the water. It exists to measure how
/// much work a second Scenario costs the Motore, not to publish a result, and the
/// Provenienza of the Scenario says so once for every object that does not say
/// otherwise. Nothing here draws a random number: the geometry of a Scenario is a
/// discrete outcome, and two machines must write the same file.
///
/// Every surveyed tree stays, also where a hedge or the pool takes its cell: the
/// two plans on page 2 of the report differ in the hedges alone. The cells are
/// those of Bastia, so on a model of another shape the ones outside the grid or
/// built on are dropped.
fn interventi(fatto: &Scenario, letto: &Inx, passo_m: f64) -> Scenario {
    let (nx, ny) = (letto.geometry.grids_i, letto.geometry.grids_j);
    let costruita = |i: usize, j: usize| {
        letto
            .z_top
            .as_ref()
            .and_then(|z| z.at(i, j))
            .is_some_and(|&h| h > 0.0)
    };
    let libere = || celle(nx, ny).filter(|&(i, j)| !costruita(i, j));

    let mut scenario = fatto.clone();
    scenario.nome = INTERVENTI.to_owned();
    scenario.derivato_da = Some(fatto.nome.clone());
    scenario.provenienza = Provenienza {
        origine: format!(
            "ricostruito dalla relazione, non rilevato: serve a misurare il carico di calcolo, \
             non a pubblicare un risultato. Le celle delle siepi e dello specchio d'acqua si \
             leggono nelle figure (LA01.pdf, pagine 2-5). Restano ignoti le specie dietro i \
             codici H2 e H4, le loro altezze e il profilo di suolo dell'acqua. Al posto di quelle \
             specie ci sono due specie del modello, con la loro altezza predefinita: {} per H2 e \
             {} per H4",
            nome_di(AL_POSTO_DI_H2),
            nome_di(AL_POSTO_DI_H4)
        ),
        altezza: FonteAltezza::Predefinito,
    };
    // What was carried over from the surveyed Scenario is not reconstructed, and
    // an object that inherited its provenance has to say so here instead.
    for albero in &mut scenario.alberi {
        albero.provenienza.get_or_insert_with(|| Provenienza {
            origine: format!("rilevato: viene dallo Scenario «{}»", fatto.nome),
            altezza: fatto.provenienza.altezza,
        });
    }

    for (i, j) in libere() {
        let siepe = SIEPI
            .iter()
            .find(|(_, colonne, righe)| colonne.contains(&i) && righe.contains(&j));
        if let Some((specie_id, ..)) = siepe {
            scenario.alberi.push(Albero {
                posizione_m: centro_cella_m(i, j, passo_m),
                specie: (*specie_id).to_owned(),
                altezza_m: specie::altezza_di_chioma_m(specie_id),
                frazione_tronco: specie::frazione_tronco(specie_id),
                provenienza: None,
            });
        }
    }

    let vasca: Vec<(usize, usize)> = libere()
        .filter(|(i, j)| VASCA_I.contains(i) && VASCA_J.contains(j))
        .collect();
    if !vasca.is_empty() {
        // The pool replaces the ground under it: two Superfici over one cell would
        // leave the Derivazione to pick, and it has nothing to pick with. The cells
        // go before the rectangles are formed, because a rectangle already merged
        // over a hundred cells is no longer something a cell can be taken out of.
        let mut maschere = maschere_superfici(letto);
        for (_, maschera) in &mut maschere {
            maschera.retain(|cella| !vasca.contains(cella));
        }
        maschere.push((TipoSuperficie::Acqua, vasca));
        maschere.sort_by_key(|(tipo, _)| *tipo);
        scenario.superfici = maschere
            .into_iter()
            .filter(|(_, maschera)| !maschera.is_empty())
            .map(|(tipo, maschera)| Superficie {
                tipo,
                impronta: unisci_rettangoli(&maschera, passo_m),
            })
            .collect();
    }
    scenario
}

/// The catalogue name of a species the reconstruction uses, or its plant id where
/// the table does not know it. The table is the only source for either.
fn nome_di(plant_id: &str) -> String {
    match specie::nome(plant_id) {
        Some(nome) => format!("{plant_id} {nome}"),
        None => plant_id.to_owned(),
    }
}
