# Commands and Automation

Commands describe requested effects; automation chooses which request wins for a resource. Device-state collection and command routing use independent physical mappings.

## Command behavior and routing

Command-specific structs and target types live in `app/src/command/domain/`. They implement `CommandBehavior` and `CommandTargetBehavior`; the aggregate enums delegate to them in `domain/mod.rs`. Command behavior defines the logical target, display parts, and state classification. Targets can provide a default command or return `None` for actions without one.

`CommandClient` owns execution checks. `CommandDispatcher` in `app/src/command/adapter/mod.rs` exhaustively matches commands and selects exactly one backend capability and physical target ID. There is no backend probing or fallback interface. Keep routing exhaustive so missing routes are compiler errors.

Confirm protocols and physical IDs; adapter state mappings are not evidence of a command route. Heating translation has device-specific constraints: read [heating control](heating-control.md) before changing it.

## State classification and execution guards

`CommandDispatcher::command_state` checks `SetHeating` against the latest thermostat ACL report. An idle TRV is not necessarily switched off. The snapshot-only method returns an error for heating. For other commands, `CommandBehavior::command_state` classifies the requested effect against the snapshot:

| State | Execution behavior |
| --- | --- |
| `Reflected` | Already visible; do not dispatch |
| `NotReflected` | Dispatch unless the same command was successfully sent less than 30 seconds ago |
| `UnobservableDeduplicated` | Dispatch only when it differs from the latest successful command for the target |
| `UnobservableRepeatable` | Dispatch unless the same command was successfully sent less than 30 seconds ago |

The latest successful command is held per target in the in-memory `CommandExecutionRepository`. It is not stored in SQLite and is lost on restart. Source and trigger IDs are trace metadata, not part of the equality check. A different command is not blocked by the same-command window. Reflection takes precedence over debounce.

Only a successful dispatch records an execution. If a TRV report confirms the command between the first check and the write, the second check returns `AlreadyReflected`. No MQTT write or debounce entry follows. Errors in either check count as command errors in traces and metrics. Missing required feedback can produce an error rather than an assumption that the effect is reflected. Do not add per-command cooldown infrastructure for this guard.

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
