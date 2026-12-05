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
- `lib/infrastructure/` — cross-cutting infrastructure (MQTT, event bus)

## Development Lifecycle

At the end of every task, run `cargo fmt` and `cargo clippy` and fix any new violations, then run `cargo test` and make sure all tests pass.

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

## Documentation

- [docs/index.md](docs/index.md) is the complete project knowledge map. Use it to locate relevant documentation before planning a change.
- `docs/` holds project facts, constraints, and rationale. Skills guide workflows and link directly to these pages.
- Read [core semantics](docs/core.md) when using history or units. Read [calculation physics](docs/calculations.md) before changing moisture/mould calculations or `dehumidify`. Read [heating control](docs/heating-control.md) before changing any heating state, heating rule, heating executor, or `Z2mSensorSyncRunner`.
- Update the authoritative topic page in the same change when documented behavior changes. Replace superseded explanations; keep useful history clearly marked.
- Record new project-specific constraints, observed device behavior, and design rationale in the relevant topic page. Follow the placement and evidence guidance in the index.
- When adding, moving, or removing a page, update the index and affected links.
- Surface conflicting claims before changing them. Confirm uncertain project knowledge with the user.
