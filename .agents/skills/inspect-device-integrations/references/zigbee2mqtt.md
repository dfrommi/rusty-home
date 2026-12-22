# Zigbee2MQTT

## Read-only access

Connect with `ssh home`. The host directory `/opt/stacks/smart-home/zigbee2mqtt` corresponds to `/app/data` in the `zigbee2mqtt` container. `configuration.yaml` maps device addresses to friendly names. `database.db` is newline-delimited JSON, not SQLite. Filter on the host to keep credentials and device addresses out of the output. Treat both files as read-only.

## Device lookup

Match `friendly_name` under `devices` to the corresponding `ieeeAddr` in the database. For discovery, return only matching friendly names, models and endpoint IDs. A missing cached attribute does not rule out device support.

Example: look up active power reporting by friendly name across all endpoints. For other measurements, select the corresponding cluster, attribute and scaling fields.

```sh
ssh home 'cd /opt/stacks/smart-home/zigbee2mqtt && python3 - room_of_requirements/desk_monitor' <<'PY'
import json, sys, yaml

with open('configuration.yaml') as config:
    devices = yaml.safe_load(config)['devices']
address, = [key for key, device in devices.items() if device.get('friendly_name') == sys.argv[1]]
with open('database.db') as db:
    device = next(d for d in map(json.loads, db) if d.get('ieeeAddr') == address)
for endpoint, data in device['endpoints'].items():
    cluster = data.get('clusters', {}).get('haElectricalMeasurement', {})
    attrs = cluster.get('attributes', {})
    reports = [r for r in data.get('configuredReportings', [])
               if r['cluster'] == 0x0B04 and r['attrId'] == 0x050B]
    if attrs or reports:
        print(device.get('modelId'), endpoint, reports)
        print({k: attrs.get(k) for k in ('acPowerMultiplier', 'acPowerDivisor', 'activePower')})
PY
```

Replace the last argument with the exact friendly name. The example expects one match and a database entry. If either is missing, check the name and mapping before interpreting the result. For conversion and validation, read [Zigbee2MQTT reporting and scaling](../../../../docs/device-state.md#zigbee2mqtt-reporting-and-scaling).
