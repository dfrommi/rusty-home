# Heating evaluation plan

**Status: offline research, not deployed.** The original plan below predates the December 2026 historical analysis. No calibrated comfort thresholds, savings or preferred valve strategy have been established.

## Offline findings (13 December 2026)

**Objectives clarified by the resident:** in Comfort, seek cozy warmth at the occupied position. In other automatic modes, panel warmth has no value by itself. Evaluate setback and subsequent recovery together, including time to restore comfort. Do not assume a deeper setback costs more overall. Preserve manual intent, ventilation, air limits and moisture protection in either case.

**Sources and limits:** manual SQLite `energy_reading` records retain unchanged observations that device-state history can omit. The SQLite backup used for this analysis contained no derived home-state history. Current versions [store home-state changes](home-state.md#sqlite-change-history) in SQLite. Use recorded VictoriaMetrics targets, not today's calculations, for historical intent. Home Assistant hourly statistics and the SQLite outside series share the Weather.com source; agreement checks interpolation, not weather accuracy. The office effective-opening series has a recording gap from 15 February to 8 November 2026. Never carry the last opening across that gap. Do not infer historical running state from a configured limit.

**Observations:** in the office and on both living-room panels, a linear fit to positive panel–air degree-hours predicted roughly daily raw allocator increments about as well as threshold and power alternatives on later observations. This does not validate subdaily billing. In the office, cooling after a reported closure was more predictable than heating at a given opening. The same 12% setting after a reduction could accompany further warming or cooling. A slow room-temperature history term added little to the tested forecasts. Recovery after ventilation differed markedly depending on whether the room was already cold before opening the window.

**Hypothesis:** anticipate residual heat before increasing the opening, and test an earlier, gentler restart inside the Comfort band when panel warmth is about to fade. An idealized replay shortened cool periods but increased time at or above the air target. It preserved panel degree-hours by construction, not measured expenditure. The TRV has not demonstrated the required trajectory. Do not apply a panel warmth floor during setback or raise the air ceiling to improve this proxy. Test on new periods before drawing conclusions. See [inlet sensor proposal](heating-control.md#faster-feedback-office-inlet-sensor-proposal-december-2026).

## What counts as an improvement?

The resident wants a cozy home, not just the absence of cold. Warm air can feel chilly after a radiator cools. Cooler air can feel comfortable near a warm surface. The resident reports that the existing humidity correction changes little over the day. The question is whether sustained local warmth can improve comfort at an acceptable cost.

Evaluate **occupied comfort** and **relative expenditure** separately. Less consumption during an uncomfortable day is not automatically an improvement. Reaching a commanded setpoint only tests execution, not whether the command was useful. Keep moisture, condensation and mould protection as constraints, not penalties that savings can outweigh. See [calculation physics](calculations.md).

Start with the office, then the living room. Leave bedroom, kitchen and bathroom control unchanged. Include them in apartment totals to detect consumption shifts between rooms.

## First investigation: what can the readings tell us?

1. Check historical coverage, timestamps, meter resolution and gaps. The resident reads each allocator almost daily. Use consecutive **actual reading times** per radiator, not midnight boundaries or a fixed 24 hours. Distinguish an unchanged reading from a missing observation; verify whether the selected series preserves repeated readings. Check corrections and year boundaries against the [meter records](energy-meter.md).
2. For each valid interval, compute `scaled units = (end cumulative reading - start cumulative reading) × heating factor`. Difference an already scaled cumulative metric directly. Do not apply the factor twice. Investigate negative deltas rather than treating them as zero. Keep interval duration and raw deltas. Only sum matched periods, or label estimates explicitly.
3. Align room, outside and radiator surface temperature histories to those intervals. Integrate by elapsed time, not sample count. Report coverage and exclude unreliable comparisons. Add ventilation, mode durations, sunshine and occupancy evidence where available. Do not assume a heating request proves occupancy.
4. Produce a table of comparable intervals per radiator, zone and apartment. Inspect both good and bad outliers. Compare several intervals together as well: stored heat, meter rounding and heat transfer between rooms can move apparent costs between periods.

The factors come from the resident's annual bill. `TotalRadiatorConsumption::scaling_factor` delegates to `Radiator::heating_factor` in `app/src/core/domain/mod.rs`. `app/src/observability/adapter/device_metrics.rs` exports a scaled metric. These units compare the consumption-dependent part of the bill. They are **not** kWh, euros, instantaneous heat output or radiant panel area. Check billing factor definitions before inferring rated output.

### Two different temperature comparisons

| Interval integral in K·h (time in hours) | Question |
|---|---|
| `∫ max(0, room − outside) dt` | How much indoor–outdoor temperature difference was maintained? |
| `∫ max(0, radiator surface − room) dt` | How closely does sustained panel warmth track allocator units? |

Scaled units per indoor–outdoor degree-hour are a first diagnostic, not a score. A small denominator is unstable. Overheating can inflate the denominator and look efficient. Compare with a fixed desired indoor profile as well. For the second integral, check whether similar totals from hot bursts and sustained low warmth give similar readings. Do not assume a linear meter response or infer subdaily billed consumption from daily totals.

### Expected consumption

Start with matched periods. If enough history exists, test a simple baseline using outside temperature history, intended room use and warmth, sunshine, ventilation, initial thermal conditions and duration. Compare predictions with held-out periods. Report uncertainty. Avoid using the new controller's output as the definition of expected demand.

Show actual minus expected units and, when expected consumption is sufficiently above zero, actual divided by expected. Freeze the reference period and method before evaluating a change. Neighbor heating and central supply conditions remain unobserved. A favorable residual is evidence to investigate, not proof of savings.

## Comfort over time

Start with air temperature and label it as a proxy. `app/src/home_state/items/felt_temperature.rs` currently adjusts for absolute humidity **only in the living room**. Do not assume office history exists for that derived value. Later evaluate [local comfort](thermal-comfort.md) on the same intervals and retain the original comparison.

- Define a preference curve from cold through acceptable to cozy, with diminishing benefit near the preferred conditions and a decline for overheating. Calibrate with resident feedback, not arbitrary example temperatures.
- Score each period before averaging: `∫ comfort(t) × importance(t) dt / ∫ importance(t) dt`. Weight by intended use. No occupied time means no occupied score, not perfect comfort. Count all expenditure, including preheating and idle periods.
- Show cold and overheated minutes, worst sustained discomfort, time to comfort after demand starts and variation. Track radiator warmth as a diagnostic, not proof of comfort. Compare the two couch positions separately when feedback permits.
- Record timestamp, location and a simple rating (cold, slightly cold, comfortable, slightly warm, hot). Note local sensations, changes after a panel warms or cools, and relevant activity or clothing. Keep personal logs out of public docs.

Plot comfort against relative expenditure, one point per interval. Prefer changes that improve one without worsening the other. When both rise, use real examples to decide how much additional cost is worth paying for extra warmth. A later combined score could subtract a weighted cost penalty from comfort; no weight is agreed. Always retain both components.

## Experiment order

1. Establish the consumption baseline and inspect historical comfort proxies. If the baseline is unreliable, report matched comparisons instead of a precise rating.
2. Calibrate surface estimates and collect comfort feedback. Run estimates alongside the [existing controller](heating-control.md) without sending commands. Recompute the same evaluation for old and new periods when the model changes.
3. Test sustained moderate warmth against existing cycling in the office. Compare comfort, air temperature, consumption and overshoot under comparable conditions. Continuous warmth is not necessarily cheaper.
4. In the living room, test whether shifting warmth between the two panels helps either seat without increasing total cost or overheating the other seat. Compare at zone and apartment level, not just per radiator.
