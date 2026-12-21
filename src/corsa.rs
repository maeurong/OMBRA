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
    Scenario,
};
use crate::giornale::{
    arrotonda, conta_provenienza, inviluppo, inviluppo_per_ora, Giornale, GiornaleError, Impronta,
    Ingresso, Inviluppo,
};
use crate::meteo::{Epw, MeteoError, ValoriOrari};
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
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The tolerance the reproducibility contract promises on continuous
/// quantities. Discrete outcomes — which cells are in shadow, the counts, the
/// order of anything — are identical on any machine instead, and a discrete
/// outcome that depends on the platform is a defect to be fixed.
const TOLLERANZA_RELATIVA: f64 = 1e-6;

/// Below this elevation the shadow of a building leaves the domain, and the
/// centroid of what is left says more about where the edge is than about where
/// the sun is. The check skips those hours instead of reporting a number it
/// cannot mean.
const ALTEZZA_MINIMA_PER_LA_VERIFICA_GRADI: f64 = 10.0;

/// A quadrant. The check answers "does the shadow fall away from the sun", not
/// "how long is it": a caster wider than it is tall pulls the centroid sideways,
/// and the test that matters is the sign of the direction.
const SCARTO_AMMESSO_GRADI: f64 = 45.0;

/// The step shades from 3° up (`vendor/solweig/src/pipeline.rs:324`); OMBRA's
/// own `ombre` from 2° (`ALTEZZA_MINIMA_GRADI`, `src/motore.rs:173`). Between
/// the two the shadows differ by construction, so the comparison starts here.
const ALTEZZA_DEL_PASSO_GRADI: f64 = 3.0;

/// Share of cell-Ore where the two shadows may disagree. Measured 0 on the
/// synthetic weather of Bastia (`casi/bastia/meteo-48-ore-*.epw`) and on
/// `materiale università/ITA_Perugia.161810_IGDG.epw`, both Periodi: 0 cell-Ore
/// out of 28 Ore verified in summer and 18 in winter. 0.01, 1% of the cell-Ore,
/// is a margin chosen and not derived from the measure.
const SOGLIA_DUE_OMBRE: f64 = 0.01;

/// Largest gap between the step's K↓ and `DNI · sin h + DHI`, W/m². Measured
/// on 2026-12-20 on the eight Corse of Bastia, as (row, column) and Ora of the
/// maximum. Synthetic weather (`casi/bastia/meteo-48-ore-*.epw`):
/// stato-di-fatto summer 16.89 at (40,0), 2021-07-16T07:00; interventi summer
/// 18.85 at (49,0), 2021-07-15T15:00; stato-di-fatto winter 5.46 at (48,1),
/// 2021-01-16T12:00; interventi winter 7.11 at (49,1), 2021-01-16T12:00. On
/// `materiale università/ITA_Perugia.161810_IGDG.epw`: stato-di-fatto summer
/// 31.65 at (48,1), 2021-07-16T08:00; interventi summer 35.70 at (49,0),
/// 2021-07-16T08:00; stato-di-fatto winter 8.37 at (48,1), 2021-01-15T11:00;
/// interventi winter 9.61 at (49,1), 2021-01-15T11:00. Every maximum sits on
/// the edge of the 50 × 50 Griglia (row 49 or column 0) or one cell inside it.
/// The gap is not the step's error alone: the chosen cell has a sky view
/// factor below 1 (0.92541 at cell (48,1)), so it holds `(1 − svf) · DHI` and
/// what the surroundings reflect. 40 is the largest measure, 35.70, times 1.1
/// and rounded up to the whole W/m², and still separates a broken chain:
/// choosing the cell of least sky gives 145.16 and 87.87 on the real file.
const SOGLIA_CIELO_APERTO_WM2: f64 = 40.0;

/// The plausible range of K↓ and K↑ in every cell of every Ora, W/m². The lower
/// bound is 0 with no margin: the direct goes to zero with the sun at or under
/// the horizon (`scalari::scalari_dell_ora`, maeurong/OMBRA#70), which is where
/// the step gave negative shortwave.
const INTERVALLO_K_WM2: (f64, f64) = (0.0, 1410.0);

#[derive(Debug)]
pub enum CorsaError {
    /// A Periodo whose first date is not a date. Without a day of the year there
    /// is no sun, and a Corsa without a sun computes nothing: it fails and says
    /// so, rather than picking a day nobody asked for.
    DataImpossibile {
        periodo: String,
        giorno: String,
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
    MeteoNonOrario(String),
    /// The Periodo's weather file is not there (`assente`) or does not read.
    /// Without it there is no time zone and no weather, and the Corsa stops:
    /// nothing stands in for either. `motivo` is the reader's error, in its
    /// words.
    SenzaMeteo {
        file: PathBuf,
        assente: bool,
        motivo: String,
    },
    /// The weather file was read and does not fit the Periodo: a day it lacks
    /// or has only in part, a Periodo longer than a file that is not a whole
    /// year, a time zone an Ora cannot be written against. The text is the
    /// reason, in the words of the reader.
    MeteoNonAbbinato(String),
    /// A value the Ora needs and the file declares missing. `ora` is the Ora
    /// as ISO 8601 writes it, `campo` the quantity. The wind is not here: an
    /// Ora without wind has no UTCI, and everything else of it stands.
    MeteoMancante {
        ora: String,
        campo: &'static str,
    },
    /// A value outside the range upstream accepts for it: humidity, pressure
    /// or one of the radiations. `ammesso` says the range, and for the pressure
    /// also the unit: the pressure is in hPa and the file writes pascal, so one
    /// of the wrong unit lands far outside.
    ValoreFuoriIntervallo {
        ora: String,
        campo: &'static str,
        valore: f64,
        ammesso: &'static str,
    },
    Derivazione(DerivazioneError),
    Progetto(ProgettoError),
    Giornale(GiornaleError),
    /// The Motore refused what it was handed, with its own error and so with
    /// everything that error says.
    Motore(MotoreError),
}

impl fmt::Display for CorsaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DataImpossibile { periodo, giorno } => write!(
                f,
                "il periodo «{periodo}» comincia il {giorno}, che non è una data: \
                 senza giorno dell'anno non c'è posizione solare"
            ),
            Self::SenzaLatitudine { crs, origine } => write!(
                f,
                "la griglia è in {crs} con origine ({}, {}): senza latitudine non c'è \
                 posizione solare, e questo programma non riproietta",
                origine.0, origine.1
            ),
            Self::MeteoNonOrario(e) => write!(f, "file meteo: {e}"),
            Self::SenzaMeteo {
                file,
                assente: true,
                motivo,
            } => write!(
                f,
                "il file meteo {} non c'è: controlla il percorso «meteo» del Periodo, che, \
                 se relativo, parte dalla cartella da cui si lancia ombra ({motivo}). Senza \
                 fuso orario e senza valori meteorologici la Corsa non calcola niente",
                file.display()
            ),
            Self::SenzaMeteo {
                file,
                assente: false,
                motivo,
            } => write!(
                f,
                "il file meteo {} c'è ma non si legge: {motivo}. Senza fuso orario e senza \
                 valori meteorologici la Corsa non calcola niente",
                file.display()
            ),
            Self::MeteoNonAbbinato(motivo) => write!(f, "file meteo: {motivo}"),
            Self::MeteoMancante { ora, campo } => write!(
                f,
                "file meteo: manca il valore «{campo}» dell'Ora {ora}, o non è un numero \
                 finito: completa il valore nel file o cambia Periodo"
            ),
            Self::ValoreFuoriIntervallo {
                ora,
                campo,
                valore,
                ammesso,
            } => write!(
                f,
                "file meteo: il valore «{campo}» dell'Ora {ora} è {valore}, fuori \
                 dall'intervallo che il Weather di monte accetta: {ammesso}"
            ),
            Self::Derivazione(e) => write!(f, "derivazione: {e}"),
            Self::Progetto(e) => write!(f, "progetto: {e}"),
            Self::Giornale(e) => write!(f, "giornale: {e}"),
            Self::Motore(e) => write!(f, "motore: {e}"),
        }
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
    /// `None` when the Corsa succeeded. The same text the Giornale carries.
    pub errore: Option<String>,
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
    ore_verificate: usize,
    ore_notturne: usize,
    notte_tutta_in_ombra: bool,
    scarto_massimo_gradi: f64,
    scarto_medio_gradi: f64,
    altezza_minima_gradi: f64,
    scarto_ammesso_gradi: f64,
    bandiera: bool,
    nota: &'static str,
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

/// K↓ of the lit cell that sees most sky, against `DNI · sin h + DHI`.
#[derive(Serialize)]
struct VerificaCieloAperto {
    ore_verificate: usize,
    scarto_massimo_wm2: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    ora: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cella: Option<(usize, usize)>,
    soglia_wm2: f64,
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
const NOTA_SOTTO_EDIFICIO: &str = "sotto gli Edifici il suolo prende la classe 2 di monte, \
    i tetti, qualunque sia la classe della cella (src/suolo.rs:163-171). Misura a mano del \
    2026-12-20 su Bastia d'estate, Corse registrate contro monte: dando invece a quelle celle \
    la loro classe, la Tmrt fuori dagli Edifici non cambia (scarto massimo 0 °C) e sotto cambia \
    fino a 5,25 °C";
/// Appended to the note of each Strato di chioma when there are more than one.
const NOTA_SUI_DUE_STRATI: &str = " OMBRA tiene due Strati di chioma dove monte ne tiene uno \
    solo. Misura a mano del 2026-12-20 su Bastia d'inverno, Corse registrate contro monte: due \
    Strati contro uno, raggio e cielo insieme, spostano la Tmrt fino a 17,03 °C in una cella, \
    0,18 °C al 95° percentile, con 46579 celle × Ore oltre 1e-3 °C su 120000. Con uno Strato \
    solo OMBRA e monte stanno entro 3,1e-5 °C.";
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
/// answer and is not already an input file.
#[derive(Serialize)]
struct Parametri<'a> {
    griglia: &'a Griglia,
    scenario: &'a Scenario,
    periodo: &'a Periodo,
    scelte: &'a ScelteDiProgetto,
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
        Err(e) if e.non_orario() => return Err(CorsaError::MeteoNonOrario(e.to_string())),
        Err(e) => {
            return Err(CorsaError::SenzaMeteo {
                file: file.to_path_buf(),
                assente: !file.exists(),
                motivo: e.to_string(),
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
/// [`CorsaError::MeteoNonAbbinato`] for a time zone an Ora cannot be written
/// against, a Periodo that does not fit the file, or a date the file lacks;
/// [`CorsaError::MeteoMancante`] and [`CorsaError::ValoreFuoriIntervallo`]
/// for the values.
pub fn record_delle_ore<'a>(
    epw: &'a Epw,
    periodo: &Periodo,
) -> Result<Vec<&'a ValoriOrari>, CorsaError> {
    if !epw.fuso_ore.is_finite() || epw.fuso_ore.abs() > 24.0 {
        return Err(CorsaError::MeteoNonAbbinato(format!(
            "il fuso orario del file è {} ore, e un'Ora non si scrive su un fuso che non è \
             un numero entro 24 ore da UTC",
            epw.fuso_ore
        )));
    }
    if epw.si_avvolge(periodo.inizio, periodo.ore) && !epw.e_anno_intero() {
        return Err(CorsaError::MeteoNonAbbinato(format!(
            "il Periodo «{}» chiede {} ore dal {}/{}, e il file ne ha meno di quante gliene \
             servono: ricominciare dalla sua prima ora vale solo per un anno intero, e questo \
             file non lo è",
            periodo.nome, periodo.ore, periodo.inizio.giorno, periodo.inizio.mese
        )));
    }
    let record = epw
        .ore_dal(periodo.inizio, periodo.ore)
        .map_err(|e| CorsaError::MeteoNonAbbinato(e.to_string()))?;
    for (ora, valori) in (0u32..).zip(&record) {
        let iso = || {
            ore::intervallo_iso(periodo.inizio, ora, epw.fuso_ore).ok_or_else(|| {
                CorsaError::MeteoNonAbbinato(format!(
                    "l'Ora {ora} del Periodo «{}» non si scrive in ISO 8601 sul fuso del file",
                    periodo.nome
                ))
            })
        };
        // The ranges are upstream's `Weather.__post_init__`
        // (`solweig@41840b7 pysrc/solweig/models/weather.py:107-117`): humidity
        // in [0, 100], pressure in [300, 1100] hPa, the three radiations not
        // below zero. Upstream has no range for the air temperature, and
        // neither has this.
        let del_record = [
            (
                valori.temperatura_c,
                "temperatura",
                f64::NEG_INFINITY..=f64::INFINITY,
                "",
            ),
            (valori.umidita_relativa, "umidità", 0.0..=100.0, "0–100 %"),
            (
                valori.pressione_hpa,
                "pressione",
                300.0..=1100.0,
                "300–1100 hPa. Il file scrive la pressione in Pa, e qui è letta in hPa dopo \
                 la divisione per 100",
            ),
            (
                valori.globale_orizzontale_wm2,
                "globale",
                0.0..=f64::INFINITY,
                "0 W/m² o più",
            ),
            (
                valori.diretta_normale_wm2,
                "diretta",
                0.0..=f64::INFINITY,
                "0 W/m² o più",
            ),
            (
                valori.diffusa_orizzontale_wm2,
                "diffusa",
                0.0..=f64::INFINITY,
                "0 W/m² o più",
            ),
        ];
        // A value that is not a finite number is as missing as a sentinel: the
        // reader takes "NaN" and "inf" for numbers, and a NaN would pass every
        // range below.
        if let Some((_, campo, ..)) = del_record
            .iter()
            .find(|(valore, ..)| !valore.is_some_and(f64::is_finite))
        {
            return Err(CorsaError::MeteoMancante { ora: iso()?, campo });
        }
        for (valore, campo, intervallo, ammesso) in &del_record {
            if let Some(valore) = valore.filter(|v| !intervallo.contains(v)) {
                return Err(CorsaError::ValoreFuoriIntervallo {
                    ora: iso()?,
                    campo,
                    valore,
                    ammesso,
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
    portato in OMBRA e non chiesto al Motore. La verifica dell'ombra controlla il verso delle \
    righe, l'orientamento e la convenzione dell'azimut, non il sole. \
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

/// The centre of mass of the cells `dentro` accepts, in metric axes: `x` east,
/// `y` north, with row 0 the northernmost.
fn centroide(raster: &Raster, dentro: impl Fn(usize, usize, f32) -> bool) -> Option<(f64, f64)> {
    let ny = raster.nrows();
    let (mut x, mut y, mut quante) = (0.0f64, 0.0f64, 0usize);
    for ((riga, colonna), &valore) in raster.indexed_iter() {
        if dentro(riga, colonna, valore) {
            x += colonna as f64;
            y += (ny - 1 - riga) as f64;
            quante += 1;
        }
    }
    (quante > 0).then(|| (x / quante as f64, y / quante as f64))
}

/// The angle, in degrees, between the direction the shadow of the buildings runs
/// in and the direction opposite the sun.
///
/// The sun position comes from `crate::sole`, and the Motore receives the same
/// angles: the check verifies that the shadow falls opposite them, which is the
/// orientation, the direction of the rows and the azimuth convention, and not
/// whether the sun itself is right.
fn scarto_dell_ombra(
    illuminata: &Raster,
    costruite: &Raster,
    sole: PosizioneSolare,
) -> Option<f64> {
    let (x_caster, y_caster) = centroide(costruite, |_, _, v| v > 0.5)?;
    let (x_ombra, y_ombra) = centroide(illuminata, |riga, colonna, v| {
        v < 0.5 && costruite[[riga, colonna]] <= 0.5
    })?;
    let (dx, dy) = (x_ombra - x_caster, y_ombra - y_caster);
    if dx == 0.0 && dy == 0.0 {
        return None;
    }
    let azimut_dell_ombra = dx.atan2(dy).to_degrees().rem_euclid(360.0);
    let atteso = (sole.azimut_gradi + 180.0).rem_euclid(360.0);
    Some(((azimut_dell_ombra - atteso + 180.0).rem_euclid(360.0) - 180.0).abs())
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
               nelle Ore con il sole al centro sopra 3°: il passo ombreggia da 3° \
               (vendor/solweig/src/pipeline.rs:324), `ombre` da 2° (src/motore.rs:173), \
               e fra 0° e 3° le due ombre differiscono per costruzione, quindi quelle \
               Ore si contano a parte in `ore_sole_basso`. La bandiera si alza se la \
               frazione di celle-Ora diverse supera la soglia, e anche quando nessuna \
               Ora ha potuto essere verificata: una verifica non eseguita non è una \
               verifica passata. Misura: 0 celle-Ora diverse in 28 Ore verificate \
               d'estate e 18 d'inverno, sul meteo sintetico di Bastia e sul file \
               ITA_Perugia.161810_IGDG.epw; 0,01 è un margine scelto, non derivato \
               dalla misura",
    }
}

/// The lit cell, by the step's own shadow, that sees most sky. First in row and
/// column order on a tie.
fn cella_piu_aperta(illuminata: &Raster, visibile: &Raster) -> Option<(usize, usize)> {
    let mut scelta: Option<((usize, usize), f32)> = None;
    for (cella, &luce) in illuminata.indexed_iter() {
        let cielo = visibile[cella];
        if luce > 0.5 && scelta.is_none_or(|(_, meglio)| cielo > meglio) {
            scelta = Some((cella, cielo));
        }
    }
    scelta.map(|(cella, _)| cella)
}

/// The largest gap of the open-sky check so far, and where it was.
#[derive(Default)]
struct ScartoDelCielo {
    ore: usize,
    massimo: f64,
    /// Ora and cell of the first occurrence of the maximum.
    dove: Option<(usize, (usize, usize))>,
}

impl ScartoDelCielo {
    fn osserva(&mut self, ora: usize, cella: (usize, usize), scarto: f64) {
        self.ore += 1;
        // A NaN is kept, not skipped: `>` would drop it.
        if self.dove.is_none()
            || (!self.massimo.is_nan() && (scarto.is_nan() || scarto > self.massimo))
        {
            self.massimo = scarto;
            self.dove = Some((ora, cella));
        }
    }

    fn verifica(self, intervalli: &[String]) -> VerificaCieloAperto {
        VerificaCieloAperto {
            ore_verificate: self.ore,
            scarto_massimo_wm2: arrotonda(self.massimo),
            ora: self.dove.map(|(ora, _)| intervalli[ora].clone()),
            cella: self.dove.map(|(_, cella)| cella),
            soglia_wm2: SOGLIA_CIELO_APERTO_WM2,
            bandiera: self.ore == 0
                || self.massimo.is_nan()
                || self.massimo > SOGLIA_CIELO_APERTO_WM2,
            nota: "K↓ del passo nella cella illuminata, secondo l'ombra del passo, che \
                   vede più cielo (a parità, la prima per riga e colonna), contro \
                   DNI · sin h + DHI del record, in ogni Ora con il sole al centro \
                   sopra l'orizzonte. Si scrivono lo scarto massimo, la sua Ora e la sua \
                   cella. La bandiera si alza se lo scarto massimo supera la soglia, e \
                   anche quando nessuna Ora ha una cella illuminata: una verifica non \
                   eseguita non è una verifica passata. Lo scarto non è solo l'errore \
                   del passo: la cella ha uno Sky view factor sotto 1 (0,92541 nella \
                   cella (48,1)), quindi contiene (1 − svf) · DHI e ciò che riflette \
                   l'intorno. Misure del 2026-12-20 sulle otto Corse di Bastia, con \
                   cella (riga, colonna) e Ora del massimo. Meteo sintetico: \
                   stato-di-fatto estate 16,89 W/m² in (40,0) alle 2021-07-16T07:00, \
                   interventi estate 18,85 in (49,0) alle 2021-07-15T15:00, \
                   stato-di-fatto inverno 5,46 in (48,1) alle 2021-01-16T12:00, \
                   interventi inverno 7,11 in (49,1) alle 2021-01-16T12:00. File \
                   ITA_Perugia.161810_IGDG.epw: stato-di-fatto estate 31,65 in (48,1) \
                   alle 2021-07-16T08:00, interventi estate 35,70 in (49,0) alle \
                   2021-07-16T08:00, stato-di-fatto inverno 8,37 in (48,1) alle \
                   2021-01-15T11:00, interventi inverno 9,61 in (49,1) alle \
                   2021-01-15T11:00. Tutti i massimi stanno sul bordo della Griglia \
                   (riga 49 o colonna 0) o a una cella da esso. La soglia di 40 W/m² è \
                   il massimo, 35,70, per 1,1, arrotondato per eccesso al W/m² intero, \
                   e separa ancora una catena rotta (cella di minor cielo: 145,16 e \
                   87,87 sul file vero)",
        }
    }
}

struct Marcia {
    campi: Campi,
    verifica: VerificaOmbra,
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
        giorno: format!(
            "{}/{}/{}",
            periodo.inizio.giorno, periodo.inizio.mese, periodo.inizio.anno
        ),
    };
    // `record_delle_ore` has already refused a time zone an Ora cannot be written
    // against, so what stops this is a date that is not one.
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
    let (mut ore_verificate, mut ore_notturne) = (0usize, 0usize);
    let (mut scarto_massimo, mut scarto_somma) = (0.0f64, 0.0f64);
    let mut notte_tutta_in_ombra = true;
    let mut prima_ora_di_notte: Option<u32> = None;
    let mut celle_ora_estrapolate = CelleEstrapolate::default();
    let (mut ore_due_ombre, mut ore_sole_basso, mut celle_ore_diverse) = (0usize, 0usize, 0usize);
    let (mut ore_notte_piena, mut celle_non_buie) = (0usize, 0usize);
    let mut cielo_aperto = ScartoDelCielo::default();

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
                CorsaError::MeteoNonAbbinato(format!(
                    "il record del {}/{} ore {} non è quello dell'Ora {ora} del Periodo «{}»",
                    valori.giorno, valori.mese, valori.ora, periodo.nome
                ))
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
            if let Some(scarto) = scarto_dell_ombra(&illuminata, costruite, sole) {
                ore_verificate += 1;
                scarto_somma += scarto;
                scarto_massimo = scarto_massimo.max(scarto);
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

        // The open sky: the lit cell that sees most of it, against what the
        // record says arrives there.
        if sole.altezza_gradi > 0.0 {
            if let (Some(dni), Some(dhi)) =
                (valori.diretta_normale_wm2, valori.diffusa_orizzontale_wm2)
            {
                if let Some(cella) =
                    cella_piu_aperta(&uscita.illuminata, &sky_view_factor.con_le_chiome)
                {
                    let atteso = dni * sole.altezza_gradi.to_radians().sin() + dhi;
                    let scarto = (f64::from(uscita.k_giu[cella]) - atteso).abs();
                    cielo_aperto.osserva(ora as usize, cella, scarto);
                }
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
        verifica: VerificaOmbra {
            ore_verificate,
            ore_notturne,
            notte_tutta_in_ombra,
            scarto_massimo_gradi: arrotonda(scarto_massimo),
            scarto_medio_gradi: if ore_verificate == 0 {
                0.0
            } else {
                arrotonda(scarto_somma / ore_verificate as f64)
            },
            altezza_minima_gradi: ALTEZZA_MINIMA_PER_LA_VERIFICA_GRADI,
            scarto_ammesso_gradi: SCARTO_AMMESSO_GRADI,
            // A check that never ran must not look like a check that passed.
            // `scarto_massimo` stays at zero when no hour could be verified -
            // no buildings, or the sun never high enough - and zero reads as
            // agreement. The night is in here too: a Motore lighting the domain
            // at midnight used to raise nothing at all.
            bandiera: scarto_massimo > SCARTO_AMMESSO_GRADI
                || !notte_tutta_in_ombra
                || ore_verificate == 0,
            nota: "l'ombra degli edifici, confrontata con una posizione solare \
                   calcolata a parte dal Motore: scarto fra la direzione che va dal \
                   centro dei volumi al centro dell'ombra al suolo e la direzione \
                   opposta al sole. La bandiera si alza anche quando nessun'ora ha \
                   potuto essere verificata: una verifica non eseguita non è una \
                   verifica passata",
        },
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
    })
    .expect("Griglia, Scenario e Periodo si serializzano già in un Progetto");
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
            giornale.annota("verifica_due_ombre", &fatto.due_ombre)?;
            giornale.annota("verifica_notte_buia", &fatto.notte_buia)?;
            giornale.annota("verifica_cielo_aperto", &fatto.cielo_aperto)?;
            (Some(fatto.campi), None, fatto.tempo_motore)
        }
        Err(e) => (None, Some(e.to_string()), Duration::ZERO),
    };
    let tempo_scrittura = giornale.concludi(errore.as_deref())?;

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
    // A file that will not read does not end the Progetto. It is already an
    // Ingresso, so the Giornale records that it was missing or unreadable, and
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
    fn la_cella_piu_aperta_e_illuminata_e_a_parita_la_prima() {
        let illuminata = raster([[0.0, 1.0], [1.0, 0.0]]);
        let visibile = raster([[0.99, 0.9], [0.9, 0.99]]);
        assert_eq!(cella_piu_aperta(&illuminata, &visibile), Some((0, 1)));
        assert_eq!(cella_piu_aperta(&raster([[0.0; 2]; 2]), &visibile), None);
    }

    #[test]
    fn lo_scarto_massimo_porta_la_prima_ora_e_cella() {
        let mut s = ScartoDelCielo::default();
        s.osserva(1, (0, 0), 5.0);
        s.osserva(2, (1, 1), 9.0);
        s.osserva(3, (2, 2), 9.0);
        s.osserva(4, (3, 3), 1.0);
        let intervalli: Vec<String> = (0..5).map(|o| format!("ora {o}")).collect();
        let v = s.verifica(&intervalli);
        assert_eq!(v.ore_verificate, 4);
        assert_eq!(v.scarto_massimo_wm2, 9.0);
        assert_eq!(v.ora.as_deref(), Some("ora 2"));
        assert_eq!(v.cella, Some((1, 1)));
        assert!(!v.bandiera);
    }

    #[test]
    fn uno_scarto_sopra_la_soglia_alza_la_bandiera() {
        let mut s = ScartoDelCielo::default();
        s.osserva(0, (0, 0), SOGLIA_CIELO_APERTO_WM2 + 1.0);
        assert!(s.verifica(&["ora 0".to_owned()]).bandiera);
        let mut s = ScartoDelCielo::default();
        s.osserva(0, (0, 0), SOGLIA_CIELO_APERTO_WM2);
        assert!(!s.verifica(&["ora 0".to_owned()]).bandiera);
    }

    #[test]
    fn un_nan_non_si_perde_e_alza_la_bandiera() {
        let mut s = ScartoDelCielo::default();
        s.osserva(0, (0, 0), 3.0);
        s.osserva(1, (1, 1), f64::NAN);
        s.osserva(2, (2, 2), 50.0);
        let intervalli: Vec<String> = (0..3).map(|o| format!("ora {o}")).collect();
        let v = s.verifica(&intervalli);
        assert!(v.scarto_massimo_wm2.is_nan());
        assert_eq!(v.ora.as_deref(), Some("ora 1"));
        assert!(v.bandiera);
    }

    #[test]
    fn un_k_appena_negativo_alza_la_bandiera() {
        let k = |v: f32| inviluppo("K↓", "W/m²", [v], INTERVALLO_K_WM2, "");
        assert!(k(-0.0434).fuori_intervallo);
        assert!(!k(0.0).fuori_intervallo);
    }

    #[test]
    fn senza_ore_il_cielo_aperto_alza_la_bandiera_e_non_ha_ora() {
        let v = ScartoDelCielo::default().verifica(&[]);
        assert!(v.bandiera && v.ora.is_none() && v.cella.is_none());
    }
}
