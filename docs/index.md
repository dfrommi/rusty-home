# Project knowledge

Read the relevant topics before planning a change. Use the [glossary](../GLOSSARY.md) for domain terms and the source for implementation details.

## When to edit

**Leave docs unchanged by default.** Correct or remove claims made false by a change. Add knowledge only when both answers are clear:

- Which future decision would someone get wrong without this information?
- What would they have to rediscover beyond reading the code, tests, configuration or Git history?

Keep resident intent, physical constraints, device quirks, costly discoveries and non-obvious design rationale. State the constraint and its consequence, not how the code handles it. Preserve the conditions and uncertainty of observations. Ask about conflicting evidence.

Investigations use docs as input. Only edit docs from an investigation on explicit user request. Keep the result self-contained: no investigation links, task histories or follow-ups. Skills own procedures.

Before finishing, check each added paragraph against both questions. Replace outdated text in place. Add a page to this map only for a distinct topic; fix affected links when moving or removing pages.

## Home and hardware

- [Apartment](apartment.md) — rooms, building envelope, sensor placement and resident preferences.
- [Device observations](device-state.md) — Hue, bedframe remote, washer, plug and contact history, Zigbee reporting.
- [LG WebOS](hardware/lg-webos.md) and [OpenEPaperLink](hardware/openepaperlink.md) — installation and firmware constraints.
- [HomeKit](homekit.md) — Homebridge ownership and control semantics.
- [Resident feedback](feedback.md) and [radiator readings](energy-meter.md) — interpretation of manual observations.

## Physical models and control

- [Moisture and mould](calculations.md) — physical assumptions, calibration and drying.
- [Heating control](heating-control.md) — TRV behavior and lessons from earlier strategies.
- [Heating evaluation](heating-evaluation.md) — historical limitations and comparison criteria.
- [Thermal comfort](thermal-comfort.md) — radiant warmth, cold surfaces and solar storage.
- [Probabilistic estimation](probabilistic-state-estimation.md) — feature choice, decay and calibration.

## Design and operations

- [Architecture](architecture.md) — context boundaries and persistent identities.
- [Anti-corruption layers](acl.md) — stateful device protocols.
- [Home state](home-state.md) — calculation constraints and historical data gaps.
- [Time series](core.md) — timestamps, continuity and interpolation.
- [Commands and automation](commands-and-automation.md) and [user triggers](triggers.md) — intent, priority and evidence of execution.
- [Delivery guarantees](infrastructure.md) — MQTT and queue failure modes.
- [Deployment](deployment.md) and [observability](observability.md) — rollout, telemetry sources and interpretation.
