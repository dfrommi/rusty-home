# Contexts and Rust Module Structure

The composition root, `app/src/main.rs`, creates [event channels](infrastructure.md) and passes the typed endpoints to each context. Source for each application context is organized under `<context>/`:

- `mod.rs` — defines the context's composition struct, which wires repositories and adapters. It provides `new(...)` and, for active contexts, a `run()` async loop.
- `service.rs` — **business logic**: shared via `Arc`, emits events via `EventEmitter`.
- `domain/` — types and logic.
- `adapter/` — external IO (DB, MQTT, HTTP).

**Context client**: thin `Clone`-able `Arc<Service>` wrapper for cross-context calls. Exposed from the context, not the service.

**Downstream clients**: `app/src/client/` holds service-specific HTTP and MQTT protocol code shared by multiple contexts. Clients own endpoints, topics, wire types, and message formats. Context adapters select devices and operations and translate between wire and domain values. State and command mappings are independent. Keep single-context integrations in their adapters.

`main.rs` configures one client per shared integration and passes it to the consuming contexts. Clients own transport handles, not receivers. Cloning a client shares the existing MQTT connection or HTTP pool. Home Assistant combines both transports in one client.

Each named subscription method creates an independent receiver with a typed `recv()`. Device state and remote use different receivers even when they use the same Home Assistant or Zigbee2MQTT filter. Zigbee2MQTT reports decode each configured channel separately so a malformed field does not block unrelated channels. See [MQTT routing](infrastructure.md).

**ACL Rust module**: use `app/src/acl/<device>/` for stateful anti-corruption boundaries over difficult external interfaces. The ACL can own protocol state and synchronization, but adapters in `device_state` and `command` remain responsible for domain translation. See [anti-corruption layers](acl.md).

## Context and frontend patterns

This is the common pattern, not a uniform interface. Read the relevant context or frontend composition and its topic page before extending it. Home state owns its calculation loop directly; device state has separate state and availability services; HomeKit uses a runner and a boxed accessory registry.

See the [knowledge index](index.md) for each area's reference and [architecture](architecture.md) for cross-context data flow.

## Adding a new context

Default to a context with a client and service unless it is a pure runner or stateless adapter.
Keep wiring in `mod.rs`, logic in `service.rs`, types in `domain/`, and IO in `adapter/`.

## Code Organization Conventions

- **Tests**: inline `#[cfg(test)] mod tests` in the same file as the code under test. Descriptive snake_case names describing scenario and expected outcome.
- **New enum variants**: go into the existing Rust module file (e.g. `Temperature::BedroomCorner` in `temperature.rs`), not new files.
- **Calculation conventions**: see [home state](home-state.md) for provider helpers, calibration traces, and missing-input behavior.
- **Test builder helpers**: inline in test modules to reduce repetitive `DataPoint` construction.
