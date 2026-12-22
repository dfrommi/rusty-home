# Clear the completed laundry alert when the washer is switched off

## Current understanding

The resident wants the completion alert until switch-off. The old power sensor became unavailable without reporting off. The adapter now uses the washer connection as a power proxy. Phone behavior is not yet verified.

## Open questions

Can connectivity loss dismiss a valid reminder? Does the phone clear when Rusty Home sees off?

## Pending follow-up

**Objective:** Verify dismissal after switch-off without losing the reminder early.

**Ready when:** One complete cycle after deployment with a known delay between completion and manual switch-off, plus a phone observation. Last pre-change cycle ended 22 December 2026 at 18:52 CET.

**Next check:** Compare Home Assistant connection and operation history with Tasmota watts and `power_available/washing_machine`. Check for disconnects during use. Done should stay visible until switch-off and clear automatically afterwards. If off is recorded but the alert remains, check Dismiss dispatch and phone delivery.

## Investigation history

### 2026-12-22
Feedback: #4
Investigated revision: 00e1b2a5d9679dd94625d4fc9ada210752253649

Evidence: Snapshot started 19:31 CET. Both programs on 22 December stopped (13:43 and 18:52). Tasmota reported 0 W at 13:47 and 18:57 respectively. Neither stop had a recorded power-off. Device and home power availability last changed to true on 21 December at 20:14. Only the evening alert was reported still visible (19:18); exact switch time unknown. Zero watts alone cannot distinguish idle from off.

Decision: Investigate the input first. The Home Assistant adapter maps the power sensor's on state and the operation sensor's run state separately. `InformDeviceState` requests Done after running stops while power remains true. On off it skips, allowing the global default to dismiss the same washer tag. Do not add a timeout or a second dismissal rule.

Validation: Current source and recorded states agree with the report. Deployment revision, raw entity transitions and phone delivery of any clear command were not verified. Both power entities exist in the HA registry; live context did not expose their states.

### 2026-12-22 — Connection as power source
Feedback: #4
Investigated revision: 00e1b2a5d9679dd94625d4fc9ada210752253649

Evidence: Home Assistant recorder history from 21 December 19:59 CET through the evening of 22 December covered two complete cycles and one brief use without a program. Both cycles connected by program start and stayed connected through completion. Connection went off 75 and 221 seconds after completion. The resident confirmed switch-off a few minutes after the second finish. All three disconnects preceded a 0 W Tasmota reading. The power sensor became unavailable 299 seconds after each disconnect instead of reporting off. During brief use, 5 W preceded connection by about two minutes. These samples do not establish exact switch times.

Decision: Replaced the power sensor with `binary_sensor.bosch_washer_connection` in the Home Assistant configuration. No change to notification rules or unavailable handling.

Validation: Historical events support the mapping. Deployment and phone dismissal remain unverified.
