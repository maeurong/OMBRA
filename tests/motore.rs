//! The Motore and the sun that drives it. Degenerate inputs first: each test
//! below fails if the defence it names is removed from `src/motore.rs` or
//! `src/sole.rs`.
//!
//! Row 0 of every raster is the northernmost. The azimuth the Motore takes is
//! degrees clockwise from the `y` axis of the Griglia; the one `posizione` gives
//! is from true north.

mod comune;

use ombra::derivazione::{
    trasmissivita_lungo_il_raggio, trasmissivita_verso_il_cielo, ChiomeRiunite, Raster, Stagione,
    StratoDiChioma, TRASMISSIVITA_CON_FOGLIE, TRASMISSIVITA_SENZA_FOGLIE,
};
use ombra::dominio::{Data, Postura};
use ombra::lingua::{INGLESE, ITALIANO};
use ombra::motore::{
    self, muri, ombre, ombre_per_strato, sky_view_factor, versione, HumanScalars,
    IngressiDelloScenario, MotoreError, Muri, PassataDelCielo, PassoDelloScenario,
    ProprietaDelSuolo, RasterDelPasso, SkyViewFactor, StatoTermico, WeatherScalars,
    ALTEZZA_MINIMA_GRADI, SOGLIA_DEL_MURO_M,
};
use ombra::sole::{posizione, PosizioneSolare};

/// Bastia Umbra, the reference case: the coordinates read from the model, not
/// the ones of the weather station.
const LATITUDINE: f64 = 43.07;
const LONGITUDINE: f64 = 12.56;
/// +1 all year, daylight saving included, and that is not an oversight: an EPW
/// file carries its hours in local standard time and never shifts them, so the
/// clock these tests read is the clock the weather data is written against. A
/// July hour here is one hour behind the wall clock an Italian would read, and
/// that is the correct reading of the measurement.
const FUSO: f64 = 1.0;
/// The weather station's, as a Corsa takes it from the EPW.
const QUOTA: f64 = 213.0;

fn luglio() -> Data {
    Data {
        anno: 2026,
        mese: 7,
        giorno: 15,
    }
}

fn sole_a(altezza_gradi: f64, azimut_gradi: f64) -> PosizioneSolare {
    PosizioneSolare {
        altezza_gradi,
        azimut_gradi,
    }
}

/// The highest the sun gets in the day, and the local hour it gets there.
fn culminazione(data: Data) -> (f64, PosizioneSolare) {
    (0..1440)
        .map(|minuto| {
            let ora = minuto as f64 / 60.0;
            (
                ora,
                posizione(data, ora, FUSO, LATITUDINE, LONGITUDINE, QUOTA).unwrap(),
            )
        })
        .fold(
            (0.0, sole_a(f64::NEG_INFINITY, 0.0)),
            |migliore, corrente| {
                if corrente.1.altezza_gradi > migliore.1.altezza_gradi {
                    corrente
                } else {
                    migliore
                }
            },
        )
}

#[test]
fn a_mezzogiorno_solare_di_luglio_il_sole_e_alto_e_a_sud() {
    let (_, culmine) = culminazione(luglio());
    // 90 - 43.07 + 21.4 degrees of declination in mid-July.
    assert!(
        (culmine.altezza_gradi - 68.3).abs() < 1.0,
        "altezza al culmine: {}",
        culmine.altezza_gradi
    );
    assert!(
        (culmine.azimut_gradi - 180.0).abs() < 1.0,
        "azimut al culmine: {}",
        culmine.azimut_gradi
    );
}

#[test]
fn a_un_ora_dell_orologio_fissa_il_sole_sta_dove_deve() {
    // The one assertion in this file tied to the clock rather than to the shape
    // of the day. Everything that scans for a culmination is blind to a time
    // error by construction: shift the clock and the culmination moves with it.
    // 170.10 degrees is where the sun is over Bastia Umbra at 12:00 of the local
    // solar clock on 15 July, at 68.17 of elevation (upstream's SPA). Move the
    // clock by the six minutes of the equation of time and it reads 173.84,
    // drop the longitude and it reads 142.29, get the offset wrong by an hour
    // and it reads 137.83: half a degree of tolerance refuses all three. All
    // five numbers measured on the port.
    let mezzogiorno = posizione(luglio(), 12.0, FUSO, LATITUDINE, LONGITUDINE, QUOTA).unwrap();
    assert!(
        (mezzogiorno.azimut_gradi - 170.10).abs() < 0.5,
        "azimut alle 12:00: {}",
        mezzogiorno.azimut_gradi
    );
    assert!(
        (mezzogiorno.altezza_gradi - 68.17).abs() < 0.5,
        "altezza alle 12:00: {}",
        mezzogiorno.altezza_gradi
    );
}

#[test]
fn l_alba_e_il_tramonto_cadono_all_ora_giusta_dell_orologio() {
    // Sunrise at 04:45:33 and sunset at 19:45:30 of the local solar clock,
    // refraction included (upstream's SPA, measured on the port). The probes
    // sit 3.6 and 8.4 minutes either side of sunrise, 9.5 and 2.5 of sunset,
    // between -0.46 and 1.30 degrees. The sun climbs about ten degrees an
    // hour here, so the box below is two degrees tall: any time error worth the
    // name — a quarter of an hour of equation of time, fifty minutes of
    // longitude, a whole hour of offset — pushes the sun out of it.
    for (ora, atteso) in [(4.7, -2.0..0.0), (4.9, 0.0..2.0)] {
        let sole = posizione(luglio(), ora, FUSO, LATITUDINE, LONGITUDINE, QUOTA).unwrap();
        assert!(
            atteso.contains(&sole.altezza_gradi),
            "all'alba, alle {ora}, altezza {} fuori da {atteso:?}",
            sole.altezza_gradi
        );
    }
    for (ora, atteso) in [(19.6, 0.0..2.0), (19.8, -2.0..0.0)] {
        let sole = posizione(luglio(), ora, FUSO, LATITUDINE, LONGITUDINE, QUOTA).unwrap();
        assert!(
            atteso.contains(&sole.altezza_gradi),
            "al tramonto, alle {ora}, altezza {} fuori da {atteso:?}",
            sole.altezza_gradi
        );
    }
}

#[test]
fn il_sole_gira_da_est_a_ovest_passando_per_il_sud() {
    let (ora_del_culmine, _) = culminazione(luglio());
    let mattina = posizione(
        luglio(),
        ora_del_culmine - 3.0,
        FUSO,
        LATITUDINE,
        LONGITUDINE,
        QUOTA,
    )
    .unwrap();
    let sera = posizione(
        luglio(),
        ora_del_culmine + 3.0,
        FUSO,
        LATITUDINE,
        LONGITUDINE,
        QUOTA,
    )
    .unwrap();
    assert!(
        (60.0..180.0).contains(&mattina.azimut_gradi),
        "azimut del mattino: {}",
        mattina.azimut_gradi
    );
    assert!(
        (180.0..300.0).contains(&sera.azimut_gradi),
        "azimut della sera: {}",
        sera.azimut_gradi
    );
}

#[test]
fn un_ora_oltre_la_ventiquattresima_e_la_stessa_ora_del_giorno_dopo() {
    // A Corsa of forty-eight Ore asks for the sun of 30:30 and never rewrites
    // the date: the argument has to carry the day forward by itself.
    let domani = Data {
        giorno: 16,
        ..luglio()
    };
    let oltre = posizione(luglio(), 30.5, FUSO, LATITUDINE, LONGITUDINE, QUOTA).unwrap();
    let dopo = posizione(domani, 6.5, FUSO, LATITUDINE, LONGITUDINE, QUOTA).unwrap();
    assert!(
        (oltre.altezza_gradi - dopo.altezza_gradi).abs() < 1e-9
            && (oltre.azimut_gradi - dopo.azimut_gradi).abs() < 1e-9,
        "30:30 del 15 dà {oltre:?}, 06:30 del 16 dà {dopo:?}"
    );
}

#[test]
fn una_data_che_non_e_una_data_non_ha_posizione_solare() {
    let inesistente = Data {
        anno: 2026,
        mese: 2,
        giorno: 30,
    };
    assert!(posizione(inesistente, 12.0, FUSO, LATITUDINE, LONGITUDINE, QUOTA).is_none());
}

/// A flat domain at `quota`, with a 10 m tower at the centre.
fn torre(lato: usize, quota: f32) -> Raster {
    let mut dsm = Raster::from_elem((lato, lato), quota);
    dsm[[lato / 2, lato / 2]] = quota + 10.0;
    dsm
}

#[test]
fn il_sole_sotto_l_orizzonte_lascia_tutto_in_ombra() {
    // Ours, not the kernel's: below the horizon the kernel finds no obstruction
    // and reports every cell lit. That a place at night is not in the sun is a
    // modelling decision, and it is taken here.
    let illuminazione = ombre(&torre(11, 0.0), 1.0, sole_a(-10.0, 180.0), &[]);
    assert!(
        illuminazione.iter().all(|&v| v == 0.0),
        "una cella al sole di notte: {illuminazione}"
    );
}

#[test]
fn un_dominio_piatto_col_sole_alto_e_tutto_al_sole() {
    let piatto = Raster::zeros((21, 21));
    let illuminazione = ombre(&piatto, 1.0, sole_a(60.0, 180.0), &[]);
    assert!(
        illuminazione.iter().all(|&v| v > 0.99),
        "ombra dal nulla su un dominio piatto: {illuminazione}"
    );
}

#[test]
fn la_torre_getta_la_sua_ombra_a_nord_col_sole_a_sud_a_quarantacinque_gradi() {
    let lato = 25;
    let c = lato / 2;
    let illuminazione = ombre(&torre(lato, 0.0), 1.0, sole_a(45.0, 180.0), &[]);

    // A 10 m tower with the sun at 45 degrees casts 10 m of shadow, and it falls
    // to the north because the sun is to the south.
    for distanza in 1..=9 {
        assert!(
            illuminazione[[c - distanza, c]] < 0.5,
            "a {distanza} m a nord la torre non fa ombra: {illuminazione}"
        );
    }
    assert!(
        illuminazione[[c - 11, c]] > 0.5,
        "l'ombra arriva a 11 m a nord, piu' lunga della torre: {illuminazione}"
    );
    assert!(
        illuminazione[[c + 1, c]] > 0.5,
        "ombra a sud, dalla parte del sole: {illuminazione}"
    );
    assert!(
        illuminazione[[c, c - 1]] > 0.5,
        "ombra a ovest, di traverso al sole: {illuminazione}"
    );
}

#[test]
fn il_sole_all_alba_non_fa_panico_ne_ombre_infinite() {
    let lato = 21;
    let c = lato / 2;
    // Just above the threshold, where the shadow of a 10 m tower is some 285 m
    // and runs off a 21 m domain: the longest march the Motore ever takes.
    let illuminazione = ombre(
        &torre(lato, 0.0),
        1.0,
        sole_a(ALTEZZA_MINIMA_GRADI + 0.01, 90.0),
        &[],
    );
    assert!(
        illuminazione
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
        "illuminazione fuori scala all'alba: {illuminazione}"
    );
    // A domain entirely in shadow would satisfy the range too, and it is the
    // wrong answer: with the sun in the east the cells east of the tower see it.
    assert!(
        illuminazione[[c, lato - 1]] > 0.5,
        "all'alba il bordo est, lontano dalla torre, non e' al sole: {illuminazione}"
    );
    assert!(
        illuminazione[[0, 0]] > 0.5,
        "all'alba l'angolo nord-ovest, che nessuna ombra raggiunge, e' spento: {illuminazione}"
    );
}

#[test]
fn il_terreno_a_quota_costante_da_le_stesse_ombre_del_terreno_a_zero() {
    // What the kernel is owed is the relief, max minus min, not the maximum:
    // the height the ray must climb to clear every obstacle. Feed it the
    // maximum and a domain sitting below the datum stops casting shadows at all.
    let riferimento = ombre(&torre(21, 0.0), 1.0, sole_a(45.0, 180.0), &[]);
    for quota in [100.0, -100.0] {
        let sollevato = ombre(&torre(21, quota), 1.0, sole_a(45.0, 180.0), &[]);
        assert_eq!(
            sollevato, riferimento,
            "a quota {quota} le ombre cambiano: {sollevato}"
        );
    }
}

#[test]
fn una_griglia_di_una_cella_funziona() {
    let illuminazione = ombre(&Raster::zeros((1, 1)), 1.0, sole_a(45.0, 180.0), &[]);
    assert_eq!(illuminazione.dim(), (1, 1));
    assert!(illuminazione[[0, 0]] > 0.5);
}

#[test]
fn la_versione_riporta_il_commit_vendorato() {
    let v = versione();
    assert_eq!(v.commit, "41840b74cd7c003f88dbde0c30fff736cb51bd5d");
    assert_eq!(v.data_presa, "2026-11-11");
}

#[test]
fn alla_soglia_di_altezza_e_tutto_in_ombra_e_appena_sopra_no() {
    // The threshold is a modelling decision, so it is the threshold and not the
    // horizon that has to be exact: at the declared elevation the domain is
    // shaded, and the smallest step above it starts computing again.
    let alla_soglia = ombre(
        &torre(11, 0.0),
        1.0,
        sole_a(ALTEZZA_MINIMA_GRADI, 180.0),
        &[],
    );
    assert!(
        alla_soglia.iter().all(|&v| v == 0.0),
        "alla soglia di {ALTEZZA_MINIMA_GRADI} gradi una cella e' al sole: {alla_soglia}"
    );

    let appena_sopra = ombre(
        &torre(11, 0.0),
        1.0,
        sole_a(ALTEZZA_MINIMA_GRADI + 0.001, 180.0),
        &[],
    );
    assert!(
        appena_sopra.iter().any(|&v| v > 0.5),
        "appena sopra la soglia il Motore non calcola piu' niente: {appena_sopra}"
    );
}

#[test]
fn col_passo_di_due_metri_l_ombra_della_torre_e_lunga_cinque_celle() {
    // The same 10 m tower and the same 45 degrees as above, on a coarser grid:
    // 10 m of shadow is five cells here and ten there. Every other call in this
    // file passes a step of 1.0, where a step ignored and a step of one metre
    // give the same picture.
    let lato = 25;
    let c = lato / 2;
    let illuminazione = ombre(&torre(lato, 0.0), 2.0, sole_a(45.0, 180.0), &[]);

    for distanza in 1..=4 {
        assert!(
            illuminazione[[c - distanza, c]] < 0.5,
            "a {} m a nord la torre non fa ombra: {illuminazione}",
            distanza * 2
        );
    }
    assert!(
        illuminazione[[c - 6, c]] > 0.5,
        "l'ombra arriva a 12 m a nord, piu' lunga della torre: {illuminazione}"
    );
}

/// A canopy layer with one canopy on the centre cell of a `lato` x `lato`
/// domain: top at `chioma` metres, trunk zone up to half of it.
fn chioma_al_centro(
    nome: &'static str,
    trasmissivita: f32,
    lato: usize,
    chioma: f32,
) -> StratoDiChioma {
    let mut chiome = Raster::from_elem((lato, lato), f32::NAN);
    let mut zona_tronco = Raster::from_elem((lato, lato), f32::NAN);
    chiome[[lato / 2, lato / 2]] = chioma;
    zona_tronco[[lato / 2, lato / 2]] = chioma / 2.0;
    StratoDiChioma {
        nome,
        trasmissivita,
        chiome,
        zona_tronco,
    }
}

fn minimo(illuminazione: &Raster) -> f32 {
    illuminazione.iter().copied().fold(f32::INFINITY, f32::min)
}

#[test]
fn una_chioma_lascia_passare_la_sua_trasmissivita_e_non_spegne_la_cella() {
    let lato = 25;
    let c = lato / 2;
    let piatto = Raster::zeros((lato, lato));
    let strati = [chioma_al_centro(
        "chiome",
        TRASMISSIVITA_CON_FOGLIE,
        lato,
        10.0,
    )];
    let illuminazione = ombre(&piatto, 1.0, sole_a(45.0, 180.0), &strati);

    // A canopy is not a wall: the darkest cell of a domain with no building in
    // it is the transmissivity, never zero. Getting a zero here would mean the
    // canopy had been treated as opaque.
    // `1 - (1 - 0) * (1 - 0.03)` in f32 lands a few ulp short of 0.03, so the
    // comparison is on the tolerance and not on the bit pattern.
    assert!(
        (minimo(&illuminazione) - TRASMISSIVITA_CON_FOGLIE).abs() < 1e-6,
        "una chioma ha spento una cella invece di ombreggiarla: minimo {}",
        minimo(&illuminazione)
    );
    // The shade falls to the north, between the shadow of the trunk top and the
    // shadow of the canopy top: sun at 45 degrees, canopy at 10 m, trunk at 5.
    assert!(
        (c - 9..c - 5).any(|riga| illuminazione[[riga, c]] < 1.0),
        "nessuna ombra di chioma fra 5 e 9 m a nord: {illuminazione}"
    );
    assert_eq!(
        illuminazione[[c + 3, c]],
        1.0,
        "ombra a sud, dalla parte del sole: {illuminazione}"
    );
}

#[test]
fn due_strati_sulla_stessa_cella_moltiplicano_le_trasmissivita() {
    // What a beam crossing two canopies does. It is also the reason the layers
    // exist: the Motore says a cell is in the shade of a canopy, never of which
    // canopy, so two transmissivities need two marches.
    let lato = 25;
    let piatto = Raster::zeros((lato, lato));
    let strati = [
        chioma_al_centro("chiome", TRASMISSIVITA_CON_FOGLIE, lato, 10.0),
        chioma_al_centro("chiome spoglie", TRASMISSIVITA_SENZA_FOGLIE, lato, 10.0),
    ];
    let illuminazione = ombre(&piatto, 1.0, sole_a(45.0, 180.0), &strati);
    let atteso = TRASMISSIVITA_CON_FOGLIE * TRASMISSIVITA_SENZA_FOGLIE;
    assert!(
        (minimo(&illuminazione) - atteso).abs() < 1e-7,
        "due strati non si moltiplicano: minimo {}, atteso {atteso}",
        minimo(&illuminazione)
    );
}

#[test]
fn una_chioma_nell_ombra_di_un_edificio_non_la_schiarisce() {
    // The building is opaque and the canopy is not, but a canopy cannot put
    // light back where a wall has taken it away.
    let lato = 25;
    let c = lato / 2;
    let mut strati = [chioma_al_centro(
        "chiome",
        TRASMISSIVITA_CON_FOGLIE,
        lato,
        8.0,
    )];
    // Move the canopy three cells north of the tower, inside its shadow.
    strati[0].chiome = Raster::from_elem((lato, lato), f32::NAN);
    strati[0].zona_tronco = Raster::from_elem((lato, lato), f32::NAN);
    strati[0].chiome[[c - 3, c]] = 8.0;
    strati[0].zona_tronco[[c - 3, c]] = 4.0;

    let illuminazione = ombre(&torre(lato, 0.0), 1.0, sole_a(45.0, 180.0), &strati);
    for distanza in 1..=9 {
        assert_eq!(
            illuminazione[[c - distanza, c]],
            0.0,
            "a {distanza} m a nord l'ombra della torre non è più nera: {illuminazione}"
        );
    }
}

#[test]
fn uno_strato_senza_chiome_non_cambia_niente() {
    // The Derivazione does not build an empty layer, and this says what would
    // happen if it did: nothing. It is the guard that keeps the vegetation path
    // from moving a result on a Scenario with no trees.
    let lato = 21;
    let piatto = torre(lato, 0.0);
    let vuoto = StratoDiChioma {
        nome: "chiome",
        trasmissivita: TRASMISSIVITA_CON_FOGLIE,
        chiome: Raster::from_elem((lato, lato), f32::NAN),
        zona_tronco: Raster::from_elem((lato, lato), f32::NAN),
    };
    assert_eq!(
        ombre(&piatto, 1.0, sole_a(45.0, 180.0), &[vuoto]),
        ombre(&piatto, 1.0, sole_a(45.0, 180.0), &[])
    );
}

#[test]
fn di_notte_nemmeno_una_chioma_illumina() {
    let lato = 11;
    let strati = [chioma_al_centro(
        "chiome",
        TRASMISSIVITA_CON_FOGLIE,
        lato,
        10.0,
    )];
    let illuminazione = ombre(&torre(lato, 0.0), 1.0, sole_a(-10.0, 180.0), &strati);
    assert!(
        illuminazione.iter().all(|&v| v == 0.0),
        "una cella al sole di notte: {illuminazione}"
    );
}

#[test]
fn nel_caso_di_riferimento_i_due_scenari_non_danno_piu_la_stessa_ombra() {
    // The defect this whole layer exists to close. With the vegetation outside
    // the shadow calculation, a Scenario of 616 trees and one of 846 gave fields
    // identical to the last digit — and two identical results read as "the
    // planting does nothing", which is a claim the model was not entitled to
    // make. The 846 are the interventions as they were until 2026-12-27.
    let progetto = ombra::progetto::leggi("casi/bastia/progetto").unwrap();
    let sole = sole_a(45.0, 180.0);
    let campo = |nome: &str, periodo: &ombra::dominio::Periodo| {
        let scenario = progetto
            .scenari
            .iter()
            .find(|s| s.nome == nome)
            .expect("il caso di riferimento porta questo Scenario");
        let raster = ombra::derivazione::deriva(&progetto.griglia, scenario, periodo).unwrap();
        ombre(
            &raster.modello_di_superficie,
            progetto.griglia.passo_m,
            sole,
            &raster.strati_di_chioma,
        )
    };
    let sole_totale = |r: &Raster| r.iter().map(|&v| f64::from(v)).sum::<f64>();

    assert_eq!(progetto.periodi.len(), 2, "estate e inverno");
    for periodo in &progetto.periodi {
        let fatto = campo("stato-di-fatto", periodo);
        let interventi = campo("interventi", periodo);
        assert_ne!(
            fatto, interventi,
            "nel Periodo «{}» i due Scenari danno la stessa ombra: gli alberi non stanno \
             entrando nel calcolo",
            periodo.nome
        );
        // 859 trees against 616: the planted Scenario is the darker one.
        assert!(
            sole_totale(&interventi) < sole_totale(&fatto),
            "nel Periodo «{}» lo Scenario con più alberi prende più sole: {} contro {}",
            periodo.nome,
            sole_totale(&interventi),
            sole_totale(&fatto)
        );
    }
}

// --- Sky view factor -------------------------------------------------------
//
// The fraction of the sky hemisphere a cell can see. Unlike a shadow it does
// not depend on the sun, so it is a property of the Scenario and not of the
// hour, and it is the first quantity of the radiative chain OMBRA can report
// on its own.

fn cielo(dsm: &Raster, strati: &[StratoDiChioma]) -> SkyViewFactor {
    sky_view_factor(dsm, 1.0, strati).expect("il sky view factor del dominio di prova")
}

fn media(campo: &Raster) -> f64 {
    campo.iter().map(|&v| f64::from(v)).sum::<f64>() / campo.len() as f64
}

#[test]
fn un_dominio_piatto_vede_tutto_il_cielo() {
    let visibile = cielo(&Raster::zeros((21, 21)), &[]);
    assert!(
        visibile.senza_chiome.iter().all(|&v| v > 0.99),
        "cielo tolto dal nulla su un dominio piatto: {}",
        visibile.senza_chiome
    );
    // The defence this test exists for: with no vegetation the kernel leaves
    // its `svf_veg` at the zero it was allocated with — it never runs the pass
    // that fills it — and the published combination `svf - (1 - svf_veg) * (1 -
    // psi)` would then subtract a whole hemisphere that no tree is blocking.
    // Without a Strato di chioma the two fields have to be the same field.
    assert_eq!(
        visibile.con_le_chiome, visibile.senza_chiome,
        "senza chiome i due campi devono coincidere"
    );
}

#[test]
fn una_torre_toglie_cielo_alle_celle_ai_suoi_piedi() {
    let lato = 21;
    let c = lato / 2;
    let visibile = cielo(&torre(lato, 0.0), &[]);
    assert!(
        visibile.senza_chiome[[c, c + 1]] < visibile.senza_chiome[[0, 0]] - 0.05,
        "la cella ai piedi della torre vede quanto l'angolo: {} contro {}",
        visibile.senza_chiome[[c, c + 1]],
        visibile.senza_chiome[[0, 0]]
    );
}

#[test]
fn il_cielo_visibile_non_esce_dall_intervallo() {
    let lato = 21;
    let strati = [chioma_al_centro(
        "chiome",
        TRASMISSIVITA_CON_FOGLIE,
        lato,
        10.0,
    )];
    let visibile = cielo(&torre(lato, 0.0), &strati);
    for campo in [&visibile.senza_chiome, &visibile.con_le_chiome] {
        assert!(
            campo.iter().all(|&v| (0.0..=1.0).contains(&v)),
            "un sky view factor fuori da [0, 1]: {campo}"
        );
    }
}

#[test]
fn una_chioma_non_cambia_il_cielo_degli_edifici() {
    // The two fields answer two questions, and mixing them would make the
    // vegetation look like masonry. Buildings and terrain are what
    // `senza_chiome` counts, and a tree is neither.
    let lato = 21;
    let dsm = torre(lato, 0.0);
    let strati = [chioma_al_centro(
        "chiome",
        TRASMISSIVITA_CON_FOGLIE,
        lato,
        10.0,
    )];
    assert_eq!(
        cielo(&dsm, &strati).senza_chiome,
        cielo(&dsm, &[]).senza_chiome,
        "una chioma ha cambiato il cielo che gli edifici lasciano"
    );
}

/// A canopy layer with a square crown of side `2 * raggio + 1` at the centre.
///
/// A crown of one cell is not a tree: the kernel shades the ring where the ray
/// crosses the shell between the trunk top and the canopy top, so a single cell
/// takes no sky from itself and none from its neighbour either. Every test that
/// wants a canopy to take away sky needs a crown wide enough to cover itself.
fn bosco(
    nome: &'static str,
    trasmissivita: f32,
    lato: usize,
    raggio: usize,
    chioma: f32,
) -> StratoDiChioma {
    let c = lato / 2;
    let mut chiome = Raster::from_elem((lato, lato), f32::NAN);
    let mut zona_tronco = Raster::from_elem((lato, lato), f32::NAN);
    for riga in c - raggio..=c + raggio {
        for colonna in c - raggio..=c + raggio {
            chiome[[riga, colonna]] = chioma;
            zona_tronco[[riga, colonna]] = chioma / 2.0;
        }
    }
    StratoDiChioma {
        nome,
        trasmissivita,
        chiome,
        zona_tronco,
    }
}

#[test]
fn una_chioma_ombreggia_a_corona_e_non_sopra_di_se() {
    // The reference implementation's vegetation shadow is a shell, not a solid:
    // a cell is in canopy shade where the ray crosses the crown between the
    // trunk top and the canopy top, and passes freely under the trunk top. A
    // cell directly beneath an isolated crown therefore loses no sky at all,
    // and neither does the cell beside it — the ring starts further out.
    //
    // This is upstream's geometry and not a defect to repair. It is pinned here
    // because it looks like one: the obvious reading of "there is a tree over
    // this cell" is that the cell sees less sky, and on a real crown, which
    // covers many cells, it does. On one cell it does not, and a future reader
    // who finds a zero there needs to know it was measured and expected.
    let lato = 21;
    let c = lato / 2;
    let strati = [chioma_al_centro(
        "chiome",
        TRASMISSIVITA_CON_FOGLIE,
        lato,
        10.0,
    )];
    let visibile = cielo(&Raster::zeros((lato, lato)), &strati);
    let detrazione =
        |d: usize| visibile.senza_chiome[[c, c + d]] - visibile.con_le_chiome[[c, c + d]];
    // The patch weights sum to one to within a few ulp of f32, so "took away
    // nothing" is a tolerance and not a bit pattern.
    assert!(
        detrazione(0) < 1e-6,
        "una chioma isolata si toglie il cielo da sola: {}",
        detrazione(0)
    );
    assert!(
        detrazione(1) < 1e-6,
        "la corona comincia gia' alla cella accanto: {}",
        detrazione(1)
    );
    assert!(
        detrazione(3) > 0.01,
        "la corona non toglie cielo a tre celle: {}",
        detrazione(3)
    );
}

#[test]
fn una_chioma_toglie_cielo_in_proporzione_a_quanto_non_lascia_passare() {
    // `svfbuveg = svf - (1 - svf_veg) * (1 - psi)` is upstream's own formula,
    // and the term it subtracts is linear in `1 - psi`. The same crown with two
    // transmissivities therefore has to take away sky in the ratio of the two
    // opacities — which is what tells a canopy apart from a wall, and a
    // deciduous winter apart from a deciduous summer.
    let lato = 21;
    let c = lato / 2;
    let piatto = Raster::zeros((lato, lato));
    let sotto = |trasmissivita| {
        let visibile = cielo(&piatto, &[bosco("chiome", trasmissivita, lato, 2, 10.0)]);
        f64::from(visibile.senza_chiome[[c, c]] - visibile.con_le_chiome[[c, c]])
    };

    let con_foglie = sotto(TRASMISSIVITA_CON_FOGLIE);
    let senza_foglie = sotto(TRASMISSIVITA_SENZA_FOGLIE);
    assert!(
        con_foglie > 0.05,
        "una chioma sopra la testa non toglie cielo: {con_foglie}"
    );
    let atteso =
        (1.0 - f64::from(TRASMISSIVITA_SENZA_FOGLIE)) / (1.0 - f64::from(TRASMISSIVITA_CON_FOGLIE));
    assert!(
        (senza_foglie / con_foglie - atteso).abs() < 1e-3,
        "il rapporto fra le due detrazioni e' {}, atteso {atteso}",
        senza_foglie / con_foglie
    );
}

#[test]
fn un_secondo_strato_toglie_altro_cielo_e_non_ne_restituisce() {
    // A Periodo invernale carries two layers, evergreen and leafless, and each
    // has to be counted: a second layer that changed nothing would mean the
    // deciduous trees had quietly left the calculation, and one that gave sky
    // back would mean the deductions were being combined the wrong way round.
    let lato = 21;
    let piatto = Raster::zeros((lato, lato));
    let primo = bosco("chiome", TRASMISSIVITA_CON_FOGLIE, lato, 2, 10.0);

    let mut secondo = bosco("spogliate", TRASMISSIVITA_SENZA_FOGLIE, lato, 2, 10.0);
    // Displaced to the north-west corner, so the two crowns do not overlap and
    // the second layer's deduction is its own.
    let mut chiome = Raster::from_elem((lato, lato), f32::NAN);
    let mut zona_tronco = Raster::from_elem((lato, lato), f32::NAN);
    for riga in 1..6 {
        for colonna in 1..6 {
            chiome[[riga, colonna]] = 10.0;
            zona_tronco[[riga, colonna]] = 5.0;
        }
    }
    secondo.chiome = chiome;
    secondo.zona_tronco = zona_tronco;

    let uno = cielo(&piatto, std::slice::from_ref(&primo));
    let due = cielo(&piatto, &[primo, secondo]);
    // With two layers the deduction is rebuilt from three fields, each a sum
    // of patch weights in f32: where the second layer takes nothing the two
    // answers agree to rounding, not to the bit.
    assert!(
        due.con_le_chiome
            .iter()
            .zip(uno.con_le_chiome.iter())
            .all(|(&d, &u)| d <= u + 1e-6),
        "un secondo strato ha restituito cielo invece di toglierne"
    );
    assert!(
        due.con_le_chiome[[3, 3]] < uno.con_le_chiome[[3, 3]] - 0.05,
        "il secondo strato non toglie cielo sotto di se': {} contro {}",
        due.con_le_chiome[[3, 3]],
        uno.con_le_chiome[[3, 3]]
    );
}

#[test]
fn nel_caso_di_riferimento_lo_scenario_piantumato_vede_meno_cielo() {
    let progetto = ombra::progetto::leggi("casi/bastia/progetto").unwrap();
    let periodo = &progetto.periodi[0];
    let campo = |nome: &str| {
        let scenario = progetto
            .scenari
            .iter()
            .find(|s| s.nome == nome)
            .expect("il caso di riferimento porta questo Scenario");
        let raster = ombra::derivazione::deriva(&progetto.griglia, scenario, periodo).unwrap();
        sky_view_factor(
            &raster.modello_di_superficie,
            progetto.griglia.passo_m,
            &raster.strati_di_chioma,
        )
        .unwrap()
    };
    let fatto = campo("stato-di-fatto");
    let interventi = campo("interventi");
    assert_eq!(
        media(&fatto.senza_chiome),
        media(&interventi.senza_chiome),
        "i due Scenari hanno gli stessi edifici: il cielo che lasciano è lo stesso"
    );
    assert!(
        media(&interventi.con_le_chiome) < media(&fatto.con_le_chiome),
        "lo Scenario con più alberi vede più cielo: {} contro {}",
        media(&interventi.con_le_chiome),
        media(&fatto.con_le_chiome)
    );
}

/// The bits of a field folded into one number, in row order: two fields that
/// fold to the same number are, for the purpose of a test, the same bits.
fn bit_ripiegati(campo: &Raster) -> u64 {
    campo.iter().fold(0u64, |h, v| {
        h.wrapping_mul(31).wrapping_add(u64::from(v.to_bits()))
    })
}

#[test]
#[cfg_attr(
    not(all(target_os = "macos", target_arch = "aarch64")),
    ignore = "valori catturati su aarch64-apple-darwin: il nucleo chiama sin, cos e tan della libm di sistema, e su un'altra piattaforma i bit possono differire senza che il calcolo sia cambiato. Forzato con --include-ignored fuori da lì, può fallire per questo soltanto"
)]
fn con_uno_strato_e_con_nessuno_i_bit_sono_quelli_della_0_2_0() {
    // ADR 0006 promises that one canopy layer, and none, compute what they
    // computed at 0.2.0: the third pass, over the Chiome riunite, is for two
    // layers only. The four numbers below were captured on
    // aarch64-apple-darwin from the code at commit `080ddf8`, which is 0.2.0
    // and has no such pass. The test runs on that platform alone: elsewhere
    // it is reported as ignored, never as passed. If this fails after a
    // change to `sky_view_factor`, the single-layer arithmetic has moved, and
    // every summer Corsa already published has moved with it.
    let lato = 31;
    let mut dsm = torre(lato, 0.0);
    for riga in 4..9 {
        for colonna in 20..27 {
            dsm[[riga, colonna]] = 8.0;
        }
    }
    let strato = bosco("chiome", TRASMISSIVITA_CON_FOGLIE, lato, 3, 12.0);

    let nessuno = cielo(&dsm, &[]);
    let uno = cielo(&dsm, std::slice::from_ref(&strato));
    assert_eq!(
        [
            bit_ripiegati(&nessuno.senza_chiome),
            bit_ripiegati(&nessuno.con_le_chiome),
            bit_ripiegati(&uno.senza_chiome),
            bit_ripiegati(&uno.con_le_chiome),
        ],
        [
            15_638_548_197_624_121_658,
            15_638_548_197_624_121_658,
            15_638_548_197_624_121_658,
            8_000_138_042_159_783_221,
        ],
        "i bit dello sky view factor con nessuno Strato o con uno solo non sono più quelli \
         della 0.2.0"
    );
}

// --- Two canopy layers and the Chiome riunite -------------------------------
//
// ADR 0006. The expected means with two layers are the measurements of
// `docs/ricerca/03-chiome-riunite.md`, table M3, row «differenza fra i tre
// campi», except for the interventions of the reference case, a Scenario that has
// changed since then. They all agree with a patch-by-patch count on the kernel's
// own bits to better than 1e-6. They were measured on aarch64-apple-darwin, and
// the tolerances leave room for a patch or two that another libm might flip.

#[test]
fn nel_caso_di_riferimento_il_cielo_con_le_chiome_ha_i_valori_misurati() {
    // The winter numbers are the ones a sum of the two layers' deductions
    // cannot give: it counts twice the sky both layers cover and lands on
    // 0.706417, row «somma per Strato» of the same table, and on 0.612350. The
    // summer ones have a single layer and must not have moved from 0.2.0:
    // they are what the code at commit `080ddf8` gives.
    //
    // The interventions were measured again on 2026-12-27, when the hedges and
    // the pool went where the report shows them. 0.473901 and 0.612350 are what
    // the code at `080ddf8` gives on the Scenario as it is now. 0.630705 is the
    // patch-by-patch count of M3, by a bench that on the Scenario as it was gives
    // the 0.607712 of the table. That bench takes the canopies and the kernel's
    // bits from the code under test, one layer at a time: its own are the patch
    // weights and the way the two layers combine.
    let progetto = ombra::progetto::leggi("casi/bastia/progetto").unwrap();
    let media_con_le_chiome = |nome: &str, stagione: Stagione| {
        let periodo = progetto
            .periodi
            .iter()
            .find(|periodo| Stagione::da_periodo(periodo) == stagione)
            .expect("il caso di riferimento porta un Periodo per stagione");
        let scenario = progetto
            .scenari
            .iter()
            .find(|s| s.nome == nome)
            .expect("il caso di riferimento porta questo Scenario");
        let raster = ombra::derivazione::deriva(&progetto.griglia, scenario, periodo).unwrap();
        let visibile = sky_view_factor(
            &raster.modello_di_superficie,
            progetto.griglia.passo_m,
            &raster.strati_di_chioma,
        )
        .unwrap();
        media(&visibile.con_le_chiome)
    };
    for (nome, stagione, atteso) in [
        ("stato-di-fatto", Stagione::SenzaFoglie, 0.710361),
        ("interventi", Stagione::SenzaFoglie, 0.630705),
        ("stato-di-fatto", Stagione::ConFoglie, 0.627570),
        ("interventi", Stagione::ConFoglie, 0.473901),
    ] {
        let misurato = media_con_le_chiome(nome, stagione);
        assert!(
            (misurato - atteso).abs() < 5e-5,
            "Scenario «{nome}», {stagione:?}: sky view factor medio con le chiome {misurato:.6}, \
             atteso {atteso}"
        );
    }
}

/// A canopy layer with one crown on rows 18..=22 and the given columns of the
/// 41 x 41 test domains of `docs/ricerca/03-chiome-riunite.md`.
fn blocco(
    nome: &'static str,
    trasmissivita: f32,
    colonne: std::ops::RangeInclusive<usize>,
    chioma: f32,
    tronco: f32,
) -> StratoDiChioma {
    let mut chiome = Raster::from_elem((41, 41), f32::NAN);
    let mut zona_tronco = Raster::from_elem((41, 41), f32::NAN);
    for riga in 18..=22 {
        for colonna in colonne.clone() {
            chiome[[riga, colonna]] = chioma;
            zona_tronco[[riga, colonna]] = tronco;
        }
    }
    StratoDiChioma {
        nome,
        trasmissivita,
        chiome,
        zona_tronco,
    }
}

#[test]
fn due_strati_staccati_non_contano_due_volte_il_cielo_che_coprono_entrambi() {
    // Grid «Sin»: an evergreen crown and a bare one, apart. No cell carries
    // both, and still 330 pairs of cell and patch have both crowns in the
    // way. Such a patch lets through the product of the two transmissivities,
    // and the sum of the two deductions takes it away twice.
    let piatto = Raster::zeros((41, 41));
    let sempreverde = blocco("chiome", TRASMISSIVITA_CON_FOGLIE, 12..=16, 10.0, 3.0);
    let spoglio = blocco(
        "chiome spoglie",
        TRASMISSIVITA_SENZA_FOGLIE,
        24..=28,
        10.0,
        3.0,
    );

    let solo_il_primo = cielo(&piatto, std::slice::from_ref(&sempreverde));
    let solo_il_secondo = cielo(&piatto, std::slice::from_ref(&spoglio));
    let due = cielo(&piatto, &[sempreverde, spoglio]);

    // What 0.2.0 computed, rebuilt from the two single-layer answers.
    let somma_per_strato = ndarray::Zip::from(&due.senza_chiome)
        .and(&solo_il_primo.con_le_chiome)
        .and(&solo_il_secondo.con_le_chiome)
        .map_collect(|&senza, &primo, &secondo| senza - (senza - primo) - (senza - secondo));

    let mut restituito_al_massimo = f32::NEG_INFINITY;
    for ((&con, &senza), &somma) in due
        .con_le_chiome
        .iter()
        .zip(&due.senza_chiome)
        .zip(&somma_per_strato)
    {
        // Never less sky than the double count leaves, to rounding: where no
        // patch has both crowns in the way the two agree. And less than the
        // buildings leave, because every cell of this grid sees both crowns.
        assert!(
            somma - 1e-6 <= con && con < senza,
            "sky view factor con le chiome {con} fuori da [{somma}, {senza})"
        );
        restituito_al_massimo = restituito_al_massimo.max(con - somma);
    }
    assert!(
        (media(&due.con_le_chiome) - 0.945348).abs() < 5e-5,
        "sky view factor medio con le chiome {:.6}, atteso 0.945348: la somma per Strato dà \
         0.944868",
        media(&due.con_le_chiome)
    );
    // How far the sum per layer sits below, where it is furthest. The table
    // gives 0.008214 as its largest distance from the patch-by-patch count,
    // which the new field matches to 1e-6. One patch flipped in that cell
    // moves this by a few thousandths, hence the loose tolerance: the sum
    // itself would read zero.
    assert!(
        (f64::from(restituito_al_massimo) - 0.008214).abs() < 4e-3,
        "la somma per Strato sta sotto di {restituito_al_massimo:.6} al massimo, atteso \
         0.008214"
    );
}

#[test]
fn tre_strati_sono_un_errore_e_non_un_approssimazione() {
    // The difference between three fields tells apart what two layers cover.
    // With a third it would need seven fields, and falling back to the sum
    // would put the double count back without saying so.
    let strati = [
        bosco("chiome", TRASMISSIVITA_CON_FOGLIE, 11, 1, 10.0),
        bosco("chiome spoglie", TRASMISSIVITA_SENZA_FOGLIE, 11, 1, 8.0),
        bosco("un terzo", TRASMISSIVITA_SENZA_FOGLIE, 11, 1, 6.0),
    ];
    let errore = sky_view_factor(&Raster::zeros((11, 11)), 1.0, &strati)
        .expect_err("tre Strati di chioma hanno dato uno sky view factor");
    assert_eq!(errore, MotoreError::TroppiStratiDiChioma { strati: 3 });
    assert!(
        errore.to_string().contains('3'),
        "l'errore non dice quanti Strati sono arrivati: {errore}"
    );
}

#[test]
fn dove_due_strati_condividono_delle_celle_nessuna_quota_di_volta_esce_negativa() {
    // Grid «Sov»: the two crowns overlap on fifteen cells, the bare one taller
    // and with a higher trunk zone. The Chiome riunite keep the tallest top
    // and the lowest trunk zone there. With the rule of one layer — the
    // taller canopy and its own trunk zone — their pass leaves open sky that
    // the evergreen layer covers, and a share of the sky comes out negative
    // in 312 cells (`docs/ricerca/03-chiome-riunite.md`, under table M3).
    let piatto = Raster::zeros((41, 41));
    let sempreverde = blocco("chiome", TRASMISSIVITA_CON_FOGLIE, 16..=20, 10.0, 3.0);
    let spoglio = blocco(
        "chiome spoglie",
        TRASMISSIVITA_SENZA_FOGLIE,
        18..=22,
        14.0,
        8.0,
    );
    let riunite = ChiomeRiunite::da_strati(&[sempreverde.clone(), spoglio.clone()])
        .expect("due Strati di chioma hanno delle Chiome riunite");
    // Opaque, so that its deduction is the sky the Chiome riunite cover.
    let opache = StratoDiChioma {
        nome: "chiome riunite",
        trasmissivita: 0.0,
        chiome: riunite.chiome,
        zona_tronco: riunite.zona_tronco,
    };

    // The sky one layer covers, read back from the public answer: what it
    // takes away, over how little it lets through.
    let volta_tolta = |strato: &StratoDiChioma| {
        let visibile = cielo(&piatto, std::slice::from_ref(strato));
        (&visibile.senza_chiome - &visibile.con_le_chiome) / (1.0 - strato.trasmissivita)
    };
    let del_primo = volta_tolta(&sempreverde);
    let del_secondo = volta_tolta(&spoglio);
    let delle_riunite = volta_tolta(&opache);
    for ((&a, &b), &u) in del_primo.iter().zip(&del_secondo).zip(&delle_riunite) {
        assert!(
            u - b >= -1e-5 && u - a >= -1e-5 && a + b - u >= -1e-5,
            "una quota di volta negativa: solo il primo {}, solo il secondo {}, entrambi {}",
            u - b,
            u - a,
            a + b - u
        );
    }

    let due = cielo(&piatto, &[sempreverde, spoglio]);
    assert!(
        (media(&due.con_le_chiome) - 0.956943).abs() < 5e-5,
        "sky view factor medio con le chiome {:.6}, atteso 0.956943",
        media(&due.con_le_chiome)
    );
}

/// Compile-time only: the fused timestep and the wall aspect are reachable from
/// a crate outside `vendor/`. `pub(crate)` would pass from inside the copy.
#[test]
fn la_copia_espone_cio_che_il_passo_chiede() {
    use solweig_vendorato::api::{
        compute_timestep_rust, precompute_gvf_geometry_cpu, ConfigScalars, GvfGeometryCache,
        HumanScalars, TimestepInputs, TimestepResultRaw, WeatherScalars, OUT_ALL,
    };
    use solweig_vendorato::wall_aspect::compute_wall_aspect_pure;

    let _ = compute_timestep_rust as fn(&TimestepInputs) -> Result<TimestepResultRaw, String>;
    let _ = precompute_gvf_geometry_cpu;
    let _ = compute_wall_aspect_pure;
    let _: u32 = OUT_ALL;
    let _: Option<(
        WeatherScalars,
        HumanScalars,
        ConfigScalars,
        GvfGeometryCache,
    )> = None;
}

// --- The fused timestep -----------------------------------------------------
//
// One Ora of the vendored step: shadows, ground and wall temperatures, view
// factors, radiation and Tmrt, on what the Derivazione and the sky pass hand
// over.

/// Everything a [`PassoDelloScenario`] borrows, owned, for a flat open domain
/// with no Edificio, no canopy and walls of zero height.
struct PianoAperto {
    dsm: Raster,
    costruite: Raster,
    muri: Muri,
    cielo: PassataDelCielo,
    svfalfa: Raster,
    suolo: ProprietaDelSuolo,
    verso_il_cielo: Raster,
}

fn piano_aperto(lato: usize) -> PianoAperto {
    let dsm = Raster::zeros((lato, lato));
    let cielo = motore::cielo(&dsm, 1.0, &[], false).expect("la passata del cielo di prova");
    PianoAperto {
        costruite: Raster::zeros((lato, lato)),
        muri: Muri {
            altezza: Raster::zeros((lato, lato)),
            orientamento_gradi: Raster::zeros((lato, lato)),
        },
        cielo,
        // arcsin(sqrt(1 - (svf + svf_veg - 1))) with both at 1, as upstream's
        // `pysrc/solweig/components/svf_resolution.py:98-100` computes it.
        svfalfa: Raster::zeros((lato, lato)),
        suolo: ProprietaDelSuolo {
            albedo: Raster::from_elem((lato, lato), 0.20),
            emissivita: Raster::from_elem((lato, lato), 0.95),
            tgk: Raster::from_elem((lato, lato), 0.37),
            tstart: Raster::from_elem((lato, lato), -3.41),
            tmaxlst: Raster::from_elem((lato, lato), 15.0),
        },
        verso_il_cielo: Raster::ones((lato, lato)),
        dsm,
    }
}

impl PianoAperto {
    fn ingressi(&self, anisotropo: bool) -> IngressiDelloScenario<'_> {
        IngressiDelloScenario {
            modello_di_superficie: &self.dsm,
            passo_m: 1.0,
            strati: &[],
            costruite: &self.costruite,
            muri: &self.muri,
            cielo: &self.cielo,
            svfalfa: &self.svfalfa,
            suolo: &self.suolo,
            trasmissivita_verso_il_cielo: &self.verso_il_cielo,
            persona: HumanScalars {
                height: 1.1,
                abs_k: 0.7,
                abs_l: 0.95,
                is_standing: true,
            },
            anisotropo,
        }
    }
}

fn mezzogiorno_estivo() -> WeatherScalars {
    WeatherScalars {
        sun_azimuth: 180.0,
        sun_altitude: 60.0,
        sun_zenith: 30.0,
        ta: 30.0,
        rh: 50.0,
        global_rad: 800.0,
        direct_rad: 700.0,
        diffuse_rad: 150.0,
        altmax: 66.0,
        clearness_index: 0.85,
        // A fraction of the day, `pysrc/solweig/computation.py:341` at the pin.
        dectime: 12.0 / 24.0,
        // Hours, as upstream's `daylen` returns sunrise
        // (`pysrc/solweig/physics/daylen.py:32`); the step divides by 24.
        snup: 5.5,
        rad_g0: 850.0,
        zen_deg: 30.0,
        is_daytime: true,
        jday: 196,
        patch_option: 2,
    }
}

/// Upstream's initial state, `pysrc/solweig/models/state.py:61-83`, except for
/// `timestep_dec`, which upstream sets to the step right after
/// (`pysrc/solweig/timeseries.py:587-588`): an hour here.
fn stato_iniziale(forma: (usize, usize)) -> StatoTermico {
    StatoTermico {
        firstdaytime: 1,
        timeadd: 0.0,
        timestep_dec: 1.0 / 24.0,
        tgmap1: Raster::zeros(forma),
        tgmap1_e: Raster::zeros(forma),
        tgmap1_s: Raster::zeros(forma),
        tgmap1_w: Raster::zeros(forma),
        tgmap1_n: Raster::zeros(forma),
        tgout1: Raster::zeros(forma),
    }
}

#[test]
fn il_passo_rifiuta_un_raster_di_forma_diversa() {
    let mut piano = piano_aperto(5);
    piano.svfalfa = Raster::zeros((4, 5));
    let Err(errore) = PassoDelloScenario::nuovo(piano.ingressi(false)) else {
        panic!("un svfalfa 4 x 5 su un modello di superficie 5 x 5 è stato accettato");
    };
    assert_eq!(
        errore,
        MotoreError::FormaDiversa {
            raster: RasterDelPasso::Svfalfa,
            trovata: (4, 5),
            attesa: (5, 5),
        }
    );
    assert!(
        errore.to_string().contains("svfalfa"),
        "il messaggio non nomina il raster sbagliato: {errore}"
    );
}

#[test]
fn la_forma_sbagliata_nomina_lo_strato() {
    let piano = piano_aperto(5);
    let mut strato = chioma_al_centro("chiome spoglie", TRASMISSIVITA_SENZA_FOGLIE, 5, 8.0);
    strato.chiome = Raster::from_elem((4, 5), f32::NAN);
    let strati = [strato];
    let mut ingressi = piano.ingressi(false);
    ingressi.strati = &strati;
    let Err(errore) = PassoDelloScenario::nuovo(ingressi) else {
        panic!("le chiome di forma sbagliata di uno Strato sono state accettate");
    };
    assert_eq!(
        errore,
        MotoreError::FormaDiversa {
            raster: RasterDelPasso::ChiomeDelloStrato("chiome spoglie"),
            trovata: (4, 5),
            attesa: (5, 5),
        }
    );
    for lingua in [&ITALIANO, &INGLESE] {
        let testo = errore.messaggio(lingua);
        assert!(
            testo.contains("chiome spoglie"),
            "manca il nome dello Strato: {testo}"
        );
    }
}

#[test]
fn l_ora_rifiuta_un_raggio_di_forma_diversa() {
    let piano = piano_aperto(5);
    let Ok(passo) = PassoDelloScenario::nuovo(piano.ingressi(false)) else {
        panic!("il passo sul piano aperto");
    };
    let stato = stato_iniziale((5, 5));
    // The second shape broadcasts against 5 x 5 without complaint inside the
    // copy: only a check of our own refuses it.
    for forma in [(5, 4), (1, 1)] {
        assert!(
            passo
                .ora(&mezzogiorno_estivo(), &Raster::ones(forma), &stato)
                .is_err(),
            "un raggio {forma:?} su un modello di superficie 5 x 5 è stato accettato"
        );
    }
}

#[test]
fn anisotropo_senza_matrici_si_ferma() {
    let piano = piano_aperto(5);
    assert!(piano.cielo.matrici.is_none());
    assert_eq!(
        PassoDelloScenario::nuovo(piano.ingressi(true)).err(),
        Some(MotoreError::AnisotropoSenzaMatrici),
        "il cielo anisotropo è partito senza le matrici d'ombra"
    );
}

#[test]
fn il_passo_su_un_piano_aperto_e_finito() {
    let piano = piano_aperto(8);
    let Ok(passo) = PassoDelloScenario::nuovo(piano.ingressi(false)) else {
        panic!("il passo sul piano aperto");
    };
    let meteo = mezzogiorno_estivo();
    let uscita = passo
        .ora(&meteo, &Raster::ones((8, 8)), &stato_iniziale((8, 8)))
        .expect("un'Ora di mezzogiorno estivo");

    for &tmrt in &uscita.temperatura_media_radiante {
        assert!(
            tmrt.is_finite() && tmrt > meteo.ta - 30.0 && tmrt < meteo.ta + 70.0,
            "Tmrt {tmrt} fuori da ogni plausibilità con Ta {}",
            meteo.ta
        );
    }
    assert!(
        uscita.illuminata.iter().all(|&v| v == 1.0),
        "una cella in ombra su un piano aperto a mezzogiorno"
    );
    assert!(
        uscita.k_giu.iter().all(|&v| v > 0.0),
        "una cella senza radiazione a onda corta col sole a 60 gradi"
    );
    for (nome, campo) in [
        ("k_su", &uscita.k_su),
        ("l_giu", &uscita.l_giu),
        ("l_su", &uscita.l_su),
        ("stato.tgmap1", &uscita.stato.tgmap1),
        ("stato.tgmap1_e", &uscita.stato.tgmap1_e),
        ("stato.tgmap1_s", &uscita.stato.tgmap1_s),
        ("stato.tgmap1_w", &uscita.stato.tgmap1_w),
        ("stato.tgmap1_n", &uscita.stato.tgmap1_n),
        ("stato.tgout1", &uscita.stato.tgout1),
    ] {
        assert!(
            campo.iter().all(|v| v.is_finite()),
            "{nome} ha una cella non finita su un piano aperto"
        );
    }
    assert_eq!(
        uscita.stato.firstdaytime, 1,
        "firstdaytime non passa invariato"
    );
    assert_eq!(uscita.stato.timestep_dec, 1.0 / 24.0);
}

#[test]
fn senza_chiome_il_passo_legge_i_campi_della_vegetazione() {
    // `compute_ldown` reads `svf_veg` and `svf_aveg` even with `use_veg` off
    // (`vendor/solweig/src/pipeline_radiation.rs:129-132`). Left at the zeros
    // the kernel allocates them with, the longwave from above changes; the
    // range of Tmrt in the test above is too wide to see it.
    let a_uno = piano_aperto(8);
    let mut a_zero = piano_aperto(8);
    let d = &mut a_zero.cielo.direzionali;
    for campo in [
        &mut d.svf_veg,
        &mut d.svf_veg_n,
        &mut d.svf_veg_e,
        &mut d.svf_veg_s,
        &mut d.svf_veg_w,
        &mut d.svf_aveg,
        &mut d.svf_aveg_n,
        &mut d.svf_aveg_e,
        &mut d.svf_aveg_s,
        &mut d.svf_aveg_w,
    ] {
        campo.fill(0.0);
    }
    let l_giu = |piano: &PianoAperto| {
        let Ok(passo) = PassoDelloScenario::nuovo(piano.ingressi(false)) else {
            panic!("il passo sul piano aperto");
        };
        passo
            .ora(
                &mezzogiorno_estivo(),
                &Raster::ones((8, 8)),
                &stato_iniziale((8, 8)),
            )
            .expect("un'Ora di mezzogiorno estivo")
            .l_giu
    };
    let scarto = (&l_giu(&a_uno) - &l_giu(&a_zero))
        .iter()
        .fold(0.0_f32, |massimo, v| massimo.max(v.abs()));
    // Measured 57.3 W/m2 on aarch64-apple-darwin.
    assert!(
        scarto > 10.0,
        "l_giu non cambia coi campi della vegetazione a zero invece che a uno: scarto {scarto} W/m2"
    );
}

#[test]
fn cielo_conserva_le_matrici_solo_se_chiesto() {
    let dsm = torre(7, 0.0);
    let strati = [bosco("prova", 0.3, 7, 1, 5.0)];
    assert!(motore::cielo(&dsm, 1.0, &strati, false)
        .expect("la passata senza matrici")
        .matrici
        .is_none());
    let matrici = motore::cielo(&dsm, 1.0, &strati, true)
        .expect("la passata con le matrici")
        .matrici
        .expect("le matrici chieste");
    // The 153 patches of option 2, one bit each: ceil(153 / 8) bytes.
    for matrice in [
        &matrici.edifici,
        &matrici.chiome,
        &matrici.chiome_davanti_agli_edifici,
    ] {
        assert_eq!(matrice.dim(), (7, 7, 20));
    }
}

#[test]
fn senza_chiome_i_campi_della_vegetazione_valgono_uno() {
    let passata = motore::cielo(&torre(7, 0.0), 1.0, &[], false).expect("la passata del cielo");
    let d = &passata.direzionali;
    for (nome, campo) in [
        ("svf_veg", &d.svf_veg),
        ("svf_veg_n", &d.svf_veg_n),
        ("svf_veg_e", &d.svf_veg_e),
        ("svf_veg_s", &d.svf_veg_s),
        ("svf_veg_w", &d.svf_veg_w),
        ("svf_aveg", &d.svf_aveg),
        ("svf_aveg_n", &d.svf_aveg_n),
        ("svf_aveg_e", &d.svf_aveg_e),
        ("svf_aveg_s", &d.svf_aveg_s),
        ("svf_aveg_w", &d.svf_aveg_w),
    ] {
        assert!(
            campo.iter().all(|&v| v == 1.0),
            "{nome} non vale uno ovunque senza chiome"
        );
    }
    assert!(passata.volta_coperta.iter().all(|&v| v == 0.0));
    assert!(passata.detrazione.iter().all(|&v| v == 0.0));
}

#[test]
fn con_uno_strato_la_detrazione_e_la_formula_di_monte() {
    let lato = 21;
    let strato = bosco("chiome", TRASMISSIVITA_CON_FOGLIE, lato, 2, 10.0);
    let passata = motore::cielo(
        &Raster::zeros((lato, lato)),
        1.0,
        std::slice::from_ref(&strato),
        false,
    )
    .expect("la passata del cielo");
    let svf_veg = &passata.direzionali.svf_veg;
    // The same f32 operations as the Motore, so the same bits.
    let attesa = svf_veg.mapv(|v| (1.0 - v) * (1.0 - strato.trasmissivita));
    assert_eq!(passata.detrazione, attesa);
    assert_eq!(passata.volta_coperta, svf_veg.mapv(|v| 1.0 - v));
    assert!(
        passata.detrazione.iter().any(|&v| v > 0.05),
        "la chioma non toglie cielo a nessuna cella"
    );
}

#[test]
fn con_due_strati_la_detrazione_non_somma_quelle_per_strato() {
    // Grid «Sov» of `dove_due_strati_condividono_delle_celle_…`: two crowns on
    // fifteen shared cells, two transmissivities. Summing the deduction of
    // each layer, which `2ada596` removed, counts twice the sky both cover.
    let piatto = Raster::zeros((41, 41));
    let sempreverde = blocco("chiome", TRASMISSIVITA_CON_FOGLIE, 16..=20, 10.0, 3.0);
    let spoglio = blocco(
        "chiome spoglie",
        TRASMISSIVITA_SENZA_FOGLIE,
        18..=22,
        14.0,
        8.0,
    );
    let passata = |strati: &[StratoDiChioma]| {
        motore::cielo(&piatto, 1.0, strati, false).expect("la passata del cielo")
    };
    let del_primo = passata(std::slice::from_ref(&sempreverde)).detrazione;
    let del_secondo = passata(std::slice::from_ref(&spoglio)).detrazione;
    let due = passata(&[sempreverde, spoglio]);
    let svf = &due.sky_view_factor;

    // `con_le_chiome` subtracts the three shares one by one and `detrazione`
    // sums them: they agree to rounding. Largest gap measured on this grid,
    // aarch64-apple-darwin: 8.9e-8.
    let mut scarto = 0.0_f32;
    for ((&senza, &con), &tolta) in svf
        .senza_chiome
        .iter()
        .zip(&svf.con_le_chiome)
        .zip(&due.detrazione)
    {
        if con > 0.0 {
            scarto = scarto.max((senza - con - tolta).abs());
        }
    }
    assert!(
        scarto < 1e-6,
        "senza_chiome − con_le_chiome si scosta dalla detrazione di {scarto}"
    );

    let mut sotto_la_somma = 0.0_f32;
    for riga in 18..=22 {
        for colonna in 18..=20 {
            let somma = del_primo[[riga, colonna]] + del_secondo[[riga, colonna]];
            sotto_la_somma = sotto_la_somma.max(somma - due.detrazione[[riga, colonna]]);
        }
    }
    // Measured 0.0407 at most, on the same platform.
    assert!(
        sotto_la_somma > 0.01,
        "nessuna cella condivisa toglie meno della somma per Strato: al più {sotto_la_somma}"
    );
}

#[test]
fn con_uno_strato_il_cielo_e_la_sua_trasmissivita() {
    let lato = 21;
    let strato = bosco("chiome", TRASMISSIVITA_CON_FOGLIE, lato, 2, 10.0);
    let passata = motore::cielo(&Raster::zeros((lato, lato)), 1.0, &[strato], false)
        .expect("la passata del cielo");
    let t = trasmissivita_verso_il_cielo(&passata);
    let mut scarto = 0.0_f32;
    let mut coperte = 0;
    for (&v, &volta) in t.iter().zip(&passata.volta_coperta) {
        if volta > 0.0 {
            coperte += 1;
            scarto = scarto.max((v - TRASMISSIVITA_CON_FOGLIE).abs());
        }
    }
    assert!(coperte > 0, "nessuna cella coperta");
    // Largest gap measured, aarch64-apple-darwin: 8.8e-8, a few ulp of 1 — the tolerance is the measure rounded up.
    assert!(
        scarto < 2e-7,
        "la Trasmissività verso il cielo si scosta di {scarto}"
    );
}

#[test]
fn il_cielo_con_due_strati_sta_fra_le_due_trasmissivita() {
    let piatto = Raster::zeros((41, 41));
    let sempreverde = blocco("chiome", TRASMISSIVITA_CON_FOGLIE, 16..=20, 10.0, 3.0);
    let spoglio = blocco(
        "chiome spoglie",
        TRASMISSIVITA_SENZA_FOGLIE,
        18..=22,
        14.0,
        8.0,
    );
    let passata =
        motore::cielo(&piatto, 1.0, &[sempreverde, spoglio], false).expect("la passata del cielo");
    let t = trasmissivita_verso_il_cielo(&passata);
    let (basso, alto) = (
        TRASMISSIVITA_CON_FOGLIE * TRASMISSIVITA_SENZA_FOGLIE,
        TRASMISSIVITA_SENZA_FOGLIE,
    );
    let mut coperte = 0;
    for (&v, &volta) in t.iter().zip(&passata.volta_coperta) {
        // Every covered cell, however thin the vault: the ratio is f32 noise at
        // a few ulp, and the clamp keeps it in [0, 1]. Largest excursion past
        // the two bounds measured here, aarch64-apple-darwin: 7.4e-8, so the
        // margin is 1e-7 (a few ulp of 1) and not a looser one.
        if volta > 0.0 {
            coperte += 1;
            assert!(
                v >= basso - 1e-7 && v <= alto + 1e-7,
                "una cella coperta ha Trasmissività {v}, fuori da [{basso}, {alto}]"
            );
        }
    }
    assert!(coperte > 0, "nessuna cella coperta");
}

#[test]
fn senza_chiome_la_trasmissivita_verso_il_cielo_vale_uno() {
    let passata = motore::cielo(&Raster::zeros((9, 9)), 1.0, &[], false).unwrap();
    assert!(trasmissivita_verso_il_cielo(&passata)
        .iter()
        .all(|&v| v == 1.0));
}

#[test]
fn ombre_per_strato_ricompone_l_illuminata() {
    // A tower and two canopies of different heights: `illuminata` is the
    // building shadow times the beam Trasmissività, which `ombra_per_strato`
    // alone has to be enough to give, and each layer's shade is its own.
    let lato = 25;
    let c = lato / 2;
    let strati = [
        chioma_al_centro("chiome", TRASMISSIVITA_CON_FOGLIE, lato, 10.0),
        chioma_al_centro("chiome spoglie", TRASMISSIVITA_SENZA_FOGLIE, lato, 6.0),
    ];
    let sole = sole_a(45.0, 180.0);
    // The tower stands eight cells east of the canopies: its shadow and theirs
    // fall in different columns, so both are in the product.
    let mut con_torre = Raster::zeros((lato, lato));
    con_torre[[c, c + 8]] = 10.0;
    let esito = ombre_per_strato(&con_torre, 1.0, sole, &strati);
    let senza_chiome = ombre(&con_torre, 1.0, sole, &[]);
    let t = trasmissivita_lungo_il_raggio((lato, lato), &strati, &esito.ombra_per_strato);
    assert_eq!(esito.ombra_per_strato.len(), 2);
    assert_eq!(minimo(&senza_chiome), 0.0, "la torre non getta ombra");
    assert!(minimo(&esito.illuminata) < 0.5, "le chiome non ombreggiano");
    assert_eq!(esito.illuminata, &senza_chiome * &t);
    assert_ne!(
        esito.ombra_per_strato[0], esito.ombra_per_strato[1],
        "le due chiome hanno la stessa ombra: il caso non distingue gli Strati"
    );
    for (i, strato) in strati.iter().enumerate() {
        let da_solo = ombre_per_strato(&con_torre, 1.0, sole, std::slice::from_ref(strato));
        assert_eq!(
            esito.ombra_per_strato[i], da_solo.ombra_per_strato[0],
            "l'ombra dello Strato {i} non è la sua"
        );
        assert!(esito.ombra_per_strato[i]
            .iter()
            .all(|v| (0.0..=1.0).contains(v)));
    }
}

#[test]
fn sotto_l_altezza_minima_nessuno_strato_ombreggia() {
    let lato = 11;
    let strati = [chioma_al_centro(
        "chiome",
        TRASMISSIVITA_CON_FOGLIE,
        lato,
        10.0,
    )];
    let esito = ombre_per_strato(&torre(lato, 0.0), 1.0, sole_a(-10.0, 180.0), &strati);
    assert!(esito.illuminata.iter().all(|&v| v == 0.0));
    assert!(esito.ombra_per_strato[0].iter().all(|&v| v == 0.0));
    let t = trasmissivita_lungo_il_raggio((lato, lato), &strati, &esito.ombra_per_strato);
    assert!(t.iter().all(|&v| v == 1.0));
}

#[test]
fn nel_caso_di_riferimento_la_ricostruzione_di_svfbuveg_coincide_con_le_chiome() {
    // `svfbuveg = svf − (1 − svf_veg) · (1 − psi)` with the raster of
    // `trasmissivita_verso_il_cielo` in the place of `psi`, in f32 as upstream
    // (`svf_resolution.py:141`), against `con_le_chiome`.
    let progetto = ombra::progetto::leggi("casi/bastia/progetto").unwrap();
    let mut scarto = 0.0_f32;
    for scenario in &progetto.scenari {
        for periodo in &progetto.periodi {
            let raster = ombra::derivazione::deriva(&progetto.griglia, scenario, periodo).unwrap();
            let passata = motore::cielo(
                &raster.modello_di_superficie,
                progetto.griglia.passo_m,
                &raster.strati_di_chioma,
                false,
            )
            .unwrap();
            let t = trasmissivita_verso_il_cielo(&passata);
            for (((&svf, &volta), &t), &con) in passata
                .sky_view_factor
                .senza_chiome
                .iter()
                .zip(&passata.volta_coperta)
                .zip(&t)
                .zip(&passata.sky_view_factor.con_le_chiome)
            {
                let ricostruito = (svf - volta * (1.0 - t)).clamp(0.0, 1.0);
                scarto = scarto.max((ricostruito - con).abs());
            }
        }
    }
    // Largest gap measured, aarch64-apple-darwin: 1.19e-7 (one ulp at 1), the tolerance rounded up.
    assert!(scarto < 2e-7, "svfbuveg ricostruito si scosta di {scarto}");
}

/// A Muri record: the four layers of `muri-<caso>` (dsm, costruite, altezza,
/// orientamento) and the pitch and threshold it was generated with.
struct CasoMuri {
    dsm: Raster,
    costruite: Raster,
    altezza: Raster,
    orientamento: Raster,
    passo_m: f64,
    soglia_m: f64,
}

const CASI_MURI: [&str; 7] = [
    "gradino",
    "soglia",
    "edificio-una-cella",
    "edificio-sul-bordo",
    "gradino-del-terreno",
    "fascia-di-bordo",
    "senza-edifici",
];

fn caso_muri(nome: &str) -> CasoMuri {
    let (testa, campo) = comune::leggi_campo(&format!("muri-{nome}"));
    let strato = |i: usize| {
        campo
            .index_axis(ndarray::Axis(0), i)
            .to_owned()
            .into_dimensionality::<ndarray::Ix2>()
            .unwrap()
    };
    let numero = |chiave: &str| testa[chiave].as_float().unwrap();
    CasoMuri {
        dsm: strato(0),
        costruite: strato(1),
        altezza: strato(2),
        orientamento: strato(3),
        passo_m: numero("passo_m"),
        soglia_m: numero("soglia_m"),
    }
}

fn muri_del_caso(c: &CasoMuri) -> (Muri, motore::ConteggioDeiMuri) {
    muri(&c.dsm, &c.costruite, c.passo_m, c.soglia_m).unwrap()
}

#[test]
fn il_muro_cade_dal_lato_del_record() {
    let c = caso_muri("gradino");
    let (m, _) = muri_del_caso(&c);
    let (righe, colonne) = c.dsm.dim();
    let mut celle = 0;
    for ((r, k), &h) in m.altezza.indexed_iter() {
        assert_eq!(h, c.altezza[[r, k]], "altezza in ({r}, {k})");
        if h > 0.0 {
            celle += 1;
            // The wall sits on the LOW cell: some cardinal neighbour is higher.
            let vicini = [
                (r.wrapping_sub(1), k),
                (r + 1, k),
                (r, k.wrapping_sub(1)),
                (r, k + 1),
            ];
            let piu_alto = vicini
                .iter()
                .filter(|&&(a, b)| a < righe && b < colonne)
                .any(|&(a, b)| c.dsm[[a, b]] > c.dsm[[r, k]]);
            assert!(piu_alto, "({r}, {k}) ha un Muro ma non e' la cella bassa");
        }
    }
    assert!(celle > 0, "il gradino non ha Muri");
}

/// Whether upstream's filter runs on a cell. It skips a band along the edge: at
/// 1 m the first four rows and columns, where its window does not fit, and the
/// last six, two more than the window needs.
// solweig@41840b7 rust/src/wall_aspect.rs:174-177 (vendored: vendor/solweig/src/wall_aspect.rs:172-175)
fn il_filtro_arriva((r, c): (usize, usize), forma: (usize, usize), lato: usize) -> bool {
    let mezzo = lato.div_ceil(2);
    let dentro = |i: usize, n: usize| i + 1 >= mezzo && i + mezzo + 1 < n;
    dentro(r, forma.0) && dentro(c, forma.1)
}

/// Where the filter runs, the orientation is upstream's. In the band upstream
/// swaps the arguments of `atan2`, and the orientation is 270° minus upstream's
/// (maeurong/OMBRA#82); with no gradient both are 0. An update of the pin that
/// brings the right order turns this red: take the correction out of `motore::muri`.
#[test]
fn i_muri_coincidono_con_monte_tranne_vicino_al_bordo() {
    let mut corretti = 0;
    for nome in CASI_MURI {
        let c = caso_muri(nome);
        let (m, n) = muri_del_caso(&c);
        assert_eq!(m.altezza, c.altezza, "{nome}: altezza");
        let mut nella_fascia = 0;
        for (cella, &di_monte) in c.orientamento.indexed_iter() {
            let muro = c.altezza[cella] > 0.0;
            let atteso = if muro && !il_filtro_arriva(cella, c.dsm.dim(), 9) {
                nella_fascia += 1;
                (270.0 - di_monte).rem_euclid(360.0)
            } else {
                di_monte
            };
            assert_eq!(
                m.orientamento_gradi[cella], atteso,
                "{nome}: orientamento in {cella:?}"
            );
        }
        assert_eq!(n.celle_muro_orientate_dal_gradiente, nella_fascia, "{nome}");
        corretti += nella_fascia;
    }
    assert!(corretti > 0, "nessun record ha Muri nella fascia");
}

/// An Edificio of 6 x 6 cells two cells away from each edge in turn: in the band
/// every Muro looks exactly away from it.
#[test]
fn vicino_a_ogni_bordo_il_muro_guarda_via_dal_suo_edificio() {
    let forma = (50, 60);
    for (passo_m, lato) in [(0.5, 19), (1.0, 9), (2.0, 5), (5.0, 3)] {
        for (bordo, r0, c0) in [
            ("nord", 2, 27),
            ("sud", 42, 27),
            ("ovest", 22, 2),
            ("est", 22, 52),
        ] {
            let mut dsm = Raster::zeros(forma);
            dsm.slice_mut(ndarray::s![r0..r0 + 6, c0..c0 + 6]).fill(8.0);
            let (m, n) = muri(&dsm, &dsm, passo_m, SOGLIA_DEL_MURO_M).unwrap();
            assert_eq!(n.lato_del_filtro_celle, lato, "passo {passo_m} m");
            let mut guardate = 0;
            for (cella, &h) in m.altezza.indexed_iter() {
                if h == 0.0 || il_filtro_arriva(cella, forma, lato) {
                    continue;
                }
                let (r, c) = cella;
                // The one taller neighbour is the Edificio: the Muro looks the other way.
                let atteso = match (dsm[[r + 1, c]], dsm[[r, c - 1]], dsm[[r - 1, c]]) {
                    (8.0, _, _) => 0.0,
                    (_, 8.0, _) => 90.0,
                    (_, _, 8.0) => 180.0,
                    _ => 270.0,
                };
                assert_eq!(
                    m.orientamento_gradi[cella], atteso,
                    "passo {passo_m} m, bordo {bordo}, cella {cella:?}"
                );
                guardate += 1;
            }
            assert_eq!(
                n.celle_muro_orientate_dal_gradiente, guardate,
                "passo {passo_m} m, bordo {bordo}"
            );
            // With a side of 3 the band to the north and west is the outer ring, which has no Muro.
            if lato > 3 || ["sud", "est"].contains(&bordo) {
                assert!(
                    guardate >= 6,
                    "passo {passo_m} m, bordo {bordo}: {guardate}"
                );
            }
        }
    }
}

/// From a side of 59 cells on, that is with cells of 15.5 cm or less, the filter
/// has an angle that is exactly north. Upstream reads that 0 as "not decided" and
/// falls back to the gradient there too: in a straight row the Muri looking north
/// came out at 270°, the first ones from 30 cells on and nearly all in a row of 60,
/// however far from the edge.
#[test]
fn con_celle_fini_un_muro_lungo_rivolto_a_nord_resta_a_nord() {
    // At 0.15 m the side is 61: on 66 x 76 cells the filter runs on rows 30-33 and
    // columns 30-43. The Edificio reaches 34 cells or more to each side of column 36:
    // a row that reaches 29 on neither side leaves the filter a tie, and 1° instead of 0.
    let mut dsm = Raster::zeros((66, 76));
    dsm.slice_mut(ndarray::s![31..33, 2..74]).fill(8.0);
    let (m, n) = muri(&dsm, &dsm, 0.15, SOGLIA_DEL_MURO_M).unwrap();
    assert_eq!(n.lato_del_filtro_celle, 61);
    for (cella, gradi) in [((30, 36), 0.0), ((33, 36), 180.0)] {
        assert!(il_filtro_arriva(cella, dsm.dim(), 61), "{cella:?}");
        assert!(m.altezza[cella] > 0.0, "{cella:?}");
        assert_eq!(m.orientamento_gradi[cella], gradi, "{cella:?}");
    }
    // The filter decides the Muri looking south. Of the Muri it reaches, only the ones at
    // exactly 0 are counted, with those in the band.
    let dal_gradiente = m
        .altezza
        .indexed_iter()
        .filter(|&(cella, &h)| {
            let del_filtro = il_filtro_arriva(cella, dsm.dim(), 61);
            h > 0.0 && !(del_filtro && m.orientamento_gradi[cella] != 0.0)
        })
        .count();
    assert_eq!(n.celle_muro_orientate_dal_gradiente, dal_gradiente);
}

/// With the same cells, a Muro looking east in line with a long row: the surface
/// is higher to the south, so upstream takes it to look north, falls back to the
/// gradient, and turns it south.
#[test]
fn con_celle_fini_un_muro_rivolto_a_est_non_gira_a_sud() {
    let mut dsm = Raster::zeros((66, 76));
    for edificio in [
        ndarray::s![25..31, 30..35],
        ndarray::s![31..33, 40..74],
        ndarray::s![40..50, 33..38],
    ] {
        dsm.slice_mut(edificio).fill(8.0);
    }
    let (m, n) = muri(&dsm, &dsm, 0.15, SOGLIA_DEL_MURO_M).unwrap();
    assert!(il_filtro_arriva(
        (30, 35),
        dsm.dim(),
        n.lato_del_filtro_celle
    ));
    assert_eq!(m.orientamento_gradi[[30, 35]], 90.0);
}

/// With the same cells, an alley one cell wide between two equal Edifici: neither
/// side is higher, and the Muro keeps the angle of the filter, as upstream.
#[test]
fn con_celle_fini_un_muro_fra_due_edifici_uguali_resta_al_filtro() {
    let mut dsm = Raster::zeros((66, 76));
    dsm.slice_mut(ndarray::s![30..35, 2..74]).fill(8.0);
    dsm.slice_mut(ndarray::s![32, ..]).fill(0.0);
    let (m, _) = muri(&dsm, &dsm, 0.15, SOGLIA_DEL_MURO_M).unwrap();
    assert_eq!(m.orientamento_gradi[[32, 36]], 180.0);
}

/// Two equal Edifici on the two sides of a cell leave no gradient: the Muro
/// keeps upstream's 0.
#[test]
fn vicino_al_bordo_un_muro_senza_gradiente_resta_a_zero() {
    let mut dsm = Raster::zeros((20, 20));
    dsm[[2, 5]] = 8.0;
    dsm[[2, 7]] = 8.0;
    let (m, _) = muri(&dsm, &dsm, 1.0, SOGLIA_DEL_MURO_M).unwrap();
    assert_eq!(m.altezza[[2, 6]], 8.0);
    assert_eq!(m.orientamento_gradi[[2, 6]], 0.0);
}

/// Under 0.5 m the kernel sees no wall and leaves the orientation at 0. So does
/// the correction, near the edge and away from it.
// solweig@41840b7 rust/src/wall_aspect.rs:308 (vendored: vendor/solweig/src/wall_aspect.rs:306)
#[test]
fn un_muro_sotto_mezzo_metro_resta_a_zero() {
    let mut dsm = Raster::zeros((20, 20));
    dsm.slice_mut(ndarray::s![2..8, 8..12]).fill(0.4);
    let (m, n) = muri(&dsm, &dsm, 1.0, 0.3).unwrap();
    assert!(n.celle_muro > 0);
    assert!(m.orientamento_gradi.iter().all(|&gradi| gradi == 0.0));
    assert_eq!(n.celle_muro_orientate_dal_gradiente, 0);
}

/// A micron of slope turns this Muro a hair west of north, and in `f32` that
/// rounds to 360: it has to come out as 0.
#[test]
fn vicino_al_bordo_un_orientamento_non_arriva_a_360() {
    let mut dsm = Raster::zeros((20, 20));
    dsm.slice_mut(ndarray::s![3..6, 5..12]).fill(8.0);
    dsm[[2, 9]] = 1e-6;
    let (m, _) = muri(&dsm, &dsm, 1.0, SOGLIA_DEL_MURO_M).unwrap();
    assert_eq!(m.altezza[[2, 8]], 8.0);
    assert_eq!(m.orientamento_gradi[[2, 8]], 0.0);
}

#[test]
fn un_gradino_alto_quanto_la_soglia_e_un_muro() {
    let (_, n) = muri_del_caso(&caso_muri("soglia"));
    assert!(n.celle_muro > 0);
}

#[test]
fn senza_edifici_i_muri_sono_zero() {
    let (m, n) = muri_del_caso(&caso_muri("senza-edifici"));
    assert_eq!(n.celle_muro, 0);
    assert!(m.altezza.iter().all(|&h| h == 0.0));
}

#[test]
fn il_filtro_ha_un_lato_dispari_di_almeno_tre() {
    let piatto = Raster::zeros((20, 20));
    let lato = |passo_m: f64| {
        muri(&piatto, &piatto, passo_m, SOGLIA_DEL_MURO_M)
            .unwrap()
            .1
            .lato_del_filtro_celle
    };
    assert_eq!([lato(1.0), lato(2.0), lato(4.0), lato(10.0)], [9, 5, 3, 3]);
}

#[test]
fn una_soglia_piu_alta_dell_edificio_non_fa_muri() {
    let c = caso_muri("gradino");
    let (m, n) = muri(&c.dsm, &c.costruite, c.passo_m, 50.0).unwrap();
    assert_eq!(n.celle_muro, 0);
    assert!(m.altezza.iter().all(|&h| h == 0.0));
}

#[test]
fn il_gradino_del_terreno_si_conta() {
    let (_, n) = muri_del_caso(&caso_muri("gradino-del-terreno"));
    assert!(n.celle_muro > 0);
    assert_eq!(n.celle_muro_senza_edificio, n.celle_muro);
    let (_, n) = muri_del_caso(&caso_muri("edificio-una-cella"));
    assert_eq!(n.celle_muro_senza_edificio, 0);
}

#[test]
fn l_edificio_sul_bordo_si_conta() {
    for nome in CASI_MURI {
        let (_, n) = muri_del_caso(&caso_muri(nome));
        let atteso = usize::from(nome == "edificio-sul-bordo");
        assert_eq!(n.edifici_sul_bordo, atteso, "{nome}");
    }
}

#[test]
fn i_record_usano_la_soglia_costante() {
    for nome in CASI_MURI {
        assert_eq!(caso_muri(nome).soglia_m, SOGLIA_DEL_MURO_M, "{nome}");
    }
}

#[test]
fn l_altezza_massima_e_quella_del_record() {
    for (nome, atteso) in [
        ("gradino", 3.0),
        ("edificio-una-cella", 6.0),
        ("senza-edifici", 0.0),
    ] {
        let c = caso_muri(nome);
        let del_record = c.altezza.iter().copied().fold(0.0_f32, f32::max);
        assert_eq!(f64::from(del_record), atteso, "{nome}: record");
        assert_eq!(muri_del_caso(&c).1.altezza_massima_m, atteso, "{nome}");
    }
}

#[test]
fn una_griglia_non_quadrata_non_scambia_righe_e_colonne() {
    // 12 rows x 20 columns, flat at 0 with four one-cell Edifici: three on the
    // left, bottom and right edges, one inside.
    let mut dsm = Raster::zeros((12, 20));
    for ((r, c), quota) in [
        ((5, 0), 5.0),
        ((11, 8), 4.0),
        ((3, 19), 3.0),
        ((6, 10), 6.0),
    ] {
        dsm[[r, c]] = quota;
    }
    let costruite = dsm.mapv(|q| if q > 0.0 { 1.0 } else { 0.0 });
    let (m, n) = muri(&dsm, &costruite, 1.0, SOGLIA_DEL_MURO_M).unwrap();

    // By hand, findwalls: the wall sits on the low cell next to a taller one,
    // and the outer ring is zero, so the edge Edifici give a wall only on their
    // inner neighbour.
    let mut atteso = Raster::zeros((12, 20));
    for ((r, c), h) in [
        ((5, 1), 5.0),
        ((10, 8), 4.0),
        ((3, 18), 3.0),
        ((5, 10), 6.0),
        ((7, 10), 6.0),
        ((6, 9), 6.0),
        ((6, 11), 6.0),
    ] {
        atteso[[r, c]] = h;
    }
    assert_eq!(m.altezza.dim(), (12, 20));
    assert_eq!(m.orientamento_gradi.dim(), (12, 20));
    assert_eq!(m.altezza, atteso);
    assert_eq!(n.edifici_sul_bordo, 3);
    assert_eq!(n.celle_muro, 7);
}

#[test]
fn la_persona_in_piedi_e_seduta() {
    let in_piedi = motore::persona(Postura::InPiedi);
    let seduta = motore::persona(Postura::Seduta);
    assert_eq!(in_piedi.height, 1.1);
    assert_eq!(seduta.height, 0.75);
    assert!(in_piedi.is_standing);
    assert!(!seduta.is_standing);
    for p in [&in_piedi, &seduta] {
        assert_eq!(p.abs_k, 0.70);
        assert_eq!(p.abs_l, 0.97);
    }
}
