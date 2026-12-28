use crate::config::WorldConfig;
use serde::{Deserialize, Serialize};

/// Global region index in the continental grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RegionId {
    pub x: i32,
    pub z: i32,
}

/// Global subregion index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SubregionId {
    pub x: i32,
    pub z: i32,
}

/// Global terrain tile index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TileId {
    pub x: i32,
    pub z: i32,
}

/// Global chunk index (unit of runtime terrain streaming).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct ChunkId {
    pub x: i32,
    pub z: i32,
}

impl ChunkId {
    pub fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    pub fn chebyshev_distance(self, other: Self) -> i32 {
        (self.x - other.x).abs().max((self.z - other.z).abs())
    }

    pub fn world_origin_xz(self, config: &WorldConfig) -> (f64, f64) {
        (
            self.x as f64 * config.chunk_size_meters,
            self.z as f64 * config.chunk_size_meters,
        )
    }

    pub fn world_center_xz(self, config: &WorldConfig) -> (f64, f64) {
        let half = config.chunk_size_meters * 0.5;
        (
            self.x as f64 * config.chunk_size_meters + half,
            self.z as f64 * config.chunk_size_meters + half,
        )
    }

    pub fn from_world_xz(x: f64, z: f64, config: &WorldConfig) -> Self {
        Self {
            x: (x / config.chunk_size_meters).floor() as i32,
            z: (z / config.chunk_size_meters).floor() as i32,
        }
    }

    pub fn tile_id(self, config: &WorldConfig) -> TileId {
        let k = config.chunks_per_tile_axis();
        TileId {
            x: self.x.div_euclid(k),
            z: self.z.div_euclid(k),
        }
    }

    pub fn subregion_id(self, config: &WorldConfig) -> SubregionId {
        let k = config.chunks_per_tile_axis() * config.tiles_per_subregion_axis();
        SubregionId {
            x: self.x.div_euclid(k),
            z: self.z.div_euclid(k),
        }
    }

    pub fn region_id(self, config: &WorldConfig) -> RegionId {
        let k = config.chunks_per_region_axis();
        RegionId {
            x: self.x.div_euclid(k),
            z: self.z.div_euclid(k),
        }
    }
}

impl RegionId {
    pub fn from_world_xz(x: f64, z: f64, config: &WorldConfig) -> Self {
        Self {
            x: (x / config.region_size_meters).floor() as i32,
            z: (z / config.region_size_meters).floor() as i32,
        }
    }

    pub fn metadata(self) -> RegionDescriptor {
        match (self.x, self.z) {
            (0, 0) => RegionDescriptor {
                id: self,
                name: "Emerald Shire",
                archetype: RegionArchetype::RiverValleyHeartland,
                climate_temp_offset: 0.08,
                climate_moisture_offset: 0.14,
                elevation_bias: 12.0,
            },
            (1, 0) => RegionDescriptor {
                id: self,
                name: "Highpass Citadel",
                archetype: RegionArchetype::AlpineCrags,
                climate_temp_offset: -0.14,
                climate_moisture_offset: 0.04,
                elevation_bias: 72.0,
            },
            (0, 1) => RegionDescriptor {
                id: self,
                name: "Sunken Coast",
                archetype: RegionArchetype::CoastalFjord,
                climate_temp_offset: 0.12,
                climate_moisture_offset: 0.24,
                elevation_bias: -18.0,
            },
            (1, 1) => RegionDescriptor {
                id: self,
                name: "Frostpeak Crown",
                archetype: RegionArchetype::GlacialHighlands,
                climate_temp_offset: -0.34,
                climate_moisture_offset: -0.05,
                elevation_bias: 108.0,
            },
            _ => RegionDescriptor {
                id: self,
                name: "Outer Marches",
                archetype: RegionArchetype::FrontierWilds,
                climate_temp_offset: 0.0,
                climate_moisture_offset: 0.0,
                elevation_bias: 0.0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RegionArchetype {
    RiverValleyHeartland,
    AlpineCrags,
    CoastalFjord,
    GlacialHighlands,
    FrontierWilds,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RegionDescriptor {
    pub id: RegionId,
    pub name: &'static str,
    pub archetype: RegionArchetype,
    pub climate_temp_offset: f32,
    pub climate_moisture_offset: f32,
    pub elevation_bias: f32,
}

/// High-precision 96-bit world coordinate (`i64` grid cell + `f32` local offset).
///
/// Maps 1:1 onto `big_space::Grid` + `CellCoord` + `Transform` so that local
/// rendering transforms stay within `[-cell_size/2, cell_size/2]` regardless
/// of how many kilometers the camera travels from the global origin.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WorldCoord {
    pub cell: [i64; 3],
    pub local: [f32; 3],
    pub cell_size: f32,
}

impl WorldCoord {
    pub fn from_meters(pos: [f64; 3], cell_size: f32) -> Self {
        let cs = cell_size as f64;
        let mut cell = [0i64; 3];
        let mut local = [0.0f32; 3];
        for i in 0..3 {
            let c = (pos[i] / cs).round() as i64;
            cell[i] = c;
            local[i] = (pos[i] - c as f64 * cs) as f32;
        }
        Self {
            cell,
            local,
            cell_size,
        }
    }

    pub fn to_meters(self) -> [f64; 3] {
        let cs = self.cell_size as f64;
        [
            self.cell[0] as f64 * cs + self.local[0] as f64,
            self.cell[1] as f64 * cs + self.local[1] as f64,
            self.cell[2] as f64 * cs + self.local[2] as f64,
        ]
    }

    /// Computes a camera-relative 32-bit offset from `origin`, avoiding
    /// catastrophic floating-point cancellation at extreme distances.
    pub fn relative_to(self, origin: Self) -> [f32; 3] {
        debug_assert!((self.cell_size - origin.cell_size).abs() < 1e-4);
        let cs = self.cell_size as f64;
        [
            ((self.cell[0] - origin.cell[0]) as f64 * cs + (self.local[0] - origin.local[0]) as f64)
                as f32,
            ((self.cell[1] - origin.cell[1]) as f64 * cs + (self.local[1] - origin.local[1]) as f64)
                as f32,
            ((self.cell[2] - origin.cell[2]) as f64 * cs + (self.local[2] - origin.local[2]) as f64)
                as f32,
        ]
    }
}

/// Named region waypoints for exploration and automated testing across interconnected regions.
#[derive(Debug, Clone, Copy)]
pub struct RegionWaypoint {
    pub label: &'static str,
    pub region: RegionId,
    pub world_xz: [f64; 2],
    pub look_yaw_deg: f32,
}

pub fn default_region_waypoints(config: &WorldConfig) -> [RegionWaypoint; 4] {
    let r = config.region_size_meters;
    [
        RegionWaypoint {
            label: "Emerald Shire (Valenkeep Overlook)",
            region: RegionId { x: 0, z: 0 },
            world_xz: [r * 0.35, r * 0.38],
            look_yaw_deg: -35.0,
        },
        RegionWaypoint {
            label: "Highpass Citadel (Viaduct Approach)",
            region: RegionId { x: 1, z: 0 },
            world_xz: [r * 1.25, r * 0.42],
            look_yaw_deg: -115.0,
        },
        RegionWaypoint {
            label: "Sunken Coast (Beacon Fjord)",
            region: RegionId { x: 0, z: 1 },
            world_xz: [r * 0.45, r * 1.28],
            look_yaw_deg: 25.0,
        },
        RegionWaypoint {
            label: "Frostpeak Crown (Glacial Monoliths)",
            region: RegionId { x: 1, z: 1 },
            world_xz: [r * 1.38, r * 1.35],
            look_yaw_deg: -145.0,
        },
    ]
}
