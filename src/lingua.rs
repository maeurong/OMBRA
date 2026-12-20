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
//! **The technical terms of the domain stay English in both**: *sky view
//! factor*, *mean radiant temperature*, *UTCI*. Translating them would help
//! nobody who reads them.

use std::fmt;

use crate::motore::RasterDelPasso;

/// Rows and columns of a raster.
type Forma = (usize, usize);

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
    pub campi: &'static str,
    pub campo_senza_dato: &'static str,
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

    /// The pressure column of the weather file, as `MeteoError` names it.
    pub pressione_atmosferica: &'static str,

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
    campi: "campi:",
    campo_senza_dato: "tutto senza dato",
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

    pressione_atmosferica: "la pressione atmosferica",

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

    errore: "errore:",
};

pub const INGLESE: Messaggi = Messaggi {
    uso: "usage: ombra <command> [options]",
    descrizione_costruisci: "  costruisci <model.inx> <folder>       a Progetto from an .INX file",
    descrizione_esegui: "  esegui <folder>                       every Corsa of the Progetto",
    descrizione_interroga: "  interroga <giornale.toml>             what a Giornale says",
    opzioni: "options: --lingua it|en   --aiuto   --versione",

    comando_assente: "no command given",
    comando_ignoto: |c| format!("\"{c}\" is not a ombra command"),
    opzione_ignota: |o| format!("\"{o}\" is not an option of this command"),
    opzione_senza_valore: |o| format!("\"{o}\" wants a value after it"),
    argomento_di_troppo: |a| format!("\"{a}\" is one argument too many"),
    manca_argomento: |a| format!("missing {a}"),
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
    campi: "fields:",
    campo_senza_dato: "no data at all",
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
    mesi_brevi: [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ],

    pressione_atmosferica: "atmospheric pressure",

    motore_troppi_strati: |n| {
        format!(
            "{n} canopy layers arrived, and the sky view factor with the canopies holds two at \
             most: how much sky each one covers comes from the difference between three \
             fields, and a third layer does not fit"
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

    errore: "error:",
};

/// The names of the commands and options are **not** translated.
///
/// A command whose spelling changed with the environment would make a script
/// stop working on a machine set to another language, and a Corsa launched from
/// a shell script has to run the same everywhere. The words are the domain's,
/// which [`CONTEXT.md`](../CONTEXT.md) keeps in Italian; the sentences around
/// them are what this module translates.
pub const COSTRUISCI: &str = "costruisci";
pub const ESEGUI: &str = "esegui";
pub const INTERROGA: &str = "interroga";
