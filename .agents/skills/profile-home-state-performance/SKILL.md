---
name: profile-home-state-performance
description: >
  Profile latency in rusty-home's derived home-state update path. Use when asked
  to investigate or improve `HomeStateModule::update_context`,
  `calculate_next_result`, `collect_home_state_data`, or cache wait time in
  `StateCalculationContext`. This covers source instrumentation and production
  trace comparison. For general Grafana incident analysis, use
  `debug-with-grafana`.
---

# Profile Home-State Performance

Use this workflow to find the measured cost before changing the home-state calculation path. For datasource details, read `<repo-root>/docs/observability.md`. For GCX and general TraceQL use, follow `debug-with-grafana`; do not duplicate its query reference here.

## 1. Establish a production baseline

1. Confirm which build is running. Do not expect newly added spans before that build is deployed.
2. Query recent `update_context` roots in the local `home-tempo` datasource. Get its UID from `<repo-root>/docs/observability.md`:

   ```sh
   gcx traces query -d <home-tempo-uid> \
     '{ resource.service.name = "rusty-home" && trace:rootName = "update_context" }' \
     --since 5m --limit 50 -o json
   ```

3. Summarize the sample size and median, p95, and maximum duration. Fetch one typical trace and one slow trace. Do not print the full raw query output.

**Done when:** the baseline describes both typical and slow updates, with trace IDs for the examples.

## 2. Map time to the existing spans

Inspect the whole trace before adding instrumentation:

- `update_context` is the update root.
- `calculate_next_result` covers the calculation call and records whether the live path used parallel calculation.
- `collect_home_state_data` measures the outer state-data collection on the parallel path.
- `calculate_home_state` spans measure provider bodies and are grouped under type spans.
- `emit_events` measures event emission.

Rayon work can overlap. Do not add concurrent child-span durations together as if they were sequential wall time. Compare span intervals and the root duration.

**Done when:** the measured spans explain the main part of the root duration, or identify the exact gap that still needs instrumentation.

## 3. Instrument only the unresolved phase

If the existing spans do not explain a material gap, add the smallest set of temporary spans or counters that can separate the candidate costs. Prefer a few phase boundaries over one span per state. Name each span for the operation it measures, not for what the result will be used for.

Keep the code behavior unchanged during the measurement step. Run focused tests, format, and lint before deployment. Ask the user to confirm when the instrumented build is running, then query only fresh traces from that build.

**Done when:** fresh production traces show the unresolved phase and distinguish the competing explanations.

## 4. Change the measured cause

Make the smallest change that addresses the measured cost. Preserve the time-shifted bootstrap behavior: `FIXED_NOW` is a Tokio task-local and is not inherited by Rayon workers, so historical bootstrap calculation stays sequential.

Home-state providers can recursively request other home states. Keep their dependency graph acyclic; the current Moka single-flight cache can block a waiter on a cycle. See the dependency constraint in `<repo-root>/docs/home-state.md`.

**Done when:** a focused test verifies the intended behavior and a new production trace measures the change.

## 5. Verify and clean up

Run `cargo fmt`, `cargo clippy --all-targets`, and `cargo test`. Remove temporary detailed spans and helpers after they answer the profiling question. Keep only high-level spans that remain useful for future traces. Compare the new sample with the baseline using the same root query and time-window method.

**Done when:** all checks pass, temporary instrumentation is removed, and the before/after trace comparison is recorded.
