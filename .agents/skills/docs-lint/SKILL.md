---
name: docs-lint
description: Health-check and maintain project documentation in docs, AGENTS.md, and GLOSSARY.md, including links and source drift; not for general code lint or wiki ingestion.
disable-model-invocation: true
---

# Documentation Lint

Audit project knowledge without changing files. Report verified problems, distinguish facts from inferences, then apply only approved fixes.

## Scope and authority

Use the repository root as `<repo-root>` and include:

- `<repo-root>/docs/**`
- `<repo-root>/AGENTS.md`
- `<repo-root>/GLOSSARY.md`
- Source files and symbols explicitly referenced by those documents

Inspect the exact source files and symbols that support referenced claims. Do not turn this into a general code or documentation-coverage audit.

Apply this authority model:

- `AGENTS.md` owns agent workflow, commands, repository conventions, and code style.
- `docs/index.md` owns documentation-maintenance rules and the topic map.
- Topic pages own durable constraints, intent, rationale and observations.
- `GLOSSARY.md` owns canonical domain terminology.
- Current source is evidence of current implementation behavior.
- A confirmed hardware observation is a separate fact from implementation behavior. Report any conflict without choosing a winner.

Treat proposals, retained history, and dated observations as non-current unless the text says otherwise.

## 1. Build the documentation map

Read these files first, in order:

1. `<repo-root>/AGENTS.md`
2. `<repo-root>/docs/index.md`
3. `<repo-root>/GLOSSARY.md`

Enumerate all Markdown files under `docs/`, then read every page. Track:

- Pages listed in the index and pages present on disk
- Markdown links and their destinations
- Explicit repository paths in code spans
- Named source symbols and behavior claims tied to them
- Repeated claims across topic pages, `AGENTS.md`, and the glossary
- Current, observed, historical, and proposed labels

Use focused commands rather than verbose output. For example:

```bash
fd -e md . '<repo-root>/docs' | sort
rg -n '\]\([^)]*\)' '<repo-root>/docs' '<repo-root>/AGENTS.md' '<repo-root>/GLOSSARY.md'
```

**Done when:** every in-scope page is read and all links, paths, symbols, and cross-resource claims are inventoried.

## 2. Run mechanical checks first

Apply the cheapest deterministic checks before semantic review:

- **Broken links:** a local Markdown target is absent or points to the wrong path.
- **Index drift:** a topic page (excluding discussion transcripts) is absent from `docs/index.md`, or an index entry has no page.
- **Reachability:** a topic page is unindexed and has no inbound link from another in-scope documentation page. Index membership alone makes a page reachable.
- **Broken source paths:** an explicit repository path in prose does not exist.
- **Broken symbol references:** a documented symbol is absent from its stated source path. If no path is stated, search the relevant project scope before reporting it.
- **Heading and link ambiguity:** duplicate headings or imprecise anchors make links ambiguous.

Check relative Markdown targets after accounting for fragments, spaces, and generated anchors. Verify code-span paths relative to `<repo-root>` unless the surrounding text clearly defines another base.

Do not require YAML frontmatter, tags, a Sources section, a naming convention, or a page log unless the project documentation already defines that requirement.

**Done when:** every mechanical candidate is either backed by an exact failing reference or discarded with a reason.

## 3. Run a targeted content review

Collect candidates before classifying them. Look for:

- **Authority conflicts:** the same instruction or convention appears in multiple owners with different meanings.
- **Terminology conflicts:** project terms contradict `GLOSSARY.md` or use an explicitly avoided alias without explanation.
- **Duplicated guidance:** detailed commands, workflow, or conventions are copied instead of pointed to their authoritative owner.
- **Documented source drift:** a current-behavior claim conflicts with the implementation at a referenced path or symbol.
- **Contradictions:** two in-scope pages make incompatible current claims.
- **Unclear fact status:** an observation, proposal, or old implementation is presented as current behavior.
- **Oversized pages:** a page exceeds about 2,000 words or covers multiple distinct topics that users need independently. Treat size as a warning, not a failure.
- **Thin pages:** a page contains only a few lines or lacks enough durable knowledge to distinguish it from a nearby topic. Treat this as a warning and inspect related pages before suggesting a merge.
- **Low-value additions:** apply the inclusion test in `docs/index.md`. Flag implementation summaries, task records and links to investigations. Recommend removing redundant text while preserving unique constraints.

For each semantic candidate, attempt to refute it:

1. Check the relevant document's authority and surrounding qualifiers.
2. Check related pages and glossary language.
3. Inspect the exact source path or symbol named by the claim.
4. Check whether the statements describe different states, dates, layers, or conditions.
5. Keep the finding only if the conflict survives those checks.

State confidence separately from severity:

- `High` — concrete references prove the finding.
- `Medium` — evidence strongly supports the finding, but intent or conditions remain uncertain.
- `Low` — plausible concern that needs user or runtime evidence.

Never infer a semantic fix from code when the conflict involves dated device observations, external behavior, proposals, or rejected approaches. Report the separate facts and ask the user to resolve them.

**Done when:** every retained semantic finding has quoted evidence, affected locations, an attempted refutation, and a confidence level.

## 4. Report findings

Use this fixed report structure:

```markdown
## Documentation Health Report

### Issues (should fix)
- `I01` [Confidence: High] Broken link in docs/example.md: `missing.md`

### Warnings (review needed)
- `W01` [Confidence: Medium] Potential source drift in docs/example.md: the page says X; `app/src/example.rs` currently does Y.
  - Evidence: “quoted claim”; source: `symbol_name`
  - Refutation check: <why this is not merely another state or condition>

### Suggestions (optional improvements)
- `S01` [Confidence: Low] Split docs/example.md into separate runtime and hardware topics.

### Summary
- Issues: N
- Warnings: N
- Suggestions: N
```

Assign each finding a stable local ID: `I01`, `W01`, or `S01`. Continue the sequence independently for Issues, Warnings, and Suggestions. Keep IDs attached to the same root finding throughout the report and the follow-up conversation. Re-number only if a later audit produces a new report; do not use line numbers as identity.

Classify by impact, not confidence. Use Issues for deterministic failures and high-impact current conflicts; Warnings for likely drift and review questions; Suggestions for optional cleanup. Keep confidence as an independent label.

Name every affected file. Give enough evidence to verify the finding without repeating the whole page. Group duplicate manifestations of one root cause into one finding. If a check finds nothing, report `None` under that section.

Do not write a lint log or report file unless the user explicitly asks for one.

Stop after the report and ask which findings to fix. Require references by finding ID, such as `Fix I01 and W02; defer S01`. Present a compact proposed edit list for approval, also keyed by ID.

**Done when:** the user has a complete, de-duplicated report with severity, confidence, locations, evidence, and proposed action.

## 5. Apply approved fixes

Apply only the approved findings. Before each content edit, resolve who owns the fact and which resource is authoritative.

- Mechanical link, path, and index fixes may be applied exactly as approved.
- Move repeated guidance to its authoritative owner and add a pointer from the secondary location.
- Update current behavior only when the evidence supports it.
- Preserve dated observations, rejected options, and proposals with explicit status.
- Escalate a semantic conflict when its resolution changes product behavior or interpretation.
- Ask before merging, deleting, or moving a page.

After the edits, re-run the affected mechanical checks and inspect every changed document for broken links and accidental duplication. Follow `<repo-root>/AGENTS.md` for project verification commands when a fix also changes code or other executable project material.

**Done when:** approved findings are fixed, semantic conflicts are resolved or explicitly deferred, and the changed references pass the focused checks.
