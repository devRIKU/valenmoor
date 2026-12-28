use crate::terrain_mesh::compute_terrain_vertex_color;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use world_core::WorldGenerator;

/// Builds a concentric geometry clipmap ring mesh (`inner_radius..outer_radius`) centered at
/// `(snap_x, 0, snap_z)` in world meters, allowing distant mountain silhouettes and coastal vistas
/// out to 10+ km with minimal triangles and draw calls.
pub fn build_clipmap_ring_mesh(
    generator: &WorldGenerator,
    snap_x: f64,
    snap_z: f64,
    inner_half_extent: f64,
    outer_half_extent: f64,
    grid_segments: usize,
) -> Mesh {
    let cfg = generator.config();
    let n = grid_segments + 1;
    let step = (outer_half_extent * 2.0) / grid_segments as f64;

    let mut positions = Vec::with_capacity(n * n);
    let mut normals = Vec::with_capacity(n * n);
    let mut uvs = Vec::with_capacity(n * n);
    let mut colors = Vec::with_capacity(n * n);

    for gz in 0..n {
        for gx in 0..n {
            let lx = -outer_half_extent + gx as f64 * step;
            let lz = -outer_half_extent + gz as f64 * step;
            let wx = snap_x + lx;
            let wz = snap_z + lz;
            let s = generator.sample_terrain(wx, wz);

            // Slight downward offset (-0.8m) so detailed streamed chunks always sit cleanly over clipmap seam
            positions.push([lx as f32, s.height - 0.8, lz as f32]);
            normals.push(s.normal);
            uvs.push([gx as f32 / grid_segments as f32, gz as f32 / grid_segments as f32]);
            colors.push(compute_terrain_vertex_color(
                s.height,
                s.slope,
                s.river_depth,
                s.biome,
                cfg.sea_level_meters,
            ));
        }
    }

    let mut indices = Vec::with_capacity(grid_segments * grid_segments * 6);
    for gz in 0..grid_segments {
        for gx in 0..grid_segments {
            let cell_cx = -outer_half_extent + (gx as f64 + 0.5) * step;
            let cell_cz = -outer_half_extent + (gz as f64 + 0.5) * step;
            // Hollow out the inner square covered by finer clipmap rings / streamed chunks
            if cell_cx.abs() < inner_half_extent && cell_cz.abs() < inner_half_extent {
                continue;
            }
            let i0 = (gz * n + gx) as u32;
            let i1 = i0 + 1;
            let i2 = i0 + n as u32;
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}
