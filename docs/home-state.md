# Home State

Home state derives higher-level values from raw device state, other home states, and user triggers. The `HomeStateModule` struct owns the calculation loop directly. `HomeStateClient` provides read-only access to the latest published snapshot.

## Calculation and events

Each observed device-state change resets a 50 ms debounce timer, but cannot delay the next regular update. A new trigger causes immediate recalculation. After calculation the next regular update is scheduled for 30 seconds later. Publication replaces the current snapshot before sending notifications. Separate [queues](infrastructure.md) carry all populated points to observability, changed values to HomeKit, and changed room temperatures to the thermostat ACL. The first point counts as a change. Tokio `watch` stores the latest snapshot and wakes automation. Publication retains the snapshot even without subscribers.

Live calculation uses Rayon. Shifted-time calculations in tests stay sequential because Rayon workers do not inherit the Tokio time override.

Source: `app/src/home_state/mod.rs`, `app/src/home_state/calc/mod.rs`.

`StateCalculationResult` in `app/src/home_state/calc/result.rs` owns the time series. All providers read the same previous history during calculation. Only after they finish does the loop trim and update each series in place. It keeps the point active at the cutoff and all later points. If calculation produces no new value, the last stored point remains visible with its original change time.

`snapshot.rs` shares only the latest point of each nonempty series, the calculation time, and the publication correlation ID. Publication compares values with the previous snapshot, or with the restored values for the first live update.

## SQLite change history

At startup, `app/src/home_state/persistence/` restores the last 25 hours of changes for each current tag, including the point active at the cutoff with its original timestamp. For identical timestamps, the last row by ID wins. The same rows seed the in-memory history and write deduplication. Invalid timestamps or incompatible payloads in the selected rows stop startup with the tag name.

The module calculates and publishes once before the main loop starts. It does not replay inputs, fill downtime gaps, or recalculate old values with new logic. Items without stored points start with empty history. Live calculations use the rolling in-memory history.

After notifying subscribers, the calculation loop compares every populated point against the last committed Rust value. Serde validates each changed payload. Invalid values are logged and skipped without updating their stored history. One transaction appends all valid changes. A failed transaction gets one retry before the next snapshot. Repeated failures can leave gaps. No heartbeat or downtime records are stored.

`home_state_tag` maps external `(channel, name)` to a stable ID. `home_state` records that ID, the change time in Unix microseconds, and one complete value. Order by `timestamp_us`, then `id`. The first point can predate collection. If a different value would precede or tie the last stored change after restart, use the live snapshot time, no earlier than the last stored time.

`home_state.value` is JSON text. The tag identifies the item, so only its payload is serialized. No value type or unit is stored. Home-state payloads use the [core Serde formats](core.md#serialization). Completion times are ISO timestamps in home-state JSON; device-state measurements retain their existing Unix milliseconds. Manual heating overrides include `mode`, `temperature` and `trigger_id`. Keep serialized field names stable or migrate the existing values. When renaming items, migrate tags in place to preserve their IDs.

### Offline VictoriaMetrics backfill

`scripts/backfill_home_state.py` (Python 3.11+, standard library) reads raw sample exports into a **new staging database**. It refuses to open an existing output file. Example for one UTC day, end exclusive:

```sh
python3 scripts/backfill_home_state.py --url http://prom.home.lan \
  --start 2026-12-05 --end 2026-12-06 /tmp/home-history.sqlite
```

The importer sorts and deduplicates samples in daily batches. It uses sampling times, not original change times, and keeps retired items. It counts conflicting values at the same millisecond and incomplete setpoint ranges. Unknown valve adjustment codes are skipped and written to stderr as JSON lines `[timestamp_ms, channel, item, code]`. For example, on 10 January 2026 two bathroom series reported `-5`, which is not the documented `MustOff` code (`-4` in `712dcd9f`). Each batch commits separately. If the run fails, the output is partial. Start again with a new path.

**Known gap:** On 8 December 2025, 13 series have conflicting or implausible readings from 15:21:17.304 through 20:51:21.668 UTC. For example, cumulative fridge energy drops from about 702 kWh to 25.64 kWh and returns to 702 kWh. The importer excludes this interval for `BAD_SERIES` before deduplication. No gap marker is stored: do not carry the preceding value through this interval during analysis.

Do not use the staging file for application startup. VictoriaMetrics rounds floats, lacks trigger IDs and contains historical variants that the current application cannot deserialize. For manual mode, prefer the direct temperature metric, otherwise use the matching target upper bound from the same publication or within the next minute of manual mode. For older scalar setpoints, use the device-to-calculated-target cutoffs in `96d7f84a`: 22 November 2025 at 15:08 UTC for Room of Requirements, 21 December 2025 at 18:00 UTC elsewhere. Earlier values are thermostat feedback, not user requests. Before `9fe8b432`, a manual target of zero represented an off request. Unresolved temperatures remain absent. Review these inferred values before merging with native history.

## Providers and dependencies

Each item has an identifier and a `DerivedStateProvider<ID, T>` implementation. `HomeStateValue` and the exhaustive provider dispatch live in `app/src/home_state/items/mod.rs`; generated ID and downcasting types follow [macro conventions](macros.md).

`StateCalculationContext` lazily reads derived state and history, raw device state, triggers, and calculation traces. `active_trigger` filters for an active request; `latest_trigger` can include inactive history. Trace metrics are suppressed during shifted-time calculations. See `app/src/home_state/calc/context.rs` for the current API and [triggers](triggers.md) for lifecycle semantics.

**Keep the dependency graph acyclic.** Requests can recursively calculate other items. Moka single-flight coalesces requests for the same ID; a cycle can block a waiter. Runtime cycle detection is not enabled.

Return `None` when required dependencies are missing. Preserve the distinction between missing input and a valid zero or false value.

## Calculation conventions

Keep context access in the provider and extract non-trivial computation into functions that can be tested with plain data. Trivial mappings need no extra abstraction. When extending a monolithic provider, use per-variant helpers while preserving existing behavior.

Trace calibration constants alongside calculated values with `ctx.trace`. Test physical reference values, intended scenarios, boundaries, and time behavior; provider/context integration tests remain appropriate when the behavior under test is dependency or wiring behavior.

Read [core](core.md) for timestamp semantics, interpolation, units, and weighted aging. Read [calculation physics](calculations.md) before changing the moisture/mould items, and [heating control](heating-control.md) before changing heating items. For feature engineering, see [probabilistic state estimation](probabilistic-state-estimation.md).

Related: [device state](device-state.md), [commands and automation](commands-and-automation.md), [HomeKit](homekit.md).
