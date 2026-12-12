# Firefly — Nocturnal Ecosystem

Independent terminal generative art in Rust 2024. Autonomous luminous agents drift through a toroidal environment, respond to local neighbors and a moving attractor, and couple their oscillation phases using a Kuramoto-inspired model. This is an artistic simulation, not a validated biological model.

## Build

```sh
sudo dnf install rust cargo
cargo build --release
cargo test
cargo run --release -- --population 240 --palette lunar
```

Requires a UTF-8 terminal with Braille glyphs and preferably true-color support. Cargo downloads crossterm and its dependencies on the first build.

## Controls

| Key | Action |
|---|---|
| Q / Esc / Ctrl-C | Exit |
| Space | Pause |
| P | Cycle palette |
| + / - | Change phase coupling |
| A | Toggle moving attractor |
| W | Toggle wind |
| R | Reset to original seed |

Palettes: forest, lunar, amber, ocean, aurora. Use `--fps 30`, `--seed 42`, and `--population 240` to customize. Headless deterministic simulation: `cargo run --release -- --frames 300 --seed 42`.

## Architecture

The simulation uses fixed time steps, a seeded pseudorandom generator, a spatial neighbor grid, bounded velocities, periodic boundaries, phase coupling and fading lifecycle replacement. The renderer maps agents onto Unicode Braille cells with intensity-dependent RGB colors. Terminal state is restored on normal exit and returned errors. Forced termination may require `reset` in the shell.

Population is capped at 2000; dense clusters can still increase neighbor-search cost. Frame rate is a target, not a real-time guarantee. The simulation does not access the network or require elevated privileges.

License: GPL-3.0-only.
