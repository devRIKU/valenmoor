use serde::{Deserialize, Serialize};

/// Current schema version for deterministic world generation configs.
pub const WORLD_CONFIG_SCHEMA_VERSION: u32 = 1;

/// Versioned, deterministic world generation configuration.
///
/// Hierarchy: World -> Regions -> Subregions -> Terrain Tiles -> Chunks.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorldConfig {
    pub schema_version: u32,
    pub world_name: String,
    pub seed: u64,
    /// Size of a continental Region edge in meters (e.g. 4096.0m).
    pub region_size_meters: f64,
    /// Size of a Subregion edge in meters (e.g. 1024.0m).
    pub subregion_size_meters: f64,
    /// Size of a Terrain Tile edge in meters (e.g. 256.0m).
    pub tile_size_meters: f64,
    /// Size of a streaming Chunk edge in meters (e.g. 64.0m).
    pub chunk_size_meters: f64,
    /// Global sea level in meters.
    pub sea_level_meters: f32,
    /// Maximum alpine elevation above sea level in meters.
    pub max_elevation_meters: f32,
}

impl Default for WorldConfig {
    fn default() -> Self {
        Self {
            schema_version: WORLD_CONFIG_SCHEMA_VERSION,
            world_name: "Valenmoor: Crown of the Pale Coast".to_string(),
            seed: 0x5641_4C45_4E4D_4F52, // "VALENMOR"
            region_size_meters: 4096.0,
            subregion_size_meters: 1024.0,
            tile_size_meters: 256.0,
            chunk_size_meters: 64.0,
            sea_level_meters: 0.0,
            max_elevation_meters: 340.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    UnsupportedSchemaVersion(u32),
    InvalidHierarchyScale(&'static str),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::UnsupportedSchemaVersion(v) => {
                write!(f, "unsupported world config schema version: {v}")
            }
            ConfigError::InvalidHierarchyScale(msg) => write!(f, "invalid hierarchy scale: {msg}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl WorldConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.schema_version != WORLD_CONFIG_SCHEMA_VERSION {
            return Err(ConfigError::UnsupportedSchemaVersion(self.schema_version));
        }
        if self.chunk_size_meters <= 0.0
            || self.tile_size_meters < self.chunk_size_meters
            || self.subregion_size_meters < self.tile_size_meters
            || self.region_size_meters < self.subregion_size_meters
        {
            return Err(ConfigError::InvalidHierarchyScale(
                "hierarchy sizes must strictly ascend: chunk <= tile <= subregion <= region",
            ));
        }
        let chunks_per_tile = self.tile_size_meters / self.chunk_size_meters;
        let tiles_per_subregion = self.subregion_size_meters / self.tile_size_meters;
        let subregions_per_region = self.region_size_meters / self.subregion_size_meters;
        if (chunks_per_tile.fract()).abs() > 1e-6
            || (tiles_per_subregion.fract()).abs() > 1e-6
            || (subregions_per_region.fract()).abs() > 1e-6
        {
            return Err(ConfigError::InvalidHierarchyScale(
                "each hierarchy level must be an exact integer multiple of its child level",
            ));
        }
        Ok(())
    }

    pub fn chunks_per_tile_axis(&self) -> i32 {
        (self.tile_size_meters / self.chunk_size_meters).round() as i32
    }

    pub fn tiles_per_subregion_axis(&self) -> i32 {
        (self.subregion_size_meters / self.tile_size_meters).round() as i32
    }

    pub fn subregions_per_region_axis(&self) -> i32 {
        (self.region_size_meters / self.subregion_size_meters).round() as i32
    }

    pub fn chunks_per_region_axis(&self) -> i32 {
        (self.region_size_meters / self.chunk_size_meters).round() as i32
    }
}
