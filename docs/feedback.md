# Resident feedback

A report records a resident’s perception, not a sensor event. Interpret “10 minutes ago” relative to server receipt, allowing for rounding and submission delay. Retries can duplicate a report. A sender label is self-reported, not a verified identity.

The old feedback endpoint is retired. Historical reports remain in `feedback` and are not copied into `manual_observation`. Restrict access to the observation API; it does not authenticate the sender label.
