//! The records generated from the upstream wheel carry the pin of the vendored
//! copy, and every raster record has its `.f32` (checked by `leggi_campo`).

mod comune;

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

/// Stems of the files with the given extension; a missing folder means the
/// records were not generated yet, any other failure panics with the path.
fn nomi_con_estensione(estensione: &str) -> Vec<String> {
    let cartella = comune::cartella();
    if !cartella.exists() {
        return Vec::new();
    }
    let mut nomi = Vec::new();
    for voce in std::fs::read_dir(&cartella)
        .unwrap_or_else(|e| panic!("cartella {} illeggibile: {e}", cartella.display()))
    {
        let percorso = voce
            .unwrap_or_else(|e| panic!("voce di {} illeggibile: {e}", cartella.display()))
            .path();
        if percorso.extension().is_some_and(|x| x == estensione) {
            let nome = percorso
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_else(|| panic!("nome non UTF-8: {}", percorso.display()));
            nomi.push(nome.to_owned());
        }
    }
    nomi.sort();
    nomi
}

#[test]
fn ogni_record_porta_il_pin_della_copia_vendorata() {
    let nomi = nomi_con_estensione("toml");
    assert!(!nomi.is_empty(), "nessun record in tests/record/");

    for orfano in nomi_con_estensione("f32") {
        assert!(
            nomi.contains(&orfano),
            "record {orfano}: {orfano}.f32 senza {orfano}.toml"
        );
    }

    let pin = versione().commit;
    for nome in &nomi {
        let record = comune::leggi_casi(nome);
        assert_eq!(
            pin_del_record(&record),
            Some(pin.as_str()),
            "record {nome}: pin diverso da PROVENIENZA.toml"
        );

        let e_raster = record.contains_key("forma");
        assert_eq!(
            e_raster,
            record.contains_key("sha256"),
            "record {nome}: `forma` e `sha256` vanno insieme"
        );
        // leggi_campo checks forma and sha256 against the bytes.
        if e_raster {
            comune::leggi_campo(nome);
        }
    }
}
