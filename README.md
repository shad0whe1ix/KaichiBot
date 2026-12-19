# Kaichi

ya boi kaichi is here. A small Discord bot written in Rust with
[Twilight](https://github.com/twilight-rs/twilight).

## What it does

**Slash commands**
| Command | |
|---|---|
| `/roll sides [count]` | Roll dice, e.g. `/roll sides:6 count:2` |
| `/say message` | Kaichi posts your message (only you see the confirmation) |
| `/score` | Wordle leaderboard |
| `/clearscore` | Reset the leaderboard (bot owner only) |
| `/ping` | Gateway latency |

**Chat reactions** (no command needed)
- Paste a Wordle result (`Wordle 1,234 4/6`) and it's scored: 6 points for
  1 guess down to 1 for 6, 0 for a fail. ✅ means scored, 🔁 means you already
  posted that puzzle.
- "i'm hungry" → "Hi hungry, I'm dad!"
- Mention Kaichi and it gets increasingly confused.

## Setup

1. In the [Discord Developer Portal](https://discord.com/developers/applications),
   open your app → **Bot**, copy the token, and turn on
   **Message Content Intent** (needed for Wordle and dad jokes).
2. Invite the bot with the `bot` and `applications.commands` scopes.
3. `cp .env.example .env` and fill in `DISCORD_TOKEN`. Setting `DEV_GUILD_ID`
   to your server's ID makes command changes show up instantly.
4. `cargo run` (or `cargo build --release` and run `target/release/kaichi`).

The scoreboard lives in SQLite (`kaichi.db` by default). Schema changes go in
`migrations/` and are applied automatically at startup.

## Layout

```
src/main.rs      startup, gateway event loop, chat reactions
src/commands.rs  slash command definitions and handlers
src/fun.rs       dice, Wordle parsing, dad jokes (pure, unit-tested)
src/db.rs        scoreboard queries
migrations/      SQLite schema
```

`cargo test` runs the unit tests, including a check that every slash command
passes Discord's validation rules.
