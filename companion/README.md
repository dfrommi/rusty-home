# Rusty Home companion

From `companion/`, run `pnpm install --frozen-lockfile` and `pnpm dev`.
The dev server simulates submissions. Open localhost for camera access; on an
iPhone use a trusted HTTPS origin. Add the page to the Home Screen for more space.

- **Wer liest ab?** The header shows the name returned by `GET /api/observations/user`. Change accounts through Cloudflare Access, not in the app.
- **Zähler:** Start the round and fit the meter inside the white brackets, with the LCD in the small box. The brackets turn green and follow the meter when the barcode is recognized. Tap the enlarged LCD to freeze it. Enter the current value without the M symbol, then save to advance. The camera stays open. Select a room directly to pin it, or turn the camera off to use only the keypad. All six radiator barcodes are built in. The camera requests the light and starts digit recognition automatically. A suggestion or previous value must be tapped to enter it, then saved explicitly.
- **Jahresabschluss:** At the start of a round the app checks `GET /api/observations/heating`. When prompted, enter the previous year’s stored value **with M**. After confirmation, enter the regular value **without M** for the same radiator. The closing reading alone does not complete the radiator. Reopen the round to refresh status after a conflicting submission from another device.

The browser keeps meter progress for the Berlin calendar day, previous values,
learned barcodes and preferences locally. Demo and production
use separate storage. Images stay on the phone. The production build posts one reading to `/api/observations` and expects a
204 response before counting it as saved. Rust derives the sender on every request. A `sender` field in the JSON is rejected.

Run `pnpm check`, `pnpm test` and `pnpm build`. With Chrome installed, `pnpm workflows`
tests the production UI with local API responses and camera access denied.

For the real API test, run `cargo test companion_browser -- --ignored` from the repository root.
It builds the production bundle and runs Chrome against the Rust observation service
on loopback with a temporary SQLite database. It does not start home automation.

## Scanner regression check

With Chrome and FFmpeg installed, run `pnpm replay ~/Downloads` against the
original `IMG_6290.MOV` through `IMG_6293.MOV`, plus `IMG_6295.MOV` and
`IMG_6296.MOV` (closer and more distant views). The script samples the
central crop at 5 fps and runs the browser detector in Chrome. The unlit kitchen
clip should identify the meter without confirming a value. Keep the recordings
outside the project; extracted frames are temporary.

## Deployment prerequisites

Protect the entire hostname with Cloudflare Access (no bypass) and enable Access
JWT validation for the companion application audience on the tunnel. Verify that
Cloudflare sets `Cf-Access-Authenticated-User-Email` to the authenticated email.
Rust trusts this header directly. Caddy forwards it unchanged on the companion
hostname and strips it on `smart.home.lan` and `api.fromminger.de`. Keep direct
access to the backend and the tunnel listener limited to trusted clients.

Add one entry per Google account to the backend `config.toml` (replace examples):

```toml
[[observation_users]]
email = "sabine@example.org"
name = "Sabine"

[[observation_users]]
email = "dennis@example.org"
name = "Dennis"
```

Mount `/opt/companion:/srv/companion:ro` in Caddy and route the hostname to
`http://caddy:81`. Coordinate the backend and frontend rollout; old clients send
`sender`. Verify `/api/observations/user` returns only the expected name through
Access and is denied on other ingress paths before recording readings.

```caddyfile
http://companion.fromminger.de:81 {
    @observations path /api/observations /api/observations/*
    handle @observations {
        reverse_proxy rusty-home:8080
    }
    @api path /api /api/*
    handle @api {
        respond 404
    }
    handle {
        root * /srv/companion
        header Cache-Control "no-cache"
        file_server
    }
}
```

Run `./deploy.sh` to build locally and publish to the SSH host `home`. This
only uploads static files; it does not configure Caddy or Cloudflare. Old
hashed assets stay on the server. Check existing API routes separately:
protecting the new hostname does not restrict other hostnames.
