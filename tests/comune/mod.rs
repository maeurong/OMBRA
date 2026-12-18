//! Reader for the records generated once from the upstream wheel
//! (`tests/record/`). Shared by the test files that compare against them, via
//! `mod comune;`.
//!
//! Row 0 of every raster is the northernmost.

// Each test binary includes this module whole and calls only some of it.
#![allow(
    dead_code,
    reason = "shared by several test binaries, each uses a subset"
)]

use std::path::PathBuf;

use ndarray::{ArrayD, IxDyn};

/// Folder holding the records.
pub fn cartella() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("record")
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
