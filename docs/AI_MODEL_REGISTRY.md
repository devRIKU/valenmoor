# AI Model Registry & Licensing Verification

This registry documents public foundation models evaluated for Milestone 9 (AI Asset Generation).
Per project engineering rules, no model may be integrated without verifying:
1. Core model & weight license
2. Third-party runtime dependency licenses
3. Hardware requirements & isolated execution environment
4. Commercial restrictions & geographic exclusions
5. Output ownership & redistribution rights

> **Status:** Research & licensing audit complete; isolated inference pipeline not yet executed in this repository. No foundation models are trained from scratch.

| Model | Domain | Core License | Dependency License Risk | Commercial Restrictions | Hardware Req (Est.) | Decision |
| --- | --- | --- | --- | --- | --- | --- |
| **TripoSR** (`VAST-AI-Research/TripoSR`) | Image-to-3D | **MIT** (code, weights, demos) | Check `requirements.txt` (`torchmcubes`, `rembg` / U2Net weights) before execution in isolated venv | Commercial use & selling generated meshes permitted under MIT | ~6–10 GB VRAM (single GPU) | **Approved Candidate** (primary fast Image-to-3D prototype after dep audit) |
| **TRELLIS / TRELLIS.2** (`microsoft/TRELLIS.2`) | Image-to-3D / Text-to-3D | **MIT** (repo & weights) | **HIGH RISK**: Default pipeline uses `nvdiffrast` / `nvdiffrec` (NVIDIA Source Code License — 1-Way Commercial / non-commercial limits) + DINO/background removal deps | Core weights MIT, but out-of-the-box rasterization/mesh-export deps are non-commercial unless replaced with MIT/Apache rasterizer | ~16–24 GB VRAM (CUDA) | **Conditional** — requires swapping `nvdiffrast` before any commercial asset generation |
| **Hunyuan3D 2.0 / 2.1** (`Tencent/Hunyuan3D-2`) | Image-to-3D / Text-to-3D / Texture | **Tencent Hunyuan 3D Community License** | Mixed third-party geometry/conditioning libs (verify per-submodule) | **RESTRICTED**: 1M MAU cap (requires written Tencent license above 1M MAU); **explicitly excluded in EU, UK, and South Korea** | ~12–24 GB VRAM | **Blocked for Global Commercial Release** unless enterprise license obtained or restricted to non-excluded prototypes |
| **Blender + Procedural / LibreTerrain** | Terrain & Modular Medieval Kitbash | **GPL-3.0** (Blender tool; authored `.glb` outputs are unencumbered) / **MIT OR Apache-2.0** (LibreTerrain) | None for exported glTF 2.0 / GLB assets | None on exported game assets | CPU / modest GPU | **Approved Primary Pipeline** |

## Mandatory Asset Pipeline Gate (Before Any AI or External Asset Enters `assets/`)
1. License & provenance entry in `assets/registry.json`
2. File integrity check (valid GLB / KTX2)
3. Geometry validation (manifold check, triangle budget, NaN/degenerate face check)
4. PBR material validation (roughness/metallic ranges, sRGB vs linear normal maps)
5. UV bounds & texel density inspection
6. Collision generation (convex hull / heightfield / simplified proxy)
7. LOD generation (LOD0 -> LOD1 -> LOD2)
8. Mesh optimization (`meshopt-rs` vertex cache + overdraw + vertex fetch)
9. Texture compression (KTX2 / Basis Universal UASTC/ETC1S)
10. Visual regression screenshot capture
