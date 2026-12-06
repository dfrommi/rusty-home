# Module Structure

Composition root: `main.rs`. Each domain module lives in `<module>/`:

- `mod.rs` — **module struct**: owns wiring (repos, adapters, event bus). Provides `new(...)`, `subscribe()` → `EventListener`, `run()` async loop.
- `service.rs` — **business logic**: shared via `Arc`, emits events via `EventEmitter`.
- `domain/` — types and logic.
- `adapter/` — external IO (DB, MQTT, HTTP).

**Client**: thin `Clone`-able `Arc<Service>` wrapper for cross-module calls. Exposed from module, not the service.

**ACL module**: use `app/src/acl/<device>/` for stateful anti-corruption boundaries over difficult external interfaces. The ACL can own protocol state and synchronization, but adapters in `device_state` and `command` remain responsible for domain translation. See [anti-corruption layers](acl.md).

## Module-specific patterns

This is the common pattern, not a uniform interface. Read the module's composition and its topic page before extending it. Home state owns its calculation loop directly; device state has separate state and availability services; HomeKit uses a runner and a boxed accessory registry.

See the [knowledge index](index.md) for each module's reference and [architecture](architecture.md) for the cross-module data flow.

## Adding a new module

Default to module + client + service unless it's a pure runner or stateless adapter.
Keep wiring in `mod.rs`, logic in `service.rs`, types in `domain/`, IO in `adapter/`.

## Code Organization Conventions

- **Tests**: inline `#[cfg(test)] mod tests` in the same file as the code under test. Descriptive snake_case names describing scenario and expected outcome.
- **New enum variants**: go into the existing module file (e.g. `Temperature::BedroomCorner` in `temperature.rs`), not new files.
- **Calculation conventions**: see [home state](home-state.md) for provider helpers, calibration traces, and missing-input behavior.
- **Test builder helpers**: inline in test modules to reduce repetitive `DataPoint` construction.

