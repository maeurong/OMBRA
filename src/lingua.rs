//! Every string the interface shows, in both languages, in one place.
//!
//! The rule is [`CLAUDE.md`](../CLAUDE.md)'s: **no string is nested in the
//! code**. A message written where it is printed is a message that exists in
//! one language, and adding the second one later means finding all of them —
//! which is the moment a project decides it is monolingual after all.
//!
//! There is no framework and no catalogue file to load. [`Messaggi`] is a
//! struct, the two languages are two constants of it, and a message added to
//! one and forgotten in the other does not compile. That is the whole
//! mechanism, and it buys the only guarantee that matters here: the two
//! languages cannot drift apart.
//!
//! **Tmrt, UTCI and *sky view factor* are the same in both**, and so are the
//! names of the domain, like Progetto and Corsa, which stay Italian in the
//! English texts. Of the domain only the Punti di osservazione and the ten
//! Categorie di stress are translated.

use std::fmt;

use crate::corsa::Grandezza;
use crate::meteo::CampoEpw;
use crate::motore::RasterDelPasso;
use crate::progetto::Parte;

/// Rows and columns of a raster.
type Forma = (usize, usize);

/// The text with U+FFFD in place of every control character but the newline,
/// and of the nine explicit directional ones, which change the reading order.
/// CR LF, the line end of a file written on Windows, becomes a newline.
///
/// Names, labels, paths and the lines of a broken TOML come from files somebody
/// else may have written, and an escape sequence among them could recolour the
/// screen, rewrite a line or reach the clipboard. Unlike `citato` in `meteo`,
/// which quotes one field, this keeps the accents and cuts nothing.
pub fn per_il_terminale(testo: &str) -> String {
    testo.replace("\r\n", "\n").replace(
        |c: char| {
            (c.is_control() && c != '\n')
                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        },
        "\u{fffd}",
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lingua {
    Italiano,
    Inglese,
}

impl Lingua {
    /// The language named by a code, `None` for one this program does not have.
    ///
    /// Only the two, and by prefix: `it`, `it-IT`, `it_IT.UTF-8` are the same
    /// answer.
    pub fn dal_codice(codice: &str) -> Option<Self> {
        let codice = codice.to_ascii_lowercase();
        if codice.starts_with("it") {
            Some(Self::Italiano)
        } else if codice.starts_with("en") {
            Some(Self::Inglese)
        } else {
            None
        }
    }

    /// The language of the environment, English when it says nothing this
    /// program understands.
    ///
    /// English and not Italian: a user whose machine is set to a third language
    /// is more likely to read English than Italian, and the project's own
    /// documents are the place where Italian is the default.
    pub fn dall_ambiente(variabili: impl Fn(&str) -> Option<String>) -> Self {
        ["OMBRA_LINGUA", "LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .find_map(|nome| variabili(nome).and_then(|v| Self::dal_codice(&v)))
            .unwrap_or(Self::Inglese)
    }

    pub fn messaggi(self) -> &'static Messaggi {
        match self {
            Self::Italiano => &ITALIANO,
            Self::Inglese => &INGLESE,
        }
    }
}

impl fmt::Display for Lingua {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Italiano => "it",
            Self::Inglese => "en",
        })
    }
}

/// What the command line says, in one language.
///
/// Parametrised messages are function pointers rather than templates with
/// placeholders: a template is a string whose arity nothing checks, and the
/// two languages would be free to disagree about how many holes it has.
pub struct Messaggi {
    pub uso: &'static str,
    pub descrizione_costruisci: &'static str,
    pub descrizione_esegui: &'static str,
    pub descrizione_interroga: &'static str,
    pub opzioni: &'static str,

    pub comando_assente: &'static str,
    pub comando_ignoto: fn(&str) -> String,
    pub opzione_ignota: fn(&str) -> String,
    pub opzione_senza_valore: fn(&str) -> String,
    pub argomento_di_troppo: fn(&str) -> String,
    pub manca_argomento: fn(&str) -> String,
    /// The two arguments `manca_argomento` can name, as the usage lines write
    /// them. The third, `<giornale.toml>`, is the same in both languages.
    pub argomento_modello: &'static str,
    pub argomento_cartella: &'static str,
    pub lingua_ignota: fn(&str) -> String,

    pub progetto_scritto: fn(&str) -> String,
    pub scenari_e_periodi: fn(usize, usize) -> String,
    pub senza_periodi: &'static str,

    pub corse_eseguite: fn(usize) -> String,
    pub tempo_totale: fn(f64) -> String,
    pub corsa_riuscita: fn(&str) -> String,
    pub corsa_fallita: fn(&str, &str) -> String,
    pub giornale_in: fn(&str) -> String,

    pub citazione: &'static str,
    pub esito: &'static str,
    pub verifiche_con_bandiera: fn(usize) -> String,
    pub nessuna_bandiera: &'static str,
    /// `[verifica_motore]` found no pair to measure, so its flag says nothing.
    pub motore_non_verificato: &'static str,
    pub campi: &'static str,
    pub campo_senza_dato: &'static str,
    /// For the fields that exist only at the Punti di osservazione.
    pub campo_senza_punti: &'static str,
    pub punti: &'static str,
    /// The label of a Punto, its hours in the sun, the hours of the Periodo,
    /// and the per cent of the sky it sees.
    pub punto_sole_e_cielo: fn(&str, f64, usize, f64) -> String,
    /// The heading of a Punto's hourly table: its label, the Periodo, the year
    /// of `Periodo.inizio`, and the offset the Ore are written in, "UTC+1".
    pub serie_del_punto: fn(&str, &str, &str, &str) -> String,
    /// The columns of a Punto's hourly table: day, Ora, Tmrt, UTCI, Categoria.
    pub colonne_della_serie: [&'static str; 5],
    /// The columns of a field's table: value, day, Ora, row, column.
    pub colonne_degli_estremi: [&'static str; 5],
    /// The rows of a field's table: minimum, maximum, mean.
    pub righe_degli_estremi: [&'static str; 3],

    /// The ten Categorie di stress, in the order of `CategoriaDiStress`.
    pub categorie_di_stress: [&'static str; 10],
    /// "gen".."dic" / "Jan".."Dec".
    pub mesi_brevi: [&'static str; 12],

    /// The Motore's refusals, one message for each `MotoreError`.
    pub motore_troppi_strati: fn(usize) -> String,
    /// The name of the raster, its shape, the shape of the surface model.
    pub motore_forma_diversa: fn(&str, Forma, Forma) -> String,
    pub motore_anisotropo_senza_matrici: &'static str,
    pub motore_campo_mancante: &'static str,
    /// What the kernel said, for each of the three places it can refuse.
    pub motore_cielo_rifiutato: fn(&str) -> String,
    pub motore_muri_rifiutati: fn(&str) -> String,
    pub motore_passo_rifiutato: fn(&str) -> String,
    /// The two rasters of a canopy layer, which the layer's name tells apart.
    pub motore_chiome_dello_strato: fn(&str) -> String,
    pub motore_zona_tronco_dello_strato: fn(&str) -> String,

    /// A date without its year, from the day and the month. A Periodo can ask
    /// for month 13, so the month may not be one.
    pub giorno_e_mese: fn(u32, u32) -> String,

    /// The errors of the Progetto, as `ProgettoError` tells them apart. The
    /// first takes what is wrong with the Griglia: one of the four after it.
    pub progetto_griglia: fn(&str) -> String,
    pub progetto_lato_stretto: &'static str,
    pub progetto_passo: fn(f64) -> String,
    pub progetto_rotazione: fn(f64) -> String,
    pub progetto_troppe_celle: fn(usize, usize) -> String,
    /// The Scenario, the cells its terrain has, the cells the Griglia wants.
    pub progetto_terreno: fn(&str, usize, usize) -> String,
    pub progetto_terreno_oltre_il_limite: fn(usize) -> String,
    pub progetto_nome: fn(&str) -> String,
    pub progetto_collegamento: fn(&str) -> String,
    pub progetto_nome_duplicato: fn(&str) -> String,
    /// The file, the name written in it, and the one the manifest has for it.
    pub progetto_nome_diverso: fn(&str, &str, &str) -> String,
    pub progetto_punto_fuori: fn(u32) -> String,
    /// The Scenario, and the `parte_dello_scenario` that has the footprint.
    pub progetto_impronta_fuori: fn(&str, &str) -> String,
    pub progetto_albero_fuori: fn(&str) -> String,
    /// The Scenario, the height, and the `parte_dello_scenario` that has it.
    pub progetto_non_finito: fn(&str, f32, &str) -> String,
    pub progetto_ore_zero: fn(&str) -> String,
    /// The Periodo and the path of its weather file.
    pub progetto_meteo_di_rete: fn(&str, &str) -> String,
    /// The Periodo and the link its weather file is reached through.
    pub progetto_meteo_collegato: fn(&str, &str) -> String,
    /// The Periodo, the path of its weather file, and what the system said.
    pub progetto_meteo_non_controllato: fn(&str, &str, &str) -> String,
    pub progetto_soglia_del_muro: fn(f64) -> String,
    pub progetto_soglia_del_motore: fn(f64) -> String,
    pub parte_dello_scenario: fn(Parte) -> &'static str,

    /// The errors of the `.INX`, one message for each `InxError`. A message
    /// about a tag takes it first.
    pub inx_non_leggibile: fn(&str, &str) -> String,
    pub inx_senza_radice: &'static str,
    pub inx_cifrato: fn(&str) -> String,
    pub inx_tag_mancante: fn(&str) -> String,
    pub inx_tag_non_chiuso: fn(&str) -> String,
    pub inx_attributo_mancante: fn(&str, &str) -> String,
    pub inx_non_numerico: fn(&str, &str) -> String,
    /// The rows the matrix declares and the rows it has.
    pub inx_righe: fn(&str, usize, usize) -> String,
    /// The row, the columns the matrix declares and the columns the row has.
    pub inx_colonne: fn(&str, usize, usize, usize) -> String,
    /// The row, the column, the `j` of the row, and what is written there.
    pub inx_cella_non_numerica: fn(&str, usize, usize, usize, &str) -> String,
    /// The number of the instance, the name and the value of the field, the name
    /// and the value of the grid size it is checked against.
    pub inx_istanza_fuori: fn(usize, &str, usize, &str, usize) -> String,

    /// The errors of the conversion, one message for each `DaInxError`: the
    /// two steps; the number of the Albero, its cell, the shape of the Griglia.
    pub da_inx_passo_non_uniforme: fn(f64, f64) -> String,
    pub da_inx_albero_fuori: fn(usize, (usize, usize), (usize, usize)) -> String,

    pub derivazione_griglia_smisurata: fn(usize, usize) -> String,

    /// The errors of the Giornale: the section and what TOML said of it; the
    /// path of the link.
    pub giornale_sezione: fn(&str, &str) -> String,
    pub giornale_collegamento: fn(&str) -> String,

    /// The errors of the weather file, one message for each `MeteoError`. The
    /// file comes first in all of them, and then the line, where there is one.
    pub meteo_non_leggibile: fn(&str, &str) -> String,
    pub meteo_senza_luogo: fn(&str) -> String,
    /// What is written there, and the `campo_epw` that goes there.
    pub meteo_non_numerico: fn(&str, usize, &str, &str) -> String,
    /// The fields the line has and the fields OMBRA needs.
    pub meteo_riga_corta: fn(&str, usize, usize, usize) -> String,
    pub meteo_senza_ore: fn(&str) -> String,
    /// The day, as `giorno_e_mese` writes it.
    pub meteo_giorno_assente: fn(&str, &str) -> String,
    pub meteo_minuto_non_orario: fn(&str, usize, &str) -> String,
    /// The hour, as `meteo_quando` writes it, and the line it is first at.
    pub meteo_ora_ripetuta: fn(&str, usize, &str, usize) -> String,
    /// The `campo_epw`, what is written there, and its highest value.
    pub meteo_fuori_calendario: fn(&str, usize, &str, &str, u32) -> String,
    /// The hour that goes there and the hour that is there.
    pub meteo_ora_fuori_posto: fn(&str, usize, &str, &str) -> String,
    /// The hour the Periodo asks for and the hour the file has.
    pub meteo_giorno_monco: fn(&str, &str, &str) -> String,
    /// The day, as `giorno_e_mese` writes it, and the hour.
    pub meteo_quando: fn(&str, u32) -> String,
    /// Two hours, either of which would do.
    pub meteo_oppure: fn(&str, &str) -> String,
    pub campo_epw: fn(CampoEpw) -> &'static str,

    /// The errors of a Corsa, as `CorsaError` tells them apart. The Periodo, the
    /// day, as `giorno_e_mese` writes it, and the year.
    pub corsa_data_impossibile: fn(&str, &str, i32) -> String,
    pub corsa_prima_del_calendario: fn(&str, &str, i32) -> String,
    pub corsa_senza_latitudine: fn(&str, (f64, f64)) -> String,
    /// The weather file and what its reader said.
    pub corsa_meteo_assente: fn(&str, &str) -> String,
    pub corsa_meteo_illeggibile: fn(&str, &str) -> String,
    /// The `grandezza`, and the Ora.
    pub corsa_valore_mancante: fn(&str, &str) -> String,
    /// The `grandezza`, the Ora, the value, and the `intervallo_ammesso` it is
    /// out of.
    pub corsa_valore_fuori_intervallo: fn(&str, &str, f64, &str) -> String,
    pub corsa_fuso: fn(f64) -> String,
    /// The Periodo, its hours, its first day.
    pub corsa_file_corto: fn(&str, u32, &str) -> String,
    /// The Ora and its Periodo.
    pub corsa_ora_non_scrivibile: fn(u32, &str) -> String,
    /// The day and the hour of the record, the Ora and its Periodo.
    pub corsa_altro_record: fn(&str, u32, u32, &str) -> String,
    /// What the error of a Corsa comes from, ahead of its message.
    pub corsa_file_meteo: &'static str,
    pub corsa_derivazione: &'static str,
    pub corsa_progetto: &'static str,
    pub corsa_giornale: &'static str,
    pub corsa_motore: &'static str,
    pub grandezza: fn(Grandezza) -> &'static str,
    /// `Grandezza::ammesso`, with its unit.
    pub intervallo_ammesso: fn(Grandezza) -> String,

    pub errore: &'static str,
}

impl Messaggi {
    /// How a message of the Motore names a raster of the step.
    ///
    /// The identifiers are the names of the fields the step reads, the same in
    /// both languages; the two rasters of a canopy layer are told apart by the
    /// layer's name.
    pub fn raster(&self, raster: RasterDelPasso) -> String {
        use RasterDelPasso as R;
        let nome = match raster {
            R::ChiomeDelloStrato(strato) => return (self.motore_chiome_dello_strato)(strato),
            R::ZonaTroncoDelloStrato(strato) => {
                return (self.motore_zona_tronco_dello_strato)(strato)
            }
            R::Costruite => "costruite",
            R::MuriAltezza => "muri.altezza",
            R::MuriOrientamentoGradi => "muri.orientamento_gradi",
            R::Svfalfa => "svfalfa",
            R::SuoloAlbedo => "suolo.albedo",
            R::SuoloEmissivita => "suolo.emissivita",
            R::SuoloTgk => "suolo.tgk",
            R::SuoloTstart => "suolo.tstart",
            R::SuoloTmaxlst => "suolo.tmaxlst",
            R::TrasmissivitaVersoIlCielo => "trasmissivita_verso_il_cielo",
            R::SvfSenzaChiome => "sky_view_factor.senza_chiome",
            R::SvfConLeChiome => "sky_view_factor.con_le_chiome",
            R::SvfN => "svf_n",
            R::SvfE => "svf_e",
            R::SvfS => "svf_s",
            R::SvfW => "svf_w",
            R::SvfVeg => "svf_veg",
            R::SvfVegN => "svf_veg_n",
            R::SvfVegE => "svf_veg_e",
            R::SvfVegS => "svf_veg_s",
            R::SvfVegW => "svf_veg_w",
            R::SvfAveg => "svf_aveg",
            R::SvfAvegN => "svf_aveg_n",
            R::SvfAvegE => "svf_aveg_e",
            R::SvfAvegS => "svf_aveg_s",
            R::SvfAvegW => "svf_aveg_w",
            R::TrasmissivitaLungoIlRaggio => "trasmissivita_lungo_il_raggio",
            R::StatoTgmap1 => "stato.tgmap1",
            R::StatoTgmap1E => "stato.tgmap1_e",
            R::StatoTgmap1S => "stato.tgmap1_s",
            R::StatoTgmap1W => "stato.tgmap1_w",
            R::StatoTgmap1N => "stato.tgmap1_n",
            R::StatoTgout1 => "stato.tgout1",
        };
        nome.to_owned()
    }
}

pub const ITALIANO: Messaggi = Messaggi {
    uso: "uso: ombra <comando> [opzioni]",
    descrizione_costruisci: "  costruisci <modello.inx> <cartella>   un Progetto da un file .INX",
    descrizione_esegui: "  esegui <cartella>                     tutte le Corse del Progetto",
    descrizione_interroga: "  interroga <giornale.toml>             che cosa dice un Giornale",
    opzioni: "opzioni: --lingua it|en   --aiuto   --versione",

    comando_assente: "manca il comando",
    comando_ignoto: |c| format!("«{c}» non è un comando di ombra"),
    opzione_ignota: |o| format!("«{o}» non è un'opzione di questo comando"),
    opzione_senza_valore: |o| format!("«{o}» vuole un valore dopo di sé"),
    argomento_di_troppo: |a| format!("«{a}» è un argomento di troppo"),
    manca_argomento: |a| format!("manca {a}"),
    argomento_modello: "<modello.inx>",
    argomento_cartella: "<cartella>",
    lingua_ignota: |l| format!("«{l}» non è una lingua di questo programma: it oppure en"),

    progetto_scritto: |d| format!("Progetto scritto in {d}"),
    scenari_e_periodi: |s, p| {
        format!(
            "{s} {}, {p} {}",
            if s == 1 { "Scenario" } else { "Scenari" },
            if p == 1 { "Periodo" } else { "Periodi" }
        )
    },
    senza_periodi: "nessun Periodo: senza file meteo non c'è niente da eseguire",

    corse_eseguite: |n| format!("{n} {}", if n == 1 { "Corsa" } else { "Corse" }),
    tempo_totale: |s| format!("in {s:.2} s"),
    corsa_riuscita: |e| format!("  {e}: riuscita"),
    corsa_fallita: |e, errore| format!("  {e}: fallita — {errore}"),
    giornale_in: |p| format!("    giornale: {p}"),

    citazione: "citazione:",
    esito: "esito:",
    verifiche_con_bandiera: |n| {
        format!(
            "{n} {} con la bandiera alzata",
            if n == 1 { "verifica" } else { "verifiche" }
        )
    },
    nessuna_bandiera: "nessuna bandiera alzata",
    motore_non_verificato:
        "Verifica del Motore non eseguita: nessuna ombra basta a misurare la direzione",
    campi: "campi:",
    campo_senza_dato: "tutto senza dato",
    campo_senza_punti: "nessun Punto di osservazione nel Progetto",
    punti: "punti di osservazione:",
    punto_sole_e_cielo: |etichetta, ore, su, cielo| {
        format!("  {etichetta}: {ore:.1} h di sole su {su}, vede il {cielo:.0}% del cielo")
    },
    serie_del_punto: |punto, periodo, anno, fuso| {
        format!("  {punto} — Periodo «{periodo}» {anno}, ora solare, {fuso}")
    },
    colonne_della_serie: ["giorno", "Ora", "Tmrt °C", "UTCI °C", "Categoria di stress"],
    colonne_degli_estremi: ["valore", "giorno", "Ora", "riga (da nord)", "colonna"],
    righe_degli_estremi: ["minimo", "massimo", "media"],

    categorie_di_stress: [
        "stress da caldo estremo",
        "stress da caldo molto forte",
        "stress da caldo forte",
        "stress da caldo moderato",
        "nessuno stress termico",
        "leggero stress da freddo",
        "stress da freddo moderato",
        "stress da freddo forte",
        "stress da freddo molto forte",
        "stress da freddo estremo",
    ],
    mesi_brevi: [
        "gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic",
    ],

    motore_troppi_strati: |n| {
        format!(
            "sono arrivati {n} Strati di chioma, e lo sky view factor con le chiome ne regge al \
             più due: la parte di cielo che ciascuno copre si ricava per differenza fra tre \
             campi, e con un terzo Strato tre campi non bastano"
        )
    },
    motore_forma_diversa: |nome, trovata, attesa| {
        format!(
            "{nome} è di {} × {} celle e il modello di superficie di {} × {}: ogni raster del \
             passo ha la forma del modello di superficie",
            trovata.0, trovata.1, attesa.0, attesa.1
        )
    },
    motore_anisotropo_senza_matrici: "il cielo anisotropo legge le matrici d'ombra, e la \
         passata del cielo non le ha conservate: va chiesta con conserva_matrici",
    motore_campo_mancante: "il passo non ha restituito uno dei campi che OUT_ALL chiede",
    motore_cielo_rifiutato: |e| format!("la passata del cielo si è fermata: {e}"),
    motore_muri_rifiutati: |e| format!("l'orientamento dei Muri si è fermato: {e}"),
    motore_passo_rifiutato: |e| format!("il passo dell'Ora si è fermato: {e}"),
    motore_chiome_dello_strato: |strato| format!("le chiome dello Strato «{strato}»"),
    motore_zona_tronco_dello_strato: |strato| format!("la zona-tronco dello Strato «{strato}»"),

    giorno_e_mese: |giorno, mese| format!("{giorno}/{mese}"),

    progetto_griglia: |difetto| format!("griglia non valida: {difetto}"),
    progetto_lato_stretto: "nx e ny devono essere almeno 2",
    progetto_passo: |metri| {
        format!("il passo è di {metri} m, e dev'essere un numero finito di almeno 0,1 m")
    },
    progetto_rotazione: |gradi| {
        format!("la rotazione di {gradi} gradi non è un angolo: dev'essere un numero finito")
    },
    progetto_troppe_celle: |nx, ny| format!("{nx} × {ny} celle non entrano in questa macchina"),
    progetto_terreno: |scenario, trovate, attese| {
        let celle = if trovate == 1 { "cella" } else { "celle" };
        format!(
            "scenario {scenario}: il terreno ha {trovate} {celle}, la griglia ne vuole {attese}"
        )
    },
    progetto_terreno_oltre_il_limite: |celle| format!("il terreno supera {celle} celle"),
    progetto_nome: |nome| {
        format!("il nome «{nome}» non può diventare un file dentro la cartella del Progetto")
    },
    progetto_collegamento: |percorso| {
        format!("{percorso}: un Progetto non segue collegamenti simbolici")
    },
    progetto_nome_duplicato: |nome| {
        format!("il nome «{nome}» compare due volte: due file omonimi si sovrascrivono")
    },
    progetto_nome_diverso: |percorso, scritto, manifesto| {
        format!(
            "{percorso}: il «nome» scritto qui è «{scritto}», ma progetto.toml chiama questo file \
             «{manifesto}»: i due nomi devono essere uguali"
        )
    },
    progetto_punto_fuori: |id| {
        format!("il punto di osservazione {id} cade fuori dall'estensione della Griglia")
    },
    progetto_impronta_fuori: |scenario, parte| {
        format!(
            "scenario {scenario}: l'impronta di {parte} cade fuori dall'estensione della Griglia"
        )
    },
    progetto_albero_fuori: |scenario| {
        format!("scenario {scenario}: un albero cade fuori dall'estensione della Griglia")
    },
    progetto_non_finito: |scenario, quota, parte| {
        format!(
            "scenario {scenario}: {parte} ha un'altezza di {quota} m: dev'essere un numero finito"
        )
    },
    progetto_ore_zero: |nome| {
        format!(
            "il periodo «{nome}» dura zero ore: porta «ore» a un numero maggiore di zero in \
             periodi/{nome}.toml"
        )
    },
    progetto_meteo_di_rete: |nome, meteo| {
        format!(
            "il periodo «{nome}» ha un «meteo» che comincia come un percorso di rete, {meteo}: su \
             Windows aprirlo può consegnare l'hash della tua password al computer che lo ospita. \
             Se conosci quel computer, copia il file su questo, o raggiungilo da un disco con \
             una lettera come Z:, e scrivi il percorso nuovo in periodi/{nome}.toml, con / al \
             posto di \\. Altrimenti non aprirlo, e chiedi il file a chi ti ha dato il Progetto"
        )
    },
    progetto_meteo_collegato: |nome, collegamento| {
        format!(
            "il periodo «{nome}» arriva al file meteo da un collegamento, {collegamento}: su \
             Windows può portare a un altro computer, come un percorso di rete. Se il \
             collegamento è tuo, scrivi in periodi/{nome}.toml il percorso completo del file \
             senza passare dal collegamento, con / al posto di \\. Altrimenti non aprirlo, e \
             chiedi il file a chi ti ha dato il Progetto"
        )
    },
    progetto_meteo_non_controllato: |nome, meteo, causa| {
        format!(
            "il periodo «{nome}» ha un «meteo» di cui il sistema non lascia controllare il \
             percorso, {meteo}: {causa}. Su Windows quel percorso potrebbe passare da un \
             collegamento e portare a un altro computer. Se l'hai scritto tu, togli la causa \
             dell'errore, oppure copia il file in una cartella tua e scrivi il percorso nuovo in \
             periodi/{nome}.toml, con / al posto di \\. Altrimenti non aprirlo, e chiedi il file \
             a chi ti ha dato il Progetto"
        )
    },
    progetto_soglia_del_muro: |soglia| {
        format!(
            "la soglia del muro di {soglia} m non è valida: dev'essere un numero di almeno 0,5 m. \
             Sotto 0,5 m l'orientamento del muro resta a nord (solweig@41840b7 \
             rust/src/wall_aspect.rs:156). Correggi «soglia_del_muro_m» nella sezione [scelte] di \
             progetto.toml"
        )
    },
    progetto_soglia_del_motore: |soglia| {
        format!(
            "una soglia di {soglia}° per la Verifica del Motore non è valida: dev'essere un \
             numero da 4 a 45. Sotto i 4 gradi si avvicina al rumore della misura, 3,5 gradi \
             sul banco di prova con le impronte parallele agli assi della Griglia; sopra i 45 si \
             avvicina al limite entro cui si cerca lo scarto, 48 gradi. Correggi \
             «soglia_del_motore_gradi» nella sezione [verifiche] di progetto.toml"
        )
    },
    parte_dello_scenario: |parte| match parte {
        Parte::Terreno => "il terreno",
        Parte::Edificio => "un edificio",
        Parte::Superficie => "una superficie",
        Parte::Albero => "un albero",
    },

    inx_non_leggibile: |file, causa| format!("il file .INX «{file}» non si legge: {causa}"),
    inx_senza_radice: "manca il tag radice <ENVI-MET_Datafile>: non è un file .INX di ENVI-met",
    inx_cifrato: |livello| {
        format!(
            "il file dichiara il livello di cifratura {livello}: OMBRA legge solo file .INX in \
             chiaro"
        )
    },
    inx_tag_mancante: |tag| format!("manca il tag obbligatorio <{tag}>"),
    inx_tag_non_chiuso: |tag| format!("manca il tag di chiusura </{tag}>"),
    inx_attributo_mancante: |tag, attributo| {
        format!("matrice <{tag}>: manca l'attributo {attributo}")
    },
    inx_non_numerico: |tag, testo| format!("tag <{tag}>: «{testo}» non è un numero"),
    inx_righe: |tag, attese, trovate| {
        let righe = if attese == 1 { "riga" } else { "righe" };
        format!("matrice <{tag}>: dataJ dichiara {attese} {righe}, la matrice ne ha {trovate}")
    },
    inx_colonne: |tag, riga, attese, trovate| {
        let colonne = if attese == 1 { "colonna" } else { "colonne" };
        format!(
            "matrice <{tag}>, riga {riga}: dataI dichiara {attese} {colonne}, la riga ne ha \
             {trovate}"
        )
    },
    inx_cella_non_numerica: |tag, riga, colonna, j, testo| {
        format!(
            "matrice <{tag}>, riga {riga}, colonna {colonna} (i={colonna}, j={j}): «{testo}» non \
             è un numero"
        )
    },
    inx_istanza_fuori: |indice, campo, valore, limite, massimo| {
        format!(
            "istanza <3Dplants> #{indice}: {campo} = {valore} cade fuori dalla griglia \
             ({limite} = {massimo})"
        )
    },

    da_inx_passo_non_uniforme: |dx, dy| {
        format!(
            "il file ha dx = {dx} e dy = {dy}: la Griglia di OMBRA ha un passo solo, e assumere \
             l'uno per l'altro sposterebbe ogni oggetto del modello. Riesporta il modello da \
             ENVI-met con dx uguale a dy: quale dei due passi tenere è una scelta del modello, \
             non di OMBRA"
        )
    },
    da_inx_albero_fuori: |indice, (i, j), (nx, ny)| {
        format!(
            "l'albero #{indice} è radicato nella cella ({i};{j}), fuori dalla griglia di {nx} × \
             {ny} celle"
        )
    },

    derivazione_griglia_smisurata: |nx, ny| {
        format!(
            "la griglia di {nx} × {ny} celle non sta in memoria su questa macchina: il prodotto \
             dei due lati non è nemmeno un numero rappresentabile"
        )
    },

    giornale_sezione: |sezione, causa| format!("la sezione [{sezione}] non diventa TOML: {causa}"),
    giornale_collegamento: |percorso| {
        format!("{percorso}: un Giornale non scrive attraverso un collegamento simbolico")
    },

    meteo_non_leggibile: |file, causa| format!("{file}: non si legge: {causa}"),
    meteo_senza_luogo: |file| {
        format!(
            "{file}: la prima riga non è un LOCATION con latitudine, longitudine, fuso e quota: \
             senza fuso orario le ore del file non sono collocabili nel giorno, e senza quota non \
             si calcola la posizione del sole"
        )
    },
    meteo_non_numerico: |file, riga, testo, campo| {
        format!("{file}, riga {riga}: «{testo}» non è un numero, e lì ci va {campo}")
    },
    meteo_riga_corta: |file, riga, campi, minimi| {
        let nome = if campi == 1 { "campo" } else { "campi" };
        format!("{file}, riga {riga}: {campi} {nome} invece dei {minimi} che servono")
    },
    meteo_senza_ore: |file| format!("{file}: nessuna riga di dati dopo le otto di intestazione"),
    meteo_giorno_assente: |file, giorno| {
        format!(
            "{file}: non porta nessuna ora del {giorno}, e il Periodo deve cominciare in un \
             giorno che il file ha. Un anno tipo non ha il 29 febbraio, e un file ritagliato ha \
             solo i giorni del ritaglio"
        )
    },
    meteo_minuto_non_orario: |file, riga, testo| {
        format!(
            "{file}, riga {riga}: il campo minuto è «{testo}», e un file orario porta 0 o 60. \
             OMBRA legge solo file orari: serve un EPW con una riga di dati per ora"
        )
    },
    meteo_ora_ripetuta: |file, riga, quando, prima| {
        format!(
            "{file}, riga {riga}: due righe di dati per {quando}: la prima è alla riga {prima}. \
             Un file orario ne porta una per ora: se è un doppione va tolto, se il file è \
             sub-orario serve la sua versione oraria"
        )
    },
    meteo_fuori_calendario: |file, riga, campo, testo, massimo| {
        format!(
            "{file}, riga {riga}: {campo} è «{testo}», e lì ci va un numero intero da 1 a \
             {massimo}"
        )
    },
    meteo_ora_fuori_posto: |file, riga, attesa, trovata| {
        format!(
            "{file}, riga {riga}: qui ci va {attesa}, e c'è {trovata}. Un file orario porta tutte \
             le ore, una dopo l'altra: se ne mancano serve un file che le abbia, se sono fuori \
             ordine vanno rimesse in fila"
        )
    },
    meteo_giorno_monco: |file, attesa, trovata| {
        format!(
            "{file}: il Periodo chiede {attesa}, e il file a quel punto porta {trovata}. Il file \
             comincia o finisce a metà di un giorno: serve un file con giorni interi, o un \
             Periodo che stia nei giorni che il file porta interi"
        )
    },
    meteo_quando: |giorno, ora| format!("il {giorno}, ora {ora}"),
    meteo_oppure: |questa, quella| format!("{questa} (o {quella})"),
    campo_epw: |campo| match campo {
        CampoEpw::Latitudine => "la latitudine",
        CampoEpw::Longitudine => "la longitudine",
        CampoEpw::FusoOrario => "il fuso orario",
        CampoEpw::QuotaDellaStazione => "la quota della stazione",
        CampoEpw::Mese => "il mese",
        CampoEpw::Giorno => "il giorno",
        CampoEpw::Ora => "l'ora",
        CampoEpw::Temperatura => "la temperatura dell'aria",
        CampoEpw::Umidita => "l'umidità relativa",
        CampoEpw::Pressione => "la pressione atmosferica",
        CampoEpw::Globale => "la radiazione globale orizzontale",
        CampoEpw::Diretta => "la radiazione diretta normale",
        CampoEpw::Diffusa => "la radiazione diffusa orizzontale",
        CampoEpw::DirezioneDelVento => "la direzione del vento",
        CampoEpw::VelocitaDelVento => "la velocità del vento",
    },

    corsa_data_impossibile: |periodo, giorno, anno| {
        format!(
            "il periodo «{periodo}» comincia il {giorno}/{anno}, che non è una data: senza giorno \
             dell'anno non c'è posizione solare"
        )
    },
    corsa_prima_del_calendario: |periodo, giorno, anno| {
        format!(
            "il periodo «{periodo}» comincia il {giorno}/{anno}: OMBRA calcola la posizione del \
             sole solo dal 1583, il primo anno intero del calendario gregoriano"
        )
    },
    corsa_senza_latitudine: |crs, (x, y)| {
        format!(
            "la griglia è in {crs} con origine ({x}, {y}): per la posizione del sole serve \
             un'origine in EPSG:4326, prima la longitudine, da -180 a 180, poi la latitudine, da \
             -90 a 90. Questo programma non riproietta"
        )
    },
    corsa_meteo_assente: |file, motivo| {
        format!(
            "il file meteo {file} non c'è: controlla il percorso «meteo» del Periodo, che, se \
             relativo, parte dalla cartella da cui si lancia ombra ({motivo}). Senza fuso orario \
             e senza valori meteorologici la Corsa non calcola niente"
        )
    },
    corsa_meteo_illeggibile: |file, motivo| {
        format!(
            "il file meteo {file} c'è ma non si legge: {motivo}. Senza fuso orario e senza valori \
             meteorologici la Corsa non calcola niente"
        )
    },
    corsa_valore_mancante: |grandezza, ora| {
        format!(
            "manca il valore «{grandezza}» dell'Ora {ora}, o non è un numero finito: completa il \
             valore nel file o cambia Periodo"
        )
    },
    corsa_valore_fuori_intervallo: |grandezza, ora, valore, ammesso| {
        format!(
            "il valore «{grandezza}» dell'Ora {ora} è {valore}, fuori dall'intervallo che il \
             Weather di monte accetta: {ammesso}"
        )
    },
    corsa_fuso: |ore| {
        format!(
            "il fuso orario del file è {ore} ore, e un'Ora non si scrive su un fuso che non è un \
             numero entro 24 ore da UTC"
        )
    },
    corsa_file_corto: |periodo, ore, giorno| {
        format!(
            "il Periodo «{periodo}» chiede {ore} ore dal {giorno}, e il file ne ha meno di quante \
             gliene servono: ricominciare dalla sua prima ora vale solo per un anno intero, e \
             questo file non lo è"
        )
    },
    corsa_ora_non_scrivibile: |ora, periodo| {
        format!("l'Ora {ora} del Periodo «{periodo}» non si scrive in ISO 8601 sul fuso del file")
    },
    corsa_altro_record: |giorno, ora_del_record, ora, periodo| {
        format!(
            "il record del {giorno} ore {ora_del_record} non è quello dell'Ora {ora} del Periodo \
             «{periodo}»"
        )
    },
    corsa_file_meteo: "file meteo",
    corsa_derivazione: "derivazione",
    corsa_progetto: "progetto",
    corsa_giornale: "giornale",
    corsa_motore: "motore",
    grandezza: |grandezza| match grandezza {
        Grandezza::Temperatura => "temperatura",
        Grandezza::Umidita => "umidità",
        Grandezza::Pressione => "pressione",
        Grandezza::Globale => "globale",
        Grandezza::Diretta => "diretta",
        Grandezza::Diffusa => "diffusa",
    },
    intervallo_ammesso: |grandezza| {
        let (da, a) = grandezza.ammesso().into_inner();
        match grandezza {
            Grandezza::Temperatura => "ogni numero finito".to_owned(),
            Grandezza::Umidita => format!("{da}–{a} %"),
            Grandezza::Pressione => format!(
                "{da}–{a} hPa. Il file scrive la pressione in Pa, e qui è letta in hPa dopo la \
                 divisione per 100"
            ),
            Grandezza::Globale | Grandezza::Diretta | Grandezza::Diffusa => {
                format!("{da} W/m² o più")
            }
        }
    },

    errore: "errore:",
};

const MESI_BREVI_INGLESI: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub const INGLESE: Messaggi = Messaggi {
    uso: "usage: ombra <command> [options]",
    descrizione_costruisci: "  costruisci <model.inx> <folder>       a Progetto from an .INX file",
    descrizione_esegui: "  esegui <folder>                       every Corsa of the Progetto",
    descrizione_interroga: "  interroga <giornale.toml>             what a Giornale says",
    opzioni: "options: --lingua it|en   --aiuto   --versione",

    comando_assente: "no command given",
    comando_ignoto: |c| format!("\"{c}\" is not an ombra command"),
    opzione_ignota: |o| format!("\"{o}\" is not an option of this command"),
    opzione_senza_valore: |o| format!("\"{o}\" wants a value after it"),
    argomento_di_troppo: |a| format!("\"{a}\" is one argument too many"),
    manca_argomento: |a| format!("missing {a}"),
    argomento_modello: "<model.inx>",
    argomento_cartella: "<folder>",
    lingua_ignota: |l| format!("\"{l}\" is not a language of this program: it or en"),

    progetto_scritto: |d| format!("Progetto written to {d}"),
    scenari_e_periodi: |s, p| {
        format!(
            "{s} {}, {p} {}",
            if s == 1 { "Scenario" } else { "Scenari" },
            if p == 1 { "Periodo" } else { "Periodi" }
        )
    },
    senza_periodi: "no Periodo: without a weather file there is nothing to run",

    corse_eseguite: |n| format!("{n} {}", if n == 1 { "Corsa" } else { "Corse" }),
    tempo_totale: |s| format!("in {s:.2} s"),
    corsa_riuscita: |e| format!("  {e}: done"),
    corsa_fallita: |e, errore| format!("  {e}: failed — {errore}"),
    giornale_in: |p| format!("    giornale: {p}"),

    citazione: "citation:",
    esito: "outcome:",
    verifiche_con_bandiera: |n| {
        format!(
            "{n} {} raised a flag",
            if n == 1 { "check" } else { "checks" }
        )
    },
    nessuna_bandiera: "no flag raised",
    motore_non_verificato:
        "[verifica_motore] not run: no shadow is enough to measure the direction",
    campi: "fields:",
    campo_senza_dato: "no data at all",
    campo_senza_punti: "no observation point in the Progetto",
    punti: "observation points:",
    punto_sole_e_cielo: |etichetta, ore, su, cielo| {
        format!("  {etichetta}: {ore:.1} h of sun out of {su}, sees {cielo:.0}% of the sky")
    },
    serie_del_punto: |punto, periodo, anno, fuso| {
        format!("  {punto} — Periodo \"{periodo}\" {anno}, standard time, {fuso}")
    },
    colonne_della_serie: ["day", "Ora", "Tmrt °C", "UTCI °C", "Categoria di stress"],
    colonne_degli_estremi: ["value", "day", "Ora", "row (from north)", "column"],
    righe_degli_estremi: ["minimum", "maximum", "mean"],

    categorie_di_stress: [
        "extreme heat stress",
        "very strong heat stress",
        "strong heat stress",
        "moderate heat stress",
        "no thermal stress",
        "slight cold stress",
        "moderate cold stress",
        "strong cold stress",
        "very strong cold stress",
        "extreme cold stress",
    ],
    mesi_brevi: MESI_BREVI_INGLESI,

    motore_troppi_strati: |n| {
        format!(
            "{n} Strati di chioma arrived, and the sky view factor with the canopies holds two \
             at most: how much sky each one covers comes from the difference between three \
             fields, and a third Strato does not fit"
        )
    },
    motore_forma_diversa: |nome, trovata, attesa| {
        format!(
            "{nome} is {} × {} cells and the surface model {} × {}: every raster of the step \
             has the shape of the surface model",
            trovata.0, trovata.1, attesa.0, attesa.1
        )
    },
    motore_anisotropo_senza_matrici: "the anisotropic sky reads the shadow matrices, and the \
         sky pass did not keep them: ask for them with conserva_matrici",
    motore_campo_mancante: "the step did not return one of the fields OUT_ALL asks for",
    motore_cielo_rifiutato: |e| format!("the sky pass stopped: {e}"),
    motore_muri_rifiutati: |e| format!("the aspect of the Muri stopped: {e}"),
    motore_passo_rifiutato: |e| format!("the step of the Ora stopped: {e}"),
    motore_chiome_dello_strato: |strato| format!("the canopies of the Strato \"{strato}\""),
    motore_zona_tronco_dello_strato: |strato| format!("the trunk zone of the Strato \"{strato}\""),

    giorno_e_mese: |giorno, mese| {
        let nome = (mese.checked_sub(1)).and_then(|m| MESI_BREVI_INGLESI.get(m as usize));
        match nome {
            Some(nome) => format!("{giorno} {nome}"),
            None => format!("day {giorno} of month {mese}"),
        }
    },

    progetto_griglia: |difetto| format!("the Griglia is not valid: {difetto}"),
    progetto_lato_stretto: "nx and ny must be at least 2",
    progetto_passo: |metri| {
        format!("the step is {metri} m, and it must be a finite number of at least 0.1 m")
    },
    progetto_rotazione: |gradi| {
        format!("a rotation of {gradi} degrees is not an angle: it must be a finite number")
    },
    progetto_troppe_celle: |nx, ny| {
        format!("{nx} × {ny} cells are more than this machine can count")
    },
    progetto_terreno: |scenario, trovate, attese| {
        let cells = if trovate == 1 { "cell" } else { "cells" };
        format!(
            "Scenario {scenario}: the terrain has {trovate} {cells}, the Griglia wants {attese}"
        )
    },
    progetto_terreno_oltre_il_limite: |celle| format!("the terrain has more than {celle} cells"),
    progetto_nome: |nome| {
        format!("the name \"{nome}\" cannot become a file inside the folder of the Progetto")
    },
    progetto_collegamento: |percorso| {
        format!("{percorso}: a Progetto does not follow symbolic links")
    },
    progetto_nome_duplicato: |nome| {
        format!(
            "the name \"{nome}\" appears twice: two files with the same name would overwrite each \
             other"
        )
    },
    progetto_nome_diverso: |percorso, scritto, manifesto| {
        format!(
            "{percorso}: the \"nome\" written here is \"{scritto}\", but progetto.toml calls this \
             file \"{manifesto}\": the two names must be the same"
        )
    },
    progetto_punto_fuori: |id| {
        format!("observation point {id} falls outside the extent of the Griglia")
    },
    progetto_impronta_fuori: |scenario, parte| {
        format!(
            "Scenario {scenario}: the footprint of {parte} falls outside the extent of the Griglia"
        )
    },
    progetto_albero_fuori: |scenario| {
        format!("Scenario {scenario}: an Albero falls outside the extent of the Griglia")
    },
    progetto_non_finito: |scenario, quota, parte| {
        format!(
            "Scenario {scenario}: {quota} m for {parte} is not a height: it must be a finite number"
        )
    },
    progetto_ore_zero: |nome| {
        format!(
            "the Periodo \"{nome}\" lasts zero hours: set \"ore\" to a number greater than zero \
             in periodi/{nome}.toml"
        )
    },
    progetto_meteo_di_rete: |nome, meteo| {
        format!(
            "the Periodo \"{nome}\" has a \"meteo\" that starts like a network path, {meteo}: on \
             Windows, opening it can hand the hash of your password to the computer that hosts \
             it. If you know that computer, copy the file to this one, or reach it through a \
             drive with a letter such as Z:, and write the new path in periodi/{nome}.toml, \
             with / instead of \\. Otherwise do not open it, and ask whoever gave you the \
             Progetto for the file"
        )
    },
    progetto_meteo_collegato: |nome, collegamento| {
        format!(
            "the Periodo \"{nome}\" reaches its weather file through a link, {collegamento}: on \
             Windows it can lead to another computer, as a network path does. If the link is \
             yours, write in periodi/{nome}.toml the full path of the file without going through \
             the link, with / instead of \\. Otherwise do not open it, and ask whoever gave you \
             the Progetto for the file"
        )
    },
    progetto_meteo_non_controllato: |nome, meteo, causa| {
        format!(
            "the Periodo \"{nome}\" has a \"meteo\" whose path the system does not let OMBRA \
             check, {meteo}: {causa}. On Windows that path could go through a link and lead to \
             another computer. If you wrote it yourself, fix the cause of the error, or copy the \
             file to a folder of yours and write the new path in periodi/{nome}.toml, with / \
             instead of \\. Otherwise do not open it, and ask whoever gave you the Progetto for \
             the file"
        )
    },
    progetto_soglia_del_muro: |soglia| {
        format!(
            "a Muro threshold of {soglia} m is not valid: it must be a number of at least 0.5 m. \
             Below 0.5 m the aspect of the Muri stays north (solweig@41840b7 \
             rust/src/wall_aspect.rs:156). Correct \"soglia_del_muro_m\" in the [scelte] section \
             of progetto.toml"
        )
    },
    progetto_soglia_del_motore: |soglia| {
        format!(
            "a threshold of {soglia}° for [verifica_motore] is not valid: it must be a \
             number from 4 to 45. Below 4 degrees it nears the noise of the measure, 3.5 degrees \
             on the test bench under footprints along the axes of the Griglia; above 45 it nears \
             the limit of the search, 48 degrees. Correct \"soglia_del_motore_gradi\" in the \
             [verifiche] section of progetto.toml"
        )
    },
    parte_dello_scenario: |parte| match parte {
        Parte::Terreno => "the terrain",
        Parte::Edificio => "an Edificio",
        Parte::Superficie => "a Superficie",
        Parte::Albero => "an Albero",
    },

    inx_non_leggibile: |file, causa| format!("cannot read INX file '{file}': {causa}"),
    inx_senza_radice: "missing root tag <ENVI-MET_Datafile>: not an ENVI-met INX file",
    inx_cifrato: |livello| {
        format!(
            "the file declares encryption level {livello}: OMBRA only reads plain text INX files"
        )
    },
    inx_tag_mancante: |tag| format!("missing required tag <{tag}>"),
    inx_tag_non_chiuso: |tag| format!("missing closing tag </{tag}>"),
    inx_attributo_mancante: |tag, attributo| {
        format!("matrix <{tag}>: missing attribute {attributo}")
    },
    inx_non_numerico: |tag, testo| format!("tag <{tag}>: '{testo}' is not a number"),
    inx_righe: |tag, attese, trovate| {
        let rows = if attese == 1 { "row" } else { "rows" };
        format!("matrix <{tag}>: dataJ declares {attese} {rows}, found {trovate}")
    },
    inx_colonne: |tag, riga, attese, trovate| {
        let columns = if attese == 1 { "column" } else { "columns" };
        format!("matrix <{tag}> row {riga}: dataI declares {attese} {columns}, found {trovate}")
    },
    inx_cella_non_numerica: |tag, riga, colonna, j, testo| {
        format!(
            "matrix <{tag}> row {riga}, column {colonna} (i={colonna}, j={j}): '{testo}' is not a \
             number"
        )
    },
    inx_istanza_fuori: |indice, campo, valore, limite, massimo| {
        format!(
            "plant instance #{indice}: {campo} = {valore} is outside the grid \
             ({limite} = {massimo})"
        )
    },

    da_inx_passo_non_uniforme: |dx, dy| {
        format!(
            "the file has dx = {dx} and dy = {dy}: the Griglia of OMBRA has a single step, and \
             using one in place of the other would move every object of the model. Export the \
             model again from ENVI-met with dx equal to dy: the choice between the two steps \
             belongs to the model, not to OMBRA"
        )
    },
    da_inx_albero_fuori: |indice, (i, j), (nx, ny)| {
        format!(
            "Albero #{indice} is rooted in cell ({i}, {j}), outside the Griglia of {nx} × {ny} \
             cells"
        )
    },

    derivazione_griglia_smisurata: |nx, ny| {
        format!(
            "the Griglia of {nx} × {ny} cells does not fit in the memory of this machine: the \
             product of its two sides is not even a number the machine can represent"
        )
    },

    giornale_sezione: |sezione, causa| {
        format!("the section [{sezione}] cannot be written as TOML: {causa}")
    },
    giornale_collegamento: |percorso| {
        format!("{percorso}: a Giornale does not write through a symbolic link")
    },

    meteo_non_leggibile: |file, causa| format!("{file}: cannot be read: {causa}"),
    meteo_senza_luogo: |file| {
        format!(
            "{file}: the first line is not a LOCATION with latitude, longitude, time zone and \
             elevation: without a time zone the hours of the file have no place in the day, and \
             without an elevation OMBRA cannot compute the position of the sun"
        )
    },
    meteo_non_numerico: |file, riga, testo, campo| {
        format!("{file}, line {riga}: \"{testo}\" is not a number, and {campo} goes there")
    },
    meteo_riga_corta: |file, riga, campi, minimi| {
        let fields = if campi == 1 { "field" } else { "fields" };
        format!("{file}, line {riga}: {campi} {fields} instead of the {minimi} needed")
    },
    meteo_senza_ore: |file| format!("{file}: no line of data after the eight lines of the header"),
    meteo_giorno_assente: |file, giorno| {
        format!(
            "{file}: it carries no hour of {giorno}, and the Periodo must start on a day the file \
             has. A typical year has no 29 February, and a file cut out of a year has only the \
             days that were kept"
        )
    },
    meteo_minuto_non_orario: |file, riga, testo| {
        format!(
            "{file}, line {riga}: the minute field is \"{testo}\", and an hourly file carries 0 \
             or 60. OMBRA reads only hourly files: it needs an EPW with one line of data per hour"
        )
    },
    meteo_ora_ripetuta: |file, riga, quando, prima| {
        format!(
            "{file}, line {riga}: two lines of data for {quando}: the first is at line {prima}. \
             An hourly file carries one per hour: a duplicate has to be removed, and a sub-hourly \
             file has to be replaced by its hourly version"
        )
    },
    meteo_fuori_calendario: |file, riga, campo, testo, massimo| {
        format!(
            "{file}, line {riga}: {campo} is \"{testo}\", and a whole number from 1 to {massimo} \
             goes there"
        )
    },
    meteo_ora_fuori_posto: |file, riga, attesa, trovata| {
        format!(
            "{file}, line {riga}: {attesa} goes here, and the line has {trovata} instead. An \
             hourly file carries every hour, one after the other: if some are missing, use a file \
             that has them; if they are out of order, put them back in order"
        )
    },
    meteo_giorno_monco: |file, attesa, trovata| {
        format!(
            "{file}: the Periodo asks for {attesa}, and at that point the file carries {trovata}. \
             The file starts or ends in the middle of a day: use a file with whole days, or a \
             Periodo that stays within the days the file has in full"
        )
    },
    meteo_quando: |giorno, ora| format!("{giorno}, hour {ora}"),
    meteo_oppure: |questa, quella| format!("{questa} (or {quella})"),
    campo_epw: |campo| match campo {
        CampoEpw::Latitudine => "the latitude",
        CampoEpw::Longitudine => "the longitude",
        CampoEpw::FusoOrario => "the time zone",
        CampoEpw::QuotaDellaStazione => "the elevation of the station",
        CampoEpw::Mese => "the month",
        CampoEpw::Giorno => "the day",
        CampoEpw::Ora => "the hour",
        CampoEpw::Temperatura => "the air temperature",
        CampoEpw::Umidita => "the relative humidity",
        CampoEpw::Pressione => "the atmospheric pressure",
        CampoEpw::Globale => "the global horizontal radiation",
        CampoEpw::Diretta => "the direct normal radiation",
        CampoEpw::Diffusa => "the diffuse horizontal radiation",
        CampoEpw::DirezioneDelVento => "the wind direction",
        CampoEpw::VelocitaDelVento => "the wind speed",
    },

    corsa_data_impossibile: |periodo, giorno, anno| {
        format!(
            "the Periodo \"{periodo}\" starts on {giorno} {anno}, which is not a date: without a \
             day of the year there is no solar position"
        )
    },
    corsa_prima_del_calendario: |periodo, giorno, anno| {
        format!(
            "the Periodo \"{periodo}\" starts on {giorno} {anno}: OMBRA computes the position of \
             the sun only from 1583, the first whole year of the Gregorian calendar"
        )
    },
    corsa_senza_latitudine: |crs, (x, y)| {
        format!(
            "the Griglia is in {crs} with origin ({x}, {y}): the position of the sun needs an \
             origin in EPSG:4326, the longitude first, from -180 to 180, then the latitude, from \
             -90 to 90. This program does not reproject"
        )
    },
    corsa_meteo_assente: |file, motivo| {
        format!(
            "the weather file {file} is not there: check the \"meteo\" path of the Periodo, \
             which, if relative, starts from the folder ombra is launched from ({motivo}). \
             Without a time zone and weather values the Corsa computes nothing"
        )
    },
    corsa_meteo_illeggibile: |file, motivo| {
        format!(
            "the weather file {file} is there but cannot be read: {motivo}. Without a time zone \
             and weather values the Corsa computes nothing"
        )
    },
    corsa_valore_mancante: |grandezza, ora| {
        format!(
            "the value \"{grandezza}\" of the Ora {ora} is missing, or is not a finite number: \
             supply the value in the file or use another Periodo"
        )
    },
    corsa_valore_fuori_intervallo: |grandezza, ora, valore, ammesso| {
        format!(
            "the value \"{grandezza}\" of the Ora {ora} is {valore}, outside the range the \
             Weather class of solweig accepts: {ammesso}"
        )
    },
    corsa_fuso: |ore| {
        format!(
            "the time zone of the file is {ore} hours: an Ora can be written only in a time zone \
             that is a number within 24 hours of UTC"
        )
    },
    corsa_file_corto: |periodo, ore, giorno| {
        format!(
            "the Periodo \"{periodo}\" asks for {ore} hours from {giorno}, and the file has fewer \
             than that left: starting again from the first hour of the file is allowed only when \
             the file is a whole year, and this one is not"
        )
    },
    corsa_ora_non_scrivibile: |ora, periodo| {
        format!(
            "Ora {ora} of the Periodo \"{periodo}\" cannot be written in ISO 8601 in the time zone \
             of the file"
        )
    },
    corsa_altro_record: |giorno, ora_del_record, ora, periodo| {
        format!(
            "the record of {giorno}, hour {ora_del_record}, does not belong to Ora {ora} of the \
             Periodo \"{periodo}\""
        )
    },
    corsa_file_meteo: "weather file",
    corsa_derivazione: "Derivazione",
    corsa_progetto: "Progetto",
    corsa_giornale: "Giornale",
    corsa_motore: "Motore",
    grandezza: |grandezza| match grandezza {
        Grandezza::Temperatura => "temperature",
        Grandezza::Umidita => "humidity",
        Grandezza::Pressione => "pressure",
        Grandezza::Globale => "global",
        Grandezza::Diretta => "direct",
        Grandezza::Diffusa => "diffuse",
    },
    intervallo_ammesso: |grandezza| {
        let (da, a) = grandezza.ammesso().into_inner();
        match grandezza {
            Grandezza::Temperatura => "any finite number".to_owned(),
            Grandezza::Umidita => format!("{da}–{a} %"),
            Grandezza::Pressione => format!(
                "{da}–{a} hPa. The file writes the pressure in Pa, and here it is read in hPa \
                 after dividing by 100"
            ),
            Grandezza::Globale | Grandezza::Diretta | Grandezza::Diffusa => {
                format!("{da} W/m² or more")
            }
        }
    },

    errore: "error:",
};

/// The names of the commands and options are **not** translated.
///
/// A command whose spelling changed with the environment would make a script
/// stop working on a machine set to another language, and a Corsa launched from
/// a shell script has to run the same everywhere. The words are the domain's,
/// which [`GLOSSARY.md`](../GLOSSARY.md) keeps in Italian; the sentences around
/// them are what this module translates.
pub const COSTRUISCI: &str = "costruisci";
pub const ESEGUI: &str = "esegui";
pub const INTERROGA: &str = "interroga";
