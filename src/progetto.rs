//! The Progetto on disk: a directory, and a manifest that names its files.
//!
//! Layout:
//! ```text
//! progetto/
//! ├── progetto.toml     grid, observation points, choices, checks, scenario and period names
//! ├── scenari/<nome>.toml
//! └── periodi/<nome>.toml
//! ```
//! Scenarios and periods live in their own files because a scenario carries a
//! cell-sized terrain array and hundreds of objects: keeping them in the manifest
//! would make the one file a reader is meant to skim unreadable.

use crate::disco::{crea_da_capo, e_un_collegamento, primo_collegamento};
use crate::dominio::*;
use crate::lingua::{Messaggi, ITALIANO};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};

/// Why a Progetto was refused. The texts are in `src/lingua.rs`, except for what
/// the system and TOML said, which `Io`, `MeteoNonControllato` and `Sintassi` repeat:
/// [`fmt::Display`] speaks Italian, [`ProgettoError::messaggio`] any language.
#[derive(Debug)]
pub enum ProgettoError {
    Io {
        percorso: PathBuf,
        causa: std::io::Error,
    },
    Sintassi {
        percorso: PathBuf,
        causa: String,
    },
    Griglia(GrigliaNonValida),
    Terreno {
        scenario: String,
        attese: usize,
        trovate: usize,
    },
    /// A Scenario or Periodo name that cannot become a file name inside the
    /// Progetto directory.
    Nome(String),
    /// A symbolic link where the Progetto expects a real file or directory.
    Collegamento(PathBuf),
    /// Two Scenari or two Periodi that would land on the same file.
    NomeDuplicato(String),
    /// A file of a Scenario or a Periodo whose `nome` is not the one the manifest
    /// has for it. A Corsa goes back to the files by that `nome`, and would open and
    /// attest one that `leggi` never checked.
    NomeDiverso {
        percorso: PathBuf,
        manifesto: String,
        scritto: String,
    },
    /// An object placed where the Griglia does not reach.
    FuoriGriglia(Fuori),
    /// A height that is not a number: a NaN or an infinity in the elevations the
    /// surface model is built from.
    NonFinito {
        scenario: String,
        quota: f32,
        di: Parte,
    },
    /// A Periodo of no hours. Not a short Periodo: one that is not there. The
    /// Corsa would divide the hours in the sun by it, fill every raster with
    /// NaN, and conclude «riuscita» over a field with nothing in it.
    OreZero(String),
    /// A Periodo whose `meteo` is written as a network path. Refused on Windows
    /// alone, where opening one can hand the hash of the password to the computer
    /// that hosts it.
    MeteoInRete {
        periodo: String,
        meteo: PathBuf,
    },
    /// A Periodo whose `meteo` goes through a link, which can lead to the same
    /// place. Refused on Windows alone, like the other.
    MeteoCollegato {
        periodo: String,
        collegamento: PathBuf,
    },
    /// A Periodo whose `meteo` has a path that the system does not let OMBRA
    /// check for links. Refused on Windows alone, as if it had one.
    MeteoNonControllato {
        periodo: String,
        meteo: PathBuf,
        causa: std::io::Error,
    },
    /// A wall threshold under half a metre, or one that is not a number.
    SogliaDelMuro(f64),
    /// A threshold of the Verifica del Motore outside 4 to 45 degrees, or one
    /// that is not a number.
    SogliaDelMotore(f64),
}

/// What is wrong with a Griglia.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GrigliaNonValida {
    /// A side of fewer than two cells.
    LatoStretto,
    /// A step, in metres, under 0.1 or not a finite number.
    Passo(f64),
    /// A rotation, in degrees, that is not a finite number.
    Rotazione(f64),
    /// More cells than a `usize` counts.
    TroppeCelle { nx: usize, ny: usize },
}

/// What sits outside the Griglia.
#[derive(Debug, Clone, PartialEq)]
pub enum Fuori {
    /// The Punto di osservazione with this `id`.
    Punto(u32),
    Impronta {
        scenario: String,
        di: Parte,
    },
    Albero {
        scenario: String,
    },
}

/// The parts of a Scenario a message names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parte {
    Terreno,
    Edificio,
    Superficie,
    Albero,
}

impl ProgettoError {
    /// The message in the language of `m`.
    pub fn messaggio(&self, m: &Messaggi) -> String {
        match self {
            Self::Io { percorso, causa } => format!("{}: {causa}", percorso.display()),
            Self::Sintassi { percorso, causa } => {
                // One of the reasons is OMBRA's own, and `dominio::terreno`
                // could only hand it to serde in Italian.
                let limite =
                    |m: &Messaggi| (m.progetto_terreno_oltre_il_limite)(terreno::CELLE_MASSIME);
                let causa = causa.replace(&limite(&ITALIANO), &limite(m));
                format!("{}: {causa}", percorso.display())
            }
            Self::Griglia(difetto) => (m.progetto_griglia)(&match *difetto {
                GrigliaNonValida::LatoStretto => m.progetto_lato_stretto.to_owned(),
                GrigliaNonValida::Passo(metri) => (m.progetto_passo)(metri),
                GrigliaNonValida::Rotazione(gradi) => (m.progetto_rotazione)(gradi),
                GrigliaNonValida::TroppeCelle { nx, ny } => (m.progetto_troppe_celle)(nx, ny),
            }),
            Self::Terreno {
                scenario,
                attese,
                trovate,
            } => (m.progetto_terreno)(scenario, *trovate, *attese),
            Self::Nome(nome) => (m.progetto_nome)(nome),
            Self::Collegamento(percorso) => {
                (m.progetto_collegamento)(&percorso.display().to_string())
            }
            Self::NomeDuplicato(nome) => (m.progetto_nome_duplicato)(nome),
            Self::NomeDiverso {
                percorso,
                manifesto,
                scritto,
            } => (m.progetto_nome_diverso)(&percorso.display().to_string(), scritto, manifesto),
            Self::FuoriGriglia(fuori) => match fuori {
                Fuori::Punto(id) => (m.progetto_punto_fuori)(*id),
                Fuori::Impronta { scenario, di } => {
                    (m.progetto_impronta_fuori)(scenario, (m.parte_dello_scenario)(*di))
                }
                Fuori::Albero { scenario } => (m.progetto_albero_fuori)(scenario),
            },
            Self::NonFinito {
                scenario,
                quota,
                di,
            } => (m.progetto_non_finito)(scenario, *quota, (m.parte_dello_scenario)(*di)),
            Self::OreZero(nome) => (m.progetto_ore_zero)(nome),
            Self::MeteoInRete { periodo, meteo } => {
                (m.progetto_meteo_di_rete)(periodo, &meteo.display().to_string())
            }
            Self::MeteoCollegato {
                periodo,
                collegamento,
            } => (m.progetto_meteo_collegato)(periodo, &collegamento.display().to_string()),
            Self::MeteoNonControllato {
                periodo,
                meteo,
                causa,
            } => (m.progetto_meteo_non_controllato)(
                periodo,
                &meteo.display().to_string(),
                &causa.to_string(),
            ),
            Self::SogliaDelMuro(soglia) => (m.progetto_soglia_del_muro)(*soglia),
            Self::SogliaDelMotore(soglia) => (m.progetto_soglia_del_motore)(*soglia),
        }
    }
}

impl fmt::Display for ProgettoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.messaggio(&ITALIANO))
    }
}

impl std::error::Error for ProgettoError {}

/// The manifest: everything but the scenarios and periods themselves.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifesto {
    nome: String,
    scenari: Vec<String>,
    periodi: Vec<String>,
    griglia: Griglia,
    punti: Vec<PuntoDiOsservazione>,
    /// Absent from a manifest written before the choices existed.
    #[serde(default)]
    scelte: ScelteDiProgetto,
    /// Absent from a manifest written before 0.8.0.
    #[serde(default)]
    verifiche: VerificheDiProgetto,
}

/// Device names Windows resolves whatever the extension, so `CON.toml` is not a
/// file there. A Progetto travels between machines, so the check travels too.
const RISERVATI: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Whether `nome` can become the stem of a file inside the Progetto directory.
///
/// An allow-list, not a list of forbidden characters: `C:evil` carries no
/// separator and no `..`, yet on Windows a drive prefix without a root makes
/// `PathBuf::push` drop everything before it, and the file lands wherever that
/// drive happens to be. Only what is listed here gets through.
fn nome_valido(nome: &str) -> bool {
    if nome.is_empty() || nome.ends_with('.') {
        return false;
    }
    if !nome
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return false;
    }
    let radice = nome.split('.').next().unwrap_or(nome);
    !RISERVATI.iter().any(|r| radice.eq_ignore_ascii_case(r))
}

/// A Progetto is a directory users exchange, so the names inside its manifest
/// are external input: they decide which files get opened and written.
fn percorso_di(dir: &Path, sotto: &str, nome: &str) -> Result<PathBuf, ProgettoError> {
    if !nome_valido(nome) {
        return Err(ProgettoError::Nome(nome.to_owned()));
    }
    Ok(dir.join(sotto).join(format!("{nome}.toml")))
}

/// Names that are each usable and all distinct. Distinct case-insensitively,
/// because NTFS would let two of them share one file.
fn valida_nomi<'a>(nomi: impl Iterator<Item = &'a str>) -> Result<(), ProgettoError> {
    let mut visti = HashSet::new();
    for nome in nomi {
        if !nome_valido(nome) {
            return Err(ProgettoError::Nome(nome.to_owned()));
        }
        if !visti.insert(nome.to_ascii_lowercase()) {
            return Err(ProgettoError::NomeDuplicato(nome.to_owned()));
        }
    }
    Ok(())
}

/// Whether `percorso` is written as a network path.
///
/// Read from the text: `std::path::Prefix` has nothing to say of
/// `\??\UNC\server\…`, nor of a `\\server` without a share. It errs on the side
/// of caution: `\\?\C:\…`, which is local, counts as well. A drive such as
/// `Z:\` does not, mapped to a server or not: whoever mapped it chose to.
fn percorso_di_rete(percorso: &Path) -> bool {
    let testo = percorso.to_string_lossy().replace('/', r"\");
    testo.starts_with(r"\\") || testo.starts_with(r"\??\")
}

fn valida(p: &Progetto) -> Result<(), ProgettoError> {
    // The Motore takes the gradient of the surface model, which reads the next
    // cell: on a side of one cell `compute_dsm_aspect`, in
    // `vendor/solweig/src/wall_aspect.rs`, panics.
    if p.griglia.nx < 2 || p.griglia.ny < 2 {
        return Err(ProgettoError::Griglia(GrigliaNonValida::LatoStretto));
    }
    // The filter that finds which way a Muro faces, `precompute_filters` in
    // `vendor/solweig/src/wall_aspect.rs`, is about 9 m wide however fine the
    // Griglia: at a step of 1e-6 m the first of its matrices alone takes 324 TB.
    if !(p.griglia.passo_m.is_finite() && p.griglia.passo_m >= 0.1) {
        return Err(ProgettoError::Griglia(GrigliaNonValida::Passo(
            p.griglia.passo_m,
        )));
    }
    if !p.griglia.rotazione_gradi.is_finite() {
        return Err(ProgettoError::Griglia(GrigliaNonValida::Rotazione(
            p.griglia.rotazione_gradi,
        )));
    }
    // The Motore binarizes walls at 0.5 (`wall_aspect.rs:156`): under it the
    // orientation stays north. `nan` and `inf` parse from TOML, so the test is
    // on the number and not only on its sign.
    if !(p.scelte.soglia_del_muro_m.is_finite() && p.scelte.soglia_del_muro_m >= 0.5) {
        return Err(ProgettoError::SogliaDelMuro(p.scelte.soglia_del_muro_m));
    }
    // Under 4° the threshold nears the noise of the measure, 3.5° under
    // footprints along the axes of the Griglia; past 45° it nears the end of the
    // search, 48° (maeurong/OMBRA#75). A NaN is in no range.
    let soglia_del_motore = p.verifiche.soglia_del_motore_gradi;
    if !(4.0..=45.0).contains(&soglia_del_motore) {
        return Err(ProgettoError::SogliaDelMotore(soglia_del_motore));
    }
    let troppe_celle = GrigliaNonValida::TroppeCelle {
        nx: p.griglia.nx,
        ny: p.griglia.ny,
    };
    let celle = (p.griglia.celle()).ok_or(ProgettoError::Griglia(troppe_celle))?;
    valida_nomi(p.scenari.iter().map(|s| s.nome.as_str()))?;
    valida_nomi(p.periodi.iter().map(|x| x.nome.as_str()))?;
    // Checked here and not in the Corsa: a Periodo of zero hours is a defect of
    // the Progetto, and every path that computes anything divides by this number.
    if let Some(x) = p.periodi.iter().find(|x| x.ore == 0) {
        return Err(ProgettoError::OreZero(x.nome.clone()));
    }
    // Here, because a Corsa reads its Progetto before it opens any weather file.
    // On macOS and Linux `//Users/…` is a local path like any other.
    if let Some(x) = (p.periodi.iter()).find(|x| cfg!(windows) && percorso_di_rete(&x.meteo)) {
        return Err(ProgettoError::MeteoInRete {
            periodo: x.nome.clone(),
            meteo: x.meteo.clone(),
        });
    }
    let est_x = p.griglia.nx as f64 * p.griglia.passo_m;
    let est_y = p.griglia.ny as f64 * p.griglia.passo_m;
    // A **position** falls in a cell, and the coverage rule of
    // `src/derivazione.rs` is half-open: minimum included, maximum excluded. A
    // Punto exactly on the far edge used to pass this check and then have no
    // cell at all — accepted by one rule and invisible to the other, which is
    // the shape of defect this project exists to refuse.
    let dentro = |(x, y): Posizione| x >= 0.0 && y >= 0.0 && x < est_x && y < est_y;
    // A **rectangle** is bounded by its maximum, not placed at it: an impronta
    // that covers the last cell ends exactly on the edge, and it is inside.
    let rettangolo_dentro = |r: &Rettangolo| {
        r.x_min_m >= 0.0 && r.y_min_m >= 0.0 && r.x_max_m <= est_x && r.y_max_m <= est_y
    };
    for punto in &p.punti {
        if !dentro(punto.posizione_m) {
            return Err(ProgettoError::FuoriGriglia(Fuori::Punto(punto.id)));
        }
    }
    for s in &p.scenari {
        // Every elevation the surface model is built from. A NaN or an infinity
        // here never raises anything downstream: the relief the Motore computes
        // becomes undefined or infinite, its guard is false on the first pass,
        // the ray march never starts, and the run reports a domain in full sun.
        let quote = (s.terreno_m.iter().map(|q| (Parte::Terreno, *q)))
            .chain(s.edifici.iter().map(|e| (Parte::Edificio, e.altezza_m)))
            .chain(s.alberi.iter().map(|a| (Parte::Albero, a.altezza_m)));
        for (di, quota) in quote {
            if !quota.is_finite() {
                return Err(ProgettoError::NonFinito {
                    scenario: s.nome.clone(),
                    quota,
                    di,
                });
            }
        }
        if s.terreno_m.len() != celle {
            return Err(ProgettoError::Terreno {
                scenario: s.nome.clone(),
                attese: celle,
                trovate: s.terreno_m.len(),
            });
        }
        let impronte = (s.edifici.iter().map(|e| (Parte::Edificio, &e.impronta)))
            .chain(s.superfici.iter().map(|x| (Parte::Superficie, &x.impronta)));
        for (di, impronta) in impronte {
            for r in impronta {
                if !rettangolo_dentro(r) {
                    return Err(ProgettoError::FuoriGriglia(Fuori::Impronta {
                        scenario: s.nome.clone(),
                        di,
                    }));
                }
            }
        }
        for a in &s.alberi {
            if !dentro(a.posizione_m) {
                return Err(ProgettoError::FuoriGriglia(Fuori::Albero {
                    scenario: s.nome.clone(),
                }));
            }
        }
    }
    Ok(())
}

/// A Progetto is an archive that gets exchanged, and a link inside one makes a
/// write land somewhere the manifest never names. The directory the caller
/// passes in is the caller's own and is not questioned; everything the Progetto
/// puts inside it is.
fn rifiuta_collegamento(percorso: &Path) -> Result<(), ProgettoError> {
    match e_un_collegamento(percorso) {
        Ok(false) => Ok(()),
        Ok(true) => Err(ProgettoError::Collegamento(percorso.into())),
        Err(e) => Err(ProgettoError::Io {
            percorso: percorso.into(),
            causa: e,
        }),
    }
}

/// Refuses a link on the way to the weather file of `periodo`. It can lead to
/// another computer, and the text that `valida` reads does not show it. The user's
/// own links are refused too: nothing tells them from one that came with the Progetto.
fn rifiuta_meteo_collegato(periodo: &Periodo) -> Result<(), ProgettoError> {
    match primo_collegamento(&periodo.meteo) {
        Ok(None) => Ok(()),
        Ok(Some(collegamento)) => Err(ProgettoError::MeteoCollegato {
            periodo: periodo.nome.clone(),
            collegamento,
        }),
        Err(causa) => Err(ProgettoError::MeteoNonControllato {
            periodo: periodo.nome.clone(),
            meteo: periodo.meteo.clone(),
            causa,
        }),
    }
}

fn scrivi_toml<T: Serialize>(percorso: &Path, valore: &T) -> Result<(), ProgettoError> {
    rifiuta_collegamento(percorso)?;
    let testo = toml::to_string(valore).map_err(|e| ProgettoError::Sintassi {
        percorso: percorso.into(),
        causa: e.to_string(),
    })?;
    if let Some(genitore) = percorso.parent() {
        std::fs::create_dir_all(genitore).map_err(|e| ProgettoError::Io {
            percorso: genitore.into(),
            causa: e,
        })?;
    }
    crea_da_capo(percorso, &testo)
        .map(drop)
        .map_err(|e| ProgettoError::Io {
            percorso: percorso.into(),
            causa: e,
        })
}

fn leggi_toml<T: for<'a> Deserialize<'a>>(percorso: &Path) -> Result<T, ProgettoError> {
    rifiuta_collegamento(percorso)?;
    let testo = std::fs::read_to_string(percorso).map_err(|e| ProgettoError::Io {
        percorso: percorso.into(),
        causa: e,
    })?;
    toml::from_str(&testo).map_err(|e| ProgettoError::Sintassi {
        percorso: percorso.into(),
        causa: e.to_string(),
    })
}

/// Reads the file that the manifest calls `nome`, and refuses it if the name
/// inside is another one.
fn leggi_con_nome<T: for<'a> Deserialize<'a>>(
    dir: &Path,
    sotto: &str,
    nome: &str,
    scritto: fn(&T) -> &str,
) -> Result<T, ProgettoError> {
    let percorso = percorso_di(dir, sotto, nome)?;
    let letto = leggi_toml(&percorso)?;
    if scritto(&letto) != nome {
        return Err(ProgettoError::NomeDiverso {
            percorso,
            manifesto: nome.to_owned(),
            scritto: scritto(&letto).to_owned(),
        });
    }
    Ok(letto)
}

/// Writes a Progetto into `dir`, replacing the files that have the same names.
///
/// Not atomic, and it does not pretend to be: an I/O error partway through
/// leaves the files written so far on disk. It is ordered, though, and the
/// manifest goes last, so a new Progetto written halfway has no manifest, and
/// `leggi` refuses it. Over an older Progetto the old manifest is already there,
/// and `leggi` would take the old files and the new ones together.
pub fn scrivi(dir: impl AsRef<Path>, p: &Progetto) -> Result<(), ProgettoError> {
    valida(p)?;
    let dir = dir.as_ref();
    rifiuta_collegamento(&dir.join("scenari"))?;
    rifiuta_collegamento(&dir.join("periodi"))?;
    for s in &p.scenari {
        scrivi_toml(&dir.join("scenari").join(format!("{}.toml", s.nome)), s)?;
    }
    for x in &p.periodi {
        scrivi_toml(&dir.join("periodi").join(format!("{}.toml", x.nome)), x)?;
    }
    let manifesto = Manifesto {
        nome: p.nome.clone(),
        scenari: p.scenari.iter().map(|s| s.nome.clone()).collect(),
        periodi: p.periodi.iter().map(|x| x.nome.clone()).collect(),
        griglia: p.griglia.clone(),
        punti: p.punti.clone(),
        scelte: p.scelte,
        verifiche: p.verifiche,
    };
    scrivi_toml(&dir.join("progetto.toml"), &manifesto)
}

pub fn leggi(dir: impl AsRef<Path>) -> Result<Progetto, ProgettoError> {
    let dir = dir.as_ref();
    let manifesto: Manifesto = leggi_toml(&dir.join("progetto.toml"))?;
    rifiuta_collegamento(&dir.join("scenari"))?;
    rifiuta_collegamento(&dir.join("periodi"))?;
    let mut scenari = Vec::with_capacity(manifesto.scenari.len());
    for nome in &manifesto.scenari {
        scenari.push(leggi_con_nome(dir, "scenari", nome, |s: &Scenario| {
            &s.nome
        })?);
    }
    let mut periodi = Vec::with_capacity(manifesto.periodi.len());
    for nome in &manifesto.periodi {
        periodi.push(leggi_con_nome(dir, "periodi", nome, |p: &Periodo| &p.nome)?);
    }
    let p = Progetto {
        nome: manifesto.nome,
        griglia: manifesto.griglia,
        punti: manifesto.punti,
        scenari,
        periodi,
        scelte: manifesto.scelte,
        verifiche: manifesto.verifiche,
    };
    valida(&p)?;
    // Here and not in `valida`, which looks at no file and serves `scrivi` too.
    if cfg!(windows) {
        for x in &p.periodi {
            rifiuta_meteo_collegato(x)?;
        }
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule reads the text, so it is checked on every system; only the
    /// refusal is for Windows alone.
    #[test]
    fn un_percorso_di_rete_si_riconosce_dal_testo() {
        for percorso in [
            r"\\server\meteo\perugia.epw",
            "//server/meteo/perugia.epw",
            r"\/server/meteo/perugia.epw",
            r"\\server",
            r"\\?\UNC\server\meteo\perugia.epw",
            r"\\.\UNC\server\meteo\perugia.epw",
            r"\??\UNC\server\meteo\perugia.epw",
        ] {
            assert!(percorso_di_rete(Path::new(percorso)), "{percorso}");
        }
        for percorso in [
            r"Z:\meteo\perugia.epw",
            "C:/meteo/perugia.epw",
            r"C:\\meteo\\perugia.epw",
            "meteo/perugia.epw",
            r"..\meteo\perugia.epw",
            r"\meteo\perugia.epw",
            "/meteo/perugia.epw",
        ] {
            assert!(!percorso_di_rete(Path::new(percorso)), "{percorso}");
        }
    }

    /// `std` refuses a NUL before it asks the system. Not on Windows, where such a
    /// path has no absolute form and `primo_collegamento` finds no link in it.
    #[cfg(unix)]
    #[test]
    fn un_meteo_che_non_si_lascia_controllare_e_rifiutato_col_nome_del_suo_periodo() {
        let periodo = Periodo {
            nome: "luglio-2021".into(),
            meteo: "a\0b".into(),
            ore: 24,
            direzione_vento_gradi: None,
            inizio: Data {
                anno: 2021,
                mese: 7,
                giorno: 21,
            },
        };
        let esito = rifiuta_meteo_collegato(&periodo);
        assert!(
            matches!(&esito, Err(ProgettoError::MeteoNonControllato { periodo: nome, meteo, causa })
                if *nome == periodo.nome
                    && *meteo == periodo.meteo
                    && causa.kind() == std::io::ErrorKind::InvalidInput),
            "{esito:?}"
        );
    }
}
