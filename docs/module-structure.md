# Contexts and Rust Module Structure

Composition root: `main.rs`. Source for each application context is organized under `<context>/`:

- `mod.rs` — defines the context's composition struct, which owns wiring (repos, adapters, event bus). It provides `new(...)`, `subscribe()` → `EventListener`, and `run()` async loop.
- `service.rs` — **business logic**: shared via `Arc`, emits events via `EventEmitter`.
- `domain/` — types and logic.
- `adapter/` — external IO (DB, MQTT, HTTP).

**Client**: thin `Clone`-able `Arc<Service>` wrapper for cross-context calls. Exposed from the context, not the service.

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
