//! The command line, driven the way a user drives it: the built binary, its
//! output and its exit code.
//!
//! The exit code carries a distinction a script needs and prose cannot make:
//! **2 means the command was called wrongly**, 1 means it was called rightly
//! and could not be carried out. A parametric study that cannot tell the two
//! apart retries the wrong ones.

mod comune;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Wrong usage. `1` is a command that ran and failed.
const USO_SBAGLIATO: i32 = 2;

fn ombra(argomenti: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ombra"))
        .args(argomenti)
        // The tests state the language rather than inheriting it: a suite whose
        // assertions depend on the machine's locale passes at home and fails in
        // continuous integration.
        .env_remove("OMBRA_LINGUA")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env_remove("LANG")
        .output()
        .expect("il binario di prova si esegue")
}

fn uscita(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn errori(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn codice(output: &Output) -> i32 {
    output.status.code().expect("terminato, non ucciso")
}

fn tempdir(nome: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(nome);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A weather file with two days of July, so a Progetto has something to run.
fn scrivi_epw(dir: &Path) -> PathBuf {
    let mut testo = String::from("LOCATION,Prova,-,ITA,X,000000,43.07,12.56,1.0,213.0");
    for _ in 0..7 {
        testo.push_str("\nRIGA DI INTESTAZIONE,ignorata");
    }
    for giorno in [15, 16] {
        for ora in 1..=24 {
            testo.push_str(&format!(
                "\n2005,7,{giorno},{ora},0,?9?9,24.0,7.2,55,98792,9999,9999,290,120,300,80,\
                 999900,999900,999900,99990,45,4.0,1,1,999.0,999,9,999999999,0,0.0000,0,88,\
                 999.000,999.0,99.0"
            ));
        }
    }
    testo.push('\n');
    let percorso = dir.join("prova.epw");
    fs::write(&percorso, testo).unwrap();
    percorso
}

/// The smallest `.INX` that is one: a header, a grid, and nothing on it.
fn scrivi_inx(dir: &Path) -> PathBuf {
    let percorso = dir.join("modellino.INX");
    fs::write(
        &percorso,
        "<ENVI-MET_Datafile>\n\
         <modelGeometry>\n\
         <grids-I> 4 </grids-I>\n\
         <grids-J> 4 </grids-J>\n\
         <grids-Z> 4 </grids-Z>\n\
         <dx> 1.00000 </dx>\n\
         <dy> 1.00000 </dy>\n\
         <dz-base> 2.00000 </dz-base>\n\
         </modelGeometry>\n\
         <locationData>\n\
         <modelRotation> 0.00000 </modelRotation>\n\
         <locationName> prova </locationName>\n\
         <location_Longitude> 12.56000 </location_Longitude>\n\
         <location_Latitude> 43.07000 </location_Latitude>\n\
         <locationTimeZone_Name> CET/ UTC+1 </locationTimeZone_Name>\n\
         <locationTimeZone_Longitude> 15.00000 </locationTimeZone_Longitude>\n\
         </locationData>\n\
         </ENVI-MET_Datafile>\n",
    )
    .unwrap();
    percorso
}

/// A Progetto on disk with one tower, one Scenario and one Periodo of two
/// hours, written through the library so the command line has something real
/// to run.
fn scrivi_progetto(dir: &Path) {
    use ombra::dominio::*;
    let epw = scrivi_epw(dir);
    let progetto = Progetto {
        nome: "prova".into(),
        griglia: Griglia {
            nx: 6,
            ny: 6,
            passo_m: 1.0,
            crs: "EPSG:4326".into(),
            origine: (12.56, 43.07),
            rotazione_gradi: 0.0,
        },
        punti: vec![PuntoDiOsservazione {
            id: 1,
            posizione_m: (0.5, 0.5),
            etichetta: "angolo".into(),
        }],
        scenari: vec![Scenario {
            nome: "stato-di-fatto".into(),
            derivato_da: None,
            terreno_m: vec![0.0; 36],
            provenienza: Provenienza {
                origine: "prova".into(),
                altezza: FonteAltezza::Predefinito,
            },
            edifici: vec![Edificio {
                altezza_m: 10.0,
                provenienza: None,
                impronta: vec![Rettangolo {
                    x_min_m: 2.0,
                    y_min_m: 2.0,
                    x_max_m: 4.0,
                    y_max_m: 4.0,
                }],
            }],
            alberi: vec![],
            superfici: vec![],
        }],
        periodi: vec![Periodo {
            nome: "estate".into(),
            meteo: epw,
            // Long enough to contain a midday: a Periodo of two hours from
            // midnight is all night, and every number it produces is zero —
            // which a test can pass without ever touching the sun.
            ore: 14,
            direzione_vento_gradi: Some(45.0),
            inizio: Data {
                anno: 2021,
                mese: 7,
                giorno: 15,
            },
        }],
        scelte: ScelteDiProgetto::default(),
        verifiche: VerificheDiProgetto::default(),
    };
    ombra::progetto::scrivi(dir, &progetto).unwrap();
}

/// Adds to the Progetto of `scrivi_progetto` a Periodo whose weather file does
/// not exist, so that one Corsa of the two fails.
fn aggiungi_periodo_senza_meteo(progetto: &mut ombra::dominio::Progetto, meteo: &str) {
    let mut periodo = progetto.periodi[0].clone();
    periodo.nome = "senza-meteo".into();
    periodo.meteo = meteo.into();
    progetto.periodi.push(periodo);
}

#[test]
fn senza_argomenti_stampa_l_aiuto_e_riesce() {
    // Not an error: a user who types the name of a program is asking what it
    // does, and answering with exit code 2 would make a shell script think the
    // invocation was malformed.
    let esito = ombra(&[]);
    assert_eq!(codice(&esito), 0);
    assert!(uscita(&esito).contains("costruisci"), "{}", uscita(&esito));
}

#[test]
fn l_aiuto_esce_nella_lingua_chiesta() {
    let italiano = ombra(&["--lingua", "it", "--aiuto"]);
    let inglese = ombra(&["--lingua", "en", "--aiuto"]);
    assert!(
        uscita(&italiano).starts_with("uso:"),
        "{}",
        uscita(&italiano)
    );
    assert!(
        uscita(&inglese).starts_with("usage:"),
        "{}",
        uscita(&inglese)
    );
    // The command names do not move with the language: a shell script written
    // on one machine has to run on another.
    for esito in [&italiano, &inglese] {
        assert!(uscita(esito).contains("costruisci"));
        assert!(uscita(esito).contains("esegui"));
        assert!(uscita(esito).contains("interroga"));
    }
}

#[test]
fn la_lingua_si_scrive_anche_con_l_uguale() {
    assert!(uscita(&ombra(&["--lingua=it", "--aiuto"])).starts_with("uso:"));
}

#[test]
fn senza_lingua_dichiarata_la_decide_l_ambiente() {
    let esito = Command::new(env!("CARGO_BIN_EXE_ombra"))
        .arg("--aiuto")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("OMBRA_LINGUA", "it_IT.UTF-8")
        .output()
        .unwrap();
    assert!(uscita(&esito).starts_with("uso:"), "{}", uscita(&esito));
}

#[test]
fn una_lingua_che_non_c_e_e_un_errore_d_uso() {
    let esito = ombra(&["--lingua", "de\u{1b}", "--aiuto"]);
    assert_eq!(codice(&esito), USO_SBAGLIATO);
    // `{:?}`, so that a failure does not print the escape raw either.
    let detto = errori(&esito);
    assert!(detto.contains("de\u{fffd}"), "{detto:?}");

    for senza_valore in ["--lingua", "--lingua="] {
        let esito = ombra(&["--aiuto", senza_valore]);
        assert_eq!(codice(&esito), USO_SBAGLIATO);
        let detto = errori(&esito);
        assert!(detto.contains("\"--lingua\" wants a value"), "{detto}");
    }
}

#[test]
fn la_versione_e_quella_del_pacchetto() {
    let esito = ombra(&["--versione"]);
    assert_eq!(codice(&esito), 0);
    assert_eq!(
        uscita(&esito).trim(),
        format!("ombra {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn un_comando_che_non_esiste_esce_con_due_e_mostra_l_aiuto() {
    let esito = ombra(&["--lingua", "it", "pippo"]);
    assert_eq!(codice(&esito), USO_SBAGLIATO);
    assert!(errori(&esito).contains("pippo"), "{}", errori(&esito));
    assert!(errori(&esito).contains("uso:"), "{}", errori(&esito));
}

#[test]
fn un_opzione_che_non_esiste_non_viene_ignorata() {
    // The third possible answer — accept it and do nothing — is the worst: a
    // misspelt flag would silently not apply.
    let esito = ombra(&["--lingua", "it", "esegui", "cartella", "--tutto"]);
    assert_eq!(codice(&esito), USO_SBAGLIATO);
    assert!(errori(&esito).contains("--tutto"), "{}", errori(&esito));
}

#[test]
fn un_argomento_di_troppo_e_un_errore_e_non_un_argomento_ignorato() {
    let esito = ombra(&["--lingua", "it", "esegui", "una", "due"]);
    assert_eq!(codice(&esito), USO_SBAGLIATO);
    assert!(errori(&esito).contains("due"), "{}", errori(&esito));
}

#[test]
fn un_argomento_che_manca_ha_il_nome_che_gli_da_l_aiuto() {
    for (lingua, manca, modello, cartella) in [
        ("it", "errore: manca", "<modello.inx>", "<cartella>"),
        ("en", "error: missing", "<model.inx>", "<folder>"),
    ] {
        let casi: [(&[&str], &str); 4] = [
            (&["costruisci"], modello),
            (&["costruisci", "modello.inx"], cartella),
            (&["esegui"], cartella),
            (&["interroga"], "<giornale.toml>"),
        ];
        for (comando, nome) in casi {
            let esito = ombra(&[&["--lingua", lingua], comando].concat());
            assert_eq!(codice(&esito), USO_SBAGLIATO);
            let detto = errori(&esito);
            let (errore, aiuto) = detto.split_once('\n').expect("l'aiuto segue l'errore");
            assert_eq!(errore, format!("{manca} {nome}"));
            assert!(aiuto.contains(nome), "{nome} non è nell'aiuto: {aiuto}");
        }
    }
}

#[test]
fn una_cartella_che_non_e_un_progetto_fallisce_con_uno_e_non_con_due() {
    // Called correctly, and the answer is no. A script that retried this as a
    // usage error would retry it forever.
    let dir = tempdir("cli-cartella-vuota");
    let esito = ombra(&["--lingua", "it", "esegui", dir.to_str().unwrap()]);
    assert_eq!(codice(&esito), 1, "{}", errori(&esito));
    assert!(errori(&esito).starts_with("errore:"), "{}", errori(&esito));
}

#[test]
fn costruisci_scrive_un_progetto_e_dice_che_non_ha_periodi() {
    // An `.INX` holds geometry and no weather, so what comes out has nothing to
    // run yet. Saying it here beats letting `esegui` report zero Corse and
    // leaving the user to work out why.
    let dir = tempdir("cli-costruisci");
    let modello = scrivi_inx(&dir);
    let uscita_dir = dir.join("progetto");
    let esito = ombra(&[
        "--lingua",
        "it",
        "costruisci",
        modello.to_str().unwrap(),
        uscita_dir.to_str().unwrap(),
    ]);
    assert_eq!(codice(&esito), 0, "{}", errori(&esito));
    assert!(
        uscita(&esito).contains("1 Scenario, 0 Periodi"),
        "{}",
        uscita(&esito)
    );
    assert!(
        uscita(&esito).contains("nessun Periodo"),
        "{}",
        uscita(&esito)
    );
    assert!(uscita_dir.join("progetto.toml").is_file());
    // The Scenario is named after the model file and not after `locationName`,
    // which in the reference case says `bergamo` for a model of Bastia Umbra.
    assert!(uscita_dir.join("scenari").join("modellino.toml").is_file());
}

/// What a full disk does, without filling one: the shell lets no file grow, so
/// the new one is created and nothing can be written in it.
#[cfg(unix)]
#[test]
fn se_il_file_nuovo_non_si_scrive_resta_quello_di_prima() {
    let dir = tempdir("cli-disco-pieno");
    let modello = scrivi_inx(&dir);
    let progetto = dir.join("progetto");
    let argomenti = [
        "--lingua",
        "it",
        "costruisci",
        modello.to_str().unwrap(),
        progetto.to_str().unwrap(),
    ];
    assert_eq!(codice(&ombra(&argomenti)), 0);
    let scenario = progetto.join("scenari/modellino.toml");
    let prima = fs::read_to_string(&scenario).unwrap();

    let esito = Command::new("/bin/sh")
        .args(["-c", r#"trap "" XFSZ; ulimit -f 0; exec "$0" "$@""#])
        .arg(env!("CARGO_BIN_EXE_ombra"))
        .args(argomenti)
        .output()
        .unwrap();
    assert_eq!(codice(&esito), 1, "{}", errori(&esito));
    assert_eq!(fs::read_to_string(&scenario).unwrap(), prima);
    assert_eq!(fs::read_dir(progetto.join("scenari")).unwrap().count(), 1);
}

#[test]
fn esegui_e_interroga_lavorano_sullo_stesso_progetto() {
    let dir = tempdir("cli-esegui");
    scrivi_progetto(&dir);

    let esito = ombra(&["--lingua", "it", "esegui", dir.to_str().unwrap()]);
    assert_eq!(codice(&esito), 0, "{}", errori(&esito));
    let detto = uscita(&esito);
    assert!(detto.contains("1 Corsa"), "{detto}");
    assert!(detto.contains("riuscita"), "{detto}");

    // `esegui` prints the path of the Giornale precisely so the next command
    // can be typed from it.
    let giornale = detto
        .lines()
        .find_map(|r| r.trim().strip_prefix("giornale: "))
        .expect("il rapporto porta il percorso del Giornale");
    assert!(Path::new(giornale).is_file(), "{giornale}");

    let esito = ombra(&["--lingua", "it", "interroga", giornale]);
    assert_eq!(codice(&esito), 0, "{}", errori(&esito));
    let detto = uscita(&esito);
    assert!(detto.contains("citazione:"), "{detto}");
    assert!(detto.contains("esito: riuscita"), "{detto}");
    assert!(detto.contains("ore di sole"), "{detto}");
    // The observation point is the other half of the answer: the map says
    // where, the series says when, and the summary shows both.
    assert!(detto.contains("punti di osservazione:"), "{detto}");
    assert!(detto.contains("angolo:"), "{detto}");
    assert!(detto.contains("h di sole su 14"), "{detto}");
    assert!(
        !detto.contains("0.0 h di sole"),
        "un Periodo che contiene mezzogiorno deve avere del sole: {detto}"
    );

    let inglese = ombra(&["--lingua", "en", "interroga", giornale]);
    let detto = uscita(&inglese);
    // The Giornale's own words — «riuscita» — are not translated: they are what
    // the file records, and a summary that reworded them would show something
    // other than what is written.
    assert!(detto.contains("outcome: riuscita"), "{detto}");
    assert!(detto.contains("observation points:"), "{detto}");
    assert!(detto.contains("h of sun out of 14"), "{detto}");
}

#[test]
fn interroga_conta_tutte_le_verifiche() {
    let dir = tempdir("cli-interroga-verifiche");
    let file = dir.join("giornale.toml");
    let sezioni = [
        "verifica_ombra",
        "verifica_lunghezza_ombra",
        "verifica_motore",
        "verifica_due_ombre",
        "verifica_notte_buia",
        "verifica_cielo_aperto",
    ];
    for (alzate, atteso) in [
        (6, "6 verifiche con la bandiera alzata"),
        (1, "1 verifica con"),
    ] {
        let testo: String = sezioni
            .iter()
            .enumerate()
            .map(|(i, s)| format!("[{s}]\nbandiera = {}\n", i < alzate))
            .collect();
        fs::write(&file, testo).unwrap();
        let esito = ombra(&["--lingua", "it", "interroga", file.to_str().unwrap()]);
        assert_eq!(codice(&esito), 0, "{}", errori(&esito));
        assert!(uscita(&esito).contains(atteso), "{}", uscita(&esito));
    }
}

#[test]
fn interroga_dice_quando_la_verifica_del_motore_non_e_stata_eseguita() {
    let dir = tempdir("cli-interroga-motore-non-verificato");
    let file = dir.join("giornale.toml");
    let detto = |lingua: &str, testo: &str| {
        fs::write(&file, testo).unwrap();
        let esito = ombra(&["--lingua", lingua, "interroga", file.to_str().unwrap()]);
        assert_eq!(codice(&esito), 0, "{}", errori(&esito));
        uscita(&esito)
    };
    // Right under the line on the flags, which alone reads as a check passed.
    let non_eseguita = "[verifica_motore]\neseguita = false\nbandiera = false\n";
    for (lingua, attese) in [
        (
            "it",
            "nessuna bandiera alzata\n\
             Verifica del Motore non eseguita: nessuna ombra basta a misurare la direzione\n",
        ),
        (
            "en",
            "no flag raised\n\
             [verifica_motore] not run: no shadow is enough to measure the direction\n",
        ),
    ] {
        let detto = detto(lingua, non_eseguita);
        assert!(detto.contains(attese), "{detto}");
    }
    let con_un_altra = format!("{non_eseguita}[verifica_ombra]\nbandiera = true\n");
    let detto_it = detto("it", &con_un_altra);
    assert!(
        detto_it.contains("la bandiera alzata\nVerifica del Motore non eseguita"),
        "{detto_it}"
    );
    // Run, or written by a version that had no such check.
    for altro in [
        "[verifica_motore]\neseguita = true\nbandiera = false\n",
        "[corsa]\n",
    ] {
        let detto = detto("it", altro);
        assert!(!detto.contains("Verifica del Motore"), "{detto}");
    }
}

#[test]
fn interroga_senza_punti_dice_perche_mancano_i_valori_ai_punti() {
    let giornale = giornale_di("cli-senza-punti", |p| p.punti.clear());
    for (lingua, motivo) in [
        ("it", "nessun Punto di osservazione nel Progetto"),
        ("en", "no observation point in the Progetto"),
    ] {
        let esito = ombra(&["--lingua", lingua, "interroga", giornale.to_str().unwrap()]);
        let detto = uscita(&esito);
        for campo in ["L↓ ai Punti", "L↑ ai Punti"] {
            assert!(detto.contains(&format!("{campo}: {motivo}")), "{detto}");
        }
    }
}

#[test]
fn interroga_non_da_la_colpa_ai_punti_di_ogni_campo_vuoto() {
    let file = tempdir("cli-interroga-campo-vuoto").join("giornale.toml");
    for testo in [
        // No Punti, and a field that has nothing to do with them.
        "[punti]\ndichiarati = 0\n[[campo]]\ncampo = \"UTCI\"\n",
        // A field at the Punti, and a Punto with no cell, which has no series.
        "[punti]\ndichiarati = 1\n[[campo]]\ncampo = \"L↓ ai Punti\"\n",
    ] {
        fs::write(&file, testo).unwrap();
        let esito = ombra(&["--lingua", "it", "interroga", file.to_str().unwrap()]);
        let detto = uscita(&esito);
        assert!(detto.contains(": tutto senza dato"), "{detto}");
    }
}

/// Runs the Progetto of `scrivi_progetto` in `nome` and returns the path of its
/// Giornale.
fn giornale_del_progetto(nome: &str) -> PathBuf {
    giornale_di(nome, |_| {})
}

/// As [`giornale_del_progetto`], with the Progetto changed before it runs.
fn giornale_di(nome: &str, cambia: impl Fn(&mut ombra::dominio::Progetto)) -> PathBuf {
    let dir = tempdir(nome);
    scrivi_progetto(&dir);
    let mut progetto = ombra::progetto::leggi(&dir).unwrap();
    cambia(&mut progetto);
    ombra::progetto::scrivi(&dir, &progetto).unwrap();
    let esito = ombra(&["--lingua", "it", "esegui", dir.to_str().unwrap()]);
    assert_eq!(codice(&esito), 0, "{}", errori(&esito));
    let detto = uscita(&esito);
    PathBuf::from(
        detto
            .lines()
            .find_map(|r| r.trim().strip_prefix("giornale: "))
            .expect("il rapporto porta il percorso del Giornale"),
    )
}

fn rileggi(giornale: &Path) -> toml::Table {
    toml::from_str(&fs::read_to_string(giornale).unwrap()).unwrap()
}

fn inizio_del_periodo(tabella: &toml::Table) -> ombra::dominio::Data {
    tabella["periodo"]["inizio"].clone().try_into().unwrap()
}

fn numeri(valore: &toml::Value) -> Vec<f64> {
    valore
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_float().unwrap())
        .collect()
}

#[test]
fn interroga_mostra_le_serie_in_tabella() {
    let giornale = giornale_del_progetto("cli-serie-in-tabella");
    let tabella = rileggi(&giornale);
    let serie = &tabella["serie"][0];
    let tmrt = numeri(&serie["temperatura_media_radiante"]);
    let utci = numeri(&serie["utci"]);
    assert_eq!(tmrt.len(), 14);
    let inizio = inizio_del_periodo(&tabella);
    let m = &ombra::lingua::ITALIANO;

    let esito = ombra(&["--lingua", "it", "interroga", giornale.to_str().unwrap()]);
    assert_eq!(codice(&esito), 0, "{}", errori(&esito));
    let detto = uscita(&esito);
    // The view declares the offset of the Giornale and does not convert to the
    // clock: in July the Ora 12–13 of Bastia is 13–14 on the wall.
    assert!(detto.contains("ora solare, UTC+1"), "{detto}");
    assert!(
        detto.contains("2021"),
        "l'anno sta nell'intestazione: {detto}"
    );
    for colonna in ["giorno", "Ora", "Tmrt", "UTCI", "Categoria di stress"] {
        assert!(
            detto.contains(colonna),
            "manca la colonna {colonna}: {detto}"
        );
    }

    let righe: Vec<&str> = detto
        .lines()
        .filter(|r| r.trim_start().starts_with("15 lug"))
        .collect();
    assert_eq!(righe.len(), 14, "una riga per Ora: {detto}");
    for (ora, riga) in righe.iter().enumerate() {
        let (giorno, intervallo) = ombra::ore::vista(inizio, ora as u32, m).unwrap();
        let celle: Vec<&str> = riga
            .split("  ")
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .collect();
        assert_eq!(celle[0], giorno, "{riga}");
        assert_eq!(celle[1], intervallo, "{riga}");
        assert_eq!(celle[2], format!("{:.1}", tmrt[ora]), "{riga}");
        assert_eq!(celle[3], format!("{:.1}", utci[ora]), "{riga}");
        let categoria = ombra::comfort::categoria_di_stress(utci[ora]);
        assert_eq!(
            celle[4], m.categorie_di_stress[categoria as usize],
            "{riga}"
        );
    }
    assert!(righe[0].contains("0–1"), "{}", righe[0]);
    assert!(righe[13].contains("13–14"), "{}", righe[13]);
}

#[test]
fn interroga_ha_una_vista_tabellare_per_tmrt_e_utci() {
    let giornale = giornale_del_progetto("cli-vista-dei-campi");
    let tabella = rileggi(&giornale);
    let inizio = inizio_del_periodo(&tabella);
    let intervalli: Vec<&str> = tabella["ore"]["intervalli"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let m = &ombra::lingua::ITALIANO;

    let esito = ombra(&["--lingua", "it", "interroga", giornale.to_str().unwrap()]);
    assert_eq!(codice(&esito), 0, "{}", errori(&esito));
    let detto = uscita(&esito);
    let righe: Vec<&str> = detto.lines().collect();

    for nome in ["temperatura media radiante", "UTCI"] {
        let campo = tabella["campo"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["campo"].as_str() == Some(nome))
            .unwrap();
        let testa = righe
            .iter()
            .position(|r| r.trim() == format!("{nome} (°C):"))
            .unwrap_or_else(|| panic!("il campo «{nome}» non ha la sua tabella: {detto}"));
        for (scarto, estremo) in [(2, "minimo"), (3, "massimo")] {
            let riga = righe[testa + scarto];
            let celle: Vec<&str> = riga.split_whitespace().collect();
            let ora = intervalli
                .iter()
                .position(|i| Some(*i) == campo[&format!("ora_del_{estremo}")].as_str())
                .unwrap();
            let (giorno, intervallo) = ombra::ore::vista(inizio, ora as u32, m).unwrap();
            let cella = campo[&format!("cella_del_{estremo}")].as_array().unwrap();
            let attese = [
                estremo.to_owned(),
                campo[estremo].as_float().unwrap().to_string(),
                giorno.split(' ').next().unwrap().to_owned(),
                giorno.split(' ').nth(1).unwrap().to_owned(),
                intervallo,
                cella[0].as_integer().unwrap().to_string(),
                cella[1].as_integer().unwrap().to_string(),
            ];
            assert_eq!(celle, attese, "{riga}");
        }
        let media: Vec<&str> = righe[testa + 4].split_whitespace().collect();
        assert_eq!(
            media,
            [
                "media".to_owned(),
                campo["media"].as_float().unwrap().to_string()
            ]
        );
    }
}

#[test]
fn interroga_in_inglese() {
    let giornale = giornale_del_progetto("cli-interroga-in-inglese");
    // The command is typed with its Italian name whatever the language.
    let esito = ombra(&["--lingua", "en", "interroga", giornale.to_str().unwrap()]);
    assert_eq!(codice(&esito), 0, "{}", errori(&esito));
    let detto = uscita(&esito);
    // Standard time: the offset of the zone all year, not the true solar time.
    assert!(detto.contains("standard time, UTC+1"), "{detto}");
    assert!(detto.contains("15 Jul"), "{detto}");
    assert!(!detto.contains("15 lug"), "{detto}");
    // UTCI between 17 and 25 °C all Periodo long: no thermal stress, in English.
    assert!(detto.contains("no thermal stress"), "{detto}");
    assert!(!detto.contains("nessuno stress termico"), "{detto}");
    for parola in ["minimum", "maximum", "mean"] {
        assert!(detto.contains(parola), "{detto}");
    }
}

/// The files of a Progetto stop at a name OMBRA does not know. A Giornale is only
/// shown.
#[test]
fn interroga_legge_la_data_di_un_giornale_annotato() {
    let file = tempdir("cli-interroga-annotato").join("giornale.toml");
    fs::write(
        &file,
        "[periodo.inizio]\nanno = 2021\nmese = 7\ngiorno = 15\nnota = \"mia\"\n\n\
         [[serie]]\ntemperatura_media_radiante = [20.0]\n",
    )
    .unwrap();
    let esito = ombra(&["--lingua", "it", "interroga", file.to_str().unwrap()]);
    let detto = uscita(&esito);
    assert!(detto.contains("15 lug"), "{detto}");
    assert!(detto.contains("2021"), "{detto}");
}

#[test]
fn interroga_su_un_giornale_monco_mette_un_trattino_e_non_inventa() {
    let dir = tempdir("cli-interroga-monco");
    let file = dir.join("giornale.toml");
    // No `[periodo] inizio`, no `[ore]`, an offset that is not one, a UTCI with
    // no wind in the first Ora, and the extremes of a field pointing nowhere.
    fs::write(
        &file,
        "[periodo]\nnome = \"estate\"\n\n\
         [sole]\nfuso_ore = -inf\n\n\
         [[serie]]\netichetta = \"angolo\"\nfrazione_illuminata = [0.0, 1.0]\n\
         temperatura_media_radiante = [20.0, 30.0]\nutci = [nan, 50.0]\n\n\
         [[campo]]\ncampo = \"UTCI\"\nunita = \"°C\"\nminimo = 50.0\nmassimo = 50.0\n\
         media = 50.0\nfrazione_senza_dato = 0.5\nfuori_intervallo = false\n\
         ora_del_minimo = \"2021-07-15T01:00+01:00/PT1H\"\n\
         ora_del_massimo = \"2021-07-15T01:00+01:00/PT1H\"\n\
         cella_del_minimo = [2]\ncella_del_massimo = \"storta\"\n",
    )
    .unwrap();
    let esito = ombra(&["--lingua", "it", "interroga", file.to_str().unwrap()]);
    assert_eq!(codice(&esito), 0, "{}", errori(&esito));
    assert!(!errori(&esito).contains("panicked"), "{}", errori(&esito));
    let detto = uscita(&esito);
    assert!(detto.contains("ora solare, —"), "{detto}");
    assert!(
        !detto.contains("UTC+") && !detto.contains("UTC-"),
        "un fuso che non è un fuso: {detto}"
    );

    let celle = |riga: &str| -> Vec<String> {
        riga.split("  ")
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let ore: Vec<Vec<String>> = detto
        .lines()
        .filter(|r| r.trim_start().starts_with('—'))
        .map(celle)
        .collect();
    assert_eq!(ore.len(), 2, "una riga per Ora: {detto}");
    // A UTCI of NaN is not the coldest Categoria: it is no Categoria at all.
    assert_eq!(ore[0], ["—", "—", "20.0", "—", "—"], "{detto}");
    for nome in ombra::lingua::ITALIANO.categorie_di_stress {
        assert!(!ore[0].iter().any(|c| c == nome), "{nome}: {detto}");
    }
    assert_eq!(
        ore[1],
        ["—", "—", "30.0", "50.0", "stress da caldo estremo"],
        "{detto}"
    );

    for estremo in ["minimo", "massimo"] {
        let riga = detto
            .lines()
            .find(|r| r.trim_start().starts_with(estremo))
            .unwrap_or_else(|| panic!("manca la riga del {estremo}: {detto}"));
        assert_eq!(
            riga.split_whitespace().collect::<Vec<_>>(),
            [estremo, "50", "—", "—", "—", "—"],
            "{detto}"
        );
    }

    // A Giornale written before the chain: a series with no Tmrt has no table.
    fs::write(
        &file,
        "[[serie]]\netichetta = \"angolo\"\nfrazione_illuminata = [0.0, 1.0]\n",
    )
    .unwrap();
    let esito = ombra(&["--lingua", "it", "interroga", file.to_str().unwrap()]);
    assert_eq!(codice(&esito), 0, "{}", errori(&esito));
    let detto = uscita(&esito);
    assert!(detto.contains("angolo:"), "{detto}");
    assert!(!detto.contains("Categoria di stress"), "{detto}");
    assert!(!detto.contains("ora solare"), "{detto}");
}

#[test]
fn interroga_su_un_file_che_non_e_un_giornale_fallisce_con_uno() {
    let dir = tempdir("cli-interroga-storto");
    let file = dir.join("non-un-giornale.toml");
    fs::write(&file, "questo non e' TOML = = =\n").unwrap();
    let esito = ombra(&["--lingua", "it", "interroga", file.to_str().unwrap()]);
    assert_eq!(codice(&esito), 1, "{}", errori(&esito));
}

#[test]
fn il_testo_dei_file_non_arriva_grezzo_al_terminale() {
    // An escape sequence and an override of the reading order, as a file
    // somebody else wrote may carry them, and an accented letter that stays.
    const SPORCO: &str = "caffè \u{1b}[31mROSSO\u{202e}";
    let dir = tempdir("cli-testo-sporco");
    let cartella = dir.to_str().unwrap();
    scrivi_progetto(&dir);
    let mut progetto = ombra::progetto::leggi(&dir).unwrap();
    progetto.punti[0].etichetta = SPORCO.into();
    aggiungi_periodo_senza_meteo(&mut progetto, SPORCO);
    ombra::progetto::scrivi(&dir, &progetto).unwrap();

    let rapporto = uscita(&ombra(&["--lingua", "it", "esegui", cartella]));
    let giornale = rapporto
        .lines()
        .find_map(|r| r.trim().strip_prefix("giornale: "))
        .expect("il rapporto porta il percorso del Giornale");
    let riassunto = uscita(&ombra(&["--lingua", "it", "interroga", giornale]));
    fs::write(dir.join("progetto.toml"), format!("nome = \"{SPORCO}\n")).unwrap();
    let illeggibile = errori(&ombra(&["--lingua", "it", "esegui", cartella]));

    for detto in [&rapporto, &riassunto, &illeggibile] {
        // `{:?}`, so that a failure does not print them raw either.
        assert!(!detto.contains(['\u{1b}', '\u{202e}']), "{detto:?}");
        assert!(
            detto.contains("caffè \u{fffd}[31mROSSO\u{fffd}"),
            "{detto:?}"
        );
    }
}

#[test]
fn si_sostituiscono_solo_i_controlli_e_i_caratteri_che_cambiano_l_ordine() {
    // The ends of the two ranges, and U+2029, U+202F, U+2065 and U+206A, which
    // stand just outside them. U+009B opens an escape sequence with no ESC. The
    // line of a file that an error quotes ends in CR LF if Windows wrote it.
    let esito = ombra(&[
        "--lingua",
        "it",
        "è\n\r\n\t\r\u{7f}\u{9b}\u{2029}\u{202a}\u{202e}\u{202f}\u{2065}\u{2066}\u{2069}\u{206a}°",
    ]);
    let detto = errori(&esito);
    assert!(
        detto.starts_with(
            "errore: «è\n\n\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{2029}\u{fffd}\u{fffd}\u{202f}\
             \u{2065}\u{fffd}\u{fffd}\u{206a}°» non è un comando"
        ),
        "{detto:?}"
    );
}

#[test]
fn esegui_esce_con_uno_se_anche_una_sola_corsa_fallisce() {
    // One exit code covers the whole Progetto; stdout still names every Corsa,
    // the one that succeeded included.
    let dir = tempdir("cli-una-corsa-fallita");
    scrivi_progetto(&dir);
    let mut progetto = ombra::progetto::leggi(&dir).unwrap();
    aggiungi_periodo_senza_meteo(&mut progetto, "non-esiste.epw");
    ombra::progetto::scrivi(&dir, &progetto).unwrap();

    let esito = ombra(&["--lingua", "it", "esegui", dir.to_str().unwrap()]);
    let detto = uscita(&esito);
    assert_eq!(codice(&esito), 1, "{detto}");
    assert!(detto.starts_with("2 Corse in "), "{detto}");
    assert!(
        detto.contains("stato-di-fatto — estate: riuscita"),
        "{detto}"
    );
    assert!(
        detto.contains("stato-di-fatto — senza-meteo: fallita — il file meteo non-esiste.epw"),
        "{detto}"
    );
    assert_eq!(detto.matches("giornale: ").count(), 2, "{detto}");
}

/// A link can lead to another computer, and the text of the path does not show
/// it. One that came with the Progetto is on the way of a relative `meteo` when
/// `ombra` runs from inside the folder, and of a full one when whoever packed the
/// Progetto knew where it would be unpacked. This one stays on this computer.
#[test]
fn su_windows_il_meteo_non_passa_da_un_collegamento() {
    #[cfg(unix)]
    let collega = comune::collega_cartella;
    #[cfg(windows)]
    let collega = comune::crea_giunzione;
    let dir = std::path::absolute(tempdir("cli-meteo-collegato")).unwrap();
    scrivi_progetto(&dir);
    let mut progetto = ombra::progetto::leggi(&dir).unwrap();
    fs::create_dir(dir.join("altrove")).unwrap();
    fs::rename(dir.join("prova.epw"), dir.join("altrove/prova.epw")).unwrap();
    fs::create_dir(dir.join("meteo")).unwrap();
    let rete = dir.join("meteo").join("rete");
    collega(&dir.join("altrove"), &rete);
    // Every case changes the second Periodo, and the first is in order.
    let mut primo = progetto.periodi[0].clone();
    primo.nome = "prima".into();
    primo.meteo = dir.join("altrove/prova.epw");
    progetto.periodi.insert(0, primo);
    let mut esegui_da = |qui: &Path, meteo: &str| {
        progetto.periodi[1].meteo = meteo.into();
        ombra::progetto::scrivi(&dir, &progetto).unwrap();
        Command::new(env!("CARGO_BIN_EXE_ombra"))
            .args(["--lingua", "it", "esegui", "."])
            .current_dir(qui)
            .output()
            .unwrap()
    };

    // A link on the way to the folder the user is in is their own.
    let mio = dir.join("mio");
    collega(&dir, &mio);
    let esito = esegui_da(&mio, "altrove/prova.epw");
    assert_eq!(codice(&esito), 0, "{}", errori(&esito));

    let mut esegui_con = |meteo: &str| esegui_da(&dir, meteo);
    if !cfg!(windows) {
        let esito = esegui_con("meteo/rete/prova.epw");
        assert_eq!(codice(&esito), 0, "{}", errori(&esito));
        return;
    }
    // Windows takes the space off the end of a path, unless it starts with `\\?\`.
    let coda = PathBuf::from(format!(r"\\?\{}\coda ", dir.display()));
    comune::collega_cartella(&dir.join("altrove"), &coda);
    let con_coda = esegui_con("coda /prova.epw");
    // Left there, it would stop whoever deletes the folder from the Explorer.
    fs::remove_dir(&coda).unwrap();
    comune::collega_file(&dir.join("altrove/prova.epw"), &dir.join("prova.epw"));
    let intero = rete.join("prova.epw");
    // From the root of the current drive.
    let senza_disco: PathBuf = intero.components().skip(1).collect();
    for (esito, collegamento) in [
        (con_coda, &dir.join("coda ")),
        (esegui_con("prova.epw"), &dir.join("prova.epw")),
        (esegui_con("meteo/rete/prova.epw"), &rete),
        // The first of two: to look past a link is to follow it.
        (esegui_con("mio/meteo/rete/prova.epw"), &mio),
        (esegui_con(intero.to_str().unwrap()), &rete),
        (esegui_con(senza_disco.to_str().unwrap()), &rete),
        // Windows drops a name and the `..` after it without looking for it: one
        // that no file can have, and one that reads as a drive.
        (esegui_con("a<b/../meteo/rete/prova.epw"), &rete),
        (esegui_con("./Q:/../meteo/rete/prova.epw"), &rete),
        // What follows a `:` is a stream of the file, and the link is the file.
        (esegui_con("prova.epw:x"), &dir.join("prova.epw")),
        (esegui_con("meteo/rete:x/prova.epw"), &rete),
        (esegui_con("meteo/rete::$INDEX_ALLOCATION/prova.epw"), &rete),
    ] {
        let detto = errori(&esito);
        let atteso = format!(
            "«estate» arriva al file meteo da un collegamento, {}: ",
            collegamento.display()
        );
        assert_eq!(codice(&esito), 1, "{atteso}{}", uscita(&esito));
        assert!(detto.contains(&atteso), "{atteso}{detto}");
    }
}

#[test]
fn ogni_comando_che_fallisce_lo_dice_nella_lingua_chiesta() {
    // One row for each error that stops a whole command: reading the `.INX`,
    // converting it, writing the Progetto, running it. The failure of a single
    // Corsa has the next test.
    let dir = tempdir("cli-errori-nelle-due-lingue");
    let buono = fs::read_to_string(scrivi_inx(&dir)).unwrap();
    let con = |nome: &str, da: &str, a: &str| -> String {
        assert!(buono.contains(da), "il modello non ha «{da}»");
        let percorso = dir.join(nome);
        fs::write(&percorso, buono.replace(da, a)).unwrap();
        percorso.to_str().unwrap().to_owned()
    };
    let non_numero = con("non-numero.INX", "<grids-I> 4", "<grids-I> quattro");
    let due_passi = con("due-passi.INX", "<dy> 1.00000", "<dy> 2.00000");
    let una_cella = con("una-cella.INX", "<grids-I> 4", "<grids-I> 1");
    let uscita_dir = dir.join("mai-scritto");
    let uscita_dir = uscita_dir.to_str().unwrap();

    let progetto = dir.join("progetto");
    fs::create_dir(&progetto).unwrap();
    scrivi_progetto(&progetto);
    let manifesto = progetto.join("progetto.toml");
    let testo = fs::read_to_string(&manifesto).unwrap();
    fs::write(&manifesto, testo.replace("nx = 6", "nx = 1")).unwrap();
    let progetto = progetto.to_str().unwrap();

    let casi: [(&[&str], &str, &str); 4] = [
        (
            &["costruisci", &non_numero, uscita_dir],
            "«quattro» non è un numero",
            "'quattro' is not a number",
        ),
        (
            &["costruisci", &due_passi, uscita_dir],
            "la Griglia di OMBRA ha un passo solo",
            "the Griglia of OMBRA has a single step",
        ),
        (
            &["costruisci", &una_cella, uscita_dir],
            "griglia non valida: nx e ny devono essere almeno 2",
            "the Griglia is not valid: nx and ny must be at least 2",
        ),
        (
            &["esegui", progetto],
            "progetto: griglia non valida: nx e ny devono essere almeno 2",
            "Progetto: the Griglia is not valid: nx and ny must be at least 2",
        ),
    ];
    for (comando, italiano, inglese) in casi {
        for (lingua, prefisso, atteso) in [("it", "errore: ", italiano), ("en", "error: ", inglese)]
        {
            let esito = ombra(&[&["--lingua", lingua], comando].concat());
            let detto = errori(&esito);
            assert_eq!(codice(&esito), 1, "{detto}");
            assert!(detto.starts_with(prefisso), "{detto}");
            assert!(
                detto.contains(atteso),
                "{lingua}: manca «{atteso}» in {detto}"
            );
        }
    }
}

#[test]
fn una_corsa_fallita_parla_la_lingua_chiesta_e_il_suo_giornale_italiano() {
    let dir = tempdir("cli-corsa-fallita-in-inglese");
    scrivi_progetto(&dir);
    let mut progetto = ombra::progetto::leggi(&dir).unwrap();
    progetto.periodi[0].meteo = "non-esiste.epw".into();
    ombra::progetto::scrivi(&dir, &progetto).unwrap();

    let esito = ombra(&["--lingua", "en", "esegui", dir.to_str().unwrap()]);
    let detto = uscita(&esito);
    assert_eq!(codice(&esito), 1, "{detto}");
    assert!(
        detto.contains("estate: failed — the weather file non-esiste.epw is not there"),
        "{detto}"
    );
    // The reason quoted in that sentence is an error of its own.
    assert!(!detto.contains("non si legge"), "{detto}");

    // The language of the terminal does not change what the Giornale says.
    let giornale = detto
        .lines()
        .find_map(|r| r.trim().strip_prefix("giornale: "))
        .expect("il rapporto porta il percorso del Giornale");
    let tabella = rileggi(Path::new(giornale));
    let errore = tabella["conclusione"]["errore"].as_str().unwrap();
    assert!(
        errore.starts_with("il file meteo non-esiste.epw non c'è"),
        "{errore}"
    );
}
