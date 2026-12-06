# Home State

Home state derives higher-level values from raw device state, other home states, and user triggers. The `HomeStateModule` struct owns the calculation loop directly; it does not follow the service/client pattern.

## Calculation and events

A device-state `Changed` event resets a 50 ms debounce timer. A new trigger causes immediate recalculation. After calculation the next regular update is scheduled for 30 seconds later. The home-state context emits per-item `Updated` and `Changed` events and a `SnapshotUpdated` event for planning.

Live calculation uses Rayon. Historical bootstrap shifts time in 30-second steps and stays sequential because the Tokio time override is not inherited by Rayon workers.

Source: `app/src/home_state/mod.rs`, `app/src/home_state/calc/mod.rs`.

## Providers and dependencies

Each item has an identifier and a `DerivedStateProvider<ID, T>` implementation. `HomeStateValue` and the exhaustive provider dispatch live in `app/src/home_state/items/mod.rs`; generated ID and downcasting types follow [macro conventions](macros.md).

`StateCalculationContext` offers:

- `get`: current derived state, calculated lazily.
- `all_since`: derived history including current calculation.
- `device_state` and `device_states`: current and historical raw state.
- `active_trigger`: the latest trigger only if active.
- `latest_trigger`: the latest trigger, including inactive history.
- `trace`: calculation metrics, suppressed during shifted time.

Read `app/src/home_state/calc/context.rs` for current signatures.

**Keep the dependency graph acyclic.** Requests can recursively calculate other items. Moka single-flight coalesces requests for the same ID; a cycle can block a waiter. Runtime cycle detection is not enabled.

Return `None` when required dependencies are missing. Preserve the distinction between missing input and a valid zero or false value.

## Calculation conventions

Keep context access in the provider and extract non-trivial computation into functions that can be tested with plain data. Trivial mappings need no extra abstraction. When extending a monolithic provider, use per-variant helpers while preserving existing behavior.

Trace calibration constants alongside calculated values with `ctx.trace`. Test physical reference values, intended scenarios, boundaries, and time behavior; provider/context integration tests remain appropriate when the behavior under test is dependency or wiring behavior.

Read [core](core.md) for timestamp semantics, interpolation, units, and weighted aging. Read [calculation physics](calculations.md) before changing the moisture/mould items, and [heating control](heating-control.md) before changing heating items. For feature engineering, see [probabilistic state estimation](probabilistic-state-estimation.md).

Related: [device state](device-state.md), [commands and automation](commands-and-automation.md), [HomeKit](homekit.md).
