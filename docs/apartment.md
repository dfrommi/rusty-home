# Apartment Context

This page records physical context and resident-reported observations that may matter for future smart-home work. It is not a building survey. It separates known setup from observations and unverified explanations. It intentionally excludes the city, street address, source floor plan, and file path. Plan-labeled areas are included at the resident's request.

## Building and envelope

- The apartment is in Germany. The building was built in 1984. The apartment is on the third and uppermost floor, directly below an unused, unheated attic.
- The resident reports no insulation upgrades since construction. The walls feel quite cold in winter. Detailed insulation and roof-construction data are not known.
- The windows are original, with two panes of glass (double glazing).

## Windows and sunlight

The resident described three groups of windows by their sun and condensation behavior:

| Group | Windows | Sun and shade | Winter condensation |
| --- | --- | --- | --- |
| 1 | Six directly south-facing windows: three in the living room and three in the Room of Requirements | No balcony or external shade. They receive direct sun for most of the day when the sun shines. | Condensation occurs. |
| 2 | One side window in each of those two rooms, facing toward the balcony | They receive partial sun only at certain times, depending on the sun's position. The living room's left-side window gets sun on its lower half in the late afternoon from the west. | None reported. |
| 3 | The balcony door and two windows next to it | They rarely receive sun; occasionally the lower part of the balcony door gets sun. | None reported. |

- A roof covers the inner half of the balcony, from the balcony door to the ends of the side walls. Its ceiling is about 2.5 m above the balcony floor. The outer half has no roof and has an installed awning. The awning provides shade for part of the day, but late-afternoon sun from the west reaches the balcony from the side.
- The resident reports less direct sun on balcony-facing windows. Groups 2 and 3 do not develop condensation; the reason is not established.
- External shading cannot be installed at the six group-1 windows under the rental arrangement. These windows have interior pleated blinds mounted at the top of the window frame, rather than on the glass.

## Floor plan areas

The supplied plan labels the apartment as 75.66 m². The following room areas are copied from the plan; they are not field measurements.

| Plan label | Current name or use | Area on plan |
| --- | --- | ---: |
| `Wohnen` | Living room | 24.00 m² |
| `Schlafen` | Bedroom | 14.95 m² |
| `Kind` | Room of Requirements / home office | 10.45 m² |
| `Küche` | Kitchen | 8.58 m² |
| `Diele/Flur` | Hall | 9.84 m² |
| `Bad` | Bathroom | 5.50 m² |
| `WC` | Separate WC | 1.64 m² |
| `GARD.` | Garderobe; not sized on plan, larger than 0.70 m² per resident | — |
| `Balkon` | Balcony | 5.91/2.95 m² as printed |

The seven indoor room areas printed in the table total 74.96 m², which is 0.70 m² less than the plan's stated apartment area. The resident says the Garderobe is larger than 0.70 m², so the listed values do not reconcile if treated as additive areas. The plan does not explain the difference. Its balcony-area notation is retained as printed; the area convention is not stated.

## Room use

- The room called `Room of Requirements` in the smart home is the home office. It is also used for private laptop use in the evenings and on weekends.
- A resident wants heating to switch quickly to EnergySaving after work and ventilation when the room is empty (feedback #3, 22 December 2026). Short desk breaks should not immediately change the mode (resident clarification). Window closure alone does not establish vacancy.
- The living room is used often. The bedroom is usually used for sleeping. The kitchen is used for cooking; it is not used as a dining area.

### Occupied positions and winter warmth

These notes summarize resident observations and a visual review of the rooms. The furniture printed on the landlord's plan is illustrative, not the current layout. The source images are not part of this reference.

- **Office:** The desk is beside the radiator below the south windows. The seated position is close to the window wall and offset from the radiator. The front panel is largely exposed. The desk has open sides and the curtains end above the panel. Check exposure at leg and torso height separately; the desktop can screen one but not the other.
- **Living room:** Both ends of the couch are regularly used, one nearer the windows and one nearer the inner wall. The small radiator is beside the glazed balcony door, below the balcony-facing windows. The large radiator is in the recessed south-facing part of the room. The projecting wall can affect which parts of the large panel are visible from each seat. The two seats need not feel equally warm at the same air temperature.
- **Sun:** The resident reports that direct sun does not reach them at their usual positions, but warms part of the wooden floor. Living-room illuminance is reported to indicate sunshine duration well. The resident expects similar timing in the office and reports no significant solar gain in north-facing rooms. This does not establish equal solar gain in both south-facing rooms.
- **Bedroom:** Warmth matters at bedtime, but little heating is wanted after a few minutes under the covers. Treat sleep separately from seated comfort.

See [local thermal comfort](thermal-comfort.md) for hypotheses and measurements, not established effects of the layout.

## Heating and cost readings

- Heating is supplied by district heating (`Fernwärme`). The resident has no access to the building's heating plant or its controls.
- The apartment still has six radiators. Their locations and the TRV setup are recorded in [heating control](heating-control.md).
- The room response can vary or rise suddenly with an unchanged TRV opening. The kitchen and bedroom are especially difficult: there is little heating effect at first, then a small increase in opening can be followed by a rapid overshoot. This is a resident observation; the cause is not established.
- The resident has heard that the building may use an outdoor-temperature sensor. This is unverified; the resident has no access to the heating plant or its controls.
- Heating cost is a high priority. The landlord's bill arrives well after the heating period, so actual costs are not known during use.
- The resident reads the radiator-mounted allocation meters by hand, almost daily. Their readings have no known physical unit or conversion; see [energy meter](energy-meter.md). Treat them as raw comparative readings, not kWh or delivered heat.

## Ventilation and winter moisture

- The kitchen has no extraction fan; the resident opens its window.
- The resident cross-ventilates multiple times each day in both summer and winter. During longer heat waves with no wind, this produces little or no noticeable draft and does not effectively move hot air out.
- The bathroom has a chimney opening and a fan. The resident reports little noticeable airflow or exhaust. The separate small WC is reported to use the same exhaust principle.
- A sign appears to describe a ventilation schedule of 06:00–22:00 at a stronger level and 22:00–06:00 at a weaker level. The resident believes it controls the fan or fans and cannot change it. The controls, exact scope, and use of German local time have not been independently verified.
- An active dehumidifier is used in the bathroom. After a shower or bath, the resident opens the bedroom window because it is the closest window.
- Winter condensation forms on window glass. It is worst in the bedroom and least in the kitchen. It also occurs on the group-1 south-facing windows; the group-2 and group-3 windows have never had condensation, according to the resident. The resident suspects bedroom occupancy during sleep contributes to bedroom condensation, but this has not been measured.

### Dehumidification

**Resident preferences, 14 December 2026 (not control rules):** The bathroom unit should run during bathing to remove moisture as it accumulates. The bedroom unit should start when the bedroom is empty. A short visit need not interrupt drying, but the unit should stop if someone stays. The resident specified no duration. Neither an apartment-wide presence signal nor the heating sleep mode establishes bedroom vacancy. The resident wants to verify runs afterwards without noticing them in person.

**Resident observations, same date:** The bedroom unit blows directly onto the outer-wall sensor (`bedroom/temp_sensor_outer_wall`). Its reports describe local conditions, not independent evidence of room drying or corner surface temperature. The recovery time is unknown. The resident suspected long runs and recalled the unit still running with about 50% RH on its display. This was a local reading, not a target or a requested stop threshold. See [what the fan reports measure](calculations.md#bedroom-dehumidifier-feedback).

**Bedroom unit, 21 December 2026:** The intake faces the room and the outlet blows upward along the exterior wall toward the vulnerable corner about two metres above. The effect on the corner surface is unmeasured. Continuous mode is intentional: Rusty Home decides when to run. The appliance beeps when the tank is full. Its internal temperature and relative humidity are recorded separately for analysis, not used as room measurements or stop criteria.

#### Recorded runs and moisture changes

A retrospective review of a Rusty Home SQLite backup covered 1 October through 14 December 2026 (partial final day). It counted each complete Off → nonzero speed → Off interval in `fan_activity/bedroom_dehumidifier`, ordered by timestamp and ID. The 94 intervals had a median duration of 19.7 minutes. Five exceeded 31 minutes; the longest lasted 49.5 minutes. No later speed change explained these overruns. The backup had no decision trace to establish the cause.

For 52 runs, Tado temperature and humidity readings were at most 15 minutes old at start, stop and 55 minutes after stop. The bedroom window was last reported closed within a day before start, with no opening reported through follow-up. Relative to start, the median paired change in **Tado-only** dew point was −0.74 °C at stop and −0.33 °C at follow-up. This suggests a partial rebound. Sparse reports can hide changes. The comparison does not establish cause or an optimal runtime.

#### Bathroom plug history

In the same backup and period, `bathroom/dehumidifier_plug` had 148 switch records, no new watt readings and 964 cumulative energy records. The counter advanced 9.65 kWh from the last pre-period record without a recorded decrease. The last stored power reading (0.4 W on 31 January 2026) does not represent average load during the review. The records do not identify the cause or establish consumption per run. These readings belong to the bathroom unit only.

## Summer heat

- The apartment overheats. The Room of Requirements is affected most, followed by the living room. During longer heat waves, the bedroom also becomes too hot and disrupts sleep. Room temperature can approach 30 °C.
- A mobile air conditioner is moved between rooms. It is usually used in the Room of Requirements and rarely in the living room.

## Guidance for future changes

- Do not infer kWh or physical heat delivery from the radiator allocation-meter readings without a verified conversion.
- Treat the changing room response at a fixed TRV opening as an observed condition with unknown causes. The central plant, any outdoor-temperature compensation, and external heating controls are not directly observable or controllable from the apartment.
- Treat the ventilation schedule and the suspected outdoor-temperature control as unverified reports, not dependable automation inputs.
- Account for strong south-facing solar gain, limited shading, winter window condensation, and room-specific use when designing heating, cooling, or ventilation behavior.

Related: [heating control](heating-control.md), [calculation physics](calculations.md), [energy meter](energy-meter.md).
