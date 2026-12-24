# User Triggers

Triggers persist user requests with a logical target, creation time, execution-start time, expiry, and optional correlation ID.

## Activity versus execution start

- `timestamp`: when the trigger was created.
- `active_until`: optional expiry. `is_active()` requires creation at or before now and expiry strictly after now, if present.
- `active_from`: optional execution-start time. It does **not** gate `is_active()`; `execution_started()` checks it separately.

The planner calls `TriggerClient::update_active_triggers` once per plan cycle. In one SQLite transaction, the client sets missing execution starts for selected requests to the current time and expires unselected, unexpired requests created before the snapshot at the snapshot time. If either update fails, neither takes effect.

`get_latest_triggers()` returns the latest request per target as of the current time. Callers filter activity where needed. `get_latest_trigger(target)` also permits inactive latest requests; this supports historical comparisons. Both lookups preserve the stored expiry, even for inactive requests. Shifted-time reads exclude future creation times and hide execution-start times that are still in the future.

Source: `app/src/trigger/mod.rs`, `app/src/trigger/client.rs`, `app/src/trigger/adapter/db_sqlite.rs`.

## Target mapping and consumers

`UserTrigger::target()` maps each request to its `UserTriggerTarget`; both live in `app/src/trigger/domain/mod.rs`. New requests need that mapping, a source, and a consumer. Merely adding an enum variant or a HomeKit binding does not implement the downstream effect.

Related: [HomeKit](homekit.md), [remotes](remotes.md), [home state](home-state.md), [commands and automation](commands-and-automation.md).
