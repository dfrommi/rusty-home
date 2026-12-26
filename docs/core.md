# Core Types and Time Series

Use the project clock for deterministic tests. Distinguish local calendar days from elapsed time: a day can span 23 or 25 hours.

## Timestamp semantics

`DataFrame` drops consecutive identical values on insert. Timestamps mark when a value became active, not the arrival time of the latest identical message. Home-state calculation reuses the previous timestamp when its calculated value is unchanged.

An elapsed-time check therefore measures the duration of the stored state, not sensor freshness. Device-state storage can also suppress changes within a measurement's minimum storage delta; use [availability](device-state.md) for receipt freshness.

For SQLite change history, order each series by `timestamp_us`, then `id` to resolve ties. The interval between changes describes the recorded state, not necessarily the physical duration. Sparse history alone cannot distinguish an unchanged state from missed transitions during an outage.

## Interpolation and historical features

Hold the last state for discrete values. Interpolate continuous readings only where the physical assumption fits. Neither approach establishes continuity through an outage. An integral cannot distinguish an uninterrupted condition from several shorter intervals of equal total duration.

For decaying history, distinguish total exposure from the normalized mean. Tau is the time constant, not the half-life. See [estimation and calibration](probabilistic-state-estimation.md).
