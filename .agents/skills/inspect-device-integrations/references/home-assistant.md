# Home Assistant

Use `codemode` and `await api("mcp__homeassistant")` to discover available tools. Look up signatures with `await api("search__search", "homeassistant__render_template")` before calling them. If access is unavailable, report the gap rather than inferring that the device is absent.

## Entities and current values

Search by area, device name and entity ID. Check device and entity settings when a friendly name is ambiguous or an expected entity is disabled. Follow pagination for inventories. Compare entity IDs with the adapter mapping, not display names.

For a known entity, query only the requested attributes. Example `codemode` body for a connection signal:

```js
return (await tools.mcp__homeassistant__homeassistant__render_template({
  template: `{{ states('binary_sensor.bosch_washer_connection') }}`
})).content
```

Keep `unknown` and `unavailable` distinct from `off`. A connection state is not a power measurement. For controls, distinguish the actions exposed by the integration from observed device responses.

## Retained statistics

Use `history__search_statistics` to locate statistic IDs, including statistics without a current entity. Check units, coverage and whether the statistic is a measurement or cumulative meter. `history__get_history` returns **aggregated statistics**, not a raw event log. Specify time bounds with offsets and inspect the returned period. For exact switch times or binary transitions, use timestamped state changes from another permitted source or report the gap.
