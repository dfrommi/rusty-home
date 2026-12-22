---
name: improve-home-behavior
description: Use to process resident feedback, resume pending home investigations, improve home behavior from observations, or validate a previous improvement. For historical questions alone use analyze-home-data. Not for live incidents or routine code edits.
---

# Improve home behavior

## 1. Select one topic

Load `analyze-home-data` for one snapshot and feedback interpretation. Read `analysis/README.md` from the repository root for the query and record format. Keep questions, reviews and proposals read-only. When asked to process feedback or continue investigations, update investigation records; change application code only when requested.

For a general improvement round check both new feedback and pending follow-ups, even when one is empty. Respect explicit limits to one source or topic. For a named investigation, read its record directly, including previously reviewed feedback.

- **Conversation:** Investigate a resident's direct observation without asking them to submit it again. Distinguish their experience from their proposed explanation. Check for an existing report of the same event before counting it as independent evidence.
- **New feedback:** From the repository root run the unreviewed query against the export.
- **Pending follow-ups:** Use the discovery command in `analysis/README.md`.

Group all in-scope observations, feedback IDs and pending checks by the behavior to investigate. For example, combine two reports about the same heating problem with its pending check. Include a cross-topic report in each relevant group.

For a readiness list only, report coverage and blockers for all requested checks and stop. Otherwise:

- **No groups:** Report the snapshot and stop.
- **One group:** Continue with it directly.
- **Multiple groups:** Summarize each topic with its feedback IDs and pending checks. Ask which one to work on now. Wait for the answer before investigating or editing records.

Work on the selected topic only. Leave other topics open. Compare pending prerequisites with actual coverage since the last assessment. Count usable comparisons, not just rows or days. Resume ready checks even without new feedback. Report exactly what blocked checks lack. If nothing is actionable, stop without rewriting records.

For the selected topic, state the resident's desired outcome and what would count as an improvement. Ask only if ambiguous intent would change the decision.

## 2. Reconcile the record with reality

Read the topic summary, open questions and latest relevant history entry if present. For a new topic, establish a baseline. Trace the behavior through the domain documentation and current code from measurement through derived state to automation. Capture `git rev-parse HEAD` and check `git status --short`. Compare relevant paths with `git diff <investigated-revision> HEAD -- <paths>` and inspect local changes. Include changes outside earlier investigations. If the revision is unavailable, state the gap and establish a new baseline from current source.

Check which behavior was active during the observation period using deployment evidence or recorded states. A commit date does not establish deployment. Separate what the resident experienced, what the system recorded, and what today's code would do. Flag unknowns before attributing an outcome to a change.

## 3. Test the explanation

If the explanation depends on what a device exposes or when it reports, load `inspect-device-integrations` before proposing a change.

Check whether the current implementation already handles the concern. Separate measurements, calculated states and inferred behavior. Compare similar situations, including counterexamples and differences between residents. For quantitative claims, report selection criteria, exclusions, usable counts and effect sizes. Test whether plausible changes to uncertain assumptions would reverse the decision.

Identify whether the problem is measurement, interpretation, policy or execution. Test competing explanations. Distinguish association from cause. If the evidence cannot distinguish alternatives, specify the next observation that would discriminate between them rather than tuning a threshold.

## 4. Choose the smallest justified change

**Optimize the home, not the automation.** Compare a change in placement or measurement with a change in logic. Prefer a better estimate of present conditions over prediction. Reuse an existing home state first. Prefer physical quantities; calibrate against this apartment and use continuous estimates where uncertainty matters. Keep device decisions, safety constraints and manual intent in automation. Consider removing a condition or leaving behavior unchanged.

For authorized changes, test representative scenarios and counterexamples. When an estimate needs live validation, publish it as a home state without changing automation. Define a comparison with the current behavior and a success criterion. Integrate only after validation. Historical replay can compare decisions, not establish the physical outcome of an action never taken.

## 5. Close the loop

For the selected topic, update the record per `analysis/README.md` or present the proposed entry for a read-only request. Distinguish proposed, implemented and observed outcomes. Before ending a session that depends on later evidence, create or refresh `## Pending follow-up` per the README, including the reason for any new instrumentation. Close completed checks in history. Save reusable analysis beside the record when reproducing a finding would otherwise require rediscovery.

Separate lasting knowledge from investigation findings. Route newly confirmed apartment conditions, resident preferences, device behavior and design rationale to the authoritative topic via `docs/index.md`. Label reported facts and preferences as such, not as control rules. Propose the documentation update if edits are outside scope.

Keep cross-topic feedback unreviewed until all issues are assessed or outstanding checks are recorded per `analysis/README.md`.

After writing records, rerun the query from the repository root on the same export. Verify that the only IDs removed are exactly the newly assessed ones. Report decisions, outstanding IDs and what to validate next. A repeated run without new evidence needs no new entry.
