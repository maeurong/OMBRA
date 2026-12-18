//! The thermal state one Ora hands to the next: its initial value for an hourly
//! Periodo, and the day/night rule applied after each step.
//!
//! The rasters and `timeadd` of the state arrive from the step itself, in
//! `UscitaDellOra::stato` (`src/motore.rs`), as upstream copies them
//! (`solweig@41840b7 pysrc/solweig/computation.py:707-721`). This module ports
//! only what follows (`:723-727`).

use crate::derivazione::Raster;
use crate::motore::StatoTermico;

/// Upstream's initial state for an hourly Periodo: `timestep_dec` is 1/24, the
/// value the series assigns after `ThermalState.initial`.
///
/// Upstream's `initial` leaves `timestep_dec` at 0.0
/// (`solweig@41840b7 pysrc/solweig/models/state.py:61-83`); the series then sets
/// it from the spacing of the records, 3600 / 86400 = 1/24 for hourly ones
/// (`pysrc/solweig/timeseries.py:463-469`; 1/24 as the fallback for fewer than
/// two records, `:470-471`; assigned at `:587-588`).
/// `firstdaytime` is 1 and `timeadd` and the six rasters are 0.
///
/// `umep-solweig` sets `firstdaytime` and `timeadd` the same way, and
/// `timestep_dec` to 0 for a one-record series or `dectime[1] - dectime[0]`
/// otherwise, which is 1/24 for an hourly series too
/// (`umep-solweig@ff5bc5c src/umep_solweig/functions/SOLWEIGpython/Solweig_run.py:620-626`).
/// The other fallback, 1/24 for a one-record series, is `solweig`'s alone
/// (`timeseries.py:470-471`).
#[must_use]
pub fn iniziale(forma: (usize, usize)) -> StatoTermico {
    let zeri = || Raster::zeros(forma);
    StatoTermico {
        firstdaytime: 1,
        timeadd: 0.0,
        timestep_dec: (1.0_f64 / 24.0) as f32,
        tgmap1: zeri(),
        tgmap1_e: zeri(),
        tgmap1_s: zeri(),
        tgmap1_w: zeri(),
        tgmap1_n: zeri(),
        tgout1: zeri(),
    }
}

/// The state after the step, with the sun's altitude at the centre of the Ora.
///
/// By day (altitude above 0) `firstdaytime` goes to 0; at night (at or below 0)
/// it goes back to 1 and `timeadd` to 0. Rasters and `timestep_dec` are untouched.
/// A NaN altitude is night, as upstream where `NaN > 0` is false.
///
/// Upstream: `if weather.is_daytime: state.firstdaytime = 0.0`, else
/// `firstdaytime = 1.0` and `timeadd = 0.0`
/// (`solweig@41840b7 pysrc/solweig/computation.py:723-727`), with `is_daytime`
/// being `sun_altitude > 0` (`pysrc/solweig/models/weather.py:290-292`).
/// `umep-solweig` does the same: day sets `firstdaytime = 0`
/// (`umep-solweig@ff5bc5c src/umep_solweig/functions/SOLWEIGpython/Solweig_2026a_calc_forprocessing.py:579`),
/// night sets `timeadd = 0` and `firstdaytime = 1` (`:701-702`).
#[must_use]
pub fn dopo_il_passo(mut stato: StatoTermico, altezza_al_centro_gradi: f64) -> StatoTermico {
    if altezza_al_centro_gradi > 0.0 {
        stato.firstdaytime = 0;
    } else {
        stato.firstdaytime = 1;
        stato.timeadd = 0.0;
    }
    stato
}
