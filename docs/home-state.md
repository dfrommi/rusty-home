# Home State

Home state derives higher-level values from raw device state, other home states, and user triggers. The `HomeStateModule` struct owns the calculation loop directly. `HomeStateClient` provides read-only access to the latest published snapshot.

## Calculation and events

A device-state change notification resets a 50 ms debounce timer. A new trigger causes immediate recalculation. After calculation the next regular update is scheduled for 30 seconds later. Publication replaces the current snapshot before sending notifications. Separate [queues](infrastructure.md) carry all populated points to observability, changed values to HomeKit, and changed room temperatures to the thermostat ACL. The first point counts as a change. One `SnapshotUpdated` notification wakes automation after each publication. Historical bootstrap steps do not publish.

Live calculation uses Rayon. Historical bootstrap shifts time in 30-second steps and stays sequential because the Tokio time override is not inherited by Rayon workers.

Bootstrap can replay periods before a new state had any data. During bootstrap, `lib/infrastructure/src/monitoring/mod.rs` logs only errors from `app::home_state::calc` and its submodules. Other modules still log warnings and errors. Normal filters resume after bootstrap.

Source: `app/src/home_state/mod.rs`, `app/src/home_state/calc/mod.rs`.

`StateCalculationResult` in `app/src/home_state/calc/result.rs` owns the time series. All providers read the same previous history during calculation. Only after they finish does the loop trim and update each series in place. It keeps the point active at the cutoff and all later points. If calculation produces no new value, the last stored point remains visible with its original change time.

`snapshot.rs` shares only the latest point of each nonempty series, the calculation time, and the publication correlation ID. Publication compares values with the previous snapshot, or with the last historical bootstrap result for the first live update.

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
