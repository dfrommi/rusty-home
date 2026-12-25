# Contexts and Rust Module Structure

The composition root, `app/src/main.rs`, creates [event channels](infrastructure.md) and passes the typed endpoints to each context. Source for each application context is organized under `<context>/`:

- `mod.rs` — defines the context's `Module`. It wires repositories and adapters and exposes clients and event subscriptions as needed. A module can serve as a factory without a `run()` loop.
- `client.rs` — implements the context's public operations. Small clients can live in `mod.rs`.
- `service.rs` (optional) — holds internal application logic when it needs a separate home, for example when a runner and a client use the same operations.
- `domain/` — types and logic.
- `adapter/` — external IO (DB, MQTT, HTTP).

**Context client**: Consumers obtain a concrete `Client` from `Module::client()`. This keeps construction and cross-context calls consistent without requiring a forwarding layer. The client can implement operations directly and call adapters. Cloning it must be cheap and preserve shared state. For example, all command clients must see the same execution history. Share handles or use `Arc` for private dependencies as needed.

Keep client fields and construction private to the context. Do not expose a service through a type alias or require consumers to wrap the client in `Arc`. To extract a service later, move the logic behind the existing client methods. Keep `Module::client()`, the client type, method signatures and clone behavior unchanged.

**Downstream clients**: `app/src/client/` holds service-specific HTTP and MQTT protocol code shared by multiple contexts. Clients own endpoints, topics, wire types, and message formats. Context adapters select devices and operations and translate between wire and domain values. State and command mappings are independent. Keep single-context integrations in their adapters.

`main.rs` configures one client per shared integration and passes it to the consuming contexts. Clients own transport handles, not receivers. Cloning a client shares the existing MQTT connection or HTTP pool. Home Assistant combines both transports in one client.

Each named subscription method creates an independent receiver with a typed `recv()`. Device state and remote use separate Zigbee2MQTT receivers. Device state receives Home Assistant state changes over MQTT and [Hue updates](device-state.md#hue-bridge) directly over HTTPS. Zigbee2MQTT reports decode each configured channel separately so a malformed field does not block unrelated channels. See [MQTT routing](infrastructure.md).

**ACL Rust module**: use `app/src/acl/<device>/` for stateful anti-corruption boundaries over difficult external interfaces. The ACL can own protocol state and synchronization, but adapters in `device_state` and `command` remain responsible for domain translation. See [anti-corruption layers](acl.md).

## Context and frontend patterns

This is the common pattern, not a uniform interface. Read the relevant context or frontend composition and its topic page before extending it. Home state owns its calculation loop directly; device state has separate state and availability services; HomeKit uses a runner and a boxed accessory registry.

See the [knowledge index](index.md) for each area's reference and [architecture](architecture.md) for cross-context data flow.

## Adding a new context

Start with a module and, for cross-context calls, a cheaply cloneable client. Add a service only when it simplifies the implementation.

## Maps and caches

- Use `HashMap` when the owner already has mutable access for writes, or builds the map once and then shares it read-only. For example, `StateCalculationContext` builds `trace_contexts` before calculation starts.
- Use `moka::sync::Cache` when callers share a cache and update entries through `&self` with synchronous operations. Command execution history is an example. Prefer this over adding a `Mutex` just to share a cache.
- Use `moka::future::Cache` when cache work needs to await, for example when concurrent misses for one key should share an asynchronous HTTP request. An async caller alone is not a reason to enable Moka’s `future` feature.

## Code Organization Conventions

- **Tests**: inline `#[cfg(test)] mod tests` in the same file as the code under test. Descriptive snake_case names describing scenario and expected outcome.
- **New enum variants**: go into the existing Rust module file (e.g. `Temperature::BedroomCorner` in `temperature.rs`), not new files.
- **Calculation conventions**: see [home state](home-state.md) for provider helpers, calibration traces, and missing-input behavior.
- **Test builder helpers**: inline in test modules to reduce repetitive `DataPoint` construction.
