# Remote Frontend

The remote frontend subscribes to Zigbee2MQTT actions independently of device state. The clients in `app/src/client/` handle the wire formats. The adapters in `app/src/frontends/remote/adapter/` map device IDs and button presses to triggers. `RemoteService` sends them to `TriggerClient`.

The remote adapter restricts `subscribe_actions()` to configured devices. The subscription skips `/set` topics and unrelated devices before decoding actions. Unknown button actions are ignored. Parse errors are logged and reception continues.

The bedframe remote does not request an action from Rusty Home. The [Hue device state adapter](device-state.md#bedframe-off) records Off presses instead. The trigger types remain readable for historical data.
