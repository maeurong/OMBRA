//! How an Ora is written: an ISO 8601 interval for the Giornale, and a day
//! column and an hour column for a view.
//!
//! An Ora is counted from the start of the Periodo, so Ora 24 is the first hour
//! of the next calendar day. A Corsa has already refused an `inizio` that is not a
//! date, but `ombra interroga` reads it from a Giornale, and nobody has validated
//! that one: every function answers `None` for a Data that is not a date, and
//! `intervallo_iso` also for an offset that is not finite or lies beyond 24 hours.

use crate::dominio::Data;
use crate::lingua::Messaggi;
use crate::sole::giorni_dopo;

/// The calendar day an Ora falls in, and its hour of that day.
fn giorno_e_ora(inizio: Data, ora: u32) -> Option<(Data, u32)> {
    Some((giorni_dopo(inizio, ora / 24)?, ora % 24))
}

/// The calendar day of an Ora: Ora 24 is the day after `inizio`.
pub fn giorno_dell_ora(inizio: Data, ora: u32) -> Option<Data> {
    Some(giorno_e_ora(inizio, ora)?.0)
}

/// The sign, the hours and the minutes of an offset, rounded to the minute,
/// which is all ISO 8601 can hold. `None` for one that is not finite or lies
/// beyond 24 hours.
fn scostamento(fuso_ore: f64) -> Option<(char, i64, i64)> {
    if !fuso_ore.is_finite() || fuso_ore.abs() > 24.0 {
        return None;
    }
    let minuti = (fuso_ore * 60.0).round() as i64;
    let segno = if minuti < 0 { '-' } else { '+' };
    Some((segno, minuti.abs() / 60, minuti.abs() % 60))
}

/// `2026-06-21T12:00+01:00/PT1H`: the start with the offset, then the duration.
pub fn intervallo_iso(inizio: Data, ora: u32, fuso_ore: f64) -> Option<String> {
    let (segno, ore, minuti) = scostamento(fuso_ore)?;
    let (giorno, ora) = giorno_e_ora(inizio, ora)?;
    Some(format!(
        "{:04}-{:02}-{:02}T{ora:02}:00{segno}{ore:02}:{minuti:02}/PT1H",
        giorno.anno, giorno.mese, giorno.giorno,
    ))
}

/// `UTC+1`, `UTC+5:30`, `UTC-3`: the offset as a view declares it, with the
/// minutes only when there are some.
pub fn fuso_utc(fuso_ore: f64) -> Option<String> {
    let (segno, ore, minuti) = scostamento(fuso_ore)?;
    Some(if minuti == 0 {
        format!("UTC{segno}{ore}")
    } else {
        format!("UTC{segno}{ore}:{minuti:02}")
    })
}

/// The day column and the hour column of a view: ("21 giu", "12–13").
pub fn vista(inizio: Data, ora: u32, m: &Messaggi) -> Option<(String, String)> {
    let (giorno, ora) = giorno_e_ora(inizio, ora)?;
    let mese = m.mesi_brevi.get(giorno.mese.checked_sub(1)? as usize)?;
    Some((
        format!("{} {mese}", giorno.giorno),
        format!("{ora}–{}", ora + 1),
    ))
}
