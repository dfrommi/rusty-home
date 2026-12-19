# Anti-Corruption Layers

`app/src/acl/` contains stateful boundaries for external devices whose protocol cannot be used as a transparent adapter. Use an ACL when an integration needs device-specific state, operation intent, synchronization, or protocol rules that must not leak into device state or command policy.

An ACL is not an automation layer. It does not replace home-state calculation, rule evaluation, command reflection, or persistence.

## Thermostat ACL

`app/src/acl/thermostat/` supports only Sonoff v2 TRVs. All six radiator mappings use v2 devices. The ACL owns all thermostat communication:

- Radiator-to-Z2M device mapping.
- Z2M report parsing and the latest report cache for each radiator.
- Command payload construction and comparison with reported thermostat state.
- External room-temperature synchronization.
- Per-radiator serialization of outbound writes.

The ACL subscribes to exact radiator topics. It uses `app/src/client/z2m.rs` to publish device-specific payloads to `/set`. The shared client does not decide when or what to write.

Commands first require a successfully parsed report for that radiator. The cache is not filled from persisted device state and starts empty after application restart. No state is updated optimistically after MQTT publish; only a Z2M report changes the cache.

A bounded channel sends each parsed report to the device-state adapter. Channel backpressure stops report processing if device state cannot keep up. `app/src/device_state/adapter/thermostat.rs` translates reports into the existing persisted device-state values and availability records.

External room temperature remains change-driven in this implementation. A room-temperature `HomeStateEvent::Changed` updates every thermostat assigned to that room. Periodic refresh is not implemented in the ACL yet.

The ACL sends full heating configuration payloads. Every heat write includes `system_mode: heat` and can start a cycle. There is no passive configuration operation. A matching configuration alone is not enough: the TRV must also report `running_state: heat`. Off requires only reported off mode. The send path repeats the comparison against the latest report. [Heating control](heating-control.md) decides whether to start a cycle; the ACL does not apply a second temperature check. If a TRV stops between planning and dispatch, an outstanding heat command can restart it.
Source: `app/src/acl/thermostat/`, `app/src/device_state/adapter/thermostat.rs`, and `app/src/command/adapter/thermostat.rs`.
