mod comune;

use ombra::dominio::*;
use ombra::lingua::{INGLESE, ITALIANO};
use ombra::progetto::{self, Fuori, Parte, ProgettoError};

fn progetto_di_prova() -> Progetto {
    Progetto {
        nome: "bastia".into(),
        griglia: Griglia {
            nx: 50,
            ny: 50,
            passo_m: 1.0,
            crs: "EPSG:4326".into(),
            origine: (12.56, 43.07),
            rotazione_gradi: 21.0,
        },
        punti: vec![PuntoDiOsservazione {
            id: 1,
            posizione_m: (14.5, 14.5),
            etichetta: "corte".into(),
        }],
        scenari: vec![Scenario {
            nome: "stato-di-fatto".into(),
            derivato_da: None,
            terreno_m: vec![0.0; 2500],
            provenienza: Provenienza {
                origine: "LAB1.INX".into(),
                altezza: FonteAltezza::Predefinito,
            },
            edifici: vec![Edificio {
                altezza_m: 6.0,
                provenienza: Some(Provenienza {
                    origine: "rilievo di laboratorio".into(),
                    altezza: FonteAltezza::Rilievo,
                }),
                impronta: vec![
                    Rettangolo {
                        x_min_m: 10.0,
                        y_min_m: 39.0,
                        x_max_m: 11.0,
                        y_max_m: 40.0,
                    },
                    Rettangolo {
                        x_min_m: 11.0,
                        y_min_m: 39.0,
                        x_max_m: 12.0,
                        y_max_m: 40.0,
                    },
                ],
            }],
            alberi: vec![Albero {
                posizione_m: (4.5, 44.5),
                specie: "020027".into(),
                altezza_m: 12.0,
                frazione_tronco: 0.25,
                provenienza: None,
            }],
            superfici: vec![Superficie {
                tipo: TipoSuperficie::Erba,
                impronta: vec![Rettangolo {
                    x_min_m: 0.0,
                    y_min_m: 49.0,
                    x_max_m: 1.0,
                    y_max_m: 50.0,
                }],
            }],
        }],
        periodi: vec![Periodo {
            nome: "luglio-2021".into(),
            meteo: "ITA_Perugia.161810_IGDG.epw".into(),
            inizio: Data {
                anno: 2021,
                mese: 7,
                giorno: 15,
            },
            ore: 48,
            direzione_vento_gradi: Some(45.0),
        }],
        scelte: ScelteDiProgetto::default(),
        verifiche: VerificheDiProgetto::default(),
    }
}

#[test]
fn a_project_survives_a_write_and_read_round_trip() {
    let dir = tempdir_di_prova("round-trip");
    let atteso = progetto_di_prova();
    progetto::scrivi(&dir, &atteso).expect("scrittura");
    let letto = progetto::leggi(&dir).expect("rilettura");
    assert_eq!(letto, atteso);
}

/// Dove finiscono i file su disco, che il round-trip non fissa perché `leggi`
/// costruisce i percorsi con lo stesso join di `scrivi`: se cambiassero
/// entrambi, il round-trip resterebbe verde e la cartella non sarebbe più
/// quella documentata. Questo test la guarda dall'esterno.
#[test]
fn each_scenario_and_period_lands_in_its_own_file_under_the_project_directory() {
    let dir = tempdir_di_prova("posizione-dei-file");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    for percorso in [
        dir.join("progetto.toml"),
        dir.join("scenari/stato-di-fatto.toml"),
        dir.join("periodi/luglio-2021.toml"),
    ] {
        assert!(percorso.is_file(), "manca {}", percorso.display());
    }
    for (sotto, attesi) in [("scenari", 1), ("periodi", 1)] {
        let quanti = std::fs::read_dir(dir.join(sotto)).unwrap().count();
        assert_eq!(quanti, attesi, "file di troppo in {sotto}/");
    }
}

/// Il modulo dice che questi file si leggono a mano, e un file di Scenario porta
/// un valore di terreno per cella.
#[test]
fn a_scenario_file_does_not_spend_a_line_on_every_terrain_value() {
    let dir = tempdir_di_prova("terreno-compatto");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    let testo = std::fs::read_to_string(dir.join("scenari/stato-di-fatto.toml")).unwrap();
    let righe = testo.lines().count();
    assert!(righe < 100, "{righe} righe per 2500 valori di terreno");
}

/// serde carries a text out of the reader and not a value: the language of this
/// one error is chosen on the text.
#[test]
fn a_terrain_over_the_limit_is_refused_in_the_language_asked_for() {
    let dir = tempdir_di_prova("terreno-oltre-il-limite");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    let file = dir.join("scenari/stato-di-fatto.toml");
    let testo = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, testo.replacen("2500", "99999999", 1)).unwrap();

    let err = progetto::leggi(&dir).expect_err("deve fallire");
    let (it, en) = (err.messaggio(&ITALIANO), err.messaggio(&INGLESE));
    assert!(it.contains("il terreno supera 10000000 celle"), "{it}");
    let atteso = "the terrain has more than 10000000 cells";
    assert!(en.contains(atteso), "{en}");
    assert!(!en.contains("il terreno"), "{en}");
}

/// Il terreno è scritto bene e accorciato a mano dopo: la rilettura è il solo
/// punto in cui il Progetto può accorgersene.
#[test]
fn a_terrain_of_the_wrong_length_is_caught_when_the_scenario_is_read_back() {
    let dir = tempdir_di_prova("terreno-corto-in-lettura");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    let mut scenario = progetto_di_prova().scenari.remove(0);
    scenario.terreno_m.truncate(3);
    std::fs::write(
        dir.join("scenari/stato-di-fatto.toml"),
        toml::to_string(&scenario).unwrap(),
    )
    .unwrap();
    let err = progetto::leggi(&dir).expect_err("deve fallire");
    let messaggio = err.to_string();
    assert!(
        messaggio.contains("2500") && messaggio.contains('3'),
        "il messaggio deve riportare attese e trovate: {messaggio}"
    );
}

#[test]
fn an_io_error_halfway_through_a_write_leaves_no_manifest_behind() {
    let dir = tempdir_di_prova("scrittura-interrotta");
    std::fs::create_dir_all(dir.join("scenari/stato-di-fatto.toml")).unwrap();
    let err = progetto::scrivi(&dir, &progetto_di_prova()).expect_err("deve fallire");
    assert!(
        matches!(err, progetto::ProgettoError::Io { .. }),
        "variante: {err:?}"
    );
    assert!(
        !dir.join("progetto.toml").exists(),
        "un manifesto che nomina file assenti è peggio di nessun manifesto"
    );
}

/// Un Progetto è un archivio che gli utenti si scambiano: un collegamento al
/// suo interno fa scrivere o leggere altrove, e nessuno lo vede nel manifesto.
#[test]
fn a_scenario_directory_that_is_a_symlink_is_refused_on_write() {
    scenari_altrove_si_rifiutano("scenari-collegati", comune::collega_cartella);
}

/// A junction leads elsewhere as a symbolic link does, and on Windows anyone
/// can create one.
#[cfg(windows)]
#[test]
fn a_scenario_directory_that_is_a_junction_is_refused_on_write() {
    scenari_altrove_si_rifiutano("scenari-con-giunzione", comune::crea_giunzione);
}

fn scenari_altrove_si_rifiutano(nome: &str, collega: fn(&std::path::Path, &std::path::Path)) {
    let dir = tempdir_di_prova(nome);
    std::fs::create_dir_all(dir.join("altrove")).unwrap();
    collega(&dir.join("altrove"), &dir.join("scenari"));
    let err = progetto::scrivi(&dir, &progetto_di_prova()).expect_err("deve fallire");
    assert!(
        matches!(err, progetto::ProgettoError::Collegamento(_)),
        "variante: {err:?}"
    );
    assert!(
        !dir.join("altrove/stato-di-fatto.toml").exists(),
        "nessuna scrittura attraverso il collegamento"
    );
}

#[test]
fn a_scenario_file_that_is_a_symlink_is_refused_on_write() {
    let dir = tempdir_di_prova("scenario-collegato");
    std::fs::create_dir_all(dir.join("scenari")).unwrap();
    std::fs::write(dir.join("fuori.toml"), "").unwrap();
    comune::collega_file(
        &dir.join("fuori.toml"),
        &dir.join("scenari/stato-di-fatto.toml"),
    );
    let err = progetto::scrivi(&dir, &progetto_di_prova()).expect_err("deve fallire");
    assert!(
        matches!(err, progetto::ProgettoError::Collegamento(_)),
        "variante: {err:?}"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("fuori.toml")).unwrap(),
        "",
        "nessuna scrittura attraverso il collegamento"
    );
}

#[test]
fn a_scenario_file_that_is_a_symlink_is_refused_on_read() {
    let dir = tempdir_di_prova("scenario-collegato-in-lettura");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    let vero = dir.join("scenari/stato-di-fatto.toml");
    std::fs::rename(&vero, dir.join("fuori.toml")).unwrap();
    comune::collega_file(&dir.join("fuori.toml"), &vero);
    let err = progetto::leggi(&dir).expect_err("deve fallire");
    assert!(
        matches!(err, progetto::ProgettoError::Collegamento(_)),
        "variante: {err:?}"
    );
}

/// A Corsa goes back to the files by the `nome` written inside them. One that is
/// not in the manifest would lead it to a file that `leggi` never checked, a link
/// for instance, and the Giornale would attest that one.
#[test]
fn a_file_that_gives_itself_another_name_is_refused_on_read() {
    for (sotto, nome, altro) in [
        ("scenari", "stato-di-fatto", "esca"),
        ("periodi", "luglio-2021", "esca"),
        // Only the case differs: another file, on a case-sensitive disk.
        ("scenari", "stato-di-fatto", "Stato-di-fatto"),
        ("periodi", "luglio-2021", "Luglio-2021"),
    ] {
        let dir = tempdir_di_prova(&format!("nome-{altro}-in-{sotto}"));
        progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
        let file = dir.join(sotto).join(format!("{nome}.toml"));
        let testo = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, testo.replacen(nome, altro, 1)).unwrap();
        let err = progetto::leggi(&dir).expect_err("deve fallire");
        assert!(
            matches!(&err, ProgettoError::NomeDiverso { percorso, manifesto, scritto }
                if *percorso == file && manifesto == nome && scritto == altro),
            "{sotto}, {altro}: {err:?}"
        );
    }
}

/// `lstat` can fail on a link that a write goes through: a failure does not say
/// that there is no link.
#[cfg(target_os = "macos")]
#[test]
fn a_symlink_whose_attributes_cannot_be_read_is_refused_on_write() {
    let dir = tempdir_di_prova("scenari-collegati-illeggibili");
    let fuori = dir.join("altrove/stato-di-fatto.toml");
    std::fs::create_dir(dir.join("altrove")).unwrap();
    std::fs::write(&fuori, "di un altro").unwrap();
    comune::collega_cartella(&dir.join("altrove"), &dir.join("scenari"));
    comune::nega_gli_attributi(&dir.join("scenari"));
    let esito = progetto::scrivi(&dir, &progetto_di_prova());
    // Left there, it would stop `git worktree remove`.
    std::fs::remove_file(dir.join("scenari")).unwrap();
    assert_eq!(
        std::fs::read_to_string(&fuori).unwrap(),
        "di un altro",
        "nessuna scrittura attraverso il collegamento"
    );
    assert!(
        matches!(&esito, Err(ProgettoError::Io { percorso, causa })
            if *percorso == dir.join("scenari")
                && causa.kind() == std::io::ErrorKind::PermissionDenied),
        "variante: {esito:?}"
    );
}

/// `lstat` shows a hard link as a regular file, and emptying a file empties it
/// under all its names.
#[test]
fn a_file_hard_linked_into_the_project_keeps_its_content_on_write() {
    let dir = tempdir_di_prova("file-con-hard-link");
    std::fs::create_dir(dir.join("scenari")).unwrap();
    std::fs::create_dir(dir.join("periodi")).unwrap();
    let legati = [
        ("manifesto", "progetto.toml"),
        ("scenario", "scenari/stato-di-fatto.toml"),
        ("periodo", "periodi/luglio-2021.toml"),
    ];
    for (fuori, file) in legati {
        std::fs::write(dir.join(fuori), "di un altro").unwrap();
        std::fs::hard_link(dir.join(fuori), dir.join(file)).unwrap();
    }
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    for (fuori, file) in legati {
        assert_eq!(
            std::fs::read_to_string(dir.join(fuori)).unwrap(),
            "di un altro",
            "{file}: la scrittura è uscita dal Progetto"
        );
    }
    assert_eq!(progetto::leggi(&dir).unwrap(), progetto_di_prova());
}

/// A read-only file can be removed all the same: putting another in its place
/// has to refuse what a write into it would.
#[test]
fn a_read_only_file_is_refused_on_write_and_keeps_its_content() {
    let dir = tempdir_di_prova("file-di-sola-lettura");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    let file = dir.join("progetto.toml");
    let permessi = std::fs::metadata(&file).unwrap().permissions();
    let mut sola_lettura = permessi.clone();
    sola_lettura.set_readonly(true);
    std::fs::set_permissions(&file, sola_lettura).unwrap();
    let scrivibile = std::fs::OpenOptions::new().write(true).open(&file).is_ok();
    let mut p = progetto_di_prova();
    p.nome = "bastia-riletta".into();
    let esito = progetto::scrivi(&dir, &p);
    std::fs::set_permissions(&file, permessi).unwrap();
    if scrivibile {
        // Root writes into a read-only file: there is nothing to prove.
        return;
    }
    assert!(
        matches!(&esito, Err(ProgettoError::Io { percorso, causa })
            if *percorso == file && causa.kind() == std::io::ErrorKind::PermissionDenied),
        "variante: {esito:?}"
    );
    assert_eq!(progetto::leggi(&dir).unwrap(), progetto_di_prova());
}

/// The new file is created beside the old one, which has to stay as it is when
/// that fails. The error names the new one too: with the old there is nothing wrong.
#[test]
fn a_file_keeps_its_content_when_the_new_one_cannot_be_created() {
    let dir = tempdir_di_prova("file-nuovo-che-non-nasce");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    // The name the new file has until it takes the one of the old.
    let occupato = dir.join(format!("ombra-{}.tmp", std::process::id()));
    std::fs::write(&occupato, "").unwrap();
    let mut p = progetto_di_prova();
    p.nome = "bastia-riletta".into();
    let esito = progetto::scrivi(&dir, &p);
    assert!(
        matches!(&esito, Err(ProgettoError::Io { percorso, causa })
            if *percorso == dir.join("progetto.toml")
                && causa.kind() == std::io::ErrorKind::AlreadyExists
                && causa.to_string().contains(&occupato.display().to_string())),
        "variante: {esito:?}"
    );
    assert_eq!(progetto::leggi(&dir).unwrap(), progetto_di_prova());
}

/// The same when the new file is there and cannot take the name of the old one:
/// it must not stay behind either.
#[cfg(target_os = "macos")]
#[test]
fn a_file_keeps_its_content_when_the_new_one_cannot_take_its_name() {
    let dir = tempdir_di_prova("file-vecchio-che-non-si-toglie");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    let file = dir.join("scenari/stato-di-fatto.toml");
    comune::cambia_i_diritti(&["+a", "everyone deny delete"], &file);
    let mut p = progetto_di_prova();
    p.scenari[0].alberi.clear();
    let esito = progetto::scrivi(&dir, &p);
    // Left there, it would stop whoever deletes the folder.
    comune::cambia_i_diritti(&["-N"], &file);
    assert!(
        matches!(&esito, Err(ProgettoError::Io { percorso, causa })
            if *percorso == file
                && causa.kind() == std::io::ErrorKind::PermissionDenied
                // The new file is gone by now, and only the old one was in the way.
                && !causa.to_string().contains("ombra-")),
        "variante: {esito:?}"
    );
    assert_eq!(progetto::leggi(&dir).unwrap(), progetto_di_prova());
    assert_eq!(std::fs::read_dir(dir.join("scenari")).unwrap().count(), 1);
}

#[test]
fn writing_over_an_existing_project_stays_possible() {
    let dir = tempdir_di_prova("sovrascrittura");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    let mut p = progetto_di_prova();
    p.nome = "bastia-riletta".into();
    progetto::scrivi(&dir, &p).expect("un Progetto esistente si sovrascrive");
    assert_eq!(progetto::leggi(&dir).unwrap(), p);
}

#[test]
fn a_project_directory_without_its_manifest_names_the_missing_file() {
    let dir = tempdir_di_prova("senza-manifesto");
    let err = progetto::leggi(&dir).expect_err("deve fallire");
    assert!(
        err.to_string().contains("progetto.toml"),
        "messaggio: {err}"
    );
}

#[test]
fn a_scenario_referenced_by_the_manifest_but_absent_on_disk_is_named() {
    let dir = tempdir_di_prova("scenario-mancante");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    std::fs::remove_file(dir.join("scenari/stato-di-fatto.toml")).unwrap();
    let err = progetto::leggi(&dir).expect_err("deve fallire");
    assert!(
        err.to_string().contains("stato-di-fatto"),
        "messaggio: {err}"
    );
}

#[test]
fn a_grid_with_no_cells_is_rejected_rather_than_written() {
    let dir = tempdir_di_prova("griglia-vuota");
    let mut p = progetto_di_prova();
    p.griglia.nx = 0;
    let err = progetto::scrivi(&dir, &p).expect_err("deve fallire");
    assert!(err.to_string().contains("griglia"), "messaggio: {err}");
    assert!(
        !dir.join("progetto.toml").exists(),
        "una griglia rifiutata non deve lasciare un manifesto su disco"
    );
}

#[test]
fn un_lato_di_una_cella_si_rifiuta() {
    let vuoto = |nx: usize, ny: usize| {
        let mut p = progetto_di_prova();
        p.griglia.nx = nx;
        p.griglia.ny = ny;
        p.punti.clear();
        let scenario = &mut p.scenari[0];
        scenario.terreno_m = vec![0.0; nx * ny];
        scenario.edifici.clear();
        scenario.alberi.clear();
        scenario.superfici.clear();
        p
    };
    for (nx, ny) in [(1, 30), (30, 1)] {
        let dir = tempdir_di_prova("lato-di-una-cella");
        let Err(err) = progetto::scrivi(&dir, &vuoto(nx, ny)) else {
            panic!("{nx} × {ny} celle accettate");
        };
        assert!(
            err.to_string().contains("nx e ny devono essere almeno 2"),
            "{nx} × {ny}: {err}"
        );
    }
    let dir = tempdir_di_prova("lato-di-due-celle");
    let p = vuoto(2, 30);
    progetto::scrivi(&dir, &p).unwrap();
    assert_eq!(progetto::leggi(&dir).unwrap(), p);

    // A Progetto edited by hand meets only `leggi`.
    ritocca_il_manifesto(&dir, |t| t["griglia"]["nx"] = toml::Value::Integer(1));
    let err = progetto::leggi(&dir).expect_err("deve fallire");
    assert!(
        err.to_string().contains("nx e ny devono essere almeno 2"),
        "letto da disco: {err}"
    );
}

#[test]
fn a_grid_with_more_cells_than_usize_can_count_is_rejected() {
    let dir = tempdir_di_prova("griglia-traboccante");
    let mut p = progetto_di_prova();
    p.griglia.nx = 1 << 32;
    p.griglia.ny = 1 << 32;
    let err = progetto::scrivi(&dir, &p).expect_err("deve fallire");
    assert!(
        matches!(err, progetto::ProgettoError::Griglia(_)),
        "variante: {err:?}"
    );
}

#[test]
fn a_grid_step_under_ten_centimetres_or_not_a_finite_number_is_rejected() {
    // A step of zero makes every footprint cover the whole Griglia and every
    // tree fall outside it, silently; a negative one covers nothing at all. A
    // tiny one asks the Motore for more memory than any machine has.
    let impossibili = [0.0, -1.0, f64::INFINITY, f64::NAN, 1e-30, 0.099];
    for (i, passo) in impossibili.into_iter().enumerate() {
        let dir = tempdir_di_prova(&format!("passo-impossibile-{i}"));
        let mut p = progetto_di_prova();
        p.griglia.passo_m = passo;
        let err = progetto::scrivi(&dir, &p).expect_err("deve fallire");
        assert!(
            matches!(err, progetto::ProgettoError::Griglia(_)),
            "passo {passo}: variante {err:?}"
        );
        assert!(
            !dir.join("progetto.toml").exists(),
            "un passo rifiutato non deve lasciare un manifesto su disco"
        );
    }

    let dir = tempdir_di_prova("passo-minimo");
    let mut p = progetto_di_prova();
    (p.griglia.nx, p.griglia.ny, p.griglia.passo_m) = (500, 500, 0.1);
    p.scenari[0].terreno_m = vec![0.0; 250_000];
    progetto::scrivi(&dir, &p).expect("0,1 m è il minimo, e passa");
}

/// `[verifica]` in place of `[verifiche]` used to leave the default threshold in
/// place, and nothing said so.
#[test]
fn un_nome_che_ombra_non_conosce_ferma_la_lettura_e_ha_la_sua_riga() {
    let dir = tempdir_di_prova("nome-sconosciuto");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    // The line under which the extra one goes: at least one for every struct the
    // files fill.
    for (file, sotto) in [
        ("progetto.toml", "nome = "),
        ("progetto.toml", "[griglia]"),
        ("progetto.toml", "[[punti]]"),
        ("progetto.toml", "[scelte]"),
        ("progetto.toml", "[verifiche]"),
        ("scenari/stato-di-fatto.toml", "nome = "),
        ("scenari/stato-di-fatto.toml", "[provenienza]"),
        ("scenari/stato-di-fatto.toml", "[[edifici]]"),
        ("scenari/stato-di-fatto.toml", "[edifici.provenienza]"),
        ("scenari/stato-di-fatto.toml", "[[edifici.impronta]]"),
        ("scenari/stato-di-fatto.toml", "[[alberi]]"),
        ("scenari/stato-di-fatto.toml", "[[superfici]]"),
        ("scenari/stato-di-fatto.toml", "[[superfici.impronta]]"),
        ("periodi/luglio-2021.toml", "nome = "),
        ("periodi/luglio-2021.toml", "[inizio]"),
    ] {
        let percorso = dir.join(file);
        let intatto = std::fs::read_to_string(&percorso).unwrap();
        let mut righe: Vec<&str> = intatto.lines().collect();
        let dove = righe.iter().position(|r| r.starts_with(sotto));
        let dove = dove.unwrap_or_else(|| panic!("{file} non ha «{sotto}»")) + 1;

        righe.insert(dove, "# nota = 1");
        std::fs::write(&percorso, righe.join("\n")).unwrap();
        assert!(
            progetto::leggi(&dir).is_ok(),
            "{file}, {sotto}: un commento passa"
        );

        righe[dove] = "nota = 1";
        std::fs::write(&percorso, righe.join("\n")).unwrap();
        let errore = progetto::leggi(&dir).expect_err("deve fallire");
        let ProgettoError::Sintassi {
            percorso: detto,
            causa,
        } = &errore
        else {
            panic!("{file}, {sotto}: {errore:?}");
        };
        assert_eq!(*detto, percorso, "{sotto}");
        for pezzo in ["unknown field `nota`", &format!("line {},", dove + 1)] {
            assert!(causa.contains(pezzo), "{file}, {sotto}: {causa}");
        }
        std::fs::write(&percorso, intatto).unwrap();
    }
}

#[test]
fn una_rotazione_che_non_e_un_numero_finito_si_rifiuta() {
    // TOML has `nan` and `inf`, so a manifest written by hand can carry one.
    for rotazione in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let dir = tempdir_di_prova("rotazione-rifiutata");
        let mut p = progetto_di_prova();
        p.griglia.rotazione_gradi = rotazione;
        let err = progetto::scrivi(&dir, &p).unwrap_err();
        assert!(
            matches!(err, progetto::ProgettoError::Griglia(_)),
            "scrivi, {rotazione}: {err:?}"
        );

        progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
        ritocca_il_manifesto(&dir, |t| {
            t["griglia"]["rotazione_gradi"] = toml::Value::Float(rotazione);
        });
        let err = progetto::leggi(&dir).unwrap_err();
        assert!(
            matches!(err, progetto::ProgettoError::Griglia(_)),
            "leggi, {rotazione}: {err:?}"
        );
    }
    // Every finite number is a rotation: negative, or past a whole turn.
    for rotazione in [-21.0, 381.0] {
        let dir = tempdir_di_prova("rotazione-ammessa");
        let mut p = progetto_di_prova();
        p.griglia.rotazione_gradi = rotazione;
        progetto::scrivi(&dir, &p).unwrap();
        assert_eq!(progetto::leggi(&dir).unwrap(), p);
    }
}

#[test]
fn a_terrain_that_does_not_match_the_grid_is_rejected() {
    let dir = tempdir_di_prova("terreno-corto");
    let mut p = progetto_di_prova();
    p.scenari[0].terreno_m.truncate(10);
    let err = progetto::scrivi(&dir, &p).expect_err("deve fallire");
    assert!(
        err.to_string().contains("2500") && err.to_string().contains("10"),
        "il messaggio deve riportare attese e trovate: {err}"
    );
}

#[test]
fn reading_a_directory_that_does_not_exist_names_the_path() {
    let dir = tempdir_di_prova("cartella-assente").join("mai-creata");
    let err = progetto::leggi(&dir).expect_err("deve fallire");
    assert!(
        err.to_string().contains("mai-creata") && err.to_string().contains("progetto.toml"),
        "messaggio: {err}"
    );
}

#[test]
fn a_truncated_manifest_names_the_file_and_the_cause() {
    let dir = tempdir_di_prova("manifesto-troncato");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    let testo = std::fs::read_to_string(dir.join("progetto.toml")).unwrap();
    std::fs::write(dir.join("progetto.toml"), &testo[..testo.len() / 3]).unwrap();
    let err = progetto::leggi(&dir).expect_err("deve fallire");
    assert!(
        matches!(err, progetto::ProgettoError::Sintassi { .. }),
        "variante: {err:?}"
    );
    assert!(
        err.to_string().contains("progetto.toml"),
        "messaggio: {err}"
    );
}

#[test]
fn a_footprint_that_leaves_the_grid_is_rejected_and_says_whose_it_is() {
    let dir = tempdir_di_prova("impronta-fuori");
    let mut edificio = progetto_di_prova();
    edificio.scenari[0].edifici[0].impronta[0].x_max_m = 60.0;
    let mut superficie = progetto_di_prova();
    superficie.scenari[0].superfici[0].impronta[0].y_max_m = 60.0;
    for (p, parte) in [(edificio, Parte::Edificio), (superficie, Parte::Superficie)] {
        let err = progetto::scrivi(&dir, &p).expect_err("deve fallire");
        assert!(
            matches!(&err, ProgettoError::FuoriGriglia(Fuori::Impronta { di, .. }) if *di == parte),
            "{parte:?}: variante {err:?}"
        );
    }
}

#[test]
fn a_tree_planted_outside_the_grid_is_rejected() {
    let dir = tempdir_di_prova("albero-fuori");
    let mut p = progetto_di_prova();
    p.scenari[0].alberi[0].posizione_m = (-1.0, 44.5);
    let err = progetto::scrivi(&dir, &p).expect_err("deve fallire");
    assert!(
        matches!(err, ProgettoError::FuoriGriglia(Fuori::Albero { .. })),
        "variante: {err:?}"
    );
}

#[test]
fn an_observation_point_outside_the_grid_is_rejected() {
    let dir = tempdir_di_prova("punto-fuori");
    let mut p = progetto_di_prova();
    p.punti[0].posizione_m = (14.5, 50.5);
    let err = progetto::scrivi(&dir, &p).expect_err("deve fallire");
    assert!(
        matches!(err, ProgettoError::FuoriGriglia(Fuori::Punto(1))),
        "variante: {err:?}"
    );
}

#[test]
fn a_scenario_name_that_climbs_out_of_the_project_directory_is_rejected() {
    let dir = tempdir_di_prova("nome-in-fuga");
    let mut p = progetto_di_prova();
    p.scenari[0].nome = "../../fuga".into();
    let err = progetto::scrivi(&dir, &p).expect_err("deve fallire");
    assert!(err.to_string().contains("../../fuga"), "messaggio: {err}");
    assert!(
        !dir.parent().unwrap().join("fuga.toml").exists(),
        "nessuna scrittura fuori dalla cartella del Progetto"
    );
}

#[test]
fn a_scenario_name_that_is_not_a_plain_file_name_is_rejected() {
    for nome in [
        "C:evil",
        r"\\server\share",
        "CON",
        "nul",
        "com1",
        "LPT9",
        "aux.toml",
        "prn.txt",
    ] {
        let dir = tempdir_di_prova("nome-non-semplice");
        let mut p = progetto_di_prova();
        p.scenari[0].nome = nome.into();
        let err = progetto::scrivi(&dir, &p)
            .err()
            .unwrap_or_else(|| panic!("«{nome}» deve fallire"));
        assert!(
            matches!(err, progetto::ProgettoError::Nome(_)),
            "«{nome}»: {err:?}"
        );
        assert!(
            !dir.join("scenari").exists(),
            "«{nome}» non deve lasciare nulla su disco"
        );
    }
}

#[test]
fn a_scenario_name_that_is_empty_or_padded_or_all_dots_is_rejected() {
    for nome in [
        "",
        ".",
        "..",
        "...",
        "con spazio",
        "spazio finale ",
        "finale.",
    ] {
        let dir = tempdir_di_prova("nome-degenere");
        let mut p = progetto_di_prova();
        p.scenari[0].nome = nome.into();
        let err = progetto::scrivi(&dir, &p)
            .err()
            .unwrap_or_else(|| panic!("«{nome}» deve fallire"));
        assert!(
            matches!(err, progetto::ProgettoError::Nome(_)),
            "«{nome}»: {err:?}"
        );
    }
}

#[test]
fn two_scenario_names_differing_only_in_case_are_rejected_rather_than_overwriting() {
    let dir = tempdir_di_prova("scenari-omonimi");
    let mut p = progetto_di_prova();
    let mut copia = p.scenari[0].clone();
    copia.nome = "Stato-Di-Fatto".into();
    p.scenari.push(copia);
    let err = progetto::scrivi(&dir, &p).expect_err("deve fallire");
    assert!(
        matches!(err, progetto::ProgettoError::NomeDuplicato(_)),
        "variante: {err:?}"
    );
    assert!(
        !dir.join("scenari").exists(),
        "nessuna sovrascrittura silenziosa"
    );
}

#[test]
fn two_periods_with_the_same_name_are_rejected() {
    let dir = tempdir_di_prova("periodi-omonimi");
    let mut p = progetto_di_prova();
    let copia = p.periodi[0].clone();
    p.periodi.push(copia);
    let err = progetto::scrivi(&dir, &p).expect_err("deve fallire");
    assert!(
        matches!(err, progetto::ProgettoError::NomeDuplicato(_)),
        "variante: {err:?}"
    );
}

#[test]
fn a_period_name_with_a_path_separator_is_rejected() {
    let dir = tempdir_di_prova("periodo-con-separatore");
    let mut p = progetto_di_prova();
    p.periodi[0].nome = "luglio/2021".into();
    let err = progetto::scrivi(&dir, &p).expect_err("deve fallire");
    assert!(err.to_string().contains("luglio/2021"), "messaggio: {err}");
}

#[test]
fn a_manifest_naming_a_scenario_outside_the_project_is_rejected_before_opening_it() {
    let dir = tempdir_di_prova("manifesto-in-fuga");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    let testo = std::fs::read_to_string(dir.join("progetto.toml")).unwrap();
    std::fs::write(
        dir.join("progetto.toml"),
        testo.replace("stato-di-fatto", "../../fuga"),
    )
    .unwrap();
    let err = progetto::leggi(&dir).expect_err("deve fallire");
    assert!(
        matches!(err, progetto::ProgettoError::Nome(_)),
        "variante: {err:?}"
    );
}

/// Un Progetto appena creato non ha ancora Scenari né Periodi, e non è un errore.
#[test]
fn a_project_with_no_scenarios_and_no_periods_round_trips() {
    let dir = tempdir_di_prova("progetto-vuoto");
    let atteso = Progetto {
        scenari: vec![],
        periodi: vec![],
        ..progetto_di_prova()
    };
    progetto::scrivi(&dir, &atteso).expect("scrittura");
    assert_eq!(progetto::leggi(&dir).expect("rilettura"), atteso);
}

#[test]
fn day_of_the_year_counts_the_leap_day() {
    let ordinario = Data {
        anno: 2021,
        mese: 7,
        giorno: 15,
    };
    assert_eq!(ordinario.giorno_dell_anno(), Some(196));
    let bisestile = Data {
        anno: 2020,
        mese: 3,
        giorno: 1,
    };
    assert_eq!(bisestile.giorno_dell_anno(), Some(61));
}

#[test]
fn a_month_outside_the_calendar_yields_no_day_of_the_year() {
    for mese in [0, 13] {
        let data = Data {
            anno: 2021,
            mese,
            giorno: 1,
        };
        assert_eq!(data.giorno_dell_anno(), None, "mese {mese}");
    }
}

#[test]
fn a_day_the_month_does_not_have_yields_no_day_of_the_year() {
    for (mese, giorno) in [(4, 31), (2, 29), (1, 0), (12, u32::MAX)] {
        let data = Data {
            anno: 2021,
            mese,
            giorno,
        };
        assert_eq!(data.giorno_dell_anno(), None, "{mese}/{giorno}");
    }
}

/// La regola secolare: divisibile per 100 non basta, serve anche per 400.
#[test]
fn the_twenty_ninth_of_february_follows_the_century_rule() {
    let feb29 = |anno| {
        Data {
            anno,
            mese: 2,
            giorno: 29,
        }
        .giorno_dell_anno()
    };
    assert_eq!(feb29(2000), Some(60));
    assert_eq!(feb29(2024), Some(60));
    assert_eq!(feb29(1900), None);
    assert_eq!(feb29(2100), None);
}

/// Una cartella pulita sotto `target/`, così i test non lasciano nulla in giro
/// e non serve una dipendenza per i file temporanei.
fn tempdir_di_prova(nome: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(nome);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A Progetto that must not reach disk, and must name the reason.
fn una_quota_non_finita_e_rifiutata(nome: &str, p: Progetto, parte: Parte) {
    let dir = tempdir_di_prova(nome);
    let err = progetto::scrivi(&dir, &p).expect_err("deve fallire");
    assert!(
        matches!(err, ProgettoError::NonFinito { di, .. } if di == parte),
        "{nome}: variante {err:?}"
    );
    assert!(
        !dir.join("progetto.toml").exists(),
        "{nome}: un Progetto rifiutato non lascia un manifesto su disco"
    );
}

#[test]
fn a_height_that_is_not_a_number_is_rejected() {
    // A NaN or an infinity in the surface model is the quietest failure the
    // program has: relief becomes infinite or undefined, the Motore's guard is
    // false on the first pass, the ray march never starts, and every cell comes
    // back in full sun with nothing written anywhere to say so.
    let mut terreno_nan = progetto_di_prova();
    terreno_nan.scenari[0].terreno_m[7] = f32::NAN;
    una_quota_non_finita_e_rifiutata("terreno-nan", terreno_nan, Parte::Terreno);

    let mut terreno_inf = progetto_di_prova();
    terreno_inf.scenari[0].terreno_m[7] = f32::INFINITY;
    una_quota_non_finita_e_rifiutata("terreno-inf", terreno_inf, Parte::Terreno);

    let mut edificio_nan = progetto_di_prova();
    edificio_nan.scenari[0].edifici[0].altezza_m = f32::NAN;
    una_quota_non_finita_e_rifiutata("edificio-nan", edificio_nan, Parte::Edificio);

    let mut edificio_inf = progetto_di_prova();
    edificio_inf.scenari[0].edifici[0].altezza_m = f32::NEG_INFINITY;
    una_quota_non_finita_e_rifiutata("edificio-inf", edificio_inf, Parte::Edificio);

    let mut albero_nan = progetto_di_prova();
    albero_nan.scenari[0].alberi[0].altezza_m = f32::NAN;
    una_quota_non_finita_e_rifiutata("albero-nan", albero_nan, Parte::Albero);
}

/// Zero ore non è un Periodo corto: è un Periodo che non c'è. La Corsa ci
/// dividerebbe sopra, riempirebbe i raster di NaN e concluderebbe «riuscita».
#[test]
fn a_period_of_zero_hours_is_rejected_and_names_the_file_to_correct() {
    let dir = tempdir_di_prova("periodo-zero-ore");
    let mut p = progetto_di_prova();
    p.periodi[0].ore = 0;
    let err = progetto::scrivi(&dir, &p).expect_err("deve fallire");
    let messaggio = err.to_string();
    assert!(
        messaggio.contains("periodi/luglio-2021.toml"),
        "l'errore deve nominare il file da correggere: {messaggio}"
    );
    assert!(
        !dir.join("progetto.toml").exists(),
        "un Periodo rifiutato non lascia un manifesto su disco"
    );
}

/// Neither `leggi` nor `scrivi` opens the weather file, so nothing here reaches
/// for the server, whatever the rule says.
#[test]
fn a_weather_file_on_the_network_is_refused_on_windows_and_only_there() {
    let dir = tempdir_di_prova("meteo-in-rete");
    // The second Periodo is the one on the network, and the first is in order.
    let mut in_rete = progetto_di_prova();
    let mut locale = in_rete.periodi[0].clone();
    locale.nome = "gennaio-2021".into();
    in_rete.periodi.insert(0, locale);
    progetto::scrivi(&dir, &in_rete).unwrap();
    let file = dir.join("periodi/luglio-2021.toml");
    let testo = std::fs::read_to_string(&file).unwrap();
    let a_mano = testo.replace(
        "\"ITA_Perugia.161810_IGDG.epw\"",
        r"'\\server\meteo\perugia.epw'",
    );
    std::fs::write(&file, a_mano).unwrap();
    let letto = progetto::leggi(&dir);

    in_rete.periodi[1].meteo = r"\\server\meteo\perugia.epw".into();
    let scritto = progetto::scrivi(&dir, &in_rete);

    if !cfg!(windows) {
        assert_eq!(letto.unwrap(), in_rete);
        scritto.unwrap();
        return;
    }
    for (chi, esito) in [("leggi", letto.map(drop)), ("scrivi", scritto)] {
        assert!(
            matches!(&esito, Err(ProgettoError::MeteoInRete { periodo, meteo })
                if periodo == "luglio-2021" && *meteo == in_rete.periodi[1].meteo),
            "{chi}: {esito:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// Le tre scelte del Progetto
// ---------------------------------------------------------------------------

/// Riscrive `progetto.toml` dopo che `f` ha messo mano alla tabella: il modo di
/// produrre un manifesto scritto da un'altra versione, o a mano.
fn ritocca_il_manifesto(dir: &std::path::Path, f: impl FnOnce(&mut toml::Table)) {
    let file = dir.join("progetto.toml");
    let mut tabella: toml::Table = std::fs::read_to_string(&file).unwrap().parse().unwrap();
    f(&mut tabella);
    std::fs::write(&file, toml::to_string(&tabella).unwrap()).unwrap();
}

#[test]
fn un_manifesto_senza_scelte_prende_i_predefiniti() {
    let dir = tempdir_di_prova("senza-scelte");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    // Un manifesto della 0.3.0 non conosce la chiave.
    ritocca_il_manifesto(&dir, |t| {
        t.remove("scelte").expect("scrivi scrive la sezione scelte");
    });
    let letto = progetto::leggi(&dir).expect("rilettura");
    assert_eq!(letto.scelte.modello_di_cielo, ModelloDiCielo::Anisotropo);
    assert_eq!(letto.scelte.postura, Postura::InPiedi);
    assert_eq!(letto.scelte.soglia_del_muro_m, 1.0);
}

#[test]
fn le_scelte_fanno_andata_e_ritorno() {
    let dir = tempdir_di_prova("scelte-andata-ritorno");
    let atteso = Progetto {
        scelte: ScelteDiProgetto {
            modello_di_cielo: ModelloDiCielo::Isotropo,
            postura: Postura::Seduta,
            soglia_del_muro_m: 2.5,
        },
        ..progetto_di_prova()
    };
    progetto::scrivi(&dir, &atteso).unwrap();
    let testo = std::fs::read_to_string(dir.join("progetto.toml")).unwrap();
    assert!(testo.contains("postura = \"seduta\""), "{testo}");
    assert_eq!(progetto::leggi(&dir).unwrap(), atteso);
}

#[test]
fn una_soglia_sotto_mezzo_metro_si_rifiuta() {
    for soglia in [0.49, -1.0, f64::NAN, f64::INFINITY] {
        let dir = tempdir_di_prova("soglia-rifiutata");
        let cattivo = Progetto {
            scelte: ScelteDiProgetto {
                soglia_del_muro_m: soglia,
                ..ScelteDiProgetto::default()
            },
            ..progetto_di_prova()
        };
        let err = progetto::scrivi(&dir, &cattivo).unwrap_err();
        assert!(
            matches!(err, progetto::ProgettoError::SogliaDelMuro(_)),
            "scrivi, {soglia}: {err:?}"
        );

        // Lo stesso valore in un manifesto scritto a mano.
        progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
        ritocca_il_manifesto(&dir, |t| {
            t["scelte"]["soglia_del_muro_m"] = toml::Value::Float(soglia);
        });
        let err = progetto::leggi(&dir).unwrap_err();
        assert!(
            matches!(err, progetto::ProgettoError::SogliaDelMuro(_)),
            "leggi, {soglia}: {err:?}"
        );
    }
    let dir = tempdir_di_prova("soglia-al-limite");
    let al_limite = Progetto {
        scelte: ScelteDiProgetto {
            soglia_del_muro_m: 0.5,
            ..ScelteDiProgetto::default()
        },
        ..progetto_di_prova()
    };
    progetto::scrivi(&dir, &al_limite).expect("0.5 passa");
}

#[test]
fn il_messaggio_della_soglia_cita_monte_e_dice_cosa_succede_sotto_mezzo_metro() {
    let messaggio = progetto::ProgettoError::SogliaDelMuro(0.3).to_string();
    assert!(
        messaggio.contains("solweig@41840b7 rust/src/wall_aspect.rs:156"),
        "{messaggio}"
    );
    assert!(messaggio.contains("nord"), "{messaggio}");
    assert!(
        messaggio.contains("[scelte] di progetto.toml"),
        "{messaggio}"
    );
}

#[test]
fn una_chiave_sbagliata_nelle_scelte_si_rifiuta_invece_di_prendere_il_predefinito() {
    let dir = tempdir_di_prova("scelte-chiave-sbagliata");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    ritocca_il_manifesto(&dir, |t| {
        let scelte = t["scelte"].as_table_mut().unwrap();
        scelte.remove("modello_di_cielo");
        scelte.insert("modelo_di_cielo".into(), "isotropo".into());
    });
    let err = progetto::leggi(&dir).unwrap_err();
    assert!(
        matches!(err, progetto::ProgettoError::Sintassi { .. }),
        "{err:?}"
    );
}

// ---------------------------------------------------------------------------
// Le soglie delle verifiche
// ---------------------------------------------------------------------------

fn con_la_soglia_del_motore(soglia_del_motore_gradi: f64) -> Progetto {
    Progetto {
        verifiche: VerificheDiProgetto {
            soglia_del_motore_gradi,
        },
        ..progetto_di_prova()
    }
}

#[test]
fn un_manifesto_senza_verifiche_usa_cinque_gradi() {
    let dir = tempdir_di_prova("senza-verifiche");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    // Un manifesto della 0.7.0 non conosce la sezione.
    ritocca_il_manifesto(&dir, |t| {
        t.remove("verifiche")
            .expect("scrivi scrive la sezione verifiche");
    });
    let letto = progetto::leggi(&dir).expect("rilettura");
    assert_eq!(letto.verifiche.soglia_del_motore_gradi, 5.0);
}

#[test]
fn la_soglia_del_motore_fa_andata_e_ritorno_limiti_compresi() {
    for soglia in [4.0, 7.5, 45.0] {
        let dir = tempdir_di_prova("soglia-del-motore-ammessa");
        let atteso = con_la_soglia_del_motore(soglia);
        progetto::scrivi(&dir, &atteso).unwrap();
        assert_eq!(progetto::leggi(&dir).unwrap(), atteso);
    }
}

#[test]
fn una_soglia_del_motore_fuori_dai_limiti_si_rifiuta() {
    for soglia in [3.9, 45.1, -5.0, f64::NAN, f64::INFINITY] {
        let dir = tempdir_di_prova("soglia-del-motore-rifiutata");
        let err = progetto::scrivi(&dir, &con_la_soglia_del_motore(soglia)).unwrap_err();
        assert!(
            matches!(err, progetto::ProgettoError::SogliaDelMotore(_)),
            "scrivi, {soglia}: {err:?}"
        );

        // Lo stesso valore in un manifesto scritto a mano.
        progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
        ritocca_il_manifesto(&dir, |t| {
            t["verifiche"]["soglia_del_motore_gradi"] = toml::Value::Float(soglia);
        });
        let err = progetto::leggi(&dir).unwrap_err();
        assert!(
            matches!(err, progetto::ProgettoError::SogliaDelMotore(_)),
            "leggi, {soglia}: {err:?}"
        );
    }
}

#[test]
fn una_chiave_sbagliata_nelle_verifiche_si_rifiuta_invece_di_prendere_il_predefinito() {
    let dir = tempdir_di_prova("verifiche-chiave-sbagliata");
    progetto::scrivi(&dir, &progetto_di_prova()).unwrap();
    ritocca_il_manifesto(&dir, |t| {
        let verifiche = t["verifiche"].as_table_mut().unwrap();
        verifiche.remove("soglia_del_motore_gradi");
        verifiche.insert("soglia_del_motore".into(), 10.0.into());
    });
    let err = progetto::leggi(&dir).unwrap_err();
    assert!(
        matches!(err, progetto::ProgettoError::Sintassi { .. }),
        "{err:?}"
    );
}
