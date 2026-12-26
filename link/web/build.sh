#!/bin/sh
# plop 웹 연결 묶기: src → dist (noble 세 라이브러리를 app.js 한 파일에, MIT 표시 유지)
set -e
cd "$(dirname "$0")"
mkdir -p dist
cp src/index.html src/sw.js src/manifest.webmanifest src/_headers dist/
cp icons/* dist/
npx esbuild src/app.js --bundle --format=iife --minify --target=es2020,safari15 --legal-comments=inline \
  --banner:js="/*! plop web link. Includes @noble/curves, @noble/ciphers, @noble/hashes - MIT License (c) Paul Miller (paulmillr.com) */" \
  --outfile=dist/app.js
ls -la dist
# plop 의 Chrome 확장도 같은 악수를 쓴다(windows/core/src/chrome)
npx esbuild src/noise.js --bundle --format=esm --minify --target=chrome120 --legal-comments=inline \
  --banner:js="/*! plop link. Includes @noble/curves, @noble/ciphers, @noble/hashes - MIT License (c) Paul Miller (paulmillr.com) */" \
  --outfile=../../windows/core/src/chrome/extension/noise.js
