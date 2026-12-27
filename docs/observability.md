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

## Reading metrics

Discover current series with `gcx metrics labels -d bf2qorruxhon4d -l __name__`. Metric timestamps reflect buffering time, not necessarily measurement time. Export gaps need not indicate device outages.

The **Offline Devices** panel on the Smart Home Overview dashboard should use the stable series and filter disabled devices separately:
`(device_last_seen_seconds / 86400) and on(item, source) (device_offline == 1) and on(item, source) (device_disabled == 0)`.

`heating_control_mode_manual_temperature` records the requested temperature in °C only in manual mode. For queries, check `heating_control_mode{enum_variant="manual"} == 1` for the same zone. A previous temperature sample can remain visible after manual mode ends. Before the [heating cutover](home-state.md#sqlite-change-history), the corresponding prefix was `target_heating_mode`.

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

## Planning and Execution Traces

For `execute_command` queries, use `span.command_target` for the device or notification. The `target` key can also contain the tracing module path. `span.user_generated` is a Boolean. Older traces can contain both Boolean and string values for this key. `span.command` contains the JSON payload. The `command_execution` metric uses the resource display name, not the device label.

**A successful span does not prove backend delivery.** Reflected or deduplicated commands also produce successful outcomes. Use `outcome=executed` or the structured `command_executed` log event to identify a dispatch. Command execution failures produce `outcome=error` and `command_error` logs.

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
