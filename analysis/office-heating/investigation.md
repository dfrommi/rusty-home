# Desk use and heating in the Room of Requirements

## Current understanding

The monitor plug reporting configuration was corrected. A manual cycle registered within about two seconds in both directions. The original delay may already be resolved. Verify normal use before considering a shorter occupancy decay. The existing monitor-only estimate is the baseline.

The desk FP2 also detects incidental room visits. Monitor power can outlast physical presence during an ongoing work session. Neither signal alone identifies the end of work. A brief absence can lower confidence in physical presence without warranting a heating change. See [room use](../../docs/apartment.md#room-use).

The desk was recognized during #7. The resident clarified that feeling cold was not a complaint about morning heating. See [thermal comfort](../thermal-comfort/investigation.md).

## Open questions

Is setback satisfactory after the reporting correction? Does the FP2 distinguish sustained desk use without the monitor from incidental visits well enough to improve on the baseline?

## Pending follow-up

Last snapshot assessed: 25 December 2026 17:16:38 UTC. No independently timed examples for either check yet.

**Objective:** Verify existing behavior after the plug correction, not necessarily shorten the delay.

**Ready when:** Two ordinary workday departures with times of finishing and visible monitor standby, plus a short monitor-on break with departure and return. Ask whether the heating response was satisfactory. If standby is not seen, mark it unknown rather than waiting in the room.

**Next check:** Compare with first plug reading ≤15 W, running state, occupancy, zone mode and effective opening. Close without tuning if setback is satisfactory and the break does not interrupt Comfort. If not, separate time to standby, reporting lag and occupancy decay before choosing a change. Without visible standby, assess the outcome but leave the source of any delay open.

**Objective:** Decide whether FP2 evidence adds value beyond monitor power.

**Ready when:** Obtain timed examples of a brief non-desk visit and sustained desk use without the monitor, plus the monitor-on break above. Record the activity, not just room entry.

**Next check:** Compare FP2 intervals and monitor-based occupancy against those labels. Check for missed sustained use, false Comfort on visits and interruption during breaks. If the baseline meets the need, close without adding logic. If it misses desk use, repeat contrasting cases before considering a combined estimate. Do not treat sensor disagreement alone as an error.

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

### 2026-12-25 — Morning desk comfort and restored presence sensor
Feedback: #7, #8
Investigated revision: 57deefafa76f7494d3f65cb5b1fb5e49c211a11b

Evidence: Clean tree. Since 0387756 the occupancy provider was refactored but still uses only monitor running (>15 W) for the desk. Mode logic unchanged. Recorded states match the rule; exact deployment unknown. CET, 24 December 09:43:37: cold while seated, uncertain whether heating was worth the wait. Last monitor reading 38.5 W, occupancy 0.874, Sleep band 16–17 °C, last room estimate 16.81 °C (09:30), effective opening 0%. Window opened 10:54:37, about 71 minutes later. Comfort began at ventilation detection 10:54:58, not heat delivery. First positive opening 11:07:04 after ventilation ended 11:00:24. All three first morning ventilations on 23–25 December coincided with Sleep → Comfort despite occupancy 0.874 one minute earlier. Only #7 reports discomfort. The 05:20–12:30 morning check precedes the 0.7 Comfort test; better presence would not bypass it.

Comparison: From first recorded desk FP2 change (24 December 11:41:04, after #7) to cutoff, 22 of 42 complete true intervals lasted under one minute. Two lasted about 33 and 60 minutes with monitor stopped, both starting near window closure on the 24th. Conversely, on the 25th FP2 was false 12:31–12:56 and 13:54–14:23 while monitor running stayed true. Even ignoring short transitions leaves disagreement in both directions. These are stored intervals, not observed departures or sensor errors. No independently timed departures, visible standby pairs or short breaks with return since the prior assessment.

Decision: Keep control unchanged. Neither replacing monitor evidence nor shortening decay addresses #7. The actual wait was long in hindsight, but no evidence yet identifies when pre-airing heating is wanted reliably.

Validation: Confirmed FP2 ingestion and morning policy precedence, not sensor accuracy or physical comfort improvement. See pending comparisons.

### 2026-12-25 — Resident clarification
Feedback: none
Investigated revision: 2682ed8813cdeca206696854c77f8409a6fb199a

Evidence: Follow-up conversation about #3, #7 and #8, not new timed events. Entering to open a window can trigger the desk sensor. Work can continue unattended on the computer during a brief absence. Neither observation labels the specific intervals above. No relevant application changes since the prior assessment.

Decision: Withdraw the pre-airing exception from consideration. Verify the reporting fix before assuming a remaining setback problem. No control change.

Validation: No new sensor comparisons. Use the independent checks above.
