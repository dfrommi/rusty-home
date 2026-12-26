# Delivery guarantees

A slow exporter must not block control. Bounded queues trade completeness for isolation: a subscriber can miss a transition while others receive it. Reconciliation can restore current state, not transient events. Do not assume ordering across channels.

MQTT retained state can replay on reconnect; button presses during a clean-session outage are lost. An accepted publish can be queued in memory rather than broker-confirmed and may not survive restart.

With Mosquitto 2 and `mqtt5` 0.56, overlapping exact and wildcard subscriptions produced separate packets, each delivered to every matching callback. Subscription IDs distinguish these deliveries, but collisions and repeated retained replays can still produce duplicates.
