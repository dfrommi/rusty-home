# Architecture

A context owns its operations and hides construction behind a cheaply cloneable client. Clones must share state: independent execution histories could issue duplicate commands. A separate service is useful only when several entry points need the same logic. Keep construction private so extracting one does not change callers.

Shared protocol clients own wire formats and transports, not device selection. Share connections, not receivers. Context adapters translate between protocol and domain; keep single-context protocols local. Use an [anti-corruption layer](acl.md) when translation needs device-specific state.

**Measurement and control mappings are independent.** A logical name shared by a sensor and a command does not establish that they refer to the same physical device. Verify both mappings separately.

## SQLite repositories

Prefer repository instances over standalone schema and query functions. Create the tables and indexes in the repository constructor, and require an instance for reads and writes. Keep construction private to the adapter so callers cannot bypass initialization. Pass the connection to each operation so the client can use one transaction across repositories.

## Persistent identities

State history belongs to a stable tag ID, not its display name. Before deploying a rename, migrate the existing tag in place. Otherwise startup can create a new series and strand the old history. The tag supplies the type for stored JSON; preserve payload compatibility or migrate old rows.

## SQLite series catalog

An active series is defined by the application, not necessarily reporting. Interpret types at the whole-payload level, not as units for individual fields. Retired series may lack type information.

## Parquet export

Use a verified snapshot for comparisons. A missing `.home-data/backup-start.utc` means the local export is unverified. Availability is a snapshot, not historical coverage. Include earlier partitions to establish the state at a boundary; the next recorded change can span downtime. See [timestamp semantics](core.md#timestamp-semantics).
