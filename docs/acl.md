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

The ACL sends full heating configuration payloads. The command adapter maps every heat request to an active start internally. A matching configuration alone is not enough: the TRV must also report `running_state: heat`. A heat write while not running requires positive demand and a reported external temperature at or below the requested lower bound. This guards against a stale start request after the TRV has stopped. Off commands are not gated. A skipped update is not queued for replay. The ACL's `is_reflected` check and send path use the same guard.
Source: `app/src/acl/thermostat/`, `app/src/device_state/adapter/thermostat.rs`, and `app/src/command/adapter/thermostat.rs`.
