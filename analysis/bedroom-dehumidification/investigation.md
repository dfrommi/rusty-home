# Bedroom dehumidification — protect the cold corner without unnecessary runtime

## Current understanding

The wall sensor sees warmer **and drier** air during runs. A smaller dew-point fall at Tado persists beyond many runs. Neither establishes the temperature or humidity at the vulnerable surface. The fixed 10 °C room dew-point stop threshold can disagree with the corner protection objective. Test that disagreement before changing runtime. Keep the [wall sensor](../bedroom-wall-sensor/investigation.md) out of automatic stop decisions.

## Open questions

- Does the upward air stream reach the upper corner, and how long does the surface benefit last after shutdown?
- Is the model too cold there, or does the fixed cutoff leave the surface damp? Measure before increasing runtime. The [resident's noise and occupancy preferences](../../docs/apartment.md#dehumidification) still apply.

## Pending follow-up

**Objective:** Determine whether long runs still reduce room moisture when the appliance shows about 50% RH. The resident suspects excess runtime. Distinguish an appliance-local reading from poor circulation or diminishing room-wide drying. Preserve corner protection. Continuous mode is intentional; Rusty Home decides when to stop. The tank alarm needs no automation.

**Ready when:** Collecting data; deployment not yet verified. No Rusty Home appliance climate series assessed as of 21 December 2026. Find the first overlapping device-state changes in `temperature/bedroom_dehumidifier` and `relative_humidity/bedroom_dehumidifier`. Check actual coverage against `fan_activity/bedroom_dehumidifier`, the window and external sensors. An initial value can predate deployment. Record the last run assessed when advancing this check.

- **Drying during long runs:** Start an exploratory comparison once several complete runs on different days have paired appliance and room temperature/RH before, early, late and after operation. For runs of at least 25 minutes, compare minutes 10–18 with 23–31 while still on, then 15–45 minutes after stopping. Count how many usable runs actually reached about 50% internally. If none did, leave that question open.
- **Fan speed:** Compare Medium and High only when both have repeated, stable-speed runs under comparable starting moisture, temperature and ventilation conditions. Account for time of day: the rule schedules speed. Do not block the first check on this one.
- **Corner protection:** Revisit separately when surface measurements from the validation plan below are available. Appliance air readings cannot validate the corner temperature.

**Next check:** Adapt [compare.sql](../bedroom-wall-sensor/compare.sql) and [evaluate.sql](evaluate.sql) for the new dates and series. Both depend on the first query's **fixed December cutoff**; preserve the historical reproduction. Retain the window, manual-trigger and timing checks. Compare dew-point trajectories at the appliance, wall and Tado. Report pairing gaps, usable counts and rebound. A sustained appliance/room difference alone does not prove recirculation. Continued room drying argues against stopping on display RH. If room drying repeatedly levels off early, evaluate an earlier stop in shadow mode before proposing a live trial. Do not infer compressor operation or water removal rate from fan speed.

## Investigation history

### 2026-12-21
Feedback: #1
Investigated revision: 882583a5d9471f42de6b6ff9276c2fbf5fd7121c

**Context.** Follow-up to #1, not a second independent report. The resident described the intake facing the room and the outlet blowing upward along the exterior wall toward the vulnerable area about two metres above. This suggests two possible mechanisms: lower local vapor pressure and greater heat transfer to the surface. Air temperature alone cannot distinguish them. We do not know that the plume reached the corner or that placement was constant throughout the sample.

**Reproduce.** Backup started 2026-12-21 17:10:35 UTC. Same period as the wall investigation: 1 November 00:00 to 21 December 17:00 exclusive, 2026, Europe/Berlin. From the Parquet directory, set `repo` to the repository root and run both queries in one session:

```sh
cat "$repo/analysis/bedroom-wall-sensor/compare.sql" "$repo/analysis/bedroom-dehumidification/evaluate.sql" | duckdb -no-agent -bail :memory:
```

**Air measurements.** Of 91 complete fan runs, 64 met the [isolation and window checks](../bedroom-wall-sensor/compare.sql). Excluding nearby bedroom fan triggers left 63. This does not establish automatic control or compressor activity. [Evaluation](evaluate.sql) pairs temperature and RH changes within 60 seconds on each device, using the last pair before start (30-minute window), late in operation (last 15 minutes), and 15–45 minutes after stop. Compute dew point using the positive-temperature formula in `app/src/home_state/items/dewpoint.rs`. These are device-specific readings, not the controller's blended room estimate.

| Sensor | Runs | Median warming | Median RH change | Median dew-point change | Median dew-point change after stop vs baseline |
|---|---:|---:|---:|---:|---:|
| Outer wall | 42 | +1.00 °C | −8.12 points | −1.04 °C | −0.57 °C (39 runs) |
| Tado | 55 | +0.09 °C | −3.50 points | −0.73 °C | −0.46 °C (55 runs) |

Warming alone lowers RH but would leave dew point unchanged at constant vapor pressure. In 36 shared runs, the dew-point fall was larger at the wall 28 times (median paired difference 0.24 °C). The reverse occurred in eight. Only ten pairs had both endpoints within five minutes across devices. The effect is consistent with local drying, not a calibrated measure of the plume. Sensor response lag, heating, air mixing and change-only storage can bias results. At the same hour the previous day with the fan off, the fall was smaller in all 9 available wall comparisons and all 15 Tado comparisons. This is not a randomized control.

**Stop behavior.** `app/src/automation/action/dehumidify.rs` requires the smoothed bedroom mould-risk flag, but also stops requesting drying below 10 °C room dew point and requires more than 10.5 °C to restart. Other gates include sleep, fan timing, ventilation and outdoor dew point. `app/src/automation/resource_plan.rs` gives manual requests and night blocking priority. Compare the [model](../../docs/calculations.md#bedroom-dehumidifier-feedback) with recorded fan transitions, not assumed command reasons.

Use the most recent recorded corner estimate and room dew point (each at most 30 minutes old). Their difference is the **instantaneous margin**, not the smoothed risk flag. At 27 of 63 stops across 21 days, the flag was true, margin below 3 K and dew point below 10 °C. All 27 had a dew-point change within the preceding minute; 26 runs were under 30 minutes. Consistent with the fixed cutoff, not proof it caused each stop. Git does not identify deployed revisions. Historical samples can lag changes.

At +45 minutes, still inside the nominal 60-minute pause, all 27 margins were below 3 K (median 0.59 K; nine nonpositive). Only four dew points exceeded 10.5 °C. This is **not** a count of failed restarts or observations of condensation. The model assumes a constant surface factor of 0.55 and ignores local airflow. Substituting 0.65 or 0.70 at follow-up leaves 21 or 16 of those 27 below 3 K respectively, keeping the original sample fixed. Those factors are sensitivity checks, not measurements.

**Decision: measure before changing control.** Keep the upward placement for now if consistent with appliance clearances. Do not equate warming at the wall sensor with a warmer corner. A candidate for shadow evaluation is a continuous corner margin in home state, alongside the existing smoothed risk. Compare its stop recommendation with the fixed dew-point gate without bypassing runtime, rest, sleep or user protections. Check for unreachable targets before asking for longer runs.

**Validation.** On several cold days, measure the same painted corner spot with a surface thermometer before a normal run, near stop, and 15 and 45 minutes later. Compare a nearby similar surface outside the jet. Log times, fan speed and ventilation. If possible measure air temperature/RH near the corner, away from direct exhaust, to estimate local dew point. Compare with similar fan-off periods. If measured margins remain adequate after stops despite model warnings, recalibrate the estimate first. If repeatedly low after cutoff, test a margin-based policy in shadow mode. A live trial would need to reduce time at high measured surface RH without unacceptable noise or runtime; replay cannot show that benefit.

### 2026-12-21 — appliance display and new measurements
Feedback: none
Investigated revision: 882583a5d9471f42de6b6ff9276c2fbf5fd7121c

**Evidence.** The runtime concern came from conversation, not a new numbered observation. One example from Home Assistant five-minute statistics (`sensor.dehumidifier_34e8_humidity` and `sensor.dehumidifier_34e8_temperature`): during the 11:21–11:46 run on 21 December (Europe/Berlin), mean internal RH fell from 73% at 11:15–11:20 to 52.1% at 11:40–11:45. Internal temperature fell from 18 to 17 °C. At 11:44 Tado reported 59.9% at 17.88 °C. Internal RH rebounded to 68.1% at 12:00–12:05. Internal warmth alone does not explain that difference. Sensor response, calibration and local air circulation remain plausible.

**Counterexample to wasted runtime.** Of 63 screened runs above, 27 lasted at least 25 minutes. Only five had paired Tado readings both near minute 15 and at minutes 23–31 while running. Dew point continued to fall in all five (median additional drop 0.47 °C). This small, change-selected sample did not include simultaneous internal measurements across runs.

**Decision.** Added the two appliance measurements to device state in the working tree after the baseline revision, for time-aligned analysis only. No automation change. Confirm collection from the export rather than assuming the implementation date was the deployment date.
