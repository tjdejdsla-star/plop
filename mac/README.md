# The Mac disk image

What a person downloads is `plop-<version>.dmg` with one app in it. Its window (`setup/`) puts plop on the Mac, helps with
the first settings and then becomes plop itself, or hands over to the Mac app on macOS 26 or later.

| File | What it is |
| --- | --- |
| `build.py` | Builds the programs for both kinds of Mac, then packs, signs and notarizes the disk image |
| `install.command` | Installs plop, moves to a new version and goes back to the one before (`undo`). The window and the updater both call it. |
| `uninstall.command` | Removes plop. Keeps the data and the keys unless told otherwise. |
| `setup/` | The window, in Swift. The pages in it are `../server/web/welcome`. |
| `release.json` | The version number and what is new in it |
| `dmg.py`, `cask.py` | The look of the disk image, and the Homebrew file |

## Build

```sh
python3 mac/build.py parts out/parts                    # the programs. About forty minutes the first time
python3 mac/build.py pack out/parts --out out/dist      # the disk image, signed for this Mac only
python3 mac/build.py pack out/parts --out out/dist --mac-app <plop.app> --notarize   # the one to publish
```

`.github/workflows/mac-install.yml` does the first two for every pull request and tries the disk image on clean Macs: a
first install, coming from the published version, going back, a new version that doesn't start, and removal.
`release-check.yml` does the same with the signed disk image in a draft release, and also lets plop update itself.

## On the Mac

Everything is in `~/Library/Application Support/plop`: `plop.app` (the program), `app/` (the version and the two scripts),
`plop.db` and the other data, and `updates/before` (the version to go back to). launchd keeps `app.plop.server` running.

plop 1.18.0 and earlier kept their data in `data/`. The new version copies from it with `plop import` and never changes
it, so going back finds everything as it was. Keys are the exception: only the older plop can read the ones it stored, so
the new one asks for them again.

## Updates

plop looks at the releases of this repository once a day. It takes a disk image only when its checksum matches, macOS
accepts the notarization and the same team signed it (`../windows/core/src/update/mac.rs`). Then it runs the
`install.command` inside. If the new version doesn't start, the one before comes back by itself.
