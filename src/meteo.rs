//! The weather file: EnergyPlus Weather, read without a dependency.
//!
//! An EPW is a text file with eight header lines and one record per hour of a
//! typical year. OMBRA reads two things from it: the place — latitude,
//! longitude and **time zone** — which the header carries, and the hourly
//! values a Periodo asks for.
//!
//! **The time zone is the reason this module was written before the radiation.**
//! Until then the Corsa guessed the zone from the longitude, and a guess of one
//! hour moves every shadow by fifteen degrees of hour angle. The EPW states it,
//! and the file is already an Ingresso of the Corsa with its own checksum.
//!
//! **Missing is not zero.** An EPW writes a missing value as a sentinel — 99.9
//! for the air temperature, 999 for the humidity and the wind, 9999 for the
//! three radiations — and those numbers are inside the range a reader would
//! accept. Every field that can be missing comes back as `None`, so a sentinel
//! cannot be summed, averaged or plotted as if it had been measured.

use crate::dominio::Data;
use crate::lingua::{Messaggi, ITALIANO};
use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// The hourly record an EPW carries, cut down to what OMBRA consumes.
///
/// `None` is a value the file declares missing, never a value OMBRA failed to
/// parse: a field that is present and not a number fails the whole read.
#[derive(Debug, Clone, PartialEq)]
pub struct ValoriOrari {
    pub mese: u32,
    pub giorno: u32,
    /// The EPW hour, 1 to 24. Record `h` is the average over the hour that ends
    /// at `h`, so it covers local standard time from `h - 1` to `h`. The Corsa
    /// computes the sun of that hour at its centre, `h - 0:30`: the decision is
    /// ticket #35 of `maeurong/OMBRA`. The reader below refuses a file that is
    /// not hourly, as [`MeteoError::non_orario`] lists: in such a file that
    /// centre would mean nothing.
    pub ora: u32,
    /// Dry bulb air temperature, degrees Celsius.
    pub temperatura_c: Option<f64>,
    /// Relative humidity, per cent.
    pub umidita_relativa: Option<f64>,
    /// Global horizontal radiation, W/m2.
    pub globale_orizzontale_wm2: Option<f64>,
    /// Direct normal radiation, W/m2.
    pub diretta_normale_wm2: Option<f64>,
    /// Diffuse horizontal radiation, W/m2.
    pub diffusa_orizzontale_wm2: Option<f64>,
    /// Wind speed, m/s, at the ten metres the file is written for — which is
    /// also the height UTCI asks for, so nothing extrapolates it.
    pub vento_ms: Option<f64>,
    /// Wind direction, degrees from north clockwise.
    pub direzione_vento_gradi: Option<f64>,
    /// Station pressure, hPa. The file writes Pa, and upstream divides by 100
    /// (`solweig@41840b7 pysrc/solweig/models/weather.py:491-493`). The clearness
    /// index needs it: a `None` here stops the Corsa, as `None` in any other
    /// value but the wind does (`corsa::record_delle_ore`).
    pub pressione_hpa: Option<f64>,
}

impl ValoriOrari {
    /// The month, day and hour of this record.
    pub(crate) fn quando(&self) -> MeseGiornoOra {
        MeseGiornoOra {
            mese: self.mese,
            giorno: self.giorno,
            ora: self.ora,
        }
    }
}

/// The month, day and hour of a record, as an error names them. Fields with
/// names, because a month and a day swapped would still be a date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeseGiornoOra {
    pub mese: u32,
    pub giorno: u32,
    pub ora: u32,
}

impl MeseGiornoOra {
    /// The hour after this one. After the last hour of 28 February it is 29
    /// February. The month has to be from 1 to 12, or this panics: the reader
    /// checks it on every record, and only records are passed here.
    fn dopo(self) -> Self {
        let Self { mese, giorno, ora } = self;
        let (mese, giorno, ora) = if ora < 24 {
            (mese, giorno, ora + 1)
        } else if giorno < GIORNI_DEL_MESE[mese as usize - 1] {
            (mese, giorno + 1, 1)
        } else {
            (mese % 12 + 1, 1, 1)
        };
        Self { mese, giorno, ora }
    }

    fn messaggio(self, m: &Messaggi) -> String {
        (m.meteo_quando)(&(m.giorno_e_mese)(self.giorno, self.mese), self.ora)
    }
}

/// A weather file, header and hours.
#[derive(Debug, Clone)]
pub struct Epw {
    pub percorso: PathBuf,
    pub stazione: String,
    pub latitudine_gradi: f64,
    pub longitudine_gradi: f64,
    /// Hours ahead of UTC, as the file states it. Standard time all year: an EPW
    /// never shifts its hours for daylight saving.
    pub fuso_ore: f64,
    pub quota_m: f64,
    /// The values the minute field takes across the records, each once, in
    /// ascending order: `[0]`, `[60]` or both. The hour comes from the hour
    /// field in both cases, so this moves nothing. It is kept for the
    /// Giornale, which reports what the file said.
    pub minuti: Vec<u32>,
    ore: Vec<ValoriOrari>,
}

/// A field of the file, as an error names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampoEpw {
    Latitudine,
    Longitudine,
    FusoOrario,
    QuotaDellaStazione,
    Mese,
    Giorno,
    Ora,
    Temperatura,
    Umidita,
    Pressione,
    Globale,
    Diretta,
    Diffusa,
    DirezioneDelVento,
    VelocitaDelVento,
}

/// Why a weather file was refused, whole or for one Periodo. The text of each
/// variant is in `src/lingua.rs`: [`fmt::Display`] speaks Italian,
/// [`MeteoError::messaggio`] any language.
#[derive(Debug, Clone)]
pub enum MeteoError {
    NonLeggibile {
        percorso: PathBuf,
        causa: String,
    },
    /// The `LOCATION` line is missing, is not the first line, or does not carry
    /// the nine fields that hold the place.
    SenzaLuogo {
        percorso: PathBuf,
    },
    /// A number the header or a record must have, and does not.
    NonNumerico {
        percorso: PathBuf,
        riga: usize,
        campo: CampoEpw,
        testo: String,
    },
    /// A record with fewer fields than the columns OMBRA reads.
    RigaCorta {
        percorso: PathBuf,
        riga: usize,
        campi: usize,
    },
    SenzaOre {
        percorso: PathBuf,
    },
    /// A record whose minute field is anything but 0 or 60, a number or not: a
    /// sub-hourly file, or one that samples instants. OMBRA reads hourly means.
    MinutoNonOrario {
        percorso: PathBuf,
        riga: usize,
        testo: String,
    },
    /// A second record for a year, month, day and hour the file already
    /// carries at line `prima`.
    OraRipetuta {
        percorso: PathBuf,
        riga: usize,
        prima: usize,
        mese: u32,
        giorno: u32,
        ora: u32,
    },
    /// A month, day or hour field that is not a whole number from 1 to
    /// `massimo`, a number or not: month 13, 31 April, hour 0, hour 13.5.
    FuoriCalendario {
        percorso: PathBuf,
        riga: usize,
        campo: CampoEpw,
        testo: String,
        massimo: u32,
    },
    /// A record that is not the hour after the record before it: hours are
    /// missing, or out of order.
    OraFuoriPosto {
        percorso: PathBuf,
        riga: usize,
        attesa: MeseGiornoOra,
        trovata: MeseGiornoOra,
    },
    /// A Periodo whose first date the file has no record for. A typical year
    /// carries no 29 February, so a Periodo starting there ends up here.
    GiornoAssente {
        percorso: PathBuf,
        mese: u32,
        giorno: u32,
    },
    /// A Periodo that reaches a day the file carries only part of. Its first
    /// day is in the file without its hour 1, or the Periodo runs off the end
    /// of a file that ends before hour 24 or begins after hour 1. The file is
    /// hourly and was read.
    GiornoMonco {
        percorso: PathBuf,
        attesa: MeseGiornoOra,
        trovata: MeseGiornoOra,
    },
}

impl fmt::Display for MeteoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.messaggio(&ITALIANO))
    }
}

impl std::error::Error for MeteoError {}

impl MeteoError {
    /// The message in the language of `m`.
    pub fn messaggio(&self, m: &Messaggi) -> String {
        let file = |percorso: &Path| percorso.display().to_string();
        match self {
            Self::NonLeggibile { percorso, causa } => {
                (m.meteo_non_leggibile)(&file(percorso), causa)
            }
            Self::SenzaLuogo { percorso } => (m.meteo_senza_luogo)(&file(percorso)),
            Self::NonNumerico {
                percorso,
                riga,
                campo,
                testo,
            } => {
                let campo = (m.campo_epw)(*campo);
                (m.meteo_non_numerico)(&file(percorso), *riga, testo, campo)
            }
            Self::RigaCorta {
                percorso,
                riga,
                campi,
            } => (m.meteo_riga_corta)(&file(percorso), *riga, *campi, CAMPI_MINIMI),
            Self::SenzaOre { percorso } => (m.meteo_senza_ore)(&file(percorso)),
            Self::GiornoAssente {
                percorso,
                mese,
                giorno,
            } => {
                let giorno = (m.giorno_e_mese)(*giorno, *mese);
                (m.meteo_giorno_assente)(&file(percorso), &giorno)
            }
            Self::MinutoNonOrario {
                percorso,
                riga,
                testo,
            } => (m.meteo_minuto_non_orario)(&file(percorso), *riga, testo),
            Self::OraRipetuta {
                percorso,
                riga,
                prima,
                mese,
                giorno,
                ora,
            } => {
                let quando = MeseGiornoOra {
                    mese: *mese,
                    giorno: *giorno,
                    ora: *ora,
                };
                (m.meteo_ora_ripetuta)(&file(percorso), *riga, &quando.messaggio(m), *prima)
            }
            Self::FuoriCalendario {
                percorso,
                riga,
                campo,
                testo,
                massimo,
            } => {
                let campo = (m.campo_epw)(*campo);
                (m.meteo_fuori_calendario)(&file(percorso), *riga, campo, testo, *massimo)
            }
            Self::OraFuoriPosto {
                percorso,
                riga,
                attesa,
                trovata,
            } => {
                let mut qui = attesa.messaggio(m);
                // Never tell the owner of a typical year that a 29 February is
                // missing.
                if *attesa == VENTINOVE_FEBBRAIO {
                    qui = (m.meteo_oppure)(&qui, &PRIMO_MARZO.messaggio(m));
                }
                (m.meteo_ora_fuori_posto)(&file(percorso), *riga, &qui, &trovata.messaggio(m))
            }
            Self::GiornoMonco {
                percorso,
                attesa,
                trovata,
            } => {
                let (attesa, trovata) = (attesa.messaggio(m), trovata.messaggio(m));
                (m.meteo_giorno_monco)(&file(percorso), &attesa, &trovata)
            }
        }
    }

    /// Whether the file was read and found not to be hourly, as opposed to not
    /// read at all. The Corsa stops on both and says which: `SenzaMeteo` for a
    /// file that is not there or does not read, `MeteoNonOrario` for one that is not hourly,
    /// which would pair every Ora with the wrong record. Not hourly is a minute
    /// that is not 0 or 60, a month, day or hour outside the calendar, an hour written twice, an hour missing or out of
    /// order. `GiornoAssente` and `GiornoMonco` answer no: they come from
    /// `ore_dal`, on a file that was read, and say a Periodo does not fit in
    /// it.
    pub fn non_orario(&self) -> bool {
        // No wildcard arm: a new variant has to say which of the two it is.
        match self {
            Self::MinutoNonOrario { .. }
            | Self::OraRipetuta { .. }
            | Self::FuoriCalendario { .. }
            | Self::OraFuoriPosto { .. } => true,
            Self::NonLeggibile { .. }
            | Self::SenzaLuogo { .. }
            | Self::NonNumerico { .. }
            | Self::RigaCorta { .. }
            | Self::SenzaOre { .. }
            | Self::GiornoAssente { .. }
            | Self::GiornoMonco { .. } => false,
        }
    }
}

/// The eight header lines of an EPW, of which OMBRA reads only the first.
const RIGHE_DI_INTESTAZIONE: usize = 8;

/// Fields up to and including the wind speed, which is the last column OMBRA
/// reads. A record is allowed to be longer, never shorter.
const CAMPI_MINIMI: usize = 22;

/// The value an EPW writes when a field was not measured. Each column has its
/// own, and they all sit inside the range a reader would otherwise accept.
const ASSENTE_TEMPERATURA: f64 = 99.9;
const ASSENTE_PERCENTO: f64 = 999.0;
const ASSENTE_RADIAZIONE: f64 = 9999.0;
const ASSENTE_VENTO: f64 = 999.0;
const ASSENTE_DIREZIONE: f64 = 999.0;
const ASSENTE_PRESSIONE: f64 = 999_999.0;

fn numero(testo: &str, percorso: &Path, riga: usize, campo: CampoEpw) -> Result<f64, MeteoError> {
    let valore = testo.trim().parse();
    valore.map_err(|_| non_numerico(testo, percorso, riga, campo))
}

fn non_numerico(testo: &str, percorso: &Path, riga: usize, campo: CampoEpw) -> MeteoError {
    MeteoError::NonNumerico {
        percorso: percorso.to_path_buf(),
        riga,
        campo,
        testo: citato(testo),
    }
}

/// A field as an error message quotes it: printable ASCII only, and cut
/// short. The message goes to a terminal and into every Giornale of the
/// Progetto, and the field comes from a file somebody else may have written.
/// Anything else is shown as U+FFFD and not dropped: a control character
/// would rewrite the line, a Unicode one can reorder or hide what follows,
/// and a field with one taken out could read as a number it is not.
fn citato(testo: &str) -> String {
    const CARATTERI: usize = 32;
    let mut caratteri = testo.trim().chars().map(|c| {
        if c.is_ascii_graphic() || c == ' ' {
            c
        } else {
            char::REPLACEMENT_CHARACTER
        }
    });
    let mut citato: String = caratteri.by_ref().take(CARATTERI).collect();
    if caratteri.next().is_some() {
        citato.push('…');
    }
    citato
}

/// The last day of each month. February has 29: a leap-year file carries it,
/// and a typical year takes each month from a different year, so the reader
/// does not ask whether the year is leap.
const GIORNI_DEL_MESE: [u32; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// A month, day or hour field: a whole number from 1 to `massimo`, however it
/// is spelled. Compared as read, so 13.5 is not 13 and NaN is not 0.
fn intero_fino_a(testo: &str, massimo: u32) -> Option<u32> {
    let valore = testo.trim().parse::<f64>().ok()?;
    (valore.fract() == 0.0 && (1.0..=f64::from(massimo)).contains(&valore)).then_some(valore as u32)
}

/// Whether `trovata` is where `attesa` says, or is the one other place the
/// calendar allows: 29 February is there in a leap year and in no other, so
/// after the 28th both it and 1 March are the hour after.
fn al_suo_posto(attesa: MeseGiornoOra, trovata: MeseGiornoOra) -> bool {
    trovata == attesa || (attesa == VENTINOVE_FEBBRAIO && trovata == PRIMO_MARZO)
}

const VENTINOVE_FEBBRAIO: MeseGiornoOra = MeseGiornoOra {
    mese: 2,
    giorno: 29,
    ora: 1,
};
const PRIMO_MARZO: MeseGiornoOra = MeseGiornoOra {
    mese: 3,
    giorno: 1,
    ora: 1,
};

/// A value, unless the file says it is the sentinel that means "not measured".
fn misurato(valore: f64, assente: f64) -> Option<f64> {
    (valore != assente).then_some(valore)
}

/// As [`misurato`], for a field whose sentinel is the top of a range the
/// format caps below it: the value is missing when it reaches the sentinel,
/// as upstream reads the pressure and the three radiations
/// (`solweig@41840b7 pysrc/solweig/io_epw.py:349-353` and `:393`). A value that
/// is not a number is missing too.
fn misurato_sotto(valore: f64, assente: f64) -> Option<f64> {
    (valore < assente).then_some(valore)
}

impl Epw {
    pub fn leggi(percorso: &Path) -> Result<Self, MeteoError> {
        let testo = std::fs::read_to_string(percorso).map_err(|e| MeteoError::NonLeggibile {
            percorso: percorso.to_path_buf(),
            causa: e.to_string(),
        })?;
        Self::da_testo(percorso, &testo)
    }

    /// The body of [`Epw::leggi`], separated so the tests can hand over a file
    /// they wrote in the test itself: the reference EPW is not in the
    /// repository and never will be.
    pub fn da_testo(percorso: &Path, testo: &str) -> Result<Self, MeteoError> {
        let mut righe = testo.lines();
        let prima = righe.next().unwrap_or_default();
        let luogo: Vec<&str> = prima.split(',').collect();
        if !luogo
            .first()
            .is_some_and(|c| c.trim().eq_ignore_ascii_case("LOCATION"))
            || luogo.len() < 10
        {
            return Err(MeteoError::SenzaLuogo {
                percorso: percorso.to_path_buf(),
            });
        }
        let latitudine_gradi = numero(luogo[6], percorso, 1, CampoEpw::Latitudine)?;
        let longitudine_gradi = numero(luogo[7], percorso, 1, CampoEpw::Longitudine)?;
        let fuso_ore = numero(luogo[8], percorso, 1, CampoEpw::FusoOrario)?;
        let quota_m = numero(luogo[9], percorso, 1, CampoEpw::QuotaDellaStazione)?;
        // `nan` and `inf` parse as numbers. Further on they would leave the sun
        // without a position, and the Corsa would blame the date of the Periodo.
        if !quota_m.is_finite() {
            let campo = CampoEpw::QuotaDellaStazione;
            return Err(non_numerico(luogo[9], percorso, 1, campo));
        }

        let mut ore: Vec<ValoriOrari> = Vec::new();
        let mut minuti = Vec::new();
        // The line each hour was first seen at. The year is in the key as the
        // file writes it, so a file of several years still has one record per
        // hour, and so does a typical year stitched from months of different
        // years.
        let mut viste: HashMap<(&str, u32, u32, u32), usize> = HashMap::new();
        for (indice, riga) in testo.lines().enumerate().skip(RIGHE_DI_INTESTAZIONE) {
            let riga = riga.trim();
            if riga.is_empty() {
                continue;
            }
            let numero_di_riga = indice + 1;
            let campi: Vec<&str> = riga.split(',').collect();
            if campi.len() < CAMPI_MINIMI {
                return Err(MeteoError::RigaCorta {
                    percorso: percorso.to_path_buf(),
                    riga: numero_di_riga,
                    campi: campi.len(),
                });
            }
            let leggi = |colonna: usize, campo: CampoEpw| {
                numero(campi[colonna - 1], percorso, numero_di_riga, campo)
            };
            // As for the minute below: a field that is not a number ends up
            // here rather than in `NonNumerico`. Both stop the Corsa, and this
            // one says which numbers go there.
            let del_calendario = |colonna: usize, campo: CampoEpw, massimo: u32| {
                intero_fino_a(campi[colonna - 1], massimo).ok_or_else(|| {
                    MeteoError::FuoriCalendario {
                        percorso: percorso.to_path_buf(),
                        riga: numero_di_riga,
                        campo,
                        testo: citato(campi[colonna - 1]),
                        massimo,
                    }
                })
            };
            let mese = del_calendario(2, CampoEpw::Mese, 12)?;
            let giorno = del_calendario(3, CampoEpw::Giorno, GIORNI_DEL_MESE[mese as usize - 1])?;
            let ora = del_calendario(4, CampoEpw::Ora, 24)?;
            // The minute is compared as read, not truncated: 0.5 is not 0. A field
            // that is not a number is not 0 or 60 either, and ends up here
            // rather than in `NonNumerico`. Both stop the Corsa, and this one
            // says what an hourly file carries there.
            let minuto = match campi[4].trim().parse::<f64>() {
                Ok(minuto) if minuto == 0.0 || minuto == 60.0 => minuto as u32,
                _ => {
                    return Err(MeteoError::MinutoNonOrario {
                        percorso: percorso.to_path_buf(),
                        riga: numero_di_riga,
                        testo: citato(campi[4]),
                    })
                }
            };
            // Against the whole file and not only the record before, and ahead
            // of the sequence check below: a record written twice is then
            // reported as a repeat and not as an hour out of place. The
            // sequence check also leaves the year out, so a whole year pasted
            // twice passes it as two years, and this is what stops it. The
            // year is compared as text: two copies that spell it differently,
            // `2005` and `2005.0`, are two years here.
            if let Some(prima) = viste.insert((campi[0].trim(), mese, giorno, ora), numero_di_riga)
            {
                return Err(MeteoError::OraRipetuta {
                    percorso: percorso.to_path_buf(),
                    riga: numero_di_riga,
                    prima,
                    mese,
                    giorno,
                    ora,
                });
            }
            // Every record is the hour after the one before it, so `ore_dal`
            // can count records and call them hours. The year is left out: in
            // a typical year stitched from months of different years it
            // changes from one month to the next, backwards too. A file of
            // several years still passes: 1 January follows 31 December.
            if let Some(prima) = ore.last() {
                let attesa = prima.quando().dopo();
                let trovata = MeseGiornoOra { mese, giorno, ora };
                if !al_suo_posto(attesa, trovata) {
                    return Err(MeteoError::OraFuoriPosto {
                        percorso: percorso.to_path_buf(),
                        riga: numero_di_riga,
                        attesa,
                        trovata,
                    });
                }
            }
            if let Err(posto) = minuti.binary_search(&minuto) {
                minuti.insert(posto, minuto);
            }
            ore.push(ValoriOrari {
                mese,
                giorno,
                ora,
                temperatura_c: misurato(leggi(7, CampoEpw::Temperatura)?, ASSENTE_TEMPERATURA),
                umidita_relativa: misurato(leggi(9, CampoEpw::Umidita)?, ASSENTE_PERCENTO),
                globale_orizzontale_wm2: misurato_sotto(
                    leggi(14, CampoEpw::Globale)?,
                    ASSENTE_RADIAZIONE,
                ),
                diretta_normale_wm2: misurato_sotto(
                    leggi(15, CampoEpw::Diretta)?,
                    ASSENTE_RADIAZIONE,
                ),
                diffusa_orizzontale_wm2: misurato_sotto(
                    leggi(16, CampoEpw::Diffusa)?,
                    ASSENTE_RADIAZIONE,
                ),
                vento_ms: misurato(leggi(22, CampoEpw::VelocitaDelVento)?, ASSENTE_VENTO),
                direzione_vento_gradi: misurato(
                    leggi(21, CampoEpw::DirezioneDelVento)?,
                    ASSENTE_DIREZIONE,
                ),
                pressione_hpa: misurato_sotto(leggi(10, CampoEpw::Pressione)?, ASSENTE_PRESSIONE)
                    .map(|pa| pa / 100.0),
            });
        }
        if ore.is_empty() {
            return Err(MeteoError::SenzaOre {
                percorso: percorso.to_path_buf(),
            });
        }

        Ok(Self {
            percorso: percorso.to_path_buf(),
            stazione: luogo[1].trim().to_owned(),
            latitudine_gradi,
            longitudine_gradi,
            fuso_ore,
            quota_m,
            minuti,
            ore,
        })
    }

    pub fn ore_totali(&self) -> usize {
        self.ore.len()
    }

    /// The `ore` records a Periodo asks for, beginning at the first hour of
    /// `inizio`.
    ///
    /// **The year runs in a circle, and this is the whole of it.** A Periodo of
    /// 48 hours starting on 31 December needs the first of January, and an EPW
    /// is a *typical* year, not a calendar one: the file has no next year to
    /// read, and the hour after its last is its first. This function wraps on
    /// any file that reaches the end, a whole year or not. It is the Corsa that
    /// allows it only for a whole year ([`Epw::e_anno_intero`]): a file cut
    /// anywhere else has no hour after its last, and
    /// `corsa::record_delle_ore` refuses the Periodo instead. When a Corsa does
    /// wrap, [`Epw::si_avvolge`] is what its Giornale reports.
    ///
    /// **Record `k` of the answer is hour `k % 24 + 1`.** The reader has
    /// checked that the records follow one another, not that the file begins
    /// at hour 1 or ends at hour 24: a file cut out of a year is read. So the
    /// hours are checked here, in the two places they can be wrong. Where the
    /// count begins: a day that is in the file without its hour 1 is
    /// `GiornoMonco`. Where it wraps: the file has to end at hour 24 and
    /// begin at hour 1, or the Periodo has reached a day the file has only
    /// part of, and that is `GiornoMonco` too.
    pub fn ore_dal(&self, inizio: Data, ore: u32) -> Result<Vec<&ValoriOrari>, MeteoError> {
        let Some(primo) = self.primo_del(inizio) else {
            let del_giorno = self
                .ore
                .iter()
                .find(|v| v.mese == inizio.mese && v.giorno == inizio.giorno);
            return Err(match del_giorno {
                Some(valori) => MeteoError::GiornoMonco {
                    percorso: self.percorso.clone(),
                    attesa: MeseGiornoOra {
                        mese: inizio.mese,
                        giorno: inizio.giorno,
                        ora: 1,
                    },
                    trovata: valori.quando(),
                },
                None => MeteoError::GiornoAssente {
                    percorso: self.percorso.clone(),
                    mese: inizio.mese,
                    giorno: inizio.giorno,
                },
            });
        };
        let mut attesa = self.ore[primo].quando();
        let mut serviti = Vec::new();
        for passo in 0..ore as usize {
            let indice = (primo + passo) % self.ore.len();
            let valori = &self.ore[indice];
            // At the first record of the file a day has to begin, whatever
            // hour the count has reached: two half days, one from each end of
            // the file, have their hours in a row and are not a day. So there
            // the Periodo asks for hour 1 of the day the file opens with.
            if indice == 0 && valori.ora != 1 {
                attesa = MeseGiornoOra {
                    ora: 1,
                    ..valori.quando()
                };
            }
            // The hour alone: across the wrap the day is another one by
            // design, and inside the file the reader has checked it.
            if valori.ora != attesa.ora {
                return Err(MeteoError::GiornoMonco {
                    percorso: self.percorso.clone(),
                    attesa,
                    trovata: valori.quando(),
                });
            }
            attesa = valori.quando().dopo();
            serviti.push(valori);
        }
        Ok(serviti)
    }

    /// Whether a Periodo of `ore` hours from `inizio` runs off the end of the
    /// file and comes back at its first hour.
    pub fn si_avvolge(&self, inizio: Data, ore: u32) -> bool {
        self.primo_del(inizio)
            .is_some_and(|primo| primo + ore as usize > self.ore.len())
    }

    /// Whether the file runs from 1 January hour 1 to 31 December hour 24, so
    /// that the hour after its last is its first.
    pub fn e_anno_intero(&self) -> bool {
        matches!(
            (self.ore.first(), self.ore.last()),
            (Some(a), Some(z)) if (a.mese, a.giorno, a.ora) == (1, 1, 1)
                && (z.mese, z.giorno, z.ora) == (12, 31, 24)
        )
    }

    /// The records before the first hour of `inizio`, the latest first. Empty
    /// when the file has no such day.
    ///
    /// **The circle closes only on a whole year**, from 1 January hour 1 to 31
    /// December hour 24: then the records at the end of the file come after the
    /// ones at its start, as the hour before 1 January is 31 December. In a
    /// file cut anywhere else, the hour before its first is not in it.
    pub(crate) fn ore_prima_di(&self, inizio: Data) -> impl Iterator<Item = &ValoriOrari> + '_ {
        let anno_intero = self.e_anno_intero();
        let (prima, dopo): (&[ValoriOrari], &[ValoriOrari]) = match self.primo_del(inizio) {
            Some(primo) => (
                &self.ore[..primo],
                if anno_intero { &self.ore[primo..] } else { &[] },
            ),
            None => (&[], &[]),
        };
        prima.iter().rev().chain(dopo.iter().rev())
    }

    /// The record a Periodo that starts on `inizio` begins at: the first hour
    /// 1 of that day. A file of several years carries the day more than once,
    /// and can carry only part of it the first time.
    fn primo_del(&self, inizio: Data) -> Option<usize> {
        self.ore
            .iter()
            .position(|v| v.mese == inizio.mese && v.giorno == inizio.giorno && v.ora == 1)
    }
}
