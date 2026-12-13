# Device State

Device state records measurements received from external systems. State collection and command routing are independent mappings: matching identifiers do not establish that both paths use the same physical device.

## Collection and persistence

`DeviceStateModule` wires incoming adapters, `DeviceStateService`, and `DeviceAvailabilityService`. The client exposes cross-context access to state and availability.

`DeviceStateService::handle_state_update` checks the latest stored value before saving. Equal values or changes within the item's minimum storage delta are duplicates; stale updates are ignored. An inserted value is saved to SQLite before cache invalidation and event emission.

- `Updated` is emitted for accepted inserted and duplicate values, for observability.
- `Changed` is emitted only for inserted values and drives home-state recalculation.
- Stale values and updates received during shifted time do not emit these events.

Source: `app/src/device_state/mod.rs`, `app/src/device_state/state_service.rs`, `app/src/device_state/adapter/db/`.

SQLite history uses `device_state_tag.id`. Startup creates missing `(channel, name)` tags but does not migrate renamed IDs. For an existing installation upgrading to the new heating IDs, stop the app, back up the database, and run `sqlite3 -bail /path/to/database.sqlite < scripts/rename_heating_states.sql` **before** the first start. The script renames tags in place. If both old and new tags exist for an item, it rolls back rather than merge histories.

## Measurement wiring

Identifiers and value types live in `app/src/device_state/domain/`. `StateEnumDerive` generates the corresponding ID and downcasting types; see [macros](macros.md).

A new measurement type must support numeric storage conversion and database reconstruction as well as adapter parsing. A new device for an existing measurement normally needs an identifier variant and adapter mapping, not another measurement type.

Adapter configuration and parsing live under `app/src/device_state/adapter/`; `app/src/device_state/mod.rs` shows the current adapter wiring. Inspect the selected adapter's channel and payload definitions before changing it. Confirm physical IDs, payload fields, units, and timestamp provenance with the user rather than inferring them from another device.

## Availability is separate from value history

Availability records identify a source and item, and track last-seen time, update time, offline indication, and disabled status. Offline durations come from `DeviceAvailabilityConfig`, with per-source/item overrides. A repeated identical measurement can refresh availability without changing its state timestamp.

Source: `app/src/device_state/availability_service.rs`, `app/src/device_state/mod.rs`. Metric interpretation is in [observability](observability.md).

Related: [home state](home-state.md), [core](core.md), [commands and automation](commands-and-automation.md), [LG WebOS](hardware/lg-webos.md), [energy meters](energy-meter.md).
