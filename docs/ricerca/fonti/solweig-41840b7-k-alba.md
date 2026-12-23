# solweig 41840b7: K↓ e K↑ col sole sotto l'orizzonte (estratti)

Estratti verbatim, con il numero di riga, da `UMEP-dev/solweig` al commit `41840b74cd7c003f88dbde0c30fff736cb51bd5d`, letti con `git show 41840b7:<percorso>` in un clone fuori dal repository. Licenza del repository: GPL-3.0. Catturati per `docs/ricerca/07-k-negativo-alba.md`. Il testo del codice non è modificato.

File letti, con lo sha256 del file intero a quel commit:

- `rust/src/shadowing.rs`, sha256 `371ffd00b82314df25ecfcb3d64ff3920402c0b79eed2962de5cdce5685876b8`
- `rust/src/pipeline.rs`, sha256 `8215e19b50a1010e9fdf8a6b3294ce58c7f9261ea063e244a336aa7c8d038d62`
- `rust/src/pipeline_radiation.rs`, sha256 `c60ea47faeeb22e9003872e28a40d0376399ff494ac3650145a9744311e38396`
- `rust/src/sky.rs`, sha256 `46618ae87ba79ba60040b5b9c079d5a61af65b143ed24fc28505773b49ba6bab`
- `rust/src/tmrt.rs`, sha256 `cd231e4e3fade58d87154b15c3f41a9b5b2e6c1303e1f1ce047cad340cc21865`
- `pysrc/solweig/models/weather.py`, sha256 `fe7beea321991290ca97400c80e5cc121c7d7a74e25946c4dd771532bc2e6d82`
- `pysrc/solweig/computation.py`, sha256 `910d084052daa9cf811f7eee3c5b09fe93b9eed595ca9bd8fc565afa80c68a88`
- `tests/test_night_shadow_skip.py`, sha256 `ae04be9b41d547965a473ade06777bdd06fa93b145cf0ba0d97390b021f819f1`
- `tests/test_api.py`, sha256 `5df13b0074bf04c6b14fcdb4ea29283fcc35d9b8e094b30f5c780388f237ff6c`

## rust/src/shadowing.rs:212-226 — ombre: sole sotto l'orizzonte, tutto al sole senza tracciare

```rust
  212
  213      // No obstruction shadows to cast in two cases; both return the all-sunlit result:
  214      //  * Zenith (altitude >= 89.5°): sun directly overhead. Avoids tan(90°)=inf in the
  215      //    propagation loop. For SVF, zenith patches see the whole sky (no obstruction).
  216      //  * Below the horizon (altitude < 0°, i.e. night): the shadow march advances the
  217      //    ray height by tan(altitude) < 0, so it runs downward and can never meet an
  218      //    obstruction — every pixel comes out "sunlit" (1.0), identical to running the
  219      //    full cast (verified). Skipping the march is pure work saved: shortwave is
  220      //    zeroed at night, so the shadow value does not affect any output. Sky-patch
  221      //    (SVF) altitudes are always >= 0, so this branch only fires for the night sun.
  222      if altitude_deg >= 89.5 || altitude_deg < 0.0 {
  223          return ShadowingResultRust {
  224              bldg_sh: Array2::<f32>::ones(dim),
  225              veg_sh: Array2::<f32>::ones(dim),
  226              veg_blocks_bldg_sh: Array2::<f32>::ones(dim),
```

## rust/src/pipeline.rs:660-684 — ombre nel passo: soglia di 3° e combinazione con la chioma

```rust
  660          if config.use_veg { tdsm_v } else { None },
  661          if config.use_veg { bush_v } else { None },
  662          if config.has_walls { wall_ht_v } else { None },
  663          if config.has_walls {
  664              wall_asp_rad_view
  665          } else {
  666              None
  667          },
  668          None,  // walls_scheme
  669          None,  // aspect_scheme
  670          false, // need_full_wall_outputs (pipeline only needs wall_sun)
  671          3.0,   // min_sun_altitude
  672          config.max_shadow_distance_m,
  673      );
  674
  675      // Combine shadows with vegetation transmissivity
  676      let bldg_sh = &shadow_result.bldg_sh;
  677      let shadow = if config.use_veg {
  678          let veg_sh = &shadow_result.veg_sh;
  679          bldg_sh - &((1.0 - veg_sh) * (1.0 - weather.psi))
  680      } else {
  681          bldg_sh.clone()
  682      };
  683      let shadow_f32 = shadow;
  684
```

## rust/src/pipeline.rs:1310-1320 — radiazione: sin(altezza) e DNI senza condizione

```rust
 1310
 1311      // ── Step 5: Radiation ─────────────────────────────────────────────────
 1312      let t_radiation = Instant::now();
 1313      let esky = compute_esky(weather.ta, weather.rh);
 1314      let sin_alt = (weather.sun_altitude * PI / 180.0).sin();
 1315      let rad_i = weather.direct_rad;
 1316      let rad_d = weather.diffuse_rad;
 1317      let rad_g = weather.global_rad;
 1318      let psi = weather.psi;
 1319      let cyl = human.is_standing;
 1320
```

## rust/src/pipeline.rs:1456-1472 — cielo anisotropo: lum_chi azzerato col sole sotto l'orizzonte

```rust
 1456              let deg2rad = PI / 180.0;
 1457              #[allow(unused_variables)]
 1458              let (lum_chi, rad_tot) = if weather.sun_altitude > 0.0 {
 1459                  let patch_luminance = lv_arr.column(2);
 1460                  let mut rad_tot = 0.0f32;
 1461                  let n_patches = patch_luminance.len();
 1462                  for i in 0..n_patches {
 1463                      rad_tot +=
 1464                          patch_luminance[i] * steradians_arr[i] * patch_altitude_sin_arr[i];
 1465                  }
 1466                  if rad_tot > 0.0 {
 1467                      (patch_luminance.mapv(|lum| (lum * rad_d) / rad_tot), rad_tot)
 1468                  } else {
 1469                      (Array1::<f32>::zeros(n_patches), 0.0)
 1470                  }
 1471              } else {
 1472                  (Array1::<f32>::zeros(lv_arr.shape()[0]), 0.0)
```

## rust/src/pipeline.rs:1631-1640 — drad del cielo anisotropo, sulla CPU

```rust
 1631
 1632              if !used_gpu {
 1633                  // drad via direct accumulation from packed shadow matrices.
 1634                  // Shadow matrices are bitpacked: 1 bit per patch, 8 patches per byte.
 1635                  // ani_lum = sum_i((sh_i - (1 - veg_i) * (1 - psi)) * lv_i)
 1636                  let lv_col2 = lv_arr.column(2);
 1637                  let ani_lum =
 1638                      compute_ani_lum_from_packed(shmat_a, vegshmat_a, lv_col2, psi, valid_v);
 1639                  drad = ani_lum.mapv(|v| v * rad_d);
 1640
```

## rust/src/pipeline.rs:1682-1694 — K↓ del cielo anisotropo

```rust
 1682              // Kdown (shared formula, but with anisotropic drad)
 1683              let kdown = compute_kdown(
 1684                  rad_i,
 1685                  rad_d,
 1686                  rad_g,
 1687                  shadow_f32.view(),
 1688                  sin_alt,
 1689                  svfbuveg_v,
 1690                  config.albedo_wall,
 1691                  f_sh.view(),
 1692                  drad.view(),
 1693                  valid_v,
 1694              );
```

## rust/src/pipeline_radiation.rs:30-64 — K↑: il termine diretto rad_i · sin(altezza)

```rust
   30  // ── Shortwave: Kup (ground-reflected) ──────────────────────────────────────
   31
   32  /// Compute Kup (ground-reflected shortwave) — Kup_veg_2015a.
   33  ///
   34  /// Returns `(kup, kup_e, kup_s, kup_w, kup_n)` as owned arrays.
   35  #[allow(non_snake_case)]
   36  #[allow(clippy::too_many_arguments)]
   37  pub(crate) fn compute_kup(
   38      rad_i: f32,
   39      rad_d: f32,
   40      rad_g: f32,
   41      altitude: f32,
   42      svfbuveg: ArrayView2<f32>,
   43      albedo_b: f32,
   44      f_sh: ArrayView2<f32>,
   45      gvfalb: ArrayView2<f32>,
   46      gvfalb_e: ArrayView2<f32>,
   47      gvfalb_s: ArrayView2<f32>,
   48      gvfalb_w: ArrayView2<f32>,
   49      gvfalb_n: ArrayView2<f32>,
   50      gvfalbnosh: ArrayView2<f32>,
   51      gvfalbnosh_e: ArrayView2<f32>,
   52      gvfalbnosh_s: ArrayView2<f32>,
   53      gvfalbnosh_w: ArrayView2<f32>,
   54      gvfalbnosh_n: ArrayView2<f32>,
   55      valid: ArrayView2<u8>,
   56  ) -> (
   57      Array2<f32>,
   58      Array2<f32>,
   59      Array2<f32>,
   60      Array2<f32>,
   61      Array2<f32>,
   62  ) {
   63      let rad_i_sin_alt = rad_i * (altitude * PI / 180.0).sin();
   64
```

## rust/src/pipeline_radiation.rs:84-96 — K↑ per cella

```rust
   84                  return;
   85              }
   86              let sv = svfbuveg[[r, c]];
   87              let fsh = f_sh[[r, c]];
   88              let ct = rad_d * sv + albedo_b * (1.0 - sv) * (rad_g * (1.0 - fsh) + rad_d * fsh);
   89              *k = gvfalb[[r, c]] * rad_i_sin_alt + ct * gvfalbnosh[[r, c]];
   90              *ke = gvfalb_e[[r, c]] * rad_i_sin_alt + ct * gvfalbnosh_e[[r, c]];
   91              *ks = gvfalb_s[[r, c]] * rad_i_sin_alt + ct * gvfalbnosh_s[[r, c]];
   92              *kw = gvfalb_w[[r, c]] * rad_i_sin_alt + ct * gvfalbnosh_w[[r, c]];
   93              *kn = gvfalb_n[[r, c]] * rad_i_sin_alt + ct * gvfalbnosh_n[[r, c]];
   94          });
   95
   96      (kup, kup_e, kup_s, kup_w, kup_n)
```

## rust/src/pipeline_radiation.rs:150-180 — K↓ per cella

```rust
  150
  151  /// Compute Kdown (downwelling shortwave).
  152  #[allow(clippy::too_many_arguments)]
  153  pub(crate) fn compute_kdown(
  154      rad_i: f32,
  155      rad_d: f32,
  156      rad_g: f32,
  157      shadow: ArrayView2<f32>,
  158      sin_alt: f32,
  159      svfbuveg: ArrayView2<f32>,
  160      albedo_wall: f32,
  161      f_sh: ArrayView2<f32>,
  162      drad: ArrayView2<f32>,
  163      valid: ArrayView2<u8>,
  164  ) -> Array2<f32> {
  165      let shape = shadow.dim();
  166      let mut kdown = Array2::<f32>::zeros(shape);
  167
  168      Zip::indexed(&mut kdown).par_for_each(|(r, c), kd| {
  169          if valid[[r, c]] == 0 {
  170              *kd = f32::NAN;
  171              return;
  172          }
  173          *kd = rad_i * shadow[[r, c]] * sin_alt
  174              + drad[[r, c]]
  175              + albedo_wall
  176                  * (1.0 - svfbuveg[[r, c]])
  177                  * (rad_g * (1.0 - f_sh[[r, c]]) + rad_d * f_sh[[r, c]]);
  178      });
  179
  180      kdown
```

## rust/src/sky.rs:560-600 — K laterali del cielo anisotropo: sommati solo col sole sopra l'orizzonte

```rust
  560      let mut kside_i = Array2::<f32>::zeros((rows, cols));
  561      let mut keast = Array2::<f32>::zeros((rows, cols));
  562      let mut kwest = Array2::<f32>::zeros((rows, cols));
  563      let mut knorth = Array2::<f32>::zeros((rows, cols));
  564      let mut ksouth = Array2::<f32>::zeros((rows, cols));
  565
  566      if cyl {
  567          // Cylinder: direct beam goes into aggregate kside_i
  568          kside_i = &shadow * rad_i * (solar_altitude * deg2rad).cos();
  569      } else if solar_altitude > 0.0 {
  570          // Box: direct beam split into directional components
  571          let cos_alt = (solar_altitude * deg2rad).cos();
  572          let azi = solar_azimuth;
  573          // East face (azimuth 0..180)
  574          if azi > 360.0 || azi <= 180.0 {
  575              keast = &shadow * rad_i * cos_alt * (azi * deg2rad).sin();
  576          }
  577          // South face (azimuth 90..270)
  578          if azi > 90.0 && azi <= 270.0 {
  579              ksouth = &shadow * rad_i * cos_alt * ((azi - 90.0) * deg2rad).sin();
  580          }
  581          // West face (azimuth 180..360)
  582          if azi > 180.0 && azi <= 360.0 {
  583              kwest = &shadow * rad_i * cos_alt * ((azi - 180.0) * deg2rad).sin();
  584          }
  585          // North face (azimuth 270..360 or 0..90)
  586          if azi <= 90.0 || azi > 270.0 {
  587              knorth = &shadow * rad_i * cos_alt * ((azi - 270.0) * deg2rad).sin();
  588          }
  589      }
  590
  591      let mut kside = Array2::<f32>::zeros((rows, cols));
  592
  593      if solar_altitude > 0.0 {
  594          kside = &kside_i + &kside_d + &kref_sun + &kref_sh + &kref_veg;
  595          // Add ground-reflected shortwave to directional components
  596          keast = keast + &kup_e * 0.5;
  597          kwest = kwest + &kup_w * 0.5;
  598          knorth = knorth + &kup_n * 0.5;
  599          ksouth = ksouth + &kup_s * 0.5;
  600      }
```

## rust/src/tmrt.rs:150-154 — K assorbita nella Tmrt

```rust
  150              // Compute absorbed shortwave radiation (same formula for both sky models)
  151              let k_absorbed = abs_k
  152                  * (kside_total_val * f_cyl
  153                      + (kdown_val + kup_val) * f_up
  154                      + kside_dirs_sum_val * f_side);
```

## pysrc/solweig/models/weather.py:234-241 — ramo misurato: DNI e DHI passano come sono

```python
  234
  235          # Use measured radiation values if provided, otherwise compute
  236          if self.measured_direct_rad is not None and self.measured_diffuse_rad is not None:
  237              # Use pre-measured direct and diffuse radiation
  238              self.direct_rad = self.measured_direct_rad
  239              self.diffuse_rad = self.measured_diffuse_rad
  240              # Still compute clearness index for diagnostics/plotting
  241              if self.sun_altitude > 0 and self.global_rad > 0:
```

## pysrc/solweig/models/weather.py:276-284 — ramo calcolato: diretta a zero di notte

```python
  276                  self.global_rad, self.sun_altitude, kt, self.ta, self.rh
  277              )
  278          else:
  279              # Night or no radiation
  280              self.direct_rad = 0.0
  281              self.diffuse_rad = self.global_rad
  282              # CI is undefined at night.  Use 1.0 ("clear") so the Ldown
  283              # cloud-correction (ci < 0.95) is not triggered — see above.
  284              self.clearness_index = 1.0
```

## pysrc/solweig/computation.py:366-385 — WeatherScalars dal Weather

```python
  366      # === Build Rust input structs ===
  367
  368      ws = pipeline.WeatherScalars(
  369          sun_azimuth=float(weather.sun_azimuth),
  370          sun_altitude=float(weather.sun_altitude),
  371          sun_zenith=float(weather.sun_zenith),
  372          ta=float(weather.ta),
  373          rh=float(weather.rh),
  374          global_rad=float(weather.global_rad),
  375          direct_rad=float(weather.direct_rad),
  376          diffuse_rad=float(weather.diffuse_rad),
  377          altmax=float(weather.altmax),
  378          clearness_index=float(weather.clearness_index),
  379          dectime=float(dectime),
  380          snup=float(snup),
  381          rad_g0=float(rad_g0),
  382          zen_deg=float(zen_deg),
  383          psi=float(psi),
  384          is_daytime=weather.sun_altitude > 0,
  385          jday=int(weather.datetime.timetuple().tm_yday) if weather.datetime is not None else 180,
```

## tests/test_night_shadow_skip.py:1-10 — test: la premessa «Shortwave is zeroed at night»

```python
    1  """Night shadow: below the horizon the sun casts no obstruction shadows.
    2
    3  When the sun altitude is negative, the shadow ray-march runs downward and can
    4  never meet an obstruction, so every pixel is "sunlit" (1.0) — identical to
    5  running the full cast. ``calculate_shadows_rust`` therefore skips the march at
    6  night and returns the all-sunlit result directly. Shortwave is zeroed at night,
    7  so this does not change any output; it only saves the wasted ray-march.
    8
    9  This test locks the night-shadow output invariant (a building that would cast a
   10  real shadow by day produces no shadow at night).
```

## tests/test_api.py:623-660 — test: K nullo di notte, ma senza radiazione misurata

```python
  623      def test_nighttime_calculation(self, tmp_path):
  624          """calculate() handles nighttime (sun below horizon)."""
  625          dsm = np.ones((20, 20), dtype=np.float32) * 5.0
  626          surface = SurfaceData(dsm=dsm, pixel_size=1.0, svf=make_mock_svf(dsm.shape))
  627          location = Location(latitude=57.7, longitude=12.0, utc_offset=1)
  628
  629          # Midnight - sun below horizon
  630          weather = Weather(
  631              datetime=datetime(2024, 7, 15, 0, 0),
  632              ta=15.0,
  633              rh=80.0,
  634              global_rad=0.0,
  635          )
  636
  637          calculate(
  638              surface,
  639              [weather],
  640              location,
  641              output_dir=tmp_path,
  642              outputs=["tmrt", "kdown", "kup"],
  643          )
  644
  645          # Read results from disk
  646          tmrt = read_timestep_geotiff(tmp_path, "tmrt", 0)
  647          kdown = read_timestep_geotiff(tmp_path, "kdown", 0)
  648          kup = read_timestep_geotiff(tmp_path, "kup", 0)
  649
  650          # At night, Tmrt is computed from full longwave balance (no shortwave).
  651          # Under open sky (SVF~1) the cold sky pulls Tmrt well below Ta — typically
  652          # ~5-10 C lower. This matches UMEP behaviour; the old Python shortcut
  653          # (Tmrt=Ta) was wrong.
  654          valid = tmrt[np.isfinite(tmrt)]
  655          assert np.all(valid < 15.0), "Night Tmrt should be below Ta under open sky"
  656          assert np.all(valid > -5.0), "Night Tmrt should not be unreasonably cold"
  657          # Shortwave must be zero at night
  658          assert np.allclose(kdown[np.isfinite(kdown)], 0.0, atol=1e-3)
  659          assert np.allclose(kup[np.isfinite(kup)], 0.0, atol=1e-3)
  660
```
