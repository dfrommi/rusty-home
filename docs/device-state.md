# Device State

Device state records measurements received from external systems. State collection and command routing are independent mappings: matching identifiers do not establish that both paths use the same physical device.

## Collection and persistence

`DeviceStateModule` wires incoming adapters, `DeviceStateService`, and `DeviceAvailabilityService`. The client exposes cross-context access to state and availability.

Each adapter has a persistent receive loop on the same Tokio task. `DeviceStateModule::run` selects between **source lifetimes**, not individual batches. Completing one batch must not cancel another source's pending work: Home Assistant loads initial state over HTTP, and Tado can collect availability before awaiting a second HTTP request. Each loop processes a batch synchronously, then yields so buffered input cannot monopolize the task. If a source returns `None`, the module exits and application supervision takes over.

`DeviceStateService::handle_state_update` checks the latest stored value before saving. Duplicate detection uses typed equality or a change strictly below the item's minimum storage delta. Completion times retain millisecond comparison precision even when the JSON contains finer timestamps. Stale updates are ignored. An inserted value is saved to SQLite before cache invalidation and event emission.

- The observability queue receives inserted and duplicate points.
- Only inserts signal home-state recalculation. Tokio `watch<()>` coalesces pending signals because calculation reads persisted state. Measurement events still have their own queue.
- Stale values and updates received during shifted time do not emit these events.

Source: `app/src/device_state/mod.rs`, `app/src/device_state/state_service.rs`, `app/src/device_state/adapter/db/`.

SQLite history uses `device_state_tag.id`. Startup creates missing `(channel, name)` tags but does not migrate renamed IDs. When renaming a state, update the existing tag in place before starting the app. This preserves its ID and keeps its history accessible.

## Measurement wiring

Identifiers and value types live in `app/src/device_state/domain/`. `StateEnumDerive` generates the corresponding ID and downcasting types; see [macros](macros.md).

SQLite stores each measurement as a JSON `TEXT` [payload](macros.md#state-payload-serialization). The matching `DeviceStateId` supplies the type. The adapter verifies the round trip before insertion, so non-finite floats encoded as `null` cannot enter history. Keep serialized names compatible with existing rows. For new types, check the [Parquet export](architecture.md#parquet-export) separately from metric export in `app/src/observability/adapter/device_metrics.rs`.

### Device mappings

Device mappings and domain translation live under `app/src/device_state/adapter/`. See `app/src/device_state/mod.rs` for wiring and `app/src/client/` for shared protocol definitions. Inspect both the channel and the payload before changing a mapping. Confirm physical IDs, payload fields, units, and timestamp provenance with the user rather than inferring them from another device.

### Hue bridge

`app/src/client/hue/` opens the Hue v2 event stream before reading a single light snapshot. It repeats that sequence after disconnection. There is no periodic state fetch. The adapter maps explicit `on.on` values for Hue Go to the living-room notification light. Partial updates without power leave it unchanged. Only live updates supply button presses: a snapshot of the last press would replay old interactions.

Configure `[hue]` with `url` (HTTPS) and `key` (the application key returned as `username` by `POST /api` after pressing the link button). The local bridge presents a certificate with its bridge ID rather than an IP address. Only the Hue client skips certificate verification. HTTPS encrypts traffic but does not authenticate the bridge, so use it only on a trusted network. Recheck resource IDs if replacing the bridge.

### Bedframe Off

`app/src/device_state/adapter/hue.rs` records the receipt time of each Hue `Dimmer Bett` button 4 update on initial press, repeat or long press. `LastButtonPress::BedframeOff` records an interaction, not the light state. A held button can produce several observations. Silence does not indicate unavailability.

During the sleep start window, an Off press after the TV switched off bypasses the 30-minute wait in `app/src/home_state/items/resident.rs`. Later On or Dim presses no longer cancel this evidence. Before the change, only the latest bedframe trigger counted. For older nights, check `user_trigger` for intervening buttons if the Off time alone does not explain the recorded sleep state.

At cutover, stop the old application, back up SQLite, then run `sqlite3 -bail rusty-home.sqlite < scripts/backfill_bedframe_off.sql` before starting the new version. The script copies `SingleOff` and `HoldOff` creation times without changing triggers or recorded home state. It is safe to repeat. Refresh the Parquet export from an updated snapshot. Query `device_state` with channel `last_button_press` and name `bedframe_off`; `timestamp` is the observation time and `value_string` contains the RFC 3339 value.

### Bosch washer power

`PowerAvailable::WashingMachine` uses `binary_sensor.bosch_washer_connection` as a power proxy. The resident reports that switching off disconnects this washer. In both cycles on 22 December 2026, Home Assistant recorded connection `off` after completion. The power sensor changed from `on` to `unavailable` about five minutes later, without reporting `off`. An unavailable sensor does not replace the last measurement. A network interruption can still look like switch-off. See the [washer investigation](../analysis/washer-notification/investigation.md).

## Reading contact and plug history

`parse_contact_sensor` in `app/src/device_state/adapter/z2m/mod.rs` inverts the Zigbee2MQTT `contact` flag. Stored `opened = true` already means open. For complete intervals, start from a known closed state, then pair the next opening with the following closure. Repeated reports do not move these boundaries. Mark intervals with a missing boundary as incomplete. Overlapping openings do not establish airflow or a shared purpose. See [historical reconstruction](core.md#timestamp-semantics).

A plug can report instantaneous power and cumulative energy in the same payload. Check both series. A lack of new watt readings does not imply zero consumption. See the [bathroom plug history](apartment.md#bathroom-plug-history) and `app/src/device_state/adapter/z2m/config.rs`.

### Zigbee2MQTT reporting and scaling

Zigbee2MQTT stores reporting thresholds in raw attribute units. For active power, convert `repChange` to watts with `repChange × acPowerMultiplier / acPowerDivisor`. Use the device's own scaling. `minRepIntval` and `maxRepIntval` are in seconds. A change smaller than the threshold can go unreported until the periodic report.

The Zigbee2MQTT database shows cached attributes and configured reporting, not when a physical change occurred. Verify both directions with timed actions and compare the first corresponding power and derived state changes. Unchanged readings can be absent from stored history. See the [office monitor test](../analysis/office-heating/investigation.md).

Use `inspect-device-integrations` to look up reporting settings and scaling factors.

## Availability is separate from value history

Availability records identify a source and item, and track last-seen time, update time, offline indication, and disabled status. Offline durations come from `DeviceAvailabilityConfig`, with per-source/item overrides. A repeated identical measurement can refresh availability without changing its state timestamp.

Source: `app/src/device_state/availability.rs`, `app/src/device_state/availability_service.rs`. Metric interpretation is in [observability](observability.md).

Related: [home state](home-state.md), [core](core.md), [commands and automation](commands-and-automation.md), [LG WebOS](hardware/lg-webos.md), [energy meters](energy-meter.md).
