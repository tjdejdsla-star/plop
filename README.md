<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="site/assets/logo-white.svg">
    <img src="site/assets/logo-black.svg" alt="plop" height="56">
  </picture>
</p>

<p align="center">
  <b>Just plop it in.</b><br>
  Drop an idea. plop does the rest.
</p>

<p align="center">
  <sub>English · <a href="docs/readme/README.ko.md">한국어</a></sub>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-MIT-111?style=flat" alt="License: MIT">
  <img src="https://img.shields.io/badge/runs%20on-macOS%20%7C%20Windows%2011-111?style=flat" alt="Runs on macOS and Windows 11">
  <img src="https://img.shields.io/badge/apps-iPhone%20%7C%20Mac%20%7C%20Windows%20%7C%20Web-111?style=flat" alt="Apps: iPhone, Mac, Windows, Web">
</p>

---

Ideas come in pieces, at odd moments. You should not have to write each one
down, sort it, and choose a model for it.

- **Nothing to write down.** Drop each thought as it comes. plop decides what it
  is, what comes first, and what can wait.
- **The right AI for every piece.** Hard parts go to a model that thinks deep,
  light ones to a fast one. You never open a model menu.
- **An agent of your own.** It builds apps, fixes them, and checks its own work.
  The more you use it, the better it knows your projects and your ways.

plop is a free, open-source control room for the AI tools you already use.
You type one line from your phone, your Mac, a Windows PC or a browser. plop,
running on your own Mac or PC, turns that line into projects, threads and steps, picks
the right AI and effort for each step, runs them, and comes back with a short
answer in plain language. You only step in when something needs you.

> [Download plop for Mac or Windows](https://plop.sungdong.app/) · [iPhone and iPad on the App Store](https://apps.apple.com/app/id6840802721)

## What it does

**One line in, the work split for you.**
Write what you want the way you would say it. plop decides which project it
belongs to, opens a thread for one goal, breaks it into steps, and chooses an
AI and how hard it should think for each step. You never pick a model.

**Uses the AI you already have.**
plop finds the AI tools installed on your Mac and puts them to work side by
side: Claude Code, Codex, Gemini through Antigravity, and local models. When
one hits its usage limit, another picks up the same task from a hand-off note.

**Results you can read.**
Every finished task starts with one line that says what happened, then a short
summary. File paths, logs and diffs stay out of the way until you ask.

**A second AI checks the work.**
Code tasks run in their own git worktree. A different AI runs the result in a
sandbox and judges it before anything is merged. One tap undoes a whole task.

**Answers Mac pop-ups from your phone.**
When an app on your Mac asks for permission, plop shows the dialog as a card on
your phone. Approve once and plop remembers.

**Starts before you ask.**
A server going down, a failing CI run or an upcoming calendar event can open a
thread on its own, so the first thing you see is a suggested next step.

**Keeps your keys locked.**
API keys live in the macOS Keychain behind a signed helper. Each task borrows a
short-lived ticket instead of the key itself.

**Remembers quietly.**
Drop a link or a note and forget it. plop keeps it and brings it back when it
becomes useful.

## How it fits together

```
 iPhone · Mac · Windows · Web          your Mac or PC
 ┌───────────────────────────┐        ┌──────────────────────────────┐
 │  one line                 │ ─────▶ │  plop server                 │
 │  cards that need you      │ ◀───── │   split → route → run → check │
 └───────────────────────────┘        │   Claude Code · Codex ·      │
                                      │   Antigravity · local models │
                                      └──────────────────────────────┘
```

Everything runs on your Mac or PC. Your tasks, files and history stay there. The
phone and the other apps are windows into it. More in
[How it works](docs/how-it-works.md).

## Requirements

- A Mac with Apple silicon (M1 or later) running macOS 13 or later that stays on (the optional Mac app requires macOS 26 or later)
- Or a PC with Windows 11
- An account for at least one AI tool, for example
  [Claude Code](https://docs.anthropic.com/en/docs/claude-code),
  [Codex](https://github.com/openai/codex), or Antigravity (`agy`). If it isn't on the computer yet, plop helps you install it and sign in
- Optional: an iPhone, an iPad or any browser for asking from elsewhere

## Install

### Mac

> [plop 1.21.0 for Mac](https://github.com/tjdejdsla-star/plop/releases/tag/v1.21.0) requires an Apple silicon Mac running macOS 13 or later.

1. Download `plop-<version>.dmg` from [Releases](../../releases). It is signed and
   notarized by Apple.
2. Open it and double-click **plop**. It puts itself in Applications.
3. The rest happens in that one window. It finds the AI tools on your Mac and helps you sign in, turns on the Mac permissions you want, asks how much plop may do by itself, and shows a QR code for your iPhone or iPad ([get the app](https://apps.apple.com/app/id6840802721)).

plop then starts every time you log in. The window you set it up in is the app itself. Any browser on the Mac works too, at `http://127.0.0.1:8787`.

To update, choose **Update** in Settings, or open the new disk image and double-click plop. Your work and settings stay.

To remove plop, choose **Remove plop** in Settings > Help. It asks whether to keep your data.

### Windows

> [plop 1.22.1 for Windows](https://github.com/tjdejdsla-star/plop/releases/tag/windows-v1.22.1) requires Windows 11. That page lists what is new and what has not been tested yet.

1. Download `plop-<version>-setup.exe` from [that page](https://github.com/tjdejdsla-star/plop/releases/tag/windows-v1.22.1) and open it.
2. It isn't code-signed yet, so Windows shows a blue warning. Choose **More info**, then **Run anyway**.

It works by itself, or shows the plop running on your Mac (1.21.0 or later) or on another PC.

It has its own version number and its own release page, so *Latest* on Releases is the Mac version. The source is in
[`windows/`](https://github.com/tjdejdsla-star/plop/tree/windows-v1.22.1/windows) at the tag `windows-v1.22.1`.

## Run from source

plop is one program written in [Rust](https://rustup.rs), the same one on a Mac and on Windows. The pages it shows
are in `server/` and are packed into it when it is built, so an installed plop needs neither Python nor Node.

```bash
git clone https://github.com/tjdejdsla-star/plop
cd plop/windows
cargo run -p plop-core                  # http://127.0.0.1:8787
PLOP_DATA=/tmp/plop/data PLOP_WORK_DIR=/tmp/plop/work PLOP_SERVER_PORT=8790 cargo run -p plop-core   # a throwaway copy
cargo test                              # the tests
```

- [`windows/README.md`](windows/README.md) explains the program, [`mac/README.md`](mac/README.md) the Mac disk image.
- `server/` also holds the older server in Python that plop 1.18.0 and earlier ran on. It is kept to compare with;
  fixes and new things go only into the Rust one.

The server's inline docs are in Korean today. The interface follows your
device language (English and Korean).

## Privacy

- plop runs on your own computer. There is no plop cloud that stores your work.
- No account and no sign-in. Devices pair with a QR code.
- On the same Wi-Fi, devices talk to your computer directly. Away from home, they
  go through a relay that only ever sees encrypted data and cannot read it.
  You can run your own relay or use a VPN such as Tailscale.
- No telemetry.

The AI tools you connect follow their own terms. plop calls the tools you
installed and signed in to yourself; it does not resell or share any account.

## Public release

The work to make plop usable by anyone, tracked in the open:

- [x] Remove every setting that only fits the original author's Mac
- [x] Pair with a QR code without a separate account
- [x] End-to-end encrypted relay, plus direct connection on the same Wi-Fi (Mac side)
- [x] Interface that follows the device language (English and Korean first)
- [x] Signed and notarized Mac installer on Releases
- [x] Windows version that runs by itself on a PC
- [ ] Code-signed Windows installer
- [x] [iPhone and iPad app on the App Store](https://apps.apple.com/app/id6840802721)

## Repository layout

```
site/        the website (static, no build step)
docs/        guides and design notes
windows/     plop itself (Rust), for Mac and Windows, and the Windows window and installer
server/      the pages plop shows, its instructions for the AI, and the older Python server
mac/         the Mac disk image: the setup window, install, update and removal
apps/        iPhone and Mac apps                          (coming)
link/        the encrypted relay, plop in a browser with no install, and the link protocol
```

## Contributing

Bug reports, ideas and pull requests are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first. For security issues, follow
[SECURITY.md](SECURITY.md) and do not open a public issue.

## Name

This plop is not related to [plopjs](https://github.com/plopjs/plop), the code
generator for Node.js.

## Trademarks

Claude Code, Codex, Gemini, Antigravity and other names belong to their owners.
plop is an independent project and is not affiliated with or endorsed by them.

## License

[MIT](LICENSE)
