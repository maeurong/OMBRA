# umep-solweig ff5bc5c: K col sole sotto l'orizzonte (estratti)

Estratti verbatim, con il numero di riga, da `UMEP-dev/umep-solweig` al commit `ff5bc5c1dc2512740e02fc5ae81d23cd2bd5e91e`, letti con `git show ff5bc5c:<percorso>` in un clone fuori dal repository. Licenza del repository: GPL-3.0. Catturati per `docs/ricerca/07-k-negativo-alba.md`. Il testo del codice non è modificato.

File letti, con lo sha256 del file intero a quel commit:

- `src/umep_solweig/util/SEBESOLWEIGCommonFiles/Solweig_v2015_metdata_noload.py`, sha256 `fe5efffb62a92bad57268ccd82b5453ae92ac2edbb1a89b10d1a53c698793261`
- `src/umep_solweig/functions/SOLWEIGpython/Solweig_run.py`, sha256 `6032438802ad306e762be34684a31bfc1f0b2401a2cb0613fe809eb6222c31d9`
- `src/umep_solweig/functions/SOLWEIGpython/Solweig_2026a_calc_forprocessing.py`, sha256 `cbe028075cd9ee405d2a11b454d9fbd4f3a6e0f3e3be6ce15cb4459fd0915090`

## src/umep_solweig/util/SEBESOLWEIGCommonFiles/Solweig_v2015_metdata_noload.py:70-87 — posizione del sole: zenit fra 89° e 90° portato a 89°

```python
   70
   71          half = datetime.timedelta(days=halftimestepdec)
   72          H = datetime.timedelta(hours=met[i, 2])
   73          M = datetime.timedelta(minutes=met[i, 3])
   74          YMDHM = YMD + H + M - half
   75          time["year"] = YMDHM.year
   76          time["month"] = YMDHM.month
   77          time["day"] = YMDHM.day
   78          time["hour"] = YMDHM.hour
   79          time["min"] = YMDHM.minute
   80          sun = sp.sun_position(time, location)
   81          # Hopefully fixes weird values in Perez et al. when altitude < 1.0,
   82          # i.e. close to sunrise/sunset
   83          if (sun["zenith"] > 89.0) & (sun["zenith"] <= 90.0):
   84              sun["zenith"] = 89.0
   85          altitude[0, i] = 90.0 - sun["zenith"]
   86          zen[0, i] = sun["zenith"] * (np.pi / 180.0)
   87          azimuth[0, i] = sun["azimuth"]
```

## src/umep_solweig/functions/SOLWEIGpython/Solweig_run.py:279-284 — radiazione letta dal file meteo

```python
  279      Ta = metdata[:, 11]
  280      RH = metdata[:, 10]
  281      radG = metdata[:, 14]
  282      radD = metdata[:, 21]
  283      radI = metdata[:, 22]
  284      P = metdata[:, 12]
```

## src/umep_solweig/functions/SOLWEIGpython/Solweig_2026a_calc_forprocessing.py:233-236 — ramo di giorno

```python
  233      if altitude > 0:  # # # # # # DAYTIME # # # # # #
  234          # Clearness Index on Earth's surface after Crawford and Dunchon (1999) with a correction
  235          # factor for low sun elevations after Lindberg et al.(2008)
  236          I0, CI, Kt, I0et, CIuncorr = clearnessindex_2013b(
```

## src/umep_solweig/functions/SOLWEIGpython/Solweig_2026a_calc_forprocessing.py:337-342 — K↓ di giorno

```python
  337          # # # # Kdown # # # #
  338          Kdown = (
  339              radI * shadow * np.sin(altitude * (np.pi / 180))
  340              + dRad
  341              + albedo_b * (1 - svfbuveg) * (radG * (1 - F_sh) + radD * F_sh)
  342          )  # *sin(altitude(i) * (pi / 180))
```

## src/umep_solweig/functions/SOLWEIGpython/Solweig_2026a_calc_forprocessing.py:581-600 — ramo di notte: K a zero

```python
  581      else:  # # # # # # # NIGHTTIME # # # # # # # #
  582          # Nocturnal K fluxes set to 0
  583          Knight = np.zeros((rows, cols))
  584          Kdown = np.zeros((rows, cols))
  585          Kwest = np.zeros((rows, cols))
  586          Kup = np.zeros((rows, cols))
  587          Keast = np.zeros((rows, cols))
  588          Ksouth = np.zeros((rows, cols))
  589          Knorth = np.zeros((rows, cols))
  590          KsideI = np.zeros((rows, cols))
  591          KsideD = np.zeros((rows, cols))
  592          F_sh = np.zeros((rows, cols))
  593          shadow = np.zeros((rows, cols))
  594          CI_TgG = deepcopy(CI)
  595          dRad = np.zeros((rows, cols))
  596          Kside = np.zeros((rows, cols))
  597          wallsun = np.zeros((rows, cols))
  598
  599          Tgwall = 0
  600
```
