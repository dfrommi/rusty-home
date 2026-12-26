# HomeKit

The [Homebridge MQTT plugin](https://github.com/cflurin/homebridge-mqtt) is dedicated to Rusty Home. Inventory reconciliation can remove accessories or services it does not recognize. Sharing this plugin with another publisher risks deleting that publisher’s accessories.

Use German display names. Choose the [HAP service](https://github.com/homebridge/HAP-NodeJS/blob/latest/src/lib/definitions/ServiceDefinitions.ts) for the interaction residents need in Apple Home, not just for its available characteristics.

Momentary switches express actions, not persistent state. Resetting one must not depend on a subsequent sensor change. The door buzzer needs immediate response rather than the delay suitable for repeated adjustments.

`Heizung aus` and `Heizung Auto` request independent zone changes. The switch returning to Off says nothing about success in any zone. A thermostat’s target represents the zone’s intent, not whether a radiator is currently heating. See [heating control](heating-control.md).
