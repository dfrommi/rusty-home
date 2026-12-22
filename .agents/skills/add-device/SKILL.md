---
name: add-device
description: >-
  Use when adding a device to the smart home, or integrating a previously unused
  measurement or control of an existing device. Covers the state path and optional
  control, automation, and HomeKit exposure. Not for standalone calculation or rule
  tuning, incident investigation, or hardware setup without application integration.
---

# Add a Device

Own the integration from external input to home state and, when requested, from user or automation intent to device control. Follow this workflow directly; consult project documents.



## 1. Establish scope

Read the `<repo-root>/docs/index.md` and inspect the nearest existing integration. Use supplied context and current source before asking questions.

If device IDs, capabilities or payload fields are missing, load `inspect-device-integrations` before asking for protocol evidence.

Confirm the remaining human decisions and device facts:

- Device purpose, room or zone, backend, physical identifiers, and supplied protocol evidence.
- Measurements to collect, their units and timestamp source, and what home state should use them.
- Whether to expose measurements in HomeKit, control the device, or both.
- For control: requested effects, user controls, automation behavior, overrides, and expected feedback or lack of feedback.

Present a small integration map: for each requested measurement or control, identify the existing path to reuse, the extensions needed, and any unresolved facts. Confirm new logical names with the user. Keep measurement-source and command-target IDs separate in the map.

If required protocol evidence is missing, ask for payloads or device documentation. Surface source/document conflicts and correctness concerns before proceeding. Agree explicit deferrals rather than filling gaps with assumptions; keep deferred aspects out of implementation.

**Done when:** the user has confirmed scope and names, every requested aspect has a reuse/extend/defer decision, and required device facts are known or explicitly deferred.

## 2. Agree the state slice

Read `<repo-root>/docs/device-state.md` and `<repo-root>/docs/home-state.md`. Follow their links only for the affected topic: core history semantics, macros, physics, heating, or a hardware-specific constraint.

Trace each measurement through adapter parsing, availability, persistence and reconstruction, home-state mapping or calculation, and its requested consumers. Reuse existing measurement and home-state types where they fit; end-to-end integration does not require new code in every layer.

For read-only HomeKit exposure, read `<repo-root>/docs/homekit.md` and confirm the service, characteristics, and display name. Keep writable controls in the control slice.

Present the smallest file-level plan and tests for the intended behavior. Resolve missing-data behavior, calculation assumptions, and any effect of replacing an existing sensor. Put a necessary non-trivial refactoring in its own reviewed slice before the integration.

**Done when:** the user approves the state plan and test intent, or explicitly confirms that no state changes are required.

## 3. Implement and verify state

Implement only the approved state slice using current source and the topic-page conventions. Cover adapter wiring, storage conversions, derived-state dispatch, and requested read-only exposure wherever the plan requires changes.

Test new parsing or calculation behavior with representative data, including missing or invalid inputs where relevant. Verify unchanged readings preserve state-duration semantics while availability remains a separate receipt signal. Use focused tests first, then run the project checks required by `<repo-root>/AGENTS.md`.

Report what the tests establish and what still needs deployment or device evidence. Request review of this slice before changing the control path.

**Done when:** the approved observation path is wired, checks pass, and the user accepts the state slice. For a confirmed no-change state path, proceed without implementation.

## 4. Agree the control slice, if requested

Read `<repo-root>/docs/commands-and-automation.md`. For a user-trigger source, read `<repo-root>/docs/triggers.md`; for HomeKit exposure, also read `<repo-root>/docs/homekit.md`. For heating, read `<repo-root>/docs/heating-control.md` before designing the command or rule.

Trace the requested effect through:

- Existing or extended command behavior and target, backend capability, physical route, and confirmed payload.
- Received feedback and command-state classification, or the intended repeat policy for an unobservable action.
- Existing or extended automation rule and its resource plan, if automation is requested.
- User-trigger creation and downstream handling, plus writable HomeKit exposure if requested.

Confirm the resource target and exact priority position for each resource-plan change. Explain which overrides or competing rules can win. Resolve rule thresholds, time windows, hysteresis, missing feedback, and any momentary-control reset behavior before coding.

Present the smallest file-level plan and tests. Reuse existing commands and rules rather than creating one per physical device. Leave unrequested automation and HomeKit out of scope.

**Done when:** the user approves the complete control plan, including payloads, feedback policy, and any changed automation priority. Skip this step and the next when control was not requested.

## 5. Implement and verify control

Implement only the approved control slice. Keep routing exhaustive and connect each requested user trigger to its downstream effect.

Test command translation, reflection or unobservable-action behavior, and rule decisions where new behavior is introduced. Cover the relevant override, boundary, and missing-feedback scenarios; skip tests for plain delegation. Use focused tests first, then the project checks.

For live verification, agree the deployment and device action with the user before sending commands. Distinguish successful backend dispatch from observed physical effect. If live evidence is unavailable, list the exact remaining checks instead of claiming the device works.

**Done when:** the approved control and feedback paths are wired, checks pass, and the user accepts the control slice with any live-verification limits stated.

## 6. Close the integration

Follow the documentation rules in `<repo-root>/docs/index.md`. Review new or changed project facts, constraints, and device observations; update their authoritative topic pages and the index, or report why no documentation update is needed.

Summarize the completed state and control paths, HomeKit exposure, test results, and deferred work. Separate implemented behavior from behavior verified on the device.

**Done when:** documentation is accounted for and the handoff names every requested aspect as complete or explicitly deferred, with its verification status.
