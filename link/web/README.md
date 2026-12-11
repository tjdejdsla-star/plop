# plop web link

Open plop on any device's browser, with no app and no account. Same pairing and the same end-to-end
encryption as the phone app (../docs/PROTOCOL.md): Noise IK over the relay WebSocket.

How it works

* `index.html` + `app.js` is the shell. It keeps this browser's key in IndexedDB as a non-extractable
  WebCrypto X25519 key (older browsers: a random key kept the same way, using @noble/curves), pairs with
  the QR code text, and holds the encrypted tunnel to the Mac.
* The pairing data comes in the address fragment (`https://<this site>/#v=1&k=..`). Fragments are never
  sent to a server, and the shell removes it from the address and history at once.
* The Mac's own plop page runs in a full-size frame at `/_/`. `sw.js` (a service worker) hands every request
  from that frame to the shell, which sends it through the tunnel. Pictures, uploads, redirects and the
  live `/events` stream all work unchanged. Nothing is cached.
* The relay only sees sealed boxes. This site only serves static files and sees nothing either.
* Browsers can only reach the Mac through the relay (an https page cannot open `ws://` on the local network).

Trust: whoever controls this site's files could change the shell. Run your own copy if you prefer:
`npx wrangler deploy` (any static host works; `_headers` sets the security headers on Cloudflare).

Build: `npm install && ./build.sh` bundles @noble/curves, @noble/ciphers and @noble/hashes (MIT) into `dist/app.js`.
Their license texts are in `THIRD-PARTY-LICENSES.md`. `dist/` is committed so you can compare the scripts (`app.js`, `sw.js`),
byte for byte, with what a site serves and with your own build.
Test: `node tests/test-vectors.mjs ../tests/vectors.json` (byte-exact with the Python and Swift sides) and
`python3 tests/run_web.py` (fake plop + local relay + Mac link + headless Chromium, 19 checks; needs
`npm install` in `../relay`, Playwright for Node, and Python `cryptography`).
