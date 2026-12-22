# Heating Control

This page records the physical behavior, observations, control problems, and approaches tried. It is not a copy of the current implementation. Use the source links at the end for current rules and thresholds. Read this page before changing heating: code alone does not explain the TRV or the building's heating plant.

## Physical setup and observed TRV behavior

The apartment has six radiators: two in the living room, and one each in the bedroom, kitchen, Room of Requirements, and bathroom. The two living-room radiators share one heating zone. Each radiator has a Sonoff TRV, a surface temperature sensor, and a pipe temperature sensor on the pipe where heat flows into the radiator. Room temperature comes from Tado in the living room and study, a Zigbee sensor in the kitchen, and bathroom sensors in the bathroom. For the bedroom, `app/src/home_state/items/temperature.rs` combines the bed sensor (75%) and Tado (25%) by inverse distance. The bedroom TRV receives this same estimate.

**Observed on this installation:** the TRV behaves as a binary relay. It opens or closes; it does not provide PID control or a continuously variable valve position. Its opening setting limits how far open the valve goes when it is on. It does not directly command a position between open and closed. The app supplies room temperature to the TRV; the TRV's own local temperature reading is unreliable. A silent fallback to that local sensor would make the reported heating activity misleading.

**Sonoff v2 display:** The resident reports that the TRVs display both current and target temperature. Use the actual room measurement and the intended heating target whenever possible. Artificial readings or elevated setpoints used to force valve movement would mislead anyone reading the display.

On this installation, switching off stopped active heat and moved the setpoint to frost protection. Switching back to heat restored the previous target. The resident observed that changing the target or opening limit could also start heat inside the band, even without sending heat mode. This supersedes earlier tests that suggested opening changes were passive. Some older devices reported settings as applied without acting on them. A report is not proof of physical behavior.
These are observations from this setup, not guarantees for every TRV or firmware version. The thermostat integration code records the messages the app sends and receives; this page records what the hardware did.

## Zone targets and radiator feedback

`TargetHeatingMode` and `HeatingSetPoint::HeatingZone` describe the zone, not its actuators. Both living-room radiators use the same band. A temporary stop at the upper bound, during cooldown, or for ventilation does not switch the zone off. An explicit `HeatingMode::Off` retains the trigger ID, blocks heat, and uses the automatic band for display. It does not request 0 °C. Off overrides expire under the same rules as manual heat.

Device state records the reported TRV setpoint and accuracy-derived lower bound even in Off mode. Use the reported mode, not a zero setpoint, to identify an off TRV. For monitoring, `ThermostatSetPoint::Radiator` still projects the physical band and `HeatingSetPoint::Radiator` still exposes a per-radiator series backed by the zone target. Older Off samples can contain synthetic zeros.
`HeatingActive::Radiator` reads `ThermostatHeating` from device state. It follows `running_state` (heat or idle), independent of the configured system mode and opening limit. It does not prove that the radiator is delivering heat. `HeatingActive::HeatingZone` is true if any radiator reports heat. Idle requires idle reports from all radiators. HomeKit uses zone activity; cycle control uses individual radiator activity.

Device state alone stores `ThermostatInHeatMode` (`system_mode` heat or off). Missing or unrecognized values for either signal do not overwrite previous feedback. SQLite creates the new activity tags on startup; no activity history is inferred from old openings. `ValveOpening::Configured` is the reported on-position limit. `ValveOpening::Effective` uses that limit when `running_state` is heat and zero when idle; it is not a measured position. The adapter needs both running state and opening limit to update it. `ValveOpening::BarelyWarm` estimates a starting opening. `ValveOpening::Target` is the requested setting if a cycle runs, not permission to start one. `ValveOpeningAdjustment::Combined` combines the radiator and room recommendations.

## Current cycle policy

The application decides separately for each radiator. `HeatingPermitted` blocks heat when the target is disabled, radiator cooldown requires `MustOff`, or the measured room temperature reaches the upper bound. The 15-minute room forecast still informs opening adjustments, but cannot veto a start. `HeatingRequired` also applies normal hysteresis: start at or below the lower bound and follow the radiator’s reported activity inside the band. A falling forecast alone cannot start heat. Zero requested opening means Off. The TRV receives the actual temperature band during heating.

On entry to Comfort, each new Manual trigger (even at the same setpoint), and Sleep in the bedroom only, the first decision uses `HeatingPermitted`. This can start an idle radiator inside the band. An initial Off also counts: cooling into the band later does not start heat. A higher-priority ventilation pause defers that decision. Both actions preserve the Manual trigger ID.

`InitializeHeating` compares its [last activation](commands-and-automation.md) with the zone’s deduplicated `TargetHeatingMode` timestamp. The two living-room radiators share that timestamp but initialize independently. Restart clears activation history, so an existing mode can initialize again. There is no confirmation period or retry if the TRV still reports idle on the next evaluation.

After ventilation ends, the pause lasts 5 minutes in Comfort and 20 minutes in other modes. An active manual request bypasses this delay. During ventilation it must be newer than the ventilation start. After the delay, normal cycle control resumes. The pause does not read valve recommendations or activity. An old increase cannot extend the pause or start a cycle.

Each cycle starts at the radiator’s barely-warm estimate, limited by the radiator minimum and mode maximum. A start needs neither the previous configured opening nor adjustment history. If the combined recommendation is missing, the current surface recommendation still enforces cooldown. An active cycle needs the configured opening, not a barely-warm estimate. Once the device reports a changed opening, the normal observation interval applies. Leaving `Hold` alone does not shorten that interval. Stop decisions bypass it.

The current surface recommendation uses measured temperatures, not a surface gradient. The 15-minute surface forecast is diagnostic only. The room forecast can suggest an opening step or cancel a soft recommendation. It cannot force a step or a stop. See `app/src/home_state/items/heating/valve_opening_adjustment.rs` for the priority rules.

To investigate a decision, check `reason` in the cycle, opening and automation trace events. The barely-warm estimate logs `source=observed` with the selected sample age and temperature change, or `source=fallback` when no sample qualifies. These are debug events, not new home-state series. See [observability](observability.md) for export filters.

## Why control is difficult

The app requests heating cycles and sets the valve's on-position. The TRV can still stop heating independently. The duty cycle emerges from room temperature, radiator inertia, and the central heating plant; it is not a direct app output. The same on-position can deliver very different heat on different days.

Observations from winter 2025/26 and the August 2026 design discussion:

- **The plant is partly outside the apartment.** Water temperature and pressure are set centrally. Neighbors heat manually, and their behavior is not visible to the app.
- **There is a long delay.** A change can take about ten minutes to show on the radiator-surface sensor. The battery sensor adds reporting delay.
- **The available signals are confounded.** Surface temperature cannot tell whether the radiator is warming the room or is merely hot. Room-temperature change is slower and is affected by sun, neighbors, and the walls' stored heat.
- **Heating cost rises with radiator-to-ambient temperature difference.** A high on-position can deliver expensive heat, so opening fully by default is not a safe assumption.
- **Slow probing was painful.** Increasing the opening, waiting for a response, and repeating can leave the room cold for a long time.
- **No reliable predictor was found.** A winter of looking for a useful relationship between outside temperature, time, neighbors, and delivered heat found no signal strong enough to predict the result. The working prior was memory of what had worked on each radiator before.

## Approaches tried and lessons

| Approach | Outcome or lesson |
|---|---|
| Direct valve-position control | Reverted. The TRV's own temperature regulation fought the position commands. |
| Room-temperature PID (Dec 2025–Jan 2026) | Implemented and abandoned as unreliable. The plant is a binary relay with long delay and changing gain, unlike the stable, low-delay plant a conventional PID needs. |
| Direction-based control | A short-lived predecessor to the current approach; it did not solve the plant's delayed and confounded feedback. |
| Setpoint band plus relay cycling (Feb 2026) | The approach recorded as current at the August 2026 review. The TRV handles the on/off cycle; the app adjusts the switching conditions and on-position. |
| Surface temperature as a measure of heating success | Useful as a rough floor for an opening that has produced a surface response, but a hot radiator does not prove that the room is warming. |
| Room-temperature gradient as feedback | Too slow and too affected by sun and neighbors to guide quick corrections reliably. |
| Equilibrium-temperature models, heating curves, or learned predictors | Explored or discussed, then set aside. The important inputs—especially neighbor behavior and central water conditions—were not observable well enough. |
| Larger initial opening or repeated probing | Discussed, not adopted. A large opening can be costly; repeated wait-and-adjust probing takes too long. |

The recurring lesson is that the problem is not simply to choose a better indicator. No available signal separates the radiator's contribution from sun, neighbors, central water conditions, and stored heat in the building. A signal can look useful until one of those factors changes.

## Design direction recorded in August 2026

The conclusion at that review was to make the existing control easier to understand and trust, rather than add another control law without better evidence. Two possible guards were discussed, not implemented as decisions here:

- Reduce output when a radiator is much hotter than a plausible need, without letting room demand override that cost concern.
- Increase output when the radiator is near room temperature and the room is below target and cooling, where opening further is less costly.

A slowly updated, per-radiator memory of successful openings was also discussed as a prior, not as a real-time predictor. These were proposals at that review, not statements about what is implemented now.

## Faster feedback: office inlet sensor proposal (December 2026)

The resident can set the on-position precisely. The unknown is which opening produces useful flow under the current supply conditions. Modulation is possible; its value depends on the radiator and room. The resident reports roughly ten minutes between heat arriving and a noticeable surface reading. Historical opening reports do not measure water arrival, so they cannot verify that delay directly.

**Proposed, not installed:** keep the existing panel sensor for local warmth and allocator comparison. Test one fast contact sensor near the office radiator inlet during normal operation. Prefer accessible metal downstream of the TRV, before the panel, if the plumbing permits. Verify flow direction and valve location first. An upstream pipe can stay hot with the valve closed. Conduction and residual warmth can obscure restarts even downstream. Pipe temperature alone does not measure flow or heat output. Even inlet and return temperatures need a flow measurement to calculate power. Providing power and good thermal contact are practical constraints.

Compare time to a reliable response, missed starts and false alarms during cold starts, warm restarts, reductions and closure. Compare held-out panel forecasts with and without the pipe signal. A fast initial rise alone does not establish that the sensor can distinguish sustained flow from residual warmth. See the [offline findings and evaluation plan](heating-evaluation.md) before changing cycle control. Surface warmth as a comfort benefit and surface temperature as a predictor of room heating are separate questions.

## Current implementation references

For current behavior, inspect the source rather than copying its algorithms here:

- `app/src/acl/thermostat/` — thermostat protocol and synchronization.
- `app/src/home_state/items/heating/` — derived heating state and calculations.
- `app/src/automation/action/heating/` and `app/src/automation/resource_plan.rs` — heating actions and their order.
- `app/src/command/domain/set_heating.rs` and `app/src/command/adapter/thermostat.rs` — heating command behavior and dispatch.

Related project guidance: [apartment context](apartment.md), [anti-corruption layers](acl.md), [home state](home-state.md), and [commands and automation](commands-and-automation.md).
