# gh0st-app: make apps for the CardputerZero

A guide and an AI skill for building apps that run on the M5Stack
CardputerZero's stock firmware and on Gh0st OS. Any language works. SDK
v1 gives Python, C, C++ and Rust apps the Gh0st look, and the starters
use it.

- `SKILL.md`: the rules, the steps and a checklist. Start here.
- `reference/`: the details. What the launcher gives an app, the Gh0st
  shell link, packaging, and how to port an app to the rules.
- `starter/`: a small working app on SDK v1 in Python, C++ and Rust, one
  in Python that draws itself, and the scripts that build their `.deb`s.
  Start from `starter/python`, not the plain one, unless you must draw
  every pixel yourself.

## Use it with an AI agent

Claude Code: copy this folder into your app's repo as
`.claude/skills/gh0st-app/`. Claude picks it up when you work on the app.

Other agents (Codex, Cursor, Aider and others): copy the folder into your
repo and add this line to `AGENTS.md` or your agent's rules file:

> Before you work on the app, read `skills/gh0st-app/SKILL.md` and follow it.

Get only this folder:

```sh
git clone --depth 1 --filter=blob:none --sparse https://github.com/therezor/CardPuterZeroOS
cd CardPuterZeroOS && git sparse-checkout set skills/gh0st-app
```
