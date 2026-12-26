# Anti-Corruption Layers

`app/src/acl/` contains stateful boundaries for external devices whose protocol cannot be used as a transparent adapter. Use an ACL when an integration needs device-specific state, operation intent, synchronization, or protocol rules that must not leak into device state or command policy.

An ACL is not an automation layer. It does not replace home-state calculation, rule evaluation, command reflection, or persistence.

## Thermostat ACL

Sonoff v2 TRVs can start a heating cycle on a configuration write. There is no safe assumption of passive configuration. Keep the decision to start a cycle in [heating control](heating-control.md); serialize writes per radiator and check the latest report before sending. A matching setpoint on an idle valve does not mean heat is running. Persisted state and successful publication are not fresh device reports.

Refresh external room temperature even when unchanged to guard against a silent fallback to the unreliable internal sensor. A successful MQTT write is not proof of receipt.
