//! The inputs of the Bastia Corse that the upstream wheel must receive
//! identical, exported to `tests/record/ingressi/`. The generator that records
//! upstream against them is `strumenti/record/genera.py`.
//!
//! The export writes into the repository, so it is `#[ignore]`. The test that
//! is not ignored reads every file back and compares it with what the
//! Derivazione gives now: if the Derivazione changes, it goes red and says to
//! export again.
//!
//! The same file holds the Corse registered against upstream: the Tmrt of the
//! Bastia Corse compared, cell by cell and Ora by Ora, with the records
//! `tests/record/bastia-*` that the generator wrote from those inputs. The gaps
//! written below were all measured again on 2026-12-26, with the Muri near the
//! edge turned (maeurong/OMBRA#82), and none of them changed.

mod comune;

use std::path::PathBuf;

use ndarray::{Array2, ArrayD};
use ombra::corsa::{self, Campi};
use ombra::derivazione::{deriva, ChiomeRiunite, Raster, StratoDiChioma};
use ombra::dominio::{Postura, Progetto};
use ombra::giornale::somma_di_controllo;
use ombra::meteo::Epw;
use ombra::suolo::classi_di_monte;

const SCENARIO: &str = "stato-di-fatto";
const COMANDO: &str =
    "cargo test -p ombra --test bastia_registrata -- --ignored esporta_gli_ingressi_per_monte";

/// The five rasters and what each holds, for the `nota` of its file.
const DESCRIZIONI: [(&str, &str); 5] = [
    (
        "superficie",
        "Surface model: absolute elevation of terrain plus Edifici, in metres.",
    ),
    (
        "chiome",
        "Canopy tops of the Chiome riunite (ChiomeRiunite::da_strati), absolute elevation in metres. NaN means no tree on that cell; strumenti/record/genera.py translates it into upstream's convention.",
    ),
    (
        "zona-tronco",
        "Tops of the trunk zone of the Chiome riunite (ChiomeRiunite::da_strati), absolute elevation in metres. NaN means no tree on that cell; strumenti/record/genera.py translates it into upstream's convention.",
    ),
    (
        "classi-di-monte",
        "Upstream ground class per cell: the code of ClasseDiMonte (table CLASSI_DI_MONTE in src/suolo.rs, function classi_di_monte), as f32. Code 2 (roofs) goes under every Edificio, whatever the cell's own class.",
    ),
    (
        "costruite",
        "Height above the terrain in metres (surface model minus terrain model), greater than 0 under an Edificio.",
    ),
];

/// A raster per Periodo, with the name of the Periodo.
type PerPeriodo = Vec<(String, Raster)>;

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
    // (raster name, what it holds, per-Periodo rasters)
    let mut per_raster: Vec<(&str, &str, PerPeriodo)> = DESCRIZIONI
        .iter()
        .map(|(n, d)| (*n, *d, Vec::new()))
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
        let classi =
            classi_di_monte(&r.classi_di_superficie, &costruite).mapv(|c| f32::from(c.codice));
        let campi = [
            r.modello_di_superficie,
            chiome,
            zona_tronco,
            classi,
            costruite,
        ];
        for ((_, _, lista), campo) in per_raster.iter_mut().zip(campi) {
            lista.push((periodo.nome.clone(), campo));
        }
    }
    let mut fuori = Vec::new();
    for (raster, cosa, lista) in per_raster {
        let uguali = lista
            .windows(2)
            .all(|w| byte_di(&w[0].1) == byte_di(&w[1].1));
        if uguali {
            let nomi: Vec<&str> = lista.iter().map(|(p, _)| p.as_str()).collect();
            let campo = lista[0].1.clone();
            fuori.push(Ingresso {
                nome: format!("ingressi/{raster}"),
                nota: format!(
                    "{cosa} Identical bytes for every Periodo ({}), written once.",
                    nomi.join(", ")
                ),
                campo,
            });
        } else {
            for (periodo, campo) in lista {
                fuori.push(Ingresso {
                    nome: format!("ingressi/{raster}-{periodo}"),
                    nota: format!("{cosa} Periodo {periodo}."),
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
            "Input of the upstream wheel, Scenario {SCENARIO}. {} The uniform variant is not another Scenario: it is the same Corsa on {SCENARIO} with one scalar transmissivity, so it takes these same rasters. Rows run from north: row 0 is the northernmost.",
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

#[test]
fn la_cartella_degli_ingressi_non_ha_file_in_piu_ne_in_meno() {
    let mut attesi: Vec<String> = ingressi()
        .iter()
        .flat_map(|i| {
            let base = i.nome.trim_start_matches("ingressi/").to_owned();
            [format!("{base}.f32"), format!("{base}.toml")]
        })
        .collect();
    attesi.sort();
    let mut trovati: Vec<String> = std::fs::read_dir(comune::cartella().join("ingressi"))
        .expect("tests/record/ingressi manca")
        .map(|e| {
            e.expect("voce della cartella")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        // Hidden files, `.DS_Store` among them, are the system's, not the export's.
        .filter(|nome| !nome.starts_with('.'))
        .collect();
    trovati.sort();
    assert_eq!(
        trovati, attesi,
        "file in piu' o in meno in tests/record/ingressi: togli i file rimasti e rigenera con: {COMANDO}"
    );
}

/// The fields of a Corsa of the Bastia case on `periodo`, one raster per Ora,
/// with the canopies of the Derivazione (`uniforme` = `None`) or with all of
/// them in one layer of transmissivity `uniforme`, the way upstream takes them.
///
/// Before running, checks that the weather of the Periodo is the file `record`
/// read: if not, the record does not speak of this Corsa.
fn campi_di_bastia(
    periodo: &str,
    postura: Postura,
    uniforme: Option<f32>,
    record: &toml::Table,
) -> Campi {
    let mut progetto = comune::caso_con_meteo_sintetico();
    progetto.scelte.postura = postura;
    // The generator tells upstream of no rotation, so the records have the sun
    // counted from true north: the Corsa set beside them has none either.
    progetto.griglia.rotazione_gradi = 0.0;
    let scenario = progetto
        .scenari
        .iter()
        .find(|s| s.nome == SCENARIO)
        .expect("lo Scenario com'e' c'e' nel caso di Bastia");
    let periodo = progetto
        .periodi
        .iter()
        .find(|p| p.nome == periodo)
        .unwrap_or_else(|| panic!("il Periodo {periodo} c'e' nel caso di Bastia"));
    let byte = std::fs::read(&periodo.meteo).expect("il meteo sintetico c'e'");
    assert_eq!(
        somma_di_controllo(&byte),
        record["ingressi"]["meteo"]
            .as_str()
            .expect("[ingressi] meteo"),
        "il meteo del Periodo {} non e' quello letto da monte",
        periodo.nome
    );
    let mut raster =
        deriva(&progetto.griglia, scenario, periodo).expect("la Derivazione di Bastia");
    if let Some(trasmissivita) = uniforme {
        let riunite = ChiomeRiunite::da_strati(&raster.strati_di_chioma).expect("Bastia ha alberi");
        raster.strati_di_chioma = vec![StratoDiChioma {
            nome: "chiome riunite",
            trasmissivita,
            chiome: riunite.chiome,
            zona_tronco: riunite.zona_tronco,
        }];
    }
    let epw = Epw::leggi(&periodo.meteo).expect("il meteo sintetico si legge");
    let etichetta = format!(
        "bastia-{}-{postura:?}-{}",
        periodo.nome,
        if uniforme.is_some() {
            "uniforme"
        } else {
            "com-e"
        }
    );
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(&etichetta);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("cartella della Corsa");
    let esito = corsa::esegui(
        &dir,
        &progetto,
        scenario,
        periodo,
        &raster,
        Ok(&epw),
        &[],
        &etichetta,
    )
    .expect("il Giornale si scrive");
    assert!(esito.errore.is_none(), "{etichetta}: {:?}", esito.errore);
    esito.campi.expect("una Corsa riuscita ha i campi")
}

/// The Ore of the synthetic weather whose record has direct radiation with the
/// sun at the centre of the Ora at or under the horizon: hour 5 of 15 and of 16
/// July, 30 W/m² of direct normal with the sun at -2.50° and -2.68° (the same
/// records as in `tests/scalari.rs`). The winter file has none. Pinned against
/// the Giornale by `le_ore_con_la_diretta_portata_a_zero_si_contano` in
/// `tests/corsa.rs`, which counts two in summer.
fn ore_senza_diretta(periodo: &str) -> &'static [usize] {
    match periodo {
        "estate" => &[4, 28],
        _ => &[],
    }
}

/// How far above upstream the Tmrt may lie in the Ore of `senza_diretta`, K.
/// Measured on 2026-12-21 on both summer Corse: 0.0121 to 0.0396 over the 5000
/// cell-Ore of each Corsa; 1.5 times the largest.
const SOPRA_MONTE_TMRT_K: f32 = 0.06;

/// The same for the UTCI at the Punti, °C. Measured on the same day: 0.0040
/// to 0.0125 over 12 Punto-Ore; 1.5 times the largest, rounded up.
const SOPRA_MONTE_UTCI_C: f64 = 0.02;

/// How far a Corsa's Tmrt lies from a record, over every cell of every Ora but
/// the Ore of `senza_diretta`.
struct Scarto {
    massimo: f32,
    p95: f32,
    /// (Ora, row, column) of the largest gap.
    dove: (usize, usize, usize),
    /// Cells × Ore whose gap exceeds a millesimo of a degree.
    oltre_un_millesimo: usize,
}

/// In the Ore of `senza_diretta` OMBRA has set the direct to zero and upstream
/// has not (maeurong/OMBRA#70): there the Tmrt is not compared with the record
/// within a millesimo, it is asserted above it in every cell, by no more than
/// [`SOPRA_MONTE_TMRT_K`], because what OMBRA leaves out is upstream's small
/// negative direct term.
fn scarto(tmrt: &[Raster], record: &ArrayD<f32>, senza_diretta: &[usize]) -> Scarto {
    assert_eq!(record.shape()[0], tmrt.len(), "un raster per Ora");
    let mut scarti = Vec::new();
    let mut massimo = (0.0_f32, (0, 0, 0));
    for (ora, raster) in tmrt.iter().enumerate() {
        if senza_diretta.contains(&ora) {
            for ((riga, colonna), &t) in raster.indexed_iter() {
                let sopra = t - record[[ora, riga, colonna]];
                assert!(
                    sopra > 0.0 && sopra <= SOPRA_MONTE_TMRT_K,
                    "Ora {ora}, cella ({riga}, {colonna}): senza la diretta negativa la Tmrt \
                     {t} non sta sopra quella di monte {} di più di 0 e al più di \
                     {SOPRA_MONTE_TMRT_K}",
                    record[[ora, riga, colonna]]
                );
            }
            continue;
        }
        assert_eq!(
            [raster.nrows(), raster.ncols()],
            record.shape()[1..],
            "Ora {ora}: forma"
        );
        for ((riga, colonna), &t) in raster.indexed_iter() {
            let s = (t - record[[ora, riga, colonna]]).abs();
            assert!(s.is_finite(), "Ora {ora}, cella ({riga}, {colonna}): {t}");
            if s > massimo.0 {
                massimo = (s, (ora, riga, colonna));
            }
            scarti.push(s);
        }
    }
    scarti.sort_by(f32::total_cmp);
    // Nearest rank: the smallest gap that 95% of the cells × Ore do not exceed.
    let p95 = scarti[(scarti.len() * 95).div_ceil(100) - 1];
    Scarto {
        massimo: massimo.0,
        p95,
        dove: massimo.1,
        oltre_un_millesimo: scarti.iter().filter(|&&s| s > 1e-3).count(),
    }
}

/// Upstream takes one transmissivity for every canopy: with the canopies in one
/// layer of that transmissivity, OMBRA is the same computation, and must give
/// the same Tmrt to the third decimal.
///
/// Winter is the case where the layer swap changes something: there the
/// Derivazione gives two layers, and without the swap the gap is the 17 °C of
/// the as-is winter test below.
///
/// Largest gaps measured on 2026-12-20 at commit 69cf09a, over 48 Ore × 50 × 50
/// cells; none falls in the Ore of `senza_diretta`, so they hold over the 46
/// Ore summer now compares: summer standing 3.0517578e-5 °C (Ora 6, row 8, column 28), summer
/// sitting 3.0517578e-5 °C (Ora 5, row 39, column 21), winter standing
/// 3.0517578e-5 °C (Ora 8, row 34, column 31).
///
/// The UTCI at the Punti, against the `[[punto]] utci` of the record, over 3
/// Punti × 48 Ore, measured on 2026-12-20 in release: summer standing and
/// winter standing 0 °C, summer sitting 2.2888184e-5 °C (Punto 2, Ora 36). In
/// summer the 1e-3 bound now covers 46 Ore: the Ore of `senza_diretta` have
/// their own.
#[test]
fn bastia_uniforme_riproduce_monte_entro_un_millesimo() {
    for (periodo, postura, nome) in [
        ("estate", Postura::InPiedi, "bastia-estate-in-piedi"),
        ("estate", Postura::Seduta, "bastia-estate-seduta"),
        ("inverno", Postura::InPiedi, "bastia-inverno-in-piedi"),
    ] {
        let (intestazione, record) = comune::leggi_campo(nome);
        let psi = intestazione["psi"].as_float().expect("`psi` nel record") as f32;
        let campi = campi_di_bastia(periodo, postura, Some(psi), &intestazione);
        let senza_diretta = ore_senza_diretta(periodo);
        let s = scarto(&campi.temperatura_media_radiante, &record, senza_diretta);
        assert!(
            s.massimo <= 1e-3,
            "{nome}: scarto massimo {} °C all'Ora {}, riga {}, colonna {}; {} celle × Ore oltre 1e-3",
            s.massimo,
            s.dove.0,
            s.dove.1,
            s.dove.2,
            s.oltre_un_millesimo
        );
        for punto in intestazione["punto"]
            .as_array()
            .expect("[[punto]] nel record")
        {
            let cella = [
                punto["riga"].as_integer().expect("riga") as usize,
                punto["colonna"].as_integer().expect("colonna") as usize,
            ];
            let utci = punto["utci"].as_array().expect("utci del punto");
            assert_eq!(utci.len(), campi.utci.len(), "{nome}: una UTCI per Ora");
            for (ora, (atteso, raster)) in utci.iter().zip(&campi.utci).enumerate() {
                let atteso = atteso.as_float().expect("UTCI numerica");
                let trovato = f64::from(raster[cella]);
                if senza_diretta.contains(&ora) {
                    let sopra = trovato - atteso;
                    assert!(
                        (atteso.is_nan() && trovato.is_nan())
                            || (sopra > 0.0 && sopra <= SOPRA_MONTE_UTCI_C),
                        "{nome}: UTCI al Punto {}, Ora {ora} senza la diretta: {trovato} \
                         contro {atteso} di monte, atteso sopra di più di 0 e al più di \
                         {SOPRA_MONTE_UTCI_C}",
                        punto["id"]
                    );
                    continue;
                }
                assert!(
                    (atteso.is_nan() && trovato.is_nan()) || (trovato - atteso).abs() <= 1e-3,
                    "{nome}: UTCI al Punto {}, cella {cella:?}, Ora {ora}: {trovato} contro {atteso} di monte",
                    punto["id"]
                );
            }
        }
    }
}

/// In summer every tree is in leaf: the Derivazione gives one layer, at the
/// `psi` upstream takes, and `ChiomeRiunite::da_strati` on one layer is a copy
/// of it. The Corsa as it is in summer is therefore the uniform Corsa standing,
/// already held within 1e-3 °C of the record above, and is not run again.
///
/// What class 2 under the roofs moves, measured on 2026-12-20 on that Corsa:
/// with `suolo::classi_di_monte` patched for the measure to give a cell under an
/// Edificio `classe_di_monte(classi[ix])` instead of `SOTTO_EDIFICIO`, the Tmrt
/// outside the Edifici is unchanged in every cell of every Ora (largest gap 0
/// °C); under the Edifici it moves by up to 5.25 °C.
#[test]
fn bastia_com_e_d_estate_sta_entro_la_soglia_misurata() {
    let (intestazione, _) = comune::leggi_campo("bastia-estate-in-piedi");
    let psi = intestazione["psi"].as_float().expect("`psi` nel record") as f32;
    let progetto = comune::caso_con_meteo_sintetico();
    let scenario = progetto
        .scenari
        .iter()
        .find(|s| s.nome == SCENARIO)
        .expect("lo Scenario com'e' c'e' nel caso di Bastia");
    let periodo = progetto
        .periodi
        .iter()
        .find(|p| p.nome == "estate")
        .expect("il Periodo estate c'e' nel caso di Bastia");
    let strati = deriva(&progetto.griglia, scenario, periodo)
        .expect("la Derivazione di Bastia")
        .strati_di_chioma;
    assert_eq!(strati.len(), 1, "d'estate uno Strato solo");
    assert_eq!(
        strati[0].trasmissivita, psi,
        "lo Strato d'estate ha la trasmissivita' di monte"
    );
}

/// In winter the Derivazione gives two layers, evergreens at 0.03 and bare
/// trees at 0.5, where upstream takes 0.5 for every canopy: the gap measures
/// the per-cell transmissivity of ADR 0004, not a defect.
///
/// Thresholds: the measure × 1.1, rounded up to the hundredth of a degree.
/// Measured on 2026-12-20 at commit 3c2f376: largest gap 17.025024 °C (Ora 12,
/// row 30, column 27), p95 0.17654419 °C, over 48 Ore × 50 × 50 cells.
///
/// Two layers against one, beam and sky together, measured again on 2026-12-20
/// at commit 69cf09a: this Corsa differs from the uniform winter Corsa by the
/// same largest gap and p95 as above, with 46579 of the 120000 cells × Ore
/// beyond a millesimo of a degree; the uniform one stays within 3.0517578e-5 °C
/// of the record.
#[test]
fn bastia_com_e_d_inverno_sta_entro_la_soglia_misurata() {
    const MASSIMO: f32 = 18.73;
    const P95: f32 = 0.2;
    let nome = "bastia-inverno-in-piedi";
    let (intestazione, campo) = comune::leggi_campo(nome);
    let s = scarto(
        &campi_di_bastia("inverno", Postura::InPiedi, None, &intestazione)
            .temperatura_media_radiante,
        &campo,
        ore_senza_diretta("inverno"),
    );
    assert!(
        s.massimo <= MASSIMO && s.p95 <= P95,
        "{nome}: scarto massimo {} °C (Ora {}, riga {}, colonna {}), p95 {} °C, contro le soglie {MASSIMO} e {P95}",
        s.massimo,
        s.dove.0,
        s.dove.1,
        s.dove.2,
        s.p95
    );
}
