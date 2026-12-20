# Macro

Procedural macro crate at `lib/macro/`.

## Derive macros

The crate provides `StateEnumDerive`, `Id`, `IdDelegation`, and `EnumVariants`. See `lib/macro/src/lib.rs` for the exported derives and `lib/macro/src/state_enum.rs`, `lib/macro/src/id_item.rs`, and `lib/macro/src/enum_variants.rs` for their generated behavior.

`StateEnumDerive` expects two-element `(Id, Value)` tuple variants. See `lib/macro/src/state_enum.rs` for the exact constraints.

## StateEnumDerive naming convention

The enum **must** be named `*Value` (e.g., `DeviceStateValue`). The macro strips the `Value` suffix to generate the ID enum name (e.g., `DeviceStateId`).


## State payload serialization

`#[state_serde]` on a `StateEnumDerive` enum implements `serde::Serialize` on the value and `serde::de::DeserializeSeed` on its generated ID. The serialized payload does not contain its item ID or enum variant. The caller must supply the matching ID to recover the value. The payload type defines its representation; the macro does not select a format. See `app/src/home_state/items/mod.rs` and `app/src/home_state/persistence/mod.rs`.
