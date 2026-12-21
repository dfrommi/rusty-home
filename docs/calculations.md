# Home Calculation Physics

The theory/rationale behind the home-state calculations. Read this before modifying
any calculation item (`RiskOfMould`, `DewPoint`, `AbsoluteHumidity`,
`Temperature::BedroomCorner`) or the `dehumidify` automation rule. It exists so the
math is never silently re-derived or broken; if you change a formula, update this doc
in the same change.

For the mathematical toolbox (sigmoids, weighted aging, state machines) see
[probabilistic state estimation](probabilistic-state-estimation.md).

## 1. Fundamental quantities

Both derive from temperature + relative humidity via the Magnus formula (same
saturation-vapor-pressure core, `a=7.5, b=237.3` above 0 °C; `7.6, 240.7` below).

### Dew point — `app/src/home_state/items/dewpoint.rs`

`DewPoint::Room`, `Outside`, `BathroomShower`, `BathroomDehumidifier` (all in °C).

- Compares **directly to surface temperatures** without exponentials — the right
  quantity for condensation / mould calculations.

### Absolute humidity — `app/src/home_state/items/absolute_humidity.rs`

Same items, in g/m³.

- **Mass per volume**, not a generally conserved quantity under heating/cooling:
  air expansion changes the volume. At approximately constant pressure, heating
  without adding or removing water lowers relative humidity but leaves vapor
  pressure and dew point approximately unchanged.
- Dew point is therefore a valid indoor/outdoor moisture comparison at similar
  pressure. Absolute humidity is also useful, but comparing values at different
  temperatures requires care about volume. Mixing ratio (water mass per dry-air
  mass) is conserved for a parcel without moisture exchange or condensation.
- These definitions do not by themselves select or calibrate an automation threshold.

## 2. The mould risk model

### Thermal bridge (f_Rsi) — `Temperature::BedroomCorner` in `app/src/home_state/items/temperature.rs`

There is no physical sensor in the mould-prone bedroom corner (one would be
invalidated by the dehumidifier's air drift), so the surface temperature is derived:

```
T_surface = T_outside + f_Rsi · (T_room − T_outside)      (ISO 13788 / DIN 4108-2)
```

- `f_Rsi = 0.55` currently — conservative estimate for an old-building exterior corner.
  New-building code minimum is 0.7; old-building corners are typically 0.55–0.65.
- Calibration TODO: one-off IR thermometer reading on a cold day via
  `f_Rsi = (T_surface − T_outside) / (T_room − T_outside)`.

### 3-Kelvin rule / DIN 4108-2 — `RiskOfMould` in `app/src/home_state/items/risk_of_mould.rs`

```
margin = T_surface_corner − DewPoint_room
```

- `margin ≤ 0 K` → condensation on the wall
- `margin ≈ 3 K` → ~80 % surface RH (DIN 4108-2 mould threshold, >12 h/day)
- `margin ≥ 5 K` → conservative safe zone (~70 % surface RH)

Risk is `margin < 3.0 K` on a **weighted-aged mean** (`weighted_aged_mean(tau, ...)`
over a lookback window, `tau` = time constant; half-life = `tau × ln(2)`).
See [core semantics](core.md) and `app/src/core/math.rs`.

### Per-room wiring (as currently implemented)

**Bathroom** — two gates:
1. Bathroom relative humidity < 70 % → no risk. `RelativeHumidity::Room(Bathroom)` averages the shower and dehumidifier sensors when both are available; otherwise it uses the available sensor (`app/src/home_state/items/relative_humidity.rs`).
2. Instantaneous shower dew point more than **3.0 K** above a reference:
   weighted-aged mean (τ = 2 h, 3 h window) of the living room + room-of-requirements
   dew points. Pattern: *"is this room anomalously moist vs the rest of the house?"*

**Bedroom** — margin model over the last 3 h:
- weighted-aged mean (τ = 1 h) of `Temperature::BedroomCorner` and bedroom dew point,
- risk = `mean_corner − mean_dewpoint < 3.0 K`.

The averaging window has drifted over time (an earlier decision used 6 h for the
bedroom's larger thermal mass); the code now uses τ = 1 h over a 3 h window, with a
TODO to adapt the window seasonally (longer in summer, shorter in winter).

### Bedroom dehumidifier feedback

The bedroom rule in `app/src/automation/action/dehumidify.rs` uses room dew point, not the appliance display. It combines Tado humidity with the [weighted bedroom temperature](heating-control.md#physical-setup-and-observed-trv-behavior). The outer-wall sensor is a separate measurement affected by [the appliance airflow](apartment.md#dehumidification).

`app/src/device_state/adapter/homeassistant/mod.rs` combines power state and fan preset. Fan activity does not prove compressor operation or moisture removal. The rule checks whether the current nonzero fan speed has lasted **more than 30 minutes**. A speed change resets that timer without ending the run. This is not a hard limit on total runtime. See [recorded runs](apartment.md#recorded-runs-and-moisture-changes).

## 3. Known issues / calibration TODOs

- **Fixed dew-point threshold in the bedroom dehumidify rule is temperature-dependent.**
  `app/src/automation/action/dehumidify.rs` still uses an absolute 10.0/10.5 °C
  hysteresis, tuned for about 19 °C room temperature. User observation: in warmer weather,
  the rule can fire frequently even when the real-world mould risk is low. The weather
  conditions for this observation are not present currently, so it is not reproducible now.
  Code TODO: derive the threshold from room temperature. The rule also has a calculated
  mould-risk gate and a "dew point within 4 K of outside → skip" gate.
- **The indoor/outdoor threshold needs calibration.** The dehumidify rule uses a
  4 K dew-point difference. Heating alone is not a reason to replace this with
  absolute humidity (§1). Choosing a different quantity or threshold requires
  agreement on the intended drying behavior and validation against observed data.
- **f_Rsi needs empirical calibration** (§2).
- **Window tuning** — seasonal averaging windows (§2, bedroom).

## 4. Design principle

**Physically grounded over empirical.** Prefer direct physical quantities (dew point,
absolute humidity, surface temperature) over indirect proxies (relative humidity) when
both convey the same information. Relative humidity alone mixes temperature and
moisture, so thresholds on it break when temperatures shift.

## Sources for moisture definitions

- [Vaisala: The many faces of water vapor](https://www.vaisala.com/en/application-note/many-faces-of-water-vapor-relative-humidity-dewpoint-mixing-ratio) — vapor pressure, heating during ventilation, dew point, absolute humidity, and mixing ratio.
- [National Weather Service: Dew Point vs Humidity](https://www.weather.gov/arx/why_dewpoint_vs_humidity) — dew point at constant pressure and the distinction from relative humidity.
- Current project formulas and thresholds:
  `app/src/home_state/items/absolute_humidity.rs`, `app/src/home_state/items/dewpoint.rs`,
  `app/src/home_state/items/temperature.rs`, `app/src/home_state/items/relative_humidity.rs`,
  `app/src/home_state/items/risk_of_mould.rs`, and
  `app/src/automation/action/dehumidify.rs`.

Related: [apartment context](apartment.md), [home state](home-state.md), [heating control](heating-control.md).
