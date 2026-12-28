use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use meshopt_rs::vertex::cache::{analyze_vertex_cache, optimize_vertex_cache};
use world_core::{ChunkId, TerrainLod, WorldGenerator};

#[derive(Debug, Clone, Copy)]
pub struct MeshOptStats {
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub acmr_before: f32,
    pub acmr_after: f32,
    pub atvr_before: f32,
    pub atvr_after: f32,
}

/// Computes stylized terrain vertex albedo blending biome base color, limestone cliff rock on
/// steep slopes, wet riverbanks, and subtle elevation tint variation.
pub fn compute_terrain_vertex_color(
    height: f32,
    slope: f32,
    river_depth: f32,
    biome: world_core::BiomeId,
    sea_level: f32,
) -> [f32; 4] {
    let base = biome.ground_albedo_srgb();
    let cliff = biome.cliff_albedo_srgb();

    // Smooth slope transition into craggy limestone faces
    let rock_t = ((slope - 0.22) / 0.28).clamp(0.0, 1.0);
    let mut r = base[0] * (1.0 - rock_t) + cliff[0] * rock_t;
    let mut g = base[1] * (1.0 - rock_t) + cliff[1] * rock_t;
    let mut b = base[2] * (1.0 - rock_t) + cliff[2] * rock_t;

    // Subtle river moss / wet pebble shoreline tint
    if river_depth > 0.1 || height < sea_level + 1.8 {
        let wet_t = (river_depth / 4.0).clamp(0.0, 0.55);
        r = r * (1.0 - wet_t) + 0.18 * wet_t;
        g = g * (1.0 - wet_t) + 0.29 * wet_t;
        b = b * (1.0 - wet_t) + 0.24 * wet_t;
    }

    // Subtle painterly altitude warmth / snow dusting at high altitude
    if height > 155.0 && slope < 0.42 {
        let snow_t = ((height - 155.0) / 35.0).clamp(0.0, 1.0) * (1.0 - slope * 1.4).clamp(0.0, 1.0);
        r = r * (1.0 - snow_t) + 0.88 * snow_t;
        g = g * (1.0 - snow_t) + 0.91 * snow_t;
        b = b * (1.0 - snow_t) + 0.96 * snow_t;
    }

    [r, g, b, 1.0]
}

/// Builds a seamless local-space chunk terrain mesh centered at `(0, 0, 0)` in XZ
/// (spanning `[-size/2, +size/2]`) with edge skirts to prevent LOD T-junction gaps,
/// and optimizes its index buffer via `meshopt-rs` vertex cache optimization.
pub fn build_terrain_chunk_mesh(
    generator: &WorldGenerator,
    chunk: ChunkId,
    lod: TerrainLod,
) -> (Mesh, MeshOptStats) {
    let cfg = generator.config();
    let size = cfg.chunk_size_meters;
    let half = size * 0.5;
    let (cx, cz) = chunk.world_center_xz(cfg);
    let sub = lod.subdivisions();
    let n = sub + 1;
    let step = size / sub as f64;

    // Main grid vertices + 4 edge skirt strips (n * 4 extra vertices) to hide LOD boundary cracks
    let main_vert_count = n * n;
    let total_verts = main_vert_count + n * 4;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(total_verts);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(total_verts);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(total_verts);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(total_verts);

    for gz in 0..n {
        for gx in 0..n {
            let lx = -half + gx as f64 * step;
            let lz = -half + gz as f64 * step;
            let wx = cx + lx;
            let wz = cz + lz;
            let sample = generator.sample_terrain(wx, wz);

            positions.push([lx as f32, sample.height, lz as f32]);
            normals.push(sample.normal);
            uvs.push([gx as f32 / sub as f32, gz as f32 / sub as f32]);
            colors.push(compute_terrain_vertex_color(
                sample.height,
                sample.slope,
                sample.river_depth,
                sample.biome,
                cfg.sea_level_meters,
            ));
        }
    }

    let mut indices: Vec<u32> = Vec::with_capacity(sub * sub * 6 + sub * 4 * 6);
    for gz in 0..sub {
        for gx in 0..sub {
            let i0 = (gz * n + gx) as u32;
            let i1 = i0 + 1;
            let i2 = i0 + n as u32;
            let i3 = i2 + 1;
            // Counter-clockwise when viewed from +Y
            indices.push(i0);
            indices.push(i2);
            indices.push(i1);
            indices.push(i1);
            indices.push(i2);
            indices.push(i3);
        }
    }

    // Add downward edge skirts along N, S, W, E edges
    let skirt_drop = match lod {
        TerrainLod::Lod0 => 2.5,
        TerrainLod::Lod1 => 4.5,
        TerrainLod::Lod2 => 8.0,
        TerrainLod::Lod3 => 14.0,
    };

    let mut add_skirt_edge = |edge_indices: Vec<usize>, flip_winding: bool| {
        let base_skirt = positions.len() as u32;
        for &vi in &edge_indices {
            let mut p = positions[vi];
            p[1] -= skirt_drop;
            positions.push(p);
            normals.push(normals[vi]);
            uvs.push(uvs[vi]);
            colors.push(colors[vi]);
        }
        for k in 0..(edge_indices.len() - 1) {
            let t0 = edge_indices[k] as u32;
            let t1 = edge_indices[k + 1] as u32;
            let b0 = base_skirt + k as u32;
            let b1 = base_skirt + k as u32 + 1;
            if flip_winding {
                indices.extend_from_slice(&[t0, b0, t1, t1, b0, b1]);
            } else {
                indices.extend_from_slice(&[t0, t1, b0, t1, b1, b0]);
            }
        }
    };

    // North edge (gz = 0, x = 0..n)
    add_skirt_edge((0..n).collect(), true);
    // South edge (gz = sub, x = 0..n)
    add_skirt_edge((0..n).map(|gx| sub * n + gx).collect(), false);
    // West edge (gx = 0, z = 0..n)
    add_skirt_edge((0..n).map(|gz| gz * n).collect(), false);
    // East edge (gx = sub, z = 0..n)
    add_skirt_edge((0..n).map(|gz| gz * n + sub).collect(), true);

    let before_stats = analyze_vertex_cache(&indices, positions.len(), 16, 0, 0);
    let mut optimized_indices = vec![0u32; indices.len()];
    optimize_vertex_cache(&mut optimized_indices, &indices, positions.len());
    let after_stats = analyze_vertex_cache(&optimized_indices, positions.len(), 16, 0, 0);

    let stats = MeshOptStats {
        vertex_count: positions.len(),
        triangle_count: optimized_indices.len() / 3,
        acmr_before: before_stats.acmr,
        acmr_after: after_stats.acmr,
        atvr_before: before_stats.atvr,
        atvr_after: after_stats.atvr,
    };

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(optimized_indices));

    (mesh, stats)
}
