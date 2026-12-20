# Infrastructure

Cross-cutting infrastructure services. Separate crate at `lib/infrastructure/`.

## Non-obvious behaviors

- **MQTT lifecycle**: startup connects before building the adapters and fails if the broker is unavailable. After connection, `mqtt5` runs the network tasks, retries connections without an attempt limit, and restores subscriptions. There is no application MQTT runner.
- **MQTT sessions**: every connection starts clean with zero session expiry. Retained state is replayed, but the broker does not queue old events such as button presses for a disconnected Rusty Home. This applies to both network interruptions and application restarts.
- **MQTT routing**: each `subscribe` or `subscribe_all` call creates an independent 128-message channel. Only filters within the same call share a channel. Each QoS 1 callback strips its own base topic and forwards without waiting. A full channel drops the new message for that subscriber and logs an error.
- **Overlapping MQTT filters**: in the Mosquitto 2 test, exact and wildcard subscriptions produced separate packets for a matching publication. `mqtt5` 0.56 dispatched both to every matching callback. Each callback now accepts only packets listing its MQTT 5 subscription ID. Hashing the full filter into the nonzero 28-bit range gives identical filters the same ID without a registry. A collision between overlapping filters can still cause duplicates. IDs need only be stable within a process because sessions start clean. This does not suppress repeated retained replays.
- **MQTT publishing**: senders use the same `mqtt5` client and request QoS 2. During an outage, the crate can queue outgoing messages in memory. A successful send can mean queued, not broker-confirmed. This queue does not survive an application restart.
- **HTTP clients**: the shared tracing client and VictoriaMetrics exporter set a 10-second request timeout. A timeout does not prove that a remote command failed. There is no generic command retry.

## In-process events

`app/src/main.rs` creates all [event channels](../lib/infrastructure/src/event.rs) before startup publications. Each `event_channel` connects an `EventEmitter` to one `EventListener` through a bounded Tokio MPSC queue. `try_send` never waits for capacity, including during bootstrap before consumers run. Each receiver sees events in enqueue order. There is no ordering guarantee across channels.

A full queue drops the **incoming** event for that subscriber only. It logs an error and increments the OTLP `event_queue_overflow` counter with the `subscriber` label. The receiver can still consume the backlog and subsequent events. Sending to a closed receiver logs a separate error. After the last publisher drops, the receiver drains queued events before returning `None`.

Queues absorb temporary lag; they do not guarantee processing or survive restart. Capacities are message counts, not byte limits. [Home state](home-state.md), [automation](commands-and-automation.md), [HomeKit](homekit.md), and the [thermostat ACL](acl.md) reconcile current state. This does not recover every transient change. Metric gaps are acceptable; a stalled exporter must not block control.

To check downstream client subscriptions and command routing, start an isolated local broker (for example, `mosquitto -p 18883`). Run `RUSTY_HOME_TEST_MQTT_PORT=18883 cargo test cloned_clients_receive_independent_typed_events -- --ignored`. This test publishes synthetic messages under `test/` on loopback.

Run `cargo test -p infrastructure --test mqtt -- --ignored` for the isolated Mosquitto tests. Each test requires Docker and binds a random loopback port.
