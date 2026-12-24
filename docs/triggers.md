# User Triggers

Triggers persist user requests with a logical target, creation time, execution-start time, expiry, and optional correlation ID. The trigger context follows the context + client + service pattern.

## Activity versus execution start

- `timestamp`: when the trigger was created.
- `active_until`: optional expiry. `is_active()` requires creation at or before now and expiry strictly after now, if present.
- `active_from`: optional execution-start time. It does **not** gate `is_active()`; `execution_started()` checks it separately.

The planner sets execution start with `set_triggers_active_from_if_unset` and expires older requests with `disable_triggers_before_except`.

`get_latest_triggers()` returns the latest request per target as of the current time. Callers filter activity where needed. `get_latest_trigger(target)` also permits inactive latest requests; this supports historical comparisons. Both lookups preserve the stored expiry, even for inactive requests. Shifted-time reads exclude future creation times and hide execution-start times that are still in the future.

Source: `app/src/trigger/mod.rs`, `app/src/trigger/service.rs`, `app/src/trigger/adapter/db_sqlite.rs`.

## Target mapping and consumers

`UserTrigger::target()` maps each request to its `UserTriggerTarget`; both live in `app/src/trigger/domain/mod.rs`. New requests need that mapping, a source, and a consumer. Merely adding an enum variant or a HomeKit binding does not implement the downstream effect.

Related: [HomeKit](homekit.md), [remotes](remotes.md), [home state](home-state.md), [commands and automation](commands-and-automation.md).
