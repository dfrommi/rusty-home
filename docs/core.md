# Core Types and Time Series

Read this before using historical state or estimation helpers in calculations and rules. The time DSL and deterministic `DateTime` guidance live in `<repo-root>/AGENTS.md`. Current time APIs are in `app/src/core/time/`.

## Calendar dates

`Date` represents a local calendar date (`YYYY-MM-DD`). `Date::now()` follows `DateTime::now()`, including the task-local test clock. Subtracting two dates gives a signed integer count of calendar days. Use `Duration` for elapsed time instead: a local day can span 23 or 25 hours.

Use `crate::core::time` instead of Chrono so calculations respect the task-local clock. `app/build.rs` runs the rules in `app/arch-lint.toml` during Cargo builds and checks. The `no-chrono` rule rejects Chrono imports and qualified paths outside `app/src/core/time/`. It does not catch references inside macro arguments or `extern crate` declarations.

## Timestamp semantics

`DataFrame` drops consecutive identical values on insert. Timestamps mark when a value became active, not the arrival time of the latest identical message. Home-state calculation reuses the previous timestamp when its calculated value is unchanged.

An elapsed-time check therefore measures the duration of the stored state, not sensor freshness. Device-state storage can also suppress changes within a measurement's minimum storage delta; use [availability](device-state.md) for receipt freshness.

For SQLite change history, order each series by `timestamp_us`, then `id` to resolve ties. The interval between changes describes the recorded state, not necessarily the physical duration. Sparse history alone cannot distinguish an unchanged state from missed transitions during an outage.

Source: `app/src/core/timeseries/dataframe.rs`, `app/src/home_state/calc/context.rs`.

## Serialization

- `FanSpeed` stores one JSON string (`off`, `low`, `medium`, or `high`) in device state, home state, fan commands and the `airflow` field of fan triggers. Only the observability adapters map these speeds to metric codes `0`, `2`, `3` and `4`, respectively.
- `DateTime` uses Chrono's RFC 3339 timestamp with an offset. `Duration` uses ISO 8601 strings, for example `PT8H15M`. Serialization drops fractional seconds.
- `Range<T>` writes `min` and `max` using the payload type's representation. It also reads the previous `from` and `to` keys.
- `RateOfChange<T>` stores and compares the hourly rate. Its sole serialized field is `per_hour`. Both constructors normalize once. Intervals below one second still give a zero rate. The original observation interval is not retained.

## Interpolation and historical features

- `LastSeenInterpolator` holds the previous value: use it for booleans and categories.
- `LinearInterpolator` interpolates between points: use it for continuous measurements where that assumption fits.
- Check uninterrupted conditions against the sequence of readings. An accumulated integral alone cannot distinguish every continuous and intermittent pattern.
- `weighted_aged_sum` weights history by `exp(-age / tau)` and scales the integral to hours.
- `weighted_aged_mean` normalizes the weighted sum. The implementation returns zero for zero total weight.
- Tau is the time constant. Half-life is `tau * ln(2)`.

Read `app/src/core/timeseries/` and `app/src/core/math.rs` for current signatures. For feature selection, parameter coupling, and fitting, see [probabilistic state estimation](probabilistic-state-estimation.md).

## Units and mathematical models

Reuse units in `app/src/core/unit/` before adding one. Units such as `DegreeCelsius` and `Percent` divided by `Duration` produce `RateOfChange<T>`. Ranges live in `app/src/core/range.rs`.

Choose the simplest model that represents the intended relationship: direct mappings for sensors, established formulas for physics, smooth functions for continuous estimates, and discrete logic for genuinely discrete decisions. Sigmoid and tanh helpers live in `app/src/core/math.rs`.

Related: [calculation physics](calculations.md), [home state](home-state.md), [commands and automation](commands-and-automation.md).
