use bevy::image::CompressedImageFormatSupport;
use bevy::prelude::*;
use bevy::render::renderer::{RenderAdapterInfo, RenderDevice};
use serde::{Deserialize, Serialize};
use world_core::{FrameTimeMonitor, QualityProfile, QualityTier};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphicsBackendKind {
    WebGpu,
    WebGl2,
    Vulkan,
    Dx12,
    Metal,
    CpuSoftware,
    Unknown,
}

impl GraphicsBackendKind {
    pub fn as_str(self) -> &'static str {
        match self {
            GraphicsBackendKind::WebGpu => "WebGPU",
            GraphicsBackendKind::WebGl2 => "WebGL2",
            GraphicsBackendKind::Vulkan => "Vulkan",
            GraphicsBackendKind::Dx12 => "DirectX 12",
            GraphicsBackendKind::Metal => "Metal",
            GraphicsBackendKind::CpuSoftware => "CPU Software",
            GraphicsBackendKind::Unknown => "Unknown",
        }
    }
}

/// Detected runtime GPU & wgpu capability profile driving graceful graphics fallbacks.
#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
pub struct GraphicsCapabilities {
    pub backend: GraphicsBackendKind,
    pub adapter_name: String,
    pub device_type: String,
    pub max_texture_dimension_2d: u32,
    pub max_uniform_buffer_binding_size: u64,
    pub supports_compute: bool,
    pub supports_indirect: bool,
    pub supports_multi_draw_indirect: bool,
    pub supports_atmosphere_scattering: bool,
    pub supports_bc_or_etc_compression: bool,
    pub recommended_tier: QualityTier,
}

impl GraphicsCapabilities {
    pub fn probe(
        adapter_info: &RenderAdapterInfo,
        device: &RenderDevice,
        compressed_formats: Option<&CompressedImageFormatSupport>,
    ) -> Self {
        let limits = device.limits();
        let features = device.features();

        let is_cpu = matches!(adapter_info.device_type, wgpu::DeviceType::Cpu);
        let backend = if is_cpu && !cfg!(target_arch = "wasm32") {
            GraphicsBackendKind::CpuSoftware
        } else {
            match adapter_info.backend {
                wgpu::Backend::BrowserWebGpu => GraphicsBackendKind::WebGpu,
                wgpu::Backend::Gl => GraphicsBackendKind::WebGl2,
                wgpu::Backend::Vulkan => GraphicsBackendKind::Vulkan,
                wgpu::Backend::Dx12 => GraphicsBackendKind::Dx12,
                wgpu::Backend::Metal => GraphicsBackendKind::Metal,
                _ => GraphicsBackendKind::Unknown,
            }
        };

        let is_webgl2 = matches!(backend, GraphicsBackendKind::WebGl2);
        let supports_compute = !is_webgl2 && limits.max_compute_workgroups_per_dimension > 0;
        let supports_indirect = !is_webgl2;
        let supports_multi_draw_indirect =
            features.contains(wgpu::Features::MULTI_DRAW_INDIRECT);

        // Bevy's physical Atmosphere LUT pipeline relies on compute/storage textures not present on WebGL2.
        let supports_atmosphere_scattering = !is_webgl2
            && !is_cpu
            && limits.max_storage_textures_per_shader_stage >= 1;

        let supports_bc_or_etc_compression = compressed_formats
            .map(|c| !c.0.is_empty())
            .unwrap_or(false);

        let recommended_tier = if is_cpu || is_webgl2 {
            QualityTier::Entry
        } else if matches!(adapter_info.device_type, wgpu::DeviceType::IntegratedGpu)
            || matches!(backend, GraphicsBackendKind::WebGpu)
        {
            QualityTier::Balanced
        } else {
            QualityTier::High
        };

        Self {
            backend,
            adapter_name: adapter_info.name.clone(),
            device_type: format!("{:?}", adapter_info.device_type),
            max_texture_dimension_2d: limits.max_texture_dimension_2d,
            max_uniform_buffer_binding_size: limits.max_uniform_buffer_binding_size,
            supports_compute,
            supports_indirect,
            supports_multi_draw_indirect,
            supports_atmosphere_scattering,
            supports_bc_or_etc_compression,
            recommended_tier,
        }
    }
}

/// Active runtime quality configuration, dynamic resolution scale, and frame-time monitor.
#[derive(Resource, Debug, Clone)]
pub struct ActiveQualityState {
    pub profile: QualityProfile,
    pub dynamic_render_scale: f32,
    pub adaptive_resolution_enabled: bool,
    pub monitor: FrameTimeMonitor,
    pub last_scale_adjust_time: f32,
}

impl ActiveQualityState {
    pub fn from_tier(tier: QualityTier, supports_atmosphere: bool) -> Self {
        let mut profile = QualityProfile::for_tier(tier);
        if !supports_atmosphere {
            profile.enable_atmosphere_scattering = false;
        }
        let dynamic_render_scale = profile.render_scale;
        Self {
            profile,
            dynamic_render_scale,
            adaptive_resolution_enabled: true,
            monitor: FrameTimeMonitor::new(180),
            last_scale_adjust_time: 0.0,
        }
    }

    pub fn set_tier(&mut self, tier: QualityTier, supports_atmosphere: bool) {
        let mut profile = QualityProfile::for_tier(tier);
        if !supports_atmosphere {
            profile.enable_atmosphere_scattering = false;
        }
        self.dynamic_render_scale = profile.render_scale;
        self.profile = profile;
    }
}

pub fn probe_capabilities_system(
    mut commands: Commands,
    adapter_info: Res<RenderAdapterInfo>,
    device: Res<RenderDevice>,
    compressed: Option<Res<CompressedImageFormatSupport>>,
    existing: Option<Res<GraphicsCapabilities>>,
    requested_tier: Option<Res<RequestedQualityTier>>,
) {
    if existing.is_some() {
        return;
    }
    let caps = GraphicsCapabilities::probe(&adapter_info, &device, compressed.as_deref());
    let chosen_tier = requested_tier
        .and_then(|r| r.0)
        .unwrap_or(caps.recommended_tier);
    info!(
        "Graphics Capabilities: backend={}, adapter='{}', device_type={}, compute={}, indirect={}, atmosphere={}, tier={}",
        caps.backend.as_str(),
        caps.adapter_name,
        caps.device_type,
        caps.supports_compute,
        caps.supports_indirect,
        caps.supports_atmosphere_scattering,
        chosen_tier.as_str(),
    );
    let quality_state = ActiveQualityState::from_tier(chosen_tier, caps.supports_atmosphere_scattering);
    commands.insert_resource(caps);
    commands.insert_resource(quality_state);
}

#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct RequestedQualityTier(pub Option<QualityTier>);
