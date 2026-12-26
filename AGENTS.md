# Rusty Home

Smart-home collection and automation software.

## Commands

- Build: `cargo build`
- Test: `cargo test` / `cargo test <test_name>`
- Format: `cargo fmt`
- Lint: `cargo clippy`

## Workspace Layout

- `app/` — main application crate (modules in `app/src/`)
- `lib/macro/` — procedural derive macros
- `lib/infrastructure/` — cross-cutting infrastructure (MQTT, event channels)

## Development Lifecycle

At the end of every code-changing task, run `cargo fmt` and `cargo clippy` and fix any new violations, then run `cargo test` and make sure all tests pass.

## Time DSL and DateTime

The `t!` macro is used throughout the codebase:

```rust
t!(now)            // DateTime::now()
t!(10:30)          // Time::at(10, 30)
t!(10:00 - 14:00)  // DailyTimeRange
t!(5 minutes)      // Duration
t!(10 minutes ago) // DateTime
t!(in 5 hours)     // DateTime
```

`DateTime::now()` uses the Tokio task-local `FIXED_NOW` override. Use `DateTime::eval_timeshifted` for deterministic time-dependent tests. The override is not inherited by Rayon workers.

Daily time ranges support crossing midnight.

## Code Style

- Use `pub` instead of `pub(crate)`
- Use `pub(super)` only within re-exported types or modules where access should be limited to parent module and siblings. Use `pub` if not re-exported.
- Keep tests and test builders in the module under test. Extend existing enum modules for new variants.
- Prefer plain maps under a single writer. For shared caches prefer synchronous Moka unless the cache work itself awaits.
- Keep non-trivial calculations testable with plain data. Trace calibration constants alongside estimates.

## Resources

**Documentation:**
Read `<repo-root>/docs/index.md` at the start of every conversation before working on the project. It contains the documentation rules and knowledge map.

**Glossary:**
Use `<repo-root>/GLOSSARY.md` when a domain term is used you don't understand.
