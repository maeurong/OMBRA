//! Reader for the records generated once from the upstream wheel
//! (`tests/record/`), and links on disk for the tests that see one refused.
//! Shared by the test files that need them, via `mod comune;`.
//!
//! Row 0 of every raster is the northernmost.

// Each test binary includes this module whole and calls only some of it.
#![allow(
    dead_code,
    reason = "shared by several test binaries, each uses a subset"
)]

use std::path::{Path, PathBuf};

use ndarray::{ArrayD, IxDyn};
use ombra::dominio::Progetto;

/// Folder holding the records.
pub fn cartella() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("record")
}

/// The reference case read from `casi/bastia/progetto` by
/// `ombra::progetto::leggi`, with the `meteo` of its two Periodi swapped for the
/// synthetic files of `strumenti/record/genera.py meteo-48-ore`: the real file
/// is not in the repository, so a Corsa in CI will run on these.
pub fn caso_con_meteo_sintetico() -> Progetto {
    let radice = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("casi")
        .join("bastia");
    let mut progetto = ombra::progetto::leggi(radice.join("progetto"))
        .unwrap_or_else(|e| panic!("il caso di Bastia non si legge: {e}"));
    for periodo in &mut progetto.periodi {
        periodo.meteo = radice.join(format!("meteo-48-ore-{}.epw", periodo.nome));
    }
    progetto
}

/// Makes `collegamento` a symbolic link to the folder `meta`. On Windows it takes
/// an elevated prompt or Developer Mode, and without either the test fails here:
/// a test that skipped itself would leave the refusal unproven.
pub fn collega_cartella(meta: &Path, collegamento: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(meta, collegamento).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(meta, collegamento).unwrap();
}

/// [`collega_cartella`] for a file, which on Windows is another kind of link.
pub fn collega_file(meta: &Path, collegamento: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(meta, collegamento).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(meta, collegamento).unwrap();
}

/// Makes `giunzione` a junction to the folder `meta`: the link to a folder that
/// Windows lets anyone create. `mklink` belongs to `cmd`, and takes a `/` inside
/// a path for the start of an option.
#[cfg(windows)]
pub fn crea_giunzione(meta: &Path, giunzione: &Path) {
    let esito = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([giunzione, meta])
        .output()
        .unwrap();
    assert!(esito.status.success(), "mklink /J: {esito:?}");
}

/// Denies everyone the attributes of `collegamento`, a symbolic link: from then
/// on `lstat` fails on it, and a write through it still goes where it leads.
#[cfg(target_os = "macos")]
pub fn nega_gli_attributi(collegamento: &Path) {
    cambia_i_diritti(&["+a", "everyone deny readattr"], collegamento);
}

/// `chmod` on `percorso`, and on the link itself where it is one.
#[cfg(target_os = "macos")]
pub fn cambia_i_diritti(argomenti: &[&str], percorso: &Path) {
    let esito = std::process::Command::new("/bin/chmod")
        .arg("-h")
        .args(argomenti)
        .arg(percorso)
        .output()
        .unwrap();
    assert!(esito.status.success(), "chmod {argomenti:?}: {esito:?}");
}

fn leggi_toml(nome: &str) -> toml::Table {
    let percorso = cartella().join(format!("{nome}.toml"));
    let testo = std::fs::read_to_string(&percorso)
        .unwrap_or_else(|e| panic!("record {} illeggibile: {e}", percorso.display()));
    testo
        .parse()
        .unwrap_or_else(|e| panic!("record {} non e' TOML: {e}", percorso.display()))
}

/// A scalar record: `[intestazione]` (`pin`, `wheel`, `comando`) and an array
/// `[[caso]]`. `inf` and `-inf` are valid TOML floats; callers compare with `==`.
pub fn leggi_casi(nome: &str) -> toml::Table {
    leggi_toml(nome)
}

/// A raster record: `<nome>.toml` with `forma` and `sha256`, and `<nome>.f32` beside it,
/// little-endian `f32` in row order; the bytes are checked against `sha256`.
pub fn leggi_campo(nome: &str) -> (toml::Table, ArrayD<f32>) {
    let intestazione = leggi_toml(nome);
    let forma: Vec<usize> = intestazione
        .get("forma")
        .and_then(toml::Value::as_array)
        .unwrap_or_else(|| panic!("record {nome}: manca `forma`"))
        .iter()
        .map(|v| {
            let n = v.as_integer().expect("`forma` deve contenere interi");
            usize::try_from(n).expect("`forma` non puo' avere dimensioni negative")
        })
        .collect();
    assert!(
        (2..=3).contains(&forma.len()),
        "record {nome}: `forma` deve avere due o tre dimensioni, ha {forma:?}"
    );
    let percorso = cartella().join(format!("{nome}.f32"));
    let byte = std::fs::read(&percorso)
        .unwrap_or_else(|e| panic!("record {} illeggibile: {e}", percorso.display()));
    let dichiarato = intestazione
        .get("sha256")
        .and_then(toml::Value::as_str)
        .unwrap_or_else(|| panic!("record {nome}: manca `sha256`"));
    assert_eq!(
        ombra::giornale::somma_di_controllo(&byte),
        dichiarato,
        "record {nome}: il .f32 non e' quello generato"
    );
    let celle: usize = forma.iter().product();
    assert_eq!(
        byte.len(),
        celle * 4,
        "record {nome}: {} byte contro la forma {forma:?}",
        byte.len()
    );
    let valori: Vec<f32> = byte
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect();
    let campo = ArrayD::from_shape_vec(IxDyn(&forma), valori).expect("forma gia' controllata");
    (intestazione, campo)
}
