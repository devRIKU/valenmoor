# Build, Run & Verification Instructions

## Prerequisites
- Rust toolchain (`rustc >= 1.97`, tested on `1.99.0`)
- `wasm32-unknown-unknown` target:
  ```powershell
  rustup target add wasm32-unknown-unknown
  ```
- `wasm-bindgen-cli` (`0.2.130`, matching `wasm-bindgen = 0.2.130`):
  ```powershell
  cargo install wasm-bindgen-cli --version 0.2.130 --locked
  ```
- Python 3 (or any static HTTP server) + Chrome/Edge for browser verification.

## 1. Automated Unit & Integration Tests
```powershell
cargo test --workspace --exclude game_app
```
Individual crate tests:
```powershell
cargo test -p world_core -- --nocapture
cargo test -p render_foundation -- --nocapture
cargo test -p physics_eval -- --nocapture
```

## 2. Deterministic Benchmarks (Release Mode)
```powershell
cargo run --release -p world_core --example bench_world
cargo run --release -p physics_eval --example bench_physics
```

## 3. Native Desktop Build & Smoke Run
```powershell
cargo run --release -p game_app
# Automated 120-frame native smoke run:
cargo run --release -p game_app -- --smoke-frames 120 --quality balanced
```

## 4. Browser WebAssembly Builds (WebGPU + WebGL2 Fallback)
Build both WASM targets and generate JS bindings into `web/`:
```powershell
# WebGPU build
cargo build --profile wasm-release --target wasm32-unknown-unknown -p game_app --no-default-features --features webgpu
wasm-bindgen --out-dir web/pkg-webgpu --target web target/wasm32-unknown-unknown/wasm-release/game_app.wasm

# WebGL2 fallback build
cargo build --profile wasm-release --target wasm32-unknown-unknown -p game_app --no-default-features --features webgl2
wasm-bindgen --out-dir web/pkg-webgl2 --target web target/wasm32-unknown-unknown/wasm-release/game_app.wasm
```

Serve `web/` locally and open in Chrome/Edge:
```powershell
python -m http.server 8080 --directory web
```
- Auto-select (WebGPU if supported, otherwise WebGL2): `http://localhost:8080/`
- Force WebGL2 fallback test: `http://localhost:8080/?backend=webgl2`
- Force Quality tier / Region waypoint: `http://localhost:8080/?quality=high&waypoint=1`
