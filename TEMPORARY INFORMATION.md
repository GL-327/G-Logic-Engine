# GLengine

Physics + rendering engine for games. Rust everywhere; C++ only if a dependency or a hot path genuinely needs it. Shaders are WGSL (wgpu has no Rust shader path that's production-ready).

## Code style (applies to every change)

Write code like a practical human developer, not a textbook or an over-engineered framework demo.

- Keep it simple and idiomatic. No unnecessary abstractions, extra layers, or premature optimization.
- Only add dependencies or helper functions if they clearly earn their keep.
- Clear, natural names that fit normal Rust conventions.
- Minimal comments. Only explain *why* something non-obvious is done, never narrate what the code does.
- Handle real edge cases cleanly. No defensive fluff, no `Result` plumbing for things that can't fail.
- Match the style and patterns already in the crate you're editing.
- No long-winded intros, hype, or filler in docs or commit messages.

## Layout

- `crates/physics` – rigid bodies, SAT collision, soft-step solver, joints, raycasts, Voronoi fracture. No graphics deps.
- `crates/render` – wgpu deferred renderer: shadows, G-buffer, decals, PBR lighting, particles, tonemap. No physics deps.
- `crates/engine` – window/loop, scene objects, destruction and gore glue. Games depend on this.
- `sandbox` – test level. `cargo run -p sandbox --release`

## Commands

- `cargo build` / `cargo run -p sandbox --release`
- `cargo test -p glengine-physics`
- `cargo clippy --workspace`
