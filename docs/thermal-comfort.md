# Local thermal comfort

**Status: design notes, not a control specification.** See [occupied positions](apartment.md#occupied-positions-and-winter-warmth) for observations and the [evaluation plan](heating-evaluation.md) for how to test the ideas. No dimensions inferred from the pictures are calibration data.

## Why the same air temperature can feel different

A person loses more radiant heat toward cold glass than toward a warm wall. Air cooled by the glass can also descend and spread along the floor. A radiator below a window can help in two ways: direct radiation toward the person and rising warm air that counters the downdraft. A change in comfort when a panel warms does not identify which mechanism helped.

At low air speeds, operative temperature is approximately the average of air temperature and mean radiant temperature. Mean radiant temperature depends on the surrounding surface temperatures and the person's exposure to each surface. A single average can miss a cold side, cold feet or a draft. Clothing, activity and humidity also affect comfort. Use the approximation to explain observations, not to predict personal preference without feedback.

### Hypotheses to test

- **Desk:** Does comfort improve as the panel warms, before room air changes appreciably? When it cools, do feet, legs, hands or the whole body feel cold first? Check for cold air under the desk as well as direct warmth from the exposed panel.
- **Couch:** Can occupants distinguish which radiator is warm? The smaller panel might help near the balcony glazing even if it supplies less total heat. Compare both seats. Do not rank comfort benefit by billing factor.
- **Sun:** Begin with overcast periods. Later compare sunny and cloudy periods at similar outside temperatures, especially after sunset. Use living-room illuminance as a candidate indicator of sunshine timing in both rooms, not as measured heat input. Check artificial lighting and blind positions. Allow different gains per room and gradual release from the floor after sunshine ends. Start without a direct sunlight term on the person.
- **Outside temperature:** Test it as a predictor of cold surfaces, not of heat delivered by a valve opening. Glass may respond quickly; walls and the ceiling below the unheated attic may reflect longer history. Compare a cold night followed by a mild morning with a consistently mild period.

## Measurements for calibration

**Radiator dimensions can wait until configuration.** The most useful first measurements are surface temperatures on a cold overcast day after a stable period without ventilation or direct sun. Record time, room, measurement spot, curtains or blinds, recent ventilation and whether the panel is warming or cooling. Match these times to sensor history later.

| Location | Measure with an IR thermometer |
|---|---|
| Both rooms | Centre and lower edge of glazing, room-facing curtain, known exterior wall away from panel, interior reference wall, ceiling above seat, floor near seat and in room centre |
| Office | South and side windows separately, floor under desk |
| Living room | South and balcony-facing glazing separately, lower balcony door, floor by door |
| Each of the three panels | Near the mounted sensor and at upper, middle and lower front surface; check how well one sensor represents the panel |

Glass and shiny metal can reflect other surfaces. Use a suitable matte high-emissivity reference patch where safe, let it reach the surface temperature and match the thermometer setting to the patch. Ensure the measurement spot fits inside the patch. Repeat at the same locations with naturally warm and cool panels, in milder weather and later with sunshine. No need to deliberately cool an occupied room.

At configuration time, measure panel width, height, depth, floor clearance and visible panel count. Record glazing dimensions, sill height, approximate seat distances, orientation and obstructions at leg and torso height. Confirm which walls are external. Panel depth and fins can affect convection without increasing the visible front area. A billing factor cannot replace these measurements.

## Candidate estimates

1. **Passive surfaces.** For a stable, shaded observation with a substantial indoor–outdoor difference, estimate `k = (air − surface) / (air − outside)`. Test `surface ≈ air − k × (air − outside_history)` on other days. Use separate histories only where observations support them. This is an empirical relationship, not a measured insulation value. Nearby radiators, curtains and attic conditions can change it.
2. **Radiant exposure.** Near room temperature, a first approximation is `mean radiant temperature ≈ air + Σ exposure_i × (surface_i − air)`. Use nonnegative geometric weights for each position, with unmodelled surroundings at air temperature and total weight at most one. A curtain and the glass behind it should not both count as fully visible. This linear approximation becomes less accurate for hot panels. Neither the billing factor nor distance alone gives the exposure.
3. **Solar storage.** Test recent and accumulated sunshine against measured floor warmth. Avoid counting the same gain twice through a warmed surface and a separate solar bonus. Similarly, do not add a room-air rise again as a panel contribution.
4. **Validation.** Compare estimates with actual reports at similar air temperatures. Separate a preference for receiving warmth from relief of cold discomfort. If the average estimate misses local discomfort, investigate drafts and asymmetry before adding more coefficients.

## Implications for later control

Separate **current comfort**, which includes the warm panel, from **passive comfort**, an estimate without its immediate contribution. The latter is not a forecast of the room after prolonged shutdown. A comfortable person beside a warm radiator may still need that warmth. Stopping solely because current comfort reached target could re-create the original discomfort each cycle.

One proposal is to translate the gap between desired and passive comfort into a desired panel temperature range during use. Keep an air-temperature floor, an upper limit, ventilation pauses and building protection. The living room could retain shared air limits but have distinct panel demands. A radiator heats air as well as people; sustained panel warmth may be impossible without overheating or excessive cost.

Do not assume arbitrary surface temperatures can be commanded. The [existing TRVs](heating-control.md) switch on and off, limit opening when on, can stop independently and have delayed surface feedback. Keep the actual room measurement and an honest target on the display. Test demand estimates before redesigning the actuator logic.
