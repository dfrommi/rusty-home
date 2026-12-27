# Commands and automation

A rule winning priority expresses intent, not delivery. A higher-priority request still blocks lower priorities if the effect is already visible or a duplicate is suppressed. Treat rule order as a policy decision, especially around resident overrides and safety blocks.

A shared rule can win for one radiator but not another. Persisted commands cannot reconstruct wins that never required dispatch. In particular, a radiator decision is a request before the ventilation rule runs, not evidence that the valve opened.

## State classification and execution guards

A successful dispatch does not prove physical effect. Prefer device feedback where available. For unobservable effects, decide whether repetition is useful or harmful. For example, an accepted [display upload](hardware/openepaperlink.md) should not be repeated on every evaluation while a tag sleeps.

The last successful submission per target is a duplicate guard, not an expendable cache. Eviction or incompatible changes to stored command JSON or target IDs can cause repeats. Dispatch and persistence are not atomic, so a crash can still cause a duplicate. A timeout does not establish that retrying is safe.
