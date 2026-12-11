# plop relay

Connects your phone to the Mac that runs plop when they are not on the same network.
Both ends encrypt everything with keys only they hold, so the relay cannot read what passes through
(see `../docs/PROTOCOL.md`).

## Run your own

You need a free Cloudflare account.

```sh
npm install
npx wrangler login
npx wrangler deploy
```

Then point plop at it in `data/config.json`:

```json
{ "link": { "relay": "https://plop-relay.<your-subdomain>.workers.dev" } }
```

New QR codes carry the relay address, so phones paired after the change use your relay.

### Notifications (optional)

Apple only delivers notifications signed with the key of the app's publisher. If you build and sign the
iPhone app yourself, add your own key:

```sh
npx wrangler secret put APNS_KEY       # contents of AuthKey_XXXXXXXXXX.p8
npx wrangler secret put APNS_KEY_ID
npx wrangler secret put APNS_TEAM_ID
npx wrangler secret put APNS_TOPIC     # your app's bundle id
```

Without these, `/v1/push/*` answers `501` and you can keep sending notifications through the default relay
(`"push_url"` in the same `link` block). Notification text is sealed on the Mac and opened on the phone,
so neither relay can read it.

## Cost

Idle connections use WebSocket hibernation, so a connected but quiet phone and Mac cost nothing.
Light personal use fits in the Workers free plan.

## Test locally

```sh
npx wrangler dev --port 8790
python3 ../tests/e2e.py
```
