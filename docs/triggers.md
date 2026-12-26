# User requests

A request can be active before it wins priority. Despite its name, `active_from` marks selection for execution, not the start of eligibility or confirmation of a physical effect. An expired request can still be the latest one on record.

A planning cycle must not expire requests that arrived after its snapshot: they have not yet competed for priority. Consider the [execution evidence](commands-and-automation.md) separately when interpreting a resident’s actions.
