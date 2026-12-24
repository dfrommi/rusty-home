# Observability Reference

Where rusty-home's telemetry lives and how it's structured. The deployment and datasource inventories below are reference knowledge, not a live status report. Confirm current UIDs, retention, dashboards, and alert state with Grafana or deployment configuration before relying on them.



## Architecture

Two independent pipelines, plus Z2M's direct Loki driver:

```
                          ┌──▶ home-tempo (all traces, 72h)
                          │
rusty-home ──OTLP/gRPC──▶ otel-collector ──▶ Grafana Cloud ──▶ grafanacloud-traces (sampled, 30d)
  (host.docker.internal:4317)   │                            grafanacloud-logs
                                │                            grafanacloud-prom
                                └── docker_stats receiver ▶ container_* metrics

Device updates   ──▶ device_metrics::to_metrics ──▶ VictoriaRepository ──POST──▶ VictoriaMetrics (5y)
Home updates     ──▶ home_metrics::to_metrics   ──▶ VictoriaRepository ──POST──▶   "prometheus" container
                                                                                   bf2qorruxhon4d

zigbee2mqtt ──Docker Loki driver──▶ grafanacloud-logs (direct, with custom label pipeline)
```

| Component | What | Where |
| --- | --- | --- |
| **rusty-home** | OTLP traces/logs/metrics | `lib/infrastructure/src/monitoring/mod.rs` |
| | VictoriaMetrics push of device/home-state metrics | `app/src/observability/mod.rs` |
| **otel-collector** | Receives OTLP, forks traces, emits `container_*` from Docker socket | `../homelab/infrastructure/otel-collector/config.yaml` |
| **VictoriaMetrics** | Container named "prometheus" but runs `victoriametrics/victoria-metrics` with `-retentionPeriod=5y` | `../homelab/smart-home/compose.yaml` |
| **home-tempo** | Local Tempo, all traces, 72h retention | `../homelab/infrastructure/tempo/tempo.yaml` |
| **grafana-pdc** | Bridges local datasources into Grafana Cloud | `../homelab/infrastructure/compose.yaml` |
| **zigbee2mqtt** | Logs directly to Loki via Docker driver with pipeline parsing `topic`, `device_id`, `level`, `scope_name` — NOT via OTLP | `../homelab/smart-home/compose.yaml` |

**Tail sampling** (cloud traces only): always keep `execute_command*` / `calculate_home_state*` spans; rate-limit `plan_for_home` to 1 per 2min; 10% of rest. **Always use home-tempo for debugging** — you'll miss 59/60 planning loops in cloud.

---

## Datasource Inventory

| UID | Type | What's in it |
| --- | --- | --- |
| `bf2qorruxhon4d` | prometheus (VictoriaMetrics) | **Smart home metrics** — `device_*` and home-state metrics, 5y retention. Push-based (no `up` metric). |
| `grafanacloud-prom` | prometheus | **Infra + OTLP metrics** — `container_*`, `command_executed_total` (backend deliveries), `command_execution_total` (command outcomes), `home_state_calculation`, `z2m_state`, `traces_spanmetrics_*`. Free-tier retention. |
| `grafanacloud-logs` | loki | **Application logs** — see [Log Reference](#log-reference) below for label values and query patterns. |
| `df85ynnsf0cu8a` | home-tempo | **All traces, 72h** — use this for debugging. |
| `grafanacloud-traces` | tempo | **Tail-sampled traces, ~30d** — 1/60 `plan_for_home`, all `execute_command*`. |
| `f82fffd9-…` | infinity | Smart Home — used in dashboards only, not queryable via gcx. |
| `da9d089e-…` | influxdb | Not used. |

Ignore: `grafanacloud-knowledgegraph`, `grafanacloud-k6`, `grafanacloud-graphite`, `grafanacloud-ngalertmanager`, `grafanacloud-usage*`, `grafanacloud-ml-metrics`, `grafanacloud-alert-state-history`, `grafanacloud-cardinality-management`, `grafanacloud-profiles` — Grafana Cloud Free Tier defaults.

---

## Metric Naming Conventions

Device, home-state and availability conversions each have a `to_metrics` function. Use `gcx metrics labels -d bf2qorruxhon4d -l __name__` to discover the current set.

### Device metrics (`device_*`)

Device-state metrics use the `device_{type_name}` naming pattern. Common labels are `item` and, where applicable, `room`; some device metrics also have `friendly_name`. Exact variant mappings and special metrics are in `app/src/observability/adapter/device_metrics.rs`.

### Availability metrics

`ObservabilityModule` polls device availability every 60 seconds. `app/src/observability/adapter/availability_metrics.rs` converts each record to three metrics.

| Metric | Type | Labels | Description |
| --- | --- | --- | --- |
| `device_last_seen_seconds` | gauge | `item`, `source` | Seconds since the device was last seen (max of `now - last_seen` and `now - entry_updated`). Emitted for all devices in `item_availability`, including disabled devices. |
| `device_offline` | gauge | `item`, `source` | `1` if offline, `0` if online. A device is offline when `marked_offline` is true OR `max(now - last_seen, now - entry_updated)` exceeds the configured device availability duration. |
| `device_disabled` | gauge | `item`, `source` | `1` if the availability record is disabled, `0` if active. |

The **Offline Devices** panel on the Smart Home Overview dashboard should use the stable series and filter disabled devices separately:
`(device_last_seen_seconds / 86400) and on(item, source) (device_offline == 1) and on(item, source) (device_disabled == 0)`.
The old Infinity/API-backed state and offline panels and their Grafana API endpoints were removed. For SQLite history and Parquet export, see [Architecture](architecture.md#sqlite-series-catalog).

### Home-state metrics (no prefix)

Home-state metric names use the state type name. Common labels follow the device metric pattern. Exact suffixes, enum labels, and value encodings are in `app/src/observability/adapter/home_metrics.rs`.

`target_heating_mode_manual_temperature` records the requested temperature in °C only in manual mode. For queries, check `target_heating_mode{enum_variant="manual"} == 1` for the same zone. A previous temperature sample can remain visible after manual mode ends.

### Buffering

`MetricBatch` in `app/src/observability/mod.rs` sends at most 500 metrics per request, splitting larger inputs. Failed batches are logged and discarded, not accumulated for retry. The two input queues are bounded independently; see [infrastructure](infrastructure.md) for overflow reporting. It checks for a 15-second elapsed flush after a selected event or poll wakes the loop; there is no dedicated 15-second timer, so buffered metrics can wait until the next event or poll. Device-state polls run every 30 seconds and availability polls every 60 seconds. Timestamps are normalized to `now` when buffered rather than preserving the incoming state timestamp.

### Infra metrics (`grafanacloud-prom`)

`container_*` comes from otel-collector's `docker_stats` receiver. `command_executed_total` (backend deliveries), `command_execution_total` (command outcomes), `home_state_calculation`, and `z2m_state` come from rusty-home's OTLP meter. `traces_spanmetrics_*` are auto-generated by Tempo.

---

## Log Reference

Datasource: `grafanacloud-logs`. Indexed labels (usable in `{...}` stream selector):

| Label | Values | Notes |
| --- | --- | --- |
| `service_name` | `rusty-home`, `zigbee2mqtt` | Primary filter |
| `container_name` | `zigbee2mqtt` | Only set for Z2M (Docker driver). `rusty-home` has no container_name label. |
| `level` | `info`, `debug`, `warn`, `error` | Parsed from log line by Z2M pipeline; set by OTLP for rusty-home |
| `scope_name` | e.g. `z2m:mqtt`, `app::automation::planner` | Rust module/scope — parsed by Z2M pipeline; set by OTLP for rusty-home |
| `device_id` | e.g. `bathroom/dehumidifier` | **Z2M only** — parsed from topic by pipeline stages |
| `topic` | e.g. `zigbee/bathroom/dehumidifier` | **Z2M only** — MQTT topic |
| `source` | `stdout` | **Z2M only** |

**rusty-home** logs arrive via OTLP and have: `service_name`, `level`, `scope_name`.  
**zigbee2mqtt** logs arrive via Docker Loki driver with pipeline stages that parse `level`, `scope_name`, `topic`, `device_id` from each log line.

Common starting points:

```logql
# rusty-home errors/warnings
{service_name="rusty-home"} |~ "error|Error|ERROR|warn|WARN"

# Command execution events for the Grafana command table
{service_name="rusty-home"} | event="command_executed"

# Command execution failures
{service_name="rusty-home"} | event="command_error"

# Z2M traffic for a specific device
{service_name="zigbee2mqtt",device_id="bathroom/dehumidifier"}

# Z2M errors only
{service_name="zigbee2mqtt",level="error"}
```

Discover available label values: `gcx logs labels -d grafanacloud-logs -l <label>`

**Pitfall:** `{job=~".+"}` returns nothing — `job` is not an indexed label. Always start with `service_name`.

**Pitfall:** log and trace filters can differ. Inspect the running monitoring configuration before assuming rule decision messages are available in Loki. A message may be retained as a trace span event even when its log level is filtered from log export.

---

## Home-state recording traces

`record_home_state` under `update_context` measures change detection, JSON validation and SQLite writes after publication. `retry=true` means the span also includes a previous snapshot's retry. `changes` counts rows committed for the current snapshot only. Zero means no write was needed for that snapshot. The field is absent if its database write failed.

## Planning and Execution Traces

The planning root is `plan_for_home` in `app/src/automation/planner.rs`. Planning runs on snapshots and its regular timer; duration and child-span count must be measured from current traces, not assumed from a historical sample.

Resource spans override `otel.name` with the `CommandTarget` display. Each evaluated rule has a `process_action` span with `action` and `resource`. The winning span stays open through execution so state lookups and `execute_command` share the same parent. Command execution appears under `execute_command` in `app/src/command/client.rs` and records command type, target, state, source, user origin, and `outcome`.

For `execute_command` queries, use `span.command_target` for the device or notification. The `target` key can also contain the tracing module path. `span.user_generated` is a Boolean. Older traces can contain both Boolean and string values for this key. `span.command` contains the JSON payload. The `command_execution` metric uses the resource display name, not the device label.

**A successful span does not prove backend delivery.** Reflected or deduplicated commands also produce successful outcomes. Use `outcome=executed` or the structured `command_executed` log event to identify a dispatch. Command execution failures produce `outcome=error` and `command_error` logs.

See [commands and automation](commands-and-automation.md) for the authoritative execution decision table and in-memory repository semantics. There is no planner `should_execute` span in the current implementation.

Span events can contain rule decision messages. Inspect available span attributes and current export filters rather than assuming all traces carry the same enrichment fields.

---

## Dashboards & Alerts

| Dashboard | UID | Notes |
| --- | --- | --- |
| Smart Home Overview | `be8vajnp7stmoe` | Main overview |
| Energiemonitor | `a358001b-…` | Energy monitoring |
| Energy IQ | `ce84bz10sh88we` | Energy insights |
| GOAP Monitor | `b617ab80-…` | Automation planner — resource plans (dashboard name is historical) |
| State Machine | `d3bb14dc-…` | Device state machine |
| Heizen Details | `e13c9ce3-…` | Heating details |
| Luftfeuchtigkeit | `dfpxq6p` | Humidity |
| Sonoff debug | `dffpp9q` | Sonoff device debug |

Known alert names include `Heating without Request` and `Too many Z2M retries`. Query Grafana for current existence, firing state, and pause status; these are not stable documentation facts.

---

## Pitfalls

1. **`gcx datasources list --json` omits the `type` field.** Use `-o json` for full output; `--json field1,field2` for compact.

2. **Smart Home datasource is Infinity, not Prometheus.** Don't use `f82fffd9` with `gcx metrics query`.

3. **`is_running` ≠ service health.** It's a per-device on/off state. The TV being off shows `is_running=0`. For service health, check `container_restarts_total`, trace freshness, or log activity.

4. **`gcx` writes hints to stderr.** Use `2>/dev/null` when piping through `jq`/`python3`.

5. **`--json metric,value` can return `null`.** Fall back to `-o table` or `-o json`.

6. **No `up` metric for smart home metrics.** VictoriaMetrics is push-based (POST to `/api/v1/import/prometheus`), not scrape-based.

7. **Always use `home-tempo` for debugging.** Cloud traces are tail-sampled (1/60 planning loops). Home-tempo has everything for 72h.
