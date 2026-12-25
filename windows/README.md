# plop for Windows

plop that runs on a Windows PC by itself, with no Mac involved. It takes a line, hands the work to the AI
programs already installed on this PC (Claude Code, Codex, Antigravity, local models) and brings back the
result. Written in Rust, one program, no Python and no Node.

It is a second engine under the same screens. The pages, the instructions for the AI and the translations are
the ones in [`../server`](../server), packed into the program when it is built. What it can do so far answers at the
same addresses and keeps the same database tables as on the Mac, so that the browser and the iPhone app can meet
either one.

| Folder | What it is |
| --- | --- |
| `core/` | The part that stays on: the local server, the store, the work. It also runs on Linux, which is where most of it is written and tested. |
| `core/src/<name>/` | One feature, one folder (or one file). `core/src/pieces.rs` is the list of them. |
| `core/src/os/` | Everything that touches Windows: processes, the recycle bin, stored keys, the terminal. Nothing else in `core/` knows which system it is on. |
| `core/build/` | What is different on Windows when the shared pages are packed: "Mac" becomes "PC", and what only a Mac has is left out |
| `app/` | The window (WebView2), the tray icon, notices with buttons, and the shortcut that opens the one-line box |
| `hwp/` | A small program of its own that draws Hangul documents (hwp, hwpx) with [rhwp](https://crates.io/crates/rhwp) |
| `listen/` | A small Swift program that writes down what is said in a recording (macOS 26 or later). Windows has none. |
| `places/` | A small Swift program that asks Apple's maps for the address of a place and a picture of the map, and looks for text and people in photos. Windows has none. |
| `installer/` | The installer (`plop.nsi`) and the scripts that install it on a clean Windows, use it and measure it |
| `check/` | Presses every button and uses every function the way a person would, and keeps a record of what worked |
| `규칙.md` | The rules every change here follows. Read it before you change anything. |

## Run it

You need [Rust](https://rustup.rs). On Windows, take the MSVC build tools it offers.

```sh
cd windows
cargo run -p plop-app                                  # Windows: the real thing, with its window
cargo run -p plop-core                                 # anywhere: without a window, http://127.0.0.1:8787
```

Give a second one its own place, so that it never touches the plop you use:

```sh
PLOP_DATA=/tmp/plop/data PLOP_WORK_DIR=/tmp/plop/work PLOP_SERVER_PORT=8790 cargo run -p plop-core
```

| What | Where, once installed |
| --- | --- |
| The program | `%LOCALAPPDATA%\Programs\plop` |
| Tasks, notes, settings (`config.json`), backups, `plop.log` | `%LOCALAPPDATA%\plop\data` |
| The projects it works in | `%USERPROFILE%\plop` |
| Keys you lend it | Windows Credential Manager, never a file |

The server listens on 127.0.0.1 only. A phone reaches it through the encrypted link described in
[`../link`](../link).

## More than one computer

A phone connects to each computer on its own. `GET /health` tells it which one it reached: `computer` has the name, `os`
(`mac`, `windows`, `linux`) and `can`, so an app hides what that computer cannot do.

Two computers can also be joined. `POST /peers {"qr"}` takes the text of the QR code on the other one's connection screen
and goes through the same encrypted link a phone uses: the local network first, then the relay. After that `GET /peers/all`
shows what waits on every computer in one list, and `POST /capture` with `"mac": "<name>"` hands a new task to that one.
The other computer lists this one among its devices and can cut it off there. A task cannot join computers or send work
to one; only a person can. Without a joined computer nothing is sent anywhere.

### Use the plop at home from another PC

A PC at school or at work can show the plop of the computer at home, a Mac or a PC, instead of working by itself. On the
computer at home, Settings › PC › Devices › "Use this PC from another computer" copies an address that works once and for a
day. Pasted on the other PC (Settings › PC › Devices, or the first question of the guide), it joins the two, and that
computer's plop opens in the window as it is there: its threads, its AI, its files. Everything runs at home; the PC you
sit at keeps nothing but the key to the link.

`core/src/peers/screen.rs` serves that page from an address of its own on 127.0.0.1, so that the two plops never share a
cookie or a stored setting, and `core/src/link/pipe.rs` carries many requests at once over the one encrypted link. The
terminal is the only part of the window that does not pass through it.

## This PC's screen on a phone

A connected phone can see this PC's screen and use its mouse and keyboard. It is off until someone turns it on in
Settings › PC › Devices, which also shows the eight digits the phone asks for. `core/src/desk` is a small screen server
(RFB 3.8) inside plop. It opens no port: `core/src/macview` carries its bytes over the encrypted link, the same way it
carries them from macOS Screen Sharing, so the iPhone app and the page in `../server/web/macview` work with either.
Phones that come through the relay need a second switch, and each phone can be turned off by itself.

While someone watches, a small sign with a "Stop" button stays above the taskbar (`app/src/app/mark.rs`). Only what
changed is copied and sent; when nobody watches, nothing runs. Windows does not let an ordinary program see or press the
lock screen, a permission window (UAC) or a window that runs as administrator: the phone gets a card that says so for
the first two, and clicks on the third do nothing.

`cargo test -p plop-core -- --ignored --test-threads 1 desk::real` tries it on the real desktop, and takes over the
mouse while it does. `.github/workflows/screen.yml` does that and then the whole way with the real window.

## Move from the older plop

The older plop is the Python server in [`../server`](../server). Its data folder holds `plop.db`.

```sh
PLOP_DATA=<new folder> cargo run -p plop-core -- import <old data folder> --dry-run   # what would come over
PLOP_DATA=<new folder> cargo run -p plop-core -- import <old data folder>             # doing it again gives the same
PLOP_DATA=<new folder> cargo run -p plop-core -- import <old data folder> --phones    # after the old plop is closed
```

The old folder is only read, also while the old plop runs. What was running comes over stopped with a "Try again" button,
and schedules, add-ons and watching come over switched off, so nothing happens twice. Results stay where they are. Keys
are not moved: the report names each one to enter again. If something changed in the new plop since the last time, it
stops and says so; `--over` goes on and keeps the current records in `backups`. Phones are a separate step because two
plops with the same key push each other off the relay. An app calls the same thing at `POST /internal/moving`
(`{"from", "dry", "work", "over"}`) and `POST /internal/moving/phones`, only from this computer. While the new plop is
answering or working it refuses (409), because an answer that arrives later would land on an old record.

## Hangul documents

```sh
cd hwp && cargo build --release                        # about ten minutes the first time
PLOP_HWP=$PWD/target/release/plop-hwp cargo run --manifest-path ../Cargo.toml -p plop-core
```

`core/src/result/hwp.rs` starts it for one document at a time and gives it ninety seconds. Documents come from strangers;
if one makes it crash or hang, plop goes on and offers the download. The installer puts it next to `plop.exe`. Without it
everything else works, and no preview is offered.

## Recordings

```sh
swiftc -O listen/main.swift -o target/release/plop-listen   # a Mac with macOS 26 or later
```

`core/src/listen.rs` runs it when it sits next to `plop-core` (or where `PLOP_LISTEN` points) and gives the words to the
AI. The sound stays on the Mac. Without it a recording is handed over as it is.

## Places

```sh
swiftc -O -suppress-warnings places/main.swift -o target/release/plop-places   # a Mac
```

`core/src/rich/spot.rs` runs it when it sits next to `plop-core` (or where `PLOP_PLACES` points) for an answer with places
in it. The names of the places go to Apple; the photos are looked at on the Mac. Without it the cards have photos and links
that open the place in a map.

## Reading the status elsewhere

`GET /status.txt` tells in plain words what is running, waiting and done. The same text is kept in the work folder
(`status_file`, by default `플롭-현황.md`), so another AI can read it without opening plop; `feedback_file` gathers what was
said about plop itself. Empty either name to stop it. A copy started with `PLOP_DATA` writes neither.

## The progress shown on a locked iPhone

Ordinary notifications go through the relay, sealed. The progress in the Dynamic Island (a Live Activity) cannot be sealed,
and Apple takes it only from the publisher of the app. If you build and sign the iPhone app yourself, put your key at
`secrets/AuthKey_<id>.p8` in the data folder and say `"apns": {"team_id": "…", "topic": "<bundle id>"}` in `config.json`;
`core/src/push/live.rs` then sends straight to Apple. Without a key the app takes the progress down when it goes to the
background.

## Putting in a new build

`POST /worker {"action":"restart"}` (macOS and Linux): nothing new begins, the running jobs and answers are finished, and
then the program starts over in the same process.

## Test

```sh
cargo test --workspace                                 # everything; `-p plop-core threads` for one feature
cargo clippy --workspace --all-targets
cargo fmt --all
cargo check -p plop-core --target x86_64-pc-windows-gnu    # from Linux: does it still build for Windows?
```

Python has to be on `PATH`: the tests talk to stand-ins for the AI programs, the ones in `../server/tests` and
`core/src/engines/fakes`. No test uses a real account, your own data folder or the internet.

GitHub Actions (`.github/workflows/windows.yml`) does the rest on real Windows machines:

| Job | What it does |
| --- | --- |
| `test` | All tests, and a permission notice whose button is pressed |
| `build` | Makes the installer and asks Microsoft Defender about it |
| `realai` | Installs the real Claude Code and Codex and works through them, with a stand-in for the model |
| `install` | Installs it, opens it, measures it, takes pictures and removes it, on Windows 11 and on Windows Server |
| `press` | Presses every button of the installed plop (`check/`), three rounds, each on a fresh Windows 11 |

### Pressing every button

```sh
npm install --prefix /tmp/tool playwright && export PW=/tmp/tool/node_modules/playwright
node check/run.mjs --plop target/debug/plop-core --area home --rounds 3    # from Linux; without --area, every screen
node check/table.mjs /tmp/plop-check                                       # the rounds as one table
```

Each file in `check/areas/` is one screen. It starts a plop with an empty store and a stand-in for the AI (`check/acted.py`),
presses things with a real mouse and looks at both the screen and the server for what should have happened. An error on the
page or a failed request during a check makes it a failure, whatever the screen shows. `check/seen.js` writes down every
button that was visible, so that one nobody pressed is found too. On Windows the same files drive the window of the installed
plop: `check/run.ps1` installs it first, so run that only on a machine made for testing. `--part 2/3` gives one of three
machines its share of the screens.

What is around the window is pressed by `check/shell.ps1`, which only runs on Windows: the pages of the installer, the tray, the
notices, the one-line window, the terminal command, updating and removing. Its files are in `check/shell/`, numbered in the
order they run. They leave the same kind of ledger, so `table.mjs` puts everything into one table.

```powershell
check\shell.ps1 -Setup installer\plop-1.22.0-setup.exe -Area line -Out C:\temp\press    # without -Area, everything
```

## Make the installer

You need [NSIS](https://nsis.sourceforge.io) (`choco install nsis`).

```powershell
cargo build --release -p plop-app -p plop-core --bin plop --bin plop-cli
cargo build --release --manifest-path hwp\Cargo.toml
makensis /V2 /DVERSION=1.22.0 /DEXE=..\target\release\plop.exe /DCLI=..\target\release\plop-cli.exe /DHWP=..\hwp\target\release\plop-hwp.exe /DOUT=plop-1.22.0-setup.exe installer\plop.nsi
```

The version is the one in `Cargo.toml`. The result is `installer\plop-1.22.0-setup.exe`. It installs for the
current user without an administrator, and `/S` installs without asking anything. `installer\check.ps1` tries
all of it, but it removes the plop that is installed, so run it only on a machine or account made for testing.

## Add a feature

1. Make `core/src/<name>/mod.rs` and say in its first line what it does.
2. At the top of its code, say what it brings: its addresses, what it adds to the screen, what it does now and then.

   ```rust
   pub const PIECE: Piece = Piece { name: "hello", routes: |r| r.get("/hello", hello), ..Piece::NONE };

   fn hello(_: &A, _: &Rq) -> Res {
       Ok(json!({"ok": true, "to": conf::owner_name()}).into())
   }
   ```

3. Add `pub mod <name>;` to `core/src/lib.rs` and `crate::<name>::PIECE,` to `core/src/pieces.rs`.
4. Write its tests next to it. `testing::Plop` is a plop with an empty store of its own.

Nothing else changes. The tests notice when two features take the same name or the same address. An address that
changes something is closed to the AI programs plop has started, unless `core/src/guard.rs` opens it to them.

A new AI program is one file in `core/src/engines/` and one line in `core/src/engines/set.rs`.

## Not tried yet

- A real Claude or ChatGPT account. The real programs have been installed and used on Windows, but a stand-in
  answered for the model and the sign-ins were made up.
- The Chrome someone is signed in to. The real Claude Code asks plop before every press, with Git Bash and without it,
  but no press has gone through the real extension.
- plop's own Chrome extension with a real Codex or Gemini. It has worked in a real Chromium against a made-up shop
  ([`check/chrome`](check/chrome)), where nothing could be bought, not even by a job that goes around plop.
- A real Google account. A stand-in for Google's servers took the mail, the uploads and the questions about the calendar.
- A real iPhone and the real relay, also for the screen and for two computers. A stand-in for both is used by [`../link/tests/e2e_pc.py`](../link/tests/e2e_pc.py).
  The iPhone app keeps one computer at a time: linking it to a PC ends its link with a Mac, and the guide says so.

## Not there yet

- Keeping a task inside a sandbox. macOS has one that any program can use; here a task is held back by the permission
  cards alone.
- Projects on another computer over SSH
- Pressing buttons in other apps, writing down what a recording says, and opening iPhone photos (HEIC) and scenes of a video
  for the AI. The Mac does these with programs that come with macOS.
- The installer is not signed. SmartScreen asks before it opens. A PC with
  [Smart App Control](https://support.microsoft.com/en-us/topic/what-is-smart-app-control-285ea03d-fa88-4d56-882e-6698afdb7003)
  turned on is likely to refuse it, and that has no way around for one program
- What a Mac does and Windows does not need: permission pop-ups answered from the phone
