# Device observations

## Hue bridge

The local bridge certificate identifies the bridge, not its IP address. The Hue connection encrypts traffic without authenticating the bridge. Use a trusted network. After pressing the link button, use the `username` returned by `POST /api` as the application key. Recheck resource IDs after replacing the bridge.

A snapshot can contain an old button press. Only live events are evidence of new interactions. A partial light update without power information says nothing about whether the light is on.

## Bedframe Off

Button 4 on `Dimmer Bett` is evidence of interaction, not a request for automation or proof that the light went off. Holding it can produce several observations; silence does not imply disconnection. For older sleep records, intervening On or Dim presses could invalidate Off evidence. Backfilled Off times come from trigger creation, not reconstructed sleep states.

## Bosch washer power

The resident reports that switching off disconnects this washer. In two observed cycles the power sensor went from `on` to `unavailable` without reporting `off`. Connection loss is a useful proxy but cannot distinguish switch-off from a network interruption.

## Reading contact and plug history

Repeated contact reports do not establish new interval boundaries. An open window does not prove airflow or intent. Missing watt readings do not establish zero consumption; compare cumulative energy where available. See [bathroom plug history](apartment.md#bathroom-plug-history).

## Zigbee2MQTT reporting and scaling

Zigbee2MQTT stores reporting thresholds in raw attribute units. For active power, convert `repChange` to watts with `repChange × acPowerMultiplier / acPowerDivisor`. Use the device's own scaling. `minRepIntval` and `maxRepIntval` are in seconds. A change smaller than the threshold can go unreported until the periodic report.

The Zigbee2MQTT database shows cached attributes and configured reporting, not when a physical change occurred. Verify both directions with timed actions and compare the first corresponding power and derived state changes. Unchanged readings can be absent from stored history.
