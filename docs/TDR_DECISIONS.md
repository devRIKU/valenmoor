# Technical Decision Records (TDR)

## TDR-001: Primary Engine & Rendering Stack (`Bevy 0.20.1` + `wgpu`)
- **Decision:** Use Bevy `0.20.1` (MIT OR Apache-2.0) with `wgpu` for unified native (`Windows/Linux/macOS/Android/iOS`) and browser (`wasm32-unknown-unknown`) compilation.
- **Why:** Mandated architecture; Bevy 0.20 provides built-in `VisibilityRange` (HLOD), `CascadeShadowConfigBuilder`, `DistanceFog`, PBR `Atmosphere` scattering, and `glTF 2.0` + `KTX2`/`Basis` asset support.

## TDR-002: Browser Graphics Strategy — Dual WASM Build (`WebGPU` primary + `WebGL2` fallback)
- **Discovery from `bevy_render-0.20.1` source inspection:**
  - `bevy_render/src/settings.rs` selects `Backends::BROWSER_WEBGPU` at compile time when `feature = "webgpu"` is active on `wasm32`, and `Backends::GL` with `downlevel_webgl2_defaults()` when only `webgl` is active.
  - `bevy_render/src/render_resource/batched_uniform_buffer.rs` and `pipeline_cache.rs` use compile-time `#[cfg(all(feature = "webgl", target_arch = "wasm32", not(feature = "webgpu")))]` to cap UBO size at `4 KiB` (`1 << 12`) on WebGL2 so ANGLE/browser shader compilers do not stall on 1 MiB UBO switch-statement emulation.
- **Decision:** Build two clean WASM targets (`pkg-webgpu` and `pkg-webgl2`) from the exact same Rust simulation & rendering codebase, and have `web/boot.js` probe `navigator.gpu.requestAdapter()` to load WebGPU when available and seamlessly fall back to WebGL2 when absent or failing (plus `?backend=webgl2|webgpu` override for deterministic QA).

## TDR-003: Large-World Coordinate Architecture (`big_space` 0.14 `i64` + `f32`)
- **Evaluated alternatives:** Periodic recentering (breaks stationary change detection), pure `f64` transforms (incompatible with Bevy/GPU `f32` pipelines), `big_space` integer grid + `FloatingOrigin`.
- **Decision:** Use `big_space = "0.14.0-rc.0"` (MIT OR Apache-2.0) with `i64` grid cells (`64m` edge length = 96-bit translational precision) and `FloatingOrigin` on the active `Camera3d`. All world simulation uses `WorldCoord` / `DVec3` meters, while `BigSpace` propagates camera-relative `GlobalTransform`s so meshes never jitter even thousands of kilometers from `(0,0,0)`.

## TDR-004: Geometry Optimization (`meshopt-rs` vs `meshopt` C-FFI)
- **Evaluated alternatives:**
  - `meshopt = "0.7.0"` (C++ `meshoptimizer` FFI — requires C++ cross-compiler toolchain for `wasm32-unknown-unknown`, brittle on Windows MinGW + WASM).
  - `meshopt-rs = "0.1.2"` (MIT, pure Rust implementation of `meshoptimizer`).
- **Decision:** Use `meshopt-rs` for cross-platform `optimize_vertex_cache` and `analyze_vertex_cache` (ACMR/ATVR measurement) across both native and WASM builds without C++ toolchain friction.

## TDR-005: Physics Evaluation (`bevy_rapier3d` 0.37 vs Analytical Terrain Sampling)
- **Decision:** Evaluate `bevy_rapier3d = "0.37.0"` (Apache-2.0) `Collider::heightfield` inside `crates/physics_eval/` alongside direct analytical `WorldGenerator::sample_height` queries.
- **Rationale:** Analytical queries provide zero-allocation O(1) height/slope checks for camera ground-following and deterministic prop placement, while Rapier heightfield colliders + capsule actors are benchmarked in `physics_eval` before attaching full rigid-body physics to every streamed chunk.

## TDR-006: Terrain LOD & Horizon Rendering (Chunked LOD0–LOD3 with Skirts + Concentric Geometry Clipmaps)
- **Decision:** Combine streamed `64m` chunks (`Lod0` 32x32 -> `Lod3` 4x4 quads) with downward edge skirts (eliminating T-junction cracks) AND concentric **Geometry Clipmap** rings snapped around the camera out to `16.3 km`.
- **Why:** Preserves close-up architectural/valley silhouette fidelity while delivering multi-kilometer mountain & fjord vistas with ~5 draw calls for distant terrain.
