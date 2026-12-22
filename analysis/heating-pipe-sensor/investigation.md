# Radiator inlet sensing — detect cold starts sooner without false starts

## Current understanding

The resident wants cold-start decisions to rely less on guessing, or to make a better guess and adjust sooner. All six radiators now have a pipe sensor beside the inlet pipe, between the TRV and radiator. The resident reports a chimney-shaped mount that guides pipe-heated air to the sensor inlet, with the current sensor position about 2 cm from the pipe. The reading is not a direct measurement of pipe-metal temperature. The response depends on the pipe, mount, air path and sensor.

Initial device-state data show that the pipe sensor often records a rise before the panel sensor. This makes the signal promising for earlier feedback. It does not show water flow or useful room heat. The pipe series is mapped as device state, but source search found no use in home-state calculation or automation. No control change is justified yet.

## Open questions

- Does moving the sensor closer within the chimney mount reduce response delay without making its reading more affected by room air?
- Does the signal distinguish cold starts from warm restarts and residual warmth after closure?
- Are there missed rises or rises while the radiator is not reporting heat?

## Pending follow-up

**Objective:** Decide whether a closer sensor position improves cold-start feedback enough to justify keeping it, and whether the pipe signal can distinguish new heating from residual warmth.

**Ready when:** One radiator has repeated observations at its current position and at one closer position. Include cold starts, warm restarts and periods after closure. Keep the other mounts unchanged as a reference. Record both pipe and panel changes and the reported effective valve opening. The initial baseline is the snapshot backed up at 2026-12-22 18:57:31 UTC; its usable comparison had 22 starts with pre-start readings for both temperature series.

**Next check:** Compare the delay from each zero-to-nonzero effective-opening report to a 1 °C pipe rise and panel rise. Also inspect pipe changes after closure and during starts without a rise. Compare the closer position with the current baseline and unchanged mounts. Keep the position only if it gives a repeatably earlier useful signal without more misleading rises. Do not infer flow or delivered heat from pipe temperature alone. Do not change heating automation from this test alone.

## Investigation history

### 2026-12-22
Feedback: none
Investigated revision: 0387756bb6010e732d18bf9beea6bebd80905416

**Evidence.** The Parquet backup started at 2026-12-22 18:57:31 UTC. Pipe series first appeared on 21 December around 20:45–20:57 local time and ran through the snapshot cutoff. Compare `effective_valve_opening` transitions from zero to non-zero with device-state temperature changes for matching `radiator_pipe::<radiator>` and `radiator::<radiator>` names. Of 22 starts with pre-start values for both sensors, 21 had a pipe rise of at least 1 °C within 30 minutes (median 3.2 minutes); 21 had a panel rise of at least 1 °C within 30 minutes (median 7.0 minutes). Pipe rose before panel in all 21 starts with both rises. This is a short, change-only sample. Valve reports do not prove water arrival, and sensor timestamps include reporting and storage behavior.

**Mount detail.** The resident clarified that the sensor is not simply in open air above the pipe. The chimney-shaped mount guides air heated by the inlet pipe to the sensor's air inlet. The resident reports about 2 cm between the current sensor position and pipe. This changes the placement question: do not assume direct contact or insulation is better. A closer position may shorten the air path, but could change draft or room-air mixing.

**Decision.** Keep the investigation open. The pipe signal is promising, not a dead end, but current evidence does not establish reliability for cold-start control. Do not change automation. Compare one closer position against the existing mount through cold starts, warm restarts and closures. Keep the other mounts unchanged as references. Success means a repeatably earlier useful signal without more misleading rises while stopped or during warm restarts.

**Validation.** Code maps `RadiatorPipe` to device state. Searches found no home-state or automation use. The next check is the controlled position comparison above. The observed series are measurements, not proof of water flow or useful heat delivery.
