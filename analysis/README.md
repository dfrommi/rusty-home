# Home behavior investigations

Use an investigation to assess resident feedback or decide whether a change improves how the home behaves. For routine maintenance (sensor mappings, payload fixes, refactoring or deployment), use normal tests and update affected documentation. No investigation record is needed unless the work follows up on feedback or an existing investigation.

Use `improve-home-behavior` to process resident feedback or revisit a decision. Keep one `analysis/<topic>/investigation.md` per behavior. Reuse the topic across sessions. Store reusable queries or calibration scripts beside the record. Keep snapshots, raw notes and personal identifiers outside Git.

## Resume in a new session

Ask **“Process new feedback and revisit pending follow-ups that have enough evidence.”** Or name a topic: **“Continue the bedroom dehumidification investigation.”** These checks run on request, not on a schedule. An empty feedback queue does not mean there is no work.

A direct conversation can start an investigation without a feedback submission. Summarize the observation and its source in the dated entry. Use `Feedback: none` if no stored report was assessed. If the conversation repeats an existing report, cite its ID once rather than counting a second observation.

New feedback and new evidence are independent reasons to investigate. The feedback query below finds unreviewed notes. To find pending work, run from the repository root:

```sh
rg -l '^## Pending follow-up$' analysis -g investigation.md
```

Exit code 1 means no matches. Each topic with unfinished work has one `## Pending follow-up` section above its history. Use it for a concrete next check, not every open question. For each check, record:

- **Objective:** what decision is waiting and why.
- **Ready when:** observable prerequisites, such as usable paired measurements, a deployment confirmed by data, or a resident measurement. Identify the last evidence assessed so the next run can distinguish new observations.
- **Next check:** which sources or queries to reuse, what to compare and what result would change the decision.

Check readiness separately for each comparison. Report missing evidence rather than treating time elapsed as proof. When findings change, append the outcome to history and update the remaining checks in place. Remove the heading when no checks remain. Keep the history, not a second task list. See the [bedroom example](bedroom-dehumidification/investigation.md).

## From investigation to implementation

Record the decision even when it is to change nothing. If an investigation leads to a change, append an entry when it is implemented, even if the outcome is still unknown. Link the change to the finding that motivated it. State the expected benefit, how to verify it and what remains unconfirmed. For example:

> Added appliance temperature and humidity to distinguish local drying from room-wide drying. No control change. Verify both series after deployment, then compare them with independent room readings during the same runs.

Keep the concrete validation plan under `## Pending follow-up`. When evidence arrives, compare the observed outcome with the expectation and record whether to keep, revise or abandon the change. A commit or a passing test is not evidence of improved living conditions.

## Record format

Update the summary and open questions in place. Append a dated entry for each assessment of new feedback or change in conclusion, including decisions to wait or make no change. Preserve earlier entries when a conclusion changes. Replace the placeholders below.

```markdown
# <Behavior and desired outcome>

## Current understanding
<Supported findings, remaining hypotheses and current validation status.>

## Open questions
<What observation or test would change the decision?>

## Investigation history

### YYYY-MM-DD
Feedback: #12, #14
Investigated revision: <git rev-parse HEAD before changes>

Evidence: <period, relevant comparisons, limitations and optional query link>
Decision: <what changed or was proposed, deferred or rejected, and why>
Validation: <what was verified; next check and success criterion if pending>
```

Use one unindented `Feedback: #12, #14` line per entry, or `Feedback: none` for work without feedback. List only IDs actually assessed in that entry. A reference means **reviewed**, not resolved. Reuse IDs across topics or follow-ups. For an observation that raises two issues, record both or list the outstanding check under pending follow-up before counting it as reviewed.

The revision identifies the code examined, not the deployment or resulting commit. Note relevant local changes separately. Git owns implementation history; keep established system behavior in the relevant page under `docs/`.

## List unreviewed feedback

From the repository root, point DuckDB at a Parquet export from the same household database:

```sh
FEEDBACK_FILE=/absolute/path/to/feedback.parquet duckdb -no-agent -bail -json :memory: < analysis/unreviewed_feedback.sql
```

The query checks for `analysis/README.md` before comparing exported IDs with records in the working tree. A missing marker is an error: return to the repository root and retry. A valid first run with no records lists all exported IDs. An older snapshot without a feedback table exports an empty file. No results means no unmatched IDs in this export, not that every issue is resolved.
