# Valenmoor: Crown of the Pale Coast

Browser-first, native-capable medieval fantasy open-world engine built with **Bevy / Rust / wgpu** — plus a **zero-build live WebGL2 slice** deployed directly to GitHub Pages.

## Live Demo (GitHub Pages)
Play in the browser immediately (0 MB local cache, instant load):
- **https://devriku.github.io/valenmoor/**

## What's Included
- **`web/mockup.html`** — Live playable WebGL2 3D world featuring:
  - 4 interconnected regions (`Emerald Shire`, `Highpass Citadel`, `Sunken Coast`, `Frostpeak Crown`)
  - Procedural 2D gradient Perlin noise terrain + domain-warped meandering rivers + fjord bay
  - 64m × 64m procedural chunk streaming with distance eviction
  - Runtime-baked PBR textures (albedo, roughness, height, tangent-space normal) for turf, dressed stone masonry, and stratified cliff limestone
  - **Parallax Occlusion Mapping (POM)** with binary refinement
  - **2048² 9-tap PCF soft shadows** with sky-bounce ambient fill
  - **Volumetric crepuscular god-rays** + ACES filmic tone-mapping
  - **8-wave Gerstner ocean** with per-wave footprint fade, analytic `dP/dx` & `dP/dz` normals, Jacobian crest lace foam, clamped Fresnel sky reflections, subsurface crest scattering, and HDR sun glitter
  - Dynamic weather (`Golden Hour`, `Misty Highlands`, `Highland Squall`), sun cycle, and Walk Physics (`G`) with gravity, jumping, coyote time, slope sliding, and landmark colliders
- **Rust / Bevy Workspace (`crates/`)**:
  - `world_core` — deterministic hierarchy, coords, biomes, terrain generation, streaming budgets
  - `platform_adapter` — isolated browser/native adapters
  - `render_foundation` — Bevy + wgpu capabilities, clipmaps, terrain LOD skirts, meshopt optimization, atmosphere, water, architecture
  - `physics_eval` — Rapier 3D heightfield evaluation harness
  - `game_app` — cross-platform Bevy binary (Native + WASM WebGPU + WebGL2 fallback)
- **GitHub Actions CI**:
  - `.github/workflows/pages.yml` — Deploys the live WebGL2 build to GitHub Pages automatically on push to `main`.
  - `.github/workflows/bevy-wasm.yml` — On-demand cloud build for the full Bevy/Rust **WebGPU + WebGL2 WASM** targets (zero local cache!).

## Controls
- **WASD** Move · **Shift** Sprint · **Drag / Arrows** Look
- **Space / E** Jump / Up · **Ctrl / Q** Down · **G** Walk Physics / Fly
- **F1–F4** Regions · **1–4** Quality (`Entry`, `Balanced`, `High`, `Ultra`)
- **M** Weather · **T** Sun Cycle
