//! A Corsa: one Scenario computed for one Periodo, with its Giornale.
//!
//! The Giornale is opened before anything is computed and written as the Corsa
//! goes, so a Corsa that dies leaves a file saying how far it got. See
//! `crate::giornale` for why there is no outcome at the top level of that file.
//!
//! **No checkpoint of the computation.** At sixty seconds the remedy is to press
//! again. Should the budget ever be missed, that decision has to be reopened
//! together with the budget: they are the same decision.

use crate::comfort::{self, CategoriaDiStress, LimiteSuperato, SOGLIE_DELLE_CATEGORIE};
use crate::derivazione::{self, DerivazioneError, Raster, RasterDiScenario, Stagione};
use crate::dominio::{
    Data, FonteAltezza, Griglia, ModelloDiCielo, Periodo, Postura, Progetto, ScelteDiProgetto,
    Scenario, VerificheDiProgetto,
};
use crate::giornale::{
    arrotonda, conta_provenienza, inviluppo, inviluppo_per_ora, Giornale, GiornaleError, Impronta,
    Ingresso, Inviluppo,
};
use crate::lingua::{Messaggi, ITALIANO};
use crate::meteo::{Epw, MeseGiornoOra, MeteoError, ValoriOrari};
use crate::motore::{
    self, ConteggioDeiMuri, IngressiDelloScenario, MotoreError, PassoDelloScenario, SkyViewFactor,
};
use crate::ore;
use crate::progetto::{self, ProgettoError};
use crate::scalari::ClearnessPortato;
use crate::sole::{self, Luogo, PosizioneSolare};
use crate::suolo::{ConteggioDelSuolo, CLASSI_DI_MONTE, RIEMPIMENTO};
use crate::{scalari, stato_termico, suolo};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::{ControlFlow, Range, RangeInclusive};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The tolerance the reproducibility contract promises on continuous
/// quantities. Discrete outcomes — which cells are in shadow, the counts, the
/// order of anything — are identical on any machine instead, and a discrete
/// outcome that depends on the platform is a defect to be fixed.
const TOLLERANZA_RELATIVA: f64 = 1e-6;

/// Below this elevation the shadow of a building leaves the Griglia, and the
/// centroid of what is left says more about where the edge is than about where
/// the sun is. The check skips those hours instead of reporting a number it
/// cannot mean.
const ALTEZZA_MINIMA_PER_LA_VERIFICA_GRADI: f64 = 10.0;

/// A quadrant. The check answers "does the shadow fall away from the sun", not
/// "how long is it": a caster wider than it is tall pulls the centroid sideways,
/// and the test that matters is the sign of the direction.
const SCARTO_AMMESSO_GRADI: f64 = 45.0;

/// Shortest expected shadow, in cells, that the length check measures. Below
/// four cells the quantisation at 1 m takes the ratio of the unaltered pipeline
/// down to 0.61, and a Motore with `passo_m` doubled stands only 0.098 away
/// from it (Bastia with the rotation of the Griglia at zero, maeurong/OMBRA#71).
const CELLE_MINIME_DELL_OMBRA: f64 = 4.0;

/// Shortest expected shadow, in cells, that the Verifica del Motore looks at.
/// With a sound Motore, under footprints along the axes of the Griglia, the
/// scarto reaches 5.5° from 8 to 12 cells, past the default threshold of 5°,
/// and 3.5° from 12 up (`src/corsa/prove/banco_del_motore.rs`).
const CELLE_MINIME_PER_IL_MOTORE: f64 = 12.0;

/// Range of measured over expected shadow length, each Edificio cast alone on
/// ideal flat ground. Measured on the Bastia Progetto with `ITA_Perugia.161810_IGDG.epw`
/// and the rotation of the Griglia at zero (maeurong/OMBRA#71): the unaltered
/// pipeline gives 0.796 to 1.004 over 36 Edificio-Ora pairs in summer and 34 in
/// winter; `passo_m` doubled in the Motore alone gives at most 0.491; the heights
/// of the surface model doubled give at least 1.818, and 3 m more on every
/// Edificio at least 1.342. The bounds sit about halfway. With the 21° of Bastia
/// applied, on `casi/bastia/meteo-48-ore-*.epw`, the unaltered pipeline gives
/// 0.941 to 1.022 over 34 pairs in summer and 0.826 to 0.972 over 34 in winter.
/// One Progetto only, 3 Edifici at 1 m: on another the unaltered range may be
/// wider.
const RAPPORTO_AMMESSO: (f64, f64) = (0.65, 1.15);

/// The step passes a minimum sun altitude of 3° (`vendor/solweig/src/pipeline.rs:324`),
/// which only caps a shadow's reach at the length a 3° sun casts
/// (`vendor/solweig/src/shadowing.rs:316-317`): below 3° it still traces
/// shadows, cut short. OMBRA's own `ombre` shades everything under 2°
/// (`ALTEZZA_MINIMA_GRADI`, `src/motore.rs:173`) and caps nothing. Up to 3° the
/// two shadows differ by construction, so the comparison starts here.
const ALTEZZA_DEL_PASSO_GRADI: f64 = 3.0;

/// Share of cell-Ore where the two shadows may disagree. Measured 0 on the
/// synthetic weather of Bastia (`casi/bastia/meteo-48-ore-*.epw`) and on
/// `materiale università/ITA_Perugia.161810_IGDG.epw`, both Periodi: 0 cell-Ore
/// out of 28 Ore verified in summer and 18 in winter. 0.01, 1% of the cell-Ore,
/// is a margin chosen and not derived from the measure.
const SOGLIA_DUE_OMBRE: f64 = 0.01;

/// The diffuse the minimum of [`limiti_al_sole`] gives up past the covered share
/// of the sky, because that share can be the brightest: this share of `DHI`,
/// and [`DIFFUSA_CEDUTA_WM2`] on top.
///
/// Neither depends on the geometry. Both come from the worst case, the one with
/// the brightest patches covered: past the covered share and 30% of `DHI` the
/// diffuse loses at most 25.0 W/m² in a year of the Perugia file, and 29.4 in
/// ten years of random skies between the equator and 60° of latitude
/// (maeurong/OMBRA#81). They hold for the anisotropic sky of today: if upstream
/// changes it, they are to be measured again.
const QUOTA_DI_DIFFUSA_CEDUTA: f64 = 0.3;

/// W/m²; [`QUOTA_DI_DIFFUSA_CEDUTA`] says where it comes from.
const DIFFUSA_CEDUTA_WM2: f64 = 30.0;

/// Numerical tolerance on the two limits of [`limiti_al_sole`], W/m².
const TOLLERANZA_DEI_LIMITI_WM2: f64 = 1.0;

/// The plausible range of K↓ and K↑ in every cell of every Ora, W/m². The lower
/// bound is 0 with no margin: the direct goes to zero with the sun at or under
/// the horizon (`scalari::scalari_dell_ora`, maeurong/OMBRA#70), which is where
/// the step gave negative shortwave.
const INTERVALLO_K_WM2: (f64, f64) = (0.0, 1410.0);

/// Why a Corsa stopped. The text of each variant is in `src/lingua.rs`:
/// [`fmt::Display`] speaks Italian, [`CorsaError::messaggio`] any language.
#[derive(Debug)]
pub enum CorsaError {
    /// A Periodo whose first date is not a date, or comes before 1583, the first
    /// year `sole` computes. Without a position there is no sun, and a Corsa
    /// without a sun computes nothing: it fails and says so, rather than picking
    /// a day nobody asked for.
    DataImpossibile {
        periodo: String,
        inizio: Data,
    },
    /// A Griglia whose origin is not a latitude and a longitude. The sun needs
    /// the place; nothing here reprojects, so the alternative to failing is
    /// guessing.
    SenzaLatitudine {
        crs: String,
        origine: (f64, f64),
    },
    /// A weather file that was read and is not hourly: every error
    /// `MeteoError::non_orario` answers yes to. The Corsa stops before the
    /// Motore is called.
    MeteoNonOrario(MeteoError),
    /// The Periodo's weather file is not there (`assente`) or does not read.
    /// Without it there is no time zone and no weather, and the Corsa stops:
    /// nothing stands in for either. `motivo` is the reader's error.
    SenzaMeteo {
        file: PathBuf,
        assente: bool,
        motivo: MeteoError,
    },
    /// The weather file was read and does not fit the Periodo.
    MeteoNonAbbinato(NonAbbinato),
    /// A value the Ora needs and the file declares missing. `ora` is the Ora
    /// as ISO 8601 writes it. The wind is not here: an Ora without wind has no
    /// UTCI, and everything else of it stands.
    MeteoMancante {
        ora: String,
        campo: Grandezza,
    },
    /// A value outside the range upstream accepts for it: humidity, pressure
    /// or one of the radiations. The message says the range, and for the
    /// pressure also the unit: the pressure is in hPa and the file writes
    /// pascal, so one of the wrong unit lands far outside.
    ValoreFuoriIntervallo {
        ora: String,
        campo: Grandezza,
        valore: f64,
    },
    Derivazione(DerivazioneError),
    Progetto(ProgettoError),
    Giornale(GiornaleError),
    /// The Motore refused what it was handed, with its own error and so with
    /// everything that error says.
    Motore(MotoreError),
}

/// Why a weather file that was read does not fit a Periodo. An `ora` is an Ora
/// of the Periodo, counted from zero.
#[derive(Debug, Clone)]
pub enum NonAbbinato {
    /// A time zone, in hours, an Ora cannot be written against.
    Fuso(f64),
    /// A Periodo longer than what is left of a file that is not a whole year.
    FileCorto {
        periodo: String,
        ore: u32,
        inizio: Data,
    },
    /// A day the file lacks or has only in part, as the reader says it.
    Giorno(MeteoError),
    /// An Ora that ISO 8601 cannot write.
    OraNonScrivibile { periodo: String, ora: u32 },
    /// A record that is not the one of its Ora.
    AltroRecord {
        periodo: String,
        ora: u32,
        record: MeseGiornoOra,
    },
}

/// A quantity of the weather file no Ora can do without.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grandezza {
    Temperatura,
    Umidita,
    Pressione,
    Globale,
    Diretta,
    Diffusa,
}

impl Grandezza {
    /// The values a Corsa accepts, in the unit it reads them in.
    ///
    /// The ranges are upstream's `Weather.__post_init__`
    /// (`solweig@41840b7 pysrc/solweig/models/weather.py:107-117`): humidity in
    /// [0, 100], pressure in [300, 1100] hPa, the three radiations not below
    /// zero. Upstream has no range for the air temperature, and neither has
    /// this.
    pub fn ammesso(self) -> RangeInclusive<f64> {
        match self {
            Self::Temperatura => f64::NEG_INFINITY..=f64::INFINITY,
            Self::Umidita => 0.0..=100.0,
            Self::Pressione => 300.0..=1100.0,
            Self::Globale | Self::Diretta | Self::Diffusa => 0.0..=f64::INFINITY,
        }
    }
}

impl CorsaError {
    /// The message in the language of `m`.
    pub fn messaggio(&self, m: &Messaggi) -> String {
        let di = |chi: &str, testo: String| format!("{chi}: {testo}");
        match self {
            Self::DataImpossibile { periodo, inizio } => {
                let giorno = (m.giorno_e_mese)(inizio.giorno, inizio.mese);
                let testo = if i64::from(inizio.anno) < sole::PRIMO_ANNO_GREGORIANO {
                    m.corsa_prima_del_calendario
                } else {
                    m.corsa_data_impossibile
                };
                testo(periodo, &giorno, inizio.anno)
            }
            Self::SenzaLatitudine { crs, origine } => (m.corsa_senza_latitudine)(crs, *origine),
            Self::MeteoNonOrario(e) => di(m.corsa_file_meteo, e.messaggio(m)),
            Self::SenzaMeteo {
                file,
                assente,
                motivo,
            } => {
                let testo = if *assente {
                    m.corsa_meteo_assente
                } else {
                    m.corsa_meteo_illeggibile
                };
                testo(&file.display().to_string(), &motivo.messaggio(m))
            }
            Self::MeteoNonAbbinato(perche) => di(m.corsa_file_meteo, perche.messaggio(m)),
            Self::MeteoMancante { ora, campo } => di(
                m.corsa_file_meteo,
                (m.corsa_valore_mancante)((m.grandezza)(*campo), ora),
            ),
            Self::ValoreFuoriIntervallo { ora, campo, valore } => {
                let (nome, ammesso) = ((m.grandezza)(*campo), (m.intervallo_ammesso)(*campo));
                di(
                    m.corsa_file_meteo,
                    (m.corsa_valore_fuori_intervallo)(nome, ora, *valore, &ammesso),
                )
            }
            Self::Derivazione(e) => di(m.corsa_derivazione, e.messaggio(m)),
            Self::Progetto(e) => di(m.corsa_progetto, e.messaggio(m)),
            Self::Giornale(e) => di(m.corsa_giornale, e.messaggio(m)),
            Self::Motore(e) => di(m.corsa_motore, e.messaggio(m)),
        }
    }
}

impl NonAbbinato {
    fn messaggio(&self, m: &Messaggi) -> String {
        match self {
            Self::Fuso(ore) => (m.corsa_fuso)(*ore),
            Self::FileCorto {
                periodo,
                ore,
                inizio,
            } => {
                let giorno = (m.giorno_e_mese)(inizio.giorno, inizio.mese);
                (m.corsa_file_corto)(periodo, *ore, &giorno)
            }
            Self::Giorno(e) => e.messaggio(m),
            Self::OraNonScrivibile { periodo, ora } => (m.corsa_ora_non_scrivibile)(*ora, periodo),
            Self::AltroRecord {
                periodo,
                ora,
                record,
            } => {
                let giorno = (m.giorno_e_mese)(record.giorno, record.mese);
                (m.corsa_altro_record)(&giorno, record.ora, *ora, periodo)
            }
        }
    }
}

impl fmt::Display for CorsaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.messaggio(&ITALIANO))
    }
}

impl std::error::Error for CorsaError {}

impl From<GiornaleError> for CorsaError {
    fn from(e: GiornaleError) -> Self {
        Self::Giornale(e)
    }
}

/// What a Corsa computed.
pub struct Campi {
    /// Hours in the sun, per cell, over the whole Periodo.
    pub ore_di_sole: Raster,
    /// The same divided by the hours of the Periodo.
    pub frazione_illuminata_media: Raster,
    /// How much of the sky each cell sees, with and without the canopies.
    ///
    /// Not per hour: a sky view factor is geometry, so one per Corsa answers
    /// for every hour of the Periodo.
    pub sky_view_factor: SkyViewFactor,
    /// The Temperatura media radiante of every cell, one raster per Ora.
    pub temperatura_media_radiante: Vec<Raster>,
    /// The UTCI of every cell, one raster per Ora: NaN in every cell of an Ora
    /// whose record has no wind.
    pub utci: Vec<Raster>,
    /// One series per Punto di osservazione inside the Griglia, hour by hour.
    ///
    /// The map answers "where", the series answers "when", and a mitigation
    /// study needs both: a courtyard that gains two hours of sun in the morning
    /// and loses two in the afternoon has the same daily mean as one that
    /// changed nothing.
    pub serie: Vec<SerieDiPunto>,
}

/// The hour-by-hour history of one Punto di osservazione.
#[derive(Debug, Clone, Serialize)]
pub struct SerieDiPunto {
    pub punto: u32,
    pub etichetta: String,
    /// The cell the Punto falls in, row zero northernmost as everywhere else.
    pub riga: usize,
    pub colonna: usize,
    /// The lit fraction, one value per hour of the Periodo, in order from the
    /// first hour.
    pub frazione_illuminata: Vec<f64>,
    /// How much of the sky this cell sees, canopies included. One number and
    /// not a series: it does not change with the hour.
    pub sky_view_factor: f64,
    // The series that follow have one value per Ora, like
    // `frazione_illuminata`. NaN is "no value", as in the rest of the
    // Giornale: an `Option` would not serialise to TOML.
    /// The Temperatura media radiante, °C, one value per Ora.
    pub temperatura_media_radiante: Vec<f64>,
    /// The UTCI, °C, one value per Ora: NaN in an Ora whose record has no wind.
    pub utci: Vec<f64>,
    /// K↓, the shortwave Flusso radiativo from above, W/m2, one value per Ora.
    pub k_giu: Vec<f64>,
    /// K↑, the shortwave Flusso radiativo from below, W/m2, one value per Ora.
    pub k_su: Vec<f64>,
    /// L↓, the longwave Flusso radiativo from above, W/m2, one value per Ora.
    pub l_giu: Vec<f64>,
    /// L↑, the longwave Flusso radiativo from below, W/m2, one value per Ora.
    pub l_su: Vec<f64>,
    /// Not a series: only the Ore, counted from zero, whose UTCI at this cell
    /// is an extrapolation of the polynomial, each with the bound its inputs
    /// fall outside. Empty when every Ora is inside the fit.
    pub utci_estrapolata: Vec<(usize, LimiteSuperato)>,
}

/// One Corsa, done or failed.
pub struct Esito {
    pub etichetta: String,
    pub impronta: Impronta,
    pub giornale: PathBuf,
    /// `None` when the Corsa succeeded. The Giornale carries its Italian text.
    pub errore: Option<CorsaError>,
    /// `None` when the Corsa failed before computing anything.
    pub campi: Option<Campi>,
    pub tempo_motore: Duration,
    pub tempo_scrittura: Duration,
}

/// Every Corsa of a Progetto, and where the time went.
///
/// The times are here and not in the Giornale on purpose: a clock reading is
/// different on every machine, and a Giornale that carried one would stop being
/// byte-identical between two runs of the same Corsa.
pub struct Rapporto {
    pub corse: Vec<Esito>,
    pub derivazioni: usize,
    pub tempo_derivazione: Duration,
    pub tempo_motore: Duration,
    pub tempo_scrittura: Duration,
    pub tempo_totale: Duration,
}

// --- the sections of the Giornale ------------------------------------------

#[derive(Serialize)]
struct Intestazione<'a> {
    etichetta: &'a str,
    impronta: &'a str,
    progetto: &'a str,
    scenario: &'a str,
    periodo: &'a str,
    citazione: String,
}

#[derive(Serialize)]
struct Binario<'a> {
    nome: &'a str,
    versione: &'a str,
}

#[derive(Serialize)]
struct MotoreCitato {
    commit: String,
    data_presa: String,
    nota: &'static str,
}

#[derive(Serialize)]
struct Riproducibilita {
    esiti_discreti: &'static str,
    grandezze_continue: &'static str,
    tolleranza_relativa: f64,
}

#[derive(Serialize)]
struct VerifichePerRilascio {
    nota: &'static str,
    parita_con_l_implementazione_di_riferimento: &'static str,
    confronto_con_le_misure_di_campo: &'static str,
}

#[derive(Serialize)]
struct ScenarioCitato<'a> {
    nome: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    derivato_da: Option<&'a str>,
    provenienza_origine: &'a str,
    edifici: usize,
    alberi: usize,
    superfici: usize,
}

#[derive(Serialize)]
struct PeriodoCitato<'a> {
    nome: &'a str,
    meteo: String,
    ore: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    direzione_vento_gradi: Option<f64>,
    stagione: &'static str,
    inizio: crate::dominio::Data,
    /// Whether the Periodo runs off the end of the weather file and goes on
    /// from its first hour. Only a file of a whole year is allowed to, and then
    /// it is a modelling claim: the year after the last has no weather of its
    /// own, and this says it was borrowed. False in the Giornale of a Corsa
    /// that was refused for running off a file that is not a whole year.
    avvolto_sul_file_meteo: bool,
}

#[derive(Serialize)]
struct SoleCitato<'a> {
    latitudine_gradi: f64,
    longitudine_gradi: f64,
    fuso_ore: f64,
    /// Where the time zone came from. Always the weather file, and written all
    /// the same: a Giornale says where a number comes from and does not leave
    /// it to the reader to know there is no other place.
    fuso_da: &'static str,
    /// Height of the sun's observer above sea level: the station's.
    quota_m: f64,
    /// What the Corsa takes from the azimuth: the rotation of the Griglia. No
    /// check sees a wrong one, so the reader has it here.
    rotazione_applicata_gradi: f64,
    /// Which instant of an Ora the sun is computed at. One value today, and
    /// written all the same: a Giornale of version 0.1.0 has the sun half an
    /// hour earlier, and nothing else in the file would tell a reader why two
    /// Corse of the same Progetto disagree.
    istante: &'static str,
    /// The values the minute field takes in the weather file, each once.
    minuti_del_file_meteo: &'a [u32],
    nota: String,
}

/// `ScelteDiDerivazione` written out. A modelling choice the program makes on
/// its own is not swallowed in silence.
#[derive(Serialize)]
struct ScelteCitate {
    chiome_spogliate: usize,
    oggetti_fuori_griglia: usize,
    celle_costruite: usize,
    celle_con_chioma: usize,
    rettangoli_degeneri: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    terreno_sostituito: Option<usize>,
}

#[derive(Serialize)]
struct PuntiCitati {
    dichiarati: usize,
    dentro_la_griglia: usize,
    nota: &'static str,
}

#[derive(Serialize)]
struct VerificaOmbra {
    coppie_verificate: usize,
    coppie_corte: usize,
    coppie_al_bordo: usize,
    coppie_senza_impronta: usize,
    coppie_sovrapposte: usize,
    coppie_nel_rilievo: usize,
    coppie_coperte: usize,
    ore_notturne: usize,
    notte_tutta_in_ombra: bool,
    scarto_massimo_gradi: f64,
    scarto_medio_gradi: f64,
    altezza_minima_gradi: f64,
    scarto_ammesso_gradi: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    edificio: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ora: Option<String>,
    bandiera: bool,
    nota: &'static str,
}

/// The shadow of each Edificio alone, its length against the height of the
/// object.
#[derive(Serialize)]
struct VerificaLunghezzaOmbra {
    coppie_verificate: usize,
    coppie_corte: usize,
    coppie_al_bordo: usize,
    coppie_senza_impronta: usize,
    coppie_sovrapposte: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    rapporto_minimo: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rapporto_massimo: Option<f64>,
    rapporto_ammesso: (f64, f64),
    #[serde(skip_serializing_if = "Option::is_none")]
    edificio: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ora: Option<String>,
    bandiera: bool,
    nota: &'static str,
}

/// The shadow the Motore casts for each Edificio alone, its direction against
/// the geometry.
#[derive(Serialize)]
struct VerificaMotore {
    /// False without a pair to look at: the flag then stays down, and this says
    /// that nobody looked.
    eseguita: bool,
    coppie_verificate: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    scarto_massimo_gradi: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scarto_medio_gradi: Option<f64>,
    soglia_gradi: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    edificio: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ora: Option<String>,
    bandiera: bool,
    nota: String,
}

/// The step's own shadow against OMBRA's, cell by cell.
#[derive(Serialize)]
struct VerificaDueOmbre {
    ore_verificate: usize,
    ore_sole_basso: usize,
    celle_ore_diverse: usize,
    frazione: f64,
    soglia: f64,
    bandiera: bool,
    nota: &'static str,
}

/// The Ore whose record has direct radiation while the sun at the centre is at
/// or under the horizon: the direct goes to zero before the step.
#[derive(Serialize)]
struct DirettaSottoLOrizzonte {
    ore_portate_a_zero: usize,
    nota: &'static str,
}

/// The step's K↓ and K↑ over the Ore whose whole length is night.
#[derive(Serialize)]
struct VerificaNotteBuia {
    ore_verificate: usize,
    celle_non_buie: usize,
    bandiera: bool,
    nota: &'static str,
}

/// K↓ of every cell in the sun, against the two limits of [`limiti_al_sole`].
#[derive(Serialize)]
struct VerificaCieloAperto {
    /// Ore with at least one cell in the sun.
    ore_verificate: usize,
    celle_ore_verificate: usize,
    celle_ore_fuori: usize,
    /// The first cell out, with its limits before the tolerance.
    #[serde(skip_serializing_if = "Option::is_none")]
    ora: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cella: Option<(usize, usize)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    k_giu_wm2: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    limiti_wm2: Option<(f64, f64)>,
    tolleranza_wm2: f64,
    bandiera: bool,
    nota: &'static str,
}

#[derive(Serialize)]
struct OreCitate {
    /// One ISO 8601 interval per Ora, in the order of the Periodo.
    intervalli: Vec<String>,
}

#[derive(Serialize)]
struct CieloCitato {
    modello: ModelloDiCielo,
}

/// A value of the Giornale and the line of upstream it comes from.
#[derive(Serialize)]
struct ConRiga<T> {
    valore: T,
    riga: &'static str,
}

#[derive(Serialize)]
struct PersonaCitata {
    /// Which way the person looks, said of a seated one only (maeurong/OMBRA#81).
    #[serde(skip_serializing_if = "Option::is_none")]
    nota: Option<&'static str>,
    postura: ConRiga<Postura>,
    altezza_del_baricentro_m: ConRiga<f64>,
    abs_k: ConRiga<f64>,
    abs_l: ConRiga<f64>,
}

/// The five values the step reads for a surface, and the line they come from.
#[derive(Serialize)]
struct MaterialeCitato {
    albedo: f64,
    emissivita: f64,
    tgk: f64,
    tstart: f64,
    tmaxlst: f64,
    riga: String,
}

#[derive(Serialize)]
struct ClasseCitata {
    codice: u8,
    celle: usize,
    #[serde(flatten)]
    materiale: MaterialeCitato,
}

#[derive(Serialize)]
struct SuoloCitato {
    /// Cells no class of the table matched, which got upstream's fill values.
    celle_col_predefinito: usize,
    nota_sull_acqua: &'static str,
    nota_sotto_edificio: &'static str,
    /// One table per upstream class present in the Scenario.
    classi: Vec<ClasseCitata>,
}

#[derive(Serialize)]
struct MuriCitati {
    soglia_m: f64,
    lato_del_filtro_celle: usize,
    celle_muro: usize,
    altezza_massima_m: f64,
    celle_muro_senza_edificio: usize,
    edifici_sul_bordo: usize,
    celle_muro_orientate_dal_gradiente: usize,
    /// Said only of a Scenario that has such Muri (maeurong/OMBRA#82).
    #[serde(skip_serializing_if = "Option::is_none")]
    nota_sull_orientamento: Option<&'static str>,
    materiale: MaterialeCitato,
}

#[derive(Serialize)]
struct StatoInizialeCitato {
    firstdaytime: i32,
    timeadd: f64,
    timestep_dec: f64,
    /// Whether the six rasters of the state start at zero.
    raster_a_zero: bool,
    riga: &'static str,
}

#[derive(Serialize)]
struct RecordCitato {
    mese: u32,
    giorno: u32,
    ora: u32,
}

#[derive(Serialize)]
struct ClearnessCitato {
    valore: f64,
    /// The record the index was computed from.
    #[serde(skip_serializing_if = "Option::is_none")]
    da: Option<RecordCitato>,
    /// The index when there is no such record.
    #[serde(skip_serializing_if = "Option::is_none")]
    ripiego: Option<f64>,
    riga: &'static str,
}

#[derive(Serialize)]
struct StatoTermicoCitato {
    iniziale: StatoInizialeCitato,
    criterio_di_notte: &'static str,
    clearness_della_prima_notte: ClearnessCitato,
    nota: &'static str,
    /// How many Ore of the Periodo come before the first reset of the state to
    /// the initial one. The Giornale defines it in `nota`, with the three cases.
    ore_dallo_stato_iniziale: u32,
}

#[derive(Serialize)]
struct SogliaCitata {
    categoria: CategoriaDiStress,
    /// The lower bound of the Categoria, excluded.
    oltre_c: f64,
}

/// The cell-Ore whose UTCI fell outside the fit, by the bound exceeded. The
/// field names are the ones `LimiteSuperato` serialises to.
#[derive(Serialize, Default)]
struct CelleEstrapolate {
    temperatura_dell_aria: usize,
    scarto_radiante: usize,
    vento: usize,
}

impl CelleEstrapolate {
    fn conta(&mut self, limite: LimiteSuperato) {
        match limite {
            LimiteSuperato::TemperaturaDellAria => self.temperatura_dell_aria += 1,
            LimiteSuperato::ScartoRadiante => self.scarto_radiante += 1,
            LimiteSuperato::Vento => self.vento += 1,
        }
    }
}

#[derive(Serialize)]
struct UtciCitata {
    fonte: &'static str,
    regola_del_vento: &'static str,
    nota: &'static str,
    soglie: Vec<SogliaCitata>,
    celle_ora_estrapolate: CelleEstrapolate,
}

const RIGA_DELL_ALTEZZA: &str = "solweig@41840b7 rust/src/pipeline_scalars.rs:103-105, \
    pysrc/solweig/constants.py:56-57";
const RIGA_DELLA_POSTURA: &str = "solweig@41840b7 pysrc/solweig/models/config.py:288 \
    (il predefinito di monte è in piedi); la scelta è del Progetto";
const RIGA_DI_ABS_K: &str = "solweig@41840b7 pysrc/solweig/models/config.py:289; \
    umep-solweig@ff5bc5c tests/tests_data/solweig_parameters.json:310";
const RIGA_DI_ABS_L: &str = "solweig@41840b7 pysrc/solweig/models/config.py:290; \
    umep-solweig@ff5bc5c tests/tests_data/solweig_parameters.json:311 ha 0.95";
const RIGA_DEI_MURI: &str = "solweig@41840b7 pysrc/solweig/computation.py:323-327";
const NOTA_SULL_ORIENTAMENTO: &str = "dove monte non prende dal filtro l'orientamento di un \
    Muro, OMBRA lo ricava dal gradiente del modello di superficie. Succede vicino al bordo della \
    Griglia, nella fascia che il filtro salta: con celle di 1 m, le prime quattro righe e colonne \
    e le ultime sei. Con celle di 15,5 cm o meno succede anche altrove, per lo più dove almeno 30 \
    Muri in fila guardano a nord nel disegno. Anche monte ripiega sul gradiente, ma scambia gli \
    argomenti di atan2: gira di 90° i Muri paralleli agli assi della Griglia, e gli altri da 0° a \
    180°. OMBRA segue l'ordine del codice Python di UMEP (umep-solweig), quindi qui l'orientamento \
    può scostarsi da quello di monte. Righe: solweig@41840b7 rust/src/wall_aspect.rs:358-365; \
    umep-solweig@ff5bc5c src/umep_solweig/functions/wallalgorithms.py:208-225";
const RIGA_DELLO_STATO_INIZIALE: &str = "solweig@41840b7 pysrc/solweig/models/state.py:61-83, \
    pysrc/solweig/timeseries.py:463-471 e :587-588; umep-solweig@ff5bc5c \
    src/umep_solweig/functions/SOLWEIGpython/Solweig_run.py:620-626";
const CRITERIO_DI_NOTTE: &str = "dopo ogni Ora, con il sole al centro dell'Ora a quota maggiore \
    di 0 lo Stato termico passa al giorno (firstdaytime 0); a quota 0 o minore torna all'inizio \
    (firstdaytime 1, timeadd 0). Il primo passo notturno si calcola ancora con lo stato del \
    giorno. Righe: solweig@41840b7 pysrc/solweig/computation.py:723-727 e \
    pysrc/solweig/models/weather.py:290-292; umep-solweig@ff5bc5c \
    src/umep_solweig/functions/SOLWEIGpython/Solweig_2026a_calc_forprocessing.py:579 e :701-702";
const RIGA_DEL_CLEARNESS: &str = "solweig@41840b7 pysrc/solweig/timeseries.py:138-143";
const RIGA_DEL_RIPIEGO: &str = "solweig@41840b7 pysrc/solweig/timeseries.py:138";
const NOTA_SULL_ACQUA: &str = "l'acqua resta alla classe 7 di monte senza una temperatura \
    sua: il passo la cerca alla classe 3. Una divergenza nota e dichiarata, non corretta: \
    https://github.com/umep-dev/umep-solweig/issues/4";
const NOTA_DELLA_PERSONA_SEDUTA: &str = "la persona seduta guarda lungo gli assi della Griglia: \
    il Motore dà al suo corpo quattro facce, allineate a quegli assi. Su un sito vuoto, con il \
    meteo di Perugia, la direzione in cui la persona guarda sposta la Tmrt fino a 2,3 °C \
    d'estate e 1,8 d'inverno, e la UTCI fino a 0,6: scarti misurati a partire dagli assi di una \
    Griglia ruotata di 21°, nelle 48 Ore dal 15 luglio e dal 15 gennaio";
const NOTA_SOTTO_EDIFICIO: &str = "sotto gli Edifici il suolo prende la classe 2 di monte, \
    i tetti, qualunque sia la classe della cella (src/suolo.rs:163-171). Misura a mano del \
    2026-12-26 su Bastia d'estate, con la rotazione della Griglia a zero, Corse registrate \
    contro monte: dando invece a quelle celle la loro classe, la Tmrt fuori dagli Edifici non \
    cambia (scarto massimo 0 °C) e sotto cambia fino a 5,25 °C";
/// Appended to the note of each Strato di chioma when there are more than one.
const NOTA_SUI_DUE_STRATI: &str = " OMBRA tiene due Strati di chioma dove monte ne tiene uno \
    solo. Misura a mano del 2026-12-26 su Bastia d'inverno, con la rotazione della Griglia a \
    zero, Corse registrate contro monte: due Strati contro uno, raggio e cielo insieme, spostano \
    la Tmrt fino a 17,03 °C in una cella, 0,18 °C al 95° percentile, con 46579 celle × Ore \
    oltre 1e-3 °C su 120000. Nella stessa misura, con uno Strato solo OMBRA e monte stanno \
    entro 3,1e-5 °C.";
const NOTA_DELLO_STATO_TERMICO: &str = "ore_dallo_stato_iniziale ha tre casi. Vale 0 se l'Ora 0 è di notte: parte dallo \
    stato iniziale, ma si conta zero perché il ritorno all'inizio la segue subito. Se il Periodo \
    comincia di giorno, vale l'indice della prima Ora di notte, contato da zero, più uno: \
    quell'Ora si calcola ancora con lo stato del giorno. Se nessuna Ora è di notte, vale le Ore \
    del Periodo. Righe: docs/ricerca/01-passo-fuso.md:228-229 e docs/ricerca/04-stato-termico.md:259. \
    timestep_dec è 1/24 in f32, cioè 0.0416666679, il valore che il passo legge";
const NOTA_DELLA_UTCI: &str = "una UTCI sopra una soglia sta nella Categoria di stress che \
    comincia lì; sotto l'ultima soglia sta la Categoria più fredda. Un valore fuori dal \
    polinomio si calcola lo stesso e qui si conta: nulla si ritocca per farlo rientrare";

fn materiale_citato(valori: [f32; 5], riga: &str) -> MaterialeCitato {
    let [albedo, emissivita, tgk, tstart, tmaxlst] = valori.map(|v| arrotonda(f64::from(v)));
    MaterialeCitato {
        albedo,
        emissivita,
        tgk,
        tstart,
        tmaxlst,
        riga: riga.to_owned(),
    }
}

fn suolo_citato(conteggio: &ConteggioDelSuolo) -> SuoloCitato {
    let classi = CLASSI_DI_MONTE
        .iter()
        .filter_map(|c| {
            let celle = *conteggio.per_classe.get(&c.codice.to_string())?;
            Some(ClasseCitata {
                codice: c.codice,
                celle,
                materiale: materiale_citato(
                    [c.albedo, c.emissivita, c.tgk, c.tstart, c.tmaxlst],
                    &format!("solweig@41840b7 {}", c.riga),
                ),
            })
        })
        .collect();
    SuoloCitato {
        celle_col_predefinito: conteggio.per_classe.get(RIEMPIMENTO).copied().unwrap_or(0),
        nota_sull_acqua: NOTA_SULL_ACQUA,
        nota_sotto_edificio: NOTA_SOTTO_EDIFICIO,
        classi,
    }
}

fn muri_citati(soglia_m: f64, conteggio: &ConteggioDeiMuri) -> MuriCitati {
    MuriCitati {
        soglia_m,
        lato_del_filtro_celle: conteggio.lato_del_filtro_celle,
        celle_muro: conteggio.celle_muro,
        altezza_massima_m: arrotonda(conteggio.altezza_massima_m),
        celle_muro_senza_edificio: conteggio.celle_muro_senza_edificio,
        edifici_sul_bordo: conteggio.edifici_sul_bordo,
        celle_muro_orientate_dal_gradiente: conteggio.celle_muro_orientate_dal_gradiente,
        nota_sull_orientamento: (conteggio.celle_muro_orientate_dal_gradiente > 0)
            .then_some(NOTA_SULL_ORIENTAMENTO),
        materiale: materiale_citato(
            [
                motore::ALBEDO_DEI_MURI,
                motore::EMISSIVITA_DEI_MURI,
                motore::TGK_DEI_MURI,
                motore::TSTART_DEI_MURI,
                motore::TMAXLST_DEI_MURI,
            ],
            RIGA_DEI_MURI,
        ),
    }
}

fn persona_citata(postura: Postura) -> PersonaCitata {
    let persona = motore::persona(postura);
    PersonaCitata {
        nota: match postura {
            Postura::Seduta => Some(NOTA_DELLA_PERSONA_SEDUTA),
            Postura::InPiedi => None,
        },
        postura: ConRiga {
            valore: postura,
            riga: RIGA_DELLA_POSTURA,
        },
        altezza_del_baricentro_m: ConRiga {
            valore: arrotonda(f64::from(persona.height)),
            riga: RIGA_DELL_ALTEZZA,
        },
        abs_k: ConRiga {
            valore: arrotonda(f64::from(persona.abs_k)),
            riga: RIGA_DI_ABS_K,
        },
        abs_l: ConRiga {
            valore: arrotonda(f64::from(persona.abs_l)),
            riga: RIGA_DI_ABS_L,
        },
    }
}

fn stato_termico_citato(
    clearness: ClearnessPortato,
    ore_dallo_stato_iniziale: u32,
) -> StatoTermicoCitato {
    // Read from the function that builds it, not copied by hand.
    let iniziale = stato_termico::iniziale((1, 1));
    let raster_a_zero = [
        &iniziale.tgmap1,
        &iniziale.tgmap1_e,
        &iniziale.tgmap1_s,
        &iniziale.tgmap1_w,
        &iniziale.tgmap1_n,
        &iniziale.tgout1,
    ]
    .iter()
    .all(|r| r.iter().all(|&v| v == 0.0));
    StatoTermicoCitato {
        iniziale: StatoInizialeCitato {
            firstdaytime: iniziale.firstdaytime,
            timeadd: f64::from(iniziale.timeadd),
            timestep_dec: f64::from(iniziale.timestep_dec),
            raster_a_zero,
            riga: RIGA_DELLO_STATO_INIZIALE,
        },
        criterio_di_notte: CRITERIO_DI_NOTTE,
        clearness_della_prima_notte: ClearnessCitato {
            valore: arrotonda(clearness.valore),
            da: clearness.da.map(|r| RecordCitato {
                mese: r.mese,
                giorno: r.giorno,
                ora: r.ora,
            }),
            ripiego: clearness.da.is_none().then_some(clearness.valore),
            riga: if clearness.da.is_some() {
                RIGA_DEL_CLEARNESS
            } else {
                RIGA_DEL_RIPIEGO
            },
        },
        nota: NOTA_DELLO_STATO_TERMICO,
        ore_dallo_stato_iniziale,
    }
}

fn utci_citata(celle_ora_estrapolate: CelleEstrapolate) -> UtciCitata {
    UtciCitata {
        fonte: "Bröde et al. (2012), il polinomio nella copia vendorata di solweig",
        regola_del_vento: "a 10 m, dal file, mai ritoccato",
        nota: NOTA_DELLA_UTCI,
        soglie: SOGLIE_DELLE_CATEGORIE
            .iter()
            .map(|&(categoria, oltre_c)| SogliaCitata { categoria, oltre_c })
            .collect(),
        celle_ora_estrapolate,
    }
}

/// The parameters the Impronta is taken over: everything that decides the
/// answer, or what the Giornale says of it, and is not already an input file.
#[derive(Serialize)]
struct Parametri<'a> {
    griglia: &'a Griglia,
    scenario: &'a Scenario,
    periodo: &'a Periodo,
    scelte: &'a ScelteDiProgetto,
    verifiche: &'a VerificheDiProgetto,
}

// ---------------------------------------------------------------------------

/// Latitude, longitude and clock offset of a Griglia, with the weather file
/// the offset comes from.
///
/// The offset is the one the weather file declares, and a Corsa without a file
/// that reads stops: the longitude can stand in for a time zone to the nearest
/// hour, but nothing can stand in for the weather. A file that reads and is not
/// hourly stops it as well.
fn coordinate<'a>(
    griglia: &Griglia,
    meteo: Result<&'a Epw, &MeteoError>,
    file: &Path,
) -> Result<(Luogo, &'a Epw), CorsaError> {
    let (longitudine, latitudine) = griglia.origine;
    if !griglia.crs.eq_ignore_ascii_case("EPSG:4326")
        || !(-90.0..=90.0).contains(&latitudine)
        || !(-180.0..=180.0).contains(&longitudine)
    {
        return Err(CorsaError::SenzaLatitudine {
            crs: griglia.crs.clone(),
            origine: griglia.origine,
        });
    }
    let epw = match meteo {
        Ok(epw) => epw,
        Err(e) if e.non_orario() => return Err(CorsaError::MeteoNonOrario(e.clone())),
        Err(e) => {
            return Err(CorsaError::SenzaMeteo {
                file: file.to_path_buf(),
                assente: !file.exists(),
                motivo: e.clone(),
            })
        }
    };
    // The weather file states its time zone, and the hours it carries are
    // written against that zone. Deriving one from the longitude instead was a
    // guess with a whole hour of granularity — fifteen degrees of hour angle,
    // enough to move every shadow — and it cannot represent the half-hour and
    // quarter-hour zones at all.
    // The altitude of the sun's observer is the station's, as upstream's
    // `Location.from_epw` (solweig@41840b7 pysrc/solweig/models/location.py:221).
    Ok((
        Luogo {
            latitudine,
            longitudine,
            fuso_ore: epw.fuso_ore,
            quota_m: epw.quota_m,
        },
        epw,
    ))
}

/// The record of each Ora of a Periodo, in order: Ora `k`, counted from zero,
/// is element `k`, because [`Epw::ore_dal`] already begins at hour 1 of the
/// first day. An Ora runs from `k` to `k + 1` hours after midnight and its sun
/// is at the centre; the record of hour `k + 1` is the average over that hour
/// and is the one the Ora takes. Measured at Bastia in
/// `docs/ricerca/02-sole-meta-passo.md:105`, with the decisions in ticket #21
/// of `maeurong/OMBRA` and ADR 0005.
///
/// Everything the Motore needs from the weather is checked here and nothing is
/// filled: a value the file declares missing or writes as a number that is not
/// finite, and a value outside the range upstream accepts for it, stop the
/// Corsa and name the Ora. The wind is the exception
/// and is not checked: an Ora without it has no UTCI and everything else of it
/// stands.
///
/// A Periodo that runs off the end of the file goes on from its first hour only
/// when the file is a whole year, as [`Epw::e_anno_intero`] says. A file cut
/// anywhere else has no hour after its last, and the Corsa stops instead of
/// inventing one.
///
/// # Errors
///
/// [`CorsaError::DataImpossibile`], before anything else, for a first day that is
/// not a date or comes before 1583: an error on a value names its Ora, and a day
/// that is not a date has none. [`CorsaError::MeteoNonAbbinato`] for a time zone
/// an Ora cannot be written against, a Periodo that does not fit the file, or a
/// date the file lacks; [`CorsaError::MeteoMancante`] and
/// [`CorsaError::ValoreFuoriIntervallo`] for the values.
pub fn record_delle_ore<'a>(
    epw: &'a Epw,
    periodo: &Periodo,
) -> Result<Vec<&'a ValoriOrari>, CorsaError> {
    let inizio = periodo.inizio;
    if inizio.giorno_dell_anno().is_none() || i64::from(inizio.anno) < sole::PRIMO_ANNO_GREGORIANO {
        return Err(CorsaError::DataImpossibile {
            periodo: periodo.nome.clone(),
            inizio,
        });
    }
    if !epw.fuso_ore.is_finite() || epw.fuso_ore.abs() > 24.0 {
        return Err(CorsaError::MeteoNonAbbinato(NonAbbinato::Fuso(
            epw.fuso_ore,
        )));
    }
    if epw.si_avvolge(periodo.inizio, periodo.ore) && !epw.e_anno_intero() {
        return Err(CorsaError::MeteoNonAbbinato(NonAbbinato::FileCorto {
            periodo: periodo.nome.clone(),
            ore: periodo.ore,
            inizio: periodo.inizio,
        }));
    }
    let record = epw
        .ore_dal(periodo.inizio, periodo.ore)
        .map_err(|e| CorsaError::MeteoNonAbbinato(NonAbbinato::Giorno(e)))?;
    for (ora, valori) in (0u32..).zip(&record) {
        let iso = || {
            ore::intervallo_iso(periodo.inizio, ora, epw.fuso_ore).ok_or_else(|| {
                CorsaError::MeteoNonAbbinato(NonAbbinato::OraNonScrivibile {
                    periodo: periodo.nome.clone(),
                    ora,
                })
            })
        };
        let del_record = [
            (Grandezza::Temperatura, valori.temperatura_c),
            (Grandezza::Umidita, valori.umidita_relativa),
            (Grandezza::Pressione, valori.pressione_hpa),
            (Grandezza::Globale, valori.globale_orizzontale_wm2),
            (Grandezza::Diretta, valori.diretta_normale_wm2),
            (Grandezza::Diffusa, valori.diffusa_orizzontale_wm2),
        ];
        // A value that is not a finite number is as missing as a sentinel: the
        // reader takes "NaN" and "inf" for numbers, and a NaN would pass every
        // range below.
        if let Some(&(campo, _)) = del_record
            .iter()
            .find(|(_, valore)| !valore.is_some_and(f64::is_finite))
        {
            return Err(CorsaError::MeteoMancante { ora: iso()?, campo });
        }
        for (campo, valore) in del_record {
            if let Some(valore) = valore.filter(|v| !campo.ammesso().contains(v)) {
                return Err(CorsaError::ValoreFuoriIntervallo {
                    ora: iso()?,
                    campo,
                    valore,
                });
            }
        }
    }
    Ok(record)
}

/// The sun of an Ora is computed at its centre: Ora `k` of a Periodo, counted
/// from zero, runs from `k` to `k + 1` hours after midnight of the first day,
/// on the clock of the time zone, and has its sun at `k + 0:30`. An EPW record
/// integrates its radiations over the hour that ends at its label, so the
/// centre is the instant that stands for them. Decided in ticket #35 of
/// `maeurong/OMBRA`.
///
/// One sun per Ora: everything `marcia` computes in an Ora comes from it.
const CENTRO_DELL_ORA_H: f64 = 0.5;

/// What `[sole]` says in every Giornale, followed by what the weather file
/// adds.
const NOTA_DEL_SOLE: &str = "posizione solare dallo SPA di solweig (NREL/TP-560-34302), \
    portato in OMBRA e non chiesto al Motore. Lo SPA conta l'azimut dal nord vero, in senso \
    orario. rotazione_applicata_gradi dice a quanti gradi dal nord vero, in senso orario, \
    punta l'asse y della Griglia: la Corsa la sottrae all'azimut e riporta il risultato fra 0 \
    e 360. Ombre, passo e verifiche leggono l'azimut contato da quell'asse. La Verifica \
    del Motore controlla il verso delle righe e la convenzione dell'azimut, non il sole né la \
    rotazione: se nel Progetto la rotazione è scritta male, può accorgersene solo chi legge. \
    L'Ora k di un Periodo, contata da zero, va da k a k + 1 ore dopo la mezzanotte del primo \
    giorno, nel fuso scritto in fuso_ore. \
    Il sole dell'Ora sta al suo centro, a k + 0:30, ed è uno solo per le ombre, le ore di sole, \
    le serie dei Punti di osservazione e la verifica dell'ombra";
const NOTA_DEL_FILE_METEO: &str = ". Le ore di un file EPW sono in ora solare tutto l'anno, \
    senza spostamento estivo, e il fuso che le colloca nel giorno è quello dichiarato dal \
    file. minuti_del_file_meteo elenca i valori che il campo minuto assume nel file: 0 e 60 \
    sono le due scritture di un file orario, l'ora la dà il campo ora e il minuto non sposta \
    il sole";

const FONTE_FILE_METEO: &str = "file meteo";

const NOTA_DEL_VERSO: &str =
    "Il verso dell'ombra di ogni Edificio, misurato per ogni coppia Edificio-Ora \
    con il sole a 10° o più. La verifica \
    confronta l'ombra della Corsa con l'ombra attesa, cioè l'Edificio proiettato \
    da solo dal calcolo delle ombre del Motore nella finestra di \
    [verifica_lunghezza_ombra]: lo scarto è l'angolo, visto dal centro \
    dell'impronta, fra il centro delle celle che la Corsa illumina per meno di \
    metà e il centro dell'ombra attesa, contate sulle stesse celle. Sono le celle \
    della finestra fuori dall'impronta, tolte quelle dove un altro Edificio \
    proiettato da solo fa ombra, quelle che uno Strato di chioma ombreggia, quelle \
    che il terreno da solo mette in ombra e i tetti di altri Edifici dove l'ombra \
    non arriva. Un tetto conta quando un raggio del Motore partito dall'impronta \
    ci arriva sopra la sua quota, con gli stessi passi del calcolo delle ombre. La \
    soglia è scarto_ammesso_gradi, 45°. La verifica vede un sole sbagliato nella \
    sola Corsa: a Bastia, sul file meteo di Perugia, nello stato di fatto, con \
    la rotazione della Griglia a zero e l'azimut del sole della Corsa spostato di \
    +5, -5, +10, -10, +15, -15, +20, \
    -20, +30 e -30° lo scarto massimo arriva d'estate a 15, 18, 24, 36, 32, 79, \
    64, 81, 90 e 94°, d'inverno a 17, 13, 28, 24, 38, 33, 42, 41, 44,8 e 49°. \
    D'estate la bandiera si alza da -15° e da +20°, d'inverno solo con -30°: +30° \
    resta a 44,8°, sotto la soglia. Si misurano le coppie che \
    [verifica_lunghezza_ombra] misura, e le altre si contano a parte con gli \
    stessi nomi e la stessa regola: coppie_corte, coppie_al_bordo, \
    coppie_senza_impronta, coppie_sovrapposte. Una coppia con l'ombra attesa che \
    tocca il bordo della Griglia, o che ne esce del tutto, non si misura: quello \
    che il bordo lascia dell'ombra sposterebbe il verso. In più coppie_nel_rilievo \
    conta quelle con l'ombra attesa che cade anche solo in parte dove il terreno \
    da solo fa ombra, perché lì l'ombra dell'Edificio si confonde con quella del \
    rilievo; e coppie_coperte conta quelle a cui restano meno di 4 celle d'ombra \
    attesa fra quelle che la verifica conta, o con il centro di quelle celle sul \
    centro dell'impronta, perché allora non c'è un verso da confrontare. Succede \
    accanto a un Edificio più alto o alto quasi quanto il suo, e quando la \
    Derivazione schiaccia l'Edificio e l'ombra attesa resta vuota: quel caso \
    [verifica_lunghezza_ombra] lo segnala con rapporto 0. Le esclusioni non \
    leggono l'ombra della Corsa, ma l'ombra attesa viene dallo stesso calcolo \
    delle ombre del Motore: un errore lì dentro cambia anche l'ombra attesa e può \
    spostare le coppie fra i contatori. I sette contatori sommano \
    le stesse coppie dei cinque di [verifica_lunghezza_ombra]. Un Edificio \
    misurato a cui non resta nessuna cella d'ombra della Corsa ha \
    scarto 180°, perché un sole che porta l'ombra altrove non deve passare \
    inosservato. La bandiera si alza alla prima coppia oltre la soglia: \
    edificio e ora dicono quale, contando gli Edifici da zero. Si alza anche \
    quando di notte il Motore illumina almeno una cella della Griglia, e quando \
    nessuna coppia è misurata, perché una verifica non eseguita non è una verifica \
    passata: senza Edifici o senza Ore con il sole a 10° o più la causa sta nel \
    Progetto stesso, con tutte le coppie escluse la dicono i sei contatori a \
    parte. Quello che [verifica_ombra] e [verifica_lunghezza_ombra] non colgono: \
    un errore d'azimut dentro il calcolo delle ombre del Motore, che sposta \
    insieme l'ombra della Corsa e quella attesa: lo cerca [verifica_motore]; \
    un modello specchiato all'ingresso, perché il Motore \
    e le verifiche leggono lo stesso raster, e lo difendono i test di \
    tests/da_inx.rs; un passo della Griglia sbagliato, che non cambia il verso \
    dell'ombra e che [verifica_lunghezza_ombra] usa sia per proiettare l'ombra sia \
    per misurarla, quindi l'errore si compensa (il passo della Griglia raddoppiato \
    nel solo Motore è un altro difetto, e [verifica_lunghezza_ombra] lo coglie); \
    gli errori d'azimut della sola Corsa più piccoli di quelli che sopra alzano la \
    bandiera; un azimut sbagliato prima di tutte e due, per un errore nel calcolo \
    del sole o per una rotazione della Griglia scritta male nel Progetto: quella \
    applicata sta in [sole], in rotazione_applicata_gradi";

/// What `[verifica_motore]` says in the Giornale of a Corsa with that threshold.
fn nota_del_motore(soglia_gradi: f64) -> String {
    let soglia = soglia_gradi.to_string().replace('.', ",");
    format!(
        "La direzione dell'ombra che il Motore proietta per ogni Edificio da solo, \
         confrontata con quella che la geometria prevede: l'ombra di un prisma alto quanto \
         l'Edificio sulla sua impronta, su un suolo piano, cioè l'impronta trascinata in \
         senso opposto al sole, calcolata sulla geometria continua e senza il Motore. Lo \
         scarto è il giro dell'azimut, contato senza segno, che sovrappone meglio l'ombra \
         geometrica a quella del Motore, cioè che lascia la minore area coperta da una sola \
         delle due. A ogni giro l'ombra geometrica prende la lunghezza che si sovrappone \
         meglio fra 0,65 e 1,15 volte quella attesa, che è l'altezza dell'Edificio divisa \
         per la tangente dell'altezza del sole. Sono le lunghezze che \
         [verifica_lunghezza_ombra] lascia passare: un'ombra del Motore più corta o più \
         lunga di una cella sposta la lunghezza, non il giro. Il giro si cerca ogni 0,5°, \
         fino a 48° da una parte e dall'altra. Se il giro migliore non copre nessuna cella \
         del Motore lo scarto è 180°. La soglia in uso è {soglia}°. La sceglie l'utente per \
         l'intero Progetto, da 4 a 45°, con soglia_del_motore_gradi nella sezione \
         [verifiche] di progetto.toml; se manca vale 5°. La bandiera si alza alla prima \
         coppia Edificio-Ora con lo scarto oltre la soglia: edificio e ora dicono quale, \
         contando gli Edifici da zero. Una bandiera alzata dice che il Motore e la \
         geometria non concordano; dallo scarto non si capisce quale dei due sbaglia. Si \
         guardano le coppie che [verifica_lunghezza_ombra] misura, quindi con il sole a 10° \
         o più, ma solo con l'ombra attesa lunga almeno 12 celle e con il verso \
         riconoscibile: girando l'ombra geometrica di 12°, da una parte e dall'altra, \
         l'area coperta da una sola delle due posizioni deve crescere di almeno 20 celle. \
         Le ombre sotto le 12 celle non si guardano, perché lì lo scarto cresce anche con \
         il Motore sano. Non si guardano nemmeno le coppie senza ombra del Motore e quelle \
         in cui 0,65 volte la lunghezza attesa, in celle, supera la somma delle righe e \
         delle colonne della Griglia: [verifica_lunghezza_ombra] le segnala già, con un \
         rapporto sotto 0,65. coppie_verificate conta le coppie guardate. Se non c'è \
         nemmeno una coppia da guardare, la verifica non è stata eseguita: il campo \
         eseguita vale false, gli scarti mancano e la bandiera resta giù, al contrario di \
         quelle di [verifica_ombra] e [verifica_lunghezza_ombra]. Può succedere a un \
         Progetto sano: con Edifici di 3 m e il passo di 2 m le 12 celle non si raggiungono \
         mai. Con il Motore sano lo scarto arriva al più a 3,5° su un banco di 430 impronte \
         con i lati paralleli agli assi della Griglia e ombre da 12 a 70 celle: rettangoli \
         fino a 100 per 100 celle; L, U, T, Z e impronte a corte con il lato da 6 a 100 \
         celle e i bracci spessi da 2 a 16; L con i bracci diversi; due blocchi staccati. \
         Gli Edifici sono alti 3, 6, 10, 20 e 40 m, il passo è di 1 e 2 m, il sole va da \
         10° a 75° ogni 5° e l'azimut cambia ogni 5°. Con le impronte girate rispetto a \
         quegli assi lo scarto del Motore sano può essere più grande, ma di rado. Su \
         stecche lunghe 45, 60 e 90 celle, girate di 10°, 17,5°, 25° e 45°, con ombre da 12 \
         a 14 celle e l'azimut ogni 2,5°, arriva a 3,5° se sono larghe da 6 a 12 celle. Se \
         sono larghe da 2 a 4 arriva a 7,5°, e supera i 5° in 4 coppie su 20.036: l'ombra \
         di una stecca così sottile è una striscia lungo il fianco, e un'ombra più corta e \
         più girata copre quasi le stesse celle. Con un Edificio di questa forma la \
         bandiera può alzarsi anche se il Motore è sano. Sono misure, non limiti garantiti: \
         il banco non copre tutte le forme. Su 167 delle 430 impronte, con l'azimut ogni \
         15°, il sole è stato girato nel solo Motore di 2,5°, 5°, 7,5°, 10°, 15°, 20° e \
         30°, da una parte e dall'altra. Il più piccolo di questi errori che la verifica \
         vede in almeno il 95% delle coppie, con ombre da 12 a 20 celle, da 20 a 40 e da 40 \
         a 70, è di 7,5°, 7,5° e 5° con la soglia a 4°; di 7,5° in tutte e tre le fasce con \
         la soglia a 5°; di 10°, 7,5° e 7,5° con la soglia a 6°. Per le altre soglie non è \
         misurato. Se il Motore sbaglia di molto l'azimut, fino a proiettare l'ombra dalla \
         parte opposta, lo scarto può essere piccolo e la bandiera può restare giù: dentro \
         una corte, o lungo un fianco, le due ombre hanno comunque celle in comune. \
         Quell'errore lo segnala [verifica_lunghezza_ombra], perché nella direzione attesa \
         l'ombra del Motore è troppo corta. Un errore d'azimut uguale nel Motore e nella \
         geometria non si vede, a nessuna soglia: per esempio se è sbagliata la posizione \
         del sole, che è la stessa per tutti e due. Un errore nella lunghezza attesa lo \
         prende [verifica_lunghezza_ombra], da 0,85 volte quella vera in giù e da 1,5 in \
         su, in quasi tutte le Corse simulate sul banco. Uno nella sola lunghezza \
         dell'ombra geometrica, fra 0,85 e 1,45 volte quella vera, non lo vede nessuna \
         delle due verifiche; fuori da quei limiti lo vede solo questa, e solo in una parte \
         delle coppie. I metodi sono in docs/ricerca/08-secondo-modo-ombra.md, \
         docs/ricerca/09-verifica-geometria.md e docs/ricerca/10-geometria-nelle-corse.md, \
         che cercavano il giro in due passate, prima ogni 3° e poi ogni 0,5°. Le misure con \
         il Motore sano e quelle con il sole girato nel solo Motore sono rifatte con \
         src/corsa/prove/banco_del_motore.rs."
    )
}

/// The centre of `celle`, in cells, along the axes of the Griglia: cell (riga,
/// colonna) spans `x` from `colonna` to `colonna + 1` and `y` from
/// `ny - 1 - riga` to `ny - riga`, so row 0 is the northernmost. `None` with no
/// cell.
fn centro(celle: impl Iterator<Item = (usize, usize)>, ny: usize) -> Option<(f64, f64)> {
    let (x, y, n) = celle.fold((0.0, 0.0, 0usize), |(x, y, n), (riga, colonna)| {
        (
            x + colonna as f64 + 0.5,
            y + (ny - riga) as f64 - 0.5,
            n + 1,
        )
    });
    (n > 0).then_some((x / n as f64, y / n as f64))
}

/// Whether `impronta` covers the cell at (riga, colonna).
fn nell_impronta(
    impronta: &[(Range<usize>, Range<usize>)],
    (riga, colonna): (usize, usize),
) -> bool {
    impronta
        .iter()
        .any(|(righe, colonne)| righe.contains(&riga) && colonne.contains(&colonna))
}

/// The cells of `impronta`, each once where its rectangles overlap.
fn celle_dell_impronta(
    impronta: &[(Range<usize>, Range<usize>)],
) -> impl Iterator<Item = (usize, usize)> + '_ {
    impronta
        .iter()
        .enumerate()
        .flat_map(move |(i, (righe, colonne))| {
            righe
                .clone()
                .flat_map(move |riga| colonne.clone().map(move |colonna| (riga, colonna)))
                .filter(move |&cella| !nell_impronta(&impronta[..i], cella))
        })
}

/// The azimuth, in degrees clockwise from the `y` axis of the Griglia, of the
/// line from `da` to `a`; `None` with the two in the same place.
fn azimut_fra((x_da, y_da): (f64, f64), (x_a, y_a): (f64, f64)) -> Option<f64> {
    let (dx, dy) = (x_a - x_da, y_a - y_da);
    (dx != 0.0 || dy != 0.0).then(|| dx.atan2(dy).to_degrees().rem_euclid(360.0))
}

/// Where `celle` lie seen from the centre of `impronta`: the azimuth of the
/// line from the centre of the one to the centre of the other, by [`centro`].
/// `None` with no cell, or with the two centres in the same place.
fn azimut_dall_impronta(
    impronta: &[(Range<usize>, Range<usize>)],
    celle: impl Iterator<Item = (usize, usize)>,
    ny: usize,
) -> Option<f64> {
    azimut_fra(
        centro(celle_dell_impronta(impronta), ny)?,
        centro(celle, ny)?,
    )
}

/// Degrees between two azimuths, from 0 to 180.
fn fra_gli_azimut(a: f64, b: f64) -> f64 {
    ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs()
}

/// One Edificio in one Ora, its shadow in the Corsa against the expected one.
///
/// `attese` is the expected shadow, the Edificio cast alone; `maschera` says
/// which cells take part, and it is decided on the expected geometry alone.
/// Both shadows are read on the same cells: those of `finestra` in `maschera`,
/// outside the footprint. The ground outside the expected shadow is in it
/// too, so a Corsa shadow thrown elsewhere moves its centre.
///
/// [`Verso::Coperto`] under [`CELLE_MINIME_DELL_OMBRA`] expected cells, or
/// with their centre on the footprint's: there is no direction to compare.
/// Otherwise the degrees between the two directions from the footprint's
/// centre, 180 when the Corsa shades none of those cells or shades them all
/// around the footprint's centre: a Corsa that throws the shadow out of reach
/// is the worst case, not an exclusion.
fn verso_dell_edificio(
    impronta: &[(Range<usize>, Range<usize>)],
    finestra: &(Range<usize>, Range<usize>),
    attese: &[(usize, usize)],
    maschera: impl Fn((usize, usize)) -> bool,
    illuminata: &Raster,
) -> Verso {
    let ny = illuminata.nrows();
    let fuori_dall_impronta = |cella| !nell_impronta(impronta, cella);
    let attese: Vec<_> = attese
        .iter()
        .copied()
        .filter(|&cella| fuori_dall_impronta(cella) && maschera(cella))
        .collect();
    let atteso = match azimut_dall_impronta(impronta, attese.iter().copied(), ny) {
        Some(atteso) if attese.len() as f64 >= CELLE_MINIME_DELL_OMBRA => atteso,
        _ => return Verso::Coperto,
    };
    let in_ombra = celle_dell_impronta(std::slice::from_ref(finestra))
        .filter(|&cella| illuminata[cella] < 0.5 && fuori_dall_impronta(cella) && maschera(cella));
    Verso::Scarto(
        azimut_dall_impronta(impronta, in_ombra, ny)
            .map_or(180.0, |visto| fra_gli_azimut(visto, atteso)),
    )
}

/// Points per cell, across the shadow and along it, in [`percorri_l_ombra`].
const PUNTI_PER_CELLA: f64 = 4.0;

/// Spreads points over the shadow a prism over `impronta` casts on flat
/// ground, up to `lunghezza` cells long opposite a sun at `azimut_gradi`, and
/// hands `visita` each point, in the cells of [`centro`], with the area it
/// stands for and how far past the footprint it lies along the shadow: the
/// points up to any length under `lunghezza` are the shadow that length casts.
/// `visita` can break the walk off.
///
/// The shadow is the footprint swept opposite the sun, minus the footprint, on
/// the continuous geometry and with nothing from the Motore. Lines run along
/// it, [`PUNTI_PER_CELLA`] per cell across, from its two sides inwards: a
/// shadow turned away from another one sticks out at a side. On each, past
/// every interval of the footprint the shadow runs up to `lunghezza` or to the
/// next interval, and gets a point in each of its equal steps,
/// [`PUNTI_PER_CELLA`] or a little more per cell, as far into the step as the
/// line's own offset in the golden-ratio sequence. With the sun along a side of
/// a footprint along the axes, the areas add up to the shadow's exactly;
/// otherwise a line across a corner measures the middle of a kink, and they are
/// a little off.
fn percorri_l_ombra(
    impronta: &[(Range<usize>, Range<usize>)],
    ny: usize,
    lunghezza: f64,
    azimut_gradi: f64,
    mut visita: impl FnMut((f64, f64), f64, f64) -> ControlFlow<()>,
) {
    /// Sorted and merged.
    fn unisci(mut intervalli: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
        intervalli.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut uniti: Vec<(f64, f64)> = Vec::with_capacity(intervalli.len());
        for (a, b) in intervalli {
            match uniti.last_mut() {
                Some(ultimo) if a <= ultimo.1 => ultimo.1 = ultimo.1.max(b),
                _ => uniti.push((a, b)),
            }
        }
        uniti
    }
    /// Where `origine + s * verso` lies between `minimo` and `massimo`.
    fn fra(origine: f64, verso: f64, minimo: f64, massimo: f64) -> (f64, f64) {
        if verso == 0.0 {
            if (minimo..=massimo).contains(&origine) {
                (f64::NEG_INFINITY, f64::INFINITY)
            } else {
                (0.0, 0.0)
            }
        } else {
            let (a, b) = ((minimo - origine) / verso, (massimo - origine) / verso);
            (a.min(b), a.max(b))
        }
    }

    let verso = (azimut_gradi + 180.0).to_radians();
    // `u` along the shadow, `v` across it.
    let u = (verso.sin(), verso.cos());
    let v = (-u.1, u.0);
    let rettangoli: Vec<_> = impronta
        .iter()
        .map(|(righe, colonne)| {
            (
                (colonne.start as f64, colonne.end as f64),
                ((ny - righe.end) as f64, (ny - righe.start) as f64),
            )
        })
        .collect();
    let (t_min, t_max) = rettangoli.iter().fold(
        (f64::INFINITY, f64::NEG_INFINITY),
        |(t_min, t_max), &((x0, x1), (y0, y1))| {
            [(x0, y0), (x0, y1), (x1, y0), (x1, y1)].iter().fold(
                (t_min, t_max),
                |(t_min, t_max), &(x, y)| {
                    let t = x * v.0 + y * v.1;
                    (t_min.min(t), t_max.max(t))
                },
            )
        },
    );
    // Rounded, not raised: a footprint along the axes keeps its edges on the
    // lines' edges, where a line in the middle measures it exactly.
    let linee = ((t_max - t_min) * PUNTI_PER_CELLA).round().max(1.0);
    let larghezza = (t_max - t_min) / linee;
    let n = linee as usize;
    for i in 0..n {
        let i = if i % 2 == 0 { i / 2 } else { n - 1 - i / 2 };
        let t = t_min + (i as f64 + 0.5) * larghezza;
        // Points at the same distance on every line would line up along a
        // footprint's side, and on a side along the axes they would cross a
        // cell's edge all together as the sun turns.
        let scarto = (0.5 + i as f64 * 0.618_033_988_749_895).fract();
        let impronta = unisci(
            rettangoli
                .iter()
                .map(|&((x0, x1), (y0, y1))| {
                    let (ax, bx) = fra(t * v.0, u.0, x0, x1);
                    let (ay, by) = fra(t * v.1, u.1, y0, y1);
                    (ax.max(ay), bx.min(by))
                })
                .filter(|(a, b)| b > a)
                .collect(),
        );
        for (j, &(_, b)) in impronta.iter().enumerate() {
            let fine = impronta
                .get(j + 1)
                .map_or(f64::INFINITY, |&(a, _)| a)
                .min(b + lunghezza);
            let passi = ((fine - b) * PUNTI_PER_CELLA).ceil().max(1.0);
            let passo = (fine - b) / passi;
            for k in 0..passi as usize {
                let oltre = (k as f64 + scarto) * passo;
                let s = b + oltre;
                let punto = (s * u.0 + t * v.0, s * u.1 + t * v.1);
                if visita(punto, passo * larghezza, oltre).is_break() {
                    return;
                }
            }
        }
    }
}

/// The cell (riga, colonna) the point `(x, y)` of [`centro`] falls in, on a
/// Griglia `ny` rows high; `None` south, west or north of it.
fn cella_del_punto((x, y): (f64, f64), ny: usize) -> Option<(usize, usize)> {
    let (colonna, da_sud) = (x.floor(), y.floor());
    (colonna >= 0.0 && da_sud >= 0.0 && da_sud < ny as f64)
        .then(|| (ny - 1 - da_sud as usize, colonna as usize))
}

/// How far, in degrees, [`scarto_dalla_geometria`] turns the geometric shadow
/// either way: past the 45° a Progetto may set as its threshold. A shadow the
/// Motore turns further, up to the opposite side, can still share cells with
/// the geometric one, in a courtyard or along a side, and come out at a small
/// turn: the length check flags it, because it falls short along the expected
/// direction.
const RICERCA_GRADI: f64 = 48.0;

/// The step of that search, in degrees. No coarser step comes first: under a
/// long and narrow Edificio the disagreement has valleys a few degrees apart,
/// and one of 3° stopped in the wrong one.
const PASSO_DEL_GIRO_GRADI: f64 = 0.5;

/// The turn of the geometric shadow, either way, whose cost in cells tells
/// whether [`scarto_dalla_geometria`] can measure a pair.
const GIRO_PER_IL_VERSO_GRADI: f64 = 12.0;

/// Least disagreement, in cells, that turning the geometric shadow by
/// [`GIRO_PER_IL_VERSO_GRADI`] either way must add for
/// [`scarto_dalla_geometria`] to measure the pair. With the search that tried
/// every 3° first, the most it strayed with no error was 17.5° with no minimum,
/// 12.5° with 8 cells, 9° with 20 and 8.5° with 30, which measures 6% fewer
/// pairs than 20 (maeurong/OMBRA#71). The bench of
/// `src/corsa/prove/banco_del_motore.rs` measures it with 20 alone.
const CELLE_PER_IL_VERSO: f64 = 20.0;

/// Whether turning the geometric shadow by [`GIRO_PER_IL_VERSO_GRADI`] adds
/// too few cells of disagreement, `aggiunte`, to tell its direction:
/// [`CELLE_PER_IL_VERSO`].
fn insensibile(aggiunte: f64) -> bool {
    aggiunte < CELLE_PER_IL_VERSO
}

/// The Motore's own shadow against the geometry: the turn, in degrees
/// clockwise, of the sun's azimuth that best lays the shadow of the prism over
/// `impronta`, cast by [`percorri_l_ombra`], on the Edificio's shadow cast
/// alone by the Motore, `isolata`.
///
/// The disagreement of a turn is the area where one of the two shadows lies
/// and the other does not: the Motore's cells the geometric shadow leaves
/// uncovered, and the geometric shadow outside them. The geometric shadow
/// takes, at each turn, the length that disagrees least from
/// `RAPPORTO_AMMESSO.0` to `RAPPORTO_AMMESSO.1` times `attesa_m`, the lengths
/// the length check lets pass: a Motore that shades a cell less or more
/// along the whole shadow moves the length, not the turn. The search tries
/// every [`PASSO_DEL_GIRO_GRADI`] up to [`RICERCA_GRADI`] either way, and on
/// equal disagreement keeps the smaller turn; 180 when the best turn covers no
/// cell of the Motore.
///
/// `None` with no shadow from the Motore, which [`lunghezza_dell_ombra`]
/// already measures as 0; when the expected length in cells is NaN or, times
/// the lower bound of [`RAPPORTO_AMMESSO`], exceeds the window's rows and
/// columns together, a pair [`lunghezza_dell_ombra`] already measures out of
/// range; or when the direction cannot be told
/// ([`insensibile`]): the geometric shadow, in the cells it covers for half or
/// more, gains under [`CELLE_PER_IL_VERSO`] cells of disagreement with itself
/// turned by [`GIRO_PER_IL_VERSO_GRADI`] one way or the other.
///
/// The sun position comes from `crate::sole` less the rotation of the Griglia,
/// and the Motore receives the same angles: this verifies that the Motore's
/// shadow falls where the geometry puts it, which is the direction of the rows
/// and the azimuth convention, and not whether the sun itself or the rotation is
/// right.
fn scarto_dalla_geometria(
    impronta: &[(Range<usize>, Range<usize>)],
    isolata: &OmbraIsolata,
    ny: usize,
    attesa_m: f64,
    passo_m: f64,
    sole: PosizioneSolare,
) -> Option<f64> {
    if isolata.celle.is_empty() {
        return None;
    }
    let (righe, colonne) = &isolata.finestra;
    let forma = (righe.len(), colonne.len());
    let lunghezza = attesa_m / passo_m;
    // A Motore shadow in the window is shorter than its rows and columns
    // together: past that the length check already flags the pair.
    if lunghezza.is_nan() || RAPPORTO_AMMESSO.0 * lunghezza > (forma.0 + forma.1) as f64 {
        return None;
    }
    let nella_finestra = |punto| {
        let (riga, colonna) = cella_del_punto(punto, ny)?;
        (righe.contains(&riga) && colonne.contains(&colonna))
            .then(|| (riga - righe.start, colonna - colonne.start))
    };
    // The disagreement with `celle` at the turn `delta_gradi` and the best
    // length, and the area of `celle` the shadow covers at that length. The
    // lengths run a point's step apart, and a point counts from the first
    // length that reaches it. What the shortest length lays outside `celle`
    // every length does, so a turn is given up once that alone reaches
    // `da_battere`: it could still win only by the error of the points' areas.
    // In the worst cases looked for on purpose, 1.5 cells and the next step of
    // the search.
    let (corta, passo) = (RAPPORTO_AMMESSO.0 * lunghezza, 1.0 / PUNTI_PER_CELLA);
    let lunghezze =
        ((RAPPORTO_AMMESSO.1 - RAPPORTO_AMMESSO.0) * lunghezza / passo).ceil() as usize + 1;
    let disaccordo = |celle: &ndarray::Array2<bool>, delta_gradi: f64, da_battere: f64| {
        let (mut ombra, mut sopra) = (vec![0.0; lunghezze], vec![0.0; lunghezze]);
        let mut fuori = 0.0;
        percorri_l_ombra(
            impronta,
            ny,
            RAPPORTO_AMMESSO.1 * lunghezza,
            sole.azimut_gradi + delta_gradi,
            |punto, area, oltre| {
                let k = (((oltre - corta) / passo).ceil().max(0.0) as usize).min(lunghezze - 1);
                ombra[k] += area;
                if nella_finestra(punto).is_some_and(|cella| celle[cella]) {
                    sopra[k] += area;
                } else if k == 0 {
                    fuori += area;
                    if fuori >= da_battere {
                        return ControlFlow::Break(());
                    }
                }
                ControlFlow::Continue(())
            },
        );
        if fuori >= da_battere {
            return (f64::INFINITY, 0.0);
        }
        let quante = celle.iter().filter(|&&c| c).count() as f64;
        let (mut area, mut coperta) = (0.0, 0.0);
        ombra
            .iter()
            .zip(&sopra)
            .map(|(o, s)| {
                area += o;
                coperta += s;
                (quante + area - 2.0 * coperta, coperta)
            })
            .fold((f64::INFINITY, 0.0), |migliore, d| {
                if d.0 < migliore.0 {
                    d
                } else {
                    migliore
                }
            })
    };

    let mut coperta = ndarray::Array2::<f64>::zeros(forma);
    percorri_l_ombra(
        impronta,
        ny,
        lunghezza,
        sole.azimut_gradi,
        |punto, area, _| {
            if let Some(cella) = nella_finestra(punto) {
                coperta[cella] += area;
            }
            ControlFlow::Continue(())
        },
    );
    let geometrica = coperta.mapv(|a| a >= 0.5);
    let (dritta, _) = disaccordo(&geometrica, 0.0, f64::INFINITY);
    let aggiunte = [-1.0, 1.0]
        .map(|verso| {
            disaccordo(&geometrica, verso * GIRO_PER_IL_VERSO_GRADI, f64::INFINITY).0 - dritta
        })
        .into_iter()
        .fold(f64::INFINITY, f64::min);
    if insensibile(aggiunte) {
        return None;
    }

    let mut motore = ndarray::Array2::from_elem(forma, false);
    for &(riga, colonna) in &isolata.celle {
        motore[[riga - righe.start, colonna - colonne.start]] = true;
    }
    // From zero outwards, a step each way at a time: of equal disagreements the
    // first, the smaller turn, stays.
    let passi = (RICERCA_GRADI / PASSO_DEL_GIRO_GRADI) as i32;
    let (delta, (_, coperta)) = (0..=2 * passi)
        .map(|k| PASSO_DEL_GIRO_GRADI * f64::from(if k % 2 == 1 { -(k + 1) / 2 } else { k / 2 }))
        .fold((0.0, (f64::INFINITY, 0.0)), |migliore, delta| {
            let prova = disaccordo(&motore, delta, migliore.1 .0);
            if prova.0 < migliore.1 .0 {
                (delta, prova)
            } else {
                migliore
            }
        });
    Some(if coperta > 0.0 { delta } else { 180.0 })
}

/// What the direction check finds for one Edificio in one Ora.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Verso {
    /// The object covers no cell of the Griglia.
    SenzaImpronta,
    /// The footprint shares a cell with another Edificio's.
    Sovrapposto,
    /// The expected shadow is under [`CELLE_MINIME_DELL_OMBRA`] cells.
    Corto,
    /// The expected shadow reaches the edge of the Griglia, by the length
    /// check's own rule ([`Lunghezza::AlBordo`]).
    AlBordo,
    /// The expected shadow has a cell the terrain alone shades.
    NelRilievo,
    /// Under [`CELLE_MINIME_DELL_OMBRA`] cells of the expected shadow are left
    /// in the mask of [`verso_dell_edificio`], or their centre is the
    /// footprint's: the rest is someone else's too, or on a roof the shadow
    /// does not reach ([`arriva_sul_tetto`]).
    Coperto,
    /// Degrees off the direction of the expected shadow.
    Scarto(f64),
}

/// Who among the Edifici expects its shadow on a cell.
#[derive(Clone, Copy, PartialEq)]
enum Attesa {
    Nessuno,
    Edificio(usize),
    Piu,
}

impl Attesa {
    /// Whether someone other than `edificio` expects its shadow here.
    fn altrui(self, edificio: usize) -> bool {
        self != Attesa::Nessuno && self != Attesa::Edificio(edificio)
    }
}

/// The cells each Edificio, cast alone, expects its shadow on.
fn ombre_attese(isolate: &[OmbraIsolata], forma: (usize, usize)) -> ndarray::Array2<Attesa> {
    let mut di_chi = ndarray::Array2::from_elem(forma, Attesa::Nessuno);
    for (edificio, isolata) in isolate.iter().enumerate() {
        for &cella in &isolata.celle {
            di_chi[cella] = match di_chi[cella] {
                Attesa::Nessuno => Attesa::Edificio(edificio),
                Attesa::Edificio(_) | Attesa::Piu => Attesa::Piu,
            };
        }
    }
    di_chi
}

/// The highest cell of `modello_di_superficie` over `impronta`, where
/// [`arriva_sul_tetto`] stops its ray.
fn tetto(modello_di_superficie: &Raster, impronta: &[(Range<usize>, Range<usize>)]) -> f32 {
    celle_dell_impronta(impronta)
        .map(|cella| modello_di_superficie[cella])
        .fold(f32::NEG_INFINITY, f32::max)
}

/// Whether the shadow of an Edificio over `impronta`, whose highest roof cell
/// is at `tetto`, falls on the roof at `cella`: some ray of the Motore that
/// leaves a footprint cell passes above the height of `cella`. The ray is the
/// march of the Motore (`calculate_shadows_rust` in
/// `vendor/solweig/src/shadowing.rs`), with its steps, its rounding, its `f32`
/// and its strict comparison, so a roof counted here is a roof the Motore
/// shades from this Edificio.
fn arriva_sul_tetto(
    modello_di_superficie: &Raster,
    impronta: &[(Range<usize>, Range<usize>)],
    tetto: f32,
    (riga, colonna): (usize, usize),
    passo_m: f64,
    sole: PosizioneSolare,
) -> bool {
    use std::f32::consts::FRAC_PI_4;
    let (ny, nx) = modello_di_superficie.dim();
    let quota = modello_di_superficie[[riga, colonna]];
    let azimut = (sole.azimut_gradi as f32).to_radians();
    // Without it a NaN keeps every step on `cella` and the march never ends.
    if !azimut.is_finite() {
        return false;
    }
    let tan_altezza_per_passo = (sole.altezza_gradi as f32).to_radians().tan() * passo_m as f32;
    let (seno, coseno, tangente) = (azimut.sin(), azimut.cos(), azimut.tan());
    let lungo_le_colonne = (FRAC_PI_4..3.0 * FRAC_PI_4).contains(&azimut)
        || (5.0 * FRAC_PI_4..7.0 * FRAC_PI_4).contains(&azimut);
    let mut indice: f32 = 1.0;
    loop {
        let (di, dj, ds) = if lungo_le_colonne {
            (
                -coseno.signum() * (indice / tangente).round().abs(),
                seno.signum() * indice,
                (1.0 / seno).abs(),
            )
        } else {
            (
                -coseno.signum() * indice,
                seno.signum() * (indice * tangente).round().abs(),
                (1.0 / coseno).abs(),
            )
        };
        let dz = (ds * indice) * tan_altezza_per_passo;
        // Under `cella` from the highest roof: no later step can rise again.
        if tetto - dz < quota {
            return false;
        }
        let (Some(r), Some(c)) = (
            riga.checked_add_signed(di as isize),
            colonna.checked_add_signed(dj as isize),
        ) else {
            return false;
        };
        if r >= ny || c >= nx {
            return false;
        }
        if nell_impronta(impronta, (r, c)) && modello_di_superficie[[r, c]] - dz > quota {
            return true;
        }
        indice += 1.0;
    }
}

/// The scarti of a check, over its pairs.
#[derive(Default)]
struct Scarti {
    coppie: usize,
    somma: f64,
    massimo: f64,
}

impl Scarti {
    fn aggiungi(&mut self, scarto: f64) {
        self.coppie += 1;
        self.somma += scarto;
        if scarto.is_nan() || scarto > self.massimo {
            self.massimo = scarto;
        }
    }

    fn medio(&self) -> f64 {
        if self.coppie == 0 {
            0.0
        } else {
            arrotonda(self.somma / self.coppie as f64)
        }
    }
}

/// The direction check over the Ore of a Corsa.
#[derive(Default)]
struct VersiDelleOmbre {
    corte: usize,
    al_bordo: usize,
    senza_impronta: usize,
    sovrapposte: usize,
    nel_rilievo: usize,
    coperte: usize,
    /// The Corsa's shadow against the expected one, [`verso_dell_edificio`].
    dall_attesa: Scarti,
    /// (Edificio, Ora) of the first pair over [`SCARTO_AMMESSO_GRADI`].
    prima_fuori: Option<(usize, usize)>,
}

impl VersiDelleOmbre {
    fn osserva(&mut self, ora: usize, edificio: usize, verso: Verso) {
        match verso {
            Verso::SenzaImpronta => self.senza_impronta += 1,
            Verso::Sovrapposto => self.sovrapposte += 1,
            Verso::Corto => self.corte += 1,
            Verso::AlBordo => self.al_bordo += 1,
            Verso::NelRilievo => self.nel_rilievo += 1,
            Verso::Coperto => self.coperte += 1,
            Verso::Scarto(scarto) => {
                self.dall_attesa.aggiungi(scarto);
                // A NaN is not under the threshold, so it is over.
                if scarto.is_nan() || scarto > SCARTO_AMMESSO_GRADI {
                    self.prima_fuori.get_or_insert((edificio, ora));
                }
            }
        }
    }

    fn verifica(
        self,
        intervalli: &[String],
        ore_notturne: usize,
        notte_tutta_in_ombra: bool,
    ) -> VerificaOmbra {
        VerificaOmbra {
            coppie_verificate: self.dall_attesa.coppie,
            coppie_corte: self.corte,
            coppie_al_bordo: self.al_bordo,
            coppie_senza_impronta: self.senza_impronta,
            coppie_sovrapposte: self.sovrapposte,
            coppie_nel_rilievo: self.nel_rilievo,
            coppie_coperte: self.coperte,
            ore_notturne,
            notte_tutta_in_ombra,
            scarto_massimo_gradi: arrotonda(self.dall_attesa.massimo),
            scarto_medio_gradi: self.dall_attesa.medio(),
            altezza_minima_gradi: ALTEZZA_MINIMA_PER_LA_VERIFICA_GRADI,
            scarto_ammesso_gradi: SCARTO_AMMESSO_GRADI,
            edificio: self.prima_fuori.map(|(edificio, _)| edificio),
            ora: self
                .prima_fuori
                .and_then(|(_, ora)| intervalli.get(ora).cloned()),
            // A check that never ran must not look like a check that passed,
            // and a Motore lighting any cell of the Griglia at night raises it
            // too.
            bandiera: self.prima_fuori.is_some()
                || self.dall_attesa.coppie == 0
                || !notte_tutta_in_ombra,
            nota: NOTA_DEL_VERSO,
        }
    }
}

/// The Verifica del Motore over the Ore of a Corsa.
struct ScartiDelMotore {
    scarti: Scarti,
    soglia_gradi: f64,
    /// (Edificio, Ora) of the first pair over the threshold.
    prima_fuori: Option<(usize, usize)>,
}

impl ScartiDelMotore {
    fn con_la_soglia(soglia_gradi: f64) -> Self {
        Self {
            scarti: Scarti::default(),
            soglia_gradi,
            prima_fuori: None,
        }
    }

    /// `giro_gradi` is the turn [`scarto_dalla_geometria`] finds, either way.
    fn osserva(&mut self, ora: usize, edificio: usize, giro_gradi: f64) {
        let scarto = giro_gradi.abs();
        self.scarti.aggiungi(scarto);
        // Asked this way round, a NaN on either side is not within.
        let entro = scarto <= self.soglia_gradi;
        if !entro {
            self.prima_fuori.get_or_insert((edificio, ora));
        }
    }

    fn verifica(self, intervalli: &[String]) -> VerificaMotore {
        let eseguita = self.scarti.coppie > 0;
        VerificaMotore {
            eseguita,
            coppie_verificate: self.scarti.coppie,
            scarto_massimo_gradi: eseguita.then(|| arrotonda(self.scarti.massimo)),
            scarto_medio_gradi: eseguita.then(|| self.scarti.medio()),
            soglia_gradi: self.soglia_gradi,
            edificio: self.prima_fuori.map(|(edificio, _)| edificio),
            ora: self
                .prima_fuori
                .and_then(|(_, ora)| intervalli.get(ora).cloned()),
            // Unlike the other checks, down when it never ran: with the sun at
            // 10° or more Edifici of 3 m on cells of 2 m never cast 12 cells, and
            // a flag up on every sound Progetto of theirs would say nothing.
            bandiera: self.prima_fuori.is_some(),
            nota: nota_del_motore(self.soglia_gradi),
        }
    }
}

/// What the length check finds for one Edificio in one Ora.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Lunghezza {
    /// The object covers no cell of the Griglia.
    SenzaImpronta,
    /// The expected shadow is under [`CELLE_MINIME_DELL_OMBRA`] cells.
    Corta,
    /// The shadow reaches the edge of the Griglia, so its length is cut.
    AlBordo,
    /// The footprint shares a cell with another Edificio's, whose height the
    /// Derivazione may have taken.
    Sovrapposta,
    /// Measured over expected length; 0 for an Edificio that casts no shadow.
    Rapporto(f64),
}

/// The shadow an object `altezza_m` high casts on flat ground, in metres.
fn ombra_attesa_m(altezza_m: f64, sole: PosizioneSolare) -> f64 {
    altezza_m / sole.altezza_gradi.to_radians().tan()
}

/// One Edificio cast alone in one Ora, in the rows and columns of the Griglia.
struct OmbraIsolata {
    /// The window it is cast in; empty for an empty footprint.
    finestra: (Range<usize>, Range<usize>),
    /// Its shadow cells outside the footprint.
    celle: Vec<(usize, usize)>,
}

/// One Edificio's shadow cast alone, in a window around its footprint.
///
/// `impronta` is the cells the object covers, as the Derivazione reads them
/// (`derivazione::celle_coperte`); the heights it is cast with are those of
/// `costruite`, the Derivazione's, so a Derivazione that gets them wrong shows.
/// No canopy and no other Edificio take part, and the ground is ideal and
/// flat: the check verifies the chain from sun to shadow and the derived
/// heights, not the shadow the terrain really receives, so the expected length
/// holds where the terrain is not flat too.
fn ombra_isolata(
    costruite: &Raster,
    impronta: &[(Range<usize>, Range<usize>)],
    passo_m: f64,
    attesa_m: f64,
    sole: PosizioneSolare,
) -> OmbraIsolata {
    let Some((righe, colonne)) = impronta.iter().cloned().reduce(|a, b| {
        (
            a.0.start.min(b.0.start)..a.0.end.max(b.0.end),
            a.1.start.min(b.1.start)..a.1.end.max(b.1.end),
        )
    }) else {
        return OmbraIsolata {
            finestra: (0..0, 0..0),
            celle: Vec::new(),
        };
    };

    // The window reaches past the footprint by the upper bound of
    // `RAPPORTO_AMMESSO` times the expected length, plus a cell, capped at
    // the Griglia. A ray leaving the footprint's furthest cell meets the
    // window's edge no nearer than that, in any direction: the window cuts
    // only shadows already out of range, and what is left of them still
    // measures out of range.
    let (ny, nx) = costruite.dim();
    let margine = (RAPPORTO_AMMESSO.1 * attesa_m / passo_m)
        .ceil()
        .min(ny.max(nx) as f64) as usize
        + 1;
    let righe = righe.start.saturating_sub(margine)..(righe.end + margine).min(ny);
    let colonne = colonne.start.saturating_sub(margine)..(colonne.end + margine).min(nx);

    let mut modello = Raster::zeros((righe.len(), colonne.len()));
    for ((riga, colonna), cella) in modello.indexed_iter_mut() {
        if nell_impronta(impronta, (riga + righe.start, colonna + colonne.start)) {
            *cella = costruite[[riga + righe.start, colonna + colonne.start]];
        }
    }
    let celle = motore::ombre(&modello, passo_m, sole, &[])
        .indexed_iter()
        .filter(|&(_, &v)| v < 0.5)
        .map(|((riga, colonna), _)| (riga + righe.start, colonna + colonne.start))
        .filter(|&cella| !nell_impronta(impronta, cella))
        .collect();
    OmbraIsolata {
        finestra: (righe, colonne),
        celle,
    }
}

/// The shadow of one Edificio alone, `ombra` from [`ombra_isolata`], against
/// the height of its object.
///
/// The length is the furthest shadow cell minus the furthest footprint cell
/// along the direction opposite the sun, on the axes of the Griglia with row 0
/// the northernmost, times `passo_m`; the expected one is `attesa_m`, from
/// [`ombra_attesa_m`].
fn lunghezza_dell_ombra(
    impronta: &[(Range<usize>, Range<usize>)],
    ombra: &[(usize, usize)],
    (ny, nx): (usize, usize),
    passo_m: f64,
    attesa_m: f64,
    sole: PosizioneSolare,
) -> Lunghezza {
    /// The furthest of `celle` along `verso`, in cells.
    fn sporgenza(celle: impl Iterator<Item = (usize, usize)>, ny: usize, verso: f64) -> f64 {
        celle
            .map(|(riga, colonna)| {
                colonna as f64 * verso.sin() + (ny - 1 - riga) as f64 * verso.cos()
            })
            .fold(f64::NEG_INFINITY, f64::max)
    }

    if impronta.is_empty() {
        return Lunghezza::SenzaImpronta;
    }
    if attesa_m < CELLE_MINIME_DELL_OMBRA * passo_m {
        return Lunghezza::Corta;
    }
    let verso = (sole.azimut_gradi + 180.0).to_radians();
    if ombra.is_empty() {
        // No shadow because the first cell past the footprint, opposite the
        // sun, is already outside the Griglia, not because of the Derivazione.
        let (passo_x, passo_y) = (verso.sin().round() as isize, verso.cos().round() as isize);
        let esce = celle_dell_impronta(impronta).any(|(riga, colonna)| {
            riga.checked_add_signed(-passo_y)
                .is_none_or(|riga| riga >= ny)
                || colonna
                    .checked_add_signed(passo_x)
                    .is_none_or(|colonna| colonna >= nx)
        });
        return if esce {
            Lunghezza::AlBordo
        } else {
            Lunghezza::Rapporto(0.0)
        };
    }
    if ombra
        .iter()
        .any(|&(riga, colonna)| riga == 0 || colonna == 0 || riga == ny - 1 || colonna == nx - 1)
    {
        return Lunghezza::AlBordo;
    }
    let fine_dell_ombra = sporgenza(ombra.iter().copied(), ny, verso);
    let fine_dell_impronta = sporgenza(celle_dell_impronta(impronta), ny, verso);
    Lunghezza::Rapporto((fine_dell_ombra - fine_dell_impronta) * passo_m / attesa_m)
}

/// For each Edificio, whether its footprint shares a cell with another's.
fn sovrapposti(
    impronte: &[Vec<(Range<usize>, Range<usize>)>],
    (ny, nx): (usize, usize),
) -> Vec<bool> {
    let mut di_chi: Vec<Option<usize>> = vec![None; ny * nx];
    let mut sovrapposto = vec![false; impronte.len()];
    for (edificio, impronta) in impronte.iter().enumerate() {
        for (righe, colonne) in impronta {
            for riga in righe.clone() {
                for colonna in colonne.clone() {
                    match di_chi[riga * nx + colonna] {
                        Some(altro) if altro != edificio => {
                            sovrapposto[altro] = true;
                            sovrapposto[edificio] = true;
                        }
                        _ => di_chi[riga * nx + colonna] = Some(edificio),
                    }
                }
            }
        }
    }
    sovrapposto
}

/// The length check over the Ore of a Corsa.
#[derive(Default)]
struct LunghezzeDelleOmbre {
    verificate: usize,
    corte: usize,
    al_bordo: usize,
    senza_impronta: usize,
    sovrapposte: usize,
    estremi: Option<(f64, f64)>,
    /// (Edificio, Ora) of the first pair out of range.
    prima_fuori: Option<(usize, usize)>,
}

impl LunghezzeDelleOmbre {
    fn osserva(&mut self, ora: usize, edificio: usize, lunghezza: Lunghezza) {
        match lunghezza {
            Lunghezza::Corta => self.corte += 1,
            Lunghezza::SenzaImpronta => self.senza_impronta += 1,
            Lunghezza::AlBordo => self.al_bordo += 1,
            Lunghezza::Sovrapposta => self.sovrapposte += 1,
            Lunghezza::Rapporto(r) => {
                self.verificate += 1;
                self.estremi = Some(self.estremi.map_or((r, r), |(a, b)| (a.min(r), b.max(r))));
                // A NaN is not in the range, so it is out.
                if self.prima_fuori.is_none()
                    && !(RAPPORTO_AMMESSO.0..=RAPPORTO_AMMESSO.1).contains(&r)
                {
                    self.prima_fuori = Some((edificio, ora));
                }
            }
        }
    }

    fn verifica(self, intervalli: &[String]) -> VerificaLunghezzaOmbra {
        VerificaLunghezzaOmbra {
            coppie_verificate: self.verificate,
            coppie_corte: self.corte,
            coppie_al_bordo: self.al_bordo,
            coppie_senza_impronta: self.senza_impronta,
            coppie_sovrapposte: self.sovrapposte,
            rapporto_minimo: self.estremi.map(|(a, _)| arrotonda(a)),
            rapporto_massimo: self.estremi.map(|(_, b)| arrotonda(b)),
            rapporto_ammesso: RAPPORTO_AMMESSO,
            edificio: self.prima_fuori.map(|(edificio, _)| edificio),
            ora: self
                .prima_fuori
                .and_then(|(_, ora)| intervalli.get(ora).cloned()),
            bandiera: self.prima_fuori.is_some() || self.verificate == 0,
            nota: "Per ogni Edificio e ogni Ora con il sole al centro dell'Ora a 10° o \
                   più si proietta l'ombra dell'Edificio da solo, senza chiome e senza \
                   gli altri Edifici: le celle che il suo oggetto copre, con le altezze \
                   sopra il terreno, il modello di superficie meno quello di terreno. La \
                   lunghezza misurata è la sporgenza della cella d'ombra più lontana meno \
                   quella dell'impronta, lungo la direzione opposta al sole, per il passo \
                   della Griglia. L'attesa è l'altezza dell'oggetto Edificio divisa per la \
                   tangente dell'altezza del sole. La verifica confronta un raster con gli \
                   oggetti, che sono la verità (ADR 0001): coglie una Derivazione che \
                   sbaglia le altezze. L'Edificio si proietta su un suolo piatto ideale: \
                   la verifica controlla la catena dal sole all'ombra e le altezze della \
                   Derivazione, non l'ombra che cade davvero sul terreno, e per questo \
                   l'attesa vale anche dove il terreno non è piano. L'ombra si proietta \
                   in una finestra attorno all'Edificio che contiene 1,15 volte l'ombra \
                   attesa: un'ombra più lunga, se la finestra la taglia prima del bordo \
                   della Griglia, si misura lo stesso e risulta fuori intervallo. Si misurano solo le coppie Edificio-Ora con \
                   l'ombra attesa lunga almeno 4 celle e con l'impronta che non ha celle \
                   in comune con quella di un altro Edificio. Le altre non si misurano, e \
                   si contano a parte: in `coppie_corte` quelle con l'ombra attesa più \
                   corta, in `coppie_al_bordo` quelle con l'ombra che tocca il bordo della \
                   Griglia o che ne esce del tutto, in `coppie_senza_impronta` quelle di un Edificio che non copre \
                   nessuna cella della Griglia, in `coppie_sovrapposte` quelle di un \
                   Edificio che ha una cella in comune con un altro: lì la Derivazione \
                   tiene l'altezza più alta, e l'Edificio misurato da solo può portare \
                   anche quella dell'altro. Un Edificio con l'impronta e senza ombra, \
                   quando l'ombra non avrebbe dove uscire dalla Griglia, ha rapporto 0. La bandiera si alza alla prima coppia con il rapporto fra \
                   lunghezza misurata e attesa fuori da `rapporto_ammesso`, e `edificio` \
                   e `ora` dicono quale: `edificio` è la posizione nell'elenco degli \
                   Edifici dello Scenario, contata da zero. Si alza anche quando nessuna \
                   coppia è misurata, perché una verifica non eseguita non è una verifica \
                   passata: succede senza Edifici nello Scenario o senza Ore con il sole a \
                   10° o più, e la causa sta scritta nel Progetto stesso; con tutte le \
                   coppie escluse la dicono i quattro contatori. L'intervallo viene da un Progetto solo, Bastia, con 3 \
                   Edifici, passo di 1 m e la rotazione della Griglia a zero. Senza \
                   errori introdotti il rapporto va da 0,796 a 1,004, su 36 coppie \
                   d'estate e 34 d'inverno. Col passo della Griglia raddoppiato nel solo \
                   Motore arriva al massimo a 0,491; con le altezze del modello di \
                   superficie raddoppiate parte da 1,818, e con 3 m in più su ogni \
                   Edificio da 1,342. Con la rotazione di Bastia applicata, 21°, e senza \
                   errori introdotti il rapporto va da 0,941 a 1,022 su 34 coppie \
                   d'estate e da 0,826 a 0,972 su 34 d'inverno. Su un altro Progetto \
                   l'intervallo senza errori introdotti può allargarsi",
        }
    }
}

/// Cells where the step's lit fraction and OMBRA's disagree.
fn celle_con_ombra_diversa(passo: &Raster, nostra: &Raster) -> usize {
    passo
        .iter()
        .zip(nostra.iter())
        .filter(|(passo, nostra)| (**passo - **nostra).abs() > 0.5)
        .count()
}

/// `celle` is the cells of the Griglia; the share is over cell-Ore.
fn verifica_due_ombre(
    ore_verificate: usize,
    ore_sole_basso: usize,
    celle_ore_diverse: usize,
    celle: usize,
) -> VerificaDueOmbre {
    let frazione = if ore_verificate == 0 {
        f64::NAN
    } else {
        celle_ore_diverse as f64 / (celle * ore_verificate) as f64
    };
    VerificaDueOmbre {
        ore_verificate,
        ore_sole_basso,
        celle_ore_diverse,
        frazione: arrotonda(frazione),
        soglia: SOGLIA_DUE_OMBRE,
        // A check that never ran has a NaN share and must raise.
        bandiera: frazione.is_nan() || frazione > SOGLIA_DUE_OMBRE,
        nota: "l'ombra del passo confrontata con quella di OMBRA, cella per cella, \
               nelle Ore con il sole al centro sopra 3°. Il passo limita la portata \
               dell'ombra a quella di un sole a 3° (vendor/solweig/src/pipeline.rs:324, \
               vendor/solweig/src/shadowing.rs:316-317); `ombre` mette tutto in ombra \
               sotto 2° (src/motore.rs:173) e non limita nulla. Fra 0° e 3° le due ombre \
               differiscono per costruzione, quindi quelle Ore si contano a parte in \
               `ore_sole_basso`. La bandiera si alza se la \
               frazione di celle-Ora diverse supera la soglia, e anche quando nessuna \
               Ora ha potuto essere verificata: una verifica non eseguita non è una \
               verifica passata. Misura: 0 celle-Ora diverse in 28 Ore verificate \
               d'estate e 18 d'inverno, sul meteo sintetico di Bastia e sul file \
               ITA_Perugia.161810_IGDG.epw; 0,01 è un margine scelto, non derivato \
               dalla misura",
    }
}

/// The two limits of K↓ in a cell in the sun, W/m² (maeurong/OMBRA#81).
/// `diretta` is `DNI · sin h`, `diffusa` and `globale` are `DHI` and `GHI` of the
/// record, `svf` is the sky view factor with the canopies.
///
/// The maximum adds up all that can arrive: the direct, the whole diffuse and
/// what the Muri reflect. The minimum wants the whole direct, and the diffuse
/// less the covered share of the sky and [`QUOTA_DI_DIFFUSA_CEDUTA`].
fn limiti_al_sole(diretta: f64, diffusa: f64, globale: f64, svf: f64) -> (f64, f64) {
    let diffusa_minima = ((svf - QUOTA_DI_DIFFUSA_CEDUTA) * diffusa - DIFFUSA_CEDUTA_WM2).max(0.0);
    let riflessa = f64::from(motore::ALBEDO_DEI_MURI) * (1.0 - svf) * globale.max(diffusa);
    (diretta + diffusa_minima, diretta + diffusa + riflessa)
}

/// Whether the K↓ of a cell stands out of its limits, `None` when the cell is
/// not in the sun. In the sun the step leaves it more than half of the direct,
/// `luce`: half, exactly, is what a bare canopy lets through.
fn fuori_dai_limiti(luce: f32, k_giu: f64, (minimo, massimo): (f64, f64)) -> Option<bool> {
    let ammessi = minimo - TOLLERANZA_DEI_LIMITI_WM2..=massimo + TOLLERANZA_DEI_LIMITI_WM2;
    // A NaN is not between the limits, so it is out.
    (luce > 0.5).then_some(!ammessi.contains(&k_giu))
}

/// A cell in the sun out of its limits.
#[derive(Clone, Copy)]
struct CellaFuori {
    ora: usize,
    cella: (usize, usize),
    k_giu: f64,
    limiti: (f64, f64),
}

/// The cells in the sun of a Corsa against their limits.
#[derive(Default)]
struct CelleAlSole {
    ore: usize,
    celle_ore: usize,
    fuori: usize,
    prima_fuori: Option<CellaFuori>,
}

impl CelleAlSole {
    /// One Ora: `illuminata` and `k_giu` are the step's, `limiti` gives the two
    /// of a cell.
    fn osserva(
        &mut self,
        ora: usize,
        illuminata: &Raster,
        k_giu: &Raster,
        limiti: impl Fn((usize, usize)) -> (f64, f64),
    ) {
        let prima = self.celle_ore;
        for (cella, &luce) in illuminata.indexed_iter() {
            let (k_giu, limiti) = (f64::from(k_giu[cella]), limiti(cella));
            if let Some(fuori) = fuori_dai_limiti(luce, k_giu, limiti) {
                self.celle_ore += 1;
                if fuori {
                    self.fuori += 1;
                    self.prima_fuori.get_or_insert(CellaFuori {
                        ora,
                        cella,
                        k_giu,
                        limiti,
                    });
                }
            }
        }
        self.ore += usize::from(self.celle_ore > prima);
    }

    fn verifica(self, intervalli: &[String]) -> VerificaCieloAperto {
        VerificaCieloAperto {
            ore_verificate: self.ore,
            celle_ore_verificate: self.celle_ore,
            celle_ore_fuori: self.fuori,
            ora: self.prima_fuori.map(|c| intervalli[c.ora].clone()),
            cella: self.prima_fuori.map(|c| c.cella),
            k_giu_wm2: self.prima_fuori.map(|c| arrotonda(c.k_giu)),
            limiti_wm2: self
                .prima_fuori
                .map(|c| (arrotonda(c.limiti.0), arrotonda(c.limiti.1))),
            tolleranza_wm2: TOLLERANZA_DEI_LIMITI_WM2,
            bandiera: self.fuori > 0 || self.celle_ore == 0,
            nota: "K↓ del passo in ogni cella al sole, a ogni Ora con il sole al centro \
                   sopra l'orizzonte, contro due limiti, con la tolleranza numerica \
                   scritta in `tolleranza_wm2`. Una cella è al sole quando il passo le \
                   lascia più di metà della diretta. Il minimo è DNI · sin h + max(0, \
                   (svf − 0,3) · DHI − 30), il massimo è DNI · sin h + DHI + 0,2 · \
                   (1 − svf) · max(GHI, DHI). DNI, DHI e GHI sono la diretta normale, la \
                   diffusa e la globale del record, h è l'altezza del sole al centro \
                   dell'Ora, svf lo Sky view factor con le chiome, 0,2 l'albedo dei Muri. \
                   Il massimo somma tutto ciò che può arrivare: la diretta, la diffusa \
                   intera e la riflessione dei Muri. Il minimo vuole la diretta intera, e \
                   dalla diffusa toglie la parte di cielo nascosta, un altro 30% di DHI e \
                   30 W/m², perché la parte nascosta può essere la più luminosa. Il 30% e \
                   i 30 W/m² non dipendono dalla geometria, e sono misurati sul cielo \
                   anisotropo di oggi: se monte lo cambia, si rimisurano. Vengono dal \
                   caso peggiore, quello in cui sono nascoste proprio le patch più \
                   luminose: oltre la parte nascosta e il 30% di DHI si perdono al più \
                   25,0 W/m² in un anno del file di Perugia, e 29,4 in dieci anni di cieli \
                   casuali fra l'equatore e i 60° di latitudine. La bandiera si alza alla \
                   prima cella fuori dai limiti, e `ora`, `cella`, `k_giu_wm2` e \
                   `limiti_wm2` dicono quale. `cella` è (riga, colonna), contate da zero, \
                   con la riga 0 a nord nel disegno. La bandiera si alza anche quando \
                   nessuna cella è stata controllata: una verifica non eseguita non è una \
                   verifica passata. Un cielo luminoso dalla parte opposta al sole può \
                   restare fra i due limiti, e la verifica non lo vede. Decisione su \
                   maeurong/OMBRA#81",
        }
    }
}

struct Marcia {
    campi: Campi,
    verifica: VerificaOmbra,
    lunghezza_ombra: VerificaLunghezzaOmbra,
    motore: VerificaMotore,
    due_ombre: VerificaDueOmbre,
    notte_buia: VerificaNotteBuia,
    cielo_aperto: VerificaCieloAperto,
    diretta_sotto_l_orizzonte: DirettaSottoLOrizzonte,
    /// The step's K↓ and K↑ per Ora, for the envelope of the field only: they
    /// are not kept past the Giornale.
    k_giu: Vec<Raster>,
    k_su: Vec<Raster>,
    tempo_motore: Duration,
    /// One ISO 8601 interval per Ora.
    intervalli: Vec<String>,
    conteggio_muri: ConteggioDeiMuri,
    conteggio_suolo: ConteggioDelSuolo,
    clearness_della_prima_notte: ClearnessPortato,
    ore_dallo_stato_iniziale: u32,
    celle_ora_estrapolate: CelleEstrapolate,
    /// The air temperature of each Ora's record, °C.
    temperatura_dell_aria: Vec<f64>,
    /// Whether each Ora's record has the wind.
    con_vento: Vec<bool>,
}

/// What `marcia` reads besides the Derivazione: where, when, on which weather.
struct Ingressi<'a> {
    progetto: &'a Progetto,
    scenario: &'a Scenario,
    periodo: &'a Periodo,
    luogo: &'a Luogo,
    epw: &'a Epw,
    /// One per Ora, as [`record_delle_ore`] pairs them.
    record: &'a [&'a ValoriOrari],
}

/// The hours of the Periodo, one fused step each, with the sun at the centre
/// of each: `ora + CENTRO_DELL_ORA_H`.
///
/// What does not change with the Ora is built once: the sky pass, the Muri,
/// the ground, the Trasmissività toward the sky, the person, the step of the
/// Scenario. Then every Ora, night included, runs the step and hands its
/// Stato termico to the next; the night rule is applied here, after the step
/// (`docs/ricerca/01-passo-fuso.md:186`, `docs/ricerca/04-stato-termico.md:102`).
///
/// `ora_locale_h` runs past 24 on purpose: `sole::posizione` carries the hours
/// past 24 into the calendar date, so 30:30 of the first day *is* 06:30 of the
/// second.
fn marcia(
    raster: &RasterDiScenario,
    costruite: &Raster,
    ingressi: &Ingressi<'_>,
) -> Result<Marcia, CorsaError> {
    let Ingressi {
        progetto,
        scenario,
        periodo,
        luogo,
        epw,
        record,
    } = *ingressi;
    let griglia = &progetto.griglia;
    let scelte = &progetto.scelte;
    let modello_di_superficie = &raster.modello_di_superficie;
    // One binding for the canopy layers, so the sky pass, the shadows and the
    // step cannot be handed layers of different Strati.
    let strati = raster.strati_di_chioma.as_slice();
    let forma = modello_di_superficie.dim();
    let data_impossibile = || CorsaError::DataImpossibile {
        periodo: periodo.nome.clone(),
        inizio: periodo.inizio,
    };
    // `record_delle_ore` has already refused a date that is not one and a time
    // zone an Ora cannot be written against: what is left to stop this is a year
    // an `i32` does not hold.
    let intervalli = (0..periodo.ore)
        .map(|ora| ore::intervallo_iso(periodo.inizio, ora, luogo.fuso_ore))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(data_impossibile)?;
    let mut ore_di_sole = Raster::zeros(forma);
    let mut tempo_motore = Duration::ZERO;
    // Once, before the hours: geometry does not change with the sun. Inside the
    // Motore's clock because it is the Motore doing it, and a reader comparing
    // it with the hours needs to see it counted.
    let inizio = Instant::now();
    let cielo = motore::cielo(
        modello_di_superficie,
        griglia.passo_m,
        strati,
        scelte.modello_di_cielo == ModelloDiCielo::Anisotropo,
    )
    .map_err(CorsaError::Motore)?;
    let (muri, conteggio_muri) = motore::muri(
        modello_di_superficie,
        costruite,
        griglia.passo_m,
        scelte.soglia_del_muro_m,
    )
    .map_err(CorsaError::Motore)?;
    let (suolo, conteggio_suolo) =
        suolo::proprieta_del_suolo(&raster.classi_di_superficie, costruite);
    let svfalfa = derivazione::svfalfa(&cielo);
    let verso_il_cielo = derivazione::trasmissivita_verso_il_cielo(&cielo);
    let passo = PassoDelloScenario::nuovo(IngressiDelloScenario {
        modello_di_superficie,
        passo_m: griglia.passo_m,
        strati,
        costruite,
        muri: &muri,
        cielo: &cielo,
        svfalfa: &svfalfa,
        suolo: &suolo,
        trasmissivita_verso_il_cielo: &verso_il_cielo,
        persona: motore::persona(scelte.postura),
        anisotropo: scelte.modello_di_cielo == ModelloDiCielo::Anisotropo,
    })
    .map_err(CorsaError::Motore)?;
    tempo_motore += inizio.elapsed();
    let sky_view_factor = &cielo.sky_view_factor;
    let mut portato = scalari::clearness_della_prima_notte(epw, periodo.inizio, luogo);
    let clearness_della_prima_notte = portato;
    let mut stato = stato_termico::iniziale(forma);
    let mut altezza_massima: Option<(Data, f64)> = None;

    // A Punto with no cell gets no series rather than the series of the nearest
    // cell: a number attributed to a place nobody asked about is worse than no
    // number. `progetto::valida` refuses such a Punto at both the write and the
    // read, so this should never drop one — and the Giornale reports both counts
    // precisely so that "should never" is checked rather than trusted.
    let per_ora = || Vec::with_capacity(periodo.ore as usize);
    let mut serie: Vec<SerieDiPunto> = progetto
        .punti
        .iter()
        .filter_map(|punto| {
            let (riga, colonna) = derivazione::cella_della_posizione(griglia, punto.posizione_m)?;
            Some(SerieDiPunto {
                punto: punto.id,
                etichetta: punto.etichetta.clone(),
                riga,
                colonna,
                frazione_illuminata: per_ora(),
                sky_view_factor: arrotonda(f64::from(
                    sky_view_factor.con_le_chiome[[riga, colonna]],
                )),
                temperatura_media_radiante: per_ora(),
                utci: per_ora(),
                k_giu: per_ora(),
                k_su: per_ora(),
                l_giu: per_ora(),
                l_su: per_ora(),
                utci_estrapolata: Vec::new(),
            })
        })
        .collect();
    let mut temperatura_media_radiante = Vec::with_capacity(periodo.ore as usize);
    let mut utci = Vec::with_capacity(periodo.ore as usize);
    let mut k_giu = Vec::with_capacity(periodo.ore as usize);
    let mut k_su = Vec::with_capacity(periodo.ore as usize);
    let mut ore_diretta_a_zero = 0usize;
    let mut ore_notturne = 0usize;
    let mut notte_tutta_in_ombra = true;
    let mut prima_ora_di_notte: Option<u32> = None;
    let mut celle_ora_estrapolate = CelleEstrapolate::default();
    let (mut ore_due_ombre, mut ore_sole_basso, mut celle_ore_diverse) = (0usize, 0usize, 0usize);
    let (mut ore_notte_piena, mut celle_non_buie) = (0usize, 0usize);
    let mut cielo_aperto = CelleAlSole::default();

    // The length check reads each Edificio's footprint from its object, once.
    let impronte: Vec<Vec<_>> = scenario
        .edifici
        .iter()
        .map(|edificio| {
            edificio
                .impronta
                .iter()
                .filter_map(|r| derivazione::celle_coperte(griglia, r))
                .filter(|(righe, colonne)| !righe.is_empty() && !colonne.is_empty())
                .collect()
        })
        .collect();
    let sovrapposto = sovrapposti(&impronte, forma);
    // Each Edificio's highest roof cell, where [`arriva_sul_tetto`] stops its ray.
    let tetti: Vec<f32> = impronte
        .iter()
        .map(|impronta| tetto(modello_di_superficie, impronta))
        .collect();
    // The terrain alone shades nothing on flat terrain
    // (`su_terreno_piano_il_terreno_da_solo_non_fa_ombra`), and without a
    // footprint on the Griglia the direction check has nothing to measure:
    // the pass on the terrain runs only when both are not so.
    let terreno = &raster.modello_di_terreno;
    let con_il_rilievo = impronte.iter().any(|impronta| !impronta.is_empty())
        && terreno
            .first()
            .is_some_and(|&primo| terreno.iter().any(|&z| z != primo));
    let mut lunghezze = LunghezzeDelleOmbre::default();
    let mut versi = VersiDelleOmbre::default();
    let mut scarti_del_motore =
        ScartiDelMotore::con_la_soglia(progetto.verifiche.soglia_del_motore_gradi);

    debug_assert_eq!(record.len(), periodo.ore as usize, "one record per Ora");
    for (ora, &valori) in (0u32..periodo.ore).zip(record) {
        let sole = sole::posizione(
            periodo.inizio,
            f64::from(ora) + CENTRO_DELL_ORA_H,
            luogo.fuso_ore,
            luogo.latitudine,
            luogo.longitudine,
            luogo.quota_m,
        )
        .ok_or_else(data_impossibile)?;
        // From true north to the `y` axis of the Griglia, here and nowhere else:
        // the scalars, the shadows, the step and the checks all read this one
        // (ADR 0007). The whole turns go first: in a rotation of many of them the
        // azimuth would be lost to rounding.
        let sole = PosizioneSolare {
            azimut_gradi: (sole.azimut_gradi - griglia.rotazione_gradi % 360.0).rem_euclid(360.0),
            ..sole
        };
        // The day of the record's label, which is the day after for Ora 23:
        // `scalari_dell_ora` takes the `altmax` of that day.
        let giorno =
            scalari::data_dell_etichetta(periodo.inizio, ora).ok_or_else(data_impossibile)?;
        let altmax = match altezza_massima {
            Some((gia, altmax)) if gia == giorno => altmax,
            _ => {
                let altmax = sole::altezza_massima_del_giorno(
                    giorno,
                    luogo.fuso_ore,
                    luogo.latitudine,
                    luogo.longitudine,
                    luogo.quota_m,
                )
                .ok_or_else(data_impossibile)?;
                altezza_massima = Some((giorno, altmax));
                altmax
            }
        };
        let (meteo, portato_dopo) =
            scalari::scalari_dell_ora(valori, periodo.inizio, ora, luogo, sole, altmax, &portato)
                .ok_or_else(|| {
                CorsaError::MeteoNonAbbinato(NonAbbinato::AltroRecord {
                    periodo: periodo.nome.clone(),
                    ora,
                    record: valori.quando(),
                })
            })?;
        portato = portato_dopo;
        if scalari::diretta_a_zero(sole) && valori.diretta_normale_wm2.is_some_and(|d| d > 0.0) {
            ore_diretta_a_zero += 1;
        }

        let inizio = Instant::now();
        let ombre = motore::ombre_per_strato(modello_di_superficie, griglia.passo_m, sole, strati);
        let lungo_il_raggio =
            derivazione::trasmissivita_lungo_il_raggio(forma, strati, &ombre.ombra_per_strato);
        let uscita = passo
            .ora(&meteo, &lungo_il_raggio, &stato)
            .map_err(CorsaError::Motore)?;
        tempo_motore += inizio.elapsed();
        let illuminata = ombre.illuminata;
        stato = stato_termico::dopo_il_passo(uscita.stato, sole.altezza_gradi);
        // The air of the record, the same over the whole Griglia.
        // `record_delle_ore` has already stopped a Corsa whose record lacks
        // either, so the NaN is never taken.
        debug_assert!(valori.temperatura_c.is_some() && valori.umidita_relativa.is_some());
        let (ta, ur) = (
            valori.temperatura_c.unwrap_or(f64::NAN),
            valori.umidita_relativa.unwrap_or(f64::NAN),
        );
        let utci_dell_ora = match valori.vento_ms {
            Some(vento) => {
                comfort::utci_sul_campo(&uscita.temperatura_media_radiante, ta, ur, vento)
            }
            None => Raster::from_elem(forma, f32::NAN),
        };
        // The whole field and not only the Punti: an Ora without wind is no
        // extrapolation, it is no value.
        if let Some(vento) = valori.vento_ms {
            for &tmrt in &uscita.temperatura_media_radiante {
                if let Some(limite) = comfort::estrapolata(ta, f64::from(tmrt), vento) {
                    celle_ora_estrapolate.conta(limite);
                }
            }
        }

        if sole.altezza_gradi <= 0.0 {
            ore_notturne += 1;
            prima_ora_di_notte.get_or_insert(ora);
            notte_tutta_in_ombra &= illuminata.iter().all(|&v| v == 0.0);
        } else if sole.altezza_gradi >= ALTEZZA_MINIMA_PER_LA_VERIFICA_GRADI {
            // Each Edificio cast alone once, for its length and its direction.
            let attese: Vec<f64> = scenario
                .edifici
                .iter()
                .map(|oggetto| ombra_attesa_m(f64::from(oggetto.altezza_m), sole))
                .collect();
            let isolate: Vec<_> = impronte
                .iter()
                .zip(&attese)
                .map(|(impronta, &attesa)| {
                    ombra_isolata(costruite, impronta, griglia.passo_m, attesa, sole)
                })
                .collect();
            let di_chi = ombre_attese(&isolate, forma);
            let dal_terreno =
                con_il_rilievo.then(|| motore::ombre(terreno, griglia.passo_m, sole, &[]));
            let solo_terreno =
                |cella: (usize, usize)| dal_terreno.as_ref().is_some_and(|d| d[cella] < 0.5);
            for (edificio, (((impronta, &attesa), isolata), &sovrapposto)) in impronte
                .iter()
                .zip(&attese)
                .zip(&isolate)
                .zip(&sovrapposto)
                .enumerate()
            {
                let lunghezza = if sovrapposto {
                    Lunghezza::Sovrapposta
                } else {
                    lunghezza_dell_ombra(
                        impronta,
                        &isolata.celle,
                        forma,
                        griglia.passo_m,
                        attesa,
                        sole,
                    )
                };
                lunghezze.osserva(ora as usize, edificio, lunghezza);

                let verso = match lunghezza {
                    Lunghezza::SenzaImpronta => Verso::SenzaImpronta,
                    Lunghezza::Sovrapposta => Verso::Sovrapposto,
                    Lunghezza::Corta => Verso::Corto,
                    Lunghezza::AlBordo => Verso::AlBordo,
                    Lunghezza::Rapporto(_)
                        if isolata.celle.iter().any(|&cella| solo_terreno(cella)) =>
                    {
                        Verso::NelRilievo
                    }
                    // The mask is decided on the expected geometry: canopy
                    // shade aside, it does not read the Corsa.
                    Lunghezza::Rapporto(_) => verso_dell_edificio(
                        impronta,
                        &isolata.finestra,
                        &isolata.celle,
                        |cella| {
                            !di_chi[cella].altrui(edificio)
                                && !solo_terreno(cella)
                                && !ombre.ombra_per_strato.iter().any(|o| o[cella] > 0.5)
                                && (costruite[cella] == 0.0
                                    || arriva_sul_tetto(
                                        modello_di_superficie,
                                        impronta,
                                        tetti[edificio],
                                        cella,
                                        griglia.passo_m,
                                        sole,
                                    ))
                        },
                        &illuminata,
                    ),
                };
                versi.osserva(ora as usize, edificio, verso);
                // Here and not in the measure, which its tests run on shorter
                // shadows too.
                if matches!(lunghezza, Lunghezza::Rapporto(_))
                    && attesa >= CELLE_MINIME_PER_IL_MOTORE * griglia.passo_m
                {
                    if let Some(giro) = scarto_dalla_geometria(
                        impronta,
                        isolata,
                        forma.0,
                        attesa,
                        griglia.passo_m,
                        sole,
                    ) {
                        scarti_del_motore.osserva(ora as usize, edificio, giro);
                    }
                }
            }
        }

        // The two shadows, from where the step shades.
        if sole.altezza_gradi > ALTEZZA_DEL_PASSO_GRADI {
            ore_due_ombre += 1;
            celle_ore_diverse += celle_con_ombra_diversa(&uscita.illuminata, &illuminata);
        } else if sole.altezza_gradi > 0.0 {
            ore_sole_basso += 1;
        }

        // A whole night: the sun is below the horizon at the start of the Ora
        // and at its end, not only at its centre.
        let altezza_a = |ora_h: f64| {
            sole::posizione(
                periodo.inizio,
                ora_h,
                luogo.fuso_ore,
                luogo.latitudine,
                luogo.longitudine,
                luogo.quota_m,
            )
            .map(|s| s.altezza_gradi)
            .ok_or_else(data_impossibile)
        };
        if altezza_a(f64::from(ora))? <= 0.0 && altezza_a(f64::from(ora) + 1.0)? <= 0.0 {
            ore_notte_piena += 1;
            // Exactly zero, and a NaN is not dark: measured, both Periodi of
            // Bastia on both weather files have no cell off zero.
            celle_non_buie += uscita
                .k_giu
                .iter()
                .zip(uscita.k_su.iter())
                .filter(|(&giu, &su)| !(giu == 0.0 && su == 0.0))
                .count();
        }

        // The open sky: every cell the step leaves in the sun, against what the
        // record says can arrive there.
        if sole.altezza_gradi > 0.0 {
            if let (Some(dni), Some(dhi), Some(ghi)) = (
                valori.diretta_normale_wm2,
                valori.diffusa_orizzontale_wm2,
                valori.globale_orizzontale_wm2,
            ) {
                let diretta = dni * sole.altezza_gradi.to_radians().sin();
                let visibile = &sky_view_factor.con_le_chiome;
                cielo_aperto.osserva(ora as usize, &uscita.illuminata, &uscita.k_giu, |cella| {
                    limiti_al_sole(diretta, dhi, ghi, f64::from(visibile[cella]))
                });
            }
        }

        for una in &mut serie {
            let cella = [una.riga, una.colonna];
            let al_punto = |raster: &Raster| arrotonda(f64::from(raster[cella]));
            una.frazione_illuminata.push(al_punto(&illuminata));
            una.temperatura_media_radiante
                .push(al_punto(&uscita.temperatura_media_radiante));
            una.utci.push(al_punto(&utci_dell_ora));
            una.k_giu.push(al_punto(&uscita.k_giu));
            una.k_su.push(al_punto(&uscita.k_su));
            una.l_giu.push(al_punto(&uscita.l_giu));
            una.l_su.push(al_punto(&uscita.l_su));
            if let Some(limite) = valori.vento_ms.and_then(|vento| {
                comfort::estrapolata(
                    ta,
                    f64::from(uscita.temperatura_media_radiante[cella]),
                    vento,
                )
            }) {
                una.utci_estrapolata.push((ora as usize, limite));
            }
        }
        ore_di_sole += &illuminata;
        temperatura_media_radiante.push(uscita.temperatura_media_radiante);
        utci.push(utci_dell_ora);
        k_giu.push(uscita.k_giu);
        k_su.push(uscita.k_su);
    }

    let frazione_illuminata_media = ore_di_sole.mapv(|v| v / periodo.ore as f32);
    Ok(Marcia {
        campi: Campi {
            ore_di_sole,
            frazione_illuminata_media,
            sky_view_factor: cielo.sky_view_factor,
            temperatura_media_radiante,
            utci,
            serie,
        },
        verifica: versi.verifica(&intervalli, ore_notturne, notte_tutta_in_ombra),
        lunghezza_ombra: lunghezze.verifica(&intervalli),
        motore: scarti_del_motore.verifica(&intervalli),
        due_ombre: verifica_due_ombre(
            ore_due_ombre,
            ore_sole_basso,
            celle_ore_diverse,
            forma.0 * forma.1,
        ),
        notte_buia: VerificaNotteBuia {
            ore_verificate: ore_notte_piena,
            celle_non_buie,
            bandiera: ore_notte_piena == 0 || celle_non_buie > 0,
            nota: "K↓ e K↑ del passo nelle Ore la cui intera durata è notte, cioè con \
                   il sole sotto l'orizzonte all'inizio e alla fine dell'Ora e non \
                   soltanto al centro: devono essere zero esatto in ogni cella. Di \
                   notte il passo non ha ritorno anticipato e K↓ si riduce a ciò che il \
                   record porta (docs/ricerca/01-passo-fuso.md:186), quindi un file \
                   meteo con radiazione a mezzanotte fa comparire celle non buie. La \
                   bandiera si alza se anche una sola cella non è buia, e anche quando \
                   nessuna Ora è notte piena: una verifica non eseguita non è una \
                   verifica passata",
        },
        cielo_aperto: cielo_aperto.verifica(&intervalli),
        diretta_sotto_l_orizzonte: DirettaSottoLOrizzonte {
            ore_portate_a_zero: ore_diretta_a_zero,
            nota: "Ore in cui il record ha radiazione diretta (DNI maggiore di 0) e il \
                   sole al centro dell'Ora è a 0° o sotto l'orizzonte: la diretta si porta \
                   a zero prima del passo, la diffusa e la globale restano quelle del \
                   file. Il passo moltiplica la diretta per il seno dell'altezza del sole \
                   senza guardarne il segno, e col sole sotto l'orizzonte darebbe K↓ e K↑ \
                   negativi. Il Motore di monte la passa così com'è: qui OMBRA se ne \
                   discosta. Decisione su maeurong/OMBRA#70",
        },
        k_giu,
        k_su,
        tempo_motore,
        intervalli,
        conteggio_muri,
        conteggio_suolo,
        clearness_della_prima_notte,
        // The first night Ora is still computed from the state of the day
        // (`docs/ricerca/01-passo-fuso.md:228-229`), so the initial state reaches
        // one Ora past it; a Periodo with no night is never reset
        // (`docs/ricerca/04-stato-termico.md:259`).
        ore_dallo_stato_iniziale: prima_ora_di_notte.map_or(periodo.ore, |ora| {
            if ora == 0 {
                0
            } else {
                ora + 1
            }
        }),
        celle_ora_estrapolate,
        temperatura_dell_aria: record
            .iter()
            .map(|v| v.temperatura_c.unwrap_or(f64::NAN))
            .collect(),
        con_vento: record.iter().map(|v| v.vento_ms.is_some()).collect(),
    })
}

/// The plausible range of Tmrt − Ta, K: the Giornale writes it, and the flag
/// applies it to each Ora's own Ta.
const TMRT_MENO_TA_C: (f64, f64) = (-30.0, 70.0);

/// A plausible range per field, and a note saying what a reader of that number
/// needs to know before trusting it.
///
/// Each field gets its own range. Giving canopy heights the range of terrain
/// elevations would leave a flag that can never fire, which is worse than no
/// flag: it looks like a check and is not one.
fn inviluppi(
    campi: &Campi,
    raster: &RasterDiScenario,
    ore: u32,
    intervalli: &[String],
    temperatura_dell_aria: &[f64],
    con_vento: &[bool],
    (k_giu, k_su): (&[Raster], &[Raster]),
) -> Vec<Inviluppo> {
    const QUOTE_M: (f64, f64) = (-500.0, 9000.0);
    const CHIOME_M: (f64, f64) = (-500.0, 9150.0);
    let mut campi_citati = vec![inviluppo(
        "modello di superficie",
        "m",
        raster.modello_di_superficie.iter().copied(),
        QUOTE_M,
        "Terreno più Edifici. Le chiome non ne fanno parte: stanno nei loro raster, \
         perché una chioma non è opaca e un edificio sì.",
    )];
    let sui_due_strati = if raster.strati_di_chioma.len() > 1 {
        NOTA_SUI_DUE_STRATI
    } else {
        ""
    };
    for strato in &raster.strati_di_chioma {
        campi_citati.push(inviluppo(
            strato.nome,
            "m",
            strato.chiome.iter().copied(),
            CHIOME_M,
            &format!(
                "Quota assoluta della cima della chioma. Le celle senza chioma valgono NaN e \
                 contano nella frazione senza dato: qui \"senza dato\" vuol dire \"senza \
                 albero\", non \"dato mancante\". Questo strato lascia passare il {} per \
                 cento della radiazione diretta.{sui_due_strati}",
                arrotonda(f64::from(strato.trasmissivita) * 100.0)
            ),
        ));
    }
    campi_citati.push(inviluppo(
        "ore di sole",
        "h",
        campi.ore_di_sole.iter().copied(),
        (0.0, f64::from(ore)),
        "Somma oraria della frazione illuminata, non un conteggio di ore intere: \
         un'ora sotto una chioma vale quanto la chioma lascia passare, e una cella \
         all'ombra di un edificio vale zero.",
    ));
    campi_citati.push(inviluppo(
        "sky view factor",
        "adimensionale",
        campi.sky_view_factor.senza_chiome.iter().copied(),
        (0.0, 1.0),
        "Frazione della volta celeste che la cella vede, per come la lasciano \
         edifici e terreno. Non dipende dall'ora: è geometria, e vale per tutto \
         il Periodo.",
    ));
    campi_citati.push(inviluppo(
        "sky view factor con le chiome",
        "adimensionale",
        campi.sky_view_factor.con_le_chiome.iter().copied(),
        (0.0, 1.0),
        "Lo stesso, meno la parte di volta che le chiome coprono e non lasciano \
         passare. Della volta coperta da un solo Strato di chioma passa una quota \
         pari alla sua trasmissività; di quella coperta da due, il prodotto delle \
         due trasmissività. Con due Strati il Motore fa tre passate, una per \
         Strato e una sulle Chiome riunite, cioè tutte le chiome in una sola \
         geometria: la differenza fra le tre dice quanta volta copre solo il \
         primo Strato, solo il secondo, entrambi. Con uno Strato solo la passata \
         è una.",
    ));
    campi_citati.push(inviluppo(
        "frazione illuminata media",
        "adimensionale",
        campi.frazione_illuminata_media.iter().copied(),
        (0.0, 1.0),
        "Media sulle ore del Periodo. Zero all'ombra di un edificio o del terreno, \
         la trasmissività dello strato sotto una chioma, il prodotto delle due \
         sotto due chiome.",
    ));
    // Tmrt - Ta is judged Ora by Ora, and the Giornale writes the range of the
    // difference. A NaN Ta (never taken: `record_delle_ore` stops a Corsa
    // without it) leaves the Ora with no bound.
    campi_citati.push(inviluppo_per_ora(
        "temperatura media radiante",
        "°C",
        intervalli,
        &campi.temperatura_media_radiante,
        |k| {
            let ta = temperatura_dell_aria[k];
            if ta.is_nan() {
                (f64::NEG_INFINITY, f64::INFINITY)
            } else {
                (ta + TMRT_MENO_TA_C.0, ta + TMRT_MENO_TA_C.1)
            }
        },
        |_, _| true,
        TMRT_MENO_TA_C,
        "Intervallo plausibile della differenza Tmrt − Ta, con la Ta dell'Ora: \
         fuori da -30 … +70 K una cella non è più una Tmrt credibile. Ogni cella di \
         ogni Ora ha una Tmrt: un NaN è un difetto e alza la bandiera.",
    ));
    // The UTCI has no range: its extrapolation is counted in `[utci]` and does
    // not raise this flag. A NaN is a defect only where the Ora has the wind and
    // the cell has a Tmrt: an Ora without wind has no UTCI by construction.
    campi_citati.push(inviluppo_per_ora(
        "UTCI",
        "°C",
        intervalli,
        &campi.utci,
        |_| (f64::NEG_INFINITY, f64::INFINITY),
        |k, cella| con_vento[k] && !campi.temperatura_media_radiante[k][cella].is_nan(),
        (f64::NEG_INFINITY, f64::INFINITY),
        "La UTCI non ha intervallo plausibile, quindi l'intervallo è illimitato e \
         solo un NaN alza la bandiera. La sua estrapolazione fuori dal polinomio \
         si conta in [utci], non qui. Un'Ora il cui record non ha il \
         vento non ha UTCI: le sue celle valgono NaN, contano nella frazione senza \
         dato e non alzano la bandiera.",
    ));
    // K↓ and K↑ on the whole field, Ora by Ora: the Punti are cells of it.
    for (nome, valori) in [("K↓", k_giu), ("K↑", k_su)] {
        campi_citati.push(inviluppo_per_ora(
            nome,
            "W/m²",
            intervalli,
            valori,
            |_| INTERVALLO_K_WM2,
            |_, _| true,
            INTERVALLO_K_WM2,
            "Ogni cella di ogni Ora, Punti di osservazione compresi. Il limite inferiore \
             è 0 senza margine: col sole al centro dell'Ora a 0° o sotto l'orizzonte la \
             diretta del record si porta a zero prima del passo (vedi \
             [diretta_sotto_l_orizzonte]): senza, il passo darebbe valori negativi. \
             Un NaN è un difetto e alza la bandiera.",
        ));
    }
    // L↓ and L↑ exist only at the Punti, one value per Ora: no Ora and no cell
    // to name, so the plain envelope.
    let ai_punti = |nome: &str, serie: fn(&SerieDiPunto) -> &Vec<f64>| {
        inviluppo(
            nome,
            "W/m²",
            campi
                .serie
                .iter()
                .flat_map(|s| serie(s).iter().map(|&v| v as f32)),
            (100.0, 900.0),
            "I valori ai Punti di osservazione, non sul campo: senza Punti il campo \
             non ha valori.",
        )
    };
    campi_citati.push(ai_punti("L↓ ai Punti", |s| &s.l_giu));
    campi_citati.push(ai_punti("L↑ ai Punti", |s| &s.l_su));
    campi_citati
}

/// Runs one Corsa and writes its Giornale.
///
/// `raster` comes from the caller so that a Derivazione can be shared between
/// two Corse of the same Scenario in the same Stagione.
///
/// `Err` means the Giornale itself could not be written, and there is nowhere
/// left to record anything. A Corsa that fails while computing comes back as
/// `Ok` with `errore` set, and its Giornale says the same.
#[allow(clippy::too_many_arguments)]
pub fn esegui(
    dir_corse: &Path,
    progetto: &Progetto,
    scenario: &Scenario,
    periodo: &Periodo,
    raster: &RasterDiScenario,
    meteo: Result<&Epw, &MeteoError>,
    ingressi: &[Ingresso],
    etichetta: &str,
) -> Result<Esito, CorsaError> {
    let versione_binario = env!("CARGO_PKG_VERSION");
    let motore = motore::versione();
    let parametri = toml::to_string(&Parametri {
        griglia: &progetto.griglia,
        scenario,
        periodo,
        scelte: &progetto.scelte,
        verifiche: &progetto.verifiche,
    })
    .expect("Griglia, Scenario, Periodo, scelte e verifiche si serializzano già in un Progetto");
    let impronta = Impronta::calcola(ingressi, versione_binario, &motore, &parametri);

    // The folder is named by the Impronta and by nothing else: two Corse with
    // the same Impronta are the same Corsa, and sixty-four hexadecimal
    // characters cannot carry a path separator out of an etichetta.
    let relativo = Path::new(impronta.testo()).join("giornale.toml");
    let percorso = dir_corse.join(&relativo);
    let mut giornale = Giornale::apri(dir_corse, &relativo)?;

    giornale.annota(
        "corsa",
        &Intestazione {
            etichetta,
            impronta: impronta.testo(),
            progetto: &progetto.nome,
            scenario: &scenario.nome,
            periodo: &periodo.nome,
            // The caveat travels inside the citation, not forty lines below it:
            // whoever copies this line is exactly the person who will never
            // scroll down to the Scenario's provenance.
            citazione: format!(
                "OMBRA {versione_binario}, nucleo solweig {} preso il {}; \
                 Progetto «{}», Scenario «{}»{}, Periodo «{}»; Corsa {}. \
                 https://github.com/maeurong/OMBRA",
                motore.commit,
                motore.data_presa,
                progetto.nome,
                scenario.nome,
                if scenario.provenienza.altezza == FonteAltezza::Rilievo {
                    ""
                } else {
                    " (ricostruito, non rilevato)"
                },
                periodo.nome,
                &impronta.testo()[..12],
            ),
        },
    )?;
    giornale.annota(
        "binario",
        &Binario {
            nome: env!("CARGO_PKG_NAME"),
            versione: versione_binario,
        },
    )?;
    giornale.annota(
        "motore",
        &MotoreCitato {
            commit: motore.commit.clone(),
            data_presa: motore.data_presa.clone(),
            nota: "nucleo di calcolo riusato da UMEP-dev/solweig, copia vendorata in \
                   vendor/solweig",
        },
    )?;
    giornale.annota(
        "riproducibilita",
        &Riproducibilita {
            esiti_discreti: "identici su qualunque macchina: quali celle sono in ombra, i \
                             conteggi, l'ordine di qualunque cosa. Un esito discreto che \
                             dipende dalla piattaforma è un difetto da correggere",
            grandezze_continue: "entro la tolleranza relativa dichiarata qui sotto. \
                                 L'identità bit a bit non è promessa perché sarebbe falsa",
            tolleranza_relativa: TOLLERANZA_RELATIVA,
        },
    )?;
    giornale.annota(
        "verifiche_per_rilascio",
        &VerifichePerRilascio {
            nota: "citate e non rieseguite: sfonderebbero da sole il budget di una Corsa. \
                   Questo binario usa il nucleo alla versione dichiarata in [motore], ed è \
                   la ragione per cui quel commit è pinnato",
            parita_con_l_implementazione_di_riferimento: "per rilascio, non per Corsa",
            confronto_con_le_misure_di_campo: "per rilascio, non per Corsa",
        },
    )?;
    giornale.annota("griglia", &progetto.griglia)?;
    giornale.annota(
        "scenario",
        &ScenarioCitato {
            nome: &scenario.nome,
            derivato_da: scenario.derivato_da.as_deref(),
            provenienza_origine: &scenario.provenienza.origine,
            edifici: scenario.edifici.len(),
            alberi: scenario.alberi.len(),
            superfici: scenario.superfici.len(),
        },
    )?;
    let stagione = Stagione::da_periodo(periodo);
    giornale.annota(
        "periodo",
        &PeriodoCitato {
            nome: &periodo.nome,
            meteo: periodo.meteo.to_string_lossy().into_owned(),
            ore: periodo.ore,
            direzione_vento_gradi: periodo.direzione_vento_gradi,
            stagione: match stagione {
                Stagione::ConFoglie => "con foglie",
                Stagione::SenzaFoglie => "senza foglie",
            },
            inizio: periodo.inizio,
            avvolto_sul_file_meteo: meteo
                .is_ok_and(|e| e.e_anno_intero() && e.si_avvolge(periodo.inizio, periodo.ore)),
        },
    )?;
    giornale.annota("ingresso", &ingressi)?;
    giornale.annota(
        "derivazione",
        &ScelteCitate {
            chiome_spogliate: raster.scelte.chiome_spogliate,
            oggetti_fuori_griglia: raster.scelte.oggetti_fuori_griglia,
            celle_costruite: raster.scelte.celle_costruite,
            celle_con_chioma: raster.scelte.celle_con_chioma,
            rettangoli_degeneri: raster.scelte.rettangoli_degeneri,
            terreno_sostituito: raster.scelte.terreno_sostituito,
        },
    )?;
    giornale.annota("provenienza", &conta_provenienza(scenario))?;

    let costruite = &raster.modello_di_superficie - &raster.modello_di_terreno;
    let esito = match coordinate(&progetto.griglia, meteo, &periodo.meteo) {
        Err(e) => Err(e),
        // The records are paired and checked before the sun is written and
        // before the Motore is called: a Corsa that stops here has computed
        // nothing and its Giornale has no `[sole]`.
        Ok((luogo, epw)) => match record_delle_ore(epw, periodo) {
            Err(e) => Err(e),
            Ok(record) => {
                giornale.annota(
                    "sole",
                    &SoleCitato {
                        latitudine_gradi: luogo.latitudine,
                        longitudine_gradi: luogo.longitudine,
                        fuso_ore: luogo.fuso_ore,
                        fuso_da: FONTE_FILE_METEO,
                        quota_m: luogo.quota_m,
                        rotazione_applicata_gradi: progetto.griglia.rotazione_gradi,
                        istante: "centro dell'Ora",
                        minuti_del_file_meteo: &epw.minuti,
                        nota: format!("{NOTA_DEL_SOLE}{NOTA_DEL_FILE_METEO}"),
                    },
                )?;
                marcia(
                    raster,
                    &costruite,
                    &Ingressi {
                        progetto,
                        scenario,
                        periodo,
                        luogo: &luogo,
                        epw,
                        record: &record,
                    },
                )
            }
        },
    };

    let (campi, errore, tempo_motore) = match esito {
        Ok(fatto) => {
            // `[ore]` before `[[serie]]`: an array written after a table header
            // belongs to that table.
            giornale.annota(
                "ore",
                &OreCitate {
                    intervalli: fatto.intervalli.clone(),
                },
            )?;
            giornale.annota(
                "diretta_sotto_l_orizzonte",
                &fatto.diretta_sotto_l_orizzonte,
            )?;
            giornale.annota(
                "cielo",
                &CieloCitato {
                    modello: progetto.scelte.modello_di_cielo,
                },
            )?;
            giornale.annota("persona", &persona_citata(progetto.scelte.postura))?;
            giornale.annota("suolo", &suolo_citato(&fatto.conteggio_suolo))?;
            giornale.annota(
                "muri",
                &muri_citati(progetto.scelte.soglia_del_muro_m, &fatto.conteggio_muri),
            )?;
            giornale.annota(
                "stato_termico",
                &stato_termico_citato(
                    fatto.clearness_della_prima_notte,
                    fatto.ore_dallo_stato_iniziale,
                ),
            )?;
            giornale.annota("utci", &utci_citata(fatto.celle_ora_estrapolate))?;
            giornale.annota(
                "campo",
                &inviluppi(
                    &fatto.campi,
                    raster,
                    periodo.ore,
                    &fatto.intervalli,
                    &fatto.temperatura_dell_aria,
                    &fatto.con_vento,
                    (&fatto.k_giu, &fatto.k_su),
                ),
            )?;
            // The Punti left out are named by their count and not by silence: a
            // Progetto with three Punti and two series has lost one somewhere.
            giornale.annota(
                "punti",
                &PuntiCitati {
                    dichiarati: progetto.punti.len(),
                    dentro_la_griglia: fatto.campi.serie.len(),
                    nota: "una serie per Punto di osservazione, ora per ora. Un Punto \
                           fuori dalla Griglia il Progetto lo rifiuta già quando lo scrive \
                           e quando lo rilegge, quindi i due conteggi devono coincidere: \
                           se non coincidono, la regola che accetta un Punto e quella che \
                           gli trova la cella non concordano più",
                },
            )?;
            giornale.annota("serie", &fatto.campi.serie)?;
            giornale.annota("verifica_ombra", &fatto.verifica)?;
            giornale.annota("verifica_lunghezza_ombra", &fatto.lunghezza_ombra)?;
            giornale.annota("verifica_motore", &fatto.motore)?;
            giornale.annota("verifica_due_ombre", &fatto.due_ombre)?;
            giornale.annota("verifica_notte_buia", &fatto.notte_buia)?;
            giornale.annota("verifica_cielo_aperto", &fatto.cielo_aperto)?;
            (Some(fatto.campi), None, fatto.tempo_motore)
        }
        Err(e) => (None, Some(e), Duration::ZERO),
    };
    // In Italian whatever language the user asked for: the language of the
    // terminal does not change what a Giornale says.
    let detto = errore.as_ref().map(|e| e.messaggio(&ITALIANO));
    let tempo_scrittura = giornale.concludi(detto.as_deref())?;

    Ok(Esito {
        etichetta: etichetta.to_owned(),
        impronta,
        giornale: percorso,
        errore,
        campi,
        tempo_motore,
        tempo_scrittura,
    })
}

/// Every Scenario of a Progetto for every one of its Periodi.
///
/// The Derivazione is cached by `(Scenario, Stagione)` and not by Scenario
/// alone: the leafless Periodo drops the deciduous canopies, so the raster
/// really does change with the season. On the reference case the two Periodi
/// fall on either side of the leaf window, so **the cache saves nothing there**;
/// it pays when one Scenario takes a second Periodo in the same season, which is
/// what a parametric study is.
pub fn esegui_progetto(dir: impl AsRef<Path>) -> Result<Rapporto, CorsaError> {
    let inizio = Instant::now();
    let dir = dir.as_ref();
    let progetto = progetto::leggi(dir).map_err(CorsaError::Progetto)?;

    let mut ingressi = vec![Ingresso::leggi(dir.join("progetto.toml"), dir, "manifesto")];
    for scenario in &progetto.scenari {
        let file = dir.join("scenari").join(format!("{}.toml", scenario.nome));
        ingressi.push(Ingresso::leggi(file, dir, "scenario"));
    }
    for periodo in &progetto.periodi {
        let file = dir.join("periodi").join(format!("{}.toml", periodo.nome));
        ingressi.push(Ingresso::leggi(file, dir, "periodo"));
    }
    // Read once per distinct file and not once per Corsa: an EPW is 8760 records
    // and four Corse of a Progetto usually name the same one.
    //
    // A file that will not read does not end the Progetto here. On Windows
    // `progetto::leggi` has already refused one on a network path, one behind a
    // link, and one whose path the system does not let it check. Any other becomes
    // an Ingresso, so the Giornale records that it was missing or unreadable, and
    // the Corsa that names it stops with `SenzaMeteo`, which carries the
    // reader's reason, as one whose file reads and is not hourly stops with
    // `MeteoNonOrario`: the error is kept and not dropped so that `coordinate`
    // can tell the two apart and say why.
    let mut meteo: BTreeMap<&Path, Result<Epw, MeteoError>> = BTreeMap::new();
    for periodo in &progetto.periodi {
        meteo
            .entry(periodo.meteo.as_path())
            .or_insert_with_key(|file| Epw::leggi(file));
    }
    // In the order of the paths, which is the order a map keeps them in: the
    // order of the Ingressi is part of the Impronta.
    for file in meteo.keys() {
        ingressi.push(Ingresso::leggi(file, dir, "meteo"));
    }

    let dir_corse = dir.join("corse");
    // ponytail: linear scan. The cache holds one entry per (Scenario, Stagione),
    // and a Progetto has a handful of each.
    let mut cache: Vec<(&str, Stagione, RasterDiScenario)> = Vec::new();
    let mut tempo_derivazione = Duration::ZERO;
    let mut corse = Vec::new();

    for scenario in &progetto.scenari {
        for periodo in &progetto.periodi {
            let stagione = Stagione::da_periodo(periodo);
            let gia_derivato =
                |c: &(&str, Stagione, RasterDiScenario)| c.0 == scenario.nome && c.1 == stagione;
            if !cache.iter().any(gia_derivato) {
                let inizio = Instant::now();
                let raster = derivazione::deriva(&progetto.griglia, scenario, periodo)
                    .map_err(CorsaError::Derivazione)?;
                tempo_derivazione += inizio.elapsed();
                cache.push((&scenario.nome, stagione, raster));
            }
            let raster = &cache
                .iter()
                .find(|c| gia_derivato(c))
                .expect("appena messo")
                .2;
            let etichetta = format!("{} — {}", scenario.nome, periodo.nome);
            // Every Periodo put its own file in the map a few lines up.
            let epw = meteo[periodo.meteo.as_path()].as_ref();
            corse.push(esegui(
                &dir_corse, &progetto, scenario, periodo, raster, epw, &ingressi, &etichetta,
            )?);
        }
    }

    Ok(Rapporto {
        derivazioni: cache.len(),
        tempo_derivazione,
        tempo_motore: corse.iter().map(|c| c.tempo_motore).sum(),
        tempo_scrittura: corse.iter().map(|c| c.tempo_scrittura).sum(),
        tempo_totale: inizio.elapsed(),
        corse,
    })
}

#[cfg(test)]
mod prove {
    use super::*;

    mod banco_del_motore;

    fn raster(righe: [[f32; 2]; 2]) -> Raster {
        Raster::from_shape_fn((2, 2), |(r, c)| righe[r][c])
    }

    #[test]
    fn le_celle_diverse_si_contano_oltre_mezzo() {
        let passo = raster([[1.0, 1.0], [0.0, 1.0]]);
        let nostra = raster([[0.0, 0.5], [0.0, 0.4]]);
        // (0,0) differs by 1.0, (0,1) by exactly 0.5 (not over), (1,1) by 0.6.
        assert_eq!(celle_con_ombra_diversa(&passo, &nostra), 2);
    }

    #[test]
    fn la_frazione_delle_due_ombre_e_su_celle_per_ore() {
        let v = verifica_due_ombre(2, 1, 3, 10);
        assert_eq!(
            (v.ore_verificate, v.ore_sole_basso, v.celle_ore_diverse),
            (2, 1, 3)
        );
        assert_eq!(v.frazione, 0.15);
        assert!(v.bandiera, "0.15 supera la soglia {SOGLIA_DUE_OMBRE}");
    }

    #[test]
    fn la_soglia_delle_due_ombre_non_alza_la_bandiera_a_pari() {
        // 1 cell-Ora out of 10 cells x 10 Ore is exactly 0.01.
        let v = verifica_due_ombre(10, 0, 1, 10);
        assert_eq!(v.frazione, 0.01);
        assert!(!v.bandiera);
        assert!(!verifica_due_ombre(5, 0, 0, 10).bandiera);
    }

    #[test]
    fn nessuna_ora_verificata_ha_frazione_nan_e_bandiera() {
        let v = verifica_due_ombre(0, 3, 0, 10);
        assert!(v.frazione.is_nan());
        assert!(v.bandiera);
    }

    #[test]
    fn i_due_limiti_del_k_giu_escono_dal_record_e_dal_cielo_visto() {
        for ((diretta, diffusa, globale, svf), (minimo, massimo)) in [
            // 400 + (0.5 · 200 - 30), and 400 + 200 + 0.2 · 0.2 · 600.
            ((400.0, 200.0, 600.0, 0.8), (470.0, 624.0)),
            // With 40% of the sky the minimum owes nothing past the direct.
            ((400.0, 200.0, 600.0, 0.4), (400.0, 672.0)),
            // A global under the diffuse: the Muri reflect the diffuse.
            ((0.0, 100.0, 50.0, 0.5), (0.0, 110.0)),
        ] {
            let limiti = limiti_al_sole(diretta, diffusa, globale, svf);
            assert!(
                (limiti.0 - minimo).abs() < 1e-5 && (limiti.1 - massimo).abs() < 1e-5,
                "{limiti:?} invece di {:?}",
                (minimo, massimo)
            );
        }
    }

    #[test]
    fn una_cella_al_sole_esce_dai_limiti_oltre_un_watt() {
        let fuori = |k_giu| fuori_dai_limiti(1.0, k_giu, (470.0, 624.0));
        assert_eq!(fuori(469.0), Some(false));
        assert_eq!(fuori(468.9), Some(true));
        assert_eq!(fuori(625.0), Some(false));
        assert_eq!(fuori(625.1), Some(true));
    }

    #[test]
    fn un_nan_e_fuori_dai_limiti() {
        assert_eq!(fuori_dai_limiti(1.0, f64::NAN, (470.0, 624.0)), Some(true));
        // A sky view factor that is not a number leaves the cell no maximum.
        let limiti = limiti_al_sole(400.0, 200.0, 600.0, f64::NAN);
        assert_eq!(fuori_dai_limiti(1.0, 500.0, limiti), Some(true));
    }

    #[test]
    fn con_meta_della_diretta_una_cella_non_e_al_sole() {
        // Half, exactly, is what a bare canopy lets through.
        assert_eq!(fuori_dai_limiti(0.5, 0.0, (470.0, 624.0)), None);
        assert_eq!(fuori_dai_limiti(0.51, 0.0, (470.0, 624.0)), Some(true));
    }

    #[test]
    fn la_prima_cella_fuori_dai_limiti_resta_nel_giornale() {
        let limiti = |_| (470.0, 624.0);
        let in_ombra = raster([[0.0; 2]; 2]);
        let mut s = CelleAlSole::default();
        s.osserva(0, &in_ombra, &in_ombra, limiti);
        s.osserva(
            1,
            &raster([[1.0, 1.0], [0.0, 0.0]]),
            &raster([[500.0, 600.0], [0.0, 0.0]]),
            limiti,
        );
        s.osserva(
            2,
            &raster([[1.0, 1.0], [1.0, 0.0]]),
            &raster([[500.0, 700.0], [100.0, 0.0]]),
            limiti,
        );
        let intervalli: Vec<String> = (0..3).map(|o| format!("ora {o}")).collect();
        let v = s.verifica(&intervalli);
        assert_eq!(
            (v.ore_verificate, v.celle_ore_verificate, v.celle_ore_fuori),
            (2, 5, 2)
        );
        assert_eq!(v.ora.as_deref(), Some("ora 2"));
        assert_eq!(v.cella, Some((0, 1)));
        assert_eq!(v.k_giu_wm2, Some(700.0));
        assert_eq!(v.limiti_wm2, Some((470.0, 624.0)));
        assert!(v.bandiera);
    }

    #[test]
    fn senza_celle_al_sole_la_bandiera_del_cielo_aperto_si_alza() {
        let mut s = CelleAlSole::default();
        let chioma = raster([[0.5; 2]; 2]);
        s.osserva(0, &chioma, &chioma, |_| (470.0, 624.0));
        let v = s.verifica(&["ora 0".to_owned()]);
        assert_eq!(
            (v.ore_verificate, v.celle_ore_verificate, v.celle_ore_fuori),
            (0, 0, 0)
        );
        assert!(v.bandiera && v.ora.is_none() && v.cella.is_none());
    }

    #[test]
    fn un_k_appena_negativo_alza_la_bandiera() {
        let k = |v: f32| inviluppo("K↓", "W/m²", [v], INTERVALLO_K_WM2, "");
        assert!(k(-0.0434).fuori_intervallo);
        assert!(!k(0.0).fuori_intervallo);
    }

    fn sole(altezza_gradi: f64, azimut_gradi: f64) -> PosizioneSolare {
        PosizioneSolare {
            altezza_gradi,
            azimut_gradi,
        }
    }

    /// A `lato` × `lato` Griglia at 1 m with one cell built `altezza` high:
    /// the heights above the terrain and the footprint of the object.
    struct Torre {
        costruite: Raster,
        impronta: Vec<(Range<usize>, Range<usize>)>,
    }

    fn torre(lato: usize, (riga, colonna): (usize, usize), altezza: f32) -> Torre {
        let mut costruite = Raster::zeros((lato, lato));
        costruite[[riga, colonna]] = altezza;
        Torre {
            costruite,
            impronta: vec![(riga..riga + 1, colonna..colonna + 1)],
        }
    }

    impl Torre {
        fn misura(&self, altezza_m: f64, sole: PosizioneSolare) -> Lunghezza {
            let attesa = ombra_attesa_m(altezza_m, sole);
            let ombra = ombra_isolata(&self.costruite, &self.impronta, 1.0, attesa, sole);
            lunghezza_dell_ombra(
                &self.impronta,
                &ombra.celle,
                self.costruite.dim(),
                1.0,
                attesa,
                sole,
            )
        }
    }

    fn rapporto(lunghezza: Lunghezza) -> f64 {
        match lunghezza {
            Lunghezza::Rapporto(r) => r,
            altro => panic!("{altro:?}"),
        }
    }

    #[test]
    fn la_lunghezza_dell_ombra_segue_l_altezza_dell_oggetto() {
        // Sun south at 45°: a 10 m tower casts 10 m of shadow north.
        let a_sud = torre(41, (30, 20), 10.0);
        let giusto = rapporto(a_sud.misura(10.0, sole(45.0, 180.0)));
        assert!(
            (RAPPORTO_AMMESSO.0..=RAPPORTO_AMMESSO.1).contains(&giusto),
            "{giusto}"
        );
        // An object twice as tall as its raster: half the expected length.
        assert!(rapporto(a_sud.misura(20.0, sole(45.0, 180.0))) < RAPPORTO_AMMESSO.0);
        // Sun west at 45°: the same length, east.
        let a_ovest = torre(41, (20, 10), 10.0);
        let r = rapporto(a_ovest.misura(10.0, sole(45.0, 270.0)));
        assert!((r - giusto).abs() < 1e-9, "{r}");
    }

    #[test]
    fn la_finestra_tiene_l_ombra_giusta_e_non_nasconde_quella_lunga() {
        // Sun at 10°: 10 m cast 56.7 m, in a window that holds 1.15 times that.
        let giusta = torre(301, (150, 150), 10.0);
        let r = rapporto(giusta.misura(10.0, sole(10.0, 180.0)));
        assert!(
            (RAPPORTO_AMMESSO.0..=RAPPORTO_AMMESSO.1).contains(&r),
            "{r}"
        );
        // A raster twice as tall as its object: the window cuts the shadow,
        // and what is left still measures out of range.
        let doppia = torre(301, (150, 150), 20.0);
        let r = rapporto(doppia.misura(10.0, sole(10.0, 180.0)));
        assert!(r > RAPPORTO_AMMESSO.1, "{r}");
    }

    #[test]
    fn le_ombre_corte_al_bordo_o_senza_impronta_non_si_misurano() {
        let a_sud = torre(41, (30, 20), 10.0);
        // 3.9 m at 45° is under four cells of 1 m.
        assert_eq!(a_sud.misura(3.9, sole(45.0, 180.0)), Lunghezza::Corta);
        // Six cells from the northern edge, ten metres of shadow north.
        let al_bordo = torre(41, (6, 20), 10.0);
        assert_eq!(al_bordo.misura(10.0, sole(45.0, 180.0)), Lunghezza::AlBordo);
        let fuori = Torre {
            impronta: vec![],
            ..torre(41, (30, 20), 10.0)
        };
        assert_eq!(
            fuori.misura(10.0, sole(45.0, 180.0)),
            Lunghezza::SenzaImpronta
        );
    }

    #[test]
    fn un_ombra_che_esce_tutta_dalla_griglia_e_al_bordo() {
        // On the northern edge, sun south: the shadow leaves the Griglia.
        let sul_bordo = torre(41, (0, 20), 10.0);
        assert_eq!(
            sul_bordo.misura(10.0, sole(45.0, 180.0)),
            Lunghezza::AlBordo
        );
        // Squashed by the Derivazione on the same edge, with the sun east: the
        // shadow would fall inside, so its absence is the Derivazione's.
        let schiacciata = torre(41, (0, 20), 0.0);
        assert_eq!(
            schiacciata.misura(10.0, sole(45.0, 90.0)),
            Lunghezza::Rapporto(0.0)
        );
    }

    #[test]
    fn un_ombra_che_esce_dal_bordo_est_ovest_o_sud_e_al_bordo() {
        // Sun west, shadow east, from the eastern edge; and the reverse.
        let est = torre(41, (20, 40), 10.0);
        assert_eq!(est.misura(10.0, sole(45.0, 270.0)), Lunghezza::AlBordo);
        let ovest = torre(41, (20, 0), 10.0);
        assert_eq!(ovest.misura(10.0, sole(45.0, 90.0)), Lunghezza::AlBordo);
        // Sun north, shadow south, from the southern edge.
        let sud = torre(41, (40, 20), 10.0);
        assert_eq!(sud.misura(10.0, sole(45.0, 0.0)), Lunghezza::AlBordo);
    }

    /// A Griglia `lato` cells wide, every cell a roof at `intorno` except
    /// the footprint, whose cells are at `lanciatore(riga, colonna)`.
    fn tetti_intorno(
        lato: usize,
        impronta: &[(Range<usize>, Range<usize>)],
        intorno: f32,
        lanciatore: impl Fn(usize, usize) -> f32,
    ) -> (Raster, f32) {
        let mut dsm = Raster::from_elem((lato, lato), intorno);
        for (righe, colonne) in impronta {
            for r in righe.clone() {
                for c in colonne.clone() {
                    dsm[[r, c]] = lanciatore(r, c);
                }
            }
        }
        let tetto = tetto(&dsm, impronta);
        (dsm, tetto)
    }

    /// Cells off the footprint the rule reaches and the Motore leaves lit, cells
    /// the Motore shades and the rule does not reach, and cells reached.
    fn confronta_col_motore(
        dsm: &Raster,
        impronta: &[(Range<usize>, Range<usize>)],
        tetto: f32,
        passo_m: f64,
        sole: PosizioneSolare,
    ) -> (usize, usize, usize) {
        let illuminata = motore::ombre(dsm, passo_m, sole, &[]);
        let (mut solo_regola, mut solo_motore, mut raggiunte) = (0, 0, 0);
        for ((r, c), &luce) in illuminata.indexed_iter() {
            if nell_impronta(impronta, (r, c)) {
                continue;
            }
            let regola = arriva_sul_tetto(dsm, impronta, tetto, (r, c), passo_m, sole);
            let motore = luce < 0.5;
            raggiunte += usize::from(regola);
            solo_regola += usize::from(regola && !motore);
            solo_motore += usize::from(motore && !regola);
        }
        (solo_regola, solo_motore, raggiunte)
    }

    #[test]
    fn l_ombra_arriva_sul_tetto_lungo_il_raggio_del_sole() {
        // Footprint on rows 10..12, columns 10..12 at 20 m; sun west at 45°,
        // so the shadow runs east along rows 10 and 11.
        let impronta = [(10..12, 10..12)];
        let a_ovest = sole(45.0, 270.0);
        let (basso, tetto) = tetti_intorno(21, &impronta, 17.5, |_, _| 20.0);
        assert!(arriva_sul_tetto(
            &basso,
            &impronta,
            tetto,
            (11, 13),
            1.0,
            a_ovest
        ));
        let (alto, tetto) = tetti_intorno(21, &impronta, 18.5, |_, _| 20.0);
        assert!(!arriva_sul_tetto(
            &alto,
            &impronta,
            tetto,
            (11, 13),
            1.0,
            a_ovest
        ));
        // Row 12 lies on no ray from the footprint, however low the roof.
        let (bassissimo, tetto) = tetti_intorno(21, &impronta, 0.0, |_, _| 20.0);
        assert!(!arriva_sul_tetto(
            &bassissimo,
            &impronta,
            tetto,
            (12, 12),
            1.0,
            a_ovest
        ));
        assert!(!arriva_sul_tetto(
            &bassissimo,
            &impronta,
            tetto,
            (12, 13),
            1.0,
            a_ovest
        ));
    }

    /// Every cell off the footprint is a roof at one height, so only the
    /// footprint can shade it: the rule and the Motore must agree cell by cell.
    #[test]
    fn la_regola_del_tetto_coincide_con_il_motore() {
        let quadrato = [(6..10, 6..10)];
        let a_elle = [(5..11, 5..7), (9..11, 7..11)];
        let mut casi = 0;
        for (impronta, pendenza) in [(&quadrato[..], 0.0), (&a_elle[..], 0.3)] {
            for salto in [0.3_f32, 1.5, 4.0] {
                let (dsm, tetto) = tetti_intorno(16, impronta, 20.0 - salto, |r, c| {
                    20.0 + pendenza * (r + c) as f32
                });
                for altezza in [15.0, 30.0, 45.0, 65.0] {
                    for azimut in (0..360).step_by(7) {
                        let sole = sole(altezza, f64::from(azimut));
                        let (solo_regola, solo_motore, raggiunte) =
                            confronta_col_motore(&dsm, impronta, tetto, 1.0, sole);
                        assert_eq!((solo_regola, solo_motore), (0, 0), "{salto} m, {sole:?}");
                        casi += raggiunte;
                    }
                }
            }
        }
        assert!(casi > 1000, "{casi}");
    }

    #[test]
    fn la_regola_del_tetto_coincide_col_motore_a_due_metri() {
        let impronta = [(5..9, 6..9)];
        for sole in [sole(30.0, 200.0), sole(52.0, 117.0), sole(23.0, 310.0)] {
            let (dsm, tetto) = tetti_intorno(14, &impronta, 18.6, |r, _| 20.0 + 0.2 * r as f32);
            let (solo_regola, solo_motore, raggiunte) =
                confronta_col_motore(&dsm, &impronta, tetto, 2.0, sole);
            assert_eq!((solo_regola, solo_motore), (0, 0), "{sole:?}");
            assert!(raggiunte > 0, "{sole:?}");
        }
        // Sun due north at 30°: the first step south drops exactly to the roof
        // around, and the Motore's comparison is strict.
        let dz = 30.0_f32.to_radians().tan() * 2.0;
        let (dsm, tetto) = tetti_intorno(14, &impronta, 20.0 - dz, |_, _| 20.0);
        let a_nord = sole(30.0, 0.0);
        assert!(!arriva_sul_tetto(
            &dsm,
            &impronta,
            tetto,
            (9, 7),
            2.0,
            a_nord
        ));
        assert_eq!(
            confronta_col_motore(&dsm, &impronta, tetto, 2.0, a_nord),
            (0, 0, 0)
        );
    }

    #[test]
    fn un_edificio_che_la_derivazione_schiaccia_misura_zero_e_alza_la_bandiera() {
        let schiacciato = torre(41, (30, 20), 0.0);
        let r = rapporto(schiacciato.misura(10.0, sole(45.0, 180.0)));
        assert!(r == 0.0 && r.is_finite(), "{r}");
        let mut l = LunghezzeDelleOmbre::default();
        l.osserva(0, 0, Lunghezza::Rapporto(r));
        let v = l.verifica(&["ora 0".to_owned()]);
        assert!(v.bandiera);
        assert_eq!((v.edificio, v.rapporto_minimo), (Some(0), Some(0.0)));
    }

    /// A long Edificio, `righe` × `colonne` cells built `altezza` high.
    fn blocco(lato: usize, righe: Range<usize>, colonne: Range<usize>, altezza: f32) -> Torre {
        let mut costruite = Raster::zeros((lato, lato));
        costruite
            .slice_mut(ndarray::s![righe.clone(), colonne.clone()])
            .fill(altezza);
        Torre {
            costruite,
            impronta: vec![(righe, colonne)],
        }
    }

    #[test]
    fn in_diagonale_la_finestra_tiene_l_ombra_giusta_e_non_nasconde_quella_lunga() {
        // Sun from the south-west at 20°: 10 m cast 27.5 m north-east, from a
        // footprint one cell wide and twenty long, either way round.
        let a_sud_ovest = sole(20.0, 225.0);
        for (righe, colonne) in [(100..101, 90..110), (90..110, 100..101)] {
            let giusto = blocco(201, righe.clone(), colonne.clone(), 10.0);
            let r = rapporto(giusto.misura(10.0, a_sud_ovest));
            assert!(
                (RAPPORTO_AMMESSO.0..=RAPPORTO_AMMESSO.1).contains(&r),
                "{righe:?} {colonne:?}: {r}"
            );
            let doppio = blocco(201, righe.clone(), colonne.clone(), 20.0);
            let r = rapporto(doppio.misura(10.0, a_sud_ovest));
            assert!(r > RAPPORTO_AMMESSO.1, "{righe:?} {colonne:?}: {r}");
        }
    }

    #[test]
    fn la_finestra_taglia_l_ombra_lunga_e_la_lascia_fuori_intervallo() {
        // Sun south at 10°, a footprint forty cells long across it: a raster
        // twice as tall as its object casts 113 m north, past the window.
        let lunga = blocco(301, 150..151, 100..140, 20.0);
        let r = rapporto(lunga.misura(10.0, sole(10.0, 180.0)));
        assert!(r > RAPPORTO_AMMESSO.1, "{r}");
    }

    #[test]
    fn un_oggetto_altissimo_non_fa_traboccare_la_finestra() {
        // An expected length past any Griglia: the window stops at the
        // Griglia, and the 10 m of the raster measure far short of it.
        let r = rapporto(torre(41, (30, 20), 10.0).misura(1e30, sole(45.0, 180.0)));
        assert!(r < RAPPORTO_AMMESSO.0, "{r}");
    }

    #[test]
    fn sovrapposti_solo_con_una_cella_di_un_altro_edificio() {
        // One Edificio of two rectangles that overlap each other, and two
        // that only touch along an edge.
        let da_solo = vec![vec![(0..3, 0..3), (1..4, 1..4)]];
        assert_eq!(sovrapposti(&da_solo, (10, 10)), [false]);
        let accostati = vec![vec![(0..3, 0..3)], vec![(0..3, 3..6)]];
        assert_eq!(sovrapposti(&accostati, (10, 10)), [false, false]);
        let con_una_cella = vec![vec![(0..3, 0..3)], vec![(2..5, 2..5)], vec![(7..9, 7..9)]];
        assert_eq!(sovrapposti(&con_una_cella, (10, 10)), [true, true, false]);
    }

    #[test]
    fn su_terreno_piano_il_terreno_da_solo_non_fa_ombra() {
        // The pass on the terrain is skipped when the terrain is flat: the
        // Motore must light every cell of it.
        let piano = Raster::from_elem((30, 30), 7.0);
        for passo_m in [1.0, 2.0] {
            for altezza in [10.0, 30.0, 60.0] {
                for azimut in (0..360).step_by(15) {
                    let luce =
                        motore::ombre(&piano, passo_m, sole(altezza, f64::from(azimut)), &[]);
                    assert!(
                        luce.iter().all(|&v| v == 1.0),
                        "passo {passo_m}, sole {altezza}° {azimut}°"
                    );
                }
            }
        }
    }

    #[test]
    fn la_prima_coppia_fuori_alza_la_bandiera_e_dice_quale() {
        let mut l = LunghezzeDelleOmbre::default();
        l.osserva(0, 1, Lunghezza::Rapporto(0.9));
        l.osserva(1, 2, Lunghezza::Rapporto(0.5));
        l.osserva(2, 0, Lunghezza::Rapporto(2.0));
        l.osserva(2, 1, Lunghezza::AlBordo);
        l.osserva(2, 2, Lunghezza::Corta);
        l.osserva(3, 0, Lunghezza::SenzaImpronta);
        l.osserva(3, 1, Lunghezza::Sovrapposta);
        l.osserva(3, 2, Lunghezza::Sovrapposta);
        let intervalli: Vec<String> = (0..4).map(|o| format!("ora {o}")).collect();
        let v = l.verifica(&intervalli);
        assert_eq!(
            (
                v.coppie_verificate,
                v.coppie_al_bordo,
                v.coppie_corte,
                v.coppie_senza_impronta,
                v.coppie_sovrapposte
            ),
            (3, 1, 1, 1, 2)
        );
        assert_eq!(
            (v.rapporto_minimo, v.rapporto_massimo),
            (Some(0.5), Some(2.0))
        );
        assert_eq!(v.edificio, Some(2));
        assert_eq!(v.ora.as_deref(), Some("ora 1"));
        assert!(v.bandiera);
    }

    #[test]
    fn senza_coppie_la_lunghezza_alza_la_bandiera() {
        let mut l = LunghezzeDelleOmbre::default();
        l.osserva(0, 0, Lunghezza::Corta);
        let v = l.verifica(&[]);
        assert!(v.bandiera && v.edificio.is_none() && v.rapporto_minimo.is_none());
    }

    #[test]
    fn una_cella_attesa_da_piu_edifici_e_altrui_per_tutti() {
        let isolata = |celle: Vec<(usize, usize)>| OmbraIsolata {
            finestra: (0..3, 0..3),
            celle,
        };
        let di_chi = ombre_attese(
            &[isolata(vec![(0, 0), (1, 1)]), isolata(vec![(1, 1)])],
            (3, 3),
        );
        assert!(di_chi[[1, 1]] == Attesa::Piu);
        assert!(di_chi[[1, 1]].altrui(0) && di_chi[[1, 1]].altrui(1));
        assert!(!di_chi[[0, 0]].altrui(0) && di_chi[[0, 0]].altrui(1));
        assert!(!di_chi[[2, 2]].altrui(0));
    }

    type Riquadro = (Range<usize>, Range<usize>);

    /// A footprint of 3 × 3 cells with its expected shadow four rows north.
    fn a_nord() -> ([Riquadro; 1], Vec<(usize, usize)>) {
        let attese = (6..10)
            .flat_map(|riga| (10..13).map(move |colonna| (riga, colonna)))
            .collect();
        ([(10..13, 10..13)], attese)
    }

    #[test]
    fn il_verso_va_dall_impronta_alla_sua_ombra_senza_quella_altrui() {
        // The Corsa shades the expected cells, and somebody else's to the east.
        let (impronta, attese) = a_nord();
        let mut illuminata = Raster::ones((31, 31));
        illuminata.slice_mut(ndarray::s![6..13, 10..13]).fill(0.0);
        illuminata.slice_mut(ndarray::s![6..10, 20..25]).fill(0.0);
        let finestra = (0..31, 0..31);
        let tutte = |_| true;
        let Verso::Scarto(con_l_altra) =
            verso_dell_edificio(&impronta, &finestra, &attese, tutte, &illuminata)
        else {
            panic!("not measured");
        };
        assert!(con_l_altra > 45.0, "{con_l_altra}");
        let senza = verso_dell_edificio(
            &impronta,
            &finestra,
            &attese,
            |(_, colonna)| colonna < 20,
            &illuminata,
        );
        assert_eq!(senza, Verso::Scarto(0.0));
    }

    #[test]
    fn un_ombra_della_corsa_girata_sul_terreno_si_vede() {
        // The Corsa shades the ground east of the footprint instead.
        let (impronta, attese) = a_nord();
        let mut illuminata = Raster::ones((31, 31));
        illuminata.slice_mut(ndarray::s![10..13, 13..17]).fill(0.0);
        let r = verso_dell_edificio(&impronta, &(0..31, 0..31), &attese, |_| true, &illuminata);
        assert!(
            matches!(r, Verso::Scarto(s) if (s - 90.0).abs() < 1e-9),
            "{r:?}"
        );
    }

    #[test]
    fn un_edificio_senza_ombra_ha_lo_scarto_massimo() {
        let (impronta, attese) = a_nord();
        let mut illuminata = Raster::ones((31, 31));
        illuminata.slice_mut(ndarray::s![10..13, 10..13]).fill(0.0);
        let r = verso_dell_edificio(&impronta, &(0..31, 0..31), &attese, |_| true, &illuminata);
        assert_eq!(r, Verso::Scarto(180.0));
    }

    #[test]
    fn senza_abbastanza_ombra_attesa_o_senza_un_verso_l_edificio_e_coperto() {
        let (impronta, attese) = a_nord();
        let illuminata = Raster::zeros((31, 31));
        let finestra = (0..31, 0..31);
        let solo_tre = |(riga, colonna)| riga == 9 && colonna < 13;
        assert_eq!(
            verso_dell_edificio(&impronta, &finestra, &attese, solo_tre, &illuminata),
            Verso::Coperto
        );
        // As far north as south: the centre is the footprint's.
        let intorno = [(9, 11), (9, 10), (13, 11), (13, 12)];
        assert_eq!(
            verso_dell_edificio(&impronta, &finestra, &intorno, |_| true, &illuminata),
            Verso::Coperto
        );
    }

    /// Area and centre of the points [`percorri_l_ombra`] spreads. Each point
    /// lies in its own step along the shadow, so the centre along it is within
    /// [`MEZZO_PASSO`] of the shadow's.
    fn area_e_centro(
        impronta: &[Riquadro],
        ny: usize,
        lunghezza: f64,
        azimut_gradi: f64,
    ) -> (f64, (f64, f64)) {
        let (mut area, mut x, mut y) = (0.0, 0.0, 0.0);
        percorri_l_ombra(impronta, ny, lunghezza, azimut_gradi, |(px, py), a, _| {
            area += a;
            x += a * px;
            y += a * py;
            ControlFlow::Continue(())
        });
        (area, (x / area, y / area))
    }

    const MEZZO_PASSO: f64 = 0.5 / PUNTI_PER_CELLA;

    #[test]
    fn l_ombra_geometrica_di_un_quadrato_ha_area_e_centro_calcolati_a_mano() {
        // A 1 × 1 prism, sun 30° high from the south: the cell above,
        // stretched 2√3 cells north.
        let impronta = [(5..6, 7..8)];
        let l = 2.0 / 30f64.to_radians().tan();
        for lunghezza in [l, l / 2.0] {
            let (area, (x, y)) = area_e_centro(&impronta, 11, lunghezza, 180.0);
            assert!((area - lunghezza).abs() < 1e-9, "{area}");
            assert!((x - 7.5).abs() < 1e-9, "{x}");
            assert!((y - (6.0 + lunghezza / 2.0)).abs() < MEZZO_PASSO, "{y}");
        }
    }

    #[test]
    fn l_ombra_geometrica_di_un_rettangolo_obliquo_ha_area_e_centro_calcolati_a_mano() {
        // A footprint symmetric about its centre swept by `l` along `u`: the
        // sweep has area A + l·W and its centre l/2 along `u`, the footprint
        // has area A and its centre at 0, W being the footprint's width across
        // `u`. So the shadow has area l·W and its centre (A + l·W) / (2·W)
        // along `u`. Lines across a corner measure the middle of a kink: a
        // little off.
        let impronta = [(4..5, 3..6), (5..6, 3..6)];
        let l = 3.0 / 25f64.to_radians().tan();
        let verso = 20f64.to_radians();
        let u = (verso.sin(), verso.cos());
        let w = 3.0 * u.1.abs() + 2.0 * u.0.abs();
        let d = (6.0 + l * w) / (2.0 * w);
        let (area, (x, y)) = area_e_centro(&impronta, 11, l, 200.0);
        assert!((area - l * w).abs() < 0.02, "{area}");
        let atteso = (4.5 + d * u.0, 6.0 + d * u.1);
        assert!(
            (x - atteso.0).abs() < 0.01 && (y - atteso.1).abs() < 0.01,
            "{x} {y} {atteso:?}"
        );
    }

    #[test]
    fn l_ombra_geometrica_di_una_corte_ha_area_e_centro_calcolati_a_mano() {
        // A 5 × 5 ring around a 3 × 3 courtyard, its shadow l cells north,
        // heights from the ring's south edge. The two side columns shade
        // [5, 5 + l]; the three across the courtyard shade the courtyard
        // [1, 4] and [5, 5 + l], two intervals on the same line.
        let impronta = [(3..4, 2..7), (7..8, 2..7), (4..7, 2..3), (4..7, 6..7)];
        let l = 6.0 / 45f64.to_radians().tan();
        let area_attesa = 5.0 * l + 9.0;
        let momento = 5.0 * l * (5.0 + l / 2.0) + 9.0 * 2.5;
        let (area, (x, y)) = area_e_centro(&impronta, 20, l, 180.0);
        assert!((area - area_attesa).abs() < 1e-9, "{area}");
        assert!((x - 4.5).abs() < 1e-9, "{x}");
        assert!(
            (y - (12.0 + momento / area_attesa)).abs() < MEZZO_PASSO,
            "{y}"
        );
        // The ring turned a quarter, from its western edge: lines across the
        // shadow still fall on the edges of ring and courtyard.
        let (area, (x, y)) = area_e_centro(&impronta, 20, l, 270.0);
        assert!((area - area_attesa).abs() < 1e-9, "{area}");
        assert!(
            (x - (2.0 + momento / area_attesa)).abs() < MEZZO_PASSO,
            "{x}"
        );
        assert!((y - 14.5).abs() < 1e-9, "{y}");
    }

    #[test]
    fn ogni_punto_dice_quanto_sta_oltre_l_impronta() {
        // A 1 × 1 prism, sun from the south: the points up to 3 cells past the
        // footprint are 3 cells of shadow, north of its northern edge at 6.
        let impronta = [(5..6, 7..8)];
        let (mut fino_a_tre, mut lontano) = (0.0, 0.0f64);
        percorri_l_ombra(&impronta, 11, 5.0, 180.0, |(_, y), area, oltre| {
            assert!((y - 6.0 - oltre).abs() < 1e-9, "{y} {oltre}");
            if oltre <= 3.0 {
                fino_a_tre += area;
            }
            lontano = lontano.max(oltre);
            ControlFlow::Continue(())
        });
        assert!((fino_a_tre - 3.0).abs() < 1e-9, "{fino_a_tre}");
        assert!(lontano < 5.0 && lontano > 4.8, "{lontano}");
    }

    #[test]
    fn il_punto_cade_nella_sua_cella_e_fuori_dalla_griglia_non_cade() {
        assert_eq!(cella_del_punto((0.5, 0.5), 10), Some((9, 0)));
        assert_eq!(cella_del_punto((3.99, 9.99), 10), Some((0, 3)));
        assert_eq!(cella_del_punto((-0.01, 5.0), 10), None);
        assert_eq!(cella_del_punto((5.0, -0.01), 10), None);
        assert_eq!(cella_del_punto((5.0, 10.0), 10), None);
    }

    /// The cells outside `impronta` whose centre lies in the shadow of the
    /// prism over it, `lunghezza` cells long opposite a sun at `azimut_gradi`:
    /// cell by cell, on a Griglia `lato` cells wide, with nothing from
    /// [`percorri_l_ombra`].
    fn ombra_a_mano(
        impronta: &[Riquadro],
        lato: usize,
        lunghezza: f64,
        azimut_gradi: f64,
    ) -> Vec<(usize, usize)> {
        let verso = (azimut_gradi + 180.0).to_radians();
        let u = (verso.sin(), verso.cos());
        // Some s in [0, lunghezza] with `p - s·u` in [lo, hi] on both axes.
        let colpisce = |p: (f64, f64), (x0, x1, y0, y1): (f64, f64, f64, f64)| {
            let (mut da, mut a) = (0.0f64, lunghezza);
            for (q, d, lo, hi) in [(p.0, u.0, x0, x1), (p.1, u.1, y0, y1)] {
                if d.abs() < 1e-12 {
                    if q < lo || q > hi {
                        return false;
                    }
                } else {
                    let (s0, s1) = ((q - hi) / d, (q - lo) / d);
                    da = da.max(s0.min(s1));
                    a = a.min(s0.max(s1));
                }
            }
            da <= a
        };
        let mut celle = Vec::new();
        for riga in 0..lato {
            for colonna in 0..lato {
                if nell_impronta(impronta, (riga, colonna)) {
                    continue;
                }
                let p = (colonna as f64 + 0.5, (lato - riga) as f64 - 0.5);
                if impronta.iter().any(|(righe, colonne)| {
                    colpisce(
                        p,
                        (
                            colonne.start as f64,
                            colonne.end as f64,
                            (lato - righe.end) as f64,
                            (lato - righe.start) as f64,
                        ),
                    )
                }) {
                    celle.push((riga, colonna));
                }
            }
        }
        celle
    }

    #[test]
    fn un_ombra_girata_di_dieci_gradi_si_ritrova_girata_di_dieci_gradi() {
        // The Motore's shadow replaced by the geometric one drawn cell by cell
        // with the azimuth 10° off: the search finds the 10°, sign included,
        // within its last step.
        let forme: [&[Riquadro]; 2] = [&[(0..4, 0..8)], &[(0..8, 0..3), (5..8, 3..8)]];
        for rettangoli in forme {
            let t = sagoma(61, rettangoli, 10.0);
            for (altezza, azimut, girata) in [(30.0, 160.0, 10.0), (35.0, 250.0, -10.0)] {
                let s = sole(altezza, azimut);
                let attesa = ombra_attesa_m(10.0, s);
                let isolata = OmbraIsolata {
                    finestra: (0..61, 0..61),
                    celle: ombra_a_mano(&t.impronta, 61, attesa, azimut + girata),
                };
                let delta = scarto_dalla_geometria(&t.impronta, &isolata, 61, attesa, 1.0, s);
                assert!(
                    delta.is_some_and(|d| (d - girata).abs() <= PASSO_DEL_GIRO_GRADI),
                    "{rettangoli:?} {azimut}: {delta:?}"
                );
            }
        }
    }

    #[test]
    fn un_ombra_girata_oltre_la_ricerca_si_ferma_al_suo_limite() {
        // 70° off, past the 48° the NOTA declares: the turn closest to it wins.
        let t = sagoma(61, &[(0..3, 0..3)], 10.0);
        let s = sole(30.0, 160.0);
        let attesa = ombra_attesa_m(10.0, s);
        for girata in [70.0, -70.0] {
            let isolata = OmbraIsolata {
                finestra: (0..61, 0..61),
                celle: ombra_a_mano(&t.impronta, 61, attesa, 160.0 + girata),
            };
            assert_eq!(
                scarto_dalla_geometria(&t.impronta, &isolata, 61, attesa, 1.0, s),
                Some(48f64.copysign(girata))
            );
        }
    }

    #[test]
    fn a_pari_disaccordo_resta_il_giro_piu_piccolo() {
        // Next to 2^53 an f64 has no room for a turn of 1°: one step either way
        // rounds back to no turn at all, and casts the same shadow bit by bit.
        let azimut = 2f64.powi(53);
        for giro in [-1.0, 1.0] {
            assert_eq!(azimut + giro + 180.0, azimut + 180.0);
        }
        let t = sagoma(61, &[(0..4, 0..8)], 10.0);
        let s = sole(30.0, azimut);
        let attesa = ombra_attesa_m(10.0, s);
        let isolata = OmbraIsolata {
            finestra: (0..61, 0..61),
            celle: ombra_a_mano(&t.impronta, 61, attesa, azimut),
        };
        assert_eq!(
            scarto_dalla_geometria(&t.impronta, &isolata, 61, attesa, 1.0, s),
            Some(0.0)
        );
    }

    #[test]
    fn un_giro_che_vince_di_poco_non_si_abbandona() {
        // The Motore's shadow is under the shortest length tried, so the turns
        // near -12° cover almost all of it and disagree by little more than what
        // they lay outside it, the area that gives a turn up. At -12° that area
        // is 0.04 cells short of giving it up. -12.5° comes out 0.07 cells lower,
        // but only by the error of the points' areas, and is given up.
        let t = sagoma(61, &[(0..8, 0..3), (5..8, 3..8)], 10.0);
        let s = sole(30.0, 12.0);
        let attesa = ombra_attesa_m(10.0, s);
        let isolata = OmbraIsolata {
            finestra: (0..61, 0..61),
            celle: ombra_a_mano(&t.impronta, 61, 0.4 * attesa, 2.0),
        };
        assert_eq!(
            scarto_dalla_geometria(&t.impronta, &isolata, 61, attesa, 1.0, s),
            Some(-12.0)
        );
    }

    #[test]
    fn un_ombra_accorciata_di_una_cella_non_sposta_il_verso() {
        // The Motore's own shadow, then the same without its furthest cells
        // along the shadow, the last cell of length.
        for (rettangoli, azimut) in [
            (&[(0..3, 0..3)][..], 160.0),
            (&[(0..6, 0..2), (4..6, 2..6)][..], 200.0),
            (&[(0..6, 0..2), (4..6, 2..6)][..], 287.0),
        ] {
            let t = sagoma(61, rettangoli, 10.0);
            let s = sole(40.0, azimut);
            let attesa = ombra_attesa_m(10.0, s);
            let intera = ombra_isolata(&t.costruite, &t.impronta, 1.0, attesa, s);
            let verso = (azimut + 180.0).to_radians();
            let lungo = |&(riga, colonna): &(usize, usize)| {
                colonna as f64 * verso.sin() + (61 - riga) as f64 * verso.cos()
            };
            let fine = intera.celle.iter().map(lungo).fold(f64::MIN, f64::max);
            let accorciata = OmbraIsolata {
                finestra: intera.finestra.clone(),
                celle: intera
                    .celle
                    .iter()
                    .filter(|cella| lungo(cella) <= fine - 1.0)
                    .copied()
                    .collect(),
            };
            assert!(accorciata.celle.len() < intera.celle.len());
            let prima = scarto_dalla_geometria(&t.impronta, &intera, 61, attesa, 1.0, s);
            let dopo = scarto_dalla_geometria(&t.impronta, &accorciata, 61, attesa, 1.0, s);
            assert!(
                prima
                    .zip(dopo)
                    .is_some_and(|(p, d)| (p - d).abs() <= PASSO_DEL_GIRO_GRADI),
                "{rettangoli:?} {azimut}: {prima:?} {dopo:?}"
            );
        }
    }

    /// A 3 × 3 block 10 m high on a Griglia of 41: both measures, with the
    /// expected shadow cast under `nel_motore` and the Corsa's under
    /// `nella_corsa`, against the sun `dichiarato`.
    fn i_due_scarti(
        dichiarato: PosizioneSolare,
        nel_motore: PosizioneSolare,
        nella_corsa: PosizioneSolare,
    ) -> (Verso, Option<f64>) {
        let b = blocco(41, 19..22, 19..22, 10.0);
        let attesa = ombra_attesa_m(10.0, nel_motore);
        let isolata = ombra_isolata(&b.costruite, &b.impronta, 1.0, attesa, nel_motore);
        let illuminata = motore::ombre(&b.costruite, 1.0, nella_corsa, &[]);
        (
            verso_dell_edificio(
                &b.impronta,
                &isolata.finestra,
                &isolata.celle,
                |_| true,
                &illuminata,
            ),
            scarto_dalla_geometria(
                &b.impronta,
                &isolata,
                41,
                ombra_attesa_m(10.0, dichiarato),
                1.0,
                dichiarato,
            ),
        )
    }

    #[test]
    fn un_sole_sbagliato_nella_corsa_lo_vede_il_confronto_con_l_attesa() {
        let giusto = sole(35.0, 160.0);
        let girato = PosizioneSolare {
            azimut_gradi: 160.0 + 60.0,
            ..giusto
        };
        let (dall_attesa, dalla_geometria) = i_due_scarti(giusto, giusto, girato);
        assert!(
            matches!(dall_attesa, Verso::Scarto(s) if s > 45.0),
            "{dall_attesa:?}"
        );
        assert!(
            dalla_geometria.is_some_and(|s| s.abs() < 5.0),
            "{dalla_geometria:?}"
        );
        let (dall_attesa, _) = i_due_scarti(giusto, giusto, giusto);
        assert!(
            matches!(dall_attesa, Verso::Scarto(s) if s < 1e-9),
            "{dall_attesa:?}"
        );
    }

    #[test]
    fn un_errore_nel_motore_alza_la_bandiera_del_motore_e_non_quella_del_verso() {
        // Both shadows turned the same way, as an error in the Motore's
        // shadows would turn them: only the geometry tells.
        let giusto = sole(35.0, 160.0);
        let ore = ["ora 0".to_owned(), "ora 1".to_owned()];
        for giro in [15.0, 30.0, -30.0] {
            let girato = PosizioneSolare {
                azimut_gradi: 160.0 + giro,
                ..giusto
            };
            let (dall_attesa, dalla_geometria) = i_due_scarti(giusto, girato, girato);
            let mut versi = VersiDelleOmbre::default();
            versi.osserva(1, 2, dall_attesa);
            let verso = versi.verifica(&ore, 0, true);
            assert_eq!((verso.scarto_massimo_gradi, verso.bandiera), (0.0, false));

            let mut motore = ScartiDelMotore::con_la_soglia(6.5);
            motore.osserva(1, 2, dalla_geometria.expect("a pair the check measures"));
            let r = motore.verifica(&ore);
            assert!(r.eseguita && r.bandiera, "{giro}");
            assert_eq!(
                (r.edificio, r.ora.as_deref(), r.soglia_gradi),
                (Some(2), Some("ora 1"), 6.5)
            );
            assert!(r.nota.contains("La soglia in uso è 6,5°."), "{}", r.nota);
            assert!(
                r.scarto_massimo_gradi
                    .is_some_and(|s| (s - giro.abs()).abs() <= 2.0 * PASSO_DEL_GIRO_GRADI),
                "{giro}: {:?}",
                r.scarto_massimo_gradi
            );
        }
    }

    #[test]
    fn un_errore_oltre_la_soglia_piu_alta_alza_ancora_la_bandiera_del_motore() {
        let giusto = sole(35.0, 160.0);
        let girato = PosizioneSolare {
            azimut_gradi: 160.0 + 60.0,
            ..giusto
        };
        let (_, giro) = i_due_scarti(giusto, girato, girato);
        let mut motore = ScartiDelMotore::con_la_soglia(45.0);
        motore.osserva(0, 0, giro.expect("a pair the check measures"));
        assert!(motore.verifica(&[]).bandiera, "{giro:?}");
    }

    #[test]
    fn un_ombra_dalla_parte_opposta_la_prende_la_lunghezza() {
        // With the sun along an axis, no turn searched covers a cell of the
        // shadow opposite a solid block. Inside a courtyard the two shadows
        // share cells, and no turn at all fits best: only the length tells,
        // short along the expected direction.
        let blocco = vec![(0..15, 0..15)];
        let corte = vec![(0..2, 0..7), (5..7, 0..7), (2..5, 0..2), (2..5, 5..7)];
        for (rettangoli, atteso) in [(blocco, 180.0), (corte, 0.0)] {
            let lato = 60;
            let t = sagoma(lato, &rettangoli, 10.0);
            let s = sole((10.0_f64 / 14.0).atan().to_degrees(), 180.0);
            let rovescio = PosizioneSolare {
                azimut_gradi: 0.0,
                ..s
            };
            let attesa = ombra_attesa_m(10.0, s);
            let isolata = ombra_isolata(&t.costruite, &t.impronta, 1.0, attesa, rovescio);
            assert_eq!(
                scarto_dalla_geometria(&t.impronta, &isolata, lato, attesa, 1.0, s),
                Some(atteso),
                "{rettangoli:?}"
            );
            let lunghezza =
                lunghezza_dell_ombra(&t.impronta, &isolata.celle, (lato, lato), 1.0, attesa, s);
            assert!(
                matches!(lunghezza, Lunghezza::Rapporto(r) if r < RAPPORTO_AMMESSO.0),
                "{rettangoli:?}: {lunghezza:?}"
            );
        }
    }

    /// `rettangoli` of a footprint, as rows and columns from its corner, `h`
    /// metres high in the middle of a Griglia `lato` cells wide.
    fn sagoma(lato: usize, rettangoli: &[Riquadro], h: f32) -> Torre {
        let lati = rettangoli
            .iter()
            .map(|(righe, colonne)| righe.end.max(colonne.end))
            .max()
            .unwrap_or(0);
        let mezzo = (lato - lati) / 2;
        let impronta: Vec<Riquadro> = rettangoli
            .iter()
            .map(|(righe, colonne)| {
                (
                    righe.start + mezzo..righe.end + mezzo,
                    colonne.start + mezzo..colonne.end + mezzo,
                )
            })
            .collect();
        let mut costruite = Raster::zeros((lato, lato));
        for (righe, colonne) in &impronta {
            costruite
                .slice_mut(ndarray::s![righe.clone(), colonne.clone()])
                .fill(h);
        }
        Torre {
            costruite,
            impronta,
        }
    }

    /// The most [`scarto_dalla_geometria`] strays with no error on the bench of
    /// [`banco_del_motore`], whatever the length of the shadow.
    const RUMORE_DEL_BANCO_GRADI: f64 = 8.5;

    #[test]
    fn senza_errore_l_u_e_t_restano_sotto_il_rumore_del_banco() {
        let forme: [&[Riquadro]; 3] = [
            &[(0..6, 0..2), (4..6, 2..6)],
            &[(0..6, 0..2), (0..6, 4..6), (4..6, 2..4)],
            &[(0..2, 0..6), (2..6, 2..4)],
        ];
        for rettangoli in forme {
            let t = sagoma(81, rettangoli, 10.0);
            for (altezza, passo) in [(45.0, 1.0), (20.0, 2.0)] {
                let mut misurate = 0;
                for k in 0..120 {
                    let s = sole(altezza, 3.0 * f64::from(k));
                    let attesa = ombra_attesa_m(10.0, s);
                    let isolata = ombra_isolata(&t.costruite, &t.impronta, passo, attesa, s);
                    let scarto =
                        scarto_dalla_geometria(&t.impronta, &isolata, 81, attesa, passo, s);
                    misurate += usize::from(scarto.is_some());
                    assert!(
                        scarto.is_none_or(|d| d.abs() <= RUMORE_DEL_BANCO_GRADI),
                        "{rettangoli:?} {altezza} {passo} {k}: {scarto:?}"
                    );
                }
                assert!(
                    misurate > 60,
                    "{rettangoli:?} {altezza} {passo}: {misurate}"
                );
            }
        }
    }

    #[test]
    fn il_verso_si_misura_da_quando_il_giro_costa_abbastanza_celle() {
        assert!(!insensibile(CELLE_PER_IL_VERSO));
        assert!(insensibile(CELLE_PER_IL_VERSO - 1e-9));
        // A 3 × 3 block 10 m high: a sun at 75° gives a shadow too short to
        // turn, one at 30° a shadow that turns.
        let b = blocco(41, 19..22, 19..22, 10.0);
        let misura = |altezza: f64| {
            let s = sole(altezza, 160.0);
            let attesa = ombra_attesa_m(10.0, s);
            let isolata = ombra_isolata(&b.costruite, &b.impronta, 1.0, attesa, s);
            scarto_dalla_geometria(&b.impronta, &isolata, 41, attesa, 1.0, s)
        };
        assert_eq!(misura(75.0), None);
        assert!(misura(30.0).is_some());
    }

    #[test]
    fn le_forme_che_hanno_ingannato_la_stima_restano_sotto_il_rumore_del_banco() {
        // Four L whose arms the Motore shades a band short or long, which
        // turned the line between the two centres by 12 to 18°; and a U whose
        // arms along the axes turned 11.5° with the points of every line at
        // the same distance from the footprint.
        for (lato, rettangoli, h, passo, altezza, azimut) in [
            (
                72,
                &[(0..36, 0..2), (0..36, 34..36), (34..36, 2..34)][..],
                10.0,
                1.0,
                65.0,
                126.3,
            ),
            (
                101,
                &[(0..44, 0..4), (40..44, 4..44)][..],
                3.0,
                1.0,
                35.0,
                206.3,
            ),
            (
                101,
                &[(0..60, 0..4), (56..60, 4..60)][..],
                6.0,
                1.0,
                50.0,
                231.3,
            ),
            (
                61,
                &[(0..20, 0..3), (17..20, 3..20)][..],
                6.0,
                1.0,
                45.0,
                286.3,
            ),
        ] {
            let t = sagoma(lato, rettangoli, h);
            let s = sole(altezza, azimut);
            let attesa = ombra_attesa_m(f64::from(h), s);
            let isolata = ombra_isolata(&t.costruite, &t.impronta, passo, attesa, s);
            let scarto = scarto_dalla_geometria(&t.impronta, &isolata, lato, attesa, passo, s);
            assert!(
                scarto.is_some_and(|d| d.abs() <= RUMORE_DEL_BANCO_GRADI),
                "{rettangoli:?}: {scarto:?}"
            );
        }
        // One of the four L goes unmeasured: its geometric shadow turned 12°
        // moves under CELLE_PER_IL_VERSO cells.
        let t = sagoma(101, &[(0..32, 0..3), (29..32, 3..32)], 10.0);
        let s = sole(45.0, 186.3);
        let attesa = ombra_attesa_m(10.0, s);
        let isolata = ombra_isolata(&t.costruite, &t.impronta, 2.0, attesa, s);
        assert!(!isolata.celle.is_empty());
        assert_eq!(
            scarto_dalla_geometria(&t.impronta, &isolata, 101, attesa, 2.0, s),
            None
        );
    }

    #[test]
    fn un_edificio_lungo_e_stretto_non_ferma_la_ricerca_del_giro_lontano_dal_minimo() {
        // Their disagreement has a valley every few degrees, narrower than 3°:
        // a search that looked every 3° first stopped 5.5 and 6° away with no
        // error in the Motore. A slab of 90 by 6 m at 45° to the axes, and one
        // of 100 by 2 m along them.
        let stecca: Vec<Riquadro> = (0..68_usize)
            .map(|r| (r..r + 1, r.abs_diff(4)..(r + 5).min(131 - r)))
            .collect();
        for (rettangoli, h, altezza, azimut) in [
            (stecca, 6.0, 22.25, 178.4),
            (
                vec![(0..2, 0..100)],
                10.0,
                (10.0_f64 / 12.5).atan().to_degrees(),
                20.5,
            ),
        ] {
            let lato = 160;
            let t = sagoma(lato, &rettangoli, h);
            let s = sole(altezza, azimut);
            let attesa = ombra_attesa_m(f64::from(h), s);
            let isolata = ombra_isolata(&t.costruite, &t.impronta, 1.0, attesa, s);
            let scarto = scarto_dalla_geometria(&t.impronta, &isolata, lato, attesa, 1.0, s);
            assert_eq!(scarto.map(f64::abs), Some(1.5), "{azimut}: {scarto:?}");
        }
    }

    #[test]
    fn un_oggetto_altissimo_non_blocca_la_verifica_del_motore() {
        // A raster 10 m high under an object of 1e30 m: the length check
        // flags the pair, and the direction must not walk 1e30 cells.
        let b = blocco(41, 19..22, 19..22, 10.0);
        let s = sole(45.0, 180.0);
        let isolata = ombra_isolata(&b.costruite, &b.impronta, 1.0, 1e30, s);
        assert!(!isolata.celle.is_empty());
        assert_eq!(
            scarto_dalla_geometria(&b.impronta, &isolata, 41, 1e30, 1.0, s),
            None
        );
        // A NaN length would walk forever too: f64::min drops the NaN.
        assert_eq!(
            scarto_dalla_geometria(&b.impronta, &isolata, 41, f64::NAN, 1.0, s),
            None
        );
    }

    #[test]
    fn la_guardia_lascia_misurare_un_ombra_lunga_e_valida() {
        // 30 m cast 130 m north-west across a Griglia of 101, against 185 m
        // expected: a Motore short of the expected length but in range, which
        // the guard must let through. 0.65 × 185 = 120.25 lies between a side of
        // the Griglia and its rows plus columns, 1.15 × 185 = 212.75 above both:
        // a guard on one side, or on the upper bound, takes the pair.
        let b = blocco(101, 96..99, 96..99, 30.0);
        let s = sole(30.0_f64.atan2(130.0).to_degrees(), 135.0);
        let attesa = 185.0;
        let isolata = ombra_isolata(&b.costruite, &b.impronta, 1.0, attesa, s);
        let lunghezza =
            lunghezza_dell_ombra(&b.impronta, &isolata.celle, (101, 101), 1.0, attesa, s);
        let r = rapporto(lunghezza);
        assert!(
            (RAPPORTO_AMMESSO.0..=RAPPORTO_AMMESSO.1).contains(&r),
            "{r}"
        );
        assert_eq!(
            scarto_dalla_geometria(&b.impronta, &isolata, 101, attesa, 1.0, s),
            Some(0.0)
        );
    }

    #[test]
    fn le_celle_di_rettangoli_sovrapposti_contano_una_volta() {
        let sovrapposti = [(0..6, 0..2), (4..6, 0..6)];
        let separati = [(0..6, 0..2), (4..6, 2..6)];
        assert_eq!(celle_dell_impronta(&sovrapposti).count(), 20);
        assert_eq!(
            centro(celle_dell_impronta(&sovrapposti), 11),
            centro(celle_dell_impronta(&separati), 11)
        );
    }

    /// The Verifica del Motore at 5° over `scarti`, each the pair of an Edificio
    /// and an Ora of its own, from Edificio 10 and Ora 0.
    fn verifica_motore(scarti: &[f64]) -> VerificaMotore {
        let mut v = ScartiDelMotore::con_la_soglia(5.0);
        for (ora, &scarto) in scarti.iter().enumerate() {
            v.osserva(ora, 10 + ora, scarto);
        }
        let ore: Vec<String> = (0..scarti.len()).map(|o| format!("ora {o}")).collect();
        v.verifica(&ore)
    }

    #[test]
    fn senza_coppie_la_verifica_del_motore_si_dichiara_non_eseguita() {
        let r = verifica_motore(&[]);
        assert_eq!(
            (r.eseguita, r.coppie_verificate, r.bandiera),
            (false, 0, false)
        );
        // A zero would read as two shadows that agree.
        assert_eq!((r.scarto_massimo_gradi, r.scarto_medio_gradi), (None, None));
    }

    #[test]
    fn uno_scarto_pari_alla_soglia_del_motore_non_la_supera() {
        let r = verifica_motore(&[-5.0, 0.0]);
        assert_eq!(
            (r.eseguita, r.coppie_verificate, r.bandiera),
            (true, 2, false)
        );
        assert_eq!((r.edificio, r.ora), (None, None));
        assert_eq!(
            (r.scarto_massimo_gradi, r.scarto_medio_gradi),
            (Some(5.0), Some(2.5))
        );
    }

    #[test]
    fn la_prima_coppia_oltre_la_soglia_del_motore_alza_la_bandiera_e_dice_quale() {
        // 180 is a shadow no turn finds; a NaN is not under the threshold.
        for oltre in [5.5, -5.5, 180.0, f64::NAN] {
            let r = verifica_motore(&[5.0, oltre, 50.0]);
            assert!(r.bandiera, "{oltre}");
            assert_eq!(
                (r.coppie_verificate, r.edificio, r.ora.as_deref()),
                (3, Some(11), Some("ora 1")),
                "{oltre}"
            );
        }
        // Nothing is under a threshold that is not a number: `progetto` refuses
        // it, and a caller of the library can still write one.
        let mut v = ScartiDelMotore::con_la_soglia(f64::NAN);
        v.osserva(0, 0, 0.0);
        assert!(v.verifica(&[]).bandiera);
    }

    #[test]
    fn la_prima_coppia_oltre_la_soglia_alza_la_bandiera_del_verso_e_dice_quale() {
        let mut v = VersiDelleOmbre::default();
        v.osserva(0, 1, Verso::Scarto(10.0));
        v.osserva(1, 2, Verso::Scarto(30.0));
        v.osserva(2, 0, Verso::Scarto(110.0));
        v.osserva(2, 1, Verso::Corto);
        v.osserva(2, 2, Verso::SenzaImpronta);
        v.osserva(3, 0, Verso::Sovrapposto);
        v.osserva(3, 1, Verso::NelRilievo);
        v.osserva(3, 2, Verso::AlBordo);
        v.osserva(1, 0, Verso::Coperto);
        let intervalli: Vec<String> = (0..4).map(|o| format!("ora {o}")).collect();
        let r = v.verifica(&intervalli, 0, true);
        assert_eq!(
            (
                r.coppie_verificate,
                r.coppie_corte,
                r.coppie_senza_impronta,
                r.coppie_sovrapposte,
                r.coppie_nel_rilievo,
                r.coppie_al_bordo,
                r.coppie_coperte
            ),
            (3, 1, 1, 1, 1, 1, 1)
        );
        assert_eq!(
            (r.scarto_massimo_gradi, r.scarto_medio_gradi),
            (110.0, 50.0)
        );
        assert_eq!((r.edificio, r.ora.as_deref()), (Some(0), Some("ora 2")));
        assert!(r.bandiera);
    }

    #[test]
    fn senza_coppie_o_con_la_notte_illuminata_il_verso_alza_la_bandiera() {
        let r = VersiDelleOmbre::default().verifica(&[], 3, true);
        assert!(r.bandiera && r.edificio.is_none());
        let mut v = VersiDelleOmbre::default();
        v.osserva(0, 0, Verso::Scarto(5.0));
        assert!(!v.verifica(&["ora 0".to_owned()], 3, true).bandiera);
        let mut v = VersiDelleOmbre::default();
        v.osserva(0, 0, Verso::Scarto(5.0));
        assert!(v.verifica(&["ora 0".to_owned()], 3, false).bandiera);
    }
}
