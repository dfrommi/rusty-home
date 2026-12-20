# Energy Meter Frontend

HTTP API for receiving manually entered current-year radiator readings.

## Non-obvious conventions

- HTTP labels use **German room names** (e.g., "Wohnzimmer (groß)", "Küche") — mapped to domain enums in the handler.
- Stores raw yearly readings and adds earlier `year_end` readings to calculate cumulative values. Year-end flags are maintained manually in the database.
- HTTP success follows raw-reading persistence and emits a timestamped cumulative reading to `device_state`; it does not wait for device-state history to be saved.
- Startup publishes the latest cumulative readings after the device-state adapter has its event receiver. Initial-load errors are logged and startup continues.

## Reading meaning on this installation

The resident reads the radiator-mounted allocation meters by hand, almost daily. The resident describes each meter as tracking the temperature difference between its radiator and the room. Its display has no known physical unit or conversion; the resident understands the numbers as comparative values related to neighbors' readings, not as kWh. Treat them as raw readings. Do not infer physical heat delivery or convert them to energy without verified meter specifications and calibration.

