# plop link

How a phone or a browser reaches the Mac that runs plop, with no account.
Everything is encrypted end to end between the two devices (Noise IK), so
nothing in between can read it.

| Folder | What it is |
| --- | --- |
| `docs/PROTOCOL.md` | The pairing and wire protocol |
| `relay/` | The relay, a Cloudflare Worker. It forwards sealed boxes, keeps push tokens, and holds results you chose to share as a link until they expire. Run your own with `npx wrangler deploy`. |
| `web/` | plop in any browser, no install: a static page that pairs from the QR code and tunnels to your Mac |
| `tests/` | End-to-end tests and the test vectors shared by the Python, Swift and JavaScript sides |

The Mac side lives in [`../server`](../server) (`link.py`, `linkcrypto.py`, `wsock.py`, `web/link.html`).

The public instances are `relay.sungdong.app` and `link.sungdong.app`. New QR codes carry the relay
address, so pointing plop at your own relay (`"link": {"relay": "..."}` in `data/config.json`) is enough.

## Tests

```sh
cd relay && npm install && cd ..
python3 tests/e2e.py                                   # relay + Mac side + a phone stand-in, 31 checks
cd web && npm install
node tests/test-vectors.mjs ../tests/vectors.json     # byte-exact with the other implementations
python3 tests/run_web.py                               # a real browser through the tunnel, 19 checks
```

Third-party code: `web/dist/app.js` includes @noble/curves, @noble/ciphers and @noble/hashes (MIT),
see `web/THIRD-PARTY-LICENSES.md`.
