# HomeKit

The integration uses Homebridge with homebridge-mqtt. `HomekitRunner` exchanges MQTT messages and `HomekitRegistry` owns boxed `Accessory` implementations.

Source: `app/src/frontends/homekit/runtime.rs`, `app/src/frontends/homekit/accessory/mod.rs`.

## MQTT and registration

| Direction | Relative topic | Purpose |
| --- | --- | --- |
| To HomeKit | `to/set` | Export characteristic state |
| From HomeKit | `from/set` | Receive characteristic writes |
| To HomeKit | `to/add` | Register the first service for a named accessory |
| To HomeKit | `to/add/service` | Register another service for the same accessory |
| To HomeKit | `to/get` | Request all accessories with `name: "*"` |
| From HomeKit | `from/response` | Receive the inventory and command replies |
| To HomeKit | `to/remove` | Remove an accessory by name |
| To HomeKit | `to/remove/service` | Remove a service by accessory name and `service_name` |

State messages identify name, service, characteristic, and value. Registration groups characteristics by accessory and service and waits 100 ms before each registration.

**The MQTT plugin is dedicated to Rusty Home.** At startup and every 15 minutes, the runner requests the inventory without waiting for a reply. The [plugin](https://github.com/cflurin/homebridge-mqtt/blob/master/lib/model.js) echoes `request_id` alongside the accessory names. Only `rusty-home-sync` inventories drive registration and cleanup. The runner adds missing services and accessories and removes names absent from the registry. It removes stale services only when the inventory shows at least one configured service on the accessory. A complete service replacement can therefore take another refresh. There is no stored inventory or separate retry loop.

HAP service and characteristic enums live in `app/src/frontends/homekit/hap.rs`. Their serialized names match HAP names. Confirm the service choice and Home-app behavior with the user; an available Rust enum is not proof that a service fits the desired interaction. Display names use German.

External references: [homebridge-mqtt](https://github.com/cflurin/homebridge-mqtt), [HAP service definitions](https://github.com/homebridge/HAP-NodeJS/blob/latest/src/lib/definitions/ServiceDefinitions.ts), [HAP characteristic definitions](https://github.com/homebridge/HAP-NodeJS/blob/latest/src/lib/definitions/CharacteristicDefinitions.ts).

On each refresh, the runner exports the latest snapshot independently of the inventory reply. Newly registered services receive their first values on the next matching state change or refresh. This repairs stale characteristics without replaying commands. Momentary switches have no persistent state to synchronize; pending resets remain separate.

## Accessory behavior

An accessory implements `get_all_targets` and can override `export_state`, `export_pending_events`, and `process_triggers`. The latter returns `Vec<HomekitCommand>`, not raw `UserTrigger` values. It can return no command, one command, or multiple ordinary commands for a HomeKit write.

- Read-only sensors export matching home-state values.
- Writable controls convert characteristic writes into user triggers.
- Momentary controls can emit pending reset events without waiting for a home-state change.
- Multi-characteristic accessories can keep internal status to coordinate state exports.
- The runner processes each command returned by `process_triggers` with the same per-command policy used for single commands.

The `Heizung aus` and `Heizung Auto` momentary switches each send the selected heating request to the living room, bedroom, `RoomOfRequirements`, kitchen, and bathroom zones. Each zone request is independent, so a partial update is possible. The switches reset to Off after a tap; they are action controls, not aggregate status. The five thermostat accessories continue to export each zone's mode. A heating Off override is ignored after about one hour by `TargetHeatingModeStateProvider` in `app/src/home_state/items/heating/target_heating_mode.rs`.

Each thermostat exports the upper bound of `HeatingSetPoint::HeatingZone` as `TargetTemperature`. `TargetHeatingCoolingState` is Off for explicit Off, Heat for Manual, and Auto for scheduled modes. `CurrentHeatingCoolingState` follows `HeatingActive::HeatingZone` independently. Stopping a TRV therefore changes activity, not the zone target. Selecting Heat without a temperature reuses the last exported zone target, which during explicit Off is the automatic target. See [heating control](heating-control.md).

Register instances in `config()` in `accessory/mod.rs`. There is no accessory enum or exhaustive per-accessory dispatch to extend. Follow a current accessory with the matching direction rather than copying a generic template.

## Trigger policies

`HomekitCommandPolicy::Debounced` replaces pending work for the same trigger target and waits two seconds after the latest write. `Immediate` bypasses that wait and can cancel a pending debounced target.

The door buzzer uses an immediate trigger and a pending reset. This matters for momentary actions: a blanket debounce and reset-on-next-state-event policy would change their behavior.

A new trigger also needs its domain target mapping and downstream handling. Creating a HomeKit control alone does not make it affect a device. See [triggers](triggers.md) and [commands and automation](commands-and-automation.md).

Related: [home state](home-state.md), [architecture](architecture.md).
