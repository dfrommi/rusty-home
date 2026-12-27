# Home Calculation Physics

## 1. Fundamental quantities

Both derive from temperature + relative humidity via the Magnus formula (same
saturation-vapor-pressure core, `a=7.5, b=237.3` above 0 °C; `7.6, 240.7` below).

### Dew point

Measured in °C.

- Compares **directly to surface temperatures** without exponentials — the right
  quantity for condensation / mould calculations.

### Absolute humidity

Measured in g/m³.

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

### Thermal bridge (f_Rsi)

There is no physical sensor in the mould-prone bedroom corner (one would be
invalidated by the dehumidifier's air drift), so the surface temperature is derived:

```
T_surface = T_outside + f_Rsi · (T_room − T_outside)      (ISO 13788 / DIN 4108-2)
```

This gives an equilibrium estimate. Two bedroom IR readings on 26–27 December 2026 (corner/room/outside in °C: 14.3/16.66/6 and 14.5/17.27/5) imply `f_Rsi ≈ 0.78`, rather than the earlier assumption of 0.55. Neither reading tests prolonged frost. The corner stayed within 0.2 K of its pre-airing temperature during airing and drying. Treat the stored-heat contribution and response time as provisional, not measured properties of this wall or any other room.

### 3-Kelvin rule / DIN 4108-2

```
margin = T_surface_corner − DewPoint_room
```

- `margin ≤ 0 K` → possible condensation; do not wait for prolonged exposure
- `margin ≈ 3 K` → roughly 80 % surface RH; duration matters
- `margin ≥ 5 K` → conservative dry zone (roughly 70 % surface RH)

The bedroom risk flag is an intervention threshold, not a diagnosis of mould. On 27 December the dew point fell from 12.49 to 10.73 °C after airing and to 9.99 °C after drying, without radiator heat. A wet night can justify continued drying after the corner has cleared 3 K, without also justifying a higher heating floor.

The bathroom question is whether a shower has made the room unusually moist compared with the rest of the apartment. The bedroom question is whether the cold corner stays near condensation. A transient shower peak and prolonged exposure of a thermal bridge call for different averaging periods.

### Bedroom dehumidifier feedback

The appliance display and the outer-wall sensor are not independent measurements of room conditions. See [airflow](apartment.md#dehumidification). Fan activity does not prove compressor operation or moisture removal. A speed change need not end a drying run. See [recorded runs](apartment.md#recorded-runs-and-moisture-changes).

## 3. Calibration limits

The fixed bedroom dew-point cutoff was tuned for about 19 °C room temperature. The resident reports frequent drying in warmer weather despite apparently low mould risk. This has not been reproduced under matching conditions. The indoor/outdoor dew-point difference, seasonal averaging window and thermal bridge factor need empirical calibration. Heating alone is not a reason to switch to absolute humidity.

## 4. Design principle

**Physically grounded over empirical.** Prefer direct physical quantities (dew point,
absolute humidity, surface temperature) over indirect proxies (relative humidity) when
both convey the same information. Relative humidity alone mixes temperature and
moisture, so thresholds on it break when temperatures shift.

## Sources for moisture definitions

- [Vaisala: The many faces of water vapor](https://www.vaisala.com/en/application-note/many-faces-of-water-vapor-relative-humidity-dewpoint-mixing-ratio) — vapor pressure, heating during ventilation, dew point, absolute humidity, and mixing ratio.
- [National Weather Service: Dew Point vs Humidity](https://www.weather.gov/arx/why_dewpoint_vs_humidity) — dew point at constant pressure and the distinction from relative humidity.
