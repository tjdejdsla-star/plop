# plop link protocol, version 1

plop link connects a phone (or any client) to the Mac that runs plop, with no account and no login.
It follows the same idea as Paseo and Orca: the QR code is the trust anchor, everything is end-to-end
encrypted, and the relay in the middle only moves sealed boxes.

There are three ways to reach the Mac. All three carry exactly the same bytes.

| Path | How | When |
|---|---|---|
| Direct (same Wi-Fi) | `ws://<mac-ip>:47821/v1/direct`, found by Bonjour `_plop._tcp` or the `l=` hints in the QR | At home, fastest |
| Tailscale | Same as direct, using the Mac's Tailscale address (`100.64.0.0/10`, included in the hints) | Advanced users who already run Tailscale |
| Relay | Phone: `wss://<relay>/v1/client/<room>`; Mac: `wss://<relay>/v1/host/<room>` | Everywhere else |

Plain `ws://` on the local network is fine: the Noise layer below authenticates and encrypts every message.

## 1. Keys

* **Mac static key** `S_mac`: X25519, made once, stored in `data/link/keys.json` (mode 600).
* **Room token** `host_token`: 32 random bytes, stored with the key. The relay room name is
  `room = base32_lower(SHA-256("plop-room/1" || host_token))[:26]`.
  Only the holder of `host_token` can take the Mac seat in that room. The relay checks this by hashing,
  so it stores nothing.
* **Phone static key** `S_phone`: X25519, made once on the phone and kept in its keychain.
* **Device id** = `base64url(SHA-256("plop-device/1" || S_phone.pub))[:12]`.

## 2. Pairing (QR)

The Mac shows a QR code that is valid for 10 minutes and can be used once:

```
plop://pair#v=1&k=<S_mac.pub b64url>&r=<room>&t=<pair token b64url>&u=<relay url>&n=<mac name>&l=<ip:port,...>
```

Everything is in the URL fragment, so even if the link is opened in a browser it is never sent to a server.
Treat the QR like a password: anyone who scans it within those 10 minutes can add a device.
The Mac lists every paired device and can remove any of them at once.

## 3. Handshake

`Noise_IK_25519_ChaChaPoly_SHA256`, prologue `plop-link/1`, exactly as in the
[Noise specification](https://noiseprotocol.org/noise.html). The phone is the initiator and already knows `S_mac.pub`.

```
<- s
...
-> e, es, s, ss     payload: {"v":1, "name", "kind", "app", "lang", "pair"?}
<- e, ee, se        payload: {"v":1, "ok":true, "device", "mac", "ver", "via", "lan":[...], "push":bool, "relay"}
                          or {"v":1, "ok":false, "why":"unknown-device" | "pair-expired" | "too-many-devices"}
```

* `pair` is sent only the first time (the `t=` value from the QR).
* `relay` in the reply is the relay the Mac uses now. If it differs from the one saved on the phone, the phone
  replaces it, so moving to another relay does not need a new pairing.
* The Mac accepts the phone if its static key is in the device list, or if `pair` matches a live pairing token.
* Every connection uses fresh ephemeral keys, so recorded traffic cannot be decrypted later even if a static key leaks.
* `tests/vectors.json` has fixed-key test vectors. The Python implementation was checked against the
  independent `noiseprotocol` package, and the Swift client against those vectors.

After the handshake, each WebSocket binary message is one Noise transport message
(ChaCha20-Poly1305, 64-bit counter nonce, empty associated data). A message that fails to decrypt,
arrives twice or arrives out of order closes the connection. A transport message is at most 65,535 bytes.

## 4. Messages inside the tunnel

The first byte of every decrypted message says what it is.

* `0x01` + UTF-8 JSON: control
* `0x02` + request id (uint32, big-endian) + raw bytes: body data

Requests are plain HTTP requests to the plop server, carried over the tunnel:

| From | Message | Meaning |
|---|---|---|
| phone | `{"t":"req","id":n,"m":"POST","p":"/capture","h":{...},"len":1234}` then `0x02` chunks until `len` bytes | Start a request |
| mac | `{"t":"head","id":n,"s":200,"h":{...}}` | Response status and headers |
| mac | `0x02` chunks (max 60,000 bytes each) | Response body, streamed (Server-Sent Events work) |
| mac | `{"t":"end","id":n}` or `{"t":"err","id":n,"msg":"..."}` | Done |
| phone | `{"t":"cancel","id":n}` | Stop a request |
| phone | `{"t":"ping"}` -> mac `{"t":"pong"}` | Keep-alive |
| phone | `{"t":"push","push_id":"...","key":"<32 bytes b64url>","url"?}` -> `{"t":"push_ok"}` | Turn on notifications |
| phone | `{"t":"push_off"}` | Turn off notifications |
| mac | `{"t":"bye","why":"forgotten"}` | This device was removed |

On the Mac, a tunnelled request is passed to `127.0.0.1` with `X-Forwarded-For: plop-link`, so plop treats it as
an outside request (`/internal` stays closed), plus a per-process secret header that tells plop the request
came through an authenticated device.

## 5. Relay

The relay is a Cloudflare Worker with one Durable Object per room (`relay/`). Anyone can deploy their own copy.

* Mac: `GET /v1/host/<room>` with `Authorization: Bearer <host_token b64url>`. A second Mac connection with the
  same token replaces the first (close code `4001`).
* Phone: `GET /v1/client/<room>`. If no Mac is connected the socket closes with `4004 mac-offline`.
* Between relay and Mac, each frame is `type (1 byte) || client id (uint32 BE) || payload`, with
  type `1` open, `2` data, `3` close. Between relay and phone, frames are the bare payload.
* Text frame `ping` is answered with `pong` without waking the Durable Object (WebSocket hibernation),
  so idle connections cost nothing.
* Limits: 70,000 bytes per frame, 16 phones per room.

What the relay can see: IP addresses, timing, sizes, room names and the public handshake bytes.
What it cannot see: anything inside the tunnel, the device keys, or notification text.

## 6. Notifications

Apple only accepts pushes signed with the app publisher's key, so the official relay also forwards notifications.
The text is sealed on the Mac and opened on the phone.

1. The phone registers its APNs token: `POST /v1/push/register {"token","env"}` -> `{"push_id","secret"}`.
   No account. `secret` is needed to change (`/v1/push/update`) or delete (`/v1/push/forget`) the entry.
2. The phone makes a random 32-byte note key and sends `{"t":"push","push_id","key"}` to the Mac through the tunnel.
3. The Mac sends `POST /v1/push/send {"push_id","c","kind","level","thread","collapse","badge"}` where
   `c = base64url(nonce12 || ChaCha20-Poly1305(note key, nonce, JSON {"title","body","data"?}, ad="plop-push/1"))`.
4. The relay sends Apple a generic alert (`loc-key` `PLOP_PUSH_BODY`, `mutable-content: 1`) with `c` attached.
   The app's Notification Service Extension opens `c` and shows the real title and text.
   If it cannot, the phone shows the generic localized text.

The relay rate-limits each `push_id` to 120 notifications an hour and deletes entries that Apple reports as gone.
A self-hosted relay without Apple keys answers `501` on `/v1/push/*`; the Mac can keep using the default relay
for notifications only (`link.push_url`).
