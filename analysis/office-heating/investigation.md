# Prompt energy saving after leaving the Room of Requirements

## Current understanding

The resident wants a quick setback after finishing work and airing the empty room. Monitor power is a proxy for desk use, not a vacancy sensor. A late low-power observation and subsequent occupancy decay both contributed to the delay. The valve responded promptly to the mode change. After plug reconfiguration, one manual on/off cycle registered within about two seconds in both directions. Automatic standby after work remains untested.

## Open questions

How long after departure does the monitor enter automatic standby with normal use? How often does standby occur during continued room use?

## Pending follow-up

**Objective:** Shorten the delay after actual departure without interrupting short breaks or private laptop use.

**Ready when:** After the 22 December 2026 20:05:33 UTC snapshot, obtain timed observations of departure and visible monitor standby on two workdays and a short break with return. No paired natural departures or short breaks yet under the new settings.

**Next check:** Compare those times with the first plug reading ≤15 W, monitor running state, desk occupancy, zone mode and effective opening. If reporting lags standby, check plug reporting first. If standby lags departure, test an explicit end-of-work signal. If standby is timely and distinguishes departures from breaks, replay a shorter desk-only decay. Require earlier setback on departures without a Comfort interruption on the break. Do not treat window closure alone as vacancy.

## Investigation history

### 2026-12-22
Feedback: #3
Investigated revision: 0387756bb6010e732d18bf9beea6bebd80905416

Evidence: New baseline. No local application edits; local heating documentation edits concern pipe sensors. CET, 22 December: side window open 17:33:51–17:42:10. Comfort persisted; reported effective opening returned to 12% at 17:47:14 after the five-minute pause. Room reported empty by 17:53:34, not an exact departure time. Monitor plug changed from 44.7 W at 17:09:59 to 1.3 W at 18:10:04 with no intervening stored power change. This cannot date physical standby. IsRunning became false then. Desk occupancy fell from 0.501 at 18:27:51 to 0.497 at 18:28:05. EnergySaving replaced Comfort then (18.6–19 to 17–18 °C), 34 min 30 s after receipt. Effective opening reached zero at 18:28:06. Neither opening nor mode measures heat delivered.

Comparison: From 15 December 00:00 CET to the snapshot, all five monitor running-to-stopped changes after 17:00 during Comfort (15–18 and 22 December) preceded Comfort ending by 17 min 51 s to 18 min 3 s. Only one has a vacancy report. Daytime changes excluded from this comparison: on 17 December a four-minute interruption at 13:59 did not end Comfort. Return of monitor power does not establish resident presence. Recorded behavior matches is_running.rs (>15 W), occupancy.rs (one hour of history, 30-minute decay) and heating/target_heating_mode.rs (0.5 lower threshold), not proof of deployed revision.

Decision: No automation change. Even immediate setback at the low-power report would have left over 16 minutes after feedback. Immediate response could also interrupt short breaks.

Validation: Confirmed both recorded delays, not the physical cause of the first. Collect paired observations above before tuning.

### 2026-12-22 — Monitor plug reporting test
Feedback: none
Investigated revision: 0387756bb6010e732d18bf9beea6bebd80905416

Evidence: Resident changed reporting. Zigbee2MQTT stored minimum 15 s, maximum 300 s and change 50 raw (5 W), previously 15 s, 3600 s and 500 raw (50 W). The previous 44.7 to 1.3 W difference was below the old threshold. This supports a reporting delay but cannot date the original standby. No application changes since baseline.

Validation: One resident-timed cycle, CET, snapshot 21:05:33. On at 21:00:28 → 40.3 W at 21:00:28.773, running true at 21:00:28.849. Off at 21:02:59 → 5.7 W at 21:03:00.272, running false at 21:03:00.337, then 0.3 W at 21:03:09.312. Reference times have whole-second precision. Desk occupancy peaked at 0.19 during observation; Sleep persisted. This tests neither departure from Comfort nor the periodic fallback.

Decision: Keep the new settings and existing occupancy decay pending normal workday observations. The resident wants to avoid mode changes during short absences.
