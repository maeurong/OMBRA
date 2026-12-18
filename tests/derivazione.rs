//! From the objects of a Scenario to the co-registered rasters. Degenerate
//! inputs first: every coverage rule below is the one written in
//! `src/derivazione.rs`, and each test fails if that rule is dropped.

mod comune;

use ombra::derivazione::{
    deriva, svfalfa, trasmissivita_lungo_il_raggio, ChiomeRiunite, Raster, RasterDiScenario,
    Stagione, StratoDiChioma, CLASSE_ACQUA, CLASSE_ERBA, CLASSE_NESSUNA, CLASSE_PAVIMENTATO,
    CLASSE_TERRENO_NUDO, TRASMISSIVITA_CON_FOGLIE, TRASMISSIVITA_SENZA_FOGLIE,
};
use ombra::dominio::*;
use ombra::motore::{Direzionali, PassataDelCielo, SkyViewFactor};
use std::path::PathBuf;

fn griglia(nx: usize, ny: usize) -> Griglia {
    griglia_di_passo(nx, ny, 1.0)
}

fn griglia_di_passo(nx: usize, ny: usize, passo_m: f64) -> Griglia {
    Griglia {
        nx,
        ny,
        passo_m,
        crs: "EPSG:4326".to_owned(),
        origine: (0.0, 0.0),
        rotazione_gradi: 0.0,
    }
}

fn scenario(terreno_m: Vec<f32>) -> Scenario {
    Scenario {
        nome: "prova".to_owned(),
        derivato_da: None,
        terreno_m,
        provenienza: Provenienza {
            origine: "test".to_owned(),
            altezza: FonteAltezza::Rilievo,
        },
        edifici: Vec::new(),
        alberi: Vec::new(),
        superfici: Vec::new(),
    }
}

fn periodo(mese: u32, giorno: u32) -> Periodo {
    Periodo {
        nome: "prova".to_owned(),
        meteo: PathBuf::from("meteo.epw"),
        ore: 24,
        direzione_vento_gradi: None,
        inizio: Data {
            anno: 2021,
            mese,
            giorno,
        },
    }
}

/// 15 July: inside the leaf window of the Derivazione.
fn estate() -> Periodo {
    periodo(7, 15)
}

/// 15 January: outside it.
fn inverno() -> Periodo {
    periodo(1, 15)
}

fn rettangolo(x_min_m: f64, y_min_m: f64, x_max_m: f64, y_max_m: f64) -> Rettangolo {
    Rettangolo {
        x_min_m,
        y_min_m,
        x_max_m,
        y_max_m,
    }
}

fn edificio(altezza_m: f32, impronta: Vec<Rettangolo>) -> Edificio {
    Edificio {
        altezza_m,
        provenienza: None,
        impronta,
    }
}

/// A tree of the reference case: the plant ids are the ones in `src/specie.rs`,
/// never invented. `020060` is the deciduous London Plane, `020027` the pine.
fn albero(specie: &str, posizione_m: Posizione, altezza_m: f32, frazione_tronco: f64) -> Albero {
    Albero {
        posizione_m,
        specie: specie.to_owned(),
        altezza_m,
        frazione_tronco,
        provenienza: None,
    }
}

/// Cells that carry a canopy, that is the ones the `f32::NAN` of an empty cell
/// has not been left in.
fn con_chioma(r: &ombra::derivazione::Raster) -> usize {
    r.iter().filter(|v| !v.is_nan()).count()
}

/// The canopy layer of a Derivazione called `nome`, which must be there.
fn strato<'a>(d: &'a RasterDiScenario, nome: &str) -> &'a StratoDiChioma {
    d.strati_di_chioma
        .iter()
        .find(|strato| strato.nome == nome)
        .unwrap_or_else(|| {
            panic!(
                "nessuno strato «{nome}»: la Derivazione ne porta {:?}",
                d.strati_di_chioma
                    .iter()
                    .map(|strato| strato.nome)
                    .collect::<Vec<_>>()
            )
        })
}

/// The layer in leaf: every tree in a Periodo with leaves, the evergreens alone
/// in one without.
fn chiome(d: &RasterDiScenario) -> &Raster {
    &strato(d, "chiome").chiome
}

fn zona_tronco(d: &RasterDiScenario) -> &Raster {
    &strato(d, "chiome").zona_tronco
}

#[test]
fn un_rettangolo_oltre_il_bordo_copre_solo_le_celle_dentro() {
    let mut s = scenario(vec![0.0; 9]);
    // Far past every side of a 3 × 3 metre grid, and starting outside it.
    s.edifici.push(edificio(
        4.0,
        vec![rettangolo(-100.0, -100.0, 100.0, 100.0)],
    ));
    let d = deriva(&griglia(3, 3), &s, &estate()).unwrap();
    assert_eq!(d.scelte.celle_costruite, 9);
    assert!(d.modello_di_superficie.iter().all(|&v| v == 4.0));
}

#[test]
fn un_rettangolo_tutto_fuori_non_copre_nulla() {
    let mut s = scenario(vec![0.0; 9]);
    s.edifici
        .push(edificio(4.0, vec![rettangolo(10.0, 10.0, 20.0, 20.0)]));
    let d = deriva(&griglia(3, 3), &s, &estate()).unwrap();
    assert_eq!(d.scelte.celle_costruite, 0);
    assert_eq!(d.scelte.rettangoli_degeneri, 0);
    assert!(d.modello_di_superficie.iter().all(|&v| v == 0.0));
}

#[test]
fn un_rettangolo_di_area_nulla_o_rovesciato_non_copre_e_viene_contato() {
    let mut s = scenario(vec![0.0; 9]);
    s.edifici.push(edificio(
        4.0,
        vec![
            rettangolo(1.0, 1.0, 1.0, 2.0), // zero width
            rettangolo(2.0, 2.0, 1.0, 1.0), // minimum and maximum swapped
            rettangolo(0.0, 2.0, 3.0, 0.0), // swapped on one axis only
        ],
    ));
    let d = deriva(&griglia(3, 3), &s, &estate()).unwrap();
    assert_eq!(d.scelte.rettangoli_degeneri, 3);
    assert_eq!(d.scelte.celle_costruite, 0);
    assert!(d.modello_di_superficie.iter().all(|&v| v == 0.0));
}

#[test]
fn due_rettangoli_che_condividono_un_lato_coprono_ogni_cella_una_volta() {
    // The shared side sits at x = 2.5, that is on the centre of the third cell:
    // a closed interval would hand that cell to both rectangles, a half-open one
    // hands it to the eastern rectangle alone. The western building is the taller
    // of the two, so a double coverage would leave 5.0 where 3.0 belongs.
    let mut s = scenario(vec![0.0; 4]);
    s.edifici
        .push(edificio(5.0, vec![rettangolo(0.5, 0.0, 2.5, 1.0)]));
    s.edifici
        .push(edificio(3.0, vec![rettangolo(2.5, 0.0, 4.0, 1.0)]));
    let d = deriva(&griglia(4, 1), &s, &estate()).unwrap();
    assert_eq!(
        d.modello_di_superficie
            .iter()
            .copied()
            .collect::<Vec<f32>>(),
        vec![5.0, 5.0, 3.0, 3.0]
    );
    assert_eq!(d.scelte.celle_costruite, 4);
}

#[test]
fn una_cella_appartiene_al_rettangolo_che_contiene_il_suo_centro() {
    // Corners instead of centres would cover cells 1 and 2 rather than 0 and 1.
    let mut s = scenario(vec![0.0; 4]);
    s.edifici
        .push(edificio(2.0, vec![rettangolo(0.5, 0.0, 2.5, 1.0)]));
    let d = deriva(&griglia(4, 1), &s, &estate()).unwrap();
    assert_eq!(
        d.modello_di_superficie
            .iter()
            .copied()
            .collect::<Vec<f32>>(),
        vec![2.0, 2.0, 0.0, 0.0]
    );
}

#[test]
fn un_albero_sul_confine_fra_due_celle_va_in_una_sola() {
    // x = 1.0 is the side shared by cell 0 and cell 1: the rule gives it to the
    // cell whose minimum it is, the eastern one.
    let mut s = scenario(vec![0.0; 3]);
    s.alberi.push(albero("020027", (1.0, 0.5), 10.0, 0.5));
    let d = deriva(&griglia(3, 1), &s, &estate()).unwrap();
    assert_eq!(chiome(&d)[[0, 1]], 10.0);
    assert!(chiome(&d)[[0, 0]].is_nan() && chiome(&d)[[0, 2]].is_nan());
    assert_eq!(d.scelte.celle_con_chioma, 1);
    assert_eq!(d.scelte.oggetti_fuori_griglia, 0);
}

#[test]
fn un_albero_fuori_dalla_griglia_e_contato() {
    let mut s = scenario(vec![0.0; 4]);
    s.alberi.push(albero("020027", (-0.5, 0.5), 10.0, 0.5)); // west of the grid
    s.alberi.push(albero("020027", (0.5, 9.0), 10.0, 0.5)); // north of it
    s.alberi.push(albero("020027", (0.5, 0.5), 10.0, 0.5)); // inside
    let d = deriva(&griglia(2, 2), &s, &estate()).unwrap();
    assert_eq!(d.scelte.oggetti_fuori_griglia, 2);
    assert_eq!(d.scelte.celle_con_chioma, 1);
}

#[test]
fn un_terreno_di_lunghezza_sbagliata_diventa_piatto_e_viene_registrato() {
    let s = scenario(vec![7.0, 7.0]); // two values for nine cells
    let d = deriva(&griglia(3, 3), &s, &estate()).unwrap();
    assert_eq!(d.scelte.terreno_sostituito, Some(2));
    assert!(d.modello_di_terreno.iter().all(|&v| v == 0.0));
    assert_eq!(d.modello_di_terreno.dim(), (3, 3));
}

#[test]
fn un_terreno_della_lunghezza_giusta_non_viene_sostituito() {
    let s = scenario(vec![1.0, 2.0, 3.0, 4.0]);
    let d = deriva(&griglia(2, 2), &s, &estate()).unwrap();
    assert_eq!(d.scelte.terreno_sostituito, None);
    assert_eq!(
        d.modello_di_terreno.iter().copied().collect::<Vec<f32>>(),
        vec![1.0, 2.0, 3.0, 4.0]
    );
}

#[test]
fn uno_scenario_senza_alberi_non_porta_nessuno_strato() {
    let s = scenario(vec![0.0; 4]);
    let d = deriva(&griglia(2, 2), &s, &inverno()).unwrap();
    assert_eq!(d.scelte.chiome_spogliate, 0);
    assert_eq!(d.scelte.celle_con_chioma, 0);
    // No layer at all, and not an empty one: an empty layer would cost the
    // Motore a whole march to find out that nothing casts anything.
    assert!(d.strati_di_chioma.is_empty());
}

#[test]
fn i_decidui_passano_allo_strato_spoglio_nel_periodo_senza_foglie() {
    let mut s = scenario(vec![0.0; 4]);
    s.alberi.push(albero("020060", (0.5, 0.5), 15.0, 0.35)); // London Plane
    s.alberi.push(albero("0000PR", (1.5, 0.5), 12.0, 0.35)); // Tilia
    let d = deriva(&griglia(2, 2), &s, &inverno()).unwrap();
    assert_eq!(d.scelte.chiome_spogliate, 2);
    // The geometry does not change with the season, only the opacity does: the
    // same two cells carry a canopy in January as in July.
    assert_eq!(d.scelte.celle_con_chioma, 2);
    // Row 1 is the southern one: both trees stand at y = 0.5.
    let spoglie = strato(&d, "chiome spoglie");
    assert_eq!(spoglie.chiome[[1, 0]], 15.0);
    assert_eq!(spoglie.chiome[[1, 1]], 12.0);
    assert_eq!(spoglie.trasmissivita, TRASMISSIVITA_SENZA_FOGLIE);
    // Nothing is left in leaf, so that layer is not built at all.
    assert_eq!(
        d.strati_di_chioma
            .iter()
            .map(|strato| strato.nome)
            .collect::<Vec<_>>(),
        vec!["chiome spoglie"]
    );

    let estiva = deriva(&griglia(2, 2), &s, &estate()).unwrap();
    assert_eq!(estiva.scelte.chiome_spogliate, 0);
    assert_eq!(estiva.scelte.celle_con_chioma, 2);
    assert_eq!(chiome(&estiva)[[1, 0]], 15.0);
    assert_eq!(
        strato(&estiva, "chiome").trasmissivita,
        TRASMISSIVITA_CON_FOGLIE
    );
}

#[test]
fn d_inverno_sempreverdi_e_decidui_stanno_in_due_strati_distinti() {
    // The reason there are layers at all: one transmissivity cannot say both
    // "pine" and "bare plane tree", and the Motore reports which cells are in
    // the shade of a canopy, never of which canopy.
    let mut s = scenario(vec![0.0; 4]);
    s.alberi.push(albero("020027", (0.5, 0.5), 15.0, 0.45)); // Pine
    s.alberi.push(albero("020060", (1.5, 0.5), 15.0, 0.35)); // London Plane
    let d = deriva(&griglia(2, 2), &s, &inverno()).unwrap();
    assert_eq!(d.scelte.chiome_spogliate, 1);
    assert_eq!(d.scelte.celle_con_chioma, 2);
    assert_eq!(d.strati_di_chioma.len(), 2);
    assert_eq!(chiome(&d)[[1, 0]], 15.0);
    assert!(chiome(&d)[[1, 1]].is_nan());
    assert!(strato(&d, "chiome spoglie").chiome[[1, 0]].is_nan());
    assert_eq!(strato(&d, "chiome spoglie").chiome[[1, 1]], 15.0);
}

#[test]
fn un_sempreverde_e_un_deciduo_sulla_stessa_cella_sono_una_cella_sola() {
    // Two layers over one cell: the cell is shaded twice and counted once.
    let mut s = scenario(vec![0.0]);
    s.alberi.push(albero("020027", (0.5, 0.5), 15.0, 0.45)); // Pine
    s.alberi.push(albero("020060", (0.5, 0.5), 12.0, 0.35)); // London Plane
    let d = deriva(&griglia(1, 1), &s, &inverno()).unwrap();
    assert_eq!(d.strati_di_chioma.len(), 2);
    assert_eq!(d.scelte.celle_con_chioma, 1);
}

#[test]
fn un_sempreverde_resta_nello_strato_in_foglia_senza_foglie() {
    let mut s = scenario(vec![0.0; 4]);
    s.alberi.push(albero("020027", (0.5, 0.5), 15.0, 0.45)); // Pine
    let d = deriva(&griglia(2, 2), &s, &inverno()).unwrap();
    assert_eq!(d.scelte.chiome_spogliate, 0);
    assert_eq!(d.scelte.celle_con_chioma, 1);
    assert_eq!(strato(&d, "chiome").trasmissivita, TRASMISSIVITA_CON_FOGLIE);
}

#[test]
fn le_altezze_sono_assolute_e_la_zona_tronco_e_una_frazione_della_chioma() {
    let mut s = scenario(vec![2.0]);
    s.edifici
        .push(edificio(6.0, vec![rettangolo(0.0, 0.0, 1.0, 1.0)]));
    s.alberi.push(albero("020027", (0.5, 0.5), 12.0, 0.25));
    let d = deriva(&griglia(1, 1), &s, &estate()).unwrap();
    assert_eq!(d.modello_di_terreno[[0, 0]], 2.0);
    assert_eq!(d.modello_di_superficie[[0, 0]], 8.0);
    assert_eq!(chiome(&d)[[0, 0]], 14.0);
    assert_eq!(zona_tronco(&d)[[0, 0]], 5.0);
}

#[test]
fn due_alberi_sulla_stessa_cella_lasciano_la_chioma_piu_alta_e_il_suo_tronco() {
    let mut s = scenario(vec![0.0]);
    s.alberi.push(albero("020027", (0.5, 0.5), 20.0, 0.8));
    s.alberi.push(albero("020027", (0.5, 0.5), 10.0, 0.2));
    let d = deriva(&griglia(1, 1), &s, &estate()).unwrap();
    assert_eq!(chiome(&d)[[0, 0]], 20.0);
    assert_eq!(zona_tronco(&d)[[0, 0]], 16.0);
    assert_eq!(d.scelte.celle_con_chioma, 1);

    // The same two trees in the other order must give the same raster.
    s.alberi.reverse();
    let girato = deriva(&griglia(1, 1), &s, &estate()).unwrap();
    assert_eq!(chiome(&girato), chiome(&d));
    assert_eq!(zona_tronco(&girato), zona_tronco(&d));
}

#[test]
fn la_riga_zero_e_a_nord() {
    // Terrain is written row 0 northernmost; the building covers the southern
    // metre and the tree stands in the northern one. A north-south flip swaps
    // both. The building is deliberately off the cell of the origin: standing on
    // it, a height taken from the wrong terrain would still look right.
    let mut s = scenario(vec![9.0, 1.0]);
    s.edifici
        .push(edificio(1.0, vec![rettangolo(0.0, 0.0, 1.0, 1.0)]));
    s.alberi.push(albero("020027", (0.5, 1.5), 3.0, 0.5));
    let d = deriva(&griglia(1, 2), &s, &estate()).unwrap();
    assert_eq!(
        d.modello_di_terreno.iter().copied().collect::<Vec<f32>>(),
        vec![9.0, 1.0]
    );
    assert_eq!(
        d.modello_di_superficie
            .iter()
            .copied()
            .collect::<Vec<f32>>(),
        vec![9.0, 2.0]
    );
    assert_eq!(chiome(&d)[[0, 0]], 12.0);
    assert!(chiome(&d)[[1, 0]].is_nan());
}

#[test]
fn le_classi_di_superficie_seguono_la_stessa_regola_di_copertura() {
    let mut s = scenario(vec![0.0; 4]);
    s.superfici.push(Superficie {
        tipo: TipoSuperficie::Erba,
        impronta: vec![rettangolo(0.0, 0.0, 1.0, 1.0)],
    });
    s.superfici.push(Superficie {
        tipo: TipoSuperficie::Acqua,
        impronta: vec![rettangolo(1.0, 0.0, 2.0, 1.0)],
    });
    s.superfici.push(Superficie {
        tipo: TipoSuperficie::Pavimentato,
        impronta: vec![rettangolo(0.0, 1.0, 1.0, 2.0)],
    });
    let d = deriva(&griglia(2, 2), &s, &estate()).unwrap();
    assert_eq!(
        d.classi_di_superficie.iter().copied().collect::<Vec<u8>>(),
        vec![
            CLASSE_PAVIMENTATO,
            CLASSE_NESSUNA,
            CLASSE_ERBA,
            CLASSE_ACQUA
        ]
    );
}

#[test]
fn un_passo_diverso_da_un_metro_sposta_i_confini_delle_celle() {
    // Cell centres at 0.25, 0.75, 1.25 and 1.75 m. The rectangle takes the two
    // middle cells; read in cells instead of metres it would take the first two.
    // The minimum also sits between the centre of cell 0 and the centre of cell
    // 1, where rounding to the nearest cell and rounding up disagree.
    let mut s = scenario(vec![0.0; 4]);
    s.edifici
        .push(edificio(3.0, vec![rettangolo(0.35, 0.0, 1.6, 0.5)]));
    s.alberi.push(albero("020027", (1.75, 0.25), 10.0, 0.5));
    let d = deriva(&griglia_di_passo(4, 1, 0.5), &s, &estate()).unwrap();
    assert_eq!(
        d.modello_di_superficie
            .iter()
            .copied()
            .collect::<Vec<f32>>(),
        vec![0.0, 3.0, 3.0, 0.0]
    );
    assert_eq!(d.scelte.celle_costruite, 2);
    assert_eq!(chiome(&d)[[0, 3]], 10.0);
    assert_eq!(d.scelte.celle_con_chioma, 1);
}

#[test]
fn un_estremo_sul_centro_di_una_cella_e_incluso_al_minimo_ed_escluso_al_massimo() {
    // 1.05 m is exactly the centre of cell 3 of a 0.3 m grid, and the division
    // that finds it lands a few ulp above the whole number: unsnapped, the
    // minimum the rule declares included falls out of the coverage.
    let mut s = scenario(vec![0.0; 6]);
    s.edifici
        .push(edificio(2.0, vec![rettangolo(1.05, 0.0, 1.8, 0.3)]));
    let d = deriva(&griglia_di_passo(6, 1, 0.3), &s, &estate()).unwrap();
    assert_eq!(
        d.modello_di_superficie
            .iter()
            .copied()
            .collect::<Vec<f32>>(),
        vec![0.0, 0.0, 0.0, 2.0, 2.0, 2.0]
    );

    // The mirror case: 2.10 m is the centre of cell 3 of a 0.6 m grid, and the
    // maximum the rule declares excluded must stay excluded.
    let mut s = scenario(vec![0.0; 4]);
    s.edifici
        .push(edificio(2.0, vec![rettangolo(0.0, 0.0, 2.1, 0.6)]));
    let d = deriva(&griglia_di_passo(4, 1, 0.6), &s, &estate()).unwrap();
    assert_eq!(
        d.modello_di_superficie
            .iter()
            .copied()
            .collect::<Vec<f32>>(),
        vec![2.0, 2.0, 2.0, 0.0]
    );
}

#[test]
fn un_albero_sul_confine_di_celle_strette_va_nella_cella_orientale() {
    // x = 0.3 m is the side between cell 2 and cell 3 of a 0.1 m grid, and
    // 0.3 / 0.1 lands a few ulp below 3: unsnapped the tree drifts west, against
    // the rule.
    let mut s = scenario(vec![0.0; 4]);
    s.alberi.push(albero("020027", (0.3, 0.05), 10.0, 0.5));
    let d = deriva(&griglia_di_passo(4, 1, 0.1), &s, &estate()).unwrap();
    assert_eq!(chiome(&d)[[0, 3]], 10.0);
    assert_eq!(d.scelte.celle_con_chioma, 1);
    assert_eq!(d.scelte.oggetti_fuori_griglia, 0);
}

#[test]
fn due_edifici_sulla_stessa_cella_lasciano_il_piu_alto() {
    let mut s = scenario(vec![0.0]);
    let impronta = || vec![rettangolo(0.0, 0.0, 1.0, 1.0)];
    s.edifici.push(edificio(9.0, impronta()));
    s.edifici.push(edificio(4.0, impronta()));
    let d = deriva(&griglia(1, 1), &s, &estate()).unwrap();
    assert_eq!(d.modello_di_superficie[[0, 0]], 9.0);
    assert_eq!(d.scelte.celle_costruite, 1);

    // The same two in the other order must give the same raster.
    s.edifici.reverse();
    let girato = deriva(&griglia(1, 1), &s, &estate()).unwrap();
    assert_eq!(girato.modello_di_superficie, d.modello_di_superficie);

    // Two of the same height are one building of that height, not a tower of two.
    let mut s = scenario(vec![0.0]);
    s.edifici.push(edificio(6.0, impronta()));
    s.edifici.push(edificio(6.0, impronta()));
    let d = deriva(&griglia(1, 1), &s, &estate()).unwrap();
    assert_eq!(d.modello_di_superficie[[0, 0]], 6.0);
}

#[test]
fn due_chiome_di_pari_altezza_non_dipendono_dall_ordine() {
    let mut s = scenario(vec![0.0]);
    s.alberi.push(albero("020027", (0.5, 0.5), 10.0, 0.2));
    s.alberi.push(albero("020027", (0.5, 0.5), 10.0, 0.8));
    let d = deriva(&griglia(1, 1), &s, &estate()).unwrap();
    s.alberi.reverse();
    let girato = deriva(&griglia(1, 1), &s, &estate()).unwrap();
    assert_eq!(chiome(&d)[[0, 0]], 10.0);
    assert_eq!(chiome(&girato), chiome(&d));
    // The deeper canopy of the two keeps its shade.
    assert_eq!(zona_tronco(&d)[[0, 0]], 2.0);
    assert_eq!(zona_tronco(&girato), zona_tronco(&d));
}

#[test]
fn un_terreno_sotto_il_datum_lascia_vuote_le_celle_senza_chioma() {
    // Absolute heights and a terrain below the datum: a cell with no tree that
    // held 0.0 would be a canopy five metres over the ground.
    let mut s = scenario(vec![-5.0, -5.0]);
    s.alberi.push(albero("020027", (0.5, 0.5), 3.0, 0.5));
    let d = deriva(&griglia(2, 1), &s, &estate()).unwrap();
    assert_eq!(chiome(&d)[[0, 0]], -2.0);
    assert!(chiome(&d)[[0, 1]].is_nan(), "{}", chiome(&d)[[0, 1]]);
    assert!(
        zona_tronco(&d)[[0, 1]].is_nan(),
        "{}",
        zona_tronco(&d)[[0, 1]]
    );
    assert_eq!(d.scelte.celle_con_chioma, 1);
}

#[test]
fn due_superfici_sovrapposte_lasciano_l_ultima() {
    let mut s = scenario(vec![0.0]);
    let impronta = || vec![rettangolo(0.0, 0.0, 1.0, 1.0)];
    s.superfici.push(Superficie {
        tipo: TipoSuperficie::Erba,
        impronta: impronta(),
    });
    s.superfici.push(Superficie {
        tipo: TipoSuperficie::Acqua,
        impronta: impronta(),
    });
    let d = deriva(&griglia(1, 1), &s, &estate()).unwrap();
    assert_eq!(d.classi_di_superficie[[0, 0]], CLASSE_ACQUA);

    s.superfici.reverse();
    let girato = deriva(&griglia(1, 1), &s, &estate()).unwrap();
    assert_eq!(girato.classi_di_superficie[[0, 0]], CLASSE_ERBA);
}

#[test]
fn un_rettangolo_degenere_di_una_superficie_e_contato() {
    let mut s = scenario(vec![0.0; 2]);
    s.superfici.push(Superficie {
        tipo: TipoSuperficie::Erba,
        impronta: vec![
            rettangolo(0.0, 0.0, 0.0, 1.0), // zero width
            rettangolo(2.0, 1.0, 1.0, 0.0), // minimum and maximum swapped
            rettangolo(1.0, 0.0, 2.0, 1.0), // sound, so the loop is not skipped
        ],
    });
    let d = deriva(&griglia(2, 1), &s, &estate()).unwrap();
    assert_eq!(d.scelte.rettangoli_degeneri, 2);
    assert_eq!(
        d.classi_di_superficie.iter().copied().collect::<Vec<u8>>(),
        vec![CLASSE_NESSUNA, CLASSE_ERBA]
    );
}

#[test]
fn il_terreno_nudo_ha_la_sua_classe() {
    let mut s = scenario(vec![0.0; 2]);
    s.superfici.push(Superficie {
        tipo: TipoSuperficie::TerrenoNudo,
        impronta: vec![rettangolo(0.0, 0.0, 1.0, 1.0)],
    });
    let d = deriva(&griglia(2, 1), &s, &estate()).unwrap();
    assert_eq!(
        d.classi_di_superficie.iter().copied().collect::<Vec<u8>>(),
        vec![CLASSE_TERRENO_NUDO, CLASSE_NESSUNA]
    );
}

#[test]
fn una_griglia_di_una_cella_funziona() {
    let s = scenario(vec![3.0]);
    let d = deriva(&griglia(1, 1), &s, &estate()).unwrap();
    assert_eq!(d.modello_di_superficie.dim(), (1, 1));
    assert_eq!(d.modello_di_superficie[[0, 0]], 3.0);
}

#[test]
fn una_griglia_che_non_sta_in_un_usize_e_rifiutata() {
    let g = griglia(usize::MAX, 2);
    let s = scenario(Vec::new());
    let errore = deriva(&g, &s, &estate()).unwrap_err();
    assert!(
        errore.to_string().contains(&usize::MAX.to_string()),
        "the message must name the grid it refuses: {errore}"
    );
}

#[test]
fn una_data_impossibile_tiene_le_foglie() {
    // 30 February has no day of the year. Removing shade the model cannot
    // justify is the worse of the two errors, so the canopy stays.
    let impossibile = periodo(2, 30);
    assert_eq!(impossibile.inizio.giorno_dell_anno(), None);
    assert_eq!(Stagione::da_periodo(&impossibile), Stagione::ConFoglie);

    let mut s = scenario(vec![0.0]);
    s.alberi.push(albero("020060", (0.5, 0.5), 15.0, 0.35));
    let d = deriva(&griglia(1, 1), &s, &impossibile).unwrap();
    assert_eq!(d.scelte.chiome_spogliate, 0);
    assert_eq!(chiome(&d)[[0, 0]], 15.0);
}

#[test]
fn la_stagione_si_decide_dalla_finestra_con_foglie_della_derivazione() {
    // Day 100 to day 300, day 300 included: `src/derivazione.rs` names the source
    // of the window and says the inclusive end is our own choice.
    assert_eq!(Stagione::da_periodo(&periodo(4, 10)), Stagione::ConFoglie); // day 100
    assert_eq!(Stagione::da_periodo(&periodo(4, 9)), Stagione::SenzaFoglie); // day 99
    assert_eq!(Stagione::da_periodo(&periodo(10, 27)), Stagione::ConFoglie); // day 300
    assert_eq!(
        Stagione::da_periodo(&periodo(10, 28)),
        Stagione::SenzaFoglie
    ); // day 301
}

#[test]
fn il_caso_di_riferimento_deriva_in_entrambe_le_stagioni() {
    let progetto = ombra::progetto::leggi("casi/bastia/progetto").unwrap();
    let estivo: Vec<RasterDiScenario> = progetto
        .scenari
        .iter()
        .map(|s| deriva(&progetto.griglia, s, &periodo(7, 15)).unwrap())
        .collect();
    let invernale: Vec<RasterDiScenario> = progetto
        .scenari
        .iter()
        .map(|s| deriva(&progetto.griglia, s, &periodo(1, 15)).unwrap())
        .collect();
    let celle = progetto.griglia.celle().unwrap();
    for (estivo, invernale) in estivo.iter().zip(&invernale) {
        assert_eq!(estivo.modello_di_superficie.len(), celle);
        assert_eq!(estivo.scelte.terreno_sostituito, None);
        assert_eq!(estivo.scelte.oggetti_fuori_griglia, 0);
        assert_eq!(estivo.scelte.rettangoli_degeneri, 0);
        assert!(estivo.scelte.celle_costruite > 0);
        // The winter layer in leaf holds the evergreens alone, so it is the
        // sparser one — but no canopy is lost: the same cells carry a tree in
        // January as in July, and what changed is how much light gets through.
        assert!(
            con_chioma(chiome(invernale)) < con_chioma(chiome(estivo)),
            "d'inverno lo strato in foglia deve essere il più rado"
        );
        assert_eq!(
            invernale.scelte.celle_con_chioma,
            estivo.scelte.celle_con_chioma
        );
        assert_eq!(invernale.strati_di_chioma.len(), 2);
        assert_eq!(estivo.strati_di_chioma.len(), 1);
        assert!(invernale.scelte.chiome_spogliate > 0);
        assert_eq!(estivo.scelte.chiome_spogliate, 0);
    }
}

// --- Chiome riunite ---------------------------------------------------------

/// A canopy layer written by hand on one row: per cell the canopy top and the
/// top of the trunk zone, or `None` where the layer has no tree.
fn strato_a_mano(celle: &[Option<(f32, f32)>]) -> StratoDiChioma {
    let riga = |quale: fn((f32, f32)) -> f32| {
        Raster::from_shape_fn((1, celle.len()), |(_, colonna)| {
            celle[colonna].map_or(f32::NAN, quale)
        })
    };
    StratoDiChioma {
        nome: "prova",
        trasmissivita: TRASMISSIVITA_CON_FOGLIE,
        chiome: riga(|(chioma, _)| chioma),
        zona_tronco: riga(|(_, tronco)| tronco),
    }
}

/// The cells of a raster with the empty ones told apart from every number:
/// `==` on the rasters themselves would call two empty cells different.
fn celle(r: &Raster) -> Vec<Option<f32>> {
    r.iter().map(|&v| (!v.is_nan()).then_some(v)).collect()
}

#[test]
fn le_chiome_riunite_tengono_la_cima_piu_alta_e_la_zona_tronco_piu_bassa() {
    // Not the rule of two trees in one layer, where the trunk zone follows the
    // taller canopy: by that rule the first cell would read 8, and everything
    // between 3 and 8 metres that the lower canopy fills would be open air.
    let a = strato_a_mano(&[Some((10.0, 3.0)), Some((10.0, 3.0)), None, None]);
    let b = strato_a_mano(&[Some((14.0, 8.0)), None, Some((6.0, 2.0)), None]);

    let riunite = ChiomeRiunite::da_strati(&[a.clone(), b.clone()])
        .expect("due Strati di chioma hanno delle Chiome riunite");
    assert_eq!(
        celle(&riunite.chiome),
        [Some(14.0), Some(10.0), Some(6.0), None]
    );
    assert_eq!(
        celle(&riunite.zona_tronco),
        [Some(3.0), Some(3.0), Some(2.0), None]
    );

    let girate =
        ChiomeRiunite::da_strati(&[b, a]).expect("due Strati di chioma hanno delle Chiome riunite");
    assert_eq!(
        (celle(&girate.chiome), celle(&girate.zona_tronco)),
        (celle(&riunite.chiome), celle(&riunite.zona_tronco)),
        "le Chiome riunite dipendono dall'ordine degli Strati"
    );
}

#[test]
fn senza_strati_non_ci_sono_chiome_riunite_e_con_uno_solo_sono_le_sue() {
    assert!(
        ChiomeRiunite::da_strati(&[]).is_none(),
        "delle Chiome riunite senza nessuno Strato di chioma"
    );

    let solo = strato_a_mano(&[Some((10.0, 3.0)), None]);
    let riunite = ChiomeRiunite::da_strati(std::slice::from_ref(&solo))
        .expect("uno Strato di chioma ha delle Chiome riunite");
    assert_eq!(celle(&riunite.chiome), celle(&solo.chiome));
    assert_eq!(celle(&riunite.zona_tronco), celle(&solo.zona_tronco));
}

// --- Trasmissività e svfalfa ------------------------------------------------

#[test]
fn senza_chiome_la_trasmissivita_lungo_il_raggio_vale_uno() {
    let t = trasmissivita_lungo_il_raggio((3, 4), &[], &[]);
    assert_eq!(t.dim(), (3, 4));
    assert!(t.iter().all(|&v| v == 1.0), "{t}");
}

#[test]
fn il_raggio_attraverso_due_strati_e_il_prodotto() {
    let strato = |trasmissivita| StratoDiChioma {
        trasmissivita,
        ..strato_a_mano(&[None, None, None])
    };
    let strati = [
        strato(TRASMISSIVITA_CON_FOGLIE),
        strato(TRASMISSIVITA_SENZA_FOGLIE),
    ];
    // Cell 0: shaded by both layers; cell 1: by the bare one only; cell 2: by none.
    let ombre = [
        Raster::from_shape_vec((1, 3), vec![1.0, 0.0, 0.0]).unwrap(),
        Raster::from_shape_vec((1, 3), vec![1.0, 1.0, 0.0]).unwrap(),
    ];
    let t = trasmissivita_lungo_il_raggio((1, 3), &strati, &ombre);
    let atteso = [
        TRASMISSIVITA_CON_FOGLIE * TRASMISSIVITA_SENZA_FOGLIE,
        TRASMISSIVITA_SENZA_FOGLIE,
        1.0,
    ];
    for (cella, (&v, a)) in t.iter().zip(atteso).enumerate() {
        assert!((v - a).abs() < 1e-7, "cella {cella}: {v}, atteso {a}");
    }
}

/// A sky pass with only the two fields `svfalfa` reads, `senza_chiome` and
/// `svf_veg`: every other field is NAN, so reading one of them turns the result
/// into NAN and the comparison fails.
fn passata_a_mano(svf: Raster, svf_veg: Raster) -> PassataDelCielo {
    let nan = Raster::from_elem(svf.dim(), f32::NAN);
    PassataDelCielo {
        sky_view_factor: SkyViewFactor {
            senza_chiome: svf,
            con_le_chiome: nan.clone(),
        },
        direzionali: Direzionali {
            svf_n: nan.clone(),
            svf_e: nan.clone(),
            svf_s: nan.clone(),
            svf_w: nan.clone(),
            svf_veg,
            svf_veg_n: nan.clone(),
            svf_veg_e: nan.clone(),
            svf_veg_s: nan.clone(),
            svf_veg_w: nan.clone(),
            svf_aveg: nan.clone(),
            svf_aveg_n: nan.clone(),
            svf_aveg_e: nan.clone(),
            svf_aveg_s: nan.clone(),
            svf_aveg_w: nan.clone(),
        },
        matrici: None,
        detrazione: nan.clone(),
        volta_coperta: nan,
    }
}

/// Distance in representable `f32` between two non-negative values.
fn ulp(a: f32, b: f32) -> u32 {
    a.to_bits().abs_diff(b.to_bits())
}

#[test]
fn svfalfa_coincide_con_monte() {
    let (_, campi) = comune::leggi_campo("svfalfa");
    let strato = |i: usize| Raster::from_shape_fn((11, 11), |(r, c)| campi[[i, r, c]]);
    let calcolato = svfalfa(&passata_a_mano(strato(0), strato(1)));
    let atteso = strato(2);
    let scarto = calcolato
        .iter()
        .zip(&atteso)
        .map(|(&a, &b)| ulp(a, b))
        .max()
        .unwrap();
    // Largest gap measured, aarch64-apple-darwin: 0 ulp over the 121 cells of the record; 2 ulp is the cap
    // for a libm that rounds `asinf` differently.
    assert!(scarto <= 2, "svfalfa si scosta da monte di {scarto} ulp");
}
