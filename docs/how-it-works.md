# How plop works

plop has one rule: the person writes one line, and everything else is plop's
job. This page follows that line from the moment it is sent.

## The pieces

| Piece | Runs on | What it does |
|---|---|---|
| plop server | your Mac or Windows PC | Understands requests, runs AI tools, keeps all data |
| iPhone app | iPhone | Native app: write a line, answer cards, read results |
| Mac app | the same Mac or another | The same screens in a desktop window |
| plop for Windows | Windows 11 PC | Works by itself, or shows the plop running on another Windows PC. Showing the one on a Mac needs a Mac version newer than 1.18.0 |
| Web | any browser | The same screens, nothing to install |
| Relay | anywhere | Passes encrypted messages when you are away from home |

The server is the only part that does work. Every app is a window into it.

## The life of one line

1. **Write.** You type "make the login page work on Safari and add a test" on
   your phone.
2. **Place.** plop decides which project this belongs to, using the projects it
   already knows and the words you used. If you wrote it inside a thread that
   does not fit, plop moves it to the right place and says so.
3. **Split.** One goal becomes one thread. Several unrelated asks in one
   message become several threads. A thread is broken into steps.
4. **Route.** For each step plop picks an AI and an effort level from what the
   step looks like (writing, code, design, research, risk), how similar steps
   went before, and how much of each AI's usage is left. You never pick.
5. **Run.** The AI works in its own space. Code tasks get their own git
   worktree, so parallel tasks do not collide.
6. **Check.** For code, a second AI runs the result in a sandbox and judges it.
   Only work that passes is merged. Any task can be undone in one step.
7. **Report.** The result starts with one sentence: what happened and, when it
   matters, whether there is a better way. Then a short summary. Details stay
   hidden until asked.
8. **Ask only when needed.** If a step needs you (a permission, a choice, a
   login), plop sends one card. Approve once and plop remembers.

## Working with many AI tools

plop looks for AI tools already installed on the Mac and signed in by the
person, such as Claude Code, Codex and Antigravity, plus local models. Each
tool is wrapped as an *engine* with the same small interface, so adding a new
one does not touch the rest of plop.

When an AI stops in the middle (a usage limit, a crash, a restart), plop
writes a hand-off note with what was done and what is left, and another AI
continues in a fresh session.

## Keys

API keys are stored in the macOS Keychain. Only a small helper, signed and
checked at run time, can read them, and only when the real plop server asks.
A task receives a short-lived ticket, not the key. Keys never appear in
results or logs.

## Pairing and the relay

- The Mac shows a QR code. Scanning it pairs a device. There is no account.
- On the same Wi-Fi, the device talks to the Mac directly.
- Away from home, both sides connect out to a relay. The QR code carries the
  key, so the relay only ever passes encrypted data and cannot read it.
- You can run your own relay, or skip it and use a VPN such as Tailscale.

## Extending plop

- **Add-ons:** small agents you attach and detach, described in plain words.
  plop can draft one from a sentence like "make an agent that summarizes my
  meeting notes" and show it to you before attaching.
- **Bundles:** the skills and plug-ins a task may use come from a curated
  bundle, chosen per task, instead of everything installed on the Mac.
