# Commands and Automation

Commands describe requested effects; automation chooses which request wins for a resource. Device-state collection and command routing use independent physical mappings.

## Command behavior and routing

Command-specific structs and target types live in `app/src/command/domain/`. The `Command` and `CommandTarget` enums in `domain/mod.rs` use exhaustive matches to call methods on the concrete types. Command behavior defines the logical target, display parts, and state classification. Targets can provide a default command or return `None` for actions without one.

`CommandClient` owns execution checks. `CommandDispatcher` in `app/src/command/adapter/mod.rs` exhaustively matches commands and selects exactly one backend capability and physical target ID. There is no backend probing or fallback interface. Keep routing exhaustive so missing routes are compiler errors.

Living-room light notifications switch Hue Go directly through the [Hue bridge](device-state.md#hue-bridge). The signal does not change color or brightness. Both HTTP failures and Hue response errors fail the command.

Confirm protocols and physical IDs; adapter state mappings are not evidence of a command route. Heating translation has device-specific constraints: read [heating control](heating-control.md) before changing it.

## State classification and execution guards

`CommandDispatcher::command_state` checks `SetHeating` against the latest thermostat ACL report. An idle TRV is not necessarily switched off. For every other command, the dispatcher calls the concrete command’s `command_state` method with the snapshot:

| State | Execution behavior |
| --- | --- |
| `Reflected` | Already visible; do not dispatch |
| `NotReflected` | Dispatch unless the same command was successfully sent less than 30 seconds ago |
| `UnobservableDeduplicated` | Dispatch only when it differs from the latest successful command for the target |
| `UnobservableRepeatable` | Dispatch unless the same command was successfully sent less than 30 seconds ago |

`CommandExecutionRepository` keeps the latest successful dispatch per target in a shared synchronous cache. The set of targets is fixed. Entries have no expiry or capacity limit because eviction could cause a duplicate dispatch. It appends each success to SQLite `command_execution` with its UTC timestamp in microseconds, target external ID, full command JSON, rule source and optional user trigger ID. Source and trigger IDs do not affect equality. A different command is not blocked by the same-command window. Reflection takes precedence over debounce.

Only a successful dispatch records an execution. If a TRV report confirms the command between the first check and the write, the second check returns `AlreadyReflected`. No MQTT write or debounce entry follows. Errors in either check count as command errors in traces and metrics. Missing required feedback can produce an error rather than an assumption that the effect is reflected. Do not add per-command cooldown infrastructure for this guard.

Before automation starts, the repository loads the highest execution ID per target with its original timestamp. It never replays commands. An invalid latest payload, target mismatch or invalid timestamp logs a warning and leaves that target without history. It does not restore an older row.

Dispatch success does not confirm the physical effect. A crash between dispatch and persistence can cause a repeat. A write failure logs an error but keeps the in-memory guard and successful result. Neither execution history nor trigger history restores the planner’s activation history.

Command JSON and target external IDs are storage contracts. The top-level key is the snake_case command type. `push_notify` uses `operation`, `recipient` and `notification`. Washing machine show commands also include `state` and, for `in_progress`, `progress` and `estimated_end`. A change to either value makes a new command. Dismissals need neither. Home Assistant builds a separate notification payload.

`display_notification` targets one logical display. Like push notifications, it deduplicates successful submissions, not observed delivery. See [OpenEPaperLink](hardware/openepaperlink.md) for configuration and firmware-specific limitations.

Source: `app/src/command/client.rs`, `app/src/command/adapter/persistence.rs`, `app/src/command/domain/mod.rs`.

## Resource plans and rule results

`UserTriggerAction` supports device power, fan speed and door requests only. It sets the duration for each supported action. Heating and remote requests have separate consumers with their own time limits where needed.

Automation reads the latest snapshot from Tokio `watch` at startup, on publication, and every 30 seconds. It waits for the first publication if no snapshot exists. A tick also marks pending updates as seen. Automation does not replay intermediate snapshots or missed ticks. Only the tick and the change notification race in `select!`. A plan runs to completion before another starts, without holding the snapshot lock.

`resource_plans()` in `app/src/automation/resource_plan.rs` associates each `CommandTarget` with a priority-ordered list of `HomeAction` rules. Confirm the target, insertion position, and interaction with user overrides and blocking rules before changing priority.

Rules return `Skip`, `Execute(command)`, `ExecuteTrigger(command, trigger_id)`, or `ExecuteDefault`. An explicit command wins even if execution is later deduplicated. `ExecuteDefault` wins if the target provides a default command; otherwise evaluation continues. An evaluation error stops that resource plan. Each command-producing result produces one command, not a vector.

All actions implement `Rule::evaluate`. See the trait and `HomeAction` dispatch in `app/src/automation/action/mod.rs`.

`ctx.last_activation(self)` returns the snapshot time when this action last won this target. Automation builds the plans once at startup. Each plan keeps its own in-memory history keyed by the action’s external ID. A shared rule can therefore have different histories on different resources. A win counts before dispatch, even if execution fails, is debounced, or is already reflected. Skipped, failed, and unreached rules do not update history.

`decide` selects the first command for one resource without changing history or dispatching. `select_and_record` records the winner, then `process_resource` awaits execution before the next resource. The planner updates trigger execution-start and expiry bookkeeping after evaluating plans. See [triggers](triggers.md).

Source: `app/src/automation/planner.rs`.

## Decision logic and tests

See `app/src/automation/context.rs` for rule inputs. Read state through `RuleEvaluationContext::current` or `current_dp`; use the latter when timestamps matter. `latest_trigger` exposes active triggers supplied to this evaluation context. Missing required state returns an error.

Use pure functions for non-trivial decisions where practical. Discuss thresholds, time windows, hysteresis, missing data, and overrides before implementing. Test intended behavior and boundary cases, not plain delegation. Hysteresis prevents rapid on/off switching; the local helper in `dehumidify.rs` is an example, not a shared API.

Log decision reasons where they are made, using human-readable thresholds. Existing rules use `info!` for decisions and `debug!` for intermediate values. Log delivery depends on configured filters; see [observability](observability.md).

Related: [home state](home-state.md), [core](core.md), [HomeKit](homekit.md), [calculation physics](calculations.md).
