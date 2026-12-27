# Heating Control

## Physical setup and observed TRV behavior

The apartment has six radiators: two in the living room, and one each in the bedroom, kitchen, Room of Requirements, and bathroom. The two living-room radiators share one heating zone. Each radiator has a Sonoff TRV, a surface temperature sensor, and a pipe sensor beside the pipe where heat flows into the radiator. The resident reports that the current mount holds the sensor about 2 cm from the pipe. A chimney-shaped path guides air heated by the pipe to the sensor's air inlet. The reading is therefore not a direct measurement of pipe-metal temperature. Room temperature comes from Tado in the living room and study, a Zigbee sensor in the kitchen, and bathroom sensors in the bathroom. For the bedroom, `app/src/home_state/items/temperature.rs` combines the bed sensor (75%) and Tado (25%) by inverse distance. The bedroom TRV receives this same estimate.

**Observed on this installation:** the TRV behaves as a binary relay. It opens or closes; it does not provide PID control or a continuously variable valve position. Its opening setting limits how far open the valve goes when it is on. It does not directly command a position between open and closed. The app supplies room temperature to the TRV; the TRV's own local temperature reading is unreliable. A silent fallback to that local sensor would make the reported heating activity misleading.

**Sonoff v2 display:** The resident reports that the TRVs display both current and target temperature. Use the actual room measurement and the intended heating target whenever possible. Artificial readings or elevated setpoints used to force valve movement would mislead anyone reading the display.

On this installation, switching off stopped active heat and moved the setpoint to frost protection. Switching back to heat restored the previous target. The resident observed that changing the target or opening limit could also start heat inside the band, even without sending heat mode. This supersedes earlier tests that suggested opening changes were passive. Some older devices reported settings as applied without acting on them. A report is not proof of physical behavior.
These are observations from this setup, not guarantees for every TRV or firmware version. The thermostat integration code records the messages the app sends and receives; this page records what the hardware did.

## Zone targets and radiator feedback

A zone target expresses intent, not actuator state. The two living-room radiators share a target but respond independently. Pausing for ventilation or reaching the upper bound does not mean the resident switched heating off. Off is a mode, not a request for 0 °C. Older Off samples can contain synthetic zeros.

The resident values local warmth on the couch, at the desk and when getting into bed. Evening readiness is not evidence that someone is about to go to bed. The TV can stay on when one resident goes to bed first. Once asleep, the priority is protecting the cold corner, not keeping the panel warm or reaching the top of an air-temperature band.

Distinguish configured mode, reported activity and actual heat delivery. An idle TRV may still be in heat mode. Effective opening is an estimate based on activity and the configured limit, not a measured position. Do not reconstruct historical activity from limits alone.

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

## Faster feedback: inlet pipe sensors (December 2026)

The resident wants cold-start decisions to rely less on guessing, or to make a better guess and adjust sooner. Pipe-temperature sensors are now installed on all six radiators. The reported mount holds the sensor about 2 cm from the inlet pipe and uses a chimney-shaped path to guide pipe-heated air to the sensor inlet. This setup measures the response of the mount and sensor, not the metal temperature directly. The sensor is on the inlet side between the TRV and radiator, as reported by the resident.

**Initial evidence, not a control validation:** in the Parquet snapshot backed up on 22 December 2026, 22 reported transitions from zero to non-zero effective valve opening had pre-start readings for both the pipe and panel sensors. A rise of at least 1 °C within 30 minutes appeared in both series on 21 of 22 starts. The median delay was 3.2 minutes for the pipe reading and 7.0 minutes for the panel reading. The pipe rise preceded the panel rise in all 21 cases with both rises. The period is short, and device-state records store changes rather than regular samples. A reported opening is not proof of water flow; a temperature rise does not prove useful heat delivery. In a longer December sample, the pipe rise came first in 87 of 89 starts with both rises. A rise can justify waiting a little longer before increasing a cold radiator's opening. A missing rise is not evidence that the valve needs to open further.

The mount's chimney is part of the measurement. Moving the sensor closer may shorten the air path, but it may also change airflow and room-air mixing. Do not assume that direct contact or insulation would improve this mount. Compare one changed position with its current position while leaving other mounts unchanged. Include cold starts, warm restarts and periods after closure. Check response delay, missing rises and rises while the radiator is not reporting heat. A faster rise alone does not show that the signal separates new heating from residual warmth.

Keep the existing panel sensor for local warmth and allocator comparison. Pipe temperature alone does not measure flow or heat output. See the [offline findings and evaluation plan](heating-evaluation.md) before changing cycle control. Surface warmth as a comfort benefit and surface temperature as a predictor of room heating are separate questions.
