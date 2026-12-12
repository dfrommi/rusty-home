# Anti-Corruption Layers

`app/src/acl/` contains stateful boundaries for external devices whose protocol cannot be used as a transparent adapter. Use an ACL when an integration needs device-specific state, operation intent, synchronization, or protocol rules that must not leak into device state or command policy.

An ACL is not an automation layer. It does not replace home-state calculation, rule evaluation, command reflection, or persistence.

## Thermostat ACL

`app/src/acl/thermostat/` supports only Sonoff v2 TRVs. All six radiator mappings use v2 devices. The ACL owns all thermostat communication:

- Radiator-to-Z2M device mapping.
- Z2M report parsing and the latest report cache for each radiator.
- Command payload construction and explicit heating-start intent.
- External room-temperature synchronization.
- Per-radiator serialization of outbound writes.

Commands first require a successfully parsed report for that radiator. The cache is not filled from persisted device state and starts empty after application restart. No state is updated optimistically after MQTT publish; only a Z2M report changes the cache.

A bounded channel sends each parsed report to the device-state adapter. Channel backpressure stops report processing if device state cannot keep up. `app/src/device_state/adapter/thermostat.rs` translates reports into the existing persisted device-state values and availability records.

External room temperature remains change-driven in this implementation. A room-temperature `HomeStateEvent::Changed` updates every thermostat assigned to that room. Periodic refresh is not implemented in the ACL yet.

The ACL sends full heating configuration payloads. It preserves the non-idempotent `start_heating` operation by including `system_mode: heat` only when an explicit start is requested. Passive heating-limit updates are sent only when the latest report says `running_state` is `heat`; explicit start requests and off commands are not gated. A skipped passive update is not queued for replay. Cached reports are also used as a command precondition.
Source: `app/src/acl/thermostat/`, `app/src/device_state/adapter/thermostat.rs`, and `app/src/command/adapter/thermostat.rs`.
