//! The records generated from the upstream wheel carry the pin of the vendored
//! copy, and the raster ones are the bytes that were generated.

mod comune;

use ombra::giornale::somma_di_controllo;
use ombra::motore::versione;

/// Scalar records keep the pin in `[intestazione]`, raster ones at the top.
fn pin_del_record(record: &toml::Table) -> Option<&str> {
    record
        .get("intestazione")
        .and_then(toml::Value::as_table)
        .unwrap_or(record)
        .get("pin")
        .and_then(toml::Value::as_str)
}

#[test]
fn ogni_record_porta_il_pin_della_copia_vendorata() {
    let mut nomi: Vec<String> = std::fs::read_dir(comune::cartella())
        .into_iter()
        .flatten()
        .filter_map(|voce| {
            let percorso = voce.ok()?.path();
            if percorso.extension()? != "toml" {
                return None;
            }
            Some(percorso.file_stem()?.to_str()?.to_owned())
        })
        .collect();
    nomi.sort();
    assert!(!nomi.is_empty(), "nessun record in tests/record/");

    let pin = versione().commit;
    for nome in &nomi {
        let record = comune::leggi_casi(nome);
        assert_eq!(
            pin_del_record(&record),
            Some(pin.as_str()),
            "record {nome}: pin diverso da PROVENIENZA.toml"
        );

        let dati = comune::cartella().join(format!("{nome}.f32"));
        if dati.exists() {
            let dichiarato = record
                .get("sha256")
                .and_then(toml::Value::as_str)
                .unwrap_or_else(|| panic!("record {nome}: manca `sha256`"));
            let byte = std::fs::read(&dati).expect("record .f32 illeggibile");
            assert_eq!(
                somma_di_controllo(&byte),
                dichiarato,
                "record {nome}: il .f32 non e' quello generato"
            );
        }
    }
}
