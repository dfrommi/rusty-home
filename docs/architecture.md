# System Architecture

Two input paths converge on home-state calculation, which drives automation and command execution.

## Data flow

1. **Device input:** MQTT and HTTP adapters feed [device state](device-state.md). Stateful protocol integrations may cross an [anti-corruption layer](acl.md) before translation to device state. Accepted changes are persisted before notifications drive recalculation.
2. **User input:** HomeKit and remote frontends feed [triggers](triggers.md), which persist requests and emit `TriggerAdded`.
3. **Derivation:** [Home state](home-state.md) combines measurements, other derived values, and triggers into a snapshot. It recalculates on device changes, new triggers, and its regular timer.
4. **Planning:** The automation runner evaluates priority-ordered resource plans against the latest snapshot on publication through Tokio `watch` or its own 30-second timer. Pending publications produce one plan.
5. **Execution:** `CommandClient` classifies the requested effect and checks the latest successful execution. `CommandDispatcher` selects one backend capability and physical target.
6. **Feedback:** External device reports return through device-state adapters. Automation creates notification commands, and the command context dispatches them through the selected backend.

Priority, command-state classification, deduplication, and default-command behavior are defined in [commands and automation](commands-and-automation.md). Physical state mappings and command target mappings are independent.

## SQLite series catalog

After both state repositories register their tags, `app/src/series_catalog.rs` synchronizes `series_catalog` in one transaction. Join on `(channel, name)` and filter `dataset` to `device_state` or `home_state`. `active` means the current application defines the series, not that it has recent data.

`value_type` is the declared Rust payload type from `StateEnumDerive`, not the SQLite storage type or a unit. For example, a device set point is `DegreeCelsius` and a home set point is `Range<DegreeCelsius>`. The catalog describes the whole payload, not individual JSON fields. Retired series retain their last known type. It is NULL if the series retired before the first sync.

### Parquet export

Run `scripts/refresh_home_data.sh` with SSH access to `home` and the DuckDB CLI to refresh `.home-data/home.sqlite` and `.home-data/parquet/`. The script records the UTC backup start in `.home-data/backup-start.utc` only after a successful export. A missing marker means the local export is not verified.

Run `scripts/export_sqlite_to_parquet.sh ./rusty-home.sqlite [OUTPUT_DIRECTORY]` on a snapshot with the DuckDB CLI and SQLite extension. The default destination is `~/sqlite_backup`. The script replaces the `device_state/` and `home_state/` directories and writes `series_catalog.parquet`, `energy_reading.parquet`, `feedback.parquet`, `user_trigger.parquet`, `command_execution.parquet` and `item_availability.parquet`. Availability is a snapshot, not history.

The export requires the `command_execution` table. `command_execution.parquet` contains only [successful dispatches](commands-and-automation.md), with the original `command_json`, extracted `command_type`, timestamp, ID, target, source and optional `user_trigger_id` for joining to `user_trigger.parquet`. An invalid JSON payload retains its raw text with a NULL type.

Read `home_state/**/*.parquet` or `device_state/**/*.parquet` with Hive partitioning. UTC `year` and `month` come from the paths only. `next_timestamp` is the next recorded change for the same series in `(timestamp, id)` order, or NULL for its last record. It can cross partitions and downtime. Do not treat it as proof of [continuous observation](core.md#timestamp-semantics). Include earlier partitions when looking for the state at a boundary.

Both state datasets use the same schema. JSON scalars use `field = 'value'`. Each flat object property produces one row with the original ID and interval. Exactly one of `value_number`, `value_boolean`, `value_string` is set. Fan speeds and RFC 3339 timestamps stay strings. Unsupported shapes stop the export. Join the catalog by dataset, channel and name, not by field.

## Composition and source map

The composition root is `app/src/main.rs`. `app/src/runtime.rs` supervises the application tasks. See [context and Rust module structure](module-structure.md) for wiring conventions.

- `app/src/acl/`: stateful boundaries over difficult external device interfaces.
- `app/src/device_state/mod.rs` and `state_service.rs`: input wiring, persistence, and events.
- `app/src/trigger/mod.rs` and `service.rs`: user request lifecycle.
- `app/src/home_state/mod.rs` and `calc/`: derivation and snapshots.
- `app/src/automation/planner.rs`: resource evaluation and trigger bookkeeping.
- `app/src/command/client.rs` and `adapter/mod.rs`: execution decisions and dispatch.

Related: [HomeKit](homekit.md), [remotes](remotes.md), [energy meters](energy-meter.md), [infrastructure](infrastructure.md), [observability](observability.md).
