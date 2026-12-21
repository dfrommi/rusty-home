# Bedroom wall sensor — avoid mistaking local warming for room warming

## Current understanding

The outer-wall sensor warms more than both bedroom reference sensors during recorded dehumidifier runs. The pattern is consistent with the [reported airflow](../../docs/apartment.md#dehumidification). It does not show a defective thermometer. Treat this as a local air measurement, not a wall surface or independent room reference. Current bedroom control already excludes it.

## Open questions

How soon after a run is the wall sensor representative of its usual location again? This matters only if we plan to use it. If moved, record the move time and repeat the comparison on new runs before combining periods.

## Investigation history

### 2026-12-21
Feedback: #1
Investigated revision: 882583a5d9471f42de6b6ff9276c2fbf5fd7121c

**Question.** Does the wall sensor warm disproportionately while the unit runs, and could that affect automation? The report concerns placement, not a specific incident. Test repeated runs rather than looking for a run at submission time.

**Evidence.** Backup started 2026-12-21 17:01:45 UTC. [DuckDB query](compare.sql), run from the Parquet directory: `duckdb -no-agent -bail :memory: < /absolute/path/to/compare.sql`. Run starts from 1 November 00:00 to 21 December 17:00 exclusive, 2026, Europe/Berlin. Earlier changes establish initial state and comparison periods. Use device reports only. Fan speed is a proxy for operation, not proof of compressor activity.

Of 91 complete off → running → off intervals, 64 met the window and isolation checks: a recent closed bedroom window report, no opening and no other run from 30 minutes before start to 45 minutes after stop. For each sensor take the last recorded change in the 30 minutes before start and in the final 15 minutes of operation. Drop missing pairs. **Excess warming** is the wall temperature change minus the reference change within the same run. This removes a constant offset between locations.

| Reference | Runs (days) | Median wall change | Median reference change | Median excess (middle 50%) | Positive excess |
|---|---:|---:|---:|---:|---:|
| `bedroom_tado` | 36 (28) | +1.00 °C | +0.08 °C | +0.85 °C (0.75–0.98) | 36/36 |
| `bedroom` | 19 (15) | +1.07 °C | +0.23 °C | +0.81 °C (0.76–0.95) | 19/19 |

Samples overlap. Medians of differences need not equal differences of medians. Requiring readings within five minutes of one another at both endpoints retained 10 and 6 runs respectively; median excess was +0.88 and +0.78 °C.

**Alternative explanation: normal warming at that hour.** Six Tado comparisons also had usable data at the same time the day before with the fan off. Median excess was +0.94 °C running versus −0.02 °C off. All six differences favored more local warming during operation. The comparison is small and does not match heating or weather. Stored changes overrepresent periods when readings move. These results cannot establish an airflow-only effect or a universal correction.

**Recovery.** For the 33 Tado pairs with changes on both sensors 15–45 minutes after stop, median excess relative to baseline fell from +0.87 to +0.07 °C. For 15 `bedroom` pairs it fell from +0.82 to −0.19 °C. These are last changes within a broad window, not a measured recovery time.

**Decision: no automation change.** At the investigated revision, `app/src/device_state/adapter/z2m/config.rs` maps both wall readings to `BedroomOuterWall`. In `app/src/home_state/items/`, `temperature.rs` combines `BedroomTado` and `Bedroom` for room temperature and models the corner from room and outside temperatures. `relative_humidity.rs` uses Tado. `dewpoint.rs` and `risk_of_mould.rs` therefore supply `app/src/automation/action/dehumidify.rs` without either wall reading. This is a source check, not a claim about every historical deployment. Keep raw readings intact. Do not subtract a fixed offset or impose a fixed cooldown.

**Validation.** The current input path satisfies the objective. Before using this sensor as a room reference, compare synchronized samples against both references at fixed times after stop and during comparable fan-off periods. Define tolerance from the intended decision first. Require the excess to stay within that tolerance on new runs, not just at the median.
