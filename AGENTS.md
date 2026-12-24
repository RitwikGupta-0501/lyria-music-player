# Lyria Music Player — Project Context & Agent Governance

## System Intent & AI Directives
**Identity:** Lyria is a minimal, algorithmically-driven local audio player (FLAC/MP3/WAV/OGG/M4A/OPUS).
**Core Loop:** Play a seed track -> Sandboxed WASM extension (Extism) dynamically resolves the next track via async `reqwest` APIs with a local Markov random walk fallback.
**Anti-Goals:** Do NOT build manual playlist managers, massive frontend data stores, or heavy UI layouts. The UI is exclusively a remote control for the Rust daemon.

## Tech Stack & Architecture
* **UI & Windowing:** Native Rust desktop UI with `egui` / `eframe` (multi-theme `ThemePalette` via `src/ui/theme.rs`, Phosphor icons via `egui_phosphor`, detached Diagnostics viewport).
* **Core Library:** Rust (`lyria_core` in `src/lib.rs`, main binary `lyria`, sandbox helper binary `lyria-sandbox-helper`).
* **Async & Threading:** Tokio async runtime for async I/O; dedicated, non-blocking background OS threads for the audio event loop and DB actor.
* **Audio Engine:** `rodio` sink communicating strictly via lock-free `mpsc` channels with Symphonia decoders.
* **Database Layer:** Embedded `rusqlite` for fast metadata caching and local index tracking, funneled through a dedicated DB actor channel (`state.db_tx`).
* **Extension Sandbox:** Embedded Extism WASM executing sandboxed runtime hooks with async `reqwest` HTTP capabilities and an out-of-process JS sandbox helper (`lyria-sandbox-helper` / `rquickjs`) for dynamic attestation.
* **Observability:** 4-tier real-time diagnostic pipeline (detached Diagnostics & Logs window) capturing Rust backend tracing, WASM plugin logs, UI telemetry, and sandbox events. Terminal stdout is muted by default (`RUST_LOG_STDOUT=1` to enable).

## Build, Test & Lint Commands
- Linting: `cargo clippy --all-targets -- -D warnings`
- Core Library Tests: `cargo test --lib`
- Binary / UI Unit Tests: `cargo test --bin lyria`
- All Tests: `cargo test`
- Footprint Check: `cargo size --release` or `cargo bloat`
- Release Packaging: `./scripts/build-dist.sh --release`

## Guardrails & System Constraints (CRITICAL)

### Concurrency & Backend Performance
* **No UI / Tokio Blocking:** `rusqlite` and filesystem probes (`validate_writable_dir`, `rfd::FileDialog`) are synchronous. NEVER execute them directly on the `egui` UI thread or inside `async` tasks. Wrap blocking work in `tokio::task::spawn_blocking` or funnel DB calls through `state.db_tx`.
* **Database Connection Strategy:** To prevent `SQLITE_BUSY` locks during background directory scanning, enforce single-writer/multi-reader connection pooling or channel all writes to the dedicated DB thread.
* **Audio Thread Isolation:** The `rodio` sink and event loop must live on a dedicated OS thread outside the Tokio runtime. State mutation must occur purely via non-blocking `mpsc` message passing.

### Extension Sandbox (WASM / Extism) Limits
* **Execution Bounding:** Enforce execution timeouts via Extism's manifest and `rquickjs` interrupt handlers to prevent infinite loops.
* **Memory Bounding:** Implement strict memory allocation limits for the WASM environment and `rquickjs` VM. A rogue provider script must never compromise the 40MB application RAM budget.
* **Async Thread-Safety:** Ensure host function calls crossing the Rust-WASM boundary securely manage Tokio task lifetimes without leaking memory or panicking on dropped receivers.

### UI & Repaint Hygiene
* **Dynamic Theming:** Prefer `crate::ui::theme::palette()` over static Obsidian Brass color constants so all `ThemeId` presets (including `PaperLight`) render cohesively.
* **Adaptive Repainting:** Avoid unconditional `ctx.request_repaint()` loops when idle. Use `request_repaint_after(...)` and gate preview animations on `ctx.input(|i| i.focused)`.
* **Explicit Error Mapping:** Map Rust errors (`rusqlite::Error`, I/O errors, etc.) to explicit `Result<T, String>` messages before surfacing them to the UI.

### OS Integration
* **Desktop Media Controls:** Ensure integration with native OS media controls (MPRIS on Linux, SMTC on Windows, NowPlaying on macOS) using `souvlaki`.

## Agent Directives & Tool Usage Strategy
- **Code Modification:** When modifying code, always prioritize targeted structural replacement tools over rewriting full files to maintain speed and token efficiency.
- **Verification Autonomy:** Proactively run `cargo clippy --all-targets -- -D warnings`, `cargo test --lib`, and `cargo test --bin lyria` after modifying files to ensure type integrity and memory budgets are respected.

## Protected Directories (DO NOT EDIT)
- Auto-generated IPC state bindings or bridge interfaces.
- Upstream database schema migration histories.
