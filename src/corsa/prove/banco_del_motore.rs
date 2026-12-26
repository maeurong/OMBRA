//! The bench of the Verifica del Motore, behind the numbers its NOTA declares
//! ([`nota_del_motore`]): the noise, how far [`scarto_dalla_geometria`] strays
//! with a sound Motore, and the power, the least azimuth error in the Motore
//! that it sees. The method is in `docs/ricerca/08-secondo-modo-ombra.md` and,
//! for the least errors at 4 and 5°, in `docs/ricerca/09-verifica-geometria.md`.
//! Their tables come from a search that tried every 3° first, which strayed
//! further.
//!
//! The rounds are `#[ignore]` and CI never runs them: run them by hand, in
//! release, when the upstream pin moves, or when [`scarto_dalla_geometria`] or
//! one of its constants changes. One that fails says a number no longer holds
//! in the NOTA, in a comment or in the message that refuses a threshold.
//!
//! ```text
//! cargo test -p ombra --release --lib il_giro_ridotto -- --ignored --nocapture
//! cargo test -p ombra --release --lib le_stecche_girate -- --ignored --nocapture
//! cargo test -p ombra --release --lib il_rumore -- --ignored --nocapture
//! cargo test -p ombra --release --lib la_potenza -- --ignored --nocapture
//! ```
//!
//! On six cores the first takes ten seconds, the second two minutes, the third
//! about 80 minutes and the fourth about four hours.
//!
//! The worst cases of the noise, to hold against those a new run prints:
//!
//! - from 12 cells up, where the check looks, 3.5° in two pairs alone:
//!   `rett 2x100`, 40 m high on cells of 1 m, with the sun at 70° and at an
//!   azimuth of 6.3° or 186.3°, a shadow of 14.56 cells;
//! - from 6 to 12 cells, 5.5° in ten pairs;
//! - from 5 to 6 cells 7.5°, and under 5 cells 8.5°, under many footprints.

use super::*;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Shortest shadow of each band, in cells.
const FASCE: [f64; 7] = [4.0, 5.0, 6.0, 8.0, 12.0, 20.0, 40.0];
/// Longest shadow of the last band, in cells.
const CELLE_MASSIME: f64 = 70.0;

/// The errors of the power, in degrees, each tried either way.
const ERRORI_GRADI: [f64; 7] = [2.5, 5.0, 7.5, 10.0, 15.0, 20.0, 30.0];

/// Name and rectangles of a footprint, in cells from its corner.
type Forma = (String, Vec<Riquadro>);

fn l(s: usize, b: usize) -> Vec<Riquadro> {
    vec![(0..s, 0..b), (s - b..s, b..s)]
}

fn u(s: usize, b: usize) -> Vec<Riquadro> {
    vec![(0..s, 0..b), (0..s, s - b..s), (s - b..s, b..s - b)]
}

fn t(s: usize, b: usize) -> Vec<Riquadro> {
    let gambo = s / 2 - b / 2;
    vec![(0..b, 0..s), (b..s, gambo..gambo + b)]
}

fn z(s: usize, b: usize) -> Vec<Riquadro> {
    let gambo = s / 3;
    vec![
        (0..b, 0..gambo + b),
        (b..s - b, gambo..gambo + b),
        (s - b..s, gambo..s),
    ]
}

fn corte(s: usize, b: usize) -> Vec<Riquadro> {
    vec![
        (0..s, 0..b),
        (0..s, s - b..s),
        (0..b, b..s - b),
        (s - b..s, b..s - b),
    ]
}

/// The 430 footprints of the noise. [`un_terzo`] counts on their order.
fn forme() -> Vec<Forma> {
    let mut forme: Vec<Forma> = vec![
        ("rett 3x3".into(), vec![(0..3, 0..3)]),
        ("rett 15x15".into(), vec![(0..15, 0..15)]),
        ("rett 1x12".into(), vec![(0..1, 0..12)]),
        ("L 6 braccio 2".into(), l(6, 2)),
        ("U 6 braccio 2".into(), u(6, 2)),
        ("T 6 braccio 2".into(), t(6, 2)),
        ("Z 6 braccio 2".into(), z(6, 2)),
        ("corte 7 anello 2".into(), corte(7, 2)),
        ("L 12 braccio 4".into(), l(12, 4)),
        ("U 15 braccio 4".into(), u(15, 4)),
        ("corte 16 anello 4".into(), corte(16, 4)),
        ("duepezzi 8".into(), vec![(0..2, 0..2), (0..2, 6..8)]),
    ];
    let lati = (12..=30)
        .step_by(2)
        .chain((32..=60).step_by(4))
        .chain([70, 80, 90, 100]);
    for s in lati {
        for b in [2, 3, 4, 8, 16] {
            if (b == 8 && s < 32) || (b == 16 && s < 60) {
                continue;
            }
            forme.push((format!("L {s} braccio {b}"), l(s, b)));
            forme.push((format!("U {s} braccio {b}"), u(s, b)));
            forme.push((format!("T {s} braccio {b}"), t(s, b)));
            if s >= 3 * b {
                forme.push((format!("Z {s} braccio {b}"), z(s, b)));
            }
            if s > 2 * b && (s <= 30 || s % 10 == 0 || s % 20 == 4) {
                forme.push((format!("corte {s} anello {b}"), corte(s, b)));
            }
        }
    }
    for (righe, colonne) in [
        (10, 10),
        (20, 20),
        (30, 30),
        (40, 40),
        (10, 40),
        (3, 30),
        (5, 20),
        (2, 40),
        (60, 60),
        (80, 80),
        (100, 100),
        (2, 100),
        (5, 100),
        (10, 100),
        (30, 100),
        (50, 100),
        (20, 70),
    ] {
        forme.push((
            format!("rett {righe}x{colonne}"),
            vec![(0..righe, 0..colonne)],
        ));
    }
    // An L with unequal arms.
    for (a, c, b) in [
        (40, 10, 2),
        (60, 20, 3),
        (80, 12, 3),
        (100, 10, 2),
        (100, 30, 4),
        (100, 50, 8),
        (100, 20, 16),
        (50, 25, 6),
    ] {
        forme.push((
            format!("Lasim {a}x{c} braccio {b}"),
            vec![(0..a, 0..b), (a - b..a, b..c)],
        ));
    }
    // Two of the first twelve come again among the sizes.
    let mut viste = HashSet::new();
    forme.retain(|(nome, _)| viste.insert(nome.clone()));
    forme
}

/// The 167 footprints of the power: every rectangle, every L with unequal arms
/// and the two blocks, a third of each other family, and five L: the one of 90
/// cells is among the worst cases of the research, and the other four misled an
/// earlier measure.
fn un_terzo(forme: Vec<Forma>) -> Vec<Forma> {
    const PEGGIORI: [&str; 5] = [
        "L 90 braccio 16",
        "L 32 braccio 3",
        "L 44 braccio 4",
        "L 60 braccio 4",
        "L 20 braccio 3",
    ];
    let mut per_famiglia = HashMap::new();
    forme
        .into_iter()
        .filter(|(nome, _)| {
            let famiglia = nome.split(' ').next().unwrap().to_owned();
            let intera = ["rett", "Lasim", "duepezzi"].contains(&famiglia.as_str());
            let quante = per_famiglia.entry(famiglia).or_insert(0);
            *quante += 1;
            intera || *quante % 3 == 1 || PEGGIORI.contains(&nome.as_str())
        })
        .collect()
}

/// A slab of `lunga` by `larga` cells turned by `gradi` from the axes: the cells
/// whose centre it covers, a run of them per row.
fn girata(lunga: f64, larga: f64, gradi: f64) -> Vec<Riquadro> {
    let (seno, coseno) = gradi.to_radians().sin_cos();
    let lato = lunga.hypot(larga).ceil() as usize;
    let dal_centro = |i: usize| i as f64 + 0.5 - lato as f64 / 2.0;
    let dentro = |riga: usize, colonna: usize| {
        let (x, y) = (dal_centro(colonna), dal_centro(riga));
        (x * coseno + y * seno).abs() <= lunga / 2.0 && (y * coseno - x * seno).abs() <= larga / 2.0
    };
    (0..lato)
        .filter_map(|riga| {
            let prima = (0..lato).find(|&colonna| dentro(riga, colonna))?;
            let dopo = (prima..lato)
                .find(|&colonna| !dentro(riga, colonna))
                .unwrap_or(lato);
            Some((riga..riga + 1, prima..dopo))
        })
        .collect()
}

/// The pairs of one prism under one elevation of the sun.
struct Compito<'a> {
    forma: &'a Forma,
    altezza_m: f32,
    passo_m: f64,
    altezza_del_sole_gradi: f64,
    azimut_gradi: Vec<f64>,
    /// The expected shadow, in cells.
    ombra: f64,
}

/// Every pair of `forme` with a shadow of 4 to 70 cells. The azimuths run every
/// `ogni` × 5° from 1.3°, or, `sfalsati`, from a start that changes with the
/// height, the cell and the elevation of the sun.
fn compiti(forme: &[Forma], ogni: usize, sfalsati: bool) -> Vec<Compito<'_>> {
    let mut compiti = Vec::new();
    for forma in forme {
        for (i, altezza_m) in [3.0_f32, 6.0, 10.0, 20.0, 40.0].into_iter().enumerate() {
            for (j, passo_m) in [1.0, 2.0].into_iter().enumerate() {
                for k in 0..14 {
                    let altezza_del_sole_gradi = 10.0 + 5.0 * k as f64;
                    let attesa =
                        ombra_attesa_m(f64::from(altezza_m), sole(altezza_del_sole_gradi, 0.0));
                    let ombra = attesa / passo_m;
                    if !(FASCE[0]..=CELLE_MASSIME).contains(&ombra) {
                        continue;
                    }
                    let primo = if sfalsati {
                        ((2 * i + j) * 14 + k) % ogni
                    } else {
                        0
                    };
                    compiti.push(Compito {
                        forma,
                        altezza_m,
                        passo_m,
                        altezza_del_sole_gradi,
                        azimut_gradi: (primo..72)
                            .step_by(ogni)
                            .map(|passo| 5.0 * passo as f64 + 1.3)
                            .collect(),
                        ombra,
                    });
                }
            }
        }
    }
    compiti
}

/// One pair with one error in the Motore.
struct Misura<'a> {
    compito: &'a Compito<'a>,
    azimut_gradi: f64,
    errore_gradi: f64,
    /// `None` for a pair the direction of whose shadow cannot be told. The
    /// bench measures the shadows under 12 cells too.
    scarto_gradi: Option<f64>,
}

impl Misura<'_> {
    /// The band of its shadow, an index of [`FASCE`].
    fn fascia(&self) -> usize {
        FASCE.partition_point(|&da| da <= self.compito.ombra) - 1
    }
}

impl Compito<'_> {
    /// Every pair with every error, as the Corsa measures it: the error turns
    /// the sun the Motore alone receives.
    fn misura(&self, errori_gradi: &[f64]) -> Vec<Misura<'_>> {
        let (_, rettangoli) = self.forma;
        let lato_forma = rettangoli
            .iter()
            .map(|(righe, colonne)| righe.end.max(colonne.end))
            .max()
            .unwrap();
        // No shadow the length check lets pass reaches the edge.
        let lato = 2 * (RAPPORTO_AMMESSO.1 * self.ombra + 2.0).ceil() as usize + lato_forma + 20;
        let prisma = sagoma(lato, rettangoli, self.altezza_m);
        let mut misure = Vec::new();
        for &azimut_gradi in &self.azimut_gradi {
            let vero = sole(self.altezza_del_sole_gradi, azimut_gradi);
            let attesa = ombra_attesa_m(f64::from(self.altezza_m), vero);
            for &errore_gradi in errori_gradi {
                let isolata = ombra_isolata(
                    &prisma.costruite,
                    &prisma.impronta,
                    self.passo_m,
                    attesa,
                    sole(self.altezza_del_sole_gradi, azimut_gradi + errore_gradi),
                );
                let lunghezza = lunghezza_dell_ombra(
                    &prisma.impronta,
                    &isolata.celle,
                    (lato, lato),
                    self.passo_m,
                    attesa,
                    vero,
                );
                let scarto_gradi = if let Lunghezza::Rapporto(_) = lunghezza {
                    scarto_dalla_geometria(
                        &prisma.impronta,
                        &isolata,
                        lato,
                        attesa,
                        self.passo_m,
                        vero,
                    )
                } else {
                    None
                };
                misure.push(Misura {
                    compito: self,
                    azimut_gradi,
                    errore_gradi,
                    scarto_gradi,
                });
            }
        }
        misure
    }
}

/// Every pair with every error, over the cores. On plain threads: the Motore
/// casts in a pool of one thread, and a rayon worker that waits for it takes up
/// another pair meanwhile, one inside the other until the stack overflows.
fn gira<'a>(compiti: &'a [Compito<'a>], errori_gradi: &[f64]) -> Vec<Misura<'a>> {
    let prossimo = AtomicUsize::new(0);
    std::thread::scope(|ambito| {
        let fili: Vec<_> = (0..std::thread::available_parallelism().map_or(1, usize::from))
            .map(|_| {
                ambito.spawn(|| {
                    let mut misure = Vec::new();
                    loop {
                        let i = prossimo.fetch_add(1, Ordering::Relaxed);
                        let Some(compito) = compiti.get(i) else {
                            return misure;
                        };
                        if i.is_multiple_of(1000) {
                            eprintln!("{i} compiti su {}", compiti.len());
                        }
                        misure.extend(compito.misura(errori_gradi));
                    }
                })
            })
            .collect();
        fili.into_iter()
            .flat_map(|filo| filo.join().unwrap())
            .collect()
    })
}

/// The scarti of the pairs `quali` picks, without their sign.
fn scarti(misure: &[Misura], quali: impl Fn(&Misura) -> bool) -> Vec<f64> {
    misure
        .iter()
        .filter(|m| quali(m))
        .filter_map(|m| m.scarto_gradi.map(f64::abs))
        .collect()
}

fn massimo(scarti: &[f64]) -> f64 {
    scarti.iter().copied().fold(0.0, f64::max)
}

/// The least of [`ERRORI_GRADI`] the check sees at `soglia_gradi`: from it up,
/// either way, at least 95% of the pairs stray past the threshold. `coppie`
/// are the error and the scarto of each pair looked at.
fn errore_minimo(coppie: &[(f64, f64)], soglia_gradi: f64) -> Option<f64> {
    let si_vede = |errore_gradi: f64| {
        let (mut guardate, mut oltre) = (0, 0);
        for (_, scarto) in coppie.iter().filter(|(errore, _)| *errore == errore_gradi) {
            guardate += 1;
            oltre += usize::from(scarto.abs() > soglia_gradi);
        }
        guardate > 0 && 100 * oltre >= 95 * guardate
    };
    ERRORI_GRADI
        .into_iter()
        .rev()
        .take_while(|&errore| si_vede(errore) && si_vede(-errore))
        .last()
}

#[test]
fn i_due_giri_hanno_le_coppie_della_ricerca() {
    let conta = |forme: &[Forma], ogni, sfalsati| -> usize {
        compiti(forme, ogni, sfalsati)
            .iter()
            .map(|c| c.azimut_gradi.len())
            .sum()
    };
    let tutte = forme();
    assert_eq!((tutte.len(), conta(&tutte, 1, false)), (430, 2_848_320));
    let terzo = un_terzo(tutte);
    assert_eq!((terzo.len(), conta(&terzo, 3, true)), (167, 368_736));
}

#[test]
fn l_errore_minimo_si_vede_nei_due_versi_e_da_li_in_su() {
    const TUTTE: (usize, usize) = (20, 20);
    // For each of ERRORI_GRADI, how many pairs out of 20 stray past 5° with the
    // error one way and the other. The rest stray by 5° exactly, not past it.
    for (viste, atteso) in [
        // 19 out of 20 are the 95%.
        (
            [(0, 0), (19, 19), TUTTE, TUTTE, TUTTE, TUTTE, TUTTE],
            Some(5.0),
        ),
        // 18 are not, whichever way they are.
        (
            [(0, 0), (20, 18), TUTTE, TUTTE, TUTTE, TUTTE, TUTTE],
            Some(7.5),
        ),
        (
            [(0, 0), (18, 20), TUTTE, TUTTE, TUTTE, TUTTE, TUTTE],
            Some(7.5),
        ),
        // An error seen under one that is not does not count.
        (
            [TUTTE, (0, 0), TUTTE, TUTTE, TUTTE, TUTTE, TUTTE],
            Some(7.5),
        ),
        ([TUTTE, TUTTE, TUTTE, TUTTE, TUTTE, TUTTE, (20, 18)], None),
    ] {
        let coppie: Vec<(f64, f64)> = ERRORI_GRADI
            .iter()
            .zip(viste)
            .flat_map(|(&errore, (da_una, dall_altra))| [(errore, da_una), (-errore, dall_altra)])
            .flat_map(|(errore, viste)| {
                (0..20).map(move |i| (errore, if i < viste { -5.5 } else { 5.0 }))
            })
            .collect();
        assert_eq!(errore_minimo(&coppie, 5.0), atteso, "{viste:?}");
    }
    assert_eq!(errore_minimo(&[], 5.0), None);
}

#[test]
#[ignore = "ten seconds of bench in release, by hand when the upstream pin moves"]
fn il_giro_ridotto_trova_il_rumore_e_un_errore_di_7_gradi_e_mezzo() {
    let forme = [("rett 5x100".to_owned(), vec![(0..5, 0..100)])];
    let compiti = compiti(&forme, 3, false);
    let misure = gira(&compiti, &[0.0, 7.5, -7.5]);
    let lunga = |m: &Misura| m.compito.ombra >= CELLE_MINIME_PER_IL_MOTORE;
    let corte = massimo(&scarti(&misure, |m| m.errore_gradi == 0.0 && !lunga(m)));
    let lunghe = massimo(&scarti(&misure, |m| m.errore_gradi == 0.0 && lunga(m)));
    println!("rumore: {corte}° sotto le 12 celle, {lunghe}° da 12 in su");
    assert_eq!((corte, lunghe), (3.0, 3.0));
    for errore in [7.5, -7.5] {
        let guardate = scarti(&misure, |m| m.errore_gradi == errore && lunga(m));
        let oltre = guardate.iter().filter(|&&scarto| scarto > 5.0).count();
        println!(
            "errore di {errore}°: oltre i 5° {oltre} coppie su {}",
            guardate.len()
        );
        assert!(100 * oltre > 99 * guardate.len());
    }
}

#[test]
#[ignore = "80 minutes of bench in release, by hand when the upstream pin moves"]
fn il_rumore_e_quello_che_dichiara_la_nota() {
    let forme = forme();
    let compiti = compiti(&forme, 1, false);
    let misure = gira(&compiti, &[0.0]);
    let massimi: Vec<f64> = (0..FASCE.len())
        .map(|fascia| {
            let coppie = misure.iter().filter(|m| m.fascia() == fascia).count();
            let guardate = scarti(&misure, |m| m.fascia() == fascia);
            let massimo = massimo(&guardate);
            println!(
                "da {} celle: {coppie} coppie, {} guardate, al più {massimo}°",
                FASCE[fascia],
                guardate.len()
            );
            // The first ten of the worst cases, to hold against those above.
            for m in misure
                .iter()
                .filter(|m| m.fascia() == fascia)
                .filter(|m| m.scarto_gradi.is_some_and(|s| s.abs() == massimo))
                .take(10)
            {
                println!(
                    "  {} alta {} m, passo {} m, sole a {}°, azimut {:.1}°, ombra {:.2} celle",
                    m.compito.forma.0,
                    m.compito.altezza_m,
                    m.compito.passo_m,
                    m.compito.altezza_del_sole_gradi,
                    m.azimut_gradi,
                    m.compito.ombra
                );
            }
            massimo
        })
        .collect();
    assert_eq!(massimi, [8.5, 7.5, 5.5, 5.5, 3.5, 1.5, 1.0]);
    assert_eq!(scarti(&misure, |_| true).len(), 2_608_575);
}

/// No footprint of [`forme`] is turned from the axes of the Griglia. The shadow
/// of a slab a few cells wide is a strip along it, and a shorter shadow turned
/// further covers almost the same strip: there the scarto can pass the default
/// threshold with a sound Motore.
#[test]
#[ignore = "two minutes of bench in release, by hand when the upstream pin moves"]
fn le_stecche_girate_hanno_il_rumore_che_dichiara_la_nota() {
    for (larghezze, atteso) in [
        ([2.0, 3.0, 4.0], (7.5, 4, 20_036)),
        ([6.0, 9.0, 12.0], (3.5, 0, 20_711)),
    ] {
        let mut forme = Vec::new();
        for lunga in [45.0, 60.0, 90.0] {
            for larga in larghezze {
                for gradi in [10.0, 17.5, 25.0, 45.0] {
                    let nome = format!("{lunga}x{larga} girata di {gradi}°");
                    forme.push((nome, girata(lunga, larga, gradi)));
                }
            }
        }
        // The shortest shadows looked at, the worst, under a sun every 2.5°.
        let compiti: Vec<Compito> = forme
            .iter()
            .flat_map(|forma| {
                [12.0_f64, 12.5, 13.0, 14.0].map(|ombra| Compito {
                    forma,
                    altezza_m: 10.0,
                    passo_m: 1.0,
                    altezza_del_sole_gradi: (10.0 / ombra).atan().to_degrees(),
                    azimut_gradi: (0..144).map(|k| 2.5 * f64::from(k)).collect(),
                    ombra,
                })
            })
            .collect();
        let misure = gira(&compiti, &[0.0]);
        let oltre = |scarti: &[f64]| scarti.iter().filter(|&&scarto| scarto > 5.0).count();
        for forma in &forme {
            let sue = scarti(&misure, |m| m.compito.forma.0 == forma.0);
            let (nome, massimo) = (&forma.0, massimo(&sue));
            println!(
                "{nome}: al più {massimo}°, oltre i 5° {} su {}",
                oltre(&sue),
                sue.len()
            );
        }
        let tutte = scarti(&misure, |_| true);
        assert_eq!(
            (massimo(&tutte), oltre(&tutte), tutte.len()),
            atteso,
            "{larghezze:?}"
        );
    }
}

#[test]
#[ignore = "four hours of bench in release, by hand when the upstream pin moves"]
fn la_potenza_e_quella_che_dichiara_la_nota() {
    let forme = un_terzo(forme());
    let compiti = compiti(&forme, 3, true);
    let errori: Vec<f64> = ERRORI_GRADI.iter().flat_map(|&e| [e, -e]).collect();
    let misure = gira(&compiti, &errori);
    let per_fascia: Vec<Vec<(f64, f64)>> = (0..FASCE.len())
        .map(|fascia| {
            misure
                .iter()
                .filter(|m| m.fascia() == fascia)
                .filter_map(|m| Some((m.errore_gradi, m.scarto_gradi?)))
                .collect()
        })
        .collect();
    // The bands the check looks at: from 12 to 20 cells, to 40 and to 70.
    for (soglia, attesi) in [
        (4.0, [7.5, 7.5, 5.0]),
        (5.0, [7.5, 7.5, 7.5]),
        (6.0, [10.0, 7.5, 7.5]),
    ] {
        let minimi: Vec<Option<f64>> = per_fascia
            .iter()
            .map(|coppie| errore_minimo(coppie, soglia))
            .collect();
        println!("soglia {soglia}°, errore minimo per fascia: {minimi:?}");
        assert_eq!(minimi[4..], attesi.map(Some));
    }
}
