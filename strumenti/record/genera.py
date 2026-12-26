"""Write the upstream records in tests/record/ from the solweig wheel at the pin.

Run by hand, never in CI:

    ~/.cache/ombra-record/bin/python -I strumenti/record/genera.py <part>|tutto

`S:<path>:<line>` cites the solweig repository at PIN. Every output value
comes from a call into the wheel, or from upstream lines recomposed here and
cited as `S:` (scalari, the timestep_dec of stato). The inputs, the synthetic
EPW hours and the `costruite` layer of muri among them, are defined here and
sit next to the outputs in the same record. The part `bastia` is the exception
on the inputs: it reads OMBRA's export in tests/record/ingressi/, the Bastia
Progetto and the two synthetic EPW files, and records the sha256 of each. It
also turns the Muri near the edge, which the wheel orients wrong.

The part `meteo-48-ore` (also run by `tutto`) is the exception: it writes the two
EPW files casi/bastia/meteo-48-ore-*.epw, not a record, and their hours are
hand estimates, not wheel output.
"""

import sys

# Before any third-party import: without -I the script's folder and the
# environment could put another numpy or solweig on the path.
if __name__ == "__main__" and not sys.flags.isolated:
    raise SystemExit("genera.py: run it with python -I")

import hashlib
import json
import math
import tomllib
from datetime import date, datetime, timedelta
from importlib.metadata import version
from pathlib import Path
from types import SimpleNamespace

import numpy as np

WHEEL = "0.1.0b101"
PIN = "41840b74cd7c003f88dbde0c30fff736cb51bd5d"  # tag v0.1.0b101, the wheel's commit
RADICE = Path(__file__).resolve().parents[2]
CARTELLA = RADICE / "tests" / "record"


def verifica(condizione, messaggio):
    if not condizione:
        raise SystemExit(f"genera.py: {messaggio}")


# --- writers ---------------------------------------------------------------


def toml_valore(v, nan=False):
    """`nan=True` writes NaN as `nan`: only for a record that declares a missing value."""
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, float):
        if math.isnan(v):
            verifica(nan, "NaN is not a value a record can compare")
            return "nan"
        if math.isinf(v):
            return "inf" if v > 0 else "-inf"
        return repr(float(v))
    if isinstance(v, str):
        return json.dumps(v, ensure_ascii=False)
    if isinstance(v, list):
        return "[" + ", ".join(toml_valore(x, nan) for x in v) + "]"
    if isinstance(v, dict):
        return "{ " + ", ".join(f"{k} = {toml_valore(x, nan)}" for k, x in v.items()) + " }"
    raise TypeError(f"no TOML form for {type(v).__name__}: convert to a Python type first")


def scrivi_toml(nome, record, nan=False):
    """Top-level keys first, then a dict as [table] and a list of dicts as [[table]]."""
    righe, tabelle = [], []
    for k, v in record.items():
        if isinstance(v, dict):
            tabelle.append((f"[{k}]", [v]))
        elif isinstance(v, list) and v and all(isinstance(x, dict) for x in v):
            tabelle.append((f"[[{k}]]", v))
        else:
            righe.append(f"{k} = {toml_valore(v, nan)}")
    for testata, voci in tabelle:
        for voce in voci:
            righe += ["", testata] + [f"{k} = {toml_valore(x, nan)}" for k, x in voce.items()]
    testo = "\n".join(righe).lstrip("\n") + "\n"
    # NaN != NaN, so a record with NaN cannot compare with ==; JSON writes it as NaN on both sides.
    letto = tomllib.loads(testo)
    uguale = json.dumps(letto, sort_keys=True) == json.dumps(record, sort_keys=True) if nan else letto == record
    verifica(uguale, f"{nome}: the TOML does not read back as written")
    (CARTELLA / f"{nome}.toml").write_text(testo, encoding="utf-8")


def scrivi_campo(nome, intestazione, strati, extra, nan=False):
    """`<nome>.f32`: the layers stacked, little-endian f32, row-major, row 0 north."""
    pila = np.stack([np.asarray(a, dtype=np.float32) for a in strati.values()])
    byte = pila.astype("<f4").tobytes(order="C")
    (CARTELLA / f"{nome}.f32").write_bytes(byte)
    scrivi_toml(
        nome,
        {
            **intestazione,
            **extra,
            "strati": list(strati),
            "forma": list(pila.shape),
            "sha256": hashlib.sha256(byte).hexdigest(),
        },
        nan,
    )


def intestazione(parte, monte, nota=None):
    voce = {
        "pin": PIN,
        "wheel": f"solweig=={WHEEL}",
        "numpy": np.__version__,
        "comando": f"python -I strumenti/record/genera.py {parte}",
        "monte": monte,
    }
    if nota:
        voce["nota"] = nota
    return voce


def scalare(x):
    """A value upstream may hand back as a 0-d array, read as weather.py:189 does."""
    return float(np.asarray(x).flat[0])


# --- sole ------------------------------------------------------------------


def sole():
    from solweig.models.location import Location
    from solweig.models.weather import Weather
    from solweig.physics import sun_position as sp
    from solweig.timeseries import _precompute_weather

    # 43.07 N 12.55 E is the plan's representative point for Bastia, neither the
    # EPW station (43.08, 12.50) nor the Griglia origin (12.56, 43.07); quota
    # 213 m is the station's, casi/bastia/valori-di-riferimento.toml:25.
    luoghi = {
        "bastia": Location(43.07, 12.55, 213.0, 1.0),
        "bastia-1830": Location(43.07, 12.55, 1830.0, 1.0),
        "bastia-0": Location(43.07, 12.55, 0.0, 1.0),
        "tromso": Location(69.65, 18.96, 0.0, 1.0),
        "sydney": Location(-33.87, 151.21, 0.0, 10.0),
    }
    richieste = [
        ("bastia", g, k * 0.5)
        for g in (date(2026, 6, 21), date(2026, 12, 21), date(2026, 3, 20))
        for k in range(49)
    ]
    richieste += [
        ("bastia-1830", date(2026, 6, 21), 12.0),
        ("bastia-0", date(2026, 6, 21), 12.0),
        # the same instant as 20/03 00:30, asked as a local hour past 24 of the day before
        ("bastia", date(2026, 3, 19), 24.5),
        ("tromso", date(2026, 6, 21), 0.0),
        ("tromso", date(2026, 6, 21), 24.0),
        ("sydney", date(2026, 6, 21), 12.0),
    ]

    altmax, casi = {}, []
    for nome, giorno, ora in richieste:
        luogo = luoghi[nome]
        istante = datetime(giorno.year, giorno.month, giorno.day) + timedelta(hours=ora)
        # the time dict of S:pysrc/solweig/models/weather.py:173-181
        chiamata = {
            "year": istante.year,
            "month": istante.month,
            "day": istante.day,
            "hour": istante.hour,
            "min": istante.minute,
            "sec": istante.second,
            "UTC": luogo.utc_offset,
        }
        # S:pysrc/solweig/physics/sun_position.py:8, on S:pysrc/solweig/models/location.py:225-231
        sun = sp.sun_position(dict(chiamata), luogo.to_sun_position_dict())
        chiave = (nome, istante.date())
        if chiave not in altmax:
            w = Weather(datetime=istante, ta=20.0, rh=50.0, global_rad=0.0)
            _precompute_weather([w], luogo)  # S:pysrc/solweig/timeseries.py:89-124
            altmax[chiave] = float(w.precomputed_altmax)
        casi.append(
            {
                "luogo": nome,
                "latitudine": luogo.latitude,
                "longitudine": luogo.longitude,
                "quota_m": luogo.altitude,
                "fuso_ore": luogo.utc_offset,
                "anno": giorno.year,
                "mese": giorno.month,
                "giorno": giorno.day,
                "ora_locale_h": ora,
                "chiamata": chiamata,
                "zenit": scalare(sun["zenith"]),
                "azimut": scalare(sun["azimuth"]),
                "altmax": altmax[chiave],
            }
        )

    scrivi_toml(
        "sole",
        {
            "intestazione": intestazione(
                "sole",
                [
                    "pysrc/solweig/physics/sun_position.py:8",
                    "pysrc/solweig/models/location.py:225-231",
                    "pysrc/solweig/models/weather.py:173-181",
                    "pysrc/solweig/timeseries.py:89-124",
                ],
                "No half-step offset: the sun at `chiamata` as given. `altmax` is the day of "
                "`chiamata`, which is the next day when `ora_locale_h` is at or past 24 (timeseries.py:92).",
            ),
            "caso": casi,
        },
    )


# --- scalari ---------------------------------------------------------------

# Synthetic EPW hours (ghi, dni, dhi in W/m2). Hour 5 is meant as the dawn, sun
# below the horizon at its centre with radiation measured above zero, and hour
# 20 of the overcast evening as a daytime hour with clearness under 0.95. Both
# are hand estimates of the sun at 15-16/07 in Bastia; `verifica` in scalari()
# stops the run if the wheel does not bear them out.
SERENO = {
    5: (12, 30, 10), 6: (95, 330, 45), 7: (260, 560, 75), 8: (430, 690, 95),
    9: (590, 770, 105), 10: (720, 820, 110), 11: (810, 850, 115), 12: (860, 865, 115),
    13: (865, 865, 115), 14: (825, 850, 115), 15: (735, 820, 110), 16: (610, 770, 105),
    17: (455, 690, 95), 18: (290, 570, 80), 19: (130, 380, 55), 20: (25, 110, 15),
}
COPERTO_LA_SERA = {16: (300, 40, 280), 17: (180, 10, 175), 18: (90, 0, 90), 19: (40, 0, 40), 20: (4, 0, 4)}


def ora_epw(anno, mese, giorno, ora, ta, rh, ghi, dni, dhi, pa):
    return {
        "anno": anno, "mese": mese, "giorno": giorno, "ora": ora,
        "temperatura_c": float(ta), "umidita_relativa": float(rh),
        "globale_orizzontale_wm2": float(ghi), "diretta_normale_wm2": float(dni),
        "diffusa_orizzontale_wm2": float(dhi), "pressione_pa": float(pa),
    }


def ore_estate():
    """48 hours from the Periodo estate (casi/bastia/progetto/periodi/estate.toml), evening of the 15th overcast."""
    ore = []
    for giorno, sera in ((15, COPERTO_LA_SERA), (16, {})):
        for ora in range(1, 25):
            ghi, dni, dhi = {**SERENO, **sera}.get(ora, (0, 0, 0))
            fase = math.cos(2 * math.pi * (ora - 15) / 24)
            ore.append(ora_epw(2021, 7, giorno, ora, round(24 + 6 * fase, 1), round(60 - 20 * fase), ghi, dni, dhi, 98600))
    return ore


def etichetta(r):
    """S:pysrc/solweig/io_epw.py:376-379: EPW hour 24 is midnight of the next day."""
    if r["ora"] == 24:
        return datetime(r["anno"], r["mese"], r["giorno"]) + timedelta(days=1)
    return datetime(r["anno"], r["mese"], r["giorno"], r["ora"])


def longitudine_al_tramonto(Location, sp):
    """A longitude where the centre of EPW hour 20 of 15/07/2021 has the sun between 0 and 0.01 degrees."""

    def altezza(lon):
        luogo = Location(43.07, lon, 213.0, 1.0)
        t = {"year": 2021, "month": 7, "day": 15, "hour": 19, "min": 30, "sec": 0, "UTC": 1.0}
        return 90.0 - scalare(sp.sun_position(t, luogo.to_sun_position_dict())["zenith"])

    a, b = 12.55, 25.0
    verifica(altezza(a) > 0 > altezza(b), "the sunset bracket does not straddle the horizon")
    for _ in range(200):
        m = (a + b) / 2
        h = altezza(m)
        if 0.002 < h < 0.008:
            return m
        a, b = (m, b) if h > 0 else (a, m)
    raise SystemExit("genera.py: no longitude puts the sun between 0 and 0.01 degrees")


def scalari():
    from solweig.models.location import Location
    from solweig.models.weather import Weather
    from solweig.physics import sun_position as sp
    from solweig.physics.clearnessindex_2013b import clearnessindex_2013b
    from solweig.physics.daylen import daylen
    from solweig.physics.diffusefraction import diffusefraction
    from solweig.timeseries import _precompute_weather

    bastia = Location(43.07, 12.55, 213.0, 1.0)
    tramonto = Location(43.07, longitudine_al_tramonto(Location, sp), 213.0, 1.0)
    serie = {
        "estate": (bastia, ore_estate()),
        "fine-anno": (bastia, [ora_epw(2021, 12, 31, 24, 2.0, 85, 0, 0, 0, 99500)]),
        "clearness-infinito": (
            tramonto,
            [ora_epw(2021, 7, 15, h, 25.0, 50, g, 0, g, 98600) for h, g in ((20, 5), (21, 0), (22, 0))],
        ),
    }

    casi = []
    for nome, (luogo, ore) in serie.items():
        # built as S:pysrc/solweig/models/weather.py:485-496 builds them, measured branch
        meteo = [
            Weather(
                datetime=etichetta(r),
                ta=r["temperatura_c"],
                rh=r["umidita_relativa"],
                global_rad=r["globale_orizzontale_wm2"],
                pressure=r["pressione_pa"] / 100.0,
                measured_direct_rad=r["diretta_normale_wm2"],
                measured_diffuse_rad=r["diffusa_orizzontale_wm2"],
            )
            for r in ore
        ]
        _precompute_weather(meteo, luogo)  # S:pysrc/solweig/timeseries.py:64-143, clearness from 1.0
        for r, w in zip(ore, meteo, strict=True):
            # the locals of S:pysrc/solweig/computation.py:308, :340-364, :384-385
            doy = w.datetime.timetuple().tm_yday  # :308
            _, _, _, snup = daylen(doy, luogo.latitude)  # :340
            dectime = (w.datetime.hour + w.datetime.minute / 60.0) / 24.0  # :341
            zen_deg = 90.0 - w.sun_altitude  # :342
            zen_rad = zen_deg * (np.pi / 180.0)  # :345
            sito = {"latitude": luogo.latitude, "longitude": luogo.longitude, "altitude": 0.0}  # :346-350
            i0, _, _, _, _ = clearnessindex_2013b(
                zen_rad, doy, w.ta, w.rh / 100.0, w.global_rad, sito, -999.0
            )  # :351-359
            if i0 > 0 and w.sun_altitude > 0:  # :360
                rad_i0, rad_d0 = diffusefraction(i0, w.sun_altitude, 1.0, w.ta, w.rh)  # :361
                rad_g0 = rad_i0 * np.sin(w.sun_altitude * np.pi / 180.0) + rad_d0  # :362
            else:
                rad_g0 = 0.0  # :364
            casi.append(
                {
                    "serie": nome,
                    "latitudine": luogo.latitude,
                    "longitudine": luogo.longitude,
                    "quota_m": luogo.altitude,
                    "fuso_ore": luogo.utc_offset,
                    **r,
                    "sun_azimuth": float(w.sun_azimuth),
                    "sun_altitude": float(w.sun_altitude),
                    "sun_zenith": float(w.sun_zenith),
                    "ta": float(w.ta),
                    "rh": float(w.rh),
                    "global_rad": float(w.global_rad),
                    "direct_rad": float(w.direct_rad),
                    "diffuse_rad": float(w.diffuse_rad),
                    "altmax": float(w.altmax),
                    "clearness_index": float(w.clearness_index),
                    "dectime": float(dectime),
                    "snup": float(snup),
                    "rad_g0": float(rad_g0),
                    "zen_deg": float(zen_deg),
                    "is_daytime": bool(w.sun_altitude > 0),  # :384
                    "jday": int(w.datetime.timetuple().tm_yday),  # :385
                }
            )

    # The synthetic hours are expected to produce the cases the plan asks for;
    # these checks confirm it on the wheel's numbers, or the record would
    # silently lack them.
    def caso(serie, giorno, ora):
        return next(c for c in casi if c["serie"] == serie and c["giorno"] == giorno and c["ora"] == ora)

    for giorno in (15, 16):
        verifica(
            any(c["serie"] == "estate" and c["giorno"] == giorno and c["sun_altitude"] <= 0 < c["global_rad"] for c in casi),
            f"no dawn hour on {giorno}/07: sun below the horizon with radiation above zero",
        )
    sera, notte = caso("estate", 15, 20), caso("estate", 16, 1)
    verifica(sera["sun_altitude"] > 0 and sera["clearness_index"] < 0.95, "15/07 hour 20 is not an overcast daytime hour")
    verifica(notte["clearness_index"] == sera["clearness_index"], "16/07 hour 1 does not carry the overcast clearness index")
    fine = caso("fine-anno", 31, 24)
    verifica(fine["jday"] == 1 and fine["dectime"] == 0.0, "31/12 hour 24 is not 1 January at midnight")
    alba, buio = caso("clearness-infinito", 15, 20), caso("clearness-infinito", 15, 21)
    verifica(0 < alba["sun_altitude"] < 0.01, "hour 20 of the infinite case has the sun outside (0, 0.01)")
    verifica(math.isinf(alba["clearness_index"]) and math.isinf(buio["clearness_index"]), "the infinite clearness index is not carried into the night")

    scrivi_toml(
        "scalari",
        {
            "intestazione": intestazione(
                "scalari",
                [
                    "pysrc/solweig/models/weather.py:236-252",
                    "pysrc/solweig/models/weather.py:485-496",
                    "pysrc/solweig/io_epw.py:376-379",
                    "pysrc/solweig/timeseries.py:64-143",
                    "pysrc/solweig/computation.py:308",
                    "pysrc/solweig/computation.py:340-364",
                    "pysrc/solweig/computation.py:384-385",
                ],
                "Synthetic EPW hours, measured branch. Each `serie` starts its clearness index from 1.0 "
                "(timeseries.py:138). dectime, snup, rad_g0, zen_deg, is_daytime and jday recompose the "
                "lines of computation.py cited in `monte`. patch_option is not here: upstream takes it "
                "from the shadow matrices (computation.py:519), built with 2 (models/surface.py:1413).",
            ),
            "caso": casi,
        },
    )


# --- suolo -----------------------------------------------------------------


def suolo():
    from solweig.models.surface import SurfaceData

    classi = [0, 1, 2, 5, 6, 7]
    superficie = SurfaceData(dsm=np.zeros((1, len(classi))), land_cover=np.array([classi]))
    alb, emis, tgk, tstart, tmaxlst = superficie.get_land_cover_properties()  # S:pysrc/solweig/models/surface.py:1913-1986
    casi = [
        {
            "classe": c,
            "albedo": float(alb[0, i]),
            "emissivita": float(emis[0, i]),
            "tgk": float(tgk[0, i]),
            "tstart": float(tstart[0, i]),
            "tmaxlst": float(tmaxlst[0, i]),
        }
        for i, c in enumerate(classi)
    ]
    scrivi_toml(
        "suolo",
        {
            "intestazione": intestazione(
                "suolo",
                ["pysrc/solweig/models/surface.py:1913-1986"],
                "The f32 grid values, widened to f64 exactly.",
            ),
            "caso": casi,
        },
    )


# --- muri ------------------------------------------------------------------


def casi_muri():
    """DSM and the Edificio heights above ground (costruite), row 0 north, 1 m cells."""

    def piano(righe, colonne, quota=0.0):
        return np.full((righe, colonne), quota, dtype=np.float32)

    casi = {}
    d = piano(20, 20)
    d[:, 10:] = 3.0
    casi["gradino"] = (d, piano(20, 20))
    d = piano(20, 20)
    d[:, 10:] = 1.0  # exactly the threshold
    casi["soglia"] = (d, piano(20, 20))
    d, k = piano(20, 20), piano(20, 20)
    d[10, 10] = k[10, 10] = 6.0
    casi["edificio-una-cella"] = (d, k)
    d, k = piano(20, 20), piano(20, 20)
    d[0:6, 7:12] = k[0:6, 7:12] = 6.0
    casi["edificio-sul-bordo"] = (d, k)
    d = piano(20, 20, 250.0)
    d[10:, :] = 252.0
    casi["gradino-del-terreno"] = (d, piano(20, 20))
    # At 1 m the filter leaves 4 rows/columns unprocessed north and west, 6 south
    # and east (vendor/solweig/src/wall_aspect.rs:174-177). Each Edificio has
    # walls inside that band and walls outside it.
    d, k = piano(32, 32), piano(32, 32)
    for r, c in ((slice(2, 7), slice(14, 18)), (slice(25, 30), slice(14, 18)),
                 (slice(14, 18), slice(2, 7)), (slice(14, 18), slice(25, 30))):
        d[r, c] = k[r, c] = 6.0
    casi["fascia-di-bordo"] = (d, k)
    casi["senza-edifici"] = (piano(20, 20, 213.0), piano(20, 20))
    return casi


def muri():
    from solweig.physics.wallalgorithms import filter1Goodwin_as_aspect_v3, findwalls

    passo_m = 1.0
    for nome, (dsm, costruite) in casi_muri().items():
        dsm_f32 = np.asarray(dsm, dtype=np.float32)
        # as S:pysrc/solweig/models/surface.py:1162-1165
        walls = findwalls(dsm_f32, 1.0)
        dirwalls = filter1Goodwin_as_aspect_v3(walls, 1.0 / passo_m, dsm_f32)
        scrivi_campo(
            f"muri-{nome}",
            intestazione(
                "muri",
                [
                    "pysrc/solweig/models/surface.py:1162-1165",
                    "pysrc/solweig/physics/wallalgorithms.py:10",
                    "pysrc/solweig/physics/wallalgorithms.py:61",
                ],
            ),
            {"dsm": dsm_f32, "costruite": costruite, "altezza": walls, "orientamento": dirwalls},
            {"passo_m": passo_m, "soglia_m": 1.0},
        )


# --- svfalfa ---------------------------------------------------------------


def svfalfa():
    import dataclasses

    from solweig.components.svf_resolution import resolve_svf
    from solweig.models.precomputed import SvfArrays

    # Every pair of svf and svf_veg in tenths: both sides of the clip at svf + svf_veg = 1.
    decimi = np.arange(11, dtype=np.float32) / np.float32(10)
    svf = np.repeat(decimi[:, None], 11, axis=1)
    svf_veg = np.repeat(decimi[None, :], 11, axis=0)
    campi = {f.name: (svf_veg if f.name.startswith("svf_veg") else svf) for f in dataclasses.fields(SvfArrays)}
    # S:pysrc/solweig/components/svf_resolution.py:22, :96-100, on S:pysrc/solweig/models/precomputed.py:29
    alfa = resolve_svf(SimpleNamespace(svf=SvfArrays(**campi)), None).svfalfa
    scrivi_campo(
        "svfalfa",
        intestazione(
            "svfalfa",
            [
                "pysrc/solweig/components/svf_resolution.py:22",
                "pysrc/solweig/components/svf_resolution.py:96-100",
                "pysrc/solweig/models/precomputed.py:29",
            ],
            "Directional svf fields equal svf, svf_veg* fields equal svf_veg.",
        ),
        {"svf": svf, "svf_veg": svf_veg, "svfalfa": alfa},
        {"tipo_di_monte": str(alfa.dtype)},
    )


# --- stato -----------------------------------------------------------------


def stato():
    from solweig.models.state import ThermalState

    forma = (3, 4)
    s = ThermalState.initial(forma)  # S:pysrc/solweig/models/state.py:61-83
    caso = {"righe": forma[0], "colonne": forma[1], "timestep_dec_di_initial": float(s.timestep_dec)}
    # S:pysrc/solweig/timeseries.py:463-466 for two hourly records, assigned at :588
    t0 = datetime(2021, 7, 15, 1)
    s.timestep_dec = (t0 + timedelta(hours=1) - t0).total_seconds() / 86400.0
    verifica(s.timestep_dec == 1.0 / 24.0, "two hourly records do not give the 1/24 of timeseries.py:466")
    caso |= {"firstdaytime": float(s.firstdaytime), "timeadd": float(s.timeadd), "timestep_dec": float(s.timestep_dec)}
    for nome in ("tgmap1", "tgmap1_e", "tgmap1_s", "tgmap1_w", "tgmap1_n", "tgout1"):
        a = getattr(s, nome)
        verifica(a.shape == forma and a.dtype == np.float32 and (a == a.flat[0]).all(), f"{nome} is not a uniform f32 grid")
        caso[nome] = float(a.flat[0])
    scrivi_toml(
        "stato",
        {
            "intestazione": intestazione(
                "stato",
                [
                    "pysrc/solweig/models/state.py:61-83",
                    "pysrc/solweig/timeseries.py:463-466",
                    "pysrc/solweig/timeseries.py:587-588",
                ],
                "Each raster field is uniform: its value is written once. `timestep_dec` is the one the "
                "series assigns (timeseries.py:588); `initial` alone leaves 0.0.",
            ),
            "caso": [caso],
        },
    )


# --- meteo-48-ore ----------------------------------------------------------

# The two synthetic weather files of the reference case, which this part writes
# to casi/bastia/ (not to tests/record/) when it is run by hand. The Corsa tests
# of plan C run on them in CI, where the real file (materiale università/, not
# redistributable) is missing. Each is 48 EPW hours from hour 1 of the first day, as its Periodo asks
# (casi/bastia/progetto/periodi/estate.toml and inverno.toml).
#
# estate, 15 and 16 July 2021 (hours 1-24 of each day):
#   - the 15th is clear all day except the evening, SERENO with COPERTO_LA_SERA
#     over hours 16-20: global well under what the clear sky gives, mostly
#     diffuse, so the clearness index of those hours is under 0.95;
#   - hours 21-24 of the 15th and 1-4 of the 16th carry global 0: the clearness
#     index of the covered evening has to be carried across midnight by the
#     Corsa (docs/ricerca/04-stato-termico.md:151), and nothing in the file
#     tells it otherwise;
#   - hour 5 (the dawn) has the sun below the horizon at its centre, 4:30 local
#     standard time, with global above zero: SERENO[5] = (12, 30, 10). Hour 20 is
#     the last with global above zero. `scalari` checks both against the wheel
#     (see the comment at SERENO), and the sun below the horizon at the centre
#     of hour 5 is the case ADR 0005 is about;
#   - the 16th is clear all day, the day a Corsa B starts from.
# inverno, 15 and 16 January 2021: the 15th clear, the 16th overcast (global
# mostly diffuse, direct normal 0 all day, clearness under 0.95).
# Daylight is hours 9-17: sunrise at Bastia is about 7:40 local standard time,
# so the centre of hour 8 (7:30) is dark and global is 0 there, and the centre
# of hour 17 (16:30) is a little above the horizon. `meteo_48_ore` checks that
# against the wheel and stops if hours with global above zero are not daylit.
#
# Every value is a hand estimate of a clear or overcast day, not a measurement
# and not the Perugia file: the header is the station's
# (casi/bastia/valori-di-riferimento.toml:25), the hours are ours. Wind is a
# constant 2.0 m/s from 45 degrees in estate and 180 degrees in inverno (the
# direzione_vento_gradi of the two Periodi), so no hour of the file lacks a value.
SERENO_INVERNO = {
    9: (100, 450, 35), 10: (220, 650, 50), 11: (320, 740, 55), 12: (390, 780, 58),
    13: (400, 790, 58), 14: (350, 760, 55), 15: (265, 700, 50), 16: (150, 560, 40),
    17: (25, 200, 15),
}
COPERTO_INVERNO = {
    9: (20, 0, 20), 10: (40, 0, 40), 11: (60, 0, 60), 12: (75, 0, 75), 13: (80, 0, 80),
    14: (70, 0, 70), 15: (50, 0, 50), 16: (30, 0, 30), 17: (5, 0, 5),
}
INTESTAZIONE_EPW = [
    "LOCATION,Perugia,-,ITA,IGDG,161810,43.08,12.50,1.0,213.0",
    "DESIGN CONDITIONS,0",
    "TYPICAL/EXTREME PERIODS,0",
    "GROUND TEMPERATURES,0",
    "HOLIDAYS/DAYLIGHT SAVINGS,No,0,0,0",
    "COMMENTS 1,Sintetico: generato da strumenti/record/genera.py meteo-48-ore. Non e' il file di Perugia.",
    "COMMENTS 2,Intestazione della stazione di valori-di-riferimento.toml; le ore sono stime a mano.",
    "DATA PERIODS,1,1,Data,Sunday, 1/1,12/31",
]


def ore_inverno():
    """48 hours from the Periodo inverno (casi/bastia/progetto/periodi/inverno.toml): the 15th clear, the 16th overcast."""
    ore = []
    for giorno, tabella, media, umidita in ((15, SERENO_INVERNO, 5.0, 75), (16, COPERTO_INVERNO, 4.0, 90)):
        for ora in range(1, 25):
            ghi, dni, dhi = tabella.get(ora, (0, 0, 0))
            fase = math.cos(2 * math.pi * (ora - 15) / 24)
            ore.append(ora_epw(2021, 1, giorno, ora, round(media + 4 * fase, 1), min(100, round(umidita - 15 * fase)), ghi, dni, dhi, 98600))
    return ore


def riga_epw(r, vento_ms, direzione_gradi):
    """One EPW data line: the columns `meteo::Epw` reads (src/meteo.rs:568-591) where the format puts them, the rest declared missing."""
    return (
        f"{r['anno']},{r['mese']},{r['giorno']},{r['ora']},0,?9?9,{r['temperatura_c']},99.9,"
        f"{r['umidita_relativa']:g},{r['pressione_pa']:g},9999,9999,9999,"
        f"{r['globale_orizzontale_wm2']:g},{r['diretta_normale_wm2']:g},{r['diffusa_orizzontale_wm2']:g},"
        f"999900,999900,999900,9999,{direzione_gradi:g},{vento_ms:g},"
        "99,99,9999,99999,9,999999999,999,0.999,999,99,999,99,99"
    )


def meteo_48_ore():
    from solweig.models.location import Location
    from solweig.physics import sun_position as sp

    # the representative point of sole(), :127-129; the sun of EPW hour h is taken at its centre, h - 0:30
    luogo = Location(43.07, 12.55, 213.0, 1.0)
    for ora in range(1, 25):
        t = {"year": 2021, "month": 1, "day": 15, "hour": ora - 1, "min": 30, "sec": 0, "UTC": luogo.utc_offset}
        altezza = 90.0 - scalare(sp.sun_position(t, luogo.to_sun_position_dict())["zenith"])
        for nome, tabella in (("SERENO_INVERNO", SERENO_INVERNO), ("COPERTO_INVERNO", COPERTO_INVERNO)):
            verifica(
                (ora in tabella) == (altezza > 0),
                f"{nome}: hour {ora} has the sun at {altezza:.2f} degrees at its centre, the table disagrees on global above zero",
            )

    destinazione = RADICE / "casi" / "bastia"
    for nome, ore, direzione in (("estate", ore_estate(), 45.0), ("inverno", ore_inverno(), 180.0)):
        verifica(len(ore) == 48, f"{nome}: {len(ore)} hours, 48 expected")
        testo = "\n".join([*INTESTAZIONE_EPW, *(riga_epw(r, 2.0, direzione) for r in ore)]) + "\n"
        (destinazione / f"meteo-48-ore-{nome}.epw").write_text(testo, encoding="utf-8", newline="\n")


# --- bastia ----------------------------------------------------------------

# (Periodo, upstream posture, name in the record). Upstream applies one scalar
# psi to every canopy (S:pysrc/solweig/computation.py:309), so the uniform and
# the as-is Corsa of OMBRA on the same Periodo and Postura are one run here.
CORSE_BASTIA = (("estate", "standing", "in-piedi"), ("estate", "sitting", "seduta"), ("inverno", "standing", "in-piedi"))


def ingresso(nome):
    """A raster of tests/record/ingressi/ (OMBRA's export), refused if it is not the file its .toml describes."""
    testata = tomllib.loads((CARTELLA / "ingressi" / f"{nome}.toml").read_text(encoding="utf-8"))
    byte = (CARTELLA / "ingressi" / f"{nome}.f32").read_bytes()
    firma = hashlib.sha256(byte).hexdigest()
    verifica(firma == testata["sha256"], f"ingressi/{nome}.f32 does not match its .toml: export it again")
    return np.frombuffer(byte, dtype="<f4").reshape(testata["forma"]), firma


def gira_i_muri_vicino_al_bordo(superficie, passo_m):
    """Orient the Muri near the edge again, as OMBRA does (maeurong/OMBRA#82); returns how many.

    The wheel's filter skips that band, and its fallback on the DSM gradient swaps the
    arguments of atan2 (S:rust/src/wall_aspect.rs:358-365). The right order is in
    umep-solweig@ff5bc5c src/umep_solweig/functions/wallalgorithms.py:208-225.
    """
    # S:rust/src/wall_aspect.rs:174-177
    verifica(
        passo_m == 1.0,
        f"cells of {passo_m} m: the band written here, 4 cells north and west and 6 south and east, holds at 1 m only",
    )
    fascia = np.asarray(superficie.wall_height) > 0
    fascia[4:-6, 4:-6] = False
    verso_sud, verso_est = np.gradient(superficie.dsm.astype(np.float64), passo_m)
    giusto = np.degrees(np.arctan2(-verso_est, verso_sud)) % 360.0
    storto = (270.0 - giusto) % 360.0
    verifica(np.allclose(superficie.wall_aspect[fascia], storto[fascia]), "the wheel orients the Muri near the edge in another way")
    superficie.wall_aspect = np.where(fascia, giusto, superficie.wall_aspect).astype(np.float32)
    return int(fascia.sum())


def bastia():
    import dataclasses
    import tempfile

    import solweig
    import solweig.api as api
    import solweig.components.shadows as ombre
    from solweig.postprocess import compute_utci_grid

    # OMBRA's Motore runs on the CPU; a record that depends on the machine's GPU would not reproduce.
    solweig.disable_gpu()  # S:pysrc/solweig/__init__.py:185
    solweig.reset_gpu_metrics()

    caso = RADICE / "casi" / "bastia"
    progetto_byte = (caso / "progetto" / "progetto.toml").read_bytes()
    progetto = tomllib.loads(progetto_byte.decode("utf-8"))
    griglia = progetto["griglia"]
    forma = (griglia["ny"], griglia["nx"])
    campi, firme = {}, {"progetto": hashlib.sha256(progetto_byte).hexdigest()}
    for nome in ("superficie", "chiome", "zona-tronco", "classi-di-monte", "costruite"):
        campi[nome], firme[nome] = ingresso(nome)
        verifica(campi[nome].shape == forma, f"ingressi/{nome} is {campi[nome].shape}, the Griglia {forma}")
    classi = campi["classi-di-monte"]
    verifica(np.isfinite(classi).all() and (classi == np.round(classi)).all(), "classi-di-monte holds a non-integer code")
    terreno = campi["superficie"] - campi["costruite"]

    # Upstream's relative convention, 0 where no tree: NaN would be filled with
    # the terrain's absolute height first (S:pysrc/solweig/models/surface.py:1535-1551).
    def relativa(nome):
        return np.nan_to_num(campi[nome] - terreno, nan=0.0)

    # The cell of each Punto as src/derivazione.rs:415-423 finds it: column from
    # x, row counted from the north. shortcut: no snapping of a position on a
    # cell side (derivazione.rs:389); the etichetta check stops a wrong cell.
    punti = []
    for p in progetto["punti"]:
        x, y = p["posizione_m"]
        colonna, da_sud = math.floor(x / griglia["passo_m"]), math.floor(y / griglia["passo_m"])
        verifica(0 <= colonna < forma[1] and 0 <= da_sud < forma[0], f"punto {p['id']} is outside the Griglia")
        verifica(p["etichetta"].endswith(f"cella {colonna + 1};{da_sud + 1}"), f"punto {p['id']}: cell {colonna + 1};{da_sud + 1}, the etichetta says otherwise")
        punti.append({"id": p["id"], "riga": forma[0] - 1 - da_sud, "colonna": colonna})

    for periodo_nome, postura, postura_nome in CORSE_BASTIA:
        periodo_byte = (caso / "progetto" / "periodi" / f"{periodo_nome}.toml").read_bytes()
        periodo = tomllib.loads(periodo_byte.decode("utf-8"))
        # the synthetic file, not the Periodo's own meteo (materiale università/, not in the repository)
        epw = caso / f"meteo-48-ore-{periodo_nome}.epw"
        inizio = datetime(periodo["inizio"]["anno"], periodo["inizio"]["mese"], periodo["inizio"]["giorno"])
        ore = periodo["ore"]

        # The Corsa's place (src/corsa.rs:767-794): latitude and longitude from the
        # Griglia origine, altitude and UTC offset from the EPW header.
        lon, lat = griglia["origine"]
        luogo = dataclasses.replace(solweig.Location.from_epw(epw), latitude=lat, longitude=lon)  # S:pysrc/solweig/models/location.py:187
        meteo = solweig.Weather.from_epw(epw, start=inizio, end=inizio + timedelta(hours=ore))  # S:pysrc/solweig/models/weather.py:330
        # EPW hour h of a day is labelled at h, hour 24 at midnight of the next (S:pysrc/solweig/io_epw.py:376-379)
        attese = [inizio + timedelta(hours=k + 1) for k in range(ore)]
        verifica([w.datetime for w in meteo] == attese, f"{epw.name}: upstream reads other hours than the {ore} of the Periodo")

        # fresh arrays each run: upstream converts its layers in place, and the ingressi are read-only
        superficie = solweig.SurfaceData.prepare(  # S:pysrc/solweig/models/surface.py:658, :1080-1173
            dsm=campi["superficie"].copy(),
            dem=terreno.copy(),
            cdsm=relativa("chiome"),
            tdsm=relativa("zona-tronco"),
            land_cover=classi.astype(np.uint8),
            pixel_size=griglia["passo_m"],
            smooth_quantized_dem=False,  # OMBRA's terrain is not an integer survey to smooth
        )
        # After S:pysrc/solweig/models/surface.py:1196-1367 upstream holds absolute
        # layers, NaN where no tree: what OMBRA exported, or the two do not see the same scene.
        verifica(np.array_equal(superficie.dsm, campi["superficie"]), "upstream changed the surface model")
        verifica(np.array_equal(superficie.cdsm, campi["chiome"], equal_nan=True), "upstream does not see the canopies OMBRA exported")
        verifica(np.array_equal(superficie.tdsm, campi["zona-tronco"], equal_nan=True), "upstream does not see the trunk zones OMBRA exported")
        girati = gira_i_muri_vicino_al_bordo(superficie, griglia["passo_m"])

        passi, psi = [], []
        originale_passo, originale_psi = api._calculate_single, ombre.compute_transmissivity

        def passo(*args, **kwargs):  # S:pysrc/solweig/api.py:291, called once per record at S:pysrc/solweig/timeseries.py:633
            r = originale_passo(*args, **kwargs)
            passi.append((kwargs["weather"], np.array(r.tmrt, copy=True)))
            return r

        def trasmissivita(doy, physics=None, conifer=False):  # S:pysrc/solweig/components/shadows.py:13
            v = originale_psi(doy, physics, conifer)
            psi.append((doy, conifer, v))
            return v

        api._calculate_single, ombre.compute_transmissivity = passo, trasmissivita
        try:
            with tempfile.TemporaryDirectory() as lavoro:
                solweig.calculate(  # S:pysrc/solweig/api.py:391
                    superficie,
                    meteo,
                    luogo,
                    output_dir=lavoro,
                    human=solweig.HumanParams(posture=postura),  # S:pysrc/solweig/models/config.py:288
                    use_anisotropic_sky=True,
                )
        finally:
            api._calculate_single, ombre.compute_transmissivity = originale_passo, originale_psi

        verifica(solweig.gpu_dispatch_count() == 0, "a GPU path ran: the record must be CPU only")
        # one step per record in order: more steps would mean upstream split the Griglia in tiles
        verifica([w.datetime for w, _ in passi] == attese, f"upstream took {len(passi)} steps, one per Ora of {ore} expected")
        verifica(
            all(t.shape == forma and t.dtype == np.float32 and np.isfinite(t).all() for _, t in passi),
            "a Tmrt field is not a finite f32 grid of the Griglia",
        )
        valori = sorted({float(v) for _, _, v in psi})
        verifica(len(psi) == ore and len(valori) == 1, f"psi over the Periodo: {valori} in {len(psi)} calls, one scalar per step expected")
        verifica({c for _, c, _ in psi} == {False}, "upstream ran with conifer set")

        serie = [dict(p, utci=[]) for p in punti]
        for w, tmrt in passi:
            # the UTCI upstream accumulates: S:pysrc/solweig/grid_accumulator.py:187, from S:pysrc/solweig/timeseries.py:657
            utci = compute_utci_grid(tmrt, w.ta, w.rh, w.ws)  # S:pysrc/solweig/postprocess.py:25
            for p in serie:
                p["utci"].append(float(utci[p["riga"], p["colonna"]]))

        scrivi_campo(
            f"bastia-{periodo_nome}-{postura_nome}",
            intestazione(
                "bastia",
                [
                    "pysrc/solweig/api.py:391",
                    "pysrc/solweig/api.py:291",
                    "pysrc/solweig/timeseries.py:633",
                    "pysrc/solweig/computation.py:309",
                    "pysrc/solweig/components/shadows.py:13-68",
                    "pysrc/solweig/models/surface.py:658",
                    "pysrc/solweig/models/surface.py:1196-1367",
                    "pysrc/solweig/models/weather.py:330",
                    "pysrc/solweig/io_epw.py:376-379",
                    "pysrc/solweig/models/location.py:187",
                    "pysrc/solweig/models/config.py:288",
                    "pysrc/solweig/grid_accumulator.py:187",
                    "pysrc/solweig/postprocess.py:25",
                ],
                f"Upstream run of the Bastia case, Scenario stato-di-fatto, Periodo {periodo_nome}, posture "
                f"{postura}, on casi/bastia/{epw.name}, CPU only, anisotropic sky. This run is told of no "
                "rotation, and upstream applies one scalar `psi` to every canopy, so this record stands for every "
                "OMBRA Corsa on this Periodo and Postura with the rotation of the Griglia at zero, uniform or "
                "as-is: they differ only on OMBRA's side. Layers: Tmrt per Ora in degrees C, named by "
                "upstream's label at the end of the hour. [[punto]]: the Punto's cell, row 0 north, and its UTCI "
                "per Ora, nan where upstream gives none. Place as the Corsa takes it: latitude and longitude from "
                "the Griglia origine, altitude and UTC offset from the EPW header. Canopies and trunk zones go in "
                "as heights above the terrain, 0 where no tree, and the run checks that upstream turns them back "
                f"into the exported layers. The {girati} Muri near the edge, in the band upstream's filter skips, are "
                "oriented by this generator with umep-solweig's order of the arguments of atan2, the one OMBRA uses: "
                "upstream swaps them (maeurong/OMBRA#82). [ingressi] is the sha256 of each file read.",
            ),
            {w.datetime.isoformat(): t for w, t in passi},
            {
                "periodo": periodo_nome,
                "postura": postura,
                "latitudine": float(luogo.latitude),
                "longitudine": float(luogo.longitude),
                "quota_m": float(luogo.altitude),
                "fuso_ore": float(luogo.utc_offset),
                "psi": valori[0],
                "giorni_dell_anno": sorted({int(d) for d, _, _ in psi}),
                "conifer": False,
                "passo_m": float(griglia["passo_m"]),
                "ingressi": {
                    **firme,
                    "periodo": hashlib.sha256(periodo_byte).hexdigest(),
                    "meteo": hashlib.sha256(epw.read_bytes()).hexdigest(),
                },
                "punto": serie,
            },
            nan=True,
        )


PARTI = {
    "sole": sole, "scalari": scalari, "suolo": suolo, "muri": muri, "svfalfa": svfalfa, "stato": stato,
    "meteo-48-ore": meteo_48_ore, "bastia": bastia,
}


def main():
    argomenti = sys.argv[1:]
    verifica(
        len(argomenti) == 1 and argomenti[0] in [*PARTI, "tutto"],
        f"usage: python -I strumenti/record/genera.py {{{'|'.join(PARTI)}|tutto}}",
    )
    verifica(version("solweig") == WHEEL, f"solweig {version('solweig')} installed, the records need {WHEEL}")
    provenienza = tomllib.loads((RADICE / "vendor" / "solweig" / "PROVENIENZA.toml").read_text(encoding="utf-8"))
    verifica(provenienza["commit"] == PIN, "the vendored copy is not at the wheel's commit: regenerate with its wheel")
    CARTELLA.mkdir(exist_ok=True)
    for parte in PARTI if argomenti[0] == "tutto" else argomenti:
        PARTI[parte]()
        print(f"{parte}: ok")


if __name__ == "__main__":
    main()
