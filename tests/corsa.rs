//! The Giornale and the Corsa. Degenerate inputs first: every test below fails
//! if the defence it names is removed from `src/giornale.rs` or `src/corsa.rs`.
//!
//! The Giornale is read back **with the TOML parser**, never by looking for a
//! substring: a Giornale that does not re-read does not exist, because the page
//! and the print sheet are renderings of that one file.

mod comune;

use ombra::derivazione::Raster;
use ombra::giornale::{
    conta_provenienza, inviluppo, inviluppo_per_ora, somma_di_controllo, Giornale, GiornaleError,
    Impronta, Ingresso, ASSENTE,
};
use ombra::motore;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

fn tempdir_di_prova(nome: &str) -> PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(nome);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn rileggi(percorso: &std::path::Path) -> toml::Table {
    let testo = fs::read_to_string(percorso).unwrap();
    toml::from_str(&testo).unwrap_or_else(|e| panic!("il Giornale non si rilegge: {e}\n{testo}"))
}

/// Quotes, a backslash and a line break, which is what a user types into an
/// etichetta and what breaks a file written by hand.
const TESTO_OSTILE: &str = "corsa \"buona\" \\ del\nlunedì";

/// The Impronta of the inputs `l_impronta_di_ingressi_fissati_vale_questa`
/// builds. A golden value: it moves only when what goes into an Impronta is
/// meant to move.
const IMPRONTA_FISSATA: &str = "7631d0b8bdebc89ba216960546891b38da17c9a6ddaeaecf8ce0b7e11b01203b";

fn riga(chiave: &str, valore: &str) -> BTreeMap<String, String> {
    BTreeMap::from([(chiave.to_owned(), valore.to_owned())])
}

#[test]
fn la_somma_di_controllo_riproduce_i_vettori_noti() {
    // The three vectors of FIPS 180-4: empty, one block, and the message that
    // needs a second block for its padding.
    assert_eq!(
        somma_di_controllo(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        somma_di_controllo(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        somma_di_controllo(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}

/// The lengths the padding turns on. At 55 bytes the length field is the last
/// eight of one block; at 56 it no longer fits and a whole second block appears;
/// 63, 64, 119 and 120 are the same two steps one block further on. A padding
/// loop that is off by one block is right on every other length, so these are
/// the only lengths that notice.
///
/// Reference values from `hashlib.sha256` on `b"a" * n`.
#[test]
fn la_somma_di_controllo_riproduce_i_bordi_del_riempimento() {
    for (quanti, atteso) in [
        (
            55,
            "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318",
        ),
        (
            56,
            "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a",
        ),
        (
            63,
            "7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34",
        ),
        (
            64,
            "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb",
        ),
        (
            119,
            "31eba51c313a5c08226adf18d4a359cfdfd8d2e816b13f4af952f7ea6584dcfb",
        ),
        (
            120,
            "2f3d335432c70b580af0e8e1b3674a7c020d683aa5f73aaaedfdc55af904c21c",
        ),
    ] {
        assert_eq!(
            somma_di_controllo(&vec![b'a'; quanti]),
            atteso,
            "{quanti} byte"
        );
    }
}

#[test]
fn il_giornale_resta_toml_valido_con_virgolette_barre_e_ritorni_a_capo() {
    let dir = tempdir_di_prova("giornale-ostile");
    let mut giornale = Giornale::apri(&dir, "giornale.toml").unwrap();
    let percorso = giornale.percorso().to_path_buf();
    giornale
        .annota("corsa", &riga("etichetta", TESTO_OSTILE))
        .unwrap();
    giornale.concludi(None).unwrap();

    let tabella = rileggi(&percorso);
    assert_eq!(
        tabella["corsa"]["etichetta"].as_str(),
        Some(TESTO_OSTILE),
        "il testo deve tornare identico, non solo essere presente"
    );
}

#[test]
fn un_giornale_interrotto_non_ha_conclusione_ne_un_esito_al_livello_superiore() {
    let dir = tempdir_di_prova("giornale-interrotto");
    let mut giornale = Giornale::apri(&dir, "giornale.toml").unwrap();
    let percorso = giornale.percorso().to_path_buf();
    giornale
        .annota("corsa", &riga("etichetta", "interrotta"))
        .unwrap();
    giornale
        .annota("derivazione", &riga("celle_costruite", "12"))
        .unwrap();
    drop(giornale);

    let tabella = rileggi(&percorso);
    assert!(tabella.contains_key("corsa"), "i passi già fatti restano");
    assert!(
        tabella.contains_key("derivazione"),
        "i passi già fatti restano"
    );
    assert!(
        !tabella.contains_key("conclusione"),
        "finché [conclusione] non c'è la Corsa non è finita: l'assenza è lo stato"
    );
    assert!(
        !tabella.contains_key("esito"),
        "nessun esito al livello superiore: un file appeso non può riscrivere una riga di sopra"
    );
}

#[test]
fn una_corsa_fallita_conclude_con_esito_fallita_e_l_errore_leggibile() {
    let dir = tempdir_di_prova("giornale-fallito");
    let mut giornale = Giornale::apri(&dir, "giornale.toml").unwrap();
    let percorso = giornale.percorso().to_path_buf();
    giornale
        .annota("corsa", &riga("etichetta", "che fallisce"))
        .unwrap();
    giornale
        .concludi(Some(
            "il periodo «inverno» comincia il 30 febbraio 2021, che non è una data",
        ))
        .unwrap();

    let tabella = rileggi(&percorso);
    let conclusione = tabella["conclusione"].as_table().unwrap();
    assert_eq!(conclusione["esito"].as_str(), Some("fallita"));
    assert!(conclusione["errore"]
        .as_str()
        .unwrap()
        .contains("30 febbraio"));
    assert!(!tabella.contains_key("esito"));
}

#[test]
fn una_corsa_riuscita_conclude_con_esito_riuscita_e_nessun_errore() {
    let dir = tempdir_di_prova("giornale-riuscito");
    let mut giornale = Giornale::apri(&dir, "giornale.toml").unwrap();
    let percorso = giornale.percorso().to_path_buf();
    giornale
        .annota("corsa", &riga("etichetta", "che riesce"))
        .unwrap();
    giornale.concludi(None).unwrap();

    let tabella = rileggi(&percorso);
    let conclusione = tabella["conclusione"].as_table().unwrap();
    assert_eq!(conclusione["esito"].as_str(), Some("riuscita"));
    assert!(!conclusione.contains_key("errore"));
}

#[test]
fn un_campo_tutto_nan_non_si_inventa_un_minimo() {
    let inv = inviluppo("chiome", "m", [f32::NAN; 4], (0.0, 100.0), "");
    assert_eq!(inv.minimo, None);
    assert_eq!(inv.massimo, None);
    assert_eq!(inv.media, None);
    assert_eq!(inv.frazione_senza_dato, 1.0);
    assert!(
        !inv.fuori_intervallo,
        "senza dato non c'è niente da segnalare"
    );
}

#[test]
fn l_inviluppo_conta_solo_le_celle_con_dato() {
    let inv = inviluppo(
        "chiome",
        "m",
        [f32::NAN, 2.0, 4.0, f32::NAN],
        (0.0, 100.0),
        "",
    );
    assert_eq!(inv.minimo, Some(2.0));
    assert_eq!(inv.massimo, Some(4.0));
    assert_eq!(inv.media, Some(3.0));
    assert_eq!(inv.frazione_senza_dato, 0.5);
}

#[test]
fn un_valore_fuori_dall_intervallo_plausibile_alza_la_bandiera_e_viene_riportato() {
    let inv = inviluppo("ore di sole", "h", [0.5, 3.0], (0.0, 1.0), "");
    assert!(inv.fuori_intervallo);
    assert_eq!(inv.massimo, Some(3.0), "il valore si riporta comunque");

    let dentro = inviluppo("ore di sole", "h", [0.0, 1.0], (0.0, 1.0), "");
    assert!(!dentro.fuori_intervallo, "gli estremi sono dentro");
}

#[test]
fn l_impronta_cambia_se_cambia_un_solo_byte_di_un_ingresso() {
    let dir = tempdir_di_prova("impronta-byte");
    let file = dir.join("meteo.epw");
    fs::write(&file, "abc").unwrap();
    let motore = motore::versione();
    let calcola = || {
        Impronta::calcola(
            &[Ingresso::leggi(&file, &dir, "meteo")],
            "0.1.0",
            &motore,
            "p",
        )
    };

    let prima = calcola();
    fs::write(&file, "abd").unwrap();
    assert_ne!(prima, calcola(), "un byte diverso, Impronta diversa");
}

#[test]
fn l_impronta_cambia_se_cambiano_i_parametri_o_il_binario() {
    let dir = tempdir_di_prova("impronta-parametri");
    let file = dir.join("meteo.epw");
    fs::write(&file, "abc").unwrap();
    let motore = motore::versione();
    let ingressi = [Ingresso::leggi(&file, &dir, "meteo")];

    let base = Impronta::calcola(&ingressi, "0.1.0", &motore, "p");
    assert_ne!(base, Impronta::calcola(&ingressi, "0.2.0", &motore, "p"));
    assert_ne!(base, Impronta::calcola(&ingressi, "0.1.0", &motore, "q"));
}

#[test]
fn un_ingresso_assente_non_e_mai_identico_a_uno_presente() {
    let dir = tempdir_di_prova("impronta-assente");
    let file = dir.join("mai-scritto.epw");
    let motore = motore::versione();

    let mancante = Ingresso::leggi(&file, &dir, "meteo");
    assert_eq!(mancante.sha256, ASSENTE);
    let senza = Impronta::calcola(&[mancante], "0.1.0", &motore, "p");

    // Including the text an absent input writes: a file whose contents are the
    // word "assente" is still a file that is there.
    for contenuto in ["", "assente", ASSENTE] {
        fs::write(&file, contenuto).unwrap();
        let presente = Impronta::calcola(
            &[Ingresso::leggi(&file, &dir, "meteo")],
            "0.1.0",
            &motore,
            "p",
        );
        assert_ne!(senza, presente, "contenuto «{contenuto}»");
    }
}

#[test]
fn la_provenienza_si_conta_per_anello_della_catena() {
    use ombra::dominio::*;
    let provenienza = |altezza| Provenienza {
        origine: "prova".into(),
        altezza,
    };
    let scenario = Scenario {
        nome: "prova".into(),
        derivato_da: None,
        terreno_m: vec![0.0; 4],
        provenienza: provenienza(FonteAltezza::Predefinito),
        edifici: vec![
            Edificio {
                altezza_m: 6.0,
                provenienza: Some(provenienza(FonteAltezza::Rilievo)),
                impronta: vec![],
            },
            Edificio {
                altezza_m: 3.0,
                provenienza: Some(provenienza(FonteAltezza::NumeroDiPiani)),
                impronta: vec![],
            },
            Edificio {
                altezza_m: 3.0,
                provenienza: Some(provenienza(FonteAltezza::ModelloDiSuperficie)),
                impronta: vec![],
            },
        ],
        // No provenienza of its own: it inherits the Scenario's link.
        alberi: vec![Albero {
            posizione_m: (0.5, 0.5),
            specie: "020027".into(),
            altezza_m: 12.0,
            frazione_tronco: 0.45,
            provenienza: None,
        }],
        superfici: vec![],
    };

    let conteggio = conta_provenienza(&scenario);
    assert_eq!(conteggio.rilievo, 1);
    assert_eq!(conteggio.numero_di_piani, 1);
    assert_eq!(conteggio.modello_di_superficie, 1);
    assert_eq!(
        conteggio.predefinito, 1,
        "l'albero eredita l'anello dello Scenario"
    );
}

/// The branch a value *below* the minimum takes. Nothing in this project ever
/// produced one, so the branch was never walked: a plausible range with only its
/// upper half enforced is half a check.
#[test]
fn un_valore_sotto_il_minimo_plausibile_alza_la_bandiera_e_viene_riportato() {
    let inv = inviluppo("quota", "m", [-3.0, 5.0], (0.0, 10.0), "");
    assert!(inv.fuori_intervallo);
    assert_eq!(inv.minimo, Some(-3.0), "il valore si riporta comunque");
}

/// The Giornale is read by a person. The reproducibility lives in the Impronta,
/// not in the fifteenth decimal of a mean.
#[test]
fn l_inviluppo_arrotonda_le_cifre_che_scrive() {
    let inv = inviluppo("quota", "m", [10.0, 18.0, 15.0, f32::NAN], (0.0, 100.0), "");
    assert_eq!(inv.media, Some(14.3333));
    assert_eq!(inv.frazione_senza_dato, 0.25);

    let terzi = inviluppo("quota", "m", [f32::NAN, f32::NAN, 1.0], (0.0, 100.0), "");
    assert_eq!(terzi.frazione_senza_dato, 0.6667);
}

/// A field of a Giornale that a reader can misread has to carry the sentence
/// that stops them: `frazione_senza_dato` on the canopies is not missing data.
#[test]
fn ogni_campo_porta_la_sua_nota() {
    let inv = inviluppo("chiome", "m", [1.0], (0.0, 100.0), "una nota qualunque");
    assert_eq!(inv.nota, "una nota qualunque");
}

/// Two files with the same bytes under two different names are two different
/// inputs, and a Corsa that read one did not read the other.
#[test]
fn l_impronta_cambia_se_cambia_il_percorso_di_un_ingresso() {
    let dir = tempdir_di_prova("impronta-percorso");
    fs::write(dir.join("uno.epw"), "abc").unwrap();
    fs::write(dir.join("due.epw"), "abc").unwrap();
    let motore = motore::versione();
    let impronta = |nome: &str| {
        Impronta::calcola(
            &[Ingresso::leggi(dir.join(nome), &dir, "meteo")],
            "0.1.0",
            &motore,
            "p",
        )
    };
    assert_ne!(impronta("uno.epw"), impronta("due.epw"));
}

/// The pinned kernel is half of what makes the answer what it is, and the
/// Giornale cites it. An Impronta blind to it would call two Corse the same
/// Corsa across a change of engine.
#[test]
fn l_impronta_cambia_se_cambia_il_motore() {
    let motore = |commit: &str, data: &str| ombra::motore::VersioneMotore {
        commit: commit.to_owned(),
        data_presa: data.to_owned(),
    };
    let base = Impronta::calcola(&[], "0.1.0", &motore("aaa", "2026-01-01"), "p");
    assert_ne!(
        base,
        Impronta::calcola(&[], "0.1.0", &motore("bbb", "2026-01-01"), "p"),
        "commit diverso"
    );
    assert_ne!(
        base,
        Impronta::calcola(&[], "0.1.0", &motore("aaa", "2026-01-02"), "p"),
        "data di presa diversa"
    );
}

/// A fixed value, so that a change to what goes into the Impronta or to the
/// order it goes in has somewhere to fail. Regenerate it on purpose, never to
/// make a red test green.
#[test]
fn l_impronta_di_ingressi_fissati_vale_questa() {
    let motore = ombra::motore::VersioneMotore {
        commit: "0000000000000000000000000000000000000000".into(),
        data_presa: "2026-01-01".into(),
    };
    let ingresso = |percorso: &str| Ingresso {
        percorso: percorso.to_owned(),
        ruolo: "scenario".to_owned(),
        sha256: somma_di_controllo(percorso.as_bytes()),
        usato: true,
    };
    let ingressi = [ingresso("scenari/a.toml"), ingresso("scenari/b.toml")];
    assert_eq!(
        Impronta::calcola(&ingressi, "0.1.0", &motore, "parametri").testo(),
        IMPRONTA_FISSATA
    );

    let invertiti = [ingressi[1].clone(), ingressi[0].clone()];
    assert_ne!(
        Impronta::calcola(&invertiti, "0.1.0", &motore, "parametri").testo(),
        IMPRONTA_FISSATA,
        "l'ordine degli ingressi è parte dell'Impronta"
    );
}

/// A Progetto is a folder that gets copied, moved and unzipped somewhere else.
/// Its Corse are the same Corse afterwards, or the reproducibility this project
/// promises at the head of `src/corsa.rs` is not true.
#[test]
fn lo_stesso_progetto_in_due_cartelle_ha_la_stessa_impronta() {
    let motore = motore::versione();
    let impronta_di = |nome: &str| {
        let dir = tempdir_di_prova(nome);
        fs::create_dir_all(dir.join("scenari")).unwrap();
        fs::write(dir.join("scenari/stato-di-fatto.toml"), "abc").unwrap();
        Impronta::calcola(
            &[Ingresso::leggi(
                dir.join("scenari/stato-di-fatto.toml"),
                &dir,
                "scenario",
            )],
            "0.1.0",
            &motore,
            "p",
        )
    };
    assert_eq!(impronta_di("progetto-qui"), impronta_di("progetto-altrove"));
}

/// The Giornale refuses to write through a link. `giornale.toml` was covered and
/// its folders were not, which is the half that a `corse -> /etc` uses.
#[test]
fn un_giornale_sotto_una_cartella_collegata_e_rifiutato() {
    corse_altrove_si_rifiutano("corse-collegate", comune::collega_cartella);
}

/// A junction leads elsewhere as a symbolic link does, and on Windows anyone
/// can create one.
#[cfg(windows)]
#[test]
fn un_giornale_sotto_una_giunzione_e_rifiutato() {
    corse_altrove_si_rifiutano("corse-con-giunzione", comune::crea_giunzione);
}

fn corse_altrove_si_rifiutano(nome: &str, collega: fn(&std::path::Path, &std::path::Path)) {
    let dir = tempdir_di_prova(nome);
    fs::create_dir_all(dir.join("altrove")).unwrap();
    collega(&dir.join("altrove"), &dir.join("corse"));
    for (radice, relativo) in [
        (dir.clone(), "corse/abc/giornale.toml"),
        // `lstat` follows a link that has a separator after it.
        (dir.join("corse/"), "abc/giornale.toml"),
    ] {
        let err = Giornale::apri(&radice, relativo).expect_err("deve fallire");
        assert!(
            matches!(err, ombra::giornale::GiornaleError::Collegamento(_)),
            "{}: {err:?}",
            radice.display()
        );
        assert!(
            !dir.join("altrove/abc").exists(),
            "nessuna scrittura attraverso il collegamento"
        );
    }
}

#[test]
fn un_giornale_che_e_un_collegamento_e_rifiutato() {
    let dir = tempdir_di_prova("giornale-collegato");
    fs::write(dir.join("fuori.toml"), "").unwrap();
    comune::collega_file(&dir.join("fuori.toml"), &dir.join("giornale.toml"));
    let err = Giornale::apri(&dir, "giornale.toml").expect_err("deve fallire");
    assert!(
        matches!(err, ombra::giornale::GiornaleError::Collegamento(_)),
        "variante: {err:?}"
    );
    assert_eq!(
        fs::read_to_string(dir.join("fuori.toml")).unwrap(),
        "",
        "nessuna scrittura attraverso il collegamento"
    );
}

/// `lstat` can fail on a link that a write goes through: a failure does not say
/// that there is no link.
#[cfg(target_os = "macos")]
#[test]
fn un_giornale_sotto_un_collegamento_che_non_si_legge_e_rifiutato() {
    let dir = tempdir_di_prova("corse-collegate-illeggibili");
    let fuori = dir.join("altrove/abc/giornale.toml");
    fs::create_dir_all(dir.join("altrove/abc")).unwrap();
    fs::write(&fuori, "di un altro").unwrap();
    comune::collega_cartella(&dir.join("altrove"), &dir.join("corse"));
    comune::nega_gli_attributi(&dir.join("corse"));
    let esito = Giornale::apri(&dir, "corse/abc/giornale.toml");
    // Left there, it would stop `git worktree remove`.
    fs::remove_file(dir.join("corse")).unwrap();
    assert_eq!(
        fs::read_to_string(&fuori).unwrap(),
        "di un altro",
        "nessuna scrittura attraverso il collegamento"
    );
    assert!(
        matches!(&esito, Err(GiornaleError::Io { percorso, causa })
            if *percorso == dir.join("corse")
                && causa.kind() == std::io::ErrorKind::PermissionDenied),
        "variante: {esito:?}"
    );
}

// ---------------------------------------------------------------------------
// La Corsa
// ---------------------------------------------------------------------------

use ombra::corsa::{self, CorsaError, Esito, Grandezza, NonAbbinato};
use ombra::dominio::{
    Albero, Data, Edificio, FonteAltezza, Griglia, ModelloDiCielo, Periodo, Postura, Progetto,
    Provenienza, PuntoDiOsservazione, Rettangolo, ScelteDiProgetto, Scenario, Superficie,
    TipoSuperficie, VerificheDiProgetto,
};
use ombra::lingua::ITALIANO;

/// Why a Corsa failed, in the words of its Giornale. `None` when it did not.
fn errore_di(esito: &Esito) -> Option<String> {
    esito.errore.as_ref().map(ToString::to_string)
}

/// A Progetto with one flat Scenario and a tower in the middle of it.
fn progetto_di_prova(lato: usize, periodi: Vec<Periodo>) -> Progetto {
    let mezzo = (lato / 2) as f64;
    Progetto {
        nome: "prova".into(),
        griglia: Griglia {
            nx: lato,
            ny: lato,
            passo_m: 1.0,
            crs: "EPSG:4326".into(),
            origine: (12.56, 43.07),
            rotazione_gradi: 0.0,
        },
        punti: vec![],
        scenari: vec![Scenario {
            nome: "stato-di-fatto".into(),
            derivato_da: None,
            terreno_m: vec![0.0; lato * lato],
            provenienza: Provenienza {
                origine: "prova".into(),
                altezza: FonteAltezza::Predefinito,
            },
            edifici: vec![Edificio {
                altezza_m: 10.0,
                provenienza: Some(Provenienza {
                    origine: "prova".into(),
                    altezza: FonteAltezza::Rilievo,
                }),
                impronta: vec![Rettangolo {
                    x_min_m: mezzo - 1.0,
                    y_min_m: mezzo - 1.0,
                    x_max_m: mezzo + 1.0,
                    y_max_m: mezzo + 1.0,
                }],
            }],
            alberi: vec![],
            superfici: vec![],
        }],
        periodi,
        scelte: ScelteDiProgetto::default(),
        verifiche: VerificheDiProgetto::default(),
    }
}

fn albero_di_prova(specie: &str, posizione_m: (f64, f64)) -> Albero {
    Albero {
        posizione_m,
        specie: specie.into(),
        altezza_m: 12.0,
        frazione_tronco: 0.35,
        provenienza: Some(Provenienza {
            origine: "prova".into(),
            altezza: FonteAltezza::Predefinito,
        }),
    }
}

fn periodo(nome: &str, mese: u32, giorno: u32, ore: u32) -> Periodo {
    Periodo {
        nome: nome.into(),
        meteo: "materiale università/ITA_Perugia.161810_IGDG.epw".into(),
        ore,
        direzione_vento_gradi: Some(45.0),
        inizio: Data {
            anno: 2021,
            mese,
            giorno,
        },
    }
}

/// Writes the Progetto with an hourly weather file for every Periodo, and runs
/// it. A Corsa without a weather file stops, so a test that is not about the
/// weather has to give it one.
fn scrivi_ed_esegui(nome: &str, progetto: &Progetto) -> (PathBuf, corsa::Rapporto) {
    let dir = tempdir_di_prova(nome);
    let mut progetto = progetto.clone();
    for periodo in &mut progetto.periodi {
        periodo.meteo = scrivi_meteo_del_periodo(&dir, periodo);
    }
    ombra::progetto::scrivi(&dir, &progetto).unwrap();
    let rapporto = corsa::esegui_progetto(&dir).unwrap();
    (dir, rapporto)
}

/// A Progetto hands `corse` to the Giornale as the folder to start from, and an
/// archive can carry a link in its place.
#[test]
fn una_cartella_corse_collegata_non_porta_il_giornale_altrove() {
    il_progetto_non_scrive_oltre_corse("progetto-corse-collegata", comune::collega_cartella);
}

/// A junction leads elsewhere as a symbolic link does, and on Windows anyone
/// can create one.
#[cfg(windows)]
#[test]
fn una_cartella_corse_che_e_una_giunzione_non_porta_il_giornale_altrove() {
    il_progetto_non_scrive_oltre_corse("progetto-corse-giunzione", comune::crea_giunzione);
}

fn il_progetto_non_scrive_oltre_corse(nome: &str, collega: fn(&std::path::Path, &std::path::Path)) {
    let dir = tempdir_di_prova(nome);
    fs::create_dir(dir.join("altrove")).unwrap();
    collega(&dir.join("altrove"), &dir.join("corse"));
    let progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 1)]);
    ombra::progetto::scrivi(&dir, &progetto).unwrap();
    let errore = corsa::esegui_progetto(&dir).err();
    assert_eq!(
        fs::read_dir(dir.join("altrove")).unwrap().count(),
        0,
        "nessuna scrittura attraverso il collegamento"
    );
    assert!(
        matches!(&errore, Some(CorsaError::Giornale(GiornaleError::Collegamento(p)))
            if *p == dir.join("corse")),
        "variante: {errore:?}"
    );
}

/// The folder that whoever runs OMBRA names is their own, and so is a link on the
/// way to it.
#[test]
fn un_progetto_raggiunto_da_un_collegamento_si_esegue() {
    let qui = tempdir_di_prova("progetto-raggiunto-da-un-collegamento");
    fs::create_dir(qui.join("vero")).unwrap();
    let dir = qui.join("via");
    comune::collega_cartella(&qui.join("vero"), &dir);
    let progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 1)]);
    ombra::progetto::scrivi(&dir, &progetto).unwrap();
    let rapporto = corsa::esegui_progetto(&dir).unwrap();
    assert!(rapporto.corse[0].giornale.is_file());
}

/// The Giornale of a Corsa run again takes the place of the old one. That one
/// can be a hard link, which `lstat` shows as a regular file, and emptying a file
/// empties it under all its names.
#[test]
fn rifare_una_corsa_lascia_intatto_il_file_legato_al_suo_giornale() {
    let progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 1)]);
    let (dir, rapporto) = scrivi_ed_esegui("giornale-con-hard-link", &progetto);
    let giornale = &rapporto.corse[0].giornale;
    let fuori = dir.join("fuori.toml");
    fs::write(&fuori, "di un altro").unwrap();
    fs::remove_file(giornale).unwrap();
    fs::hard_link(&fuori, giornale).unwrap();

    // Over the hard link first, then over the Giornale that took its place.
    for _ in 0..2 {
        let rifatta = corsa::esegui_progetto(&dir).unwrap();
        assert_eq!(
            fs::read_to_string(&fuori).unwrap(),
            "di un altro",
            "la scrittura è uscita dal Progetto"
        );
        assert_eq!(rifatta.corse[0].giornale, *giornale);
        // TOML refuses a second `[conclusione]`: a Giornale that re-reads has one.
        let tabella = rileggi(giornale);
        assert_eq!(tabella["conclusione"]["esito"].as_str(), Some("riuscita"));
    }
}

#[test]
fn due_periodi_nella_stessa_stagione_condividono_una_sola_derivazione() {
    let progetto = progetto_di_prova(
        6,
        vec![periodo("luglio", 7, 15, 1), periodo("agosto", 8, 15, 1)],
    );
    let (_, rapporto) = scrivi_ed_esegui("una-derivazione", &progetto);
    assert_eq!(rapporto.corse.len(), 2);
    assert_eq!(
        rapporto.derivazioni, 1,
        "stesso Scenario e stessa Stagione: la Derivazione si fa una volta sola"
    );
}

#[test]
fn due_periodi_di_stagioni_diverse_derivano_due_volte() {
    let progetto = progetto_di_prova(
        6,
        vec![periodo("estate", 7, 15, 1), periodo("inverno", 1, 15, 1)],
    );
    let (_, rapporto) = scrivi_ed_esegui("due-derivazioni", &progetto);
    assert_eq!(rapporto.corse.len(), 2);
    assert_eq!(
        rapporto.derivazioni, 2,
        "il Periodo senza foglie toglie le chiome decidue: il raster cambia davvero"
    );
}

#[test]
fn un_periodo_con_una_data_impossibile_fa_fallire_la_corsa_invece_di_andare_in_panico() {
    // 29 February 2021: the file has the day, a typical year being cut from
    // leap and non-leap years alike, and the Periodo's year does not.
    let progetto = progetto_di_prova(6, vec![periodo("impossibile", 2, 29, 1)]);
    let (_, rapporto) = scrivi_ed_esegui("data-impossibile", &progetto);

    let esito = &rapporto.corse[0];
    let errore = errore_di(esito).expect("la Corsa deve fallire");
    assert!(
        errore.contains("29/2/2021"),
        "l'errore nomina la data: {errore}"
    );
    assert!(errore.contains("non è una data"), "{errore}");

    let tabella = rileggi(&esito.giornale);
    assert_eq!(tabella["conclusione"]["esito"].as_str(), Some("fallita"));
    assert!(
        tabella.contains_key("derivazione"),
        "i passi già fatti restano nel Giornale"
    );
    assert!(
        !tabella.contains_key("campo"),
        "nessun campo è stato calcolato"
    );
    assert!(!tabella.contains_key("esito"));
}

#[test]
fn una_griglia_senza_latitudine_fa_fallire_la_corsa_invece_di_indovinarla() {
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 1)]);
    progetto.griglia.crs = "EPSG:32633".into();
    let (_, rapporto) = scrivi_ed_esegui("crs-proiettato", &progetto);

    let errore = errore_di(&rapporto.corse[0]).expect("senza latitudine non c'è sole");
    assert!(errore.contains("EPSG:32633"), "{errore}");
}

/// `progetto` on flat ground, on a Griglia of `nx` by `ny` cells.
fn sulla_griglia(mut progetto: Progetto, nx: usize, ny: usize, passo_m: f64) -> Progetto {
    progetto.griglia.nx = nx;
    progetto.griglia.ny = ny;
    progetto.griglia.passo_m = passo_m;
    progetto.scenari[0].terreno_m = vec![0.0; nx * ny];
    progetto
}

/// Around a cell the Motore reads the ground within 22 m for a person standing,
/// 15 m seated, counted parallel to the sides of the Griglia. A step past the
/// short side panicked, and left the Giornale without its `[conclusione]`.
#[test]
fn una_griglia_stretta_porta_a_termine_la_corsa() {
    let tmrt = |postura: Postura, nx: usize, ny: usize, passo_m: f64| {
        let mut progetto = progetto_di_prova(20, vec![periodo("estate", 7, 15, 8)]);
        progetto.scelte.postura = postura;
        progetto.scenari[0].edifici.clear();
        let progetto = sulla_griglia(progetto, nx, ny, passo_m);
        let nome = format!("griglia-{postura:?}-{nx}-{ny}-{passo_m}");
        let (_, mut rapporto) = scrivi_ed_esegui(&nome, &progetto);
        let esito = rapporto.corse.remove(0);
        assert_eq!(errore_di(&esito), None, "{nome}");
        let conclusione = &rileggi(&esito.giornale)["conclusione"];
        assert_eq!(conclusione["esito"].as_str(), Some("riuscita"), "{nome}");
        esito.campi.unwrap().temperatura_media_radiante
    };
    for (postura, nx, ny, passo_m) in [
        (Postura::InPiedi, 20, 60, 1.0),
        (Postura::InPiedi, 30, 5, 2.0),
        // The fewest cells a side may have.
        (Postura::InPiedi, 2, 30, 0.5),
        // The radius is in metres: with small cells a side of 22 is short too.
        (Postura::Seduta, 22, 24, 0.5),
    ] {
        // On open flat ground the Tmrt must not depend on the shape of the
        // Griglia: the expected value comes from one wide enough for the whole
        // radius.
        let larga = tmrt(postura, 22, 22, 1.0);
        for (ora, campo) in tmrt(postura, nx, ny, passo_m).iter().enumerate() {
            let attesa = larga[ora][[0, 0]];
            for (cella, tmrt) in campo.indexed_iter() {
                assert!(
                    (tmrt - attesa).abs() < 1e-3,
                    "{postura:?}, {nx} × {ny} celle di {passo_m} m, Ora {ora}, \
                     cella {cella:?}: Tmrt {tmrt}, attesa {attesa}"
                );
            }
        }
    }
}

/// On a short side of 7 cells the kernel takes 8 steps, the last one 7 cells
/// away, and the cap must leave them all: water 7 rows away still cools the
/// first row. Seated, the radius is 15 m, 7.5 cells of 2 m that the kernel
/// rounds to 8. Standing it is 22 m, and the cap stops it at 8 steps: on 8
/// rows, where the Corsa finished without the cap too, and on 9, where it
/// panicked.
#[test]
fn il_limite_lascia_i_passi_che_il_nucleo_accetta() {
    for (postura, ny) in [
        (Postura::Seduta, 8),
        (Postura::InPiedi, 8),
        (Postura::InPiedi, 9),
    ] {
        let prima_riga = |nome: &str, superfici: Vec<Superficie>| {
            let mut progetto = progetto_di_prova(20, vec![periodo("estate", 7, 15, 9)]);
            progetto.scelte.postura = postura;
            progetto.scenari[0].edifici.clear();
            progetto.scenari[0].superfici = superfici;
            let nome = format!("{nome}-{postura:?}-{ny}");
            let (_, rapporto) = scrivi_ed_esegui(&nome, &sulla_griglia(progetto, 7, ny, 2.0));
            assert_eq!(errore_di(&rapporto.corse[0]), None, "{nome}");
            let campi = rapporto.corse[0].campi.as_ref().unwrap();
            campi.temperatura_media_radiante[8].row(0).to_vec()
        };
        // The first row is the northernmost, and `y` grows northwards.
        let y_min_m = 2.0 * (ny - 8) as f64;
        let acqua = Superficie {
            tipo: TipoSuperficie::Acqua,
            impronta: vec![Rettangolo {
                x_min_m: 0.0,
                y_min_m,
                x_max_m: 14.0,
                y_max_m: y_min_m + 2.0,
            }],
        };
        let asciutta = prima_riga("senza-acqua", vec![]);
        let bagnata = prima_riga("con-acqua", vec![acqua]);
        for (asciutta, bagnata) in asciutta.iter().zip(&bagnata) {
            assert!(
                asciutta - bagnata > 0.01,
                "{postura:?}, 7 × {ny} celle: da {asciutta} a {bagnata} °C"
            );
        }
    }
}

#[test]
fn il_giornale_di_una_corsa_si_rilegge_col_parser_anche_con_testo_ostile() {
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 2)]);
    progetto.nome = TESTO_OSTILE.into();
    progetto.scenari[0].provenienza.origine = TESTO_OSTILE.into();
    let (_, rapporto) = scrivi_ed_esegui("corsa-ostile", &progetto);

    let esito = &rapporto.corse[0];
    assert_eq!(errore_di(esito), None);
    let tabella = rileggi(&esito.giornale);
    assert_eq!(tabella["corsa"]["progetto"].as_str(), Some(TESTO_OSTILE));
    assert_eq!(
        tabella["scenario"]["provenienza_origine"].as_str(),
        Some(TESTO_OSTILE)
    );
}

#[test]
fn il_giornale_registra_ingressi_versioni_scelte_e_inviluppi() {
    let progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 2)]);
    let (_, rapporto) = scrivi_ed_esegui("giornale-completo", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);

    assert_eq!(
        tabella["corsa"]["impronta"].as_str(),
        Some(rapporto.corse[0].impronta.testo())
    );
    assert!(!tabella["corsa"]["citazione"].as_str().unwrap().is_empty());
    assert_eq!(
        tabella["motore"]["commit"].as_str(),
        Some(motore::versione().commit.as_str())
    );
    // Written out and not read from the build: the Impronta takes the version
    // and not the way a field is computed, so each version that changes a
    // field is a number this test has to name. 0.3.0 stopped counting twice
    // the sky two canopy layers share; 0.4.0 took the sun from upstream's SPA;
    // 0.5.0 carried the chain to Tmrt and UTCI. 0.6.0 subtracts the rotation of
    // the Griglia from the azimuth of the sun; 0.7.0 orients the Muri near the
    // edge of the Griglia away from their Edificio. 0.8.0 changes no result: it
    // gives the Verifica del Motore a section, and two Giornali of different
    // shape do not carry the same version.
    assert_eq!(tabella["binario"]["versione"].as_str(), Some("0.8.0"));
    assert_eq!(tabella["griglia"]["nx"].as_integer(), Some(6));
    assert_eq!(
        tabella["derivazione"]["celle_costruite"].as_integer(),
        Some(4)
    );
    assert_eq!(tabella["provenienza"]["rilievo"].as_integer(), Some(1));
    assert!(tabella.contains_key("riproducibilita"));
    assert!(tabella.contains_key("verifiche_per_rilascio"));

    let ingressi = tabella["ingresso"].as_array().unwrap();
    let ruoli: Vec<&str> = ingressi
        .iter()
        .map(|i| i["ruolo"].as_str().unwrap())
        .collect();
    assert!(ruoli.contains(&"manifesto"));
    assert!(ruoli.contains(&"scenario"));
    assert!(ruoli.contains(&"periodo"));
    assert!(
        ruoli.contains(&"meteo"),
        "i valori meteorologici sono un ingresso, non un risultato"
    );

    let campi = tabella["campo"].as_array().unwrap();
    let nomi: Vec<&str> = campi.iter().map(|c| c["campo"].as_str().unwrap()).collect();
    assert!(nomi.contains(&"frazione illuminata media"));
    assert!(nomi.contains(&"ore di sole"));
    assert!(
        !nomi.contains(&"chiome"),
        "questo Scenario non ha alberi: un campo delle chiome tutto senza dato \
         direbbe che qualcosa è stato misurato e non trovato"
    );
}

#[test]
fn il_giornale_dichiara_ogni_strato_di_chioma_con_la_sua_trasmissivita() {
    let mut progetto = progetto_di_prova(6, vec![periodo("inverno", 1, 15, 2)]);
    // A pine and a plane tree: in January the first is still in leaf and the
    // second is bare, so the Corsa carries two layers and the Giornale has to
    // name both.
    progetto.scenari[0].alberi = vec![
        albero_di_prova("020027", (1.5, 1.5)),
        albero_di_prova("020060", (4.5, 4.5)),
    ];
    let (_, rapporto) = scrivi_ed_esegui("giornale-strati", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);

    assert_eq!(
        tabella["derivazione"]["chiome_spogliate"].as_integer(),
        Some(1)
    );
    let campi = tabella["campo"].as_array().unwrap();
    let nomi: Vec<&str> = campi.iter().map(|c| c["campo"].as_str().unwrap()).collect();
    assert!(nomi.contains(&"chiome"), "{nomi:?}");
    assert!(nomi.contains(&"chiome spoglie"), "{nomi:?}");
    for (campo, per_cento) in [("chiome", "3"), ("chiome spoglie", "50")] {
        let nota = campi
            .iter()
            .find(|c| c["campo"].as_str() == Some(campo))
            .unwrap()["nota"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(
            nota.contains(&format!("{per_cento} per cento")),
            "la nota di «{campo}» non dice quanto lascia passare: {nota}"
        );
        assert!(
            nota.contains("monte ne tiene uno") && nota.contains("17,03 °C"),
            "con due Strati la nota di «{campo}» dichiara la divergenza da monte: {nota}"
        );
    }
}

#[test]
fn con_uno_strato_solo_la_nota_non_parla_di_due() {
    let tabella = giornale_di_bastia();
    let nota = tabella["campo"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["campo"].as_str() == Some("chiome"))
        .expect("Bastia d'estate ha uno Strato di chioma")["nota"]
        .as_str()
        .unwrap();
    assert!(!nota.contains("monte ne tiene uno"), "{nota}");
}

/// The fields of a record from column 6 on, all present: 24.0 degrees, 55 per
/// cent, 98792 Pa, 120, 300 and 80 W/m2 of global, direct and diffuse
/// radiation, 4.0 m/s of wind.
const CAMPI_DAL_SESTO: [&str; 30] = [
    "?9?9",
    "24.0",
    "7.2",
    "55",
    "98792",
    "9999",
    "9999",
    "290",
    "120",
    "300",
    "80",
    "999900",
    "999900",
    "999900",
    "99990",
    "45",
    "4.0",
    "1",
    "1",
    "999.0",
    "999",
    "9",
    "999999999",
    "0",
    "0.0000",
    "0",
    "88",
    "999.000",
    "999.0",
    "99.0",
];

/// One record of an EPW, with the columns in `cambia` (numbered from 1, as the
/// format numbers them) replaced.
fn riga_epw(mese: u32, giorno: u32, ora: u32, minuto: &str, cambia: &[(usize, &str)]) -> String {
    let mut campi = CAMPI_DAL_SESTO;
    for (colonna, valore) in cambia {
        campi[colonna - 6] = valore;
    }
    format!("2005,{mese},{giorno},{ora},{minuto},{}", campi.join(","))
}

/// An EPW whose time zone is `fuso` and whose records are `righe`.
fn testo_epw(fuso: f64, righe: &[String]) -> String {
    let mut testo = format!("LOCATION,Prova,-,ITA,X,000000,43.07,12.56,{fuso},213.0");
    for _ in 0..7 {
        testo.push_str("\nRIGA DI INTESTAZIONE,ignorata");
    }
    for riga in righe {
        testo.push('\n');
        testo.push_str(riga);
    }
    testo.push('\n');
    testo
}

/// The weather the `righe` describe, parsed in memory as a file of time zone
/// `fuso`: no file written, no file read.
fn epw_da_righe(fuso: f64, righe: &[String]) -> ombra::meteo::Epw {
    ombra::meteo::Epw::da_testo(std::path::Path::new("prova.epw"), &testo_epw(fuso, righe)).unwrap()
}

/// A weather file with `fuso` as its time zone and one record of `mese` per
/// `(giorno, ora, minuto)`, written into the Progetto so the test does not
/// depend on a file that is not in the repository.
fn scrivi_epw_di(
    dir: &std::path::Path,
    fuso: f64,
    mese: u32,
    record: &[(u32, u32, &str)],
) -> PathBuf {
    let righe: Vec<String> = record
        .iter()
        .map(|(giorno, ora, minuto)| riga_epw(mese, *giorno, *ora, minuto, &[]))
        .collect();
    let percorso = dir.join("prova.epw");
    fs::write(&percorso, testo_epw(fuso, &righe)).unwrap();
    percorso
}

/// The hourly file a Periodo runs on: whole days from its first one, as many
/// as its Ore need, every value present, written into `dir` under the name of
/// the Periodo. Time zone +1, which is Bastia's.
fn scrivi_meteo_del_periodo(dir: &std::path::Path, periodo: &Periodo) -> PathBuf {
    let giorni = periodo.ore.div_ceil(24);
    let righe: Vec<String> = (0..giorni)
        .flat_map(|d| {
            (1..=24).map(move |ora| {
                riga_epw(
                    periodo.inizio.mese,
                    periodo.inizio.giorno + d,
                    ora,
                    "0",
                    &[],
                )
            })
        })
        .collect();
    let percorso = dir.join(format!("{}.epw", periodo.nome));
    fs::write(&percorso, testo_epw(1.0, &righe)).unwrap();
    percorso
}

/// 15 and 16 July, one record per hour, every minute field as given.
fn due_giorni(minuto: &'static str) -> Vec<(u32, u32, &'static str)> {
    [15, 16]
        .into_iter()
        .flat_map(|giorno| (1..=24).map(move |ora| (giorno, ora, minuto)))
        .collect()
}

fn scrivi_epw(dir: &std::path::Path, fuso: f64) -> PathBuf {
    scrivi_epw_di(dir, fuso, 7, &due_giorni("0"))
}

/// Runs a Corsa of forty-eight Ore at `latitudine`, with a weather file on the
/// clock `fuso`, and checks it against the sun of `k + 0:30`, Ora by Ora: the
/// series of a Punto, and the map of the hours in the sun. Returns the series
/// and the elevation of the sun at 23:30 of the first day, which is the sun of
/// Ora 23.
fn cammina_col_sole_al_centro(nome: &str, latitudine: f64, fuso: f64) -> (Vec<f64>, f64) {
    const ORE: u32 = 48;
    let dir = tempdir_di_prova(nome);
    let epw = scrivi_epw(&dir, fuso);
    let mut progetto = progetto_di_prova(21, vec![periodo("estate", 7, 15, ORE)]);
    progetto.griglia.origine.1 = latitudine;
    progetto.periodi[0].meteo = epw;
    // West of the tower and a little north: in its shadow for part of the
    // morning, so the series has something to get wrong.
    progetto.punti = vec![punto(1, (6.5, 11.5))];
    ombra::progetto::scrivi(&dir, &progetto).unwrap();
    let rapporto = corsa::esegui_progetto(&dir).unwrap();
    assert_eq!(errore_di(&rapporto.corse[0]), None);
    let campi = rapporto.corse[0].campi.as_ref().unwrap();
    let serie = &campi.serie[0];

    // The same sun and the same Motore, asked here hour by hour.
    let raster = ombra::derivazione::deriva(
        &progetto.griglia,
        &progetto.scenari[0],
        &progetto.periodi[0],
    )
    .unwrap();
    let sole = |ora_locale_h: f64| {
        ombra::sole::posizione(
            progetto.periodi[0].inizio,
            ora_locale_h,
            fuso,
            latitudine,
            12.56,
            213.0,
        )
        .unwrap()
    };
    let illuminata = |ora_locale_h: f64| {
        motore::ombre(
            &raster.modello_di_superficie,
            progetto.griglia.passo_m,
            sole(ora_locale_h),
            &raster.strati_di_chioma,
        )
    };

    let mut al_centro = ombra::derivazione::Raster::zeros(campi.ore_di_sole.dim());
    let mut all_inizio = al_centro.clone();
    for ora in 0..ORE {
        let centro = f64::from(ora) + 0.5;
        let attesa = illuminata(centro);
        let del_punto = f64::from(attesa[[serie.riga, serie.colonna]]);
        assert!(
            (serie.frazione_illuminata[ora as usize] - del_punto).abs() < 1e-4,
            "{nome}, Ora {ora}: la serie dice {} e il sole di {centro} dice {del_punto}",
            serie.frazione_illuminata[ora as usize]
        );
        al_centro += &attesa;
        all_inizio += &illuminata(f64::from(ora));
    }

    let scarto_massimo = |altra: &ombra::derivazione::Raster| {
        campi
            .ore_di_sole
            .iter()
            .zip(altra)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max)
    };
    assert!(
        scarto_massimo(&al_centro) < 1e-4,
        "{nome}: le ore di sole non sono la somma delle ombre al centro di ogni \
         Ora, scarto massimo {} h",
        scarto_massimo(&al_centro)
    );
    // What makes the assertion above a test of the convention: on this Scenario
    // the two conventions do not give the same map.
    assert!(
        scarto_massimo(&all_inizio) >= 1.0,
        "{nome}: il sole all'inizio dell'Ora darebbe la stessa mappa, questo \
         Scenario non distingue le due convenzioni"
    );
    (serie.frazione_illuminata.clone(), sole(23.5).altezza_gradi)
}

/// The sun of Ora `k` is the sun of `k + 0:30`, for everything a Corsa computes
/// in that Ora. Forty-eight Ore, so the walk goes past the twenty-fourth.
#[test]
fn il_sole_di_un_ora_e_quello_del_suo_centro() {
    let (serie, altezza_alle_23_30) = cammina_col_sole_al_centro("sole-al-centro", 43.07, 1.0);
    // At Bastia Ora 23 is night under any convention: the walk says nothing
    // about it here beyond the zero.
    assert!(altezza_alle_23_30 < 0.0);
    assert_eq!(serie[23], 0.0);
}

/// Ora 23 has its sun at 23:30 of the same day. Where that is night, 23:00,
/// 23:30 and midnight all leave the domain dark and no test can tell them
/// apart, so the same walk is taken where the sun does not set in July.
#[test]
fn l_ora_23_ha_il_sole_delle_23_e_30_anche_dove_a_quell_ora_e_giorno() {
    let (serie, altezza_alle_23_30) = cammina_col_sole_al_centro("sole-di-mezzanotte", 75.0, 1.0);
    assert!(
        altezza_alle_23_30 > 0.0,
        "a 75 gradi nord il sole delle 23:30 di luglio è sopra l'orizzonte"
    );
    assert!(serie[23] > 0.0, "e il Punto, all'Ora 23, lo vede");
}

/// The sun of a Corsa runs on the weather file's clock. 1.5 hours ahead of UTC
/// is not the whole hour the longitude would give (12.56 / 15 rounds to 1), and
/// half an hour of clock is what the walk already tells apart.
#[test]
fn il_sole_della_corsa_ha_il_fuso_del_file_meteo() {
    cammina_col_sole_al_centro("sole-col-fuso-del-file", 43.07, 1.5);
}

/// The nights the shadow check counts are counted with the sun of the centre.
/// Six Ore around dawn, where one Ora changes side with the convention: with
/// the clock half an hour ahead the start of the Ora counts one night more,
/// with the clock on the hour the end of the Ora counts one fewer.
#[test]
fn la_verifica_dell_ombra_conta_le_notti_col_sole_del_centro() {
    for (fuso, altra_convenzione_h) in [(1.5, 0.0), (1.0, 1.0)] {
        let dir = tempdir_di_prova(&format!("notti-all-alba-{fuso}"));
        let epw = scrivi_epw(&dir, fuso);
        let mut progetto = progetto_di_prova(6, vec![periodo("alba", 7, 15, 6)]);
        progetto.periodi[0].meteo = epw;
        ombra::progetto::scrivi(&dir, &progetto).unwrap();
        let rapporto = corsa::esegui_progetto(&dir).unwrap();
        let tabella = rileggi(&rapporto.corse[0].giornale);

        let notti = |dentro_l_ora_h: f64| {
            (0..6)
                .filter(|&ora| {
                    ombra::sole::posizione(
                        progetto.periodi[0].inizio,
                        f64::from(ora) + dentro_l_ora_h,
                        fuso,
                        43.07,
                        12.56,
                        213.0,
                    )
                    .unwrap()
                    .altezza_gradi
                        <= 0.0
                })
                .count() as i64
        };
        assert_ne!(
            notti(0.5),
            notti(altra_convenzione_h),
            "fuso {fuso}: questo Periodo non distingue le due convenzioni"
        );
        assert_eq!(
            tabella["verifica_ombra"]["ore_notturne"].as_integer(),
            Some(notti(0.5)),
            "fuso {fuso}"
        );
    }
}

#[test]
fn il_giornale_dichiara_l_istante_del_sole_e_il_minuto_del_file_meteo() {
    // Both spellings of an hourly file: the minute does not move the sun, and
    // the Giornale reports which one the file used.
    for (minuto, atteso) in [("0", 0), ("60", 60)] {
        let dir = tempdir_di_prova(&format!("istante-minuto-{minuto}"));
        let epw = scrivi_epw_di(&dir, 1.0, 7, &due_giorni(minuto));
        let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 2)]);
        progetto.periodi[0].meteo = epw;
        ombra::progetto::scrivi(&dir, &progetto).unwrap();
        let rapporto = corsa::esegui_progetto(&dir).unwrap();
        assert_eq!(errore_di(&rapporto.corse[0]), None, "minuto {minuto}");
        let tabella = rileggi(&rapporto.corse[0].giornale);

        assert_eq!(tabella["sole"]["istante"].as_str(), Some("centro dell'Ora"));
        let minuti: Vec<i64> = tabella["sole"]["minuti_del_file_meteo"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m.as_integer().unwrap())
            .collect();
        assert_eq!(minuti, vec![atteso]);
        // The note explains the key it sits next to, and only when there is a
        // file to explain.
        let nota = tabella["sole"]["nota"].as_str().unwrap();
        assert!(nota.contains("minuti_del_file_meteo"), "{nota}");
        assert!(nota.contains("k + 0:30"), "{nota}");
    }
}

#[test]
fn il_giornale_dichiara_la_rotazione_tolta_all_azimut() {
    // No check sees a wrong rotation, so the reader has to find the one applied.
    let sole = &giornale_di_bastia()["sole"];
    assert_eq!(numero(&sole["rotazione_applicata_gradi"]), 21.0);
    let nota = sole["nota"].as_str().unwrap();
    // From where the degrees are counted, which way, and what they turn. In one
    // piece, because the note says the first two of the azimuth of the SPA too.
    let atteso = "rotazione_applicata_gradi dice a quanti gradi dal nord vero, in senso orario, \
                  punta l'asse y della Griglia";
    assert!(nota.contains(atteso), "manca «{atteso}»: {nota}");
}

#[test]
fn un_file_meteo_non_orario_ferma_la_corsa_prima_del_calcolo() {
    // A file that will not read leaves the Corsa without a time zone and it
    // runs on a guess it declares. A file that reads and is not hourly is
    // another matter: the Corsa would be computed on hours that are not hours.
    let mut mezz_ora = due_giorni("0");
    mezz_ora[30].2 = "30";
    let mut ripetuta = due_giorni("60");
    ripetuta.insert(30, ripetuta[30]);
    // Record 30 is hour 7 of 16 July: without it every Ora after it would get
    // the record of the hour after its own.
    let mut bucata = due_giorni("0");
    bucata.remove(30);
    let mut ora_25 = due_giorni("0");
    ora_25[30].1 = 25;

    for (nome, record, atteso) in [
        ("meteo-a-mezz-ora", mezz_ora, "«30»"),
        ("meteo-ora-ripetuta", ripetuta, "due righe di dati"),
        ("meteo-con-un-buco", bucata, "ci va il 16/7, ora 7"),
        ("meteo-ora-25", ora_25, "l'ora è «25»"),
    ] {
        let dir = tempdir_di_prova(nome);
        let epw = scrivi_epw_di(&dir, 1.0, 7, &record);
        let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 2)]);
        progetto.periodi[0].meteo = epw;
        ombra::progetto::scrivi(&dir, &progetto).unwrap();
        let rapporto = corsa::esegui_progetto(&dir).unwrap();

        let esito = &rapporto.corse[0];
        let errore = errore_di(esito).unwrap_or_else(|| panic!("{nome}: la Corsa deve fallire"));
        assert!(errore.contains(atteso), "{nome}: {errore}");
        assert!(errore.contains("prova.epw"), "{nome}: {errore}");
        assert!(esito.campi.is_none(), "{nome}: niente è stato calcolato");

        let tabella = rileggi(&esito.giornale);
        assert_eq!(tabella["conclusione"]["esito"].as_str(), Some("fallita"));
        assert!(!tabella.contains_key("campo"), "{nome}");
        assert!(!tabella.contains_key("verifica_ombra"), "{nome}");
    }
}

#[test]
fn ogni_periodo_risponde_del_suo_file_meteo_e_non_di_quello_di_un_altro() {
    // Two Periodi on an hourly file and one on a file that is not. The one
    // that is not sorts first by name, so a Corsa handed "the first file"
    // instead of its own would fail twice where it has to succeed.
    let dir = tempdir_di_prova("due-file-meteo");
    let mut mezz_ora = due_giorni("0");
    mezz_ora[30].2 = "30";
    let guasto = dir.join("guasto.epw");
    fs::rename(scrivi_epw_di(&dir, 1.0, 7, &mezz_ora), &guasto).unwrap();
    let orario = scrivi_epw(&dir, 1.0);

    let mut progetto = progetto_di_prova(
        6,
        vec![
            periodo("primo", 7, 15, 2),
            periodo("secondo", 7, 16, 2),
            periodo("terzo", 7, 15, 2),
        ],
    );
    progetto.periodi[0].meteo = orario.clone();
    progetto.periodi[1].meteo = orario;
    progetto.periodi[2].meteo = guasto;
    ombra::progetto::scrivi(&dir, &progetto).unwrap();
    let rapporto = corsa::esegui_progetto(&dir).unwrap();

    assert_eq!(rapporto.corse.len(), 3);
    assert_eq!(errore_di(&rapporto.corse[0]), None);
    assert_eq!(errore_di(&rapporto.corse[1]), None);
    let errore =
        errore_di(&rapporto.corse[2]).expect("il terzo Periodo ha un file che non è orario");
    assert!(errore.contains("guasto.epw"), "{errore}");
    assert!(errore.contains("«30»"), "{errore}");

    // Each file is an Ingresso once, however many Periodi name it.
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let meteo = tabella["ingresso"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["ruolo"].as_str() == Some("meteo"))
        .count();
    assert_eq!(meteo, 2);
}

#[test]
fn il_fuso_orario_della_corsa_viene_dal_file_meteo() {
    // Twelve degrees and a half of longitude round to a zone of +1, so a file
    // that declares +3 is the only way to tell a read zone from a guessed one.
    // Three hours are forty-five degrees of angolo orario: the sun of a Corsa
    // that guessed would be somewhere else entirely.
    let dir = tempdir_di_prova("fuso-dal-meteo");
    let epw = scrivi_epw(&dir, 3.0);
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 2)]);
    progetto.periodi[0].meteo = epw;
    ombra::progetto::scrivi(&dir, &progetto).unwrap();
    let rapporto = corsa::esegui_progetto(&dir).unwrap();
    let tabella = rileggi(&rapporto.corse[0].giornale);

    assert_eq!(tabella["sole"]["fuso_ore"].as_float(), Some(3.0));
    assert_eq!(tabella["sole"]["fuso_da"].as_str(), Some("file meteo"));
}

/// The observer of the sun stands at the station's height, which the weather
/// file declares (213 m here), and at 0 without one. The Giornale is the only
/// place it shows: 1830 m against 0 moves the zenith by 2.5e-7 degrees in the
/// record, far below anything a shadow can see, so no test of the shadows
/// covers the
/// passage from `Luogo` to `sole::posizione` inside `marcia`.
#[test]
fn la_quota_del_sole_viene_dal_file_meteo() {
    let dir = tempdir_di_prova("quota-dal-meteo");
    let epw = scrivi_epw(&dir, 1.0);
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 2)]);
    progetto.periodi[0].meteo = epw;
    ombra::progetto::scrivi(&dir, &progetto).unwrap();
    let rapporto = corsa::esegui_progetto(&dir).unwrap();
    assert_eq!(
        rileggi(&rapporto.corse[0].giornale)["sole"]["quota_m"].as_float(),
        Some(213.0)
    );
}

#[test]
fn un_fuso_a_mezz_ora_arriva_intero_fino_al_giornale() {
    // Kathmandu is at +5.75 and Adelaide at +9.5. The guess from the longitude
    // could only ever produce whole hours, so the half-hour zones were not
    // approximated: they were unrepresentable.
    let dir = tempdir_di_prova("fuso-a-mezz-ora");
    let epw = scrivi_epw(&dir, 5.75);
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 2)]);
    progetto.periodi[0].meteo = epw;
    ombra::progetto::scrivi(&dir, &progetto).unwrap();
    let rapporto = corsa::esegui_progetto(&dir).unwrap();
    assert_eq!(
        rileggi(&rapporto.corse[0].giornale)["sole"]["fuso_ore"].as_float(),
        Some(5.75)
    );
}

/// A file of 15 July, 24 hours, with `cambia` applied to the record of hour 2.
fn epw_con_il_secondo_record_cambiato(cambia: &[(usize, &str)]) -> ombra::meteo::Epw {
    let righe: Vec<String> = (1..=24)
        .map(|ora| riga_epw(7, 15, ora, "0", if ora == 2 { cambia } else { &[] }))
        .collect();
    epw_da_righe(1.0, &righe)
}

#[test]
fn un_valore_non_finito_vale_mancante() {
    // The reader takes "NaN" and "inf" for numbers. The ranges alone would call a
    // NaN out of range, and let an infinite temperature through.
    for (colonna, valore, campo) in [
        (7, "NaN", "temperatura"),
        (7, "inf", "temperatura"),
        (9, "NaN", "umidità"),
        (14, "inf", "globale"),
        (15, "NaN", "diretta"),
        (16, "-inf", "diffusa"),
    ] {
        let epw = epw_con_il_secondo_record_cambiato(&[(colonna, valore)]);
        let errore = corsa::record_delle_ore(&epw, &periodo("estate", 7, 15, 3)).unwrap_err();
        assert!(
            matches!(&errore, CorsaError::MeteoMancante { campo: c, .. }
                if (ITALIANO.grandezza)(*c) == campo),
            "{campo} = {valore}: {errore:?}"
        );
    }
}

#[test]
fn un_valore_fuori_dall_intervallo_di_monte_ferma_la_corsa() {
    // Upstream's `Weather.__post_init__` (solweig@41840b7
    // pysrc/solweig/models/weather.py:107-121): humidity in [0, 100], the three
    // radiations not below zero. The edges are inside; the air temperature has
    // no range.
    for (colonna, valore, campo) in [
        (9, "101", "umidità"),
        (9, "-1", "umidità"),
        (14, "-1", "globale"),
        (15, "-1", "diretta"),
        (16, "-1", "diffusa"),
    ] {
        let epw = epw_con_il_secondo_record_cambiato(&[(colonna, valore)]);
        let errore = corsa::record_delle_ore(&epw, &periodo("estate", 7, 15, 3)).unwrap_err();
        match &errore {
            CorsaError::ValoreFuoriIntervallo {
                ora,
                campo: c,
                valore: v,
                ..
            } => {
                assert_eq!(ora, "2021-07-15T01:00+01:00/PT1H", "{campo}");
                assert_eq!((ITALIANO.grandezza)(*c), campo);
                assert_eq!(*v, valore.parse::<f64>().unwrap());
            }
            altro => panic!("{campo} = {valore}: {altro:?}"),
        }
        let testo = errore.to_string();
        assert!(
            testo.contains("che il Weather di monte accetta: "),
            "{testo}"
        );
        assert!(
            !testo.contains("in Pa"),
            "solo la pressione parla di unità: {testo}"
        );
    }
    for (colonna, valore) in [
        (9, "0"),
        (9, "100"),
        (14, "0"),
        (15, "0"),
        (16, "0"),
        (7, "-60"),
    ] {
        let epw = epw_con_il_secondo_record_cambiato(&[(colonna, valore)]);
        assert!(
            corsa::record_delle_ore(&epw, &periodo("estate", 7, 15, 3)).is_ok(),
            "colonna {colonna} = {valore}"
        );
    }
}

#[test]
fn il_vento_mancante_non_ferma_la_corsa() {
    // The wind is the one value an Ora can lack: its UTCI will be NaN and the
    // rest of the Ora stands. 999 is what the file writes for "not measured".
    let epw = epw_con_il_secondo_record_cambiato(&[(22, "999")]);
    let record = corsa::record_delle_ore(&epw, &periodo("estate", 7, 15, 3)).unwrap();
    assert_eq!(record[0].vento_ms, Some(4.0));
    assert_eq!(record[1].vento_ms, None);
    assert_eq!(record[2].vento_ms, Some(4.0));
}

/// A non-leap year of 8760 records, every value present.
fn righe_di_un_anno_intero() -> Vec<String> {
    const GIORNI: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    (1..=12)
        .flat_map(|mese| {
            (1..=GIORNI[mese as usize - 1]).flat_map(move |giorno| {
                (1..=24).map(move |ora| riga_epw(mese, giorno, ora, "0", &[]))
            })
        })
        .collect()
}

#[test]
fn il_giornale_dice_se_il_periodo_si_avvolge_sul_file_meteo() {
    // A whole year lets a Periodo from 31 December go on from 1 January, and
    // the Giornale says it did. A file of two days does not: the Corsa is
    // refused and its Giornale does not claim a wrap that never happened.
    let casi = [
        (
            "anno-intero",
            righe_di_un_anno_intero(),
            12,
            31,
            26,
            true,
            None,
        ),
        (
            "due-giorni",
            due_giorni("0")
                .iter()
                .map(|(g, o, m)| riga_epw(7, *g, *o, m, &[]))
                .collect(),
            7,
            15,
            49,
            false,
            Some("anno intero"),
        ),
    ];
    for (nome, righe, mese, giorno, ore, avvolto, errore_atteso) in casi {
        let dir = tempdir_di_prova(&format!("avvolto-{nome}"));
        let percorso = dir.join("prova.epw");
        fs::write(&percorso, testo_epw(1.0, &righe)).unwrap();
        let mut progetto = progetto_di_prova(6, vec![periodo("p", mese, giorno, ore)]);
        progetto.periodi[0].meteo = percorso;
        ombra::progetto::scrivi(&dir, &progetto).unwrap();
        let rapporto = corsa::esegui_progetto(&dir).unwrap();

        let esito = &rapporto.corse[0];
        match errore_atteso {
            None => assert_eq!(errore_di(esito), None, "{nome}"),
            Some(testo) => {
                let errore = errore_di(esito).expect(nome);
                assert!(errore.contains(testo), "{nome}: {errore}");
            }
        }
        assert_eq!(
            rileggi(&esito.giornale)["periodo"]["avvolto_sul_file_meteo"].as_bool(),
            Some(avvolto),
            "{nome}"
        );
    }
}

#[test]
fn senza_file_meteo_la_corsa_si_ferma() {
    // Without the file there is no time zone and no weather: a Corsa that went
    // on would compute on a zone guessed from the longitude and on air that
    // does not exist.
    let dir = tempdir_di_prova("senza-meteo");
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 2)]);
    progetto.periodi[0].meteo = dir.join("questo-file-non-esiste.epw");
    ombra::progetto::scrivi(&dir, &progetto).unwrap();
    let rapporto = corsa::esegui_progetto(&dir).unwrap();

    let esito = &rapporto.corse[0];
    let file = dir.join("questo-file-non-esiste.epw");
    let motivo = ombra::meteo::Epw::leggi(&file).unwrap_err().to_string();
    assert!(
        matches!(&esito.errore, Some(CorsaError::SenzaMeteo { file: f, assente: true, .. })
            if *f == file),
        "variante: {:?}",
        esito.errore
    );
    let errore = errore_di(esito).expect("la Corsa deve fermarsi");
    assert!(errore.contains("non c'è:"), "{errore}");
    assert!(errore.contains("controlla il percorso"), "{errore}");
    assert!(errore.contains(&motivo), "{errore}");
    assert!(esito.campi.is_none(), "niente è stato calcolato");

    let tabella = rileggi(&esito.giornale);
    assert_eq!(tabella["conclusione"]["esito"].as_str(), Some("fallita"));
    assert_eq!(
        tabella["conclusione"]["errore"].as_str(),
        Some(errore.as_str())
    );
    // Before any step: no sun was written, and nothing the steps write.
    for sezione in ["sole", "cielo", "campo", "serie", "verifica_ombra"] {
        assert!(!tabella.contains_key(sezione), "{sezione}");
    }
}

#[test]
fn un_file_meteo_che_non_si_legge_dice_perche() {
    // The file is there: the message must not send the user to the path, and
    // must carry the reader's own reason.
    let dir = tempdir_di_prova("meteo-illeggibile");
    let file = dir.join("illeggibile.epw");
    fs::write(&file, "questo non è un EPW\n").unwrap();
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 2)]);
    progetto.periodi[0].meteo = file.clone();
    ombra::progetto::scrivi(&dir, &progetto).unwrap();
    let rapporto = corsa::esegui_progetto(&dir).unwrap();

    let errore = errore_di(&rapporto.corse[0]).expect("la Corsa deve fermarsi");
    let motivo = ombra::meteo::Epw::leggi(&file).unwrap_err().to_string();
    assert!(motivo.contains("LOCATION"), "{motivo}");
    assert!(errore.contains("c'è ma non si legge"), "{errore}");
    assert!(errore.contains(&motivo), "{errore}");
    assert!(!errore.contains("controlla il percorso"), "{errore}");
}

/// An hourly EPW of 15 July whose record of hour `h` carries `temperature[h-1]`
/// as its air temperature.
fn epw_con_le_temperature(temperature: &[&str]) -> ombra::meteo::Epw {
    let righe: Vec<String> = temperature
        .iter()
        .enumerate()
        .map(|(indice, t)| riga_epw(7, 15, indice as u32 + 1, "0", &[(7, t)]))
        .collect();
    epw_da_righe(1.0, &righe)
}

/// What the Giornale rounds a series to, 1e-4, carried through the UTCI.
/// Measured gap between the series and the polynomial on the rounded Tmrt:
/// at most 6.8e-5 over the 147 values of `la_utci_e_il_polinomio_sulla_tmrt`
/// and `l_ora_k_prende_il_record_k`.
const TOLLERANZA_DELLA_SERIE: f64 = 1e-3;

#[test]
fn l_ora_k_prende_il_record_k() {
    // Records at hours 1 to 4, 10 to 13 degrees. Ora 0 of the Periodo is the
    // first hour of the day and takes the record of hour 1: one record late
    // and the three would be 11, 12, 13.
    let epw = epw_con_le_temperature(&["10.0", "11.0", "12.0", "13.0"]);
    let periodo = periodo("estate", 7, 15, 3);
    let record = corsa::record_delle_ore(&epw, &periodo).unwrap();
    let temperature: Vec<Option<f64>> = record.iter().map(|v| v.temperatura_c).collect();
    assert_eq!(temperature, vec![Some(10.0), Some(11.0), Some(12.0)]);

    // The UTCI of Ora k is computed on the air of record k: one degree apart
    // per record, so a series one record late misses by about half a degree.
    let mut progetto = progetto_di_prova(6, vec![periodo]);
    progetto.punti = vec![punto(1, (1.5, 4.5))];
    let esito = esegui_su(&progetto, &epw, "ora-k-record-k");
    let serie = &esito.campi.as_ref().unwrap().serie[0];
    for (k, t) in [10.0, 11.0, 12.0].into_iter().enumerate() {
        let attesa = ombra::comfort::utci(t, 55.0, serie.temperatura_media_radiante[k], 4.0);
        assert!(
            (serie.utci[k] - attesa).abs() < TOLLERANZA_DELLA_SERIE,
            "Ora {k}: la serie dice {} e il record {k} dà {attesa}",
            serie.utci[k]
        );
    }
}

/// One Corsa of the first Scenario and the first Periodo of `progetto`, on
/// `epw`, through `esegui`: the weather goes in as it is, without a file.
fn esegui_su(progetto: &Progetto, epw: &ombra::meteo::Epw, nome: &str) -> corsa::Esito {
    let raster = ombra::derivazione::deriva(
        &progetto.griglia,
        &progetto.scenari[0],
        &progetto.periodi[0],
    )
    .unwrap();
    let esito = corsa::esegui(
        &tempdir_di_prova(nome),
        progetto,
        &progetto.scenari[0],
        &progetto.periodi[0],
        &raster,
        Ok(epw),
        &[],
        nome,
    )
    .unwrap();
    assert_eq!(errore_di(&esito), None, "{nome}");
    esito
}

/// The reference case on the synthetic summer weather, first Scenario, with
/// the Periodo cut to `ore` and the record of Ora `senza_vento`, if any, without
/// wind.
fn esegui_bastia(nome: &str, ore: u32, senza_vento: Option<usize>) -> corsa::Esito {
    let mut progetto = comune::caso_con_meteo_sintetico();
    progetto.periodi.truncate(1);
    assert_eq!(progetto.periodi[0].nome, "estate");
    progetto.periodi[0].ore = ore;
    let percorso = progetto.periodi[0].meteo.clone();
    let mut testo = fs::read_to_string(&percorso).unwrap();
    if let Some(ora) = senza_vento {
        // Eight header lines, then one record per hour; the wind is column 22.
        let mut righe: Vec<String> = testo.lines().map(str::to_owned).collect();
        let mut campi: Vec<&str> = righe[8 + ora].split(',').collect();
        campi[21] = "999";
        righe[8 + ora] = campi.join(",");
        testo = righe.join("\n") + "\n";
    }
    let epw = ombra::meteo::Epw::da_testo(&percorso, &testo).unwrap();
    esegui_su(&progetto, &epw, nome)
}

/// The whole summer Periodo of the reference case, run once for the tests
/// that only read it.
fn bastia_estate() -> &'static corsa::Esito {
    static ESITO: std::sync::OnceLock<corsa::Esito> = std::sync::OnceLock::new();
    ESITO.get_or_init(|| esegui_bastia("bastia-estate", 48, None))
}

#[test]
fn ogni_ora_ha_tmrt_e_utci() {
    let esito = bastia_estate();
    let campi = esito.campi.as_ref().unwrap();
    let forma = campi.ore_di_sole.dim();
    assert_eq!(forma, (50, 50));
    for (nome, rasters) in [
        ("Tmrt", &campi.temperatura_media_radiante),
        ("UTCI", &campi.utci),
    ] {
        assert_eq!(rasters.len(), 48, "{nome}: un raster per Ora");
        for (ora, raster) in rasters.iter().enumerate() {
            assert_eq!(raster.dim(), forma, "{nome}, Ora {ora}");
            assert!(
                raster.iter().all(|v| v.is_finite()),
                "{nome}, Ora {ora}: una cella senza valore"
            );
        }
    }
}

#[test]
fn la_utci_e_il_polinomio_sulla_tmrt() {
    let progetto = comune::caso_con_meteo_sintetico();
    let periodo = &progetto.periodi[0];
    let epw = ombra::meteo::Epw::leggi(&periodo.meteo).unwrap();
    let record = corsa::record_delle_ore(&epw, periodo).unwrap();
    let serie = &bastia_estate().campi.as_ref().unwrap().serie;
    assert!(!serie.is_empty(), "il caso di riferimento ha i suoi Punti");
    for una in serie {
        for (k, r) in record.iter().enumerate() {
            let attesa = ombra::comfort::utci(
                r.temperatura_c.unwrap(),
                r.umidita_relativa.unwrap(),
                una.temperatura_media_radiante[k],
                r.vento_ms.unwrap(),
            );
            assert!(
                (una.utci[k] - attesa).abs() < TOLLERANZA_DELLA_SERIE,
                "Punto {}, Ora {k}: la serie dice {} e il polinomio {attesa}",
                una.punto,
                una.utci[k]
            );
        }
    }
}

#[test]
fn il_vento_mancante_lascia_senza_utci_solo_quell_ora() {
    let esito = esegui_bastia("bastia-senza-vento", 4, Some(2));
    let campi = esito.campi.as_ref().unwrap();
    for (ora, (tmrt, utci)) in campi
        .temperatura_media_radiante
        .iter()
        .zip(&campi.utci)
        .enumerate()
    {
        assert!(tmrt.iter().all(|v| v.is_finite()), "Tmrt, Ora {ora}");
        if ora == 2 {
            assert!(utci.iter().all(|v| v.is_nan()), "UTCI dell'Ora senza vento");
        } else {
            assert!(utci.iter().all(|v| v.is_finite()), "UTCI, Ora {ora}");
        }
    }
    for una in &campi.serie {
        assert!(una.temperatura_media_radiante[2].is_finite());
        assert!(una.utci[2].is_nan(), "Punto {}", una.punto);
        assert!(una.utci_estrapolata.iter().all(|(ora, _)| *ora != 2));
    }
    // The Giornale writes the missing value as NaN and still reads back.
    let tabella = rileggi(&esito.giornale);
    let utci = tabella["serie"][0]["utci"].as_array().unwrap();
    assert!(utci[2].as_float().unwrap().is_nan());
}

#[test]
fn le_serie_hanno_i_quattro_flussi() {
    for una in &bastia_estate().campi.as_ref().unwrap().serie {
        for (nome, valori) in [
            ("k_giu", &una.k_giu),
            ("k_su", &una.k_su),
            ("l_giu", &una.l_giu),
            ("l_su", &una.l_su),
        ] {
            assert_eq!(valori.len(), 48, "Punto {}, {nome}", una.punto);
            assert!(
                valori.iter().all(|v| v.is_finite()),
                "Punto {}, {nome}: {valori:?}",
                una.punto
            );
        }
    }
}

/// Protects the clearness index carried into the first night of a Corsa
/// (#21, `docs/ricerca/04-stato-termico.md:151`), not the Stato termico: a
/// night of hours forgets that anyway. A Corsa that starts on the 16th looks
/// back to the evening of the 15th for its night index, so its hours are the
/// second half of the Corsa that starts on the 15th, cell by cell.
#[test]
fn una_corsa_dal_secondo_giorno_ritrova_la_sera_prima() {
    let mut progetto = comune::caso_con_meteo_sintetico();
    progetto.periodi.truncate(1);
    progetto.periodi[0].inizio.giorno = 16;
    progetto.periodi[0].ore = 24;
    let epw = ombra::meteo::Epw::leggi(&progetto.periodi[0].meteo).unwrap();
    let seconda = esegui_su(&progetto, &epw, "bastia-dal-16");
    let tutta = &bastia_estate()
        .campi
        .as_ref()
        .unwrap()
        .temperatura_media_radiante;
    let meta = &seconda.campi.as_ref().unwrap().temperatura_media_radiante;
    assert_eq!(meta.len(), 24);
    for (k, raster) in meta.iter().enumerate() {
        assert!(
            *raster == tutta[k + 24],
            "Ora {k} del 16: la Corsa dal 15 e quella dal 16 non coincidono"
        );
    }
}

/// An hourly EPW of 15 July, every record as `riga_epw` writes it except the
/// records of hours 9 to 13, which carry `mattina`.
fn epw_con_la_mattina(mattina: &[(usize, &str)]) -> ombra::meteo::Epw {
    let righe: Vec<String> = (1..=24)
        .map(|ora| {
            let cambia = if (9..=13).contains(&ora) {
                mattina
            } else {
                &[]
            };
            riga_epw(7, 15, ora, "0", cambia)
        })
        .collect();
    epw_da_righe(1.0, &righe)
}

/// The ground warmed by a clear morning is still warmer at the next Ora: the
/// Stato termico goes from each Ora to the next, and a day keeps it. Two
/// Corse whose records differ only in the radiation of hours 9 to 13, the
/// same air and wind, compared at Ora 13, whose record is the same in both.
#[test]
fn lo_stato_termico_porta_la_mattina_nel_pomeriggio() {
    const CONFRONTO: usize = 13;
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 14)]);
    // South of the tower, in the sun at midday.
    progetto.punti = vec![punto(1, (0.5, 0.5))];
    let serena = epw_con_la_mattina(&[(14, "750"), (15, "800"), (16, "100")]);
    let coperta = epw_con_la_mattina(&[(14, "150"), (15, "0"), (16, "150")]);
    let [serena, coperta] =
        [(&serena, "mattina-serena"), (&coperta, "mattina-coperta")].map(|(epw, nome)| {
            esegui_su(&progetto, epw, nome)
                .campi
                .unwrap()
                .serie
                .remove(0)
        });
    assert_eq!(
        serena.frazione_illuminata[CONFRONTO], 1.0,
        "il Punto e' al sole"
    );
    let scarto = serena.temperatura_media_radiante[CONFRONTO]
        - coperta.temperatura_media_radiante[CONFRONTO];
    assert!(
        scarto > 0.1,
        "Ora {CONFRONTO}: dopo una mattina serena la Tmrt al sole e' {} K, dopo una coperta {} K",
        serena.temperatura_media_radiante[CONFRONTO],
        coperta.temperatura_media_radiante[CONFRONTO]
    );
}

/// The other half of the same rule: at night the memory is off. Every Ora
/// with the sun at or below the horizon sets `firstdaytime` back to 1
/// (`stato_termico::dopo_il_passo`), so the next step starts from itself. Two
/// Corse whose records differ only in the air of Ora 1, a night hour,
/// compared at Ora 2, whose record is the same in both.
#[test]
fn di_notte_un_ora_non_ricorda_la_precedente() {
    let progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 3)]);
    let [calda, fresca] = [["24.0", "24.0", "24.0"], ["24.0", "14.0", "24.0"]]
        .map(|temperature| epw_con_le_temperature(&temperature))
        .map(|epw| esegui_su(&progetto, &epw, "notte").campi.unwrap());
    assert!(
        calda.temperatura_media_radiante[1] != fresca.temperatura_media_radiante[1],
        "l'aria dell'Ora 1 non arriva alla Tmrt: il confronto non vede nulla"
    );
    assert!(
        calda.temperatura_media_radiante[2] == fresca.temperatura_media_radiante[2],
        "Ora 2: la notte ha ricordato l'Ora prima"
    );
}

/// At midday of the clear day, a Punto in the sun takes more shortwave from
/// above than from below, since every class of ground reflects at most a
/// quarter of what reaches it (`suolo.rs`, albedo 0.05 to 0.25); and more
/// longwave from below than from above, since sunlit ground is warmer than
/// the air and a clear sky radiates less than the air at its temperature.
/// A series that swapped down for up would break both.
#[test]
fn a_mezzogiorno_al_sole_i_flussi_vanno_nel_verso_giusto() {
    const MEZZOGIORNO: usize = 24 + 12;
    let serie = &bastia_estate().campi.as_ref().unwrap().serie;
    let al_sole: Vec<_> = serie
        .iter()
        .filter(|una| una.frazione_illuminata[MEZZOGIORNO] == 1.0)
        .collect();
    assert!(
        !al_sole.is_empty(),
        "nessun Punto al sole a mezzogiorno del 16"
    );
    for una in al_sole {
        assert!(
            una.k_giu[MEZZOGIORNO] > una.k_su[MEZZOGIORNO],
            "Punto {}: K giu {} contro K su {}",
            una.punto,
            una.k_giu[MEZZOGIORNO],
            una.k_su[MEZZOGIORNO]
        );
        assert!(
            una.l_su[MEZZOGIORNO] > una.l_giu[MEZZOGIORNO],
            "Punto {}: L su {} contro L giu {}",
            una.punto,
            una.l_su[MEZZOGIORNO],
            una.l_giu[MEZZOGIORNO]
        );
    }
}

#[test]
fn la_utci_fuori_dal_polinomio_finisce_nell_elenco() {
    // Ora 1: wind below half a metre per second. Ora 2: air above 50 degrees.
    // Every other record is inside the fit.
    let righe: Vec<String> = (1..=4)
        .map(|ora| match ora {
            2 => riga_epw(7, 15, ora, "0", &[(22, "0.3")]),
            3 => riga_epw(7, 15, ora, "0", &[(7, "55.0")]),
            _ => riga_epw(7, 15, ora, "0", &[]),
        })
        .collect();
    let epw = epw_da_righe(1.0, &righe);
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 4)]);
    progetto.punti = vec![punto(1, (0.5, 0.5))];
    let esito = esegui_su(&progetto, &epw, "utci-estrapolata");
    let serie = &esito.campi.as_ref().unwrap().serie[0];
    assert_eq!(
        serie.utci_estrapolata,
        vec![
            (1, ombra::comfort::LimiteSuperato::Vento),
            (2, ombra::comfort::LimiteSuperato::TemperaturaDellAria),
        ]
    );
}

#[test]
fn un_file_che_comincia_a_meta_giornata_ferma_la_corsa() {
    // 15 July from hour 13: Ora 0 would take the record of the afternoon.
    let righe: Vec<String> = (13..=24)
        .map(|ora| riga_epw(7, 15, ora, "0", &[]))
        .chain((1..=24).map(|ora| riga_epw(7, 16, ora, "0", &[])))
        .collect();
    let epw = epw_da_righe(1.0, &righe);
    let errore = corsa::record_delle_ore(&epw, &periodo("estate", 7, 15, 3)).unwrap_err();
    let CorsaError::MeteoNonAbbinato(NonAbbinato::Giorno(_)) = &errore else {
        panic!("variante: {errore:?}");
    };
    let testo = errore.to_string();
    assert!(testo.contains("chiede il 15/7, ora 1"), "{testo}");
    assert!(testo.contains("porta il 15/7, ora 13"), "{testo}");
}

#[test]
fn un_periodo_piu_lungo_di_un_file_che_non_e_un_anno_ferma_la_corsa() {
    // Two days and a Periodo of 49 Ore: Ora 48 would take hour 1 of the first
    // day again, a day of another year the file does not have.
    let righe: Vec<String> = due_giorni("0")
        .iter()
        .map(|(g, o, m)| riga_epw(7, *g, *o, m, &[]))
        .collect();
    let epw = epw_da_righe(1.0, &righe);
    assert_eq!(
        corsa::record_delle_ore(&epw, &periodo("a", 7, 15, 48))
            .unwrap()
            .len(),
        48
    );
    let errore = corsa::record_delle_ore(&epw, &periodo("b", 7, 15, 49)).unwrap_err();
    let CorsaError::MeteoNonAbbinato(NonAbbinato::FileCorto { .. }) = &errore else {
        panic!("variante: {errore:?}");
    };
    let testo = errore.to_string();
    assert!(testo.contains("anno intero"), "{testo}");
}

#[test]
fn un_fuso_che_non_si_scrive_ferma_la_corsa() {
    // The reader takes "inf" and "99" as numbers; an Ora cannot be written
    // against either.
    for fuso in ["inf", "99"] {
        let righe: Vec<String> = (1..=24).map(|o| riga_epw(7, 15, o, "0", &[])).collect();
        let testo =
            testo_epw(1.0, &righe).replacen("12.56,1,213.0", &format!("12.56,{fuso},213.0"), 1);
        let epw = ombra::meteo::Epw::da_testo(std::path::Path::new("prova.epw"), &testo).unwrap();
        let errore = corsa::record_delle_ore(&epw, &periodo("estate", 7, 15, 3)).unwrap_err();
        let CorsaError::MeteoNonAbbinato(NonAbbinato::Fuso(_)) = &errore else {
            panic!("fuso {fuso}, variante: {errore:?}");
        };
        let testo = errore.to_string();
        assert!(testo.contains("fuso"), "fuso {fuso}: {testo}");
    }
}

#[test]
fn la_data_del_periodo_si_controlla_prima_dei_valori() {
    // The days are in the file and no hour has a temperature: an error about
    // the value would send the reader to the wrong file.
    let senza_temperatura = |anno, mese, giorno| {
        let righe: Vec<String> = (1..=24)
            .map(|ora| riga_epw(mese, giorno, ora, "0", &[(7, "99.9")]))
            .collect();
        let mut p = periodo("estate", mese, giorno, 3);
        p.inizio.anno = anno;
        corsa::record_delle_ore(&epw_da_righe(1.0, &righe), &p)
            .unwrap_err()
            .to_string()
    };
    for (anno, mese, giorno, causa) in [
        (2021, 2, 29, "non è una data"),
        (1582, 12, 31, "solo dal 1583"),
        // A day of the Julian calendar, which the Gregorian one does not have.
        (1500, 2, 29, "solo dal 1583"),
        (1583, 2, 29, "non è una data"),
        (1583, 1, 1, "manca il valore"),
    ] {
        let errore = senza_temperatura(anno, mese, giorno);
        assert!(errore.contains(causa), "{giorno}/{mese}/{anno}: {errore}");
    }
    // Nor does a time zone no Ora can be written against come first, or a day the
    // file lacks: a typical year has no 29 February.
    let righe: Vec<String> = (1..=24).map(|o| riga_epw(7, 15, o, "0", &[])).collect();
    let errore = corsa::record_delle_ore(&epw_da_righe(99.0, &righe), &periodo("a", 2, 29, 3))
        .unwrap_err()
        .to_string();
    assert!(errore.contains("non è una data"), "{errore}");
}

#[test]
fn un_valore_mancante_ferma_la_corsa_e_dice_quale() {
    // The value is missing at Ora 1, the second: the message names that Ora in
    // ISO 8601, on the file's clock, and the field.
    for (colonna, sentinella, campo) in [
        (7, "99.9", "temperatura"),
        (9, "999", "umidità"),
        (10, "999999", "pressione"),
        (14, "9999", "globale"),
        (15, "9999", "diretta"),
        (16, "9999", "diffusa"),
    ] {
        let righe: Vec<String> = (1..=24)
            .map(|ora| {
                let cambia: &[(usize, &str)] = if ora == 2 {
                    &[(colonna, sentinella)]
                } else {
                    &[]
                };
                riga_epw(7, 15, ora, "0", cambia)
            })
            .collect();
        let epw = epw_da_righe(1.0, &righe);
        let errore = corsa::record_delle_ore(&epw, &periodo("estate", 7, 15, 3)).unwrap_err();
        match &errore {
            CorsaError::MeteoMancante {
                ora,
                campo: trovato,
            } => {
                assert_eq!(ora, "2021-07-15T01:00+01:00/PT1H", "{campo}");
                assert_eq!((ITALIANO.grandezza)(*trovato), campo);
            }
            altro => panic!("{campo}, variante: {altro:?}"),
        }
        assert!(errore.to_string().contains(campo), "{errore}");
    }
}

#[test]
fn un_valore_mancante_prima_dell_ultima_ora_ferma_la_corsa_prima_di_ogni_passo() {
    // End to end: the Giornale says why, and has none of what a step writes.
    let dir = tempdir_di_prova("meteo-con-un-buco-di-temperatura");
    let righe: Vec<String> = (1..=24)
        .map(|ora| {
            let cambia: &[(usize, &str)] = if ora == 2 { &[(7, "99.9")] } else { &[] };
            riga_epw(7, 15, ora, "0", cambia)
        })
        .collect();
    let percorso = dir.join("prova.epw");
    fs::write(&percorso, testo_epw(1.0, &righe)).unwrap();
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 3)]);
    progetto.periodi[0].meteo = percorso;
    ombra::progetto::scrivi(&dir, &progetto).unwrap();
    let rapporto = corsa::esegui_progetto(&dir).unwrap();

    let esito = &rapporto.corse[0];
    let errore = errore_di(esito).expect("la Corsa deve fermarsi");
    assert!(errore.contains("2021-07-15T01:00+01:00/PT1H"), "{errore}");
    assert!(errore.contains("temperatura"), "{errore}");
    assert!(esito.campi.is_none());
    let tabella = rileggi(&esito.giornale);
    assert_eq!(tabella["conclusione"]["esito"].as_str(), Some("fallita"));
    for sezione in ["sole", "cielo", "campo", "serie", "verifica_ombra"] {
        assert!(!tabella.contains_key(sezione), "{sezione}");
    }
}

#[test]
fn una_pressione_fuori_dall_intervallo_ferma_la_corsa_e_dice_ora_e_valore() {
    // 300 to 1100 hPa is the range upstream accepts. A file that writes a
    // pressure in kPa, or in hPa where Pa belong, lands outside it.
    for (pascal, hpa) in [("29900", "299"), ("110100", "1101"), ("1013", "10.13")] {
        let righe: Vec<String> = (1..=24)
            .map(|ora| {
                let cambia: &[(usize, &str)] = if ora == 3 { &[(10, pascal)] } else { &[] };
                riga_epw(7, 15, ora, "0", cambia)
            })
            .collect();
        let epw = epw_da_righe(1.0, &righe);
        let errore = corsa::record_delle_ore(&epw, &periodo("estate", 7, 15, 3)).unwrap_err();
        match &errore {
            CorsaError::ValoreFuoriIntervallo {
                ora, campo, valore, ..
            } => {
                assert_eq!(ora, "2021-07-15T02:00+01:00/PT1H");
                assert_eq!(*campo, Grandezza::Pressione);
                assert!((valore - pascal.parse::<f64>().unwrap() / 100.0).abs() < 1e-9);
            }
            altro => panic!("{pascal} Pa, variante: {altro:?}"),
        }
        let testo = errore.to_string();
        assert!(testo.contains("2021-07-15T02:00+01:00/PT1H"), "{testo}");
        assert!(testo.contains(hpa), "{testo}");
        assert!(
            testo.contains("in Pa") && testo.contains("di monte"),
            "{testo}"
        );
    }
    // The edges are inside.
    for pascal in ["30000", "110000"] {
        let righe: Vec<String> = (1..=24)
            .map(|ora| riga_epw(7, 15, ora, "0", &[(10, pascal)]))
            .collect();
        let epw = epw_da_righe(1.0, &righe);
        assert!(corsa::record_delle_ore(&epw, &periodo("estate", 7, 15, 3)).is_ok());
    }
}

fn punto(id: u32, posizione_m: (f64, f64)) -> PuntoDiOsservazione {
    PuntoDiOsservazione {
        id,
        posizione_m,
        etichetta: format!("punto {id}"),
    }
}

#[test]
fn ogni_punto_di_osservazione_porta_la_sua_serie_ora_per_ora() {
    // The map answers "where" and the series answers "when". A courtyard that
    // gains two hours of sun in the morning and loses two in the afternoon has
    // the same daily mean as one where nothing changed, and only the series
    // tells them apart.
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 24)]);
    progetto.punti = vec![punto(1, (0.5, 0.5)), punto(2, (5.5, 5.5))];
    let (_, rapporto) = scrivi_ed_esegui("serie-dei-punti", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);

    assert_eq!(tabella["punti"]["dichiarati"].as_integer(), Some(2));
    assert_eq!(tabella["punti"]["dentro_la_griglia"].as_integer(), Some(2));

    let serie = tabella["serie"].as_array().unwrap();
    assert_eq!(serie.len(), 2);
    for (indice, una) in serie.iter().enumerate() {
        assert_eq!(una["punto"].as_integer(), Some(indice as i64 + 1));
        let valori = una["frazione_illuminata"].as_array().unwrap();
        assert_eq!(valori.len(), 24, "una serie per ogni ora del Periodo");
        assert!(
            valori
                .iter()
                .all(|v| (0.0..=1.0).contains(&v.as_float().unwrap())),
            "una frazione illuminata fuori da 0..1"
        );
    }

    // A day has a night in it: some hour of the twenty-four is dark, in every
    // cell. A series of all ones would mean the sun never set on that Punto.
    let primo = serie[0]["frazione_illuminata"].as_array().unwrap();
    assert!(primo.iter().any(|v| v.as_float() == Some(0.0)));
    assert!(primo.iter().any(|v| v.as_float().unwrap() > 0.0));
}

#[test]
fn la_serie_di_un_punto_somma_alle_ore_di_sole_della_sua_cella() {
    // The two outputs are the same numbers seen twice, and this is what says
    // so: if the series were read from another cell — a swapped row and column
    // is the mistake this project is built to fear — the sums would part.
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 12)]);
    // Off the diagonal on purpose: on a cell where row and column are equal, a
    // swap of the two would leave the answer right.
    progetto.punti = vec![punto(1, (1.5, 4.5))];
    let (_, rapporto) = scrivi_ed_esegui("serie-somma", &progetto);

    let campi = rapporto.corse[0].campi.as_ref().unwrap();
    let serie = &campi.serie[0];
    let somma: f64 = serie.frazione_illuminata.iter().sum();
    let dalla_mappa = f64::from(campi.ore_di_sole[[serie.riga, serie.colonna]]);
    assert!(
        (somma - dalla_mappa).abs() < 0.01,
        "la serie somma {somma} e la mappa dice {dalla_mappa}"
    );
}

#[test]
fn un_punto_fuori_dalla_griglia_non_arriva_mai_a_una_corsa() {
    // It is refused where a Progetto is written, so no Corsa ever has to decide
    // what to do with it. The alternative — accept it and serve the nearest
    // cell — would attribute a number to a place nobody asked about.
    let dir = tempdir_di_prova("punto-fuori");
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 2)]);
    progetto.punti = vec![punto(1, (2.5, 2.5)), punto(2, (99.0, 99.0))];
    let errore = ombra::progetto::scrivi(&dir, &progetto)
        .unwrap_err()
        .to_string();
    assert!(errore.contains("punto di osservazione 2"), "{errore}");
}

#[test]
fn un_punto_sul_bordo_lontano_e_fuori_come_ovunque_nel_progetto() {
    // Half-open intervals: minimum included, maximum excluded, which is the
    // coverage rule of the Derivazione. With the maximum included, a Punto at
    // x = 6 on a Griglia of six cells passed the check and then had no cell —
    // accepted by one rule, invisible to the other.
    let dir = tempdir_di_prova("punto-sul-bordo");
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 2)]);
    progetto.punti = vec![punto(1, (6.0, 3.0))];
    assert!(ombra::progetto::scrivi(&dir, &progetto).is_err());

    // Just inside, it is accepted and it gets its series.
    progetto.punti = vec![punto(1, (5.999, 3.0))];
    let (_, rapporto) = scrivi_ed_esegui("punto-quasi-sul-bordo", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    assert_eq!(tabella["punti"]["dentro_la_griglia"].as_integer(), Some(1));
    assert_eq!(
        tabella["serie"].as_array().unwrap()[0]["colonna"].as_integer(),
        Some(5)
    );
}

#[test]
fn un_progetto_senza_punti_dichiara_zero_e_non_tace() {
    let progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 2)]);
    let (_, rapporto) = scrivi_ed_esegui("senza-punti", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    assert_eq!(tabella["punti"]["dichiarati"].as_integer(), Some(0));
    assert!(tabella.get("serie").is_none(), "nessuna serie da scrivere");
}

#[test]
fn l_ombra_cade_dalla_parte_opposta_al_sole_calcolato_a_parte() {
    let progetto = progetto_di_prova(21, vec![periodo("estate", 7, 15, 24)]);
    let (_, rapporto) = scrivi_ed_esegui("verifica-ombra", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);

    let verifica = tabella["verifica_ombra"].as_table().unwrap();
    let ore = verifica["coppie_verificate"].as_integer().unwrap();
    assert!(
        ore >= 6,
        "il controllo deve avere ore da controllare, non {ore}"
    );
    let scarto = verifica["scarto_massimo_gradi"].as_float().unwrap();
    assert!(
        scarto < 45.0,
        "l'ombra deve cadere dalla parte opposta al sole, scarto {scarto}°"
    );
    assert_eq!(verifica["bandiera"].as_bool(), Some(false));
    assert_eq!(
        verifica["notte_tutta_in_ombra"].as_bool(),
        Some(true),
        "col sole sotto l'orizzonte non c'è nessuna cella illuminata"
    );
}

/// The shadow of the canopies does not count: three trees east of the Edificio
/// cast a shadow that would drag the centroid away from the Edificio's own
/// (#71).
#[test]
fn l_ombra_delle_chiome_non_sposta_il_verso() {
    let mut progetto = progetto_di_prova(21, vec![periodo("estate", 7, 15, 24)]);
    progetto.scenari[0].alberi = [4.5, 10.5, 16.5]
        .map(|y| albero_di_prova("020027", (18.5, y)))
        .to_vec();
    let (_, rapporto) = scrivi_ed_esegui("verso-con-chiome", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let verifica = tabella["verifica_ombra"].as_table().unwrap();
    let scarto = verifica["scarto_massimo_gradi"].as_float().unwrap();
    assert!(scarto < 45.0, "scarto {scarto}°");
    assert_eq!(verifica["bandiera"].as_bool(), Some(false));
}

/// The shadow of each Edificio alone, against the height of the object.
#[test]
fn la_lunghezza_dell_ombra_torna_con_l_altezza_dell_edificio() {
    let progetto = progetto_di_prova(21, vec![periodo("estate", 7, 15, 24)]);
    let (_, rapporto) = scrivi_ed_esegui("lunghezza-ombra", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let v = tabella["verifica_lunghezza_ombra"].as_table().unwrap();
    assert!(v["coppie_verificate"].as_integer().unwrap() > 0);
    let (minimo, massimo) = (
        v["rapporto_minimo"].as_float().unwrap(),
        v["rapporto_massimo"].as_float().unwrap(),
    );
    assert!(0.65 <= minimo && massimo <= 1.15, "{minimo} … {massimo}");
    assert_eq!(v["bandiera"].as_bool(), Some(false));
    assert!(v.get("edificio").is_none() && v.get("ora").is_none());
}

/// The heights of the sun at the centre of the Ore, in degrees, where they are
/// 10° or more, from the sun the Giornale cites.
fn altezze_del_sole_alto(tabella: &toml::Table, periodo: &Periodo) -> Vec<f64> {
    let sole = tabella["sole"].as_table().unwrap();
    let numero = |chiave: &str| sole[chiave].as_float().unwrap();
    (0..periodo.ore)
        .map(|ora| {
            ombra::sole::posizione(
                periodo.inizio,
                f64::from(ora) + 0.5,
                numero("fuso_ore"),
                numero("latitudine_gradi"),
                numero("longitudine_gradi"),
                numero("quota_m"),
            )
            .unwrap()
            .altezza_gradi
        })
        .filter(|&altezza| altezza >= 10.0)
        .collect()
}

/// How many Ore [`altezze_del_sole_alto`] finds.
fn ore_col_sole_alto(tabella: &toml::Table, periodo: &Periodo) -> i64 {
    altezze_del_sole_alto(tabella, periodo).len() as i64
}

/// The length check casts each Edificio alone on ideal flat ground, so the
/// expected length holds on a slope too: both Edifici are measured in every
/// Ora, the one on the flat and the one on the slope, and the flag stays down.
#[test]
fn su_terreno_in_pendio_si_misurano_tutti_gli_edifici() {
    let lato = 81;
    // January: 3 m cast between 6 and 17 m, never under four cells and never
    // to the edge of the Griglia.
    let mut progetto = progetto_di_prova(lato, vec![periodo("inverno", 1, 15, 24)]);
    let scenario = &mut progetto.scenari[0];
    // Flat up to x = 55 m, then rising east half a metre per metre.
    scenario.terreno_m = (0..lato * lato)
        .map(|i| ((i % lato) as f32 - 55.0).max(0.0) * 0.5)
        .collect();
    let rettangolo = |x_min_m: f64| Rettangolo {
        x_min_m,
        y_min_m: 28.0,
        x_max_m: x_min_m + 4.0,
        y_max_m: 32.0,
    };
    scenario.edifici[0].altezza_m = 3.0;
    let mut sul_pendio = scenario.edifici[0].clone();
    sul_pendio.impronta = vec![rettangolo(60.0)];
    scenario.edifici[0].impronta = vec![rettangolo(18.0)];
    scenario.edifici.push(sul_pendio);
    let (_, rapporto) = scrivi_ed_esegui("lunghezza-in-pendio", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let v = tabella["verifica_lunghezza_ombra"].as_table().unwrap();
    let ore = ore_col_sole_alto(&tabella, &progetto.periodi[0]);
    assert!(ore > 0);
    assert_eq!(v["coppie_corte"].as_integer(), Some(0), "{v}");
    assert_eq!(v["coppie_al_bordo"].as_integer(), Some(0), "{v}");
    assert_eq!(v["coppie_verificate"].as_integer(), Some(2 * ore), "{v}");
    assert_eq!(v["bandiera"].as_bool(), Some(false), "{v}");
    // The direction too, Edificio by Edificio: the shadow on the slope is
    // shorter, and it no longer pulls a centroid shared with the other.
    let verso = tabella["verifica_ombra"].as_table().unwrap();
    let scarto = verso["scarto_massimo_gradi"].as_float().unwrap();
    assert!(scarto < 45.0, "{verso}");
    assert_eq!(verso["bandiera"].as_bool(), Some(false), "{verso}");
    let contate: i64 = [
        "verificate",
        "corte",
        "al_bordo",
        "senza_impronta",
        "sovrapposte",
        "nel_rilievo",
        "coperte",
    ]
    .iter()
    .map(|c| verso[&format!("coppie_{c}")].as_integer().unwrap())
    .sum();
    assert_eq!(contate, 2 * ore, "{verso}");
    assert!(
        verso["coppie_nel_rilievo"].as_integer().unwrap() > 0,
        "{verso}"
    );
    assert!(
        verso["coppie_verificate"].as_integer().unwrap() > ore,
        "{verso}"
    );
}

/// On this Griglia a shadow of 12 cells reaches the edge: the Verifica del
/// Motore has no pair to look at, says it did not run and leaves its flag down,
/// where the checks of the direction and of the length would raise theirs.
#[test]
fn senza_ombre_di_dodici_celle_la_verifica_del_motore_si_dichiara_non_eseguita() {
    let progetto = progetto_di_prova(21, vec![periodo("estate", 7, 15, 24)]);
    let (_, rapporto) = scrivi_ed_esegui("motore-non-eseguita", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let v = tabella["verifica_motore"].as_table().unwrap();
    assert_eq!(v["eseguita"].as_bool(), Some(false), "{v}");
    assert_eq!(v["coppie_verificate"].as_integer(), Some(0), "{v}");
    assert!(!v.contains_key("scarto_massimo_gradi"), "{v}");
    assert!(!v.contains_key("scarto_medio_gradi"), "{v}");
    assert_eq!(v["bandiera"].as_bool(), Some(false), "{v}");
}

/// A winter day on cells of 2 m, and one Edificio 10 m high over 10 × 10 cells:
/// under a low sun it casts 12 cells and more, inside the Griglia.
fn progetto_con_ombre_di_dodici_celle() -> Progetto {
    let mut progetto = progetto_di_prova(81, vec![periodo("inverno", 1, 15, 24)]);
    progetto.griglia.passo_m = 2.0;
    progetto.scelte.modello_di_cielo = ModelloDiCielo::Isotropo;
    progetto.scenari[0].edifici[0].impronta = vec![Rettangolo {
        x_min_m: 70.0,
        y_min_m: 40.0,
        x_max_m: 90.0,
        y_max_m: 60.0,
    }];
    progetto
}

/// Twelve cells of expected shadow, not twelve metres: on cells of 2 m, the
/// shadows from 6 to 12 cells long are left out, though this Edificio is wide
/// enough to tell the direction of the longest of them. The threshold is the
/// Progetto's.
#[test]
fn la_verifica_del_motore_guarda_le_ombre_da_dodici_celle_in_su() {
    let mut progetto = progetto_con_ombre_di_dodici_celle();
    progetto.verifiche.soglia_del_motore_gradi = 6.5;
    let (_, rapporto) = scrivi_ed_esegui("motore-dodici-celle", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let ombre: Vec<f64> = altezze_del_sole_alto(&tabella, &progetto.periodi[0])
        .iter()
        .map(|altezza| 10.0 / altezza.to_radians().tan() / 2.0)
        .collect();
    let lunghe = ombre.iter().filter(|&&celle| celle >= 12.0).count();
    assert!(lunghe > 0, "{ombre:?}");
    assert!(
        ombre.iter().any(|celle| (9.5..12.0).contains(celle)),
        "{ombre:?}"
    );
    let v = tabella["verifica_motore"].as_table().unwrap();
    assert_eq!(v["eseguita"].as_bool(), Some(true), "{v}");
    assert_eq!(
        v["coppie_verificate"].as_integer(),
        Some(lunghe as i64),
        "{ombre:?}: {v}"
    );
    assert_eq!(v["soglia_gradi"].as_float(), Some(6.5), "{v}");
    assert_eq!(v["bandiera"].as_bool(), Some(false), "{v}");
}

/// The geometric shadow is drawn in cells of 2 m, as the Motore's: drawn in
/// cells of 1 m, twice as long, it raised the flag under this slab of 20 by 3
/// cells with a sound Motore.
#[test]
fn su_celle_di_due_metri_un_motore_sano_non_alza_la_bandiera() {
    let mut progetto = progetto_con_ombre_di_dodici_celle();
    progetto.scenari[0].edifici[0].impronta = vec![Rettangolo {
        x_min_m: 60.0,
        y_min_m: 48.0,
        x_max_m: 100.0,
        y_max_m: 54.0,
    }];
    let (_, rapporto) = scrivi_ed_esegui("motore-due-metri", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let v = tabella["verifica_motore"].as_table().unwrap();
    assert_eq!(v["eseguita"].as_bool(), Some(true), "{v}");
    assert_eq!(v["bandiera"].as_bool(), Some(false), "{v}");
}

/// Two Edifici that share cells: the Derivazione may have taken the height of
/// either there, so the shadow of neither is held against its geometry.
#[test]
fn la_verifica_del_motore_non_guarda_gli_edifici_sovrapposti() {
    let mut progetto = progetto_con_ombre_di_dodici_celle();
    let edifici = &mut progetto.scenari[0].edifici;
    let mut gemello = edifici[0].clone();
    gemello.impronta[0].x_min_m += 2.0;
    gemello.impronta[0].x_max_m += 2.0;
    edifici.push(gemello);
    let (_, rapporto) = scrivi_ed_esegui("motore-sovrapposti", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let lunghezza = tabella["verifica_lunghezza_ombra"].as_table().unwrap();
    assert!(
        lunghezza["coppie_sovrapposte"].as_integer() > Some(0),
        "{lunghezza}"
    );
    let v = tabella["verifica_motore"].as_table().unwrap();
    assert_eq!(v["coppie_verificate"].as_integer(), Some(0), "{v}");
}

/// The flag of a whole Corsa, and the pair it names. Under this Edificio a
/// sound Motore passes no threshold a Progetto may set, so this one is under
/// any scarto: in memory alone, where nothing refuses it.
#[test]
fn la_bandiera_del_motore_dice_quale_edificio_e_quale_ora() {
    let mut progetto = progetto_con_ombre_di_dodici_celle();
    // Edificio 0, 3 m high, never casts 12 cells: the first pair is of the other.
    let edifici = &mut progetto.scenari[0].edifici;
    let mut basso = edifici[0].clone();
    basso.altezza_m = 3.0;
    basso.impronta[0].x_min_m -= 50.0;
    basso.impronta[0].x_max_m -= 50.0;
    edifici.insert(0, basso);
    progetto.verifiche.soglia_del_motore_gradi = -1.0;
    let dir = tempdir_di_prova("motore-bandiera-meteo");
    let epw = ombra::meteo::Epw::leggi(&scrivi_epw_di(&dir, 1.0, 1, &due_giorni("0"))).unwrap();
    let esito = esegui_su(&progetto, &epw, "motore-bandiera");
    let tabella = rileggi(&esito.giornale);
    let v = tabella["verifica_motore"].as_table().unwrap();
    assert_eq!(v["bandiera"].as_bool(), Some(true), "{v}");
    assert_eq!(v["edificio"].as_integer(), Some(1), "{v}");
    // The first Ora with the sun at 10° or more.
    assert_eq!(
        v["ora"].as_str(),
        Some("2021-01-15T09:00+01:00/PT1H"),
        "{v}"
    );
    assert!(v["scarto_massimo_gradi"].as_float() > Some(0.0), "{v}");
}

/// Bastia with a sound Motore: the pairs were counted, and their greatest
/// scarto measured, on the two Periodi of the reference case.
#[test]
fn a_bastia_il_motore_concorda_con_la_geometria() {
    for (nome, tabella, coppie) in [
        ("estate", &giornale_di_bastia(), 6),
        ("inverno", giornale_di_bastia_inverno(), 22),
    ] {
        let v = tabella["verifica_motore"].as_table().unwrap();
        assert_eq!(
            v["coppie_verificate"].as_integer(),
            Some(coppie),
            "{nome}: {v}"
        );
        let massimo = v["scarto_massimo_gradi"].as_float().unwrap();
        assert!(massimo <= 1.5, "{nome}: {v}");
        assert_eq!(v["soglia_gradi"].as_float(), Some(5.0), "{nome}: {v}");
        assert_eq!(v["bandiera"].as_bool(), Some(false), "{nome}: {v}");
    }
}

/// Two Edifici of very different heights on flat ground: each shadow is
/// measured from its own Edificio, and the longer one does not drag the
/// direction of the shorter.
#[test]
fn edifici_di_altezze_diverse_hanno_ciascuno_il_proprio_verso() {
    let lato = 81;
    let mut progetto = progetto_di_prova(lato, vec![periodo("inverno", 1, 15, 24)]);
    let scenario = &mut progetto.scenari[0];
    let rettangolo = |x_min_m: f64| Rettangolo {
        x_min_m,
        y_min_m: 28.0,
        x_max_m: x_min_m + 4.0,
        y_max_m: 32.0,
    };
    scenario.edifici[0].altezza_m = 3.0;
    scenario.edifici[0].impronta = vec![rettangolo(18.0)];
    let mut alto = scenario.edifici[0].clone();
    alto.altezza_m = 12.0;
    alto.impronta = vec![rettangolo(58.0)];
    scenario.edifici.push(alto);
    let (_, rapporto) = scrivi_ed_esegui("verso-altezze-diverse", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let verso = tabella["verifica_ombra"].as_table().unwrap();
    let scarto = verso["scarto_massimo_gradi"].as_float().unwrap();
    assert!(scarto < 45.0, "{verso}");
    assert_eq!(verso["bandiera"].as_bool(), Some(false), "{verso}");
    assert!(
        verso["coppie_verificate"].as_integer().unwrap() > 0,
        "{verso}"
    );
}

/// A tower with a low, wide Edificio just north of it: most of the tower's
/// shadow falls on the other roof, and it is the tower's shadow all the same.
#[test]
fn l_ombra_sul_tetto_di_un_altro_edificio_conta() {
    let lato = 41;
    let mut progetto = progetto_di_prova(lato, vec![periodo("estate", 7, 15, 24)]);
    let scenario = &mut progetto.scenari[0];
    scenario.edifici[0].altezza_m = 18.0;
    scenario.edifici[0].impronta = vec![Rettangolo {
        x_min_m: 18.0,
        y_min_m: 6.0,
        x_max_m: 22.0,
        y_max_m: 10.0,
    }];
    let mut basso = scenario.edifici[0].clone();
    basso.altezza_m = 2.0;
    basso.impronta = vec![Rettangolo {
        x_min_m: 4.0,
        y_min_m: 10.0,
        x_max_m: 37.0,
        y_max_m: 33.0,
    }];
    scenario.edifici.push(basso);
    let (_, rapporto) = scrivi_ed_esegui("ombra-sul-tetto", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let verso = tabella["verifica_ombra"].as_table().unwrap();
    let scarto = verso["scarto_massimo_gradi"].as_float().unwrap();
    assert!(scarto < 45.0, "{verso}");
    assert_eq!(verso["coppie_coperte"].as_integer(), Some(0), "{verso}");
    assert_eq!(verso["bandiera"].as_bool(), Some(false), "{verso}");
    assert!(
        verso["coppie_verificate"].as_integer().unwrap() > 0,
        "{verso}"
    );
}

/// The `[verifica_ombra]` table of a one-day Corsa on a Griglia `lato` cells
/// of 1 m, with Edifici given as `(x_min, y_min, x_max, y_max, altezza)`.
fn verso_con(
    nome: &str,
    lato: usize,
    mese: u32,
    quota_m: f32,
    edifici: &[(f64, f64, f64, f64, f32)],
) -> toml::Table {
    let mut progetto = progetto_di_prova(lato, vec![periodo("giorno", mese, 15, 24)]);
    progetto.scenari[0].terreno_m = vec![quota_m; lato * lato];
    let modello = progetto.scenari[0].edifici[0].clone();
    progetto.scenari[0].edifici = edifici
        .iter()
        .map(
            |&(x_min_m, y_min_m, x_max_m, y_max_m, altezza_m)| Edificio {
                altezza_m,
                impronta: vec![Rettangolo {
                    x_min_m,
                    y_min_m,
                    x_max_m,
                    y_max_m,
                }],
                ..modello.clone()
            },
        )
        .collect();
    let (_, rapporto) = scrivi_ed_esegui(nome, &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    tabella["verifica_ombra"].as_table().unwrap().clone()
}

/// A low Edificio next to a tall one: in some Ore the tall one's expected
/// shadow covers the low one's, or the low one's falls on the tall roof.
/// Those pairs are counted apart, not scored 180°.
#[test]
fn un_edificio_nell_ombra_di_uno_piu_alto_si_conta_a_parte() {
    let alto = (38.0, 38.0, 42.0, 42.0, 12.0);
    for (nome, mese, alto, basso) in [
        ("coperto-inverno", 1, alto, (40.0, 44.0, 42.0, 46.0, 3.0)),
        ("coperto-estate", 7, alto, (46.0, 38.0, 48.0, 40.0, 3.0)),
        (
            "sotto-il-tetto",
            1,
            (30.0, 40.0, 50.0, 50.0, 12.0),
            (39.0, 38.0, 41.0, 40.0, 3.0),
        ),
    ] {
        let verso = verso_con(nome, 81, mese, 0.0, &[alto, basso]);
        assert!(verso["coppie_coperte"].as_integer().unwrap() > 0, "{verso}");
        let scarto = verso["scarto_massimo_gradi"].as_float().unwrap();
        assert!(scarto < 45.0, "{nome}: {verso}");
        assert_eq!(verso["bandiera"].as_bool(), Some(false), "{nome}: {verso}");
    }
}

/// The `sotto-il-tetto` geometry with a neighbouring roof as high, a little
/// lower or a metre lower: the shadow does not reach that roof, or reaches
/// only its edge, and the pairs it leaves without shadow are counted apart.
/// On terrain at 213.37 m too, where the heights are told apart in `f32`.
#[test]
fn un_tetto_vicino_alto_quasi_uguale_non_riceve_l_ombra_attesa() {
    for (quota, tetto, basso) in [(213.37, 12.4, 12.4), (0.0, 12.3, 12.4), (0.0, 11.4, 12.4)] {
        for mese in [1, 7] {
            let nome = format!("tetto-{quota}-{tetto}-{mese}");
            let verso = verso_con(
                &nome,
                81,
                mese,
                quota,
                &[
                    (30.0, 40.0, 50.0, 50.0, tetto),
                    (39.0, 38.0, 41.0, 40.0, basso),
                ],
            );
            let scarto = verso["scarto_massimo_gradi"].as_float().unwrap();
            assert!(scarto < 45.0, "{nome}: {verso}");
            assert_eq!(verso["bandiera"].as_bool(), Some(false), "{nome}: {verso}");
        }
    }
}

/// An 8 × 4 m Edificio at 12.4 m inside a ring 42 cm lower, one Edificio of
/// four rectangles, in January: its shadow reaches the ring's roof only where
/// the Motore's ray does. A rule on the distance from the footprint, before
/// the ray, scored it 180° here.
#[test]
fn un_edificio_dentro_un_anello_appena_piu_basso_non_alza_la_bandiera() {
    let r = |x_min_m, y_min_m, x_max_m, y_max_m| Rettangolo {
        x_min_m,
        y_min_m,
        x_max_m,
        y_max_m,
    };
    let mut progetto = progetto_di_prova(81, vec![periodo("giorno", 1, 15, 24)]);
    let modello = progetto.scenari[0].edifici[0].clone();
    progetto.scenari[0].edifici = vec![
        Edificio {
            altezza_m: 12.4,
            impronta: vec![r(36.0, 38.0, 44.0, 42.0)],
            ..modello.clone()
        },
        Edificio {
            altezza_m: 11.98,
            impronta: vec![
                r(26.0, 28.0, 54.0, 38.0),
                r(26.0, 42.0, 54.0, 52.0),
                r(26.0, 38.0, 36.0, 42.0),
                r(44.0, 38.0, 54.0, 42.0),
            ],
            ..modello
        },
    ];
    let (_, rapporto) = scrivi_ed_esegui("anello", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let verso = tabella["verifica_ombra"].as_table().unwrap();
    assert_eq!(verso["bandiera"].as_bool(), Some(false), "{verso}");
}

/// The same block as four separate, adjacent Edifici as high as each other,
/// the normal urban case. The southern one's expected shadow falls mostly on
/// roofs it does not reach or where others expect theirs, and what is left is
/// a strip on one side: its centroid is not the shadow's direction, and the
/// pair must not be scored as if it were.
#[test]
fn un_isolato_di_edifici_separati_non_alza_la_bandiera() {
    let mut progetto = progetto_di_prova(41, vec![periodo("giorno", 7, 15, 13)]);
    let modello = progetto.scenari[0].edifici[0].clone();
    progetto.scenari[0].edifici = [
        (16.0, 18.0, 24.0, 22.0, 12.4),
        (6.0, 8.0, 34.0, 18.0, 12.0),
        (6.0, 22.0, 34.0, 32.0, 12.0),
        (6.0, 18.0, 16.0, 22.0, 12.0),
        (24.0, 18.0, 34.0, 22.0, 12.0),
    ]
    .map(|(x_min_m, y_min_m, x_max_m, y_max_m, altezza_m)| Edificio {
        altezza_m,
        impronta: vec![Rettangolo {
            x_min_m,
            y_min_m,
            x_max_m,
            y_max_m,
        }],
        ..modello.clone()
    })
    .to_vec();
    let (_, rapporto) = scrivi_ed_esegui("isolato-separato", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let verso = tabella["verifica_ombra"].as_table().unwrap();
    assert!(
        verso["coppie_verificate"].as_integer().unwrap() > 0,
        "{verso}"
    );
    let scarto = verso["scarto_massimo_gradi"].as_float().unwrap();
    assert!(scarto < 45.0, "{verso}");
    assert_eq!(verso["bandiera"].as_bool(), Some(false), "{verso}");
}

/// An Edificio on the northern edge in winter, and one inside: the first's
/// shadow leaves the Griglia in some Ore and is cut by its edge in the
/// others, and all those pairs are counted apart, by the length check's rule.
/// Measured, what the edge leaves of the shadow pulled the direction 47° off.
#[test]
fn un_ombra_al_bordo_della_griglia_si_conta_a_parte() {
    let verso = verso_con(
        "al-bordo-della-griglia",
        41,
        1,
        0.0,
        &[
            (18.0, 37.0, 22.0, 41.0, 10.0),
            (18.0, 10.0, 22.0, 14.0, 10.0),
        ],
    );
    assert!(
        verso["coppie_verificate"].as_integer().unwrap() > 0,
        "{verso}"
    );
    assert!(
        verso["coppie_al_bordo"].as_integer().unwrap() > 0,
        "{verso}"
    );
    assert_eq!(verso["coppie_coperte"].as_integer(), Some(0), "{verso}");
    let scarto = verso["scarto_massimo_gradi"].as_float().unwrap();
    assert!(scarto < 45.0, "{verso}");
    assert_eq!(verso["bandiera"].as_bool(), Some(false), "{verso}");
}

/// A low Edificio, 0.5 m, on a plateau at the top of a cliff, on a Griglia
/// of 0.1 m: its shadow falls in the cliff's, and the pass on the terrain runs.
#[test]
fn un_edificio_basso_sul_rilievo_esce_dal_verso() {
    let lato = 41;
    let mut progetto = progetto_di_prova(lato, vec![periodo("inverno", 1, 15, 24)]);
    progetto.griglia.passo_m = 0.1;
    // 2 m of terrain over the southern rows, none to the north.
    progetto.scenari[0].terreno_m = (0..lato * lato)
        .map(|i| if i / lato >= 25 { 2.0 } else { 0.0 })
        .collect();
    let edificio = &mut progetto.scenari[0].edifici[0];
    edificio.altezza_m = 0.5;
    edificio.impronta = vec![Rettangolo {
        x_min_m: 1.9,
        y_min_m: 1.3,
        x_max_m: 2.2,
        y_max_m: 1.6,
    }];
    let (_, rapporto) = scrivi_ed_esegui("basso-sul-rilievo", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let verso = tabella["verifica_ombra"].as_table().unwrap();
    assert!(
        verso["coppie_nel_rilievo"].as_integer().unwrap() > 0,
        "{verso}"
    );
}

/// One Edificio on flat ground and a ridge to its east that shades the
/// Griglia on its own: the ridge's shadow is not the Edificio's.
#[test]
fn una_cresta_che_fa_ombra_da_sola_non_sposta_il_verso() {
    let lato = 41;
    let mut progetto = progetto_di_prova(lato, vec![periodo("estate", 7, 15, 24)]);
    // 15 m of terrain in the four easternmost columns, for the southern half.
    progetto.scenari[0].terreno_m = (0..lato * lato)
        .map(|i| {
            let (riga, colonna) = (i / lato, i % lato);
            if colonna >= 37 && riga >= 20 {
                15.0
            } else {
                0.0
            }
        })
        .collect();
    let (_, rapporto) = scrivi_ed_esegui("verso-con-cresta", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let verso = tabella["verifica_ombra"].as_table().unwrap();
    assert!(
        verso["coppie_verificate"].as_integer().unwrap() > 0,
        "{verso}"
    );
    let scarto = verso["scarto_massimo_gradi"].as_float().unwrap();
    assert!(scarto < 45.0, "{verso}");
    assert_eq!(verso["bandiera"].as_bool(), Some(false), "{verso}");
}

/// A podium with a tower in the middle, as two Edifici: the Derivazione keeps
/// the taller, so the podium alone would cast the tower's shadow. Neither is
/// measured, both are counted, and the Edificio standing apart keeps the
/// check running.
#[test]
fn gli_edifici_sovrapposti_si_contano_e_non_si_misurano() {
    let mut progetto = progetto_di_prova(31, vec![periodo("estate", 7, 15, 24)]);
    let scenario = &mut progetto.scenari[0];
    let quadrato = |da_m: f64, a_m: f64| Rettangolo {
        x_min_m: da_m,
        y_min_m: da_m,
        x_max_m: a_m,
        y_max_m: a_m,
    };
    let mut podio = scenario.edifici[0].clone();
    podio.altezza_m = 4.0;
    podio.impronta = vec![quadrato(2.0, 8.0)];
    let mut torre = scenario.edifici[0].clone();
    torre.altezza_m = 30.0;
    torre.impronta = vec![quadrato(4.0, 6.0)];
    scenario.edifici.extend([podio, torre]);
    let (_, rapporto) = scrivi_ed_esegui("lunghezza-sovrapposti", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let v = tabella["verifica_lunghezza_ombra"].as_table().unwrap();
    let ore = ore_col_sole_alto(&tabella, &progetto.periodi[0]);
    assert_eq!(v["coppie_sovrapposte"].as_integer(), Some(2 * ore), "{v}");
    assert!(v["coppie_verificate"].as_integer().unwrap() > 0, "{v}");
    assert_eq!(v["bandiera"].as_bool(), Some(false), "{v}");
    let verso = tabella["verifica_ombra"].as_table().unwrap();
    assert_eq!(
        verso["coppie_sovrapposte"].as_integer(),
        Some(2 * ore),
        "{verso}"
    );
}

#[test]
#[ignore = "il cancello dei 60 secondi, sul meteo sintetico: va misurato in release"]
fn il_caso_di_riferimento_sta_sotto_i_sessanta_secondi() {
    // The versioned Progetto points its Periodi at a weather file that is not
    // in the repository: a copy of it on the synthetic weather is what runs.
    let dir = tempdir_di_prova("cancello-sessanta-secondi");
    ombra::progetto::scrivi(&dir, &comune::caso_con_meteo_sintetico()).unwrap();
    let inizio = std::time::Instant::now();
    let rapporto = corsa::esegui_progetto(&dir).unwrap();
    let totale = inizio.elapsed();

    println!("--- cancello del caso di riferimento ---");
    println!("Corse: {}", rapporto.corse.len());
    println!("Derivazioni: {}", rapporto.derivazioni);
    println!("totale ............ {:?}", totale);
    println!("  Derivazione ..... {:?}", rapporto.tempo_derivazione);
    println!("  Motore .......... {:?}", rapporto.tempo_motore);
    println!("  scrittura ....... {:?}", rapporto.tempo_scrittura);
    for esito in &rapporto.corse {
        println!(
            "  {} → {}",
            esito.etichetta,
            errore_di(esito).as_deref().unwrap_or("riuscita")
        );
    }

    assert_eq!(rapporto.corse.len(), 4, "due Scenari per due Periodi");
    for esito in &rapporto.corse {
        assert_eq!(errore_di(esito), None, "{}", esito.etichetta);
    }
    assert!(
        totale < std::time::Duration::from_secs(60),
        "il caso di riferimento ha impiegato {totale:?}"
    );
}

/// The ceiling of the project: 200 × 200 m at 2 m for 24 Ore, anisotropic
/// sky, in ten minutes. A synthetic district of 36 blocks of different heights
/// with an evergreen and a deciduous tree between each four.
#[test]
#[ignore = "il tetto di progetto, 10 minuti: va misurato in release"]
fn il_tetto_di_progetto_sta_sotto_i_dieci_minuti() {
    let mut progetto = progetto_di_prova(100, vec![periodo("estate", 7, 15, 24)]);
    progetto.griglia.passo_m = 2.0;
    assert_eq!(progetto.scelte.modello_di_cielo, ModelloDiCielo::Anisotropo);
    let scenario = &mut progetto.scenari[0];
    scenario.edifici.clear();
    for i in 0..6 {
        for j in 0..6 {
            let (x, y) = (10.0 + 32.0 * i as f64, 10.0 + 32.0 * j as f64);
            scenario.edifici.push(Edificio {
                altezza_m: 6.0 + 3.0 * ((i + j) % 5) as f32,
                provenienza: None,
                impronta: vec![Rettangolo {
                    x_min_m: x,
                    y_min_m: y,
                    x_max_m: x + 12.0,
                    y_max_m: y + 12.0,
                }],
            });
            let specie = if (i + j) % 2 == 0 { "020027" } else { "020060" };
            scenario
                .alberi
                .push(albero_di_prova(specie, (x + 22.0, y + 22.0)));
        }
    }

    let inizio = std::time::Instant::now();
    let (_, rapporto) = scrivi_ed_esegui("tetto-di-progetto", &progetto);
    let totale = inizio.elapsed();

    println!("--- tetto di progetto ---");
    println!("totale ............ {:?}", totale);
    println!("  Derivazione ..... {:?}", rapporto.tempo_derivazione);
    println!("  Motore .......... {:?}", rapporto.tempo_motore);
    println!("  scrittura ....... {:?}", rapporto.tempo_scrittura);
    assert_eq!(rapporto.corse.len(), 1);
    assert_eq!(errore_di(&rapporto.corse[0]), None);
    assert!(
        totale < std::time::Duration::from_secs(600),
        "il tetto di progetto ha impiegato {totale:?}"
    );
}

/// Una verifica che non ha potuto girare non deve somigliare a una passata.
/// `scarto_massimo` resta a zero quando nessun'ora è verificabile, e zero si
/// legge come accordo perfetto: la bandiera deve alzarsi lo stesso.
#[test]
fn una_verifica_mai_eseguita_alza_la_bandiera() {
    // Uno Scenario senza Edifici: nessun volume di cui confrontare l'ombra,
    // quindi nessun'ora verificabile.
    let mut progetto = progetto_di_prova(6, vec![periodo("luglio", 7, 15, 6)]);
    progetto.scenari[0].edifici.clear();
    let (dir, rapporto) = scrivi_ed_esegui("verifica-mai-eseguita", &progetto);

    let giornale = rileggi(
        &dir.join("corse")
            .join(rapporto.corse[0].impronta.testo())
            .join("giornale.toml"),
    );
    let v = giornale["verifica_ombra"].as_table().unwrap();
    assert_eq!(
        v["coppie_verificate"].as_integer(),
        Some(0),
        "senza Edifici non c'è niente da verificare"
    );
    assert_eq!(
        v["bandiera"].as_bool(),
        Some(true),
        "zero ore verificate deve alzare la bandiera, non lasciarla bassa"
    );
}

#[test]
fn il_giornale_riporta_il_cielo_visibile_con_e_senza_le_chiome() {
    // A sky view factor does not depend on the hour, so it is the one field of
    // the radiative chain a Corsa can report today without a Motore that
    // computes radiation. Two fields and not one: masonry is permanent and a
    // tree is a decision, and a study that cannot tell them apart cannot argue
    // for the planting.
    let mut progetto = progetto_di_prova(9, vec![periodo("estate", 7, 15, 4)]);
    progetto.scenari[0].alberi = vec![albero_di_prova("QURO", (2.5, 2.5))];
    let (_, rapporto) = scrivi_ed_esegui("cielo-visibile", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);

    let campi = tabella["campo"].as_array().unwrap();
    let cercato = |nome: &str| {
        campi
            .iter()
            .find(|c| c["campo"].as_str() == Some(nome))
            .unwrap_or_else(|| panic!("il Giornale non riporta il campo «{nome}»"))
    };
    for nome in ["sky view factor", "sky view factor con le chiome"] {
        let campo = cercato(nome);
        let valore = |chiave: &str| campo[chiave].as_float().unwrap();
        assert!(
            (0.0..=1.0).contains(&valore("minimo")) && (0.0..=1.0).contains(&valore("massimo")),
            "«{nome}» esce da [0, 1]: {} … {}",
            valore("minimo"),
            valore("massimo")
        );
        assert_eq!(
            campo["fuori_intervallo"].as_bool(),
            Some(false),
            "«{nome}» alza la bandiera su un Progetto che non ha niente di strano"
        );
    }
    assert!(
        cercato("sky view factor con le chiome")["media"].as_float()
            < cercato("sky view factor")["media"].as_float(),
        "un albero non toglie cielo a nessuno"
    );
}

#[test]
fn ogni_punto_di_osservazione_porta_il_suo_sky_view_factor() {
    // Read from the map at the Punto's own cell, so a swapped row and column
    // parts the two numbers — the same defence the hourly series carries, on
    // the field where a mistake would be hardest to see, because a sky view
    // factor has no night to give it away.
    let mut progetto = progetto_di_prova(9, vec![periodo("estate", 7, 15, 4)]);
    progetto.scenari[0].alberi = vec![albero_di_prova("QURO", (2.5, 2.5))];
    progetto.punti = vec![punto(1, (1.5, 4.5))];
    let (_, rapporto) = scrivi_ed_esegui("cielo-dei-punti", &progetto);

    let campi = rapporto.corse[0].campi.as_ref().unwrap();
    let serie = &campi.serie[0];
    let dalla_mappa = f64::from(campi.sky_view_factor.con_le_chiome[[serie.riga, serie.colonna]]);
    assert!(
        (serie.sky_view_factor - dalla_mappa).abs() < 0.01,
        "il Punto dice {} e la mappa dice {dalla_mappa}",
        serie.sky_view_factor
    );
    assert!(
        (0.0..=1.0).contains(&serie.sky_view_factor),
        "un sky view factor fuori da [0, 1]: {}",
        serie.sky_view_factor
    );
}

/// Same objects, same files, one choice or one threshold apart: a different
/// Corsa. Run through `esegui` with the same `ingressi` and not
/// `esegui_progetto`, because the latter reads the manifesto as an input and
/// would pass with no code at all.
#[test]
fn ogni_scelta_e_ogni_soglia_cambiano_l_impronta() {
    let base = progetto_di_prova(8, vec![periodo("estate", 7, 15, 2)]);
    type Cambio = fn(&mut Progetto);
    let varianti: [(&str, Cambio); 4] = [
        ("modello di cielo", |p| {
            p.scelte.modello_di_cielo = ModelloDiCielo::Isotropo;
        }),
        ("postura", |p| p.scelte.postura = Postura::Seduta),
        ("soglia del muro", |p| p.scelte.soglia_del_muro_m = 2.5),
        ("soglia del motore", |p| {
            p.verifiche.soglia_del_motore_gradi = 6.0;
        }),
    ];
    // A real weather file: the Corsa must succeed, so the Impronta is compared
    // between Corse that ran and not between Corse that stopped.
    let dir_meteo = tempdir_di_prova("scelte-meteo");
    let epw = ombra::meteo::Epw::leggi(&scrivi_epw(&dir_meteo, 1.0)).unwrap();
    let impronta_con = |nome: &str, cambia: Cambio| {
        let mut progetto = base.clone();
        cambia(&mut progetto);
        let raster = ombra::derivazione::deriva(
            &progetto.griglia,
            &progetto.scenari[0],
            &progetto.periodi[0],
        )
        .unwrap();
        let esito = corsa::esegui(
            &tempdir_di_prova(nome),
            &progetto,
            &progetto.scenari[0],
            &progetto.periodi[0],
            &raster,
            Ok(&epw),
            &[],
            "prova",
        )
        .unwrap();
        assert_eq!(errore_di(&esito), None, "la Corsa di prova deve riuscire");
        esito.impronta
    };
    let predefinita = impronta_con("scelte-base", |_| {});
    for (nome, cambia) in varianti {
        assert_ne!(
            predefinita,
            impronta_con("scelte-variante", cambia),
            "«{nome}» non entra nell'Impronta"
        );
    }
}

// --- The sections of the Giornale that say what the Corsa chose --------------

/// The Giornale of one Corsa of `progetto` on `righe` of weather, re-read with
/// the TOML parser.
fn giornale_con_meteo(progetto: &Progetto, righe: &[String], nome: &str) -> toml::Table {
    let epw = epw_da_righe(1.0, righe);
    rileggi(&esegui_su(progetto, &epw, nome).giornale)
}

/// Three Ore of 15 July with every value present.
fn giornale_di_tre_ore(progetto: &Progetto, nome: &str) -> toml::Table {
    let righe: Vec<String> = (1..=3).map(|o| riga_epw(7, 15, o, "0", &[])).collect();
    giornale_con_meteo(progetto, &righe, nome)
}

fn giornale_di_bastia() -> toml::Table {
    rileggi(&bastia_estate().giornale)
}

fn numero(valore: &toml::Value) -> f64 {
    valore.as_float().unwrap_or_else(|| panic!("{valore:?}"))
}

#[test]
fn il_giornale_scrive_le_ore() {
    let progetto = comune::caso_con_meteo_sintetico();
    let periodo = &progetto.periodi[0];
    let testo = fs::read_to_string(&bastia_estate().giornale).unwrap();
    let tabella = giornale_di_bastia();
    let fuso = numero(&tabella["sole"]["fuso_ore"]);
    let intervalli = tabella["ore"]["intervalli"].as_array().unwrap();
    assert_eq!(intervalli.len(), 48, "[ore] ha un intervallo per Ora");
    assert_eq!(
        intervalli[0].as_str(),
        ombra::ore::intervallo_iso(periodo.inizio, 0, fuso).as_deref()
    );
    assert_eq!(
        intervalli[47].as_str(),
        ombra::ore::intervallo_iso(periodo.inizio, 47, fuso).as_deref()
    );
    assert_eq!(tabella["periodo"]["ore"].as_integer(), Some(48));
    for serie in tabella["serie"].as_array().unwrap() {
        for chiave in ["frazione_illuminata", "temperatura_media_radiante", "utci"] {
            assert_eq!(serie[chiave].as_array().unwrap().len(), intervalli.len());
        }
    }
    // An array written after a table header belongs to that table: [ore] goes
    // before the first [[serie]] so nothing of it lands inside a series.
    assert!(testo.find("[ore]").unwrap() < testo.find("[[serie]]").unwrap());
}

#[test]
fn la_sezione_cielo() {
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 3)]);
    let predefinito = giornale_di_tre_ore(&progetto, "cielo-predefinito");
    assert_eq!(predefinito["cielo"]["modello"].as_str(), Some("anisotropo"));
    assert_eq!(predefinito["cielo"].as_table().unwrap().len(), 1);
    progetto.scelte.modello_di_cielo = ModelloDiCielo::Isotropo;
    let scelto = giornale_di_tre_ore(&progetto, "cielo-isotropo");
    assert_eq!(scelto["cielo"]["modello"].as_str(), Some("isotropo"));
}

#[test]
fn la_sezione_persona() {
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 3)]);
    let in_piedi = giornale_di_tre_ore(&progetto, "persona-in-piedi");
    progetto.scelte.postura = Postura::Seduta;
    let seduta = giornale_di_tre_ore(&progetto, "persona-seduta");
    for (g, postura, altezza) in [(&in_piedi, "in piedi", 1.1), (&seduta, "seduta", 0.75)] {
        let persona = &g["persona"];
        assert_eq!(persona["postura"]["valore"].as_str(), Some(postura));
        assert_eq!(
            numero(&persona["altezza_del_baricentro_m"]["valore"]),
            altezza
        );
        assert_eq!(numero(&persona["abs_k"]["valore"]), 0.7);
        assert_eq!(numero(&persona["abs_l"]["valore"]), 0.97);
        for chiave in ["postura", "altezza_del_baricentro_m", "abs_k", "abs_l"] {
            let riga = persona[chiave]["riga"].as_str().unwrap();
            assert!(riga.contains("solweig@41840b7 "), "{chiave}: {riga}");
        }
    }
    // abs_l is where umep-solweig carries 0.95 and the Giornale says it departs.
    assert!(in_piedi["persona"]["abs_l"]["riga"]
        .as_str()
        .unwrap()
        .contains("umep-solweig@ff5bc5c"));
    // Which way the person looks is said of a seated one only.
    let nota = seduta["persona"]["nota"].as_str().unwrap();
    for atteso in [
        "assi della Griglia",
        "sito vuoto",
        "meteo di Perugia",
        "2,3 °C d'estate",
        "1,8 d'inverno",
        "0,6",
        "Griglia ruotata di 21°",
        "dal 15 luglio e dal 15 gennaio",
    ] {
        assert!(nota.contains(atteso), "manca «{atteso}»: {nota}");
    }
    assert!(in_piedi["persona"].get("nota").is_none());
}

#[test]
fn la_sezione_suolo() {
    let tabella = giornale_di_bastia();
    let griglia = &tabella["griglia"];
    let celle = griglia["nx"].as_integer().unwrap() * griglia["ny"].as_integer().unwrap();
    let suolo = &tabella["suolo"];
    let classi = suolo["classi"].as_array().unwrap();
    let codici: Vec<i64> = classi
        .iter()
        .map(|c| c["codice"].as_integer().unwrap())
        .collect();
    assert!(
        codici.contains(&2),
        "sotto un Edificio il suolo è la classe 2: {codici:?}"
    );
    assert!(
        codici.iter().all(|c| [0, 1, 2, 5, 6, 7].contains(c)),
        "solo i codici della tabella di monte: {codici:?}"
    );
    let somma: i64 = classi
        .iter()
        .map(|c| c["celle"].as_integer().unwrap())
        .sum();
    assert_eq!(
        somma + suolo["celle_col_predefinito"].as_integer().unwrap(),
        celle,
        "ogni cella è contata una volta"
    );
    let tetto = classi
        .iter()
        .find(|c| c["codice"].as_integer() == Some(2))
        .unwrap();
    let valori = ["albedo", "emissivita", "tgk", "tstart", "tmaxlst"].map(|k| numero(&tetto[k]));
    assert_eq!(valori, [0.18, 0.95, 0.58, -9.78, 15.0]);
    assert!(tetto["riga"].as_str().unwrap().contains("solweig@41840b7 "));
    assert!(suolo["nota_sull_acqua"]
        .as_str()
        .unwrap()
        .contains("umep-solweig/issues/4"));
    let sotto = suolo["nota_sotto_edificio"].as_str().unwrap();
    assert!(sotto.contains("src/suolo.rs:"), "{sotto}");
    assert!(sotto.contains("5,25 °C"), "{sotto}");
}

#[test]
fn la_sezione_muri() {
    let tabella = giornale_di_bastia();
    let muri = &tabella["muri"];
    assert_eq!(numero(&muri["soglia_m"]), 1.0);
    assert_eq!(tabella["griglia"]["passo_m"].as_float(), Some(1.0));
    assert_eq!(muri["lato_del_filtro_celle"].as_integer(), Some(9));
    assert!(muri["celle_muro"].as_integer().unwrap() > 0);
    assert!(numero(&muri["altezza_massima_m"]) > 0.0);
    for chiave in ["celle_muro_senza_edificio", "edifici_sul_bordo"] {
        assert!(muri[chiave].as_integer().unwrap() >= 0, "{chiave}");
    }
    // The seven Muri of the Edificio nearest the east edge, in the band upstream's filter skips.
    assert_eq!(
        muri["celle_muro_orientate_dal_gradiente"].as_integer(),
        Some(7)
    );
    let nota = muri["nota_sull_orientamento"].as_str().unwrap();
    assert!(nota.contains("può scostarsi da quello di monte"), "{nota}");
    assert!(nota.contains("rust/src/wall_aspect.rs:358-365"), "{nota}");
    let materiale = &muri["materiale"];
    let valori =
        ["albedo", "emissivita", "tgk", "tstart", "tmaxlst"].map(|k| numero(&materiale[k]));
    assert_eq!(valori, [0.20, 0.90, 0.37, -3.41, 15.0]);
    assert!(materiale["riga"]
        .as_str()
        .unwrap()
        .contains("solweig@41840b7 pysrc/solweig/computation.py:323-327"));
}

/// The Giornale carries the note only when some Muri are oriented by the
/// gradient: elsewhere the orientation is upstream's.
#[test]
fn senza_muri_ricalcolati_il_giornale_non_porta_la_nota_sull_orientamento() {
    // One Edificio in the middle of 20 x 20 cells: its Muri are all the filter's.
    let progetto = progetto_di_prova(20, vec![periodo("estate", 7, 15, 2)]);
    let (_, rapporto) = scrivi_ed_esegui("senza-muri-ricalcolati", &progetto);
    let tabella = rileggi(&rapporto.corse[0].giornale);
    let muri = &tabella["muri"];
    assert!(muri["celle_muro"].as_integer().unwrap() > 0);
    assert_eq!(
        muri["celle_muro_orientate_dal_gradiente"].as_integer(),
        Some(0)
    );
    assert!(muri.get("nota_sull_orientamento").is_none());
}

/// A Periodo of 48 Ore at Tromsø from `mese`/`giorno`, on a weather file of
/// time zone `fuso` that has the two days.
fn giornale_di_tromso(mese: u32, giorno: u32, fuso: f64, nome: &str) -> toml::Table {
    let mut progetto = progetto_di_prova(6, vec![periodo("estate", mese, giorno, 48)]);
    progetto.griglia.origine.1 = 69.65;
    let righe: Vec<String> = (0..2)
        .flat_map(|d| (1..=24).map(move |o| riga_epw(mese, giorno + d, o, "0", &[])))
        .collect();
    let epw = epw_da_righe(fuso, &righe);
    rileggi(&esegui_su(&progetto, &epw, nome).giornale)
}

#[test]
fn la_sezione_stato_termico() {
    // Bastia: Ora 0 begins at midnight and the sun is below the horizon, so
    // the count of Ore that depend on the initial state is 0.
    let bastia = giornale_di_bastia();
    let stato = &bastia["stato_termico"];
    assert_eq!(stato["ore_dallo_stato_iniziale"].as_integer(), Some(0));
    // The Giornale defines the count in prose: the three cases and the step.
    let nota = stato["nota"].as_str().unwrap();
    assert!(nota.contains(
        "Vale 0 se l'Ora 0 è di notte: parte dallo stato iniziale, ma si conta zero \
         perché il ritorno all'inizio la segue subito"
    ));
    assert!(nota.contains("più uno"));
    assert!(nota.contains("nessuna Ora è di notte"));
    assert!(nota.contains("0.0416666679"));
    assert_eq!(stato["iniziale"]["firstdaytime"].as_integer(), Some(1));
    assert_eq!(numero(&stato["iniziale"]["timeadd"]), 0.0);
    assert!(stato["iniziale"]["riga"]
        .as_str()
        .unwrap()
        .contains("solweig@41840b7 "));
    assert!(stato["criterio_di_notte"]
        .as_str()
        .unwrap()
        .contains("computation.py:723-727"));
    // The synthetic file has no evening before the first Ora: the fallback.
    let clearness = &stato["clearness_della_prima_notte"];
    assert_eq!(numero(&clearness["ripiego"]), 1.0);
    assert!(clearness.get("da").is_none());
    assert!(clearness["riga"]
        .as_str()
        .unwrap()
        .contains("timeseries.py:138"));

    // Midnight sun at Tromsø on 21 June: no Ora of night, the state is never
    // reset, and the count is the Ore of the Periodo.
    let sole_di_mezzanotte = giornale_di_tromso(6, 21, 1.0, "tromso-giugno");
    assert_eq!(
        sole_di_mezzanotte["stato_termico"]["ore_dallo_stato_iniziale"].as_integer(),
        Some(48)
    );

    // 26 July, time zone 0: Ora 0 has the sun up (0.5 degrees) and Ora 22 is the
    // first below the horizon. That Ora is still computed from the state of the
    // day, so the initial state reaches 23 Ore, not 22.
    let altezza = |ora: u32| {
        let data = ombra::dominio::Data {
            anno: 2021,
            mese: 7,
            giorno: 26,
        };
        ombra::sole::posizione(data, f64::from(ora) + 0.5, 0.0, 69.65, 12.56, 213.0)
            .unwrap()
            .altezza_gradi
    };
    assert!((0..22).all(|ora| altezza(ora) > 0.0));
    assert!(altezza(22) <= 0.0);
    let comincia_di_giorno = giornale_di_tromso(7, 26, 0.0, "tromso-luglio");
    assert_eq!(
        comincia_di_giorno["stato_termico"]["ore_dallo_stato_iniziale"].as_integer(),
        Some(23)
    );
}

#[test]
fn il_clearness_della_prima_notte_cita_il_record_di_monte() {
    let righe: Vec<String> = (14..=15)
        .flat_map(|g| (1..=24).map(move |o| riga_epw(7, g, o, "0", &[])))
        .collect();
    // The Periodo starts on the 15th: the evening of the 14th is in the file.
    let progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 3)]);
    let g = giornale_con_meteo(&progetto, &righe, "clearness-da");
    let clearness = &g["stato_termico"]["clearness_della_prima_notte"];
    assert!(clearness.get("ripiego").is_none());
    let da = &clearness["da"];
    assert_eq!(da["mese"].as_integer(), Some(7));
    assert_eq!(da["giorno"].as_integer(), Some(14));
    assert!(
        (19..=21).contains(&da["ora"].as_integer().unwrap()),
        "{da:?}"
    );
    assert!(numero(&clearness["valore"]) > 0.0);
}

#[test]
fn la_sezione_utci() {
    let progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 4)]);
    // Ora 0 inside the fit, Ora 1 wind of 0.3 m/s, Ora 2 air of 55 degrees, Ora 3
    // without wind at all: that one is no extrapolation, it is no value.
    let righe: Vec<String> = (1..=4)
        .map(|o| match o {
            2 => riga_epw(7, 15, o, "0", &[(22, "0.3")]),
            3 => riga_epw(7, 15, o, "0", &[(7, "55.0")]),
            4 => riga_epw(7, 15, o, "0", &[(22, "999")]),
            _ => riga_epw(7, 15, o, "0", &[]),
        })
        .collect();
    let g = giornale_con_meteo(&progetto, &righe, "utci-sezione");
    let utci = &g["utci"];
    assert!(utci["fonte"].as_str().unwrap().contains("Bröde"));
    assert_eq!(
        utci["regola_del_vento"].as_str(),
        Some("a 10 m, dal file, mai ritoccato")
    );
    let soglie = utci["soglie"].as_array().unwrap();
    assert_eq!(soglie.len(), 9);
    assert_eq!(soglie[0]["categoria"].as_str(), Some("caldo_estremo"));
    assert_eq!(numero(&soglie[0]["oltre_c"]), 46.0);
    assert_eq!(soglie[8]["categoria"].as_str(), Some("freddo_molto_forte"));
    // Every cell of the Griglia, not only the Punti: 6 x 6 cells per Ora.
    let estrapolate = &utci["celle_ora_estrapolate"];
    assert_eq!(estrapolate["vento"].as_integer(), Some(36));
    assert_eq!(estrapolate["temperatura_dell_aria"].as_integer(), Some(36));
    assert_eq!(estrapolate["scarto_radiante"].as_integer(), Some(0));
}

/// The keys of `celle_ora_estrapolate` are the names `LimiteSuperato`
/// serialises to: a rename of the enum that is not followed here breaks them.
#[test]
fn le_chiavi_delle_celle_estrapolate_sono_i_nomi_del_limite() {
    use ombra::comfort::LimiteSuperato::{ScartoRadiante, TemperaturaDellAria, Vento};
    #[derive(serde::Serialize)]
    struct Avvolto(ombra::comfort::LimiteSuperato);
    let nomi: Vec<String> = [TemperaturaDellAria, ScartoRadiante, Vento]
        .map(|l| {
            toml::Value::try_from(Avvolto(l))
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .into();
    assert_eq!(nomi, ["temperatura_dell_aria", "scarto_radiante", "vento"]);
    let progetto = progetto_di_prova(6, vec![periodo("estate", 7, 15, 3)]);
    let g = giornale_di_tre_ore(&progetto, "chiavi-estrapolate");
    let chiavi: Vec<&String> = g["utci"]["celle_ora_estrapolate"]
        .as_table()
        .unwrap()
        .keys()
        .collect();
    for nome in &nomi {
        assert!(chiavi.contains(&nome), "{nome} manca fra {chiavi:?}");
    }
}

fn campo_del_giornale(tabella: &toml::Table, nome: &str) -> toml::Table {
    tabella["campo"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["campo"].as_str() == Some(nome))
        .unwrap_or_else(|| panic!("il Giornale non riporta il campo «{nome}»"))
        .as_table()
        .unwrap()
        .clone()
}

#[test]
fn gli_inviluppi_di_tmrt_e_utci_hanno_ora_e_cella() {
    let esito = bastia_estate();
    let campi = esito.campi.as_ref().unwrap();
    let tabella = rileggi(&esito.giornale);
    let intervalli: Vec<&str> = tabella["ore"]["intervalli"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i.as_str().unwrap())
        .collect();
    for (nome, rasters) in [
        (
            "temperatura media radiante",
            &campi.temperatura_media_radiante,
        ),
        ("UTCI", &campi.utci),
    ] {
        let campo = campo_del_giornale(&tabella, nome);
        for (estremo, valore) in [("minimo", "minimo"), ("massimo", "massimo")] {
            let ora = campo[&format!("ora_del_{estremo}")].as_str().unwrap();
            let k = intervalli
                .iter()
                .position(|i| *i == ora)
                .unwrap_or_else(|| panic!("{nome}: «{ora}» non è fra gli intervalli di [ore]"));
            let cella = campo[&format!("cella_del_{estremo}")].as_array().unwrap();
            let (riga, colonna) = (
                usize::try_from(cella[0].as_integer().unwrap()).unwrap(),
                usize::try_from(cella[1].as_integer().unwrap()).unwrap(),
            );
            assert!(
                riga < 50 && colonna < 50,
                "{nome}: cella fuori dalla Griglia"
            );
            let atteso = f64::from(rasters[k][[riga, colonna]]);
            let scritto = campo[valore].as_float().unwrap();
            assert!(
                (atteso - scritto).abs() < 1e-3,
                "{nome}, {estremo}: il raster dell'Ora {k} vale {atteso} nella cella \
                 ({riga}, {colonna}) e il Giornale scrive {scritto}"
            );
        }
    }
    // A field with no Ora in it writes none.
    let ore_di_sole = campo_del_giornale(&tabella, "ore di sole");
    assert!(!ore_di_sole.contains_key("ora_del_minimo"));
    assert!(!ore_di_sole.contains_key("cella_del_massimo"));
}

#[test]
fn l_estremo_ripetuto_sta_alla_prima_ora_riga_e_colonna() {
    let ore: Vec<String> = ["a", "b"].map(str::to_owned).to_vec();
    let mut primo = Raster::from_elem((2, 2), 10.0);
    let mut secondo = Raster::from_elem((2, 2), 10.0);
    primo[[1, 0]] = 30.0;
    primo[[1, 1]] = 30.0;
    secondo[[0, 0]] = 30.0;
    let inv = inviluppo_per_ora(
        "x",
        "°C",
        &ore,
        &[primo, secondo],
        |_| (-100.0, 100.0),
        |_, _| true,
        (-100.0, 100.0),
        "",
    );
    assert_eq!(inv.ora_del_massimo.as_deref(), Some("a"));
    assert_eq!(inv.cella_del_massimo, Some((1, 0)));
    assert_eq!(inv.ora_del_minimo.as_deref(), Some("a"));
    assert_eq!(inv.cella_del_minimo, Some((0, 0)));
}

#[test]
fn un_inviluppo_senza_celle_con_dato_non_ha_ora_ne_cella() {
    let ore = vec!["a".to_owned()];
    let inv = inviluppo_per_ora(
        "x",
        "°C",
        &ore,
        &[Raster::from_elem((2, 2), f32::NAN)],
        |_| (-1.0, 1.0),
        |_, _| false,
        (-1.0, 1.0),
        "",
    );
    assert_eq!(inv.frazione_senza_dato, 1.0);
    assert!(inv.ora_del_minimo.is_none() && inv.cella_del_minimo.is_none());
    assert!(inv.ora_del_massimo.is_none() && inv.cella_del_massimo.is_none());
}

#[test]
fn la_bandiera_della_tmrt_si_alza_fuori_intervallo() {
    let ore: Vec<String> = ["a", "b"].map(str::to_owned).to_vec();
    let ta = [20.0_f64, 10.0];
    let intervallo = |k: usize| (ta[k] - 30.0, ta[k] + 70.0);
    let chiama = |valori: &[Raster], nan_e_difetto: bool| {
        inviluppo_per_ora(
            "Tmrt",
            "°C",
            &ore,
            valori,
            intervallo,
            move |_, _| nan_e_difetto,
            (-30.0, 70.0),
            "",
        )
    };
    let dentro = [
        Raster::from_elem((2, 2), 20.0),
        Raster::from_elem((2, 2), 10.0),
    ];
    assert!(!chiama(&dentro, true).fuori_intervallo);

    // 81 is inside the range of Ora 0 (Ta 20, up to 90) and outside that of
    // Ora 1 (Ta 10, up to 80): the range is decided Ora by Ora.
    let mut ora_uno = Raster::from_elem((2, 2), 10.0);
    ora_uno[[1, 1]] = 81.0;
    let fuori = [Raster::from_elem((2, 2), 20.0), ora_uno.clone()];
    assert!(chiama(&fuori, true).fuori_intervallo);
    let mut ora_zero = Raster::from_elem((2, 2), 20.0);
    ora_zero[[1, 1]] = 81.0;
    assert!(
        !chiama(&[ora_zero, Raster::from_elem((2, 2), 10.0)], true).fuori_intervallo,
        "81 °C con Ta 20 è dentro"
    );
    // Below the lower bound of its own Ora.
    let mut sotto = Raster::from_elem((2, 2), 10.0);
    sotto[[0, 0]] = -21.0;
    assert!(chiama(&[Raster::from_elem((2, 2), 20.0), sotto], true).fuori_intervallo);

    // A NaN raises the flag where it is a defect, and only there.
    let mut con_nan = Raster::from_elem((2, 2), 10.0);
    con_nan[[0, 1]] = f32::NAN;
    let con_nan = [Raster::from_elem((2, 2), 20.0), con_nan];
    let difettoso = chiama(&con_nan, true);
    assert!(difettoso.fuori_intervallo);
    assert_eq!(difettoso.frazione_senza_dato, 0.125);
    let atteso = chiama(&con_nan, false);
    assert!(!atteso.fuori_intervallo);
    assert_eq!(atteso.frazione_senza_dato, 0.125);
}

#[test]
fn il_nan_e_un_difetto_solo_dove_lo_dice_la_chiusura() {
    let ore = vec!["a".to_owned()];
    let mut raster = Raster::from_elem((2, 2), 10.0);
    raster[[1, 0]] = f32::NAN;
    let chiama = |difetto: (usize, usize)| {
        inviluppo_per_ora(
            "UTCI",
            "°C",
            &ore,
            std::slice::from_ref(&raster),
            |_| (f64::NEG_INFINITY, f64::INFINITY),
            move |_, cella| cella == difetto,
            (f64::NEG_INFINITY, f64::INFINITY),
            "",
        )
    };
    assert!(chiama((1, 0)).fuori_intervallo);
    assert!(!chiama((0, 0)).fuori_intervallo);
}

#[test]
fn la_utci_senza_vento_non_alza_la_bandiera() {
    let esito = esegui_bastia("bastia-senza-vento-inviluppo", 4, Some(2));
    let tabella = rileggi(&esito.giornale);
    let utci = campo_del_giornale(&tabella, "UTCI");
    assert!(utci["frazione_senza_dato"].as_float().unwrap() > 0.0);
    assert_eq!(utci["fuori_intervallo"].as_bool(), Some(false));
    // The UTCI has no range, and the Giornale says so and still re-reads.
    let intervallo = utci["intervallo_plausibile"].as_array().unwrap();
    assert_eq!(intervallo[0].as_float(), Some(f64::NEG_INFINITY));
    assert_eq!(intervallo[1].as_float(), Some(f64::INFINITY));
    let tmrt = campo_del_giornale(&tabella, "temperatura media radiante");
    assert_eq!(tmrt["frazione_senza_dato"].as_float(), Some(0.0));
    assert_eq!(tmrt["fuori_intervallo"].as_bool(), Some(false));
    assert_eq!(
        tmrt["intervallo_plausibile"].as_array().unwrap()[1].as_float(),
        Some(70.0)
    );
}

#[test]
fn i_flussi_sulle_serie_ai_punti() {
    let esito = bastia_estate();
    let tabella = rileggi(&esito.giornale);
    let serie = &esito.campi.as_ref().unwrap().serie;
    type Flusso = fn(&ombra::corsa::SerieDiPunto) -> &Vec<f64>;
    let flussi: [(&str, f64, f64, Flusso); 2] = [
        ("L↓ ai Punti", 100.0, 900.0, |s| &s.l_giu),
        ("L↑ ai Punti", 100.0, 900.0, |s| &s.l_su),
    ];
    for (nome, minimo, massimo, valori) in flussi {
        let campo = campo_del_giornale(&tabella, nome);
        let piu_alto = serie
            .iter()
            .flat_map(|s| valori(s).iter().copied())
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            (campo["massimo"].as_float().unwrap() - piu_alto).abs() < 1e-3,
            "{nome}: il massimo scritto non è quello delle serie"
        );
        let intervallo = campo["intervallo_plausibile"].as_array().unwrap();
        assert_eq!(intervallo[0].as_float(), Some(minimo), "{nome}");
        assert_eq!(intervallo[1].as_float(), Some(massimo), "{nome}");
        assert_eq!(campo["unita"].as_str(), Some("W/m²"), "{nome}");
        assert!(campo.contains_key("minimo"), "{nome}");
        assert!(!campo.contains_key("ora_del_minimo"), "{nome}");
        assert!(!campo.contains_key("cella_del_massimo"), "{nome}");
    }
}

/// K↓ and K↑ are checked on the whole field, every cell of every Ora, and no
/// longer at the Punti alone: the field holds the Punti, so its maximum is at
/// least theirs. The lower bound is 0 (#70).
#[test]
fn k_giu_e_k_su_si_controllano_su_tutto_il_campo() {
    let esito = bastia_estate();
    let tabella = rileggi(&esito.giornale);
    let serie = &esito.campi.as_ref().unwrap().serie;
    type Flusso = fn(&ombra::corsa::SerieDiPunto) -> &Vec<f64>;
    let flussi: [(&str, Flusso); 2] = [("K↓", |s| &s.k_giu), ("K↑", |s| &s.k_su)];
    for (nome, valori) in flussi {
        assert!(
            !tabella["campo"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["campo"].as_str() == Some(&format!("{nome} ai Punti"))),
            "{nome}: il controllo ai soli Punti non c'è più"
        );
        let campo = campo_del_giornale(&tabella, nome);
        let intervallo = campo["intervallo_plausibile"].as_array().unwrap();
        assert_eq!(intervallo[0].as_float(), Some(0.0), "{nome}");
        assert_eq!(intervallo[1].as_float(), Some(1410.0), "{nome}");
        assert_eq!(campo["fuori_intervallo"].as_bool(), Some(false), "{nome}");
        assert!(campo["minimo"].as_float().unwrap() >= 0.0, "{nome}");
        assert!(campo.contains_key("ora_del_minimo"), "{nome}");
        assert!(campo.contains_key("cella_del_massimo"), "{nome}");
        let ai_punti = serie
            .iter()
            .flat_map(|s| valori(s).iter().copied())
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            campo["massimo"].as_float().unwrap() >= ai_punti - 1e-3,
            "{nome}: il massimo del campo sta sotto quello dei Punti"
        );
    }
}

/// 5000 W/m² of direct normal at noon: K↓ leaves 0..1410 somewhere in the
/// field, the flag rises, and the Giornale names the Ora.
#[test]
fn un_k_fuori_intervallo_nel_campo_alza_la_bandiera() {
    let esito = esegui_bastia_con_colonna("bastia-diretta-enorme", 13, 14, &[(12, "5000")]);
    let tabella = rileggi(&esito.giornale);
    let k = campo_del_giornale(&tabella, "K↓");
    assert_eq!(k["fuori_intervallo"].as_bool(), Some(true));
    assert!(k["massimo"].as_float().unwrap() > 1410.0);
    let ore = tabella["ore"]["intervalli"].as_array().unwrap();
    assert_eq!(k["ora_del_massimo"].as_str(), ore[12].as_str());
}

/// The synthetic summer has 30 W/m² of direct normal at hour 5 of both days,
/// with the sun at about -2.5° at the centre of the Ora: two Ore whose direct
/// goes to zero before the step, and the Giornale counts them (#70).
#[test]
fn le_ore_con_la_diretta_portata_a_zero_si_contano() {
    let tabella = rileggi(&bastia_estate().giornale);
    let v = tabella["diretta_sotto_l_orizzonte"].as_table().unwrap();
    assert_eq!(v["ore_portate_a_zero"].as_integer(), Some(2));
    assert!(v["nota"].as_str().unwrap().contains("#70"));
}

/// The reference case on the synthetic summer weather with column `colonna` of
/// the records of the listed Ore replaced by `valore`.
fn esegui_bastia_con_colonna(
    nome: &str,
    ore: u32,
    colonna: usize,
    sostituzioni: &[(usize, &str)],
) -> corsa::Esito {
    let mut progetto = comune::caso_con_meteo_sintetico();
    progetto.periodi.truncate(1);
    progetto.periodi[0].ore = ore;
    let percorso = progetto.periodi[0].meteo.clone();
    let mut righe: Vec<String> = fs::read_to_string(&percorso)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    for &(ora, valore) in sostituzioni {
        // Eight header lines, then one record per hour.
        let mut campi: Vec<&str> = righe[8 + ora].split(',').collect();
        campi[colonna] = valore;
        righe[8 + ora] = campi.join(",");
    }
    let testo = righe.join("\n") + "\n";
    let epw = ombra::meteo::Epw::da_testo(&percorso, &testo).unwrap();
    esegui_su(&progetto, &epw, nome)
}

/// The Tmrt flag is decided against the Ta of each Ora. Ora 1 has -45 °C in the
/// file (column 7, dry bulb) and its Tmrt follows it down to -50 °C: inside the
/// range against its own Ta, outside it against the Ta of any other Ora.
#[test]
fn la_bandiera_della_tmrt_usa_la_ta_della_propria_ora() {
    let esito = esegui_bastia_con_colonna("bastia-ta-fredda", 4, 6, &[(1, "-45.0")]);
    let tabella = rileggi(&esito.giornale);
    let tmrt = campo_del_giornale(&tabella, "temperatura media radiante");
    assert_eq!(tmrt["fuori_intervallo"].as_bool(), Some(false));
}

/// A wind of `NaN` is a value the reader accepts: the record has the wind, the
/// Tmrt is there, the UTCI is `NaN` and that is a defect, unlike an Ora without
/// wind.
#[test]
fn un_nan_della_utci_con_il_vento_alza_la_bandiera() {
    let esito = esegui_bastia_con_colonna("bastia-vento-nan", 4, 21, &[(2, "NaN")]);
    let tabella = rileggi(&esito.giornale);
    let utci = campo_del_giornale(&tabella, "UTCI");
    assert!(utci["frazione_senza_dato"].as_float().unwrap() > 0.0);
    assert_eq!(utci["fuori_intervallo"].as_bool(), Some(true));
}

// --- The three checks beside the shadow ---------------------------------------

/// The winter Periodo of the reference case on its synthetic weather, run once.
fn giornale_di_bastia_inverno() -> &'static toml::Table {
    static GIORNALE: std::sync::OnceLock<toml::Table> = std::sync::OnceLock::new();
    GIORNALE.get_or_init(|| {
        let mut progetto = comune::caso_con_meteo_sintetico();
        progetto.periodi.swap(0, 1);
        assert_eq!(progetto.periodi[0].nome, "inverno");
        let percorso = progetto.periodi[0].meteo.clone();
        let epw = ombra::meteo::Epw::da_testo(&percorso, &fs::read_to_string(&percorso).unwrap())
            .unwrap();
        rileggi(&esegui_su(&progetto, &epw, "bastia-inverno").giornale)
    })
}

/// The Periodo of a Giornale of the reference case, by name.
fn periodo_di_bastia(nome: &str) -> Periodo {
    comune::caso_con_meteo_sintetico()
        .periodi
        .into_iter()
        .find(|p| p.nome == nome)
        .unwrap()
}

/// Height of the sun at `ora_h` hours from the start of `periodo`, with the
/// place the Giornale itself declares.
fn altezza_del_sole(tabella: &toml::Table, periodo: &Periodo, ora_h: f64) -> f64 {
    let sole = &tabella["sole"];
    ombra::sole::posizione(
        periodo.inizio,
        ora_h,
        numero(&sole["fuso_ore"]),
        numero(&sole["latitudine_gradi"]),
        numero(&sole["longitudine_gradi"]),
        numero(&sole["quota_m"]),
    )
    .unwrap()
    .altezza_gradi
}

#[test]
fn le_due_ombre_si_contano_sopra_tre_gradi() {
    let celle = {
        let g = comune::caso_con_meteo_sintetico().griglia;
        (g.nx * g.ny) as f64
    };
    let mut fra_due_e_tre = 0;
    for (nome, tabella) in [
        ("estate", &giornale_di_bastia()),
        ("inverno", giornale_di_bastia_inverno()),
    ] {
        let periodo = periodo_di_bastia(nome);
        let altezze: Vec<f64> = (0..48)
            .map(|ora| altezza_del_sole(tabella, &periodo, f64::from(ora) + 0.5))
            .collect();
        fra_due_e_tre += altezze.iter().filter(|&&h| h > 2.0 && h <= 3.0).count();
        let v = tabella["verifica_due_ombre"].as_table().unwrap();
        assert_eq!(
            v["ore_verificate"].as_integer(),
            Some(altezze.iter().filter(|&&h| h > 3.0).count() as i64),
            "{nome}"
        );
        assert_eq!(
            v["ore_sole_basso"].as_integer(),
            Some(altezze.iter().filter(|&&h| h > 0.0 && h <= 3.0).count() as i64),
            "{nome}"
        );
        let diverse = v["celle_ore_diverse"].as_integer().unwrap() as f64;
        let ore = v["ore_verificate"].as_integer().unwrap() as f64;
        assert!(
            (numero(&v["frazione"]) - diverse / (celle * ore)).abs() < 1e-4,
            "{nome}"
        );
        assert_eq!(
            v["bandiera"].as_bool(),
            Some(numero(&v["frazione"]) > numero(&v["soglia"])),
            "{nome}"
        );
        // The Griglia is rotated by 21°: down only if the step and OMBRA's
        // shadows take the same azimuth.
        assert_eq!(v["bandiera"].as_bool(), Some(false), "{nome}");
        let nota = v["nota"].as_str().unwrap();
        assert!(nota.contains("3°") && nota.contains("2°"), "{nota}");
    }
    assert!(
        fra_due_e_tre > 0,
        "nessuna Ora fra 2° e 3°: i due Periodi non distinguono le due soglie"
    );
}

#[test]
fn la_notte_piena_e_buia() {
    for (nome, tabella) in [
        ("estate", &giornale_di_bastia()),
        ("inverno", giornale_di_bastia_inverno()),
    ] {
        let periodo = periodo_di_bastia(nome);
        let notti = (0..48)
            .filter(|&ora| {
                altezza_del_sole(tabella, &periodo, f64::from(ora)) <= 0.0
                    && altezza_del_sole(tabella, &periodo, f64::from(ora) + 1.0) <= 0.0
            })
            .count();
        let v = tabella["verifica_notte_buia"].as_table().unwrap();
        assert_eq!(
            v["ore_verificate"].as_integer(),
            Some(notti as i64),
            "{nome}"
        );
        assert!(notti > 0, "{nome}");
        assert_eq!(v["celle_non_buie"].as_integer(), Some(0), "{nome}");
        assert_eq!(v["bandiera"].as_bool(), Some(false), "{nome}");
    }
}

#[test]
fn una_notte_con_la_radiazione_nel_file_non_e_buia() {
    // The weather helper of the other tests has 120 W/m2 of global radiation at
    // midnight: the step carries it, and the check must say so.
    let progetto = progetto_di_prova(6, vec![periodo("notte", 7, 15, 3)]);
    let g = giornale_di_tre_ore(&progetto, "notte-con-radiazione");
    let v = g["verifica_notte_buia"].as_table().unwrap();
    assert_eq!(v["ore_verificate"].as_integer(), Some(3));
    assert!(v["celle_non_buie"].as_integer().unwrap() > 0, "{v:?}");
    assert_eq!(v["bandiera"].as_bool(), Some(true));
}

#[test]
fn a_bastia_il_k_giu_al_sole_sta_fra_i_due_limiti() {
    for (nome, tabella) in [
        ("estate", &giornale_di_bastia()),
        ("inverno", giornale_di_bastia_inverno()),
    ] {
        let periodo = periodo_di_bastia(nome);
        // Every Ora with the sun above the horizon leaves some cell in the sun.
        let col_sole = (0..48)
            .filter(|&ora| altezza_del_sole(tabella, &periodo, f64::from(ora) + 0.5) > 0.0)
            .count();
        let v = tabella["verifica_cielo_aperto"].as_table().unwrap();
        assert_eq!(
            v["ore_verificate"].as_integer(),
            Some(col_sole as i64),
            "{nome}"
        );
        assert!(
            v["celle_ore_verificate"].as_integer().unwrap() > 0,
            "{nome}"
        );
        assert_eq!(v["celle_ore_fuori"].as_integer(), Some(0), "{nome}");
        assert_eq!(v["bandiera"].as_bool(), Some(false), "{nome}");
        assert!(v.get("ora").is_none() && v.get("cella").is_none(), "{nome}");
    }
}

#[test]
fn al_sole_lo_dice_il_passo_e_non_l_ombra_di_ombra() {
    // Tromsø, 21 July: around midnight the sun stands between 0° and 2°, where
    // OMBRA's own shadow covers every cell and the step leaves some in the sun.
    let tabella = giornale_di_tromso(7, 21, 1.0, "tromso-sole-radente");
    let periodo = periodo("estate", 7, 21, 48);
    let altezze: Vec<f64> = (0..48)
        .map(|ora| altezza_del_sole(&tabella, &periodo, f64::from(ora) + 0.5))
        .collect();
    assert!(altezze.iter().any(|&h| h > 0.0 && h <= 2.0));
    assert_eq!(
        tabella["verifica_cielo_aperto"]["ore_verificate"].as_integer(),
        Some(altezze.iter().filter(|&&h| h > 0.0).count() as i64)
    );
}

#[test]
fn una_verifica_mai_eseguita_alza_la_bandiera_anche_per_le_tre_nuove() {
    // Sole Ore notturne: Bastia, 15 dicembre, dalla mezzanotte alle sei.
    let progetto = progetto_di_prova(6, vec![periodo("dicembre", 12, 15, 6)]);
    let righe: Vec<String> = (1..=6).map(|o| riga_epw(12, 15, o, "0", &[])).collect();
    let g = giornale_con_meteo(&progetto, &righe, "solo-notte");
    for sezione in ["verifica_due_ombre", "verifica_cielo_aperto"] {
        let v = g[sezione].as_table().unwrap();
        assert_eq!(v["ore_verificate"].as_integer(), Some(0), "{sezione}");
        assert_eq!(v["bandiera"].as_bool(), Some(true), "{sezione}");
    }
    let due = g["verifica_due_ombre"].as_table().unwrap();
    assert!(
        numero(&due["frazione"]).is_nan(),
        "nessuna Ora, nessuna frazione"
    );
    assert!(g["verifica_cielo_aperto"].get("ora").is_none());

    // Sole Ore diurne: Tromsø il 21 giugno, il sole non tramonta.
    let g = giornale_di_tromso(6, 21, 1.0, "tromso-sole-di-mezzanotte");
    let v = g["verifica_notte_buia"].as_table().unwrap();
    assert_eq!(v["ore_verificate"].as_integer(), Some(0));
    assert_eq!(v["bandiera"].as_bool(), Some(true));
}

#[test]
fn un_ora_di_diffusa_alta_resta_fra_i_due_limiti() {
    // Column 16, diffuse horizontal radiation, 800 W/m² in Ora 12 only. The sky
    // a cell does not see is worth more than the 40 W/m² the check allowed up to
    // 0.5.0, and the flag was up; the limits follow the diffuse of the Ora.
    let esito = esegui_bastia_con_colonna("bastia-diffusa-alta", 24, 15, &[(12, "800")]);
    // The rest of the record brings 865 W/m² at most on open ground.
    let serie = &esito.campi.as_ref().unwrap().serie;
    assert!(
        serie.iter().any(|p| p.k_giu[12] > 1000.0),
        "la diffusa è entrata"
    );
    let tabella = rileggi(&esito.giornale);
    let v = tabella["verifica_cielo_aperto"].as_table().unwrap();
    assert_eq!(v["celle_ore_fuori"].as_integer(), Some(0));
    assert_eq!(v["bandiera"].as_bool(), Some(false));
}

/// The flag goes up in a Corsa too, and the Giornale names the first cell out,
/// with its own limits. No canopy of the Derivazione lets 60% of the direct
/// through: this one leaves its cells in the sun by the rule of the check, and
/// under a minimum that wants the direct whole.
#[test]
fn una_cella_fuori_dai_limiti_finisce_nel_giornale_coi_suoi_limiti() {
    let (dni, dhi, ghi) = (300.0, 200.0, 350.0);
    let mut progetto = progetto_di_prova(16, vec![periodo("estate", 7, 15, 13)]);
    progetto.scenari[0].alberi = vec![albero_di_prova("020027", (12.5, 12.5))];
    // Columns 14, 15 and 16: GHI, DNI and DHI.
    let righe: Vec<String> = (1..=24)
        .map(|ora| riga_epw(7, 15, ora, "0", &[(14, "350"), (15, "300"), (16, "200")]))
        .collect();
    let mut raster = ombra::derivazione::deriva(
        &progetto.griglia,
        &progetto.scenari[0],
        &progetto.periodi[0],
    )
    .unwrap();
    raster.strati_di_chioma[0].trasmissivita = 0.6;
    let esito = corsa::esegui(
        &tempdir_di_prova("cella-fuori-dai-limiti"),
        &progetto,
        &progetto.scenari[0],
        &progetto.periodi[0],
        &raster,
        Ok(&epw_da_righe(1.0, &righe)),
        &[],
        "prova",
    )
    .unwrap();
    assert_eq!(errore_di(&esito), None);

    let tabella = rileggi(&esito.giornale);
    let v = &tabella["verifica_cielo_aperto"];
    assert_eq!(v["bandiera"].as_bool(), Some(true), "{v}");
    let intervalli = tabella["ore"]["intervalli"].as_array().unwrap();
    let ora = intervalli.iter().position(|i| *i == v["ora"]).unwrap();
    let cella = [0, 1].map(|i| v["cella"][i].as_integer().unwrap() as usize);
    let svf = f64::from(esito.campi.unwrap().sky_view_factor.con_le_chiome[cella]);
    let h = altezza_del_sole(&tabella, &progetto.periodi[0], ora as f64 + 0.5);
    let diretta = dni * h.to_radians().sin();
    let minimo = diretta + ((svf - 0.3) * dhi - 30.0).max(0.0);
    let massimo = diretta + dhi + 0.2 * (1.0 - svf) * ghi;
    for (i, atteso) in [minimo, massimo].into_iter().enumerate() {
        let scritto = numero(&v["limiti_wm2"][i]);
        assert!((scritto - atteso).abs() < 1e-3, "{scritto}, non {atteso}");
    }
    assert!(
        numero(&v["k_giu_wm2"]) < minimo - numero(&v["tolleranza_wm2"]),
        "{v}"
    );
    // The etichetta of a Punto counts its cell the other way round.
    let nota = v["nota"].as_str().unwrap();
    assert!(nota.contains("`cella` è (riga, colonna)"), "{nota}");
}

// --- The sun on a rotated Griglia (ADR 0007) ----------------------------------

/// Side of the Griglia of [`estate_su_griglia_ruotata`], in cells of 1 m.
const LATO: usize = 25;

/// An Edificio: x min, y min, x max, y max and height, in metres.
type Blocco = (f64, f64, f64, f64, f32);

/// Two blocks that no turn and no mirror maps onto themselves.
const DUE_CORPI: [Blocco; 2] = [(8.0, 9.0, 12.0, 17.0, 12.0), (12.0, 9.0, 16.0, 11.0, 5.0)];

/// Centre of cell `k` in raster order, in metres on the axes of the Griglia.
fn centro_della_cella(k: usize) -> (f64, f64) {
    ((k % LATO) as f64 + 0.5, (LATO - 1 - k / LATO) as f64 + 0.5)
}

fn edifici_di(blocchi: &[Blocco]) -> Vec<Edificio> {
    blocchi
        .iter()
        .map(
            |&(x_min_m, y_min_m, x_max_m, y_max_m, altezza_m)| Edificio {
                altezza_m,
                provenienza: None,
                impronta: vec![Rettangolo {
                    x_min_m,
                    y_min_m,
                    x_max_m,
                    y_max_m,
                }],
            },
        )
        .collect()
}

/// The summer Periodo of Bastia on `edifici` alone, with the Griglia rotated by
/// `rotazione_gradi`: a Punto in every cell, so its series carry the shadow and
/// the K↓ of the whole field, in raster order.
fn estate_su_griglia_ruotata(
    edifici: &[Blocco],
    rotazione_gradi: f64,
    nome: &str,
) -> Vec<corsa::SerieDiPunto> {
    let mut progetto = progetto_di_prova(LATO, vec![periodo_di_bastia("estate")]);
    progetto.griglia.rotazione_gradi = rotazione_gradi;
    progetto.scenari[0].edifici = edifici_di(edifici);
    progetto.punti = (0..LATO * LATO)
        .map(|k| punto(k as u32 + 1, centro_della_cella(k)))
        .collect();
    let epw = ombra::meteo::Epw::leggi(&progetto.periodi[0].meteo).unwrap();
    esegui_su(&progetto, &epw, nome).campi.unwrap().serie
}

/// The cell-Ore of `a` with another shadow in `b`, and the largest gap of their
/// K↓, W/m². `in_b` gives the cell of `b` that stands for a cell of `a`.
fn differenze(
    a: &[corsa::SerieDiPunto],
    b: &[corsa::SerieDiPunto],
    in_b: impl Fn(usize, usize) -> (usize, usize),
) -> (usize, f64) {
    let mut ombre_diverse = 0;
    let mut scarti = Vec::new();
    for p in a {
        let (riga, colonna) = in_b(p.riga, p.colonna);
        let q = &b[riga * LATO + colonna];
        ombre_diverse += p
            .frazione_illuminata
            .iter()
            .zip(&q.frazione_illuminata)
            .filter(|(p, q)| p != q)
            .count();
        scarti.extend(p.k_giu.iter().zip(&q.k_giu).map(|(p, q)| (p - q).abs()));
    }
    // By total order, so a NaN is the largest gap and not a missing one.
    (
        ombre_diverse,
        scarti.into_iter().max_by(f64::total_cmp).unwrap(),
    )
}

/// With `y` pointing to true east, the noon shadow, which falls to true north,
/// goes to the west of the drawing. Without the subtraction it goes to the
/// north of the drawing, with the opposite sign to the east.
#[test]
fn con_la_griglia_a_90_gradi_l_ombra_di_mezzogiorno_va_a_ovest_nel_disegno() {
    let serie =
        estate_su_griglia_ruotata(&[(9.0, 10.0, 13.0, 13.0, 10.0)], 90.0, "griglia-a-90-torre");
    let ombra: Vec<(f64, f64)> = (0..LATO * LATO)
        .filter(|&k| serie[k].frazione_illuminata[12] < 0.5)
        .map(centro_della_cella)
        .collect();
    assert!(!ombra.is_empty(), "nessuna cella in ombra all'Ora 12");
    let quante = ombra.len() as f64;
    // From the centre of the tower to the centre of its shadow.
    let dx = ombra.iter().map(|(x, _)| x - 11.0).sum::<f64>() / quante;
    let dy = ombra.iter().map(|(_, y)| y - 11.5).sum::<f64>() / quante;
    assert!(
        dx < 0.0 && dx.abs() > 2.0 * dy.abs(),
        "l'ombra va verso ({dx:.1}, {dy:.1}), non a ovest"
    );
}

/// Rotating the Griglia by 90° is turning the model a quarter turn clockwise
/// on a Griglia that is not rotated: the point (x, y) goes to (y, N - x) and
/// the cell (riga, colonna) to (colonna, N - 1 - riga). The shadows come out
/// the same. K↓ does not quite, because the patches of the sky lie on the axes
/// of the Griglia and a quarter turn does not map them onto themselves.
#[test]
fn girare_la_griglia_o_girare_il_modello_da_gli_stessi_campi() {
    let n = LATO as f64;
    let girati = DUE_CORPI.map(|(x0, y0, x1, y1, h)| (y0, n - x1, y1, n - x0, h));
    let (ombre_diverse, scarto) = differenze(
        &estate_su_griglia_ruotata(&DUE_CORPI, 90.0, "griglia-a-90"),
        &estate_su_griglia_ruotata(&girati, 0.0, "modello-girato-di-90"),
        |riga, colonna| (colonna, LATO - 1 - riga),
    );
    assert_eq!(ombre_diverse, 0, "celle-Ora con un'altra ombra");
    // Measured on this model: 9.8 W/m² with everything right, 91.2 with the sky
    // left on true north, an error the shadows do not see. 30 stands between.
    assert!(scarto < 30.0, "K↓ si scosta fino a {scarto:.1} W/m²");
}

/// The test that notices an azimuth left outside 0 to 360: the axis a ray
/// advances along and the faces of the Muri in the sun are chosen by comparing
/// the azimuth with bounds within one turn
/// (`vendor/solweig/src/shadowing.rs:332-333` and `:577-605`).
#[test]
fn rotazioni_dello_stesso_angolo_danno_gli_stessi_campi() {
    // 360e15 is a whole number of turns, so large that the azimuth would come out
    // of it in steps of 64° if they were not taken off first.
    for rotazioni in [[21.0, -339.0, 381.0], [0.0, 360.0, 360e15]] {
        let campi: Vec<_> = rotazioni
            .iter()
            .map(|&r| estate_su_griglia_ruotata(&DUE_CORPI, r, &format!("griglia-a-{r}")))
            .collect();
        for (r, altri) in rotazioni.iter().zip(&campi).skip(1) {
            assert_eq!(
                differenze(&campi[0], altri, |riga, colonna| (riga, colonna)),
                (0, 0.0),
                "{} e {r} gradi sono lo stesso angolo",
                rotazioni[0]
            );
        }
    }
}

/// Every value above is a whole number of degrees: the fraction counts too, so
/// 21.25 gives the fields of neither whole number beside it.
#[test]
fn un_quarto_di_grado_di_rotazione_cambia_i_campi() {
    let [sotto, con_la_frazione, sopra] = [21.0, 21.25, 22.0]
        .map(|r| estate_su_griglia_ruotata(&DUE_CORPI, r, &format!("griglia-a-{r}-frazione")));
    for intero in [sotto, sopra] {
        assert_ne!(
            differenze(&intero, &con_la_frazione, |riga, colonna| (riga, colonna)),
            (0, 0.0)
        );
    }
}

/// The checks of the shadow read the azimuth in the Griglia too: they say the
/// same whether the Griglia or the model is turned. The tower throws its shadow
/// on the low roof north of it and the ridge shades on its own, so the checks go
/// through the roofs and through the pass on the terrain.
#[test]
fn le_verifiche_dell_ombra_dicono_lo_stesso_se_si_gira_la_griglia_o_il_modello() {
    const N: usize = 41;
    let n = N as f64;
    let edifici: [Blocco; 3] = [
        (18.0, 6.0, 22.0, 10.0, 18.0),
        (4.0, 10.0, 33.0, 30.0, 2.0),
        (26.0, 3.0, 30.0, 6.0, 5.0),
    ];
    let girati = edifici.map(|(x0, y0, x1, y1, h)| (y0, n - x1, y1, n - x0, h));
    // 15 m of terrain in the four easternmost columns, for the southern half.
    let cresta = |riga: usize, colonna: usize| {
        if colonna >= 37 && riga >= 20 {
            15.0
        } else {
            0.0
        }
    };
    let dritta = (0..N * N).map(|k| cresta(k / N, k % N)).collect();
    // The cell (riga, colonna) goes to (colonna, N - 1 - riga).
    let girata = (0..N * N).map(|k| cresta(N - 1 - k % N, k / N)).collect();
    let verifiche = |edifici: &[Blocco], terreno_m: Vec<f32>, rotazione_gradi: f64, nome: &str| {
        let mut progetto = progetto_di_prova(N, vec![periodo("estate", 7, 15, 24)]);
        progetto.griglia.rotazione_gradi = rotazione_gradi;
        progetto.scenari[0].terreno_m = terreno_m;
        progetto.scenari[0].edifici = edifici_di(edifici);
        let (_, rapporto) = scrivi_ed_esegui(nome, &progetto);
        let tabella = rileggi(&rapporto.corse[0].giornale);
        [
            "verifica_ombra",
            "verifica_lunghezza_ombra",
            "verifica_motore",
        ]
        .map(|sezione| {
            let v = tabella[sezione].clone();
            // Each looked at some pair, and found nothing over its threshold.
            assert!(v["coppie_verificate"].as_integer() > Some(0), "{nome}: {v}");
            assert_eq!(v["bandiera"].as_bool(), Some(false), "{nome}: {v}");
            v
        })
    };
    assert_eq!(
        verifiche(&edifici, dritta, 90.0, "verifiche-griglia-a-90"),
        verifiche(&girati, girata, 0.0, "verifiche-modello-girato")
    );
}
