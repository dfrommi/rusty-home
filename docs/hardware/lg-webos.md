# LG WebOS

Model: OLED65C8LLA
Firmware version: 5.50.70

## MQTT integration

A tool now runs on the TV and emits state over MQTT. Rusty Home subscribes under its configured LG TV base topic to these relative topics:

| State topic | Payload handling |
| --- | --- |
| `state/picture/energySaving` | Any payload other than `off` means energy saving is enabled. |
| `state/power/systemOn` | Accepts `true` or `false`. |
| `state/piccap/power` | Accepts `ON` or `OFF` for Ambilight power. |

Rusty Home sends commands on `command/energySaving` (`auto` or `off`) and `command/piccap/power` (`ON` or `OFF`).

The TV-side tool name and deployment configuration are not recorded in this repository. Rusty Home handles topics and payloads in `app/src/client/lgtv.rs`. Device state and command keep separate adapters under their respective `adapter/lgtv/` directories.
