<div align="center">
  <img src="docs/logo.svg" width="96" alt="Logo: a golf ball on a tee">
  <h1>masters-overlay</h1>
  <p>A small always-on-top window with the live Masters leaderboard, for Windows and macOS.</p>
  <img src="docs/overlay.png" width="320" alt="The overlay: a narrow green window with a gold title and a table of position, player, score to par, today's score and holes played. Scores under par are green and scores over par are red.">
  <p><sub>Drawn by the app's own code with made-up players.</sub></p>
</div>

It sits at the right edge of the screen so you can follow the scores while you watch or work. The app is one executable, written in Rust with [egui](https://github.com/emilk/egui).

This is not affiliated with or endorsed by the Masters Tournament or Augusta National Golf Club.

## Quick start

**Windows:** download [masters-overlay.exe](https://github.com/brennick/masters-overlay/releases/latest/download/masters-overlay.exe) and run it. Windows may warn you that the publisher is unknown, because the file is not signed. It needs the Microsoft Visual C++ runtime, which most PCs already have.

**macOS (Apple silicon):** the file is not signed for macOS either, so get it from a terminal. A copy downloaded in a browser is blocked the first time you open it.

```sh
curl -LO https://github.com/brennick/masters-overlay/releases/latest/download/masters-overlay-mac
chmod +x masters-overlay-mac
./masters-overlay-mac
```

**From source,** with [Rust](https://rustup.rs) installed:

```sh
git clone https://github.com/brennick/masters-overlay
cd masters-overlay
cargo run --release
```

It shows the current year. Add a year to see another one, like `./masters-overlay-mac 2026`, if masters.com still has it.

## Using it

- Drag the title bar to move the window and the three dots at the bottom to change its height.
- Scroll to see the rest of the field.
- Scores refresh every minute. The top left corner shows how old they are.
- Green is under par and red is over par. Golf scoreboards traditionally use red for under par.

## How it works

`src/scores.rs` downloads a public JSON file from masters.com and picks out the fields the table needs. It runs on a background thread so the window never waits for the network. `src/main.rs` opens the window and draws the table.

If a refresh fails, the last scores stay on screen with a message above them. If the year has no scores, which is normal early in the year, the window says so and keeps checking.

## Limits

- The scores file is not a documented API, so it can change or go away. It only seems to be kept for the latest tournament. In December 2026 the 2026 file was there and 2025 was gone.
- The window is sized once, when it starts, from your main display: an eighth of its width on Windows and a quarter on macOS, but at least 320 points.
- There is no Linux build.

## Development

```sh
cargo test
cargo clippy --all-targets
cargo fmt --check
```

The tests cover reading the scores file, the messages, the colors and the layout. The layout tests draw real frames in memory, so none of them need a display or a network. Every push to `main` that passes them on Windows and macOS becomes a new release.

MIT license.
