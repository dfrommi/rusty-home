# Macro

Procedural macro crate at `lib/macro/`.

## Derive macros

The crate provides `StateEnumDerive`, `Id`, `IdDelegation`, and `EnumVariants`. See `lib/macro/src/lib.rs` for the exported derives and `lib/macro/src/state_enum.rs`, `lib/macro/src/id_item.rs`, and `lib/macro/src/enum_variants.rs` for their generated behavior.

`StateEnumDerive` expects two-element `(Id, Value)` tuple variants. See `lib/macro/src/state_enum.rs` for the exact constraints.

## StateEnumDerive naming convention

The enum **must** be named `*Value` (e.g., `DeviceStateValue`). The macro strips the `Value` suffix to generate the ID enum name (e.g., `DeviceStateId`).

