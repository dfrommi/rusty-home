# Project Knowledge

This is the complete map of project knowledge. Read the relevant pages before planning a change. Skills guide workflows; these pages explain project facts, constraints, and rationale.

Use the [glossary](../GLOSSARY.md) for canonical terminology: **context** means a bounded context; **Rust module** means a namespace in Rust's code hierarchy.

## Using and maintaining these documents

- Start with the topic below, then follow its related-page and source links. Source paths in code spans are relative to the repository root; Markdown links are relative to the document.
- Extend an existing topic before creating a new page. Create a page when a distinct topic needs its own explanation, not merely because a new source file exists.
- Keep facts and rationale here, and task steps in skills. Point to current source for inexpensive API, enum, and configuration lookups instead of copying inventories or large templates.
- Update the authoritative topic in the same change as its behavior. Replace superseded explanations; label retained history, observations, and proposals explicitly.
- Record new project-specific constraints, observed device behavior, and design rationale in the relevant topic page. Include the source and conditions of non-obvious claims; distinguish code behavior, device observations, and external theory. Dates are useful for observations, not proof of accuracy.
- Surface contradictions and confirm uncertain project knowledge with the user.
- Add every new page here. Update the index and affected links when moving or removing a page.

## System and integration

| Topic | Read when | What it documents |
| --- | --- | --- |
| [Architecture](architecture.md) | Tracing behavior across contexts | Input, derivation, planning, execution, and feedback |
| [Deployment](deployment.md) | Building, deploying, or rolling back Rusty Home | Remote build, GHCR tags, and Compose |
| [Anti-corruption layers](acl.md) | Integrating stateful or non-transparent external devices | Device-specific protocol state, operation intent, and adapter boundaries |
| [Contexts and Rust module structure](module-structure.md) | Adding or restructuring application code | Wiring, services, clients, and code organization |
| [Device state](device-state.md) | Integrating measurements or availability; checking Zigbee2MQTT reporting delays or scaling | Adapters, storage, events, and independent device mappings |
| [Home state](home-state.md) | Adding or changing derived state | Providers, dependencies, missing data, and calculation conventions |
| [Commands and automation](commands-and-automation.md) | Adding control or changing rules | Command behavior, routing, reflection, execution guards, and priority |
| [HomeKit](homekit.md) | Exposing sensors or controls in Apple Home | Accessory registration, state export, and trigger policies |
| [Triggers](triggers.md) | Changing user overrides or trigger lifecycle | Activity, execution start, expiry, and target mapping |
| [Remotes](remotes.md) | Integrating remote-control actions | Zigbee action input and trigger flow |
| [Resident feedback](feedback.md) | Recording free-text observations | HTTP submission, recording time and SQLite storage |
| [Energy meters](energy-meter.md) | Changing manual radiator readings | Yearly readings, cumulative values, and startup publishing |

## Shared implementation constraints

| Topic | Read when | What it documents |
| --- | --- | --- |
| [Core types and time series](core.md) | Using history, units, or estimation helpers | State timestamps, deduplication, interpolation, units, and weighted aging; time guidance lives in `AGENTS.md` |
| [Infrastructure](infrastructure.md) | Using MQTT or in-process event channels | Topic stripping, QoS, HTTP timeouts, and per-subscriber overflow |
| [Macros](macros.md) | Adding state or identifier types | Generated identifiers, conversions, and naming constraints |
| [Observability](observability.md) | Instrumenting or investigating runtime behavior | Telemetry pipelines, metric conversions, query guidance, and datasource map |

## Physics and hardware

These explanations also serve as a human reference. Agents must read the project-specific assumptions before changing the affected behavior.

| Topic | Read when | What it documents |
| --- | --- | --- |
| [Apartment context](apartment.md) | Changing behavior affected by heating, ventilation, moisture, or solar gain | Building envelope, room use, and resident-reported apartment conditions |
| [Calculation physics](calculations.md) | Changing `RiskOfMould`, `DewPoint`, `AbsoluteHumidity`, `Temperature::BedroomCorner`, or `dehumidify` | Moisture quantities, mould model, calibration, and known limitations |
| [Heating control](heating-control.md) | Changing heating state, heating rules, or the thermostat ACL | Physical setup, TRV behavior, observed control problems, and approaches tried |
| [Heating evaluation plan](heating-evaluation.md) | Comparing heating strategies | Offline findings, historical data limits, occupied comfort and relative cost benchmark |
| [Local thermal comfort](thermal-comfort.md) | Designing or calibrating comfort estimates | Radiant warmth, cold surfaces, solar storage, and manual measurements |
| [Probabilistic state estimation](probabilistic-state-estimation.md) | Designing continuous estimates from sensor history | Sigmoids, decay, feature choice, and model fitting |
| [LG WebOS](hardware/lg-webos.md) | Changing the TV integration | TV model, MQTT state topics, and command mapping |
| [OpenEPaperLink](hardware/openepaperlink.md) | Integrating displays or troubleshooting tag delivery and connectivity | Firmware-specific queue and sleep behavior, submission deduplication, future reflection and reboot precautions |
