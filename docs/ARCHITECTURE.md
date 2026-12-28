# Architecture Overview — Valenmoor Engine

## Crate Graph & Boundary Isolation

```
game_app (Bevy binary: Native + WASM WebGPU + WASM WebGL2)
  ├── world_core          [pure Rust: zero Bevy/DOM deps; deterministic world-gen, coords, streaming budgets]
  ├── platform_adapter    [isolated OS/Browser adapters: query args, CLI/env, telemetry bridge]
  ├── render_foundation   [Bevy + wgpu: capability probing, clipmaps, terrain LOD + skirts, meshopt, atmosphere, water, medieval architecture]
  └── physics_eval        [Rapier 3D evaluation & heightfield vs analytical benchmark]
```

### World Hierarchy (`world_core`)
- **World** (`WorldConfig`, versioned schema v1, deterministic 64-bit seed)
  - **Regions** (`4096 m × 4096 m`): interconnected continental zones (`Emerald Shire`, `Highpass Citadel`, `Sunken Coast`, `Frostpeak Crown`, plus outer marches) with smooth climate & elevation blending across borders.
  - **Subregions** (`1024 m × 1024 m`)
  - **Terrain Tiles** (`256 m × 256 m`)
  - **Chunks** (`64 m × 64 m`) — unit of runtime streaming and LOD (`Lod0..Lod3`).

### Large-World Coordinate Architecture (`big_space`)
- Root `BigSpace` grid uses `64.0 m` `i64` cells (`CellCoord`) + `f32` `Transform` (96-bit precision).
- `Camera3d` carries `FloatingOrigin`, ensuring all nearby terrain chunks, landmarks, and vegetation compute `GlobalTransform` near `(0, y, 0)` with zero vertex jitter even at 10,000+ km.
- Sky dome, water surface, and directional sun light sit outside `BigSpace` and track the camera's floating-origin `GlobalTransform`.

### Rendering & Fallback Pipeline (`render_foundation`)
- **Capability Detection (`GraphicsCapabilities`)**: inspects `RenderAdapterInfo`, `RenderDevice::limits()`, `RenderDevice::features()`, and `CompressedImageFormatSupport` at startup.
- **WebGPU & Native Path**: enables Bevy PBR `Atmosphere` scattering, 3–4 cascade directional shadows, `DistanceFog`, `Lod0..Lod3` chunks, and 5–6 concentric Geometry Clipmap rings (`16.3 km` horizon).
- **WebGL2 / Entry Fallback**: automatically disables compute-dependent `Atmosphere` LUTs, switches to the stylized sky dome + `DistanceFog`, reduces shadow cascades (`2`) and clipmap rings (`3`), and caps per-frame chunk streaming (`2` chunks/frame).
- **Geometry Optimization**: every streamed chunk runs `meshopt_rs::vertex::cache::optimize_vertex_cache` and records ACMR/ATVR improvements.
- **Hierarchical Object LOD**: landmarks and vegetation use Bevy `VisibilityRange` so fine trim (banners, emissive windows, posts, shrubs) culls cleanly at mid-range while keeps/towers/monoliths remain visible across the valley.
