# OpenEPaperLink

## Decision: deduplicate submissions, not deliveries

The first integration uses the same `UnobservableDeduplicated` classification as `PushNotify`. The resource plan selects one notification per logical display. The command carries the display ID, typed notification data and an optional requested check-in interval. The adapter selects the template for the hardware, fills in the values, renders the image and uploads it. Use a default screen when no notification applies; the resource plan owns validity.

Use the existing [command execution history](../commands-and-automation.md#state-classification-and-execution-guards). Skip an equal command if the latest successful dispatch for that display matches, including after a Rusty Home restart. Record success only when the gateway accepts the upload. A failed submission remains eligible for retry. Do not wait for radio delivery or report `Reflected` on HTTP success.

These displays are informational. We accept that a lost transfer, gateway restart or external change can leave stale content until the command changes. Changing only the interval can cause another submission but cannot force the tag to adopt it. No device-state feedback or separate delivery history is required initially.

## Vacation countdown

Rusty Home requires `[epaper].url` at startup. Set it in the running application's `config.toml` (not tracked by Git). Set the optional `NEXT_VACATION` environment variable (`YYYY-MM-DD`) on the `rusty-home` service in the private Docker Compose configuration. Recreate the container to change or remove it. Do not put the date in build inputs or deployment scripts. The rule logs the configured date on every evaluation, or reports that it is missing or invalid. Treat these logs as private.

```toml
[epaper]
url = "http://OpenEpaperLink-13B8"
```

`Display::Vacation` targets `00000272B8D43E11`. Its resource plan always includes the countdown rule. It counts remaining local calendar days, not elapsed 24-hour periods, and shows `Heute` on the configured date. A missing, invalid or past date makes the rule skip. Lower-priority rules can then run. If none applies, the global default selects a blank image. The countdown requests no special sleep interval (`ttl=0`). A new day changes the command, not necessarily the physical screen at midnight.

The [rule](../../app/src/automation/action/vacation_countdown.rs) supplies the day count. The [adapter](../../app/src/command/adapter/epaper/mod.rs) renders a [296 × 152 SVG](../../app/src/command/adapter/epaper/vacation-296x152.svg) with embedded Noto Sans Bold and quantizes to black, white and red. Template changes alone do not invalidate persisted command history.

## Tested hardware and firmware

Live tests on 25 December 2026 used `http://OpenEpaperLink-13B8`, a Yellow AP (ESP32-S3 with ESP32-C6 radio), and only tag `00000272B8D43E11` (M2 2.6", type `0x04`, 296 × 152, black/white/red, reported `ver` 40). Read `buildversion` and `sha` from `/sysinfo`; format `ap_version` as hexadecimal for the radio version. The web asset version is not the firmware version.

| Gateway build | C6 radio | Observed behavior for ordinary image uploads |
| --- | --- | --- |
| [2.85](https://github.com/OpenEPaperLink/OpenEPaperLink/tree/46c8b73fa0fd141e6a8a5652b1d855a2c1763924/ESP32_AP-Flasher/src) | `001F` | Two pending images queued and both transferred in order. |
| [3.04](https://github.com/OpenEPaperLink/OpenEPaperLink/tree/fa91c508ff58f546abe30f0d6177b197064523ac/ESP32_AP-Flasher/src) | `0025` | A new, different image replaced the queued image. Only the last transferred. |

The observations below apply to **3.04 / 0025**. Recheck queue replacement, cancellation, hash matching and timing after firmware changes. The tests did not isolate the effect of each processor's update.

## Upload and delivery

Use `POST /imgupload` with multipart fields `mac`, `dither=0`, `ttl` and `file` (baseline JPEG at the panel's native resolution). `Ok, saved` means accepted, not delivered. In external image mode (`contentMode=24`), `GET /get_db?mac=…` showed these stages:

1. **Accepted, not converted:** `nextupdate=0`, `pending=0` with an initially empty queue. The JPEG waits in gateway RAM. With the web UI closed, conversion can wait until the expected check-in is less than five minutes away. One upload waited about 92 seconds. There is no new gateway image hash yet.
2. **Queued:** `pending=1`. `GET /getdata?mac=…` returned the converted bytes. The database `hash` still described the previous transfer.
3. **Transfer completed:** `pending=0` with no other queued work. `hash`, `updatecount` and `updatelast` changed. This is radio feedback, not proof that the panel refreshed. `lastseen` records contact; `nextcheckin` is an estimate, not an acknowledgement.

`pending=0` alone cannot distinguish these stages. The following cases matter even when the gateway normally replaces queued images:

- **Reverting to the current screen:** With E displayed and C queued, submitting E again left C queued. The gateway rejects a duplicate of the current image before replacing queued work. `POST /tag_cmd` with `mac` and `cmd=clear` removed the queued image. This clears the tag's queue, not just one image. Only use it when the queue is known to belong to this integration.
- **Clearing too early:** The same clear command returned success before conversion, but the upload later entered the queue. Do not assume it cancels a JPEG still in RAM. Recheck after conversion if cancellation matters. The initial submission-only approach does not guarantee recovery from these cases.

Pinned source: [HTTP handlers](https://github.com/OpenEPaperLink/OpenEPaperLink/blob/fa91c508ff58f546abe30f0d6177b197064523ac/ESP32_AP-Flasher/src/web.cpp), [conversion and idle scheduling](https://github.com/OpenEPaperLink/OpenEPaperLink/blob/fa91c508ff58f546abe30f0d6177b197064523ac/ESP32_AP-Flasher/src/contentmanager.cpp), [queue replacement and transfer feedback](https://github.com/OpenEPaperLink/OpenEPaperLink/blob/fa91c508ff58f546abe30f0d6177b197064523ac/ESP32_AP-Flasher/src/newproto.cpp).

## Check-in timing

`ttl` is a protocol field, not a notification expiry time. It cannot wake a sleeping tag. The resident's battery budget is at most one check-in per minute on average over a day, preferably fewer.

- **Minutes:** The radio counts down while the image waits in the queue. With `ttl=2`, the next contact was 122 seconds after upload, 98 seconds after transfer completion.
- **Seconds:** Encode a positive delay as `0x8000 | seconds` (15-bit value). The delay survives queue time. For requests of 10, 30, 90 and 150 seconds, the next contact was respectively 19, 39, 98 and 158 seconds after transfer completion. Do not assume the same overhead on other tags. The firmware bypasses the normal minute-mode sleep cap and WebSocket override for this encoding.
- **Identical image:** Resubmitting H with 30 seconds instead of 150 changed the stored configuration but produced no transfer. The next contact still came after 158 seconds. The configured `timetolive` does not prove which delay the tag received.
- **Idle:** After the next contact, automatic idle scheduling resumed. The gateway had `maxsleep=10` minutes and `stopsleep=1`. A connected WebSocket client, including the web UI, can suppress extended sleep. Close the UI for timing tests and prefer HTTP for observations. No independent per-tag idle interval HTTP control was found in 3.04. A persistent per-tag policy would require further work; do not send artificial image changes to renew sleep.

## Future option: observable delivery

If recovery from stale screens becomes necessary, use [device state](../device-state.md) for gateway observations. Keep the protocol-specific association between submitted content and gateway fingerprints in the adapter, not in automation. Follow the [stateful adapter pattern](../acl.md). This is a proposal, not part of the initial command guard.

- Read the delivered `hash`, pending count and conversion status. For a queued ordinary image, compute the first eight bytes of MD5 over **the converted bytes from `/getdata`**, not the uploaded JPEG. The gateway reports these bytes in hex followed by eight zero bytes. For F, G and H the queued fingerprints matched the subsequent delivered hashes. With previews enabled, `/current/<mac>.raw` also matched the delivered content.
- Associate the fingerprint with the submitted content and physical display only when the correlation is clear. Retain the association across restarts if needed. Conversion may be delayed or the entire queued stage may pass between polls. A hash alone cannot reconstruct a notification. Treat missing or ambiguous associations as unknown, not as confirmation.
- Return `Reflected` for content only if the delivered fingerprint matches and no conflicting upload or transfer is outstanding. Suppress duplicate submissions while the same content awaits conversion or delivery without calling it reflected. Reconcile conflicting or failed work separately. The normal 30-second `NotReflected` guard is shorter than a typical sleep cycle.
- Evaluate scheduling separately. An image match says nothing about a requested check-in delay. Restart recovery and missed-stage handling have not been tested end to end.

## Reboot a tag that does not connect to the access point

The resident's `OpenEPaperlink.md` note records a reboot method but does not identify the tag model. The note says that a reversed battery briefly bridges two reset contacts.

**Do not use this method unless you have confirmed that the tag has this reset contact layout.** Reverse polarity can damage other hardware.

1. Open the battery cover and remove one battery.
2. Turn the battery over and briefly insert it partway. The note says partial insertion is usually enough to trigger the reset.
3. Reinstall the battery with the correct polarity and close the cover.
4. Check that the display shows the network information screen. Then check whether the tag connects to the access point.
