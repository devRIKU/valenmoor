use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BiomeId {
    SunlitCoast,
    RiverBasin,
    EmeraldLowlands,
    AncientWeald,
    GoldenSteppe,
    HighlandCrags,
    GlacialPeaks,
}

impl BiomeId {
    pub fn display_name(self) -> &'static str {
        match self {
            BiomeId::SunlitCoast => "Sunlit Coast",
            BiomeId::RiverBasin => "River Basin",
            BiomeId::EmeraldLowlands => "Emerald Lowlands",
            BiomeId::AncientWeald => "Ancient Weald",
            BiomeId::GoldenSteppe => "Golden Steppe",
            BiomeId::HighlandCrags => "Highland Crags",
            BiomeId::GlacialPeaks => "Glacial Peaks",
        }
    }

    /// Stylised medieval-fantasy albedo palette (linear RGB approximation in sRGB 0..1 space).
    /// Tuned for rich painterly contrast with warm sunlit greens, ochre grass, pale limestone,
    /// and cool atmospheric slate.
    pub fn ground_albedo_srgb(self) -> [f32; 3] {
        match self {
            BiomeId::SunlitCoast => [0.76, 0.70, 0.54],     // Warm pale dune sand & shell grit
            BiomeId::RiverBasin => [0.24, 0.43, 0.27],      // Lush fertile moss-meadow
            BiomeId::EmeraldLowlands => [0.28, 0.50, 0.24], // Sunlit highland turf
            BiomeId::AncientWeald => [0.19, 0.36, 0.21],    // Deep forest floor
            BiomeId::GoldenSteppe => [0.58, 0.52, 0.25],    // Warm wheat & dry heath
            BiomeId::HighlandCrags => [0.44, 0.43, 0.41],   // Weathered pale limestone
            BiomeId::GlacialPeaks => [0.86, 0.90, 0.95],    // Crisp alpine snowpack
        }
    }

    pub fn cliff_albedo_srgb(self) -> [f32; 3] {
        match self {
            BiomeId::SunlitCoast => [0.52, 0.47, 0.40],
            BiomeId::GlacialPeaks => [0.50, 0.55, 0.62],
            _ => [0.43, 0.41, 0.38], // Warm medieval limestone / granite cliff
        }
    }

    pub fn tree_density(self) -> f32 {
        match self {
            BiomeId::AncientWeald => 0.95,
            BiomeId::EmeraldLowlands => 0.45,
            BiomeId::RiverBasin => 0.40,
            BiomeId::HighlandCrags => 0.20,
            BiomeId::GoldenSteppe => 0.12,
            BiomeId::SunlitCoast => 0.08,
            BiomeId::GlacialPeaks => 0.03,
        }
    }
}

pub fn classify_biome(
    height_above_sea: f32,
    slope: f32,
    moisture: f32,
    temperature: f32,
    river_depth: f32,
) -> BiomeId {
    if river_depth > 0.35 && height_above_sea < 80.0 {
        return BiomeId::RiverBasin;
    }
    if height_above_sea < 4.5 {
        return BiomeId::SunlitCoast;
    }
    if height_above_sea > 175.0 || (height_above_sea > 120.0 && temperature < 0.28) {
        return BiomeId::GlacialPeaks;
    }
    if height_above_sea > 105.0 || slope > 0.58 {
        return BiomeId::HighlandCrags;
    }
    if moisture > 0.60 && temperature > 0.35 {
        return BiomeId::AncientWeald;
    }
    if moisture < 0.40 && temperature > 0.48 {
        return BiomeId::GoldenSteppe;
    }
    BiomeId::EmeraldLowlands
}
