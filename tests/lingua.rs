//! The message catalogue. Completeness is the compiler's job — [`Messaggi`] is
//! a struct, and a message added to one language and forgotten in the other
//! does not build — so what is left to test is what the compiler cannot see:
//! that the two constants are not copies of each other, and that the choice of
//! language does what a user expects.

use std::fmt::{Debug, Display};
use std::io;

use ombra::comfort::CategoriaDiStress as C;
use ombra::corsa::{CorsaError, Grandezza, NonAbbinato};
use ombra::da_inx::DaInxError;
use ombra::derivazione::DerivazioneError;
use ombra::dominio::Data;
use ombra::giornale::GiornaleError;
use ombra::inx::InxError;
use ombra::lingua::{Lingua, Messaggi, INGLESE, ITALIANO};
use ombra::meteo::{CampoEpw, MeseGiornoOra, MeteoError};
use ombra::motore::{MotoreError, RasterDelPasso};
use ombra::progetto::{Fuori, GrigliaNonValida, Parte, ProgettoError};

#[test]
fn una_lingua_si_riconosce_dal_prefisso_del_codice() {
    // `it`, `it-IT` and `it_IT.UTF-8` are the same answer: a locale carries a
    // territory and an encoding, and neither changes which language it is.
    for codice in ["it", "IT", "it-IT", "it_IT.UTF-8"] {
        assert_eq!(
            Lingua::dal_codice(codice),
            Some(Lingua::Italiano),
            "{codice}"
        );
    }
    for codice in ["en", "en-GB", "en_US.UTF-8"] {
        assert_eq!(
            Lingua::dal_codice(codice),
            Some(Lingua::Inglese),
            "{codice}"
        );
    }
    for codice in ["de", "fr_FR", "", "C", "POSIX"] {
        assert_eq!(Lingua::dal_codice(codice), None, "{codice}");
    }
}

#[test]
fn l_ambiente_si_legge_nell_ordine_dichiarato() {
    // `OMBRA_LINGUA` wins over the locale, and `LC_ALL` over `LANG`, which is
    // the order the shell itself uses. A user who set the specific variable
    // meant it.
    for variabile in ["OMBRA_LINGUA", "LC_ALL", "LC_MESSAGES", "LANG"] {
        let solo_questa = |nome: &str| (nome == variabile).then(|| "it_IT.UTF-8".to_owned());
        assert_eq!(
            Lingua::dall_ambiente(solo_questa),
            Lingua::Italiano,
            "{variabile}"
        );
    }

    let contrastanti = |nome: &str| match nome {
        "LC_ALL" => Some("en_GB".to_owned()),
        "LANG" => Some("it_IT".to_owned()),
        _ => None,
    };
    assert_eq!(Lingua::dall_ambiente(contrastanti), Lingua::Inglese);
}

#[test]
fn un_ambiente_muto_o_ignoto_parla_inglese() {
    // English and not Italian: someone whose machine is set to a third language
    // is likelier to read English. The project's own documents are where
    // Italian is the default, not the interface.
    assert_eq!(Lingua::dall_ambiente(|_| None), Lingua::Inglese);
    assert_eq!(
        Lingua::dall_ambiente(|_| Some("ja_JP.UTF-8".to_owned())),
        Lingua::Inglese
    );
}

#[test]
fn le_due_lingue_non_sono_la_stessa() {
    // The failure this catches is the one the compiler cannot: a field filled
    // in by copying the other language's text across.
    let coppie = [
        (ITALIANO.uso, INGLESE.uso),
        (ITALIANO.opzioni, INGLESE.opzioni),
        (ITALIANO.comando_assente, INGLESE.comando_assente),
        (ITALIANO.senza_periodi, INGLESE.senza_periodi),
        (ITALIANO.citazione, INGLESE.citazione),
        (ITALIANO.esito, INGLESE.esito),
        (ITALIANO.nessuna_bandiera, INGLESE.nessuna_bandiera),
        (ITALIANO.campi, INGLESE.campi),
        (ITALIANO.campo_senza_dato, INGLESE.campo_senza_dato),
        (ITALIANO.errore, INGLESE.errore),
        (
            ITALIANO.descrizione_costruisci,
            INGLESE.descrizione_costruisci,
        ),
        (ITALIANO.descrizione_esegui, INGLESE.descrizione_esegui),
        (
            ITALIANO.descrizione_interroga,
            INGLESE.descrizione_interroga,
        ),
    ];
    for (italiano, inglese) in coppie {
        assert!(!italiano.trim().is_empty(), "un messaggio italiano è vuoto");
        assert!(!inglese.trim().is_empty(), "un messaggio inglese è vuoto");
        assert_ne!(italiano, inglese, "le due lingue dicono la stessa cosa");
    }
}

#[test]
fn i_messaggi_con_parametri_ci_mettono_dentro_il_parametro() {
    // A parametrised message is a function pointer and not a template with
    // holes: the arity is checked, and the two languages cannot disagree about
    // how many holes there are. What is left to check is that the value gets
    // in at all.
    assert!((ITALIANO.comando_ignoto)("pippo").contains("pippo"));
    assert!((INGLESE.comando_ignoto)("pippo").contains("pippo"));
    assert!((ITALIANO.opzione_ignota)("--boh").contains("--boh"));
    assert!((INGLESE.opzione_ignota)("--boh").contains("--boh"));
    assert!((ITALIANO.corse_eseguite)(4).contains('4'));
    assert!((INGLESE.corse_eseguite)(4).contains('4'));
    let fallita = (ITALIANO.corsa_fallita)("estate", "niente sole");
    assert!(fallita.contains("estate") && fallita.contains("niente sole"));
}

#[test]
fn il_singolare_e_il_plurale_si_accordano() {
    // "1 Corse" and "1 verifiche" are what the first run of the reference case
    // actually printed. A program that cannot count to one reads as one that
    // was not looked at.
    assert!((ITALIANO.corse_eseguite)(1).contains("1 Corsa"));
    assert!((ITALIANO.corse_eseguite)(4).contains("4 Corse"));
    assert!((ITALIANO.verifiche_con_bandiera)(1).contains("1 verifica con"));
    assert!((ITALIANO.verifiche_con_bandiera)(3).contains("3 verifiche con"));
    assert_eq!((ITALIANO.scenari_e_periodi)(1, 1), "1 Scenario, 1 Periodo");
    assert_eq!((ITALIANO.scenari_e_periodi)(2, 3), "2 Scenari, 3 Periodi");

    assert!((INGLESE.corse_eseguite)(1).contains("1 Corsa"));
    assert!((INGLESE.verifiche_con_bandiera)(1).contains("1 check "));
    assert!((INGLESE.verifiche_con_bandiera)(2).contains("2 checks "));
    assert_eq!((INGLESE.scenari_e_periodi)(1, 1), "1 Scenario, 1 Periodo");

    for (testo, atteso) in [
        ((ITALIANO.progetto_terreno)("s", 1, 4), "ha 1 cella,"),
        ((ITALIANO.inx_righe)("zTop", 1, 2), "dichiara 1 riga,"),
        (
            (ITALIANO.inx_colonne)("zTop", 3, 1, 2),
            "dichiara 1 colonna,",
        ),
        ((ITALIANO.meteo_riga_corta)("x.epw", 9, 1, 22), " 1 campo "),
        ((INGLESE.progetto_terreno)("s", 1, 4), "has 1 cell,"),
        ((INGLESE.inx_righe)("zTop", 1, 2), "declares 1 row,"),
        ((INGLESE.inx_colonne)("zTop", 3, 1, 2), "declares 1 column,"),
        ((INGLESE.meteo_riga_corta)("x.epw", 9, 1, 22), " 1 field "),
    ] {
        assert!(testo.contains(atteso), "«{atteso}» manca in «{testo}»");
    }
}

#[test]
fn i_termini_del_dominio_restano_gli_stessi_in_tutte_e_due() {
    // Progetto, Corsa, Periodo, Giornale: the vocabulary of `GLOSSARY.md` is
    // binding, and translating it in the English messages would give an English
    // reader a second set of names for the same things.
    assert!(INGLESE.senza_periodi.contains("Periodo"));
    assert!((INGLESE.corse_eseguite)(4).contains("Corse"));
    assert!((INGLESE.scenari_e_periodi)(2, 2).contains("Scenari"));
    assert!((INGLESE.progetto_scritto)("x").contains("Progetto"));
    assert!((INGLESE.giornale_in)("x").contains("giornale"));
}

#[test]
fn ogni_categoria_ha_un_nome_in_entrambe_le_lingue() {
    for messaggi in [&ITALIANO, &INGLESE] {
        let nomi = messaggi.categorie_di_stress;
        for (i, nome) in nomi.iter().enumerate() {
            assert!(!nome.is_empty(), "categoria {i} senza nome");
            assert_eq!(nomi.iter().filter(|n| *n == nome).count(), 1, "{nome}");
        }
    }
}

#[test]
fn i_mesi_brevi() {
    assert_eq!(ITALIANO.mesi_brevi[5], "giu");
    assert_eq!(INGLESE.mesi_brevi[5], "Jun");
    for messaggi in [&ITALIANO, &INGLESE] {
        assert!(messaggi.mesi_brevi.iter().all(|m| !m.is_empty()));
    }
}

#[test]
fn ogni_categoria_ha_il_suo_nome() {
    let it = [
        (C::CaldoEstremo, "stress da caldo estremo"),
        (C::CaldoMoltoForte, "stress da caldo molto forte"),
        (C::CaldoForte, "stress da caldo forte"),
        (C::CaldoModerato, "stress da caldo moderato"),
        (C::Nessuno, "nessuno stress termico"),
        (C::FreddoLeggero, "leggero stress da freddo"),
        (C::FreddoModerato, "stress da freddo moderato"),
        (C::FreddoForte, "stress da freddo forte"),
        (C::FreddoMoltoForte, "stress da freddo molto forte"),
        (C::FreddoEstremo, "stress da freddo estremo"),
    ];
    let en = [
        (C::CaldoEstremo, "extreme heat stress"),
        (C::CaldoMoltoForte, "very strong heat stress"),
        (C::CaldoForte, "strong heat stress"),
        (C::CaldoModerato, "moderate heat stress"),
        (C::Nessuno, "no thermal stress"),
        (C::FreddoLeggero, "slight cold stress"),
        (C::FreddoModerato, "moderate cold stress"),
        (C::FreddoForte, "strong cold stress"),
        (C::FreddoMoltoForte, "very strong cold stress"),
        (C::FreddoEstremo, "extreme cold stress"),
    ];
    for (categoria, nome) in it {
        assert_eq!(ITALIANO.categorie_di_stress[categoria as usize], nome);
    }
    for (categoria, nome) in en {
        assert_eq!(INGLESE.categorie_di_stress[categoria as usize], nome);
    }
}

/// What the message of `errore` has to carry, in both languages: its
/// parameters, written out. The `match` has no `_` arm, so a new variant of
/// `MotoreError` does not compile here until it says what its message holds.
fn parametri(errore: &MotoreError) -> Vec<&'static str> {
    match errore {
        MotoreError::TroppiStratiDiChioma { .. } => vec!["7"],
        MotoreError::FormaDiversa { raster, .. } => {
            let nome = match raster {
                RasterDelPasso::ChiomeDelloStrato(strato)
                | RasterDelPasso::ZonaTroncoDelloStrato(strato) => *strato,
                _ => "svfalfa",
            };
            vec![nome, "4 × 6", "5 × 8"]
        }
        MotoreError::AnisotropoSenzaMatrici | MotoreError::CampoMancante => vec![],
        MotoreError::Cielo(_) => vec!["testo-del-cielo"],
        MotoreError::Muri(_) => vec!["testo-dei-muri"],
        MotoreError::Passo(_) => vec!["testo-del-passo"],
    }
}

#[test]
fn ogni_errore_del_motore_ha_un_messaggio_in_entrambe_le_lingue() {
    let forma = |raster| MotoreError::FormaDiversa {
        raster,
        trovata: (4, 6),
        attesa: (5, 8),
    };
    let errori = [
        MotoreError::TroppiStratiDiChioma { strati: 7 },
        forma(RasterDelPasso::Svfalfa),
        forma(RasterDelPasso::ChiomeDelloStrato("sempreverdi")),
        forma(RasterDelPasso::ZonaTroncoDelloStrato("sempreverdi")),
        MotoreError::AnisotropoSenzaMatrici,
        MotoreError::CampoMancante,
        MotoreError::Cielo("testo-del-cielo".to_owned()),
        MotoreError::Muri("testo-dei-muri".to_owned()),
        MotoreError::Passo("testo-del-passo".to_owned()),
    ];
    for errore in errori {
        let it = errore.messaggio(&ITALIANO);
        let en = errore.messaggio(&INGLESE);
        assert!(!it.is_empty() && !en.is_empty(), "{errore:?}");
        assert_ne!(it, en, "{errore:?}");
        assert_eq!(errore.to_string(), it, "il Display è in italiano");
        for parametro in parametri(&errore) {
            assert!(it.contains(parametro), "{parametro:?} manca in «{it}»");
            assert!(en.contains(parametro), "{parametro:?} manca in «{en}»");
        }
    }
}

/// What a message has to hold: an Italian text and the English one that answers
/// it. A parameter reads the same in both, and is a pair of equal texts.
type Pezzi = Vec<(&'static str, &'static str)>;

fn uguale(testo: &'static str) -> (&'static str, &'static str) {
    (testo, testo)
}

/// The first sign of Italian left in an English message: one of 24 short words,
/// an accented letter, or «». A text with none of these gets through. The words
/// of the domain and the keys of the files are Italian in both languages, and
/// are not among these.
fn italiano_rimasto(en: &str) -> Option<&str> {
    const PAROLE: [&str; 24] = [
        "il", "lo", "la", "gli", "un", "una", "di", "del", "dell", "della", "dei", "delle", "dal",
        "dalla", "non", "che", "con", "su", "sul", "nel", "nella", "si", "se", "ha",
    ];
    en.split(|c: char| !c.is_alphabetic() && c != '_')
        .find(|parola| PAROLE.contains(parola) || parola.contains(['à', 'è', 'é', 'ì', 'ò', 'ù']))
        .or(en.contains(['«', '»']).then_some("«»"))
}

/// Every one of `errori` says in both languages the `pezzi` it has to. An error
/// made of parameters alone repeats what the system said, and is the only one
/// that may read the same in both. The failures come out all together, one line
/// each.
fn in_entrambe_le_lingue<E: Debug + Display>(
    errori: &[E],
    messaggio: fn(&E, &Messaggi) -> String,
    pezzi: fn(&E) -> Pezzi,
) {
    let mut guasti = Vec::new();
    for errore in errori {
        let (it, en) = (messaggio(errore, &ITALIANO), messaggio(errore, &INGLESE));
        assert_eq!(errore.to_string(), it, "il Display è in italiano");
        let pezzi = pezzi(errore);
        let solo_parametri = pezzi.iter().all(|(in_it, in_en)| in_it == in_en);
        if (it == en) != solo_parametri {
            guasti.push(format!("{errore:?} dice in inglese «{en}»"));
        } else if let Some(parola) = italiano_rimasto(&en) {
            guasti.push(format!("{parola:?} è rimasto in italiano in «{en}»"));
        }
        for (in_it, in_en) in pezzi {
            if !it.contains(in_it) {
                guasti.push(format!("{in_it:?} manca in «{it}»"));
            }
            if !en.contains(in_en) {
                guasti.push(format!("{in_en:?} manca in «{en}»"));
            }
        }
    }
    assert!(guasti.is_empty(), "\n{}", guasti.join("\n"));
}

fn dal_sistema() -> io::Error {
    io::Error::other("causa-1")
}

// Each `match` below has no `_` arm, so a new variant does not compile here
// until it says what its message holds. Nothing asks for it in the list its
// test goes through: left out of there, its texts are never read and the test
// stays green.

fn pezzi_del_progetto(errore: &ProgettoError) -> Pezzi {
    let parte = |parte: Parte| match parte {
        Parte::Terreno => ("il terreno", "the terrain"),
        Parte::Edificio => ("un edificio", "an Edificio"),
        Parte::Superficie => ("una superficie", "a Superficie"),
        Parte::Albero => ("un albero", "an Albero"),
    };
    match errore {
        ProgettoError::Io { .. } | ProgettoError::Sintassi { .. } => {
            vec![uguale("prova.toml: causa-1")]
        }
        ProgettoError::Griglia(perche) => {
            let mut pezzi = vec![("griglia non valida: ", "the Griglia is not valid: ")];
            pezzi.extend(match perche {
                GrigliaNonValida::LatoStretto => {
                    vec![("devono essere almeno 2", "must be at least 2")]
                }
                GrigliaNonValida::Passo(_) => {
                    vec![uguale("-1.5 m, "), ("almeno 0,1 m", "at least 0.1 m")]
                }
                GrigliaNonValida::Rotazione(_) => {
                    vec![
                        ("inf gradi", "inf degrees"),
                        ("non è un angolo", "not an angle"),
                    ]
                }
                GrigliaNonValida::TroppeCelle { .. } => {
                    vec![("7 × 8 celle non entrano", "7 × 8 cells are more than")]
                }
            });
            pezzi
        }
        ProgettoError::Terreno { .. } => vec![
            ("scenario s-1: ", "Scenario s-1: "),
            ("ha 7 celle", "has 7 cells"),
            ("ne vuole 8", "wants 8"),
        ],
        ProgettoError::Nome(_) => vec![("«n-1» non può", "\"n-1\" cannot")],
        ProgettoError::Collegamento(_) => vec![
            uguale("prova.toml: "),
            ("non segue collegamenti", "does not follow symbolic links"),
        ],
        ProgettoError::NomeDuplicato(_) => {
            vec![
                ("«n-1» compare due volte", "\"n-1\" appears twice"),
                ("si sovrascrivono", "would overwrite each other"),
            ]
        }
        ProgettoError::FuoriGriglia(fuori) => {
            let mut pezzi = vec![(
                "cade fuori dall'estensione della Griglia",
                "falls outside the extent of the Griglia",
            )];
            pezzi.extend(match fuori {
                Fuori::Punto(_) => vec![("punto di osservazione 7", "observation point 7")],
                Fuori::Impronta { di, .. } => vec![
                    ("scenario s-1: l'impronta", "Scenario s-1: the footprint"),
                    parte(*di),
                ],
                Fuori::Albero { .. } => vec![("s-1: un albero", "s-1: an Albero")],
            });
            pezzi
        }
        ProgettoError::NonFinito { di, .. } => vec![
            ("scenario s-1: ", "Scenario s-1: NaN m"),
            parte(*di),
            ("ha un'altezza di NaN m", "is not a height"),
            ("dev'essere un numero finito", "must be a finite number"),
        ],
        ProgettoError::OreZero(_) => vec![
            ("«p-1» dura zero ore", "\"p-1\" lasts zero hours"),
            ("porta «ore»", "set \"ore\""),
            uguale("periodi/p-1.toml"),
        ],
        ProgettoError::NomeDiverso { .. } => vec![
            uguale("periodi/p-1.toml: "),
            (
                "il «nome» scritto qui è «p-2»",
                "the \"nome\" written here is \"p-2\"",
            ),
            (
                "progetto.toml chiama questo file «p-1»",
                "progetto.toml calls this file \"p-1\"",
            ),
        ],
        ProgettoError::MeteoInRete { .. } => vec![
            (
                "«p-1» ha un «meteo» che comincia come un percorso di rete",
                "\"p-1\" has a \"meteo\" that starts like a network path",
            ),
            uguale(r", \\server\prova.epw: "),
            ("l'hash della tua password", "the hash of your password"),
            ("Se conosci quel computer", "If you know that computer"),
            ("una lettera come Z:", "a letter such as Z:"),
            (
                "scrivi il percorso nuovo in periodi/p-1.toml",
                "write the new path in periodi/p-1.toml",
            ),
            (
                r"con / al posto di \. Altrimenti",
                r"with / instead of \. Otherwise",
            ),
            ("chiedi il file", "ask whoever gave you"),
        ],
        ProgettoError::MeteoCollegato { .. } => vec![
            (
                "«p-1» arriva al file meteo da un collegamento, rete: ",
                "\"p-1\" reaches its weather file through a link, rete: ",
            ),
            (
                "il percorso completo del file senza passare dal collegamento",
                "the full path of the file without going through the link",
            ),
            uguale("periodi/p-1.toml"),
            (
                r"con / al posto di \. Altrimenti",
                r"with / instead of \. Otherwise",
            ),
            ("chiedi il file", "ask whoever gave you"),
        ],
        ProgettoError::MeteoNonControllato { .. } => vec![
            (
                "«p-1» ha un «meteo» di cui il sistema non lascia controllare il percorso",
                "\"p-1\" has a \"meteo\" whose path the system does not let OMBRA check",
            ),
            uguale(", prova.epw: causa-1. "),
            (
                "potrebbe passare da un collegamento e portare a un altro computer",
                "could go through a link and lead to another computer",
            ),
            (
                "Se l'hai scritto tu, togli la causa dell'errore",
                "If you wrote it yourself, fix the cause of the error",
            ),
            (
                "copia il file in una cartella tua",
                "copy the file to a folder of yours",
            ),
            (
                "scrivi il percorso nuovo in periodi/p-1.toml",
                "write the new path in periodi/p-1.toml",
            ),
            (
                r"con / al posto di \. Altrimenti",
                r"with / instead of \. Otherwise",
            ),
            ("chiedi il file", "ask whoever gave you"),
        ],
        ProgettoError::SogliaDelMuro(_) => vec![
            ("0.3 m non è valida", "0.3 m is not valid"),
            ("almeno 0,5 m", "at least 0.5 m"),
            ("resta a nord", "stays north"),
            uguale("wall_aspect.rs:156"),
            ("«soglia_del_muro_m»", "\"soglia_del_muro_m\""),
            uguale("[scelte]"),
        ],
        ProgettoError::SogliaDelMotore(_) => vec![
            uguale("3.9°"),
            ("da 4 a 45", "from 4 to 45"),
            (
                "3,5 gradi sul banco di prova",
                "3.5 degrees on the test bench",
            ),
            ("Verifica del Motore", "[verifica_motore]"),
            ("«soglia_del_motore_gradi»", "\"soglia_del_motore_gradi\""),
            uguale("[verifiche]"),
        ],
    }
}

#[test]
fn ogni_errore_del_progetto_ha_un_messaggio_in_entrambe_le_lingue() {
    let impronta = |di| {
        ProgettoError::FuoriGriglia(Fuori::Impronta {
            scenario: "s-1".into(),
            di,
        })
    };
    let non_finito = |di| ProgettoError::NonFinito {
        scenario: "s-1".into(),
        quota: f32::NAN,
        di,
    };
    in_entrambe_le_lingue(
        &[
            ProgettoError::Io {
                percorso: "prova.toml".into(),
                causa: dal_sistema(),
            },
            ProgettoError::Sintassi {
                percorso: "prova.toml".into(),
                causa: "causa-1".into(),
            },
            ProgettoError::Griglia(GrigliaNonValida::LatoStretto),
            ProgettoError::Griglia(GrigliaNonValida::Passo(-1.5)),
            ProgettoError::Griglia(GrigliaNonValida::Rotazione(f64::INFINITY)),
            ProgettoError::Griglia(GrigliaNonValida::TroppeCelle { nx: 7, ny: 8 }),
            ProgettoError::Terreno {
                scenario: "s-1".into(),
                attese: 8,
                trovate: 7,
            },
            ProgettoError::Nome("n-1".into()),
            ProgettoError::Collegamento("prova.toml".into()),
            ProgettoError::NomeDuplicato("n-1".into()),
            ProgettoError::FuoriGriglia(Fuori::Punto(7)),
            impronta(Parte::Edificio),
            impronta(Parte::Superficie),
            ProgettoError::FuoriGriglia(Fuori::Albero {
                scenario: "s-1".into(),
            }),
            non_finito(Parte::Terreno),
            non_finito(Parte::Edificio),
            non_finito(Parte::Albero),
            ProgettoError::OreZero("p-1".into()),
            ProgettoError::NomeDiverso {
                percorso: "periodi/p-1.toml".into(),
                manifesto: "p-1".into(),
                scritto: "p-2".into(),
            },
            ProgettoError::MeteoInRete {
                periodo: "p-1".into(),
                meteo: r"\\server\prova.epw".into(),
            },
            ProgettoError::MeteoCollegato {
                periodo: "p-1".into(),
                collegamento: "rete".into(),
            },
            ProgettoError::MeteoNonControllato {
                periodo: "p-1".into(),
                meteo: "prova.epw".into(),
                causa: dal_sistema(),
            },
            ProgettoError::SogliaDelMuro(0.3),
            ProgettoError::SogliaDelMotore(3.9),
        ],
        ProgettoError::messaggio,
        pezzi_del_progetto,
    );
}

fn pezzi_dell_inx(errore: &InxError) -> Pezzi {
    match errore {
        InxError::Io { .. } => vec![
            (
                "il file .INX «prova.inx» non si legge",
                "cannot read INX file 'prova.inx'",
            ),
            uguale(": causa-1"),
        ],
        InxError::NotAnInxFile => vec![
            uguale("<ENVI-MET_Datafile>"),
            ("non è un file .INX", "not an ENVI-met INX file"),
        ],
        InxError::Encrypted { .. } => {
            vec![
                ("livello di cifratura 7", "encryption level 7"),
                (
                    "solo file .INX in chiaro",
                    "only reads plain text INX files",
                ),
            ]
        }
        InxError::MissingTag(_) => {
            vec![(
                "manca il tag obbligatorio <t-1>",
                "missing required tag <t-1>",
            )]
        }
        InxError::UnclosedTag(_) => {
            vec![(
                "manca il tag di chiusura </t-1>",
                "missing closing tag </t-1>",
            )]
        }
        InxError::MissingAttribute { .. } => vec![
            ("matrice <t-1>", "matrix <t-1>"),
            ("manca l'attributo a-1", "missing attribute a-1"),
        ],
        InxError::NotANumber { .. } => vec![
            uguale("tag <t-1>: "),
            ("«v-1» non è un numero", "'v-1' is not a number"),
        ],
        InxError::MatrixRows { .. } => vec![
            ("matrice <t-1>", "matrix <t-1>"),
            ("dataJ dichiara 8 righe", "dataJ declares 8 rows"),
            ("la matrice ne ha 9", "found 9"),
        ],
        InxError::MatrixColumns { .. } => vec![
            ("matrice <t-1>, riga 7", "matrix <t-1> row 7"),
            ("dataI dichiara 8 colonne", "dataI declares 8 columns"),
            ("la riga ne ha 9", "found 9"),
        ],
        InxError::CellNotANumber { .. } => vec![
            (
                "matrice <t-1>, riga 7, colonna 8",
                "matrix <t-1> row 7, column 8",
            ),
            uguale("(i=8, j=9)"),
            ("«v-1» non è un numero", "'v-1' is not a number"),
        ],
        InxError::PlantOutOfGrid { .. } => vec![
            (
                "istanza <3Dplants> #7: f-1 = 8",
                "plant instance #7: f-1 = 8",
            ),
            (
                "fuori dalla griglia (l-1 = 9)",
                "outside the grid (l-1 = 9)",
            ),
        ],
    }
}

#[test]
fn ogni_errore_dell_inx_ha_un_messaggio_in_entrambe_le_lingue() {
    in_entrambe_le_lingue(
        &[
            InxError::Io {
                path: "prova.inx".into(),
                source: dal_sistema(),
            },
            InxError::NotAnInxFile,
            InxError::Encrypted { level: "7".into() },
            InxError::MissingTag("t-1".into()),
            InxError::UnclosedTag("t-1".into()),
            InxError::MissingAttribute {
                tag: "t-1",
                attribute: "a-1",
            },
            InxError::NotANumber {
                tag: "t-1".into(),
                value: "v-1".into(),
            },
            InxError::MatrixRows {
                tag: "t-1",
                expected: 8,
                found: 9,
            },
            InxError::MatrixColumns {
                tag: "t-1",
                row: 7,
                expected: 8,
                found: 9,
            },
            InxError::CellNotANumber {
                tag: "t-1",
                row: 7,
                column: 8,
                j: 9,
                value: "v-1".into(),
            },
            InxError::PlantOutOfGrid {
                index: 7,
                field: "f-1",
                value: 8,
                limit_name: "l-1",
                limit: 9,
            },
        ],
        InxError::messaggio,
        pezzi_dell_inx,
    );
}

#[test]
fn ogni_errore_della_conversione_ha_un_messaggio_in_entrambe_le_lingue() {
    in_entrambe_le_lingue(
        &[
            DaInxError::PassoNonUniforme { dx: 1.5, dy: 2.5 },
            DaInxError::AlberoFuoriGriglia {
                indice: 5,
                i: 6,
                j: 7,
                nx: 8,
                ny: 9,
            },
        ],
        DaInxError::messaggio,
        |errore| match errore {
            DaInxError::PassoNonUniforme { .. } => vec![
                ("dx = 1.5 e dy = 2.5", "dx = 1.5 and dy = 2.5"),
                ("la Griglia di OMBRA", "the Griglia of OMBRA"),
                ("Riesporta il modello", "Export the model again"),
                (
                    "è una scelta del modello, non di OMBRA",
                    "belongs to the model, not to OMBRA",
                ),
            ],
            DaInxError::AlberoFuoriGriglia { .. } => vec![
                ("l'albero #5", "Albero #5"),
                ("cella (6;7)", "cell (6, 7)"),
                ("8 × 9 celle", "8 × 9 cells"),
            ],
        },
    );
}

#[test]
fn ogni_errore_della_derivazione_ha_un_messaggio_in_entrambe_le_lingue() {
    in_entrambe_le_lingue(
        &[DerivazioneError::GrigliaSmisurata { nx: 7, ny: 8 }],
        DerivazioneError::messaggio,
        |errore| match errore {
            DerivazioneError::GrigliaSmisurata { .. } => {
                vec![
                    ("la griglia di 7 × 8 celle", "the Griglia of 7 × 8 cells"),
                    (
                        "non è nemmeno un numero",
                        "is not even a number the machine",
                    ),
                ]
            }
        },
    );
}

#[test]
fn ogni_errore_del_giornale_ha_un_messaggio_in_entrambe_le_lingue() {
    in_entrambe_le_lingue(
        &[
            GiornaleError::Io {
                percorso: "prova.toml".into(),
                causa: dal_sistema(),
            },
            GiornaleError::Sezione {
                sezione: "s-1".into(),
                causa: "causa-1".into(),
            },
            GiornaleError::Collegamento("prova.toml".into()),
        ],
        GiornaleError::messaggio,
        |errore| match errore {
            GiornaleError::Io { .. } => vec![uguale("prova.toml: causa-1")],
            GiornaleError::Sezione { .. } => vec![
                (
                    "la sezione [s-1] non diventa",
                    "the section [s-1] cannot be written as",
                ),
                uguale("TOML: causa-1"),
            ],
            GiornaleError::Collegamento(_) => vec![
                uguale("prova.toml: "),
                ("un collegamento simbolico", "a symbolic link"),
            ],
        },
    );
}

fn campo_epw(campo: CampoEpw) -> (&'static str, &'static str) {
    match campo {
        CampoEpw::Latitudine => ("la latitudine", "the latitude"),
        CampoEpw::Longitudine => ("la longitudine", "the longitude"),
        CampoEpw::FusoOrario => ("il fuso orario", "the time zone"),
        CampoEpw::QuotaDellaStazione => ("la quota della stazione", "the elevation of the station"),
        CampoEpw::Mese => ("il mese", "the month"),
        CampoEpw::Giorno => ("il giorno", "the day"),
        CampoEpw::Ora => ("l'ora", "the hour"),
        CampoEpw::Temperatura => ("la temperatura dell'aria", "the air temperature"),
        CampoEpw::Umidita => ("l'umidità relativa", "the relative humidity"),
        CampoEpw::Pressione => ("la pressione atmosferica", "the atmospheric pressure"),
        CampoEpw::Globale => (
            "la radiazione globale orizzontale",
            "the global horizontal radiation",
        ),
        CampoEpw::Diretta => (
            "la radiazione diretta normale",
            "the direct normal radiation",
        ),
        CampoEpw::Diffusa => (
            "la radiazione diffusa orizzontale",
            "the diffuse horizontal radiation",
        ),
        CampoEpw::DirezioneDelVento => ("la direzione del vento", "the wind direction"),
        CampoEpw::VelocitaDelVento => ("la velocità del vento", "the wind speed"),
    }
}

fn pezzi_del_meteo(errore: &MeteoError) -> Pezzi {
    let alla_riga = ("prova.epw, riga 7: ", "prova.epw, line 7: ");
    match errore {
        MeteoError::NonLeggibile { .. } => vec![(
            "prova.epw: non si legge: causa-1",
            "prova.epw: cannot be read: causa-1",
        )],
        MeteoError::SenzaLuogo { .. } => vec![
            uguale("prova.epw: "),
            (
                "la prima riga non è un LOCATION",
                "the first line is not a LOCATION",
            ),
            ("fuso e quota", "time zone and elevation"),
            ("senza fuso orario", "without a time zone"),
            ("senza quota", "without an elevation"),
        ],
        MeteoError::NonNumerico { campo, .. } => vec![
            alla_riga,
            ("«v-1» non è un numero", "\"v-1\" is not a number"),
            campo_epw(*campo),
        ],
        MeteoError::RigaCorta { .. } => vec![
            alla_riga,
            ("8 campi invece dei 22", "8 fields instead of the 22"),
        ],
        MeteoError::SenzaOre { .. } => {
            vec![(
                "prova.epw: nessuna riga di dati dopo le otto",
                "prova.epw: no line of data after the eight lines",
            )]
        }
        MeteoError::GiornoAssente { giorno: 45, .. } => vec![
            ("nessuna ora del 45/13", "no hour of day 45 of month 13"),
            ("29 febbraio", "29 February"),
        ],
        MeteoError::GiornoAssente { .. } => vec![
            uguale("prova.epw: "),
            ("nessuna ora del 29/2", "no hour of 29 Feb"),
            ("solo i giorni del ritaglio", "only the days that were kept"),
        ],
        MeteoError::MinutoNonOrario { .. } => vec![
            alla_riga,
            ("il campo minuto è «v-1»", "the minute field is \"v-1\""),
            ("0 o 60", "0 or 60"),
            ("solo file orari", "only hourly files"),
        ],
        MeteoError::OraRipetuta { .. } => vec![
            alla_riga,
            ("per il 15/8, ora 9", "for 15 Aug, hour 9"),
            ("la prima è alla riga 6", "the first is at line 6"),
        ],
        MeteoError::FuoriCalendario { campo, .. } => vec![
            alla_riga,
            campo_epw(*campo),
            ("è «v-1»", "is \"v-1\""),
            ("da 1 a 12", "from 1 to 12"),
        ],
        MeteoError::OraFuoriPosto { attesa, .. } if attesa.mese == 2 => vec![
            alla_riga,
            (
                "ci va il 29/2, ora 1 (o il 1/3, ora 1), e c'è il 2/3, ora 1",
                "29 Feb, hour 1 (or 1 Mar, hour 1) goes here, and the line has 2 Mar, hour 1",
            ),
        ],
        MeteoError::OraFuoriPosto { .. } => vec![
            alla_riga,
            (
                "ci va il 15/8, ora 9, e c'è il 15/8, ora 11",
                "15 Aug, hour 9 goes here, and the line has 15 Aug, hour 11",
            ),
        ],
        MeteoError::GiornoMonco { .. } => vec![
            uguale("prova.epw: "),
            ("chiede il 15/8, ora 1", "asks for 15 Aug, hour 1"),
            ("porta il 15/8, ora 13", "carries 15 Aug, hour 13"),
        ],
    }
}

#[test]
fn ogni_errore_del_meteo_ha_un_messaggio_in_entrambe_le_lingue() {
    let percorso = || "prova.epw".into();
    let quando = |giorno, mese, ora| MeseGiornoOra { mese, giorno, ora };
    let fuori_posto = |attesa, trovata| MeteoError::OraFuoriPosto {
        percorso: percorso(),
        riga: 7,
        attesa,
        trovata,
    };
    let assente = |giorno, mese| MeteoError::GiornoAssente {
        percorso: percorso(),
        mese,
        giorno,
    };
    let mut errori = vec![
        MeteoError::NonLeggibile {
            percorso: percorso(),
            causa: "causa-1".into(),
        },
        MeteoError::SenzaLuogo {
            percorso: percorso(),
        },
        MeteoError::RigaCorta {
            percorso: percorso(),
            riga: 7,
            campi: 8,
        },
        MeteoError::SenzaOre {
            percorso: percorso(),
        },
        // A Periodo can ask for a day no calendar has.
        assente(29, 2),
        assente(45, 13),
        MeteoError::MinutoNonOrario {
            percorso: percorso(),
            riga: 7,
            testo: "v-1".into(),
        },
        MeteoError::OraRipetuta {
            percorso: percorso(),
            riga: 7,
            prima: 6,
            mese: 8,
            giorno: 15,
            ora: 9,
        },
        fuori_posto(quando(15, 8, 9), quando(15, 8, 11)),
        // After 28 February the calendar allows two hours.
        fuori_posto(quando(29, 2, 1), quando(2, 3, 1)),
        MeteoError::GiornoMonco {
            percorso: percorso(),
            attesa: quando(15, 8, 1),
            trovata: quando(15, 8, 13),
        },
    ];
    for campo in [CampoEpw::Mese, CampoEpw::Giorno, CampoEpw::Ora] {
        errori.push(MeteoError::FuoriCalendario {
            percorso: percorso(),
            riga: 7,
            campo,
            testo: "v-1".into(),
            massimo: 12,
        });
    }
    for campo in [
        CampoEpw::Latitudine,
        CampoEpw::Longitudine,
        CampoEpw::FusoOrario,
        CampoEpw::QuotaDellaStazione,
        CampoEpw::Temperatura,
        CampoEpw::Umidita,
        CampoEpw::Pressione,
        CampoEpw::Globale,
        CampoEpw::Diretta,
        CampoEpw::Diffusa,
        CampoEpw::DirezioneDelVento,
        CampoEpw::VelocitaDelVento,
    ] {
        errori.push(MeteoError::NonNumerico {
            percorso: percorso(),
            riga: 7,
            campo,
            testo: "v-1".into(),
        });
    }
    in_entrambe_le_lingue(&errori, MeteoError::messaggio, pezzi_del_meteo);
}

fn grandezza(campo: Grandezza) -> (&'static str, &'static str) {
    match campo {
        Grandezza::Temperatura => ("«temperatura»", "\"temperature\""),
        Grandezza::Umidita => ("«umidità»", "\"humidity\""),
        Grandezza::Pressione => ("«pressione»", "\"pressure\""),
        Grandezza::Globale => ("«globale»", "\"global\""),
        Grandezza::Diretta => ("«diretta»", "\"direct\""),
        Grandezza::Diffusa => ("«diffusa»", "\"diffuse\""),
    }
}

fn pezzi_della_corsa(errore: &CorsaError) -> Pezzi {
    match errore {
        CorsaError::DataImpossibile { inizio, .. } if inizio.anno < 1583 => vec![
            (
                "«p-1» comincia il 31/12/1582",
                "\"p-1\" starts on 31 Dec 1582",
            ),
            ("solo dal 1583", "only from 1583"),
        ],
        CorsaError::DataImpossibile { .. } => vec![
            (
                "«p-1» comincia il 29/2/2021",
                "\"p-1\" starts on 29 Feb 2021",
            ),
            ("che non è una data", "which is not a date"),
        ],
        CorsaError::SenzaLatitudine { .. } => vec![
            uguale("EPSG:32633"),
            uguale("(1.5, 2.5)"),
            (
                "EPSG:4326, prima la longitudine, da -180 a 180",
                "EPSG:4326, the longitude first, from -180 to 180",
            ),
            ("la latitudine, da -90 a 90", "the latitude, from -90 to 90"),
        ],
        CorsaError::MeteoNonOrario(_) => {
            vec![(
                "file meteo: prova.epw, riga 7",
                "weather file: prova.epw, line 7",
            )]
        }
        CorsaError::SenzaMeteo { assente: true, .. } => vec![
            (
                "il file meteo prova.epw non c'è",
                "the weather file prova.epw is not there",
            ),
            ("il percorso «meteo»", "the \"meteo\" path"),
            ("(prova.epw: non si legge", "(prova.epw: cannot be read"),
        ],
        CorsaError::SenzaMeteo { assente: false, .. } => vec![
            (
                "il file meteo prova.epw c'è ma non si legge: prova.epw: non si legge",
                "the weather file prova.epw is there but cannot be read: prova.epw: cannot be read",
            ),
            ("Senza fuso orario", "Without a time zone"),
        ],
        CorsaError::MeteoNonAbbinato(perche) => {
            let mut pezzi = vec![("file meteo: ", "weather file: ")];
            pezzi.extend(match perche {
                NonAbbinato::Fuso(_) => vec![
                    ("è 99.5 ore", "is 99.5 hours"),
                    ("entro 24 ore da UTC", "within 24 hours of UTC"),
                ],
                NonAbbinato::FileCorto { .. } => vec![
                    (
                        "il Periodo «p-1» chiede 49 ore dal 15/8",
                        "the Periodo \"p-1\" asks for 49 hours from 15 Aug",
                    ),
                    (
                        "solo per un anno intero, e questo file non lo è",
                        "only when the file is a whole year, and this one is not",
                    ),
                ],
                NonAbbinato::Giorno(_) => {
                    vec![("prova.epw: non si legge", "prova.epw: cannot be read")]
                }
                NonAbbinato::OraNonScrivibile { .. } => vec![(
                    "l'Ora 7 del Periodo «p-1» non si scrive",
                    ": Ora 7 of the Periodo \"p-1\" cannot be written",
                )],
                NonAbbinato::AltroRecord { .. } => vec![
                    ("il record del 15/8 ore 9", "the record of 15 Aug, hour 9,"),
                    (
                        "non è quello dell'Ora 7 del Periodo «p-1»",
                        "does not belong to Ora 7 of the Periodo \"p-1\"",
                    ),
                ],
            });
            pezzi
        }
        CorsaError::MeteoMancante { campo, .. } => vec![
            ("file meteo: manca il valore", "weather file: the value"),
            grandezza(*campo),
            ("dell'Ora o-1", "of the Ora o-1"),
            ("cambia Periodo", "use another Periodo"),
        ],
        CorsaError::ValoreFuoriIntervallo { campo, .. } => vec![
            ("file meteo: il valore", "weather file: the value"),
            grandezza(*campo),
            ("dell'Ora o-1 è -7.5", "of the Ora o-1 is -7.5"),
            (
                "il Weather di monte accetta",
                "the Weather class of solweig accepts",
            ),
            match campo {
                Grandezza::Temperatura => (": ogni numero finito", ": any finite number"),
                Grandezza::Umidita => uguale(": 0–100 %"),
                Grandezza::Pressione => (
                    ": 300–1100 hPa. Il file scrive la pressione in Pa",
                    ": 300–1100 hPa. The file writes the pressure in Pa",
                ),
                Grandezza::Globale | Grandezza::Diretta | Grandezza::Diffusa => {
                    (": 0 W/m² o più", ": 0 W/m² or more")
                }
            },
        ],
        CorsaError::Derivazione(_) => {
            vec![("derivazione: la griglia", "Derivazione: the Griglia")]
        }
        CorsaError::Progetto(_) => vec![("progetto: il nome", "Progetto: the name")],
        CorsaError::Giornale(_) => {
            vec![("giornale: prova.toml: un", "Giornale: prova.toml: a")]
        }
        CorsaError::Motore(_) => vec![("motore: il passo", "Motore: the step")],
    }
}

#[test]
fn ogni_errore_della_corsa_ha_un_messaggio_in_entrambe_le_lingue() {
    let non_leggibile = || MeteoError::NonLeggibile {
        percorso: "prova.epw".into(),
        causa: "causa-1".into(),
    };
    let senza_meteo = |assente| CorsaError::SenzaMeteo {
        file: "prova.epw".into(),
        assente,
        motivo: non_leggibile(),
    };
    let data = |anno, mese, giorno| Data { anno, mese, giorno };
    let mut errori = vec![
        CorsaError::DataImpossibile {
            periodo: "p-1".into(),
            inizio: data(2021, 2, 29),
        },
        CorsaError::DataImpossibile {
            periodo: "p-1".into(),
            inizio: data(1582, 12, 31),
        },
        CorsaError::SenzaLatitudine {
            crs: "EPSG:32633".into(),
            origine: (1.5, 2.5),
        },
        CorsaError::MeteoNonOrario(MeteoError::MinutoNonOrario {
            percorso: "prova.epw".into(),
            riga: 7,
            testo: "30".into(),
        }),
        senza_meteo(true),
        senza_meteo(false),
        CorsaError::MeteoNonAbbinato(NonAbbinato::Fuso(99.5)),
        CorsaError::MeteoNonAbbinato(NonAbbinato::FileCorto {
            periodo: "p-1".into(),
            ore: 49,
            inizio: data(2021, 8, 15),
        }),
        CorsaError::MeteoNonAbbinato(NonAbbinato::Giorno(non_leggibile())),
        CorsaError::MeteoNonAbbinato(NonAbbinato::OraNonScrivibile {
            periodo: "p-1".into(),
            ora: 7,
        }),
        CorsaError::MeteoNonAbbinato(NonAbbinato::AltroRecord {
            periodo: "p-1".into(),
            ora: 7,
            record: MeseGiornoOra {
                mese: 8,
                giorno: 15,
                ora: 9,
            },
        }),
        CorsaError::Derivazione(DerivazioneError::GrigliaSmisurata { nx: 7, ny: 8 }),
        CorsaError::Progetto(ProgettoError::Nome("n-1".into())),
        CorsaError::Giornale(GiornaleError::Collegamento("prova.toml".into())),
        CorsaError::Motore(MotoreError::CampoMancante),
    ];
    let grandezze = [
        Grandezza::Temperatura,
        Grandezza::Umidita,
        Grandezza::Pressione,
        Grandezza::Globale,
        Grandezza::Diretta,
        Grandezza::Diffusa,
    ];
    for campo in grandezze {
        errori.push(CorsaError::MeteoMancante {
            ora: "o-1".into(),
            campo,
        });
        errori.push(CorsaError::ValoreFuoriIntervallo {
            ora: "o-1".into(),
            campo,
            valore: -7.5,
        });
    }
    in_entrambe_le_lingue(&errori, CorsaError::messaggio, pezzi_della_corsa);
}
