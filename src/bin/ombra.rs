//! The command line: build a Progetto, run its Corse, ask a Giornale what it
//! says. Headless, so a parametric study or a continuous-integration job drives
//! it the same way a person does.
//!
//! **No argument-parsing crate.** The interface is bilingual from the first day,
//! and a parser that carries its own help text and its own error messages
//! carries them in one language: the strings that matter most — the ones a user
//! sees when they got the command wrong — would be the ones outside
//! `crate::lingua`. Three commands and half a dozen options do not need a
//! framework, and this way every sentence the program prints comes from the
//! same place.
//!
//! **The command names are not translated**, only the sentences around them.
//! A verb that changed spelling with the environment would break a shell script
//! on somebody else's machine.

use ombra::comfort::categoria_di_stress;
use ombra::corsa;
use ombra::da_inx::progetto_da_inx;
use ombra::dominio::Data;
use ombra::inx::read_inx;
use ombra::lingua::{per_il_terminale, Lingua, Messaggi, COSTRUISCI, ESEGUI, INTERROGA};
use ombra::{ore, progetto};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Wrong usage, told apart from a command that ran and failed. A script can
/// then tell "I called it wrong" from "it called it right and the answer was
/// no".
const USO_SBAGLIATO: u8 = 2;

fn main() -> ExitCode {
    let argomenti: Vec<String> = std::env::args().skip(1).collect();
    // The language is settled before anything can be said, including the
    // complaint about the language itself.
    let (lingua, argomenti) = match separa_lingua(argomenti) {
        Ok(esito) => esito,
        Err(codice) => {
            let m = Lingua::dall_ambiente(|n| std::env::var(n).ok()).messaggi();
            let testo = if codice.is_empty() {
                (m.opzione_senza_valore)("--lingua")
            } else {
                (m.lingua_ignota)(&codice)
            };
            eprintln!("{} {}", m.errore, per_il_terminale(&testo));
            return ExitCode::from(USO_SBAGLIATO);
        }
    };
    let m = lingua.messaggi();

    match esegui(&argomenti, m) {
        Ok(testo) => {
            if !testo.is_empty() {
                println!("{}", per_il_terminale(&testo));
            }
            ExitCode::SUCCESS
        }
        Err(Problema::CorseFallite(rapporto)) => {
            println!("{}", per_il_terminale(&rapporto));
            ExitCode::FAILURE
        }
        Err(Problema::Uso(testo)) => {
            eprintln!("{} {}\n", m.errore, per_il_terminale(&testo));
            eprintln!("{}", aiuto(m));
            ExitCode::from(USO_SBAGLIATO)
        }
        Err(Problema::Fallito(testo)) => {
            eprintln!("{} {}", m.errore, per_il_terminale(&testo));
            ExitCode::FAILURE
        }
    }
}

enum Problema {
    /// The command was not called correctly. The help text follows.
    Uso(String),
    /// The command was called correctly and could not be carried out.
    Fallito(String),
    /// `esegui` went through every Corsa and at least one failed. The text is
    /// the whole report, and goes to stdout as it does when none failed.
    CorseFallite(String),
}

/// Pulls `--lingua <codice>` out of the arguments, wherever it stands.
///
/// It is read before the command because everything else, the complaint about a
/// wrong command included, has to come out in it. `Err` carries the code that
/// was not understood, empty if none was given.
fn separa_lingua(argomenti: Vec<String>) -> Result<(Lingua, Vec<String>), String> {
    let mut lingua = None;
    let mut restanti = Vec::new();
    let mut iteratore = argomenti.into_iter();
    while let Some(argomento) = iteratore.next() {
        match argomento.split_once('=') {
            Some(("--lingua", codice)) => {
                lingua = Some(Lingua::dal_codice(codice).ok_or_else(|| codice.to_owned())?);
            }
            _ if argomento == "--lingua" => {
                let codice = iteratore.next().unwrap_or_default();
                lingua = Some(Lingua::dal_codice(&codice).ok_or(codice)?);
            }
            _ => restanti.push(argomento),
        }
    }
    Ok((
        lingua.unwrap_or_else(|| Lingua::dall_ambiente(|n| std::env::var(n).ok())),
        restanti,
    ))
}

fn aiuto(m: &Messaggi) -> String {
    [
        m.uso,
        "",
        m.descrizione_costruisci,
        m.descrizione_esegui,
        m.descrizione_interroga,
        "",
        m.opzioni,
    ]
    .join("\n")
}

/// The whole program bar the printing, so a test can call it and read what it
/// would have said.
fn esegui(argomenti: &[String], m: &Messaggi) -> Result<String, Problema> {
    if argomenti.iter().any(|a| a == "--versione") {
        return Ok(format!("ombra {}", env!("CARGO_PKG_VERSION")));
    }
    if argomenti.is_empty() || argomenti.iter().any(|a| a == "--aiuto") {
        return Ok(aiuto(m));
    }

    let (comando, resto) = argomenti.split_first().expect("non è vuoto");
    if comando.starts_with('-') {
        return Err(Problema::Uso((m.opzione_ignota)(comando)));
    }
    let posizionali = solo_posizionali(resto, m)?;
    match comando.as_str() {
        COSTRUISCI => costruisci(&posizionali, m),
        ESEGUI => esegui_progetto(&posizionali, m),
        INTERROGA => interroga(&posizionali, m),
        altro => Err(Problema::Uso((m.comando_ignoto)(altro))),
    }
}

/// The arguments of a command, which today are all positional.
///
/// An option none of the commands takes is refused rather than ignored: a
/// misspelt flag that changed nothing and said nothing would be the worst of
/// the three possible answers.
fn solo_posizionali<'a>(resto: &'a [String], m: &Messaggi) -> Result<Vec<&'a str>, Problema> {
    let mut posizionali = Vec::new();
    for argomento in resto {
        if argomento.starts_with("--") {
            return Err(Problema::Uso((m.opzione_ignota)(argomento)));
        }
        posizionali.push(argomento.as_str());
    }
    Ok(posizionali)
}

fn quanti(
    posizionali: &[&str],
    attesi: usize,
    nomi: &[&str],
    m: &Messaggi,
) -> Result<(), Problema> {
    if posizionali.len() < attesi {
        return Err(Problema::Uso((m.manca_argomento)(nomi[posizionali.len()])));
    }
    if let Some(di_troppo) = posizionali.get(attesi) {
        return Err(Problema::Uso((m.argomento_di_troppo)(di_troppo)));
    }
    Ok(())
}

fn costruisci(posizionali: &[&str], m: &Messaggi) -> Result<String, Problema> {
    quanti(
        posizionali,
        2,
        &[m.argomento_modello, m.argomento_cartella],
        m,
    )?;
    let (modello, cartella) = (Path::new(posizionali[0]), PathBuf::from(posizionali[1]));

    let letto = read_inx(modello).map_err(|e| Problema::Fallito(e.messaggio(m)))?;
    // The name of the Progetto is the folder's, and the name of the Scenario is
    // the model file's: an `.INX` carries a `location.name` that in the
    // reference case says `bergamo` for a model of Bastia Umbra.
    let nome_progetto = nome_di(&cartella).unwrap_or("progetto");
    let nome_scenario = nome_di(modello).unwrap_or("scenario");
    let progetto = progetto_da_inx(&letto, nome_progetto, nome_scenario)
        .map_err(|e| Problema::Fallito(e.messaggio(m)))?;
    progetto::scrivi(&cartella, &progetto).map_err(|e| Problema::Fallito(e.messaggio(m)))?;

    let mut righe = vec![
        (m.progetto_scritto)(&cartella.display().to_string()),
        (m.scenari_e_periodi)(progetto.scenari.len(), progetto.periodi.len()),
    ];
    // An `.INX` holds geometry and no weather, so the Progetto it builds has no
    // Periodo and nothing to run yet. Saying so here is cheaper than letting
    // `esegui` report zero Corse and leaving the user to work out why.
    if progetto.periodi.is_empty() {
        righe.push(m.senza_periodi.to_owned());
    }
    Ok(righe.join("\n"))
}

/// The stem of a path, when it has one that is not empty.
fn nome_di(percorso: &Path) -> Option<&str> {
    percorso
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
}

fn esegui_progetto(posizionali: &[&str], m: &Messaggi) -> Result<String, Problema> {
    quanti(posizionali, 1, &[m.argomento_cartella], m)?;
    let rapporto =
        corsa::esegui_progetto(posizionali[0]).map_err(|e| Problema::Fallito(e.messaggio(m)))?;

    let mut righe = vec![format!(
        "{} {}",
        (m.corse_eseguite)(rapporto.corse.len()),
        (m.tempo_totale)(rapporto.tempo_totale.as_secs_f64())
    )];
    for corsa in &rapporto.corse {
        righe.push(match &corsa.errore {
            None => (m.corsa_riuscita)(&corsa.etichetta),
            Some(errore) => (m.corsa_fallita)(&corsa.etichetta, &errore.messaggio(m)),
        });
        righe.push((m.giornale_in)(&corsa.giornale.display().to_string()));
    }
    let testo = righe.join("\n");
    if rapporto.corse.iter().any(|corsa| corsa.errore.is_some()) {
        return Err(Problema::CorseFallite(testo));
    }
    Ok(testo)
}

fn interroga(posizionali: &[&str], m: &Messaggi) -> Result<String, Problema> {
    quanti(posizionali, 1, &["<giornale.toml>"], m)?;
    let testo = std::fs::read_to_string(posizionali[0])
        .map_err(|e| Problema::Fallito(format!("{}: {e}", posizionali[0])))?;
    let tabella: toml::Table =
        toml::from_str(&testo).map_err(|e| Problema::Fallito(e.to_string()))?;
    Ok(riassunto(&tabella, m))
}

/// What a Giornale says, in the order a reader needs it: what to cite, how it
/// ended, what raised a flag, and only then the numbers.
fn riassunto(tabella: &toml::Table, m: &Messaggi) -> String {
    let stringa = |sezione: &str, chiave: &str| {
        tabella
            .get(sezione)
            .and_then(|s| s.get(chiave))
            .and_then(|v| v.as_str())
    };
    let mut righe = Vec::new();
    if let Some(citazione) = stringa("corsa", "citazione") {
        righe.push(format!("{} {citazione}", m.citazione));
    }
    // A Giornale with no `[conclusione]` is a Corsa that did not finish, and
    // the absence is the answer: nothing is invented in its place.
    righe.push(match stringa("conclusione", "esito") {
        Some(esito) => format!("{} {esito}", m.esito),
        None => format!("{} —", m.esito),
    });

    let campi = tabella
        .get("campo")
        .and_then(|c| c.as_array())
        .map(|a| a.as_slice())
        .unwrap_or_default();
    let con_bandiera = campi
        .iter()
        .filter(|c| {
            c.get("fuori_intervallo").and_then(|v| v.as_bool()) == Some(true)
                || c.get("bandiera").and_then(|v| v.as_bool()) == Some(true)
        })
        .count()
        + [
            "verifica_ombra",
            "verifica_lunghezza_ombra",
            "verifica_motore",
            "verifica_due_ombre",
            "verifica_notte_buia",
            "verifica_cielo_aperto",
        ]
        .iter()
        .filter(|sezione| {
            tabella
                .get(**sezione)
                .and_then(|v| v.get("bandiera"))
                .and_then(|v| v.as_bool())
                == Some(true)
        })
        .count();
    righe.push(if con_bandiera == 0 {
        m.nessuna_bandiera.to_owned()
    } else {
        (m.verifiche_con_bandiera)(con_bandiera)
    });
    let motore_verificato = tabella
        .get("verifica_motore")
        .and_then(|v| v.get("eseguita"))
        .and_then(|v| v.as_bool());
    if motore_verificato == Some(false) {
        righe.push(m.motore_non_verificato.to_owned());
    }

    // What the views need to write an Ora as a day and an interval: the start
    // of the Periodo, and the list of Ore the extremes of a field point into.
    // Read by name: `Data` refuses a name it does not know, as a Progetto must.
    let inizio = tabella
        .get("periodo")
        .and_then(|p| p.get("inizio"))
        .and_then(|v| {
            let numero = |nome: &str| v.get(nome).and_then(|n| n.as_integer());
            Some(Data {
                anno: numero("anno")?.try_into().ok()?,
                mese: numero("mese")?.try_into().ok()?,
                giorno: numero("giorno")?.try_into().ok()?,
            })
        });
    let intervalli: Vec<&str> = tabella
        .get("ore")
        .and_then(|o| o.get("intervalli"))
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();

    let serie = tabella
        .get("serie")
        .and_then(|s| s.as_array())
        .map(|a| a.as_slice())
        .unwrap_or_default();
    if !serie.is_empty() {
        righe.push(m.punti.to_owned());
        for una in serie {
            let etichetta = una.get("etichetta").and_then(|v| v.as_str()).unwrap_or("—");
            let ore: Vec<f64> = una
                .get("frazione_illuminata")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|v| v.as_float()).collect())
                .unwrap_or_default();
            // The sum of the hourly lit fractions, which is the hours of sun of
            // that cell: the same number the map carries, read the other way
            // round. The sky view factor beside it does not change with the
            // hour, so it is one number and not a sum.
            let cielo = una
                .get("sky_view_factor")
                .and_then(|v| v.as_float())
                .unwrap_or(f64::NAN);
            righe.push((m.punto_sole_e_cielo)(
                etichetta,
                ore.iter().sum(),
                ore.len(),
                cielo * 100.0,
            ));
            righe.extend(tabella_della_serie(tabella, una, inizio, m));
        }
    }

    // The count and not the series: a Punto with no cell has no series either.
    let punti_dichiarati = tabella
        .get("punti")
        .and_then(|p| p.get("dichiarati"))
        .and_then(|v| v.as_integer());
    if !campi.is_empty() {
        righe.push(m.campi.to_owned());
        for campo in campi {
            let nome = campo.get("campo").and_then(|v| v.as_str()).unwrap_or("—");
            let unita = campo.get("unita").and_then(|v| v.as_str()).unwrap_or("");
            let numero = |chiave: &str| campo.get(chiave).and_then(|v| v.as_float());
            let riga = match (numero("minimo"), numero("massimo"), numero("media")) {
                // A field computed Ora by Ora says where and when its
                // extremes fell, and that is a table of its own.
                (Some(_), Some(_), Some(media)) if campo.get("ora_del_minimo").is_some() => {
                    righe.extend(tabella_del_campo(
                        campo,
                        nome,
                        unita,
                        &intervalli,
                        inizio,
                        m,
                    ));
                    format!("    {:<8}  {media:>10}", m.righe_degli_estremi[2])
                }
                (Some(minimo), Some(massimo), Some(media)) => {
                    format!("  {nome}: {minimo} … {massimo}, {media} {unita}")
                }
                // No minimum was invented for a field with nothing in it, and
                // none is invented here either.
                _ if punti_dichiarati == Some(0) && nome.ends_with(" ai Punti") => {
                    format!("  {nome}: {}", m.campo_senza_punti)
                }
                _ => format!("  {nome}: {}", m.campo_senza_dato),
            };
            righe.push(riga);
        }
    }
    righe.join("\n")
}

/// The day and the interval of an Ora, or two dashes when the Giornale does not
/// say when its Periodo starts.
fn vista_dell_ora(inizio: Option<Data>, ora: usize, m: &Messaggi) -> (String, String) {
    inizio
        .zip(u32::try_from(ora).ok())
        .and_then(|(inizio, ora)| ore::vista(inizio, ora, m))
        .unwrap_or_else(|| ("—".to_owned(), "—".to_owned()))
}

/// A Punto's Tmrt and UTCI Ora by Ora, with the Categoria di stress beside the
/// UTCI: the tabular view of the series the Giornale keeps as arrays. Nothing
/// when the series has no Tmrt, as a Giornale written before the chain has not.
fn tabella_della_serie(
    giornale: &toml::Table,
    serie: &toml::Value,
    inizio: Option<Data>,
    m: &Messaggi,
) -> Vec<String> {
    let numeri = |chiave: &str| -> Vec<f64> {
        serie
            .get(chiave)
            .and_then(|v| v.as_array())
            .map(|a| a.iter().map(|v| v.as_float().unwrap_or(f64::NAN)).collect())
            .unwrap_or_default()
    };
    let (tmrt, utci) = (numeri("temperatura_media_radiante"), numeri("utci"));
    if tmrt.is_empty() {
        return Vec::new();
    }
    let testo = |sezione: &str, chiave: &str| giornale.get(sezione).and_then(|s| s.get(chiave));
    let etichetta = serie
        .get("etichetta")
        .and_then(|v| v.as_str())
        .unwrap_or("—");
    let periodo = testo("periodo", "nome")
        .and_then(|v| v.as_str())
        .unwrap_or("—");
    let fuso = testo("sole", "fuso_ore")
        .and_then(|v| v.as_float())
        .and_then(ore::fuso_utc)
        .unwrap_or_else(|| "—".to_owned());
    let anno = inizio.map_or_else(|| "—".to_owned(), |d| d.anno.to_string());
    // A UTCI with no wind is NaN: it gets a dash and no Categoria, because the
    // Categoria of a NaN would be the coldest one, which is a lie.
    let gradi = |valore: Option<&f64>| match valore {
        Some(v) if !v.is_nan() => format!("{v:.1}"),
        _ => "—".to_owned(),
    };
    let [giorno, ora, colonna_tmrt, colonna_utci, categoria] = m.colonne_della_serie;
    let mut righe = vec![
        (m.serie_del_punto)(etichetta, periodo, &anno, &fuso),
        format!("    {giorno:<8}  {ora:<6}  {colonna_tmrt:>7}  {colonna_utci:>7}  {categoria}"),
    ];
    for (indice, valore) in tmrt.iter().enumerate() {
        let (giorno, ora) = vista_dell_ora(inizio, indice, m);
        let categoria = utci.get(indice).filter(|u| !u.is_nan()).map_or("—", |&u| {
            m.categorie_di_stress[categoria_di_stress(u) as usize]
        });
        righe.push(format!(
            "    {giorno:<8}  {ora:<6}  {:>7}  {:>7}  {categoria}",
            gradi(Some(valore)),
            gradi(utci.get(indice)),
        ));
    }
    righe
}

/// The minimum and the maximum of a field with the Ora and the cell they fell
/// in, `(riga, colonna)` with row zero northernmost as the Giornale writes it.
/// The row of the mean is the caller's, so the table ends where the field does.
fn tabella_del_campo(
    campo: &toml::Value,
    nome: &str,
    unita: &str,
    intervalli: &[&str],
    inizio: Option<Data>,
    m: &Messaggi,
) -> Vec<String> {
    let [valore, giorno, ora, riga, colonna] = m.colonne_degli_estremi;
    let mut righe = vec![
        format!("  {nome} ({unita}):"),
        format!(
            "    {:<8}  {valore:>10}  {giorno:<8}  {ora:<6}  {riga:>16}  {colonna:>7}",
            ""
        ),
    ];
    for (estremo, etichetta) in ["minimo", "massimo"].into_iter().zip(m.righe_degli_estremi) {
        let numero = campo
            .get(estremo)
            .and_then(|v| v.as_float())
            .map_or_else(|| "—".to_owned(), |v| v.to_string());
        let (giorno, ora) = campo
            .get(format!("ora_del_{estremo}"))
            .and_then(|v| v.as_str())
            .and_then(|iso| intervalli.iter().position(|i| *i == iso))
            .map_or_else(
                || ("—".to_owned(), "—".to_owned()),
                |indice| vista_dell_ora(inizio, indice, m),
            );
        let cella: Vec<String> = campo
            .get(format!("cella_del_{estremo}"))
            .and_then(|v| v.as_array())
            .map(|a| a.iter().map(|v| v.to_string()).collect())
            .unwrap_or_default();
        let (riga, colonna) = match cella.as_slice() {
            [riga, colonna] => (riga.as_str(), colonna.as_str()),
            _ => ("—", "—"),
        };
        righe.push(format!(
            "    {etichetta:<8}  {numero:>10}  {giorno:<8}  {ora:<6}  {riga:>16}  {colonna:>7}"
        ));
    }
    righe
}
