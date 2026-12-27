# Home state

**Keep calculation dependencies acyclic.** Concurrent requests for one item share an in-flight calculation. A recursive dependency can wait on itself indefinitely. Missing input is distinct from a measured zero or false value. A retained last value is not evidence that the latest calculation succeeded.

## SQLite change history

Stored changes describe decisions under the logic deployed at the time. A restart does not recompute the past or fill downtime. The first point can predate collection. Preserve [persistent identities](architecture.md#persistent-identities) when renaming items.

The Git tag `heating-scenarios-v1` marks the first version of the scenario controller, not its deployment time. For a database without a rollback, use the first `heating_control_mode` change as the start of the new controller's history. The tagged version recorded `heating_decision` as a single value. With separate `heating_action`, `heating_reason` and `valve_opening::target` series, compare the values in effect at the same time, not just rows with matching timestamps. Do not carry retired `target_heating_mode` or `valve_opening_adjustment` values forward or translate them to new scenarios. Split comparisons of bedroom corner temperature and mould risk at the same boundary: those series kept their names but changed models.

## Historical VictoriaMetrics backfill

The one-time import used sample times, not original change times. The staging data is unsuitable for startup: rounded values, missing trigger IDs and retired variants prevent faithful reconstruction. Historical aliases may require `scripts/migrations/migrate_home_state_aliases.py`; stop the application and back up the database before migration.

**Known gap:** On 8 December 2025, 13 series have conflicting or implausible readings from 15:21:17.304 through 20:51:21.668 UTC. For example, cumulative fridge energy drops from about 702 kWh to 25.64 kWh and returns to 702 kWh. The importer excluded this interval for `BAD_SERIES` before deduplication. No gap marker is stored: do not carry the preceding value through this interval during analysis.

For manual mode, prefer the direct temperature metric, otherwise use the matching target upper bound from the same publication or within the next minute of manual mode. For older scalar setpoints, use the device-to-calculated-target cutoffs in `96d7f84a`: 22 November 2025 at 15:08 UTC for Room of Requirements, 21 December 2025 at 18:00 UTC elsewhere. Earlier values are thermostat feedback, not user requests. Before `9fe8b432`, a manual target of zero represented an off request. Unresolved temperatures remain absent.
