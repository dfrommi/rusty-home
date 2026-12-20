# System Architecture

Two input paths converge on home-state calculation, which drives automation and command execution.

## Data flow

1. **Device input:** MQTT and HTTP adapters feed [device state](device-state.md). Stateful protocol integrations may cross an [anti-corruption layer](acl.md) before translation to device state. Accepted changes are persisted before notifications drive recalculation.
2. **User input:** HomeKit and remote frontends feed [triggers](triggers.md), which persist requests and emit `TriggerAdded`.
3. **Derivation:** [Home state](home-state.md) combines measurements, other derived values, and triggers into a snapshot. It recalculates on device changes, new triggers, and its regular timer.
4. **Planning:** The automation runner evaluates priority-ordered resource plans against the latest snapshot on `SnapshotUpdated` or its own 30-second timer. Pending notifications produce one plan.
5. **Execution:** `CommandService` classifies the requested effect and checks the latest successful execution. `CommandDispatcher` selects one backend capability and physical target.
6. **Feedback:** External device reports return through device-state adapters. Automation creates notification commands, and the command context dispatches them through the selected backend.

Priority, command-state classification, deduplication, and default-command behavior are defined in [commands and automation](commands-and-automation.md). Physical state mappings and command target mappings are independent.

## Composition and source map

The composition root is `app/src/main.rs`. `app/src/runtime.rs` supervises the application tasks. See [context and Rust module structure](module-structure.md) for wiring conventions.

- `app/src/acl/`: stateful boundaries over difficult external device interfaces.
- `app/src/device_state/mod.rs` and `state_service.rs`: input wiring, persistence, and events.
- `app/src/trigger/mod.rs` and `service.rs`: user request lifecycle.
- `app/src/home_state/mod.rs` and `calc/`: derivation and snapshots.
- `app/src/automation/planner.rs`: resource evaluation and trigger bookkeeping.
- `app/src/command/service.rs` and `adapter/mod.rs`: execution decisions and dispatch.

Related: [HomeKit](homekit.md), [remotes](remotes.md), [energy meters](energy-meter.md), [infrastructure](infrastructure.md), [observability](observability.md).
