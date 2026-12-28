use serde::{Deserialize, Serialize};
use world_core::QualityTier;

/// Isolated runtime startup overrides detected from browser query params or native env/args.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformBootConfig {
    pub platform_name: &'static str,
    pub is_browser: bool,
    pub requested_backend: Option<String>,
    pub requested_quality: Option<QualityTier>,
    pub initial_waypoint: usize,
    pub headless_smoke_frames: Option<u32>,
}

/// Telemetry snapshot published to the host (JS `window.__GAME_TELEMETRY__` on Web,
/// structured log/file on Native) for automated browser & native verification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeTelemetry {
    pub platform: String,
    pub graphics_backend: String,
    pub adapter_name: String,
    pub device_type: String,
    pub quality_tier: String,
    pub render_scale: f32,
    pub region_name: String,
    pub biome_name: String,
    pub world_pos_meters: [f64; 3],
    pub big_space_cell: [i64; 3],
    pub big_space_local: [f32; 3],
    pub resident_chunks: usize,
    pub streaming_memory_kib: usize,
    pub avg_fps: f32,
    pub p50_ms: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub total_frames: u64,
    pub supports_compute: bool,
    pub supports_indirect: bool,
    pub supports_atmosphere: bool,
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use super::*;
    use wasm_bindgen::prelude::*;

    pub fn detect_boot_config() -> PlatformBootConfig {
        let mut requested_backend = None;
        let mut requested_quality = None;
        let mut initial_waypoint = 0usize;
        let mut headless_smoke_frames = None;

        if let Some(win) = web_sys::window() {
            if let Ok(search) = win.location().search() {
                for pair in search.trim_start_matches('?').split('&') {
                    if let Some((k, v)) = pair.split_once('=') {
                        match k {
                            "backend" if !v.is_empty() => {
                                requested_backend = Some(v.to_ascii_lowercase());
                            }
                            "quality" => {
                                requested_quality = QualityTier::from_str_insensitive(v);
                            }
                            "waypoint" => {
                                if let Ok(idx) = v.parse::<usize>() {
                                    initial_waypoint = idx;
                                }
                            }
                            "smokeFrames" => {
                                if let Ok(n) = v.parse::<u32>() {
                                    headless_smoke_frames = Some(n);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        PlatformBootConfig {
            platform_name: "WebAssembly (Browser)",
            is_browser: true,
            requested_backend,
            requested_quality,
            initial_waypoint,
            headless_smoke_frames,
        }
    }

    pub fn publish_telemetry(telemetry: &RuntimeTelemetry) {
        if let Some(win) = web_sys::window() {
            if let Ok(json) = serde_json::to_string(telemetry) {
                let _ = js_sys::Reflect::set(
                    &win,
                    &JsValue::from_str("__GAME_TELEMETRY_JSON__"),
                    &JsValue::from_str(&json),
                );
                if let Ok(parsed) = js_sys::JSON::parse(&json) {
                    let _ = js_sys::Reflect::set(
                        &win,
                        &JsValue::from_str("__GAME_TELEMETRY__"),
                        &parsed,
                    );
                }
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::*;

    pub fn detect_boot_config() -> PlatformBootConfig {
        let mut requested_backend = std::env::var("VALENMOOR_BACKEND").ok();
        let mut requested_quality = std::env::var("VALENMOOR_QUALITY")
            .ok()
            .and_then(|s| QualityTier::from_str_insensitive(&s));
        let mut initial_waypoint = std::env::var("VALENMOOR_WAYPOINT")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        let mut headless_smoke_frames = std::env::var("VALENMOOR_SMOKE_FRAMES")
            .ok()
            .and_then(|s| s.parse::<u32>().ok());

        let args: Vec<String> = std::env::args().collect();
        let mut i = 1;
        while i < args.len() {
            match args[i].as_str() {
                "--backend" if i + 1 < args.len() => {
                    requested_backend = Some(args[i + 1].clone());
                    i += 2;
                }
                "--quality" if i + 1 < args.len() => {
                    requested_quality = QualityTier::from_str_insensitive(&args[i + 1]);
                    i += 2;
                }
                "--waypoint" if i + 1 < args.len() => {
                    if let Ok(w) = args[i + 1].parse() {
                        initial_waypoint = w;
                    }
                    i += 2;
                }
                "--smoke-frames" if i + 1 < args.len() => {
                    headless_smoke_frames = args[i + 1].parse().ok();
                    i += 2;
                }
                _ => i += 1,
            }
        }

        let platform_name = if cfg!(target_os = "windows") {
            "Native (Windows)"
        } else if cfg!(target_os = "macos") {
            "Native (macOS)"
        } else if cfg!(target_os = "linux") {
            "Native (Linux)"
        } else if cfg!(target_os = "android") {
            "Native (Android)"
        } else if cfg!(target_os = "ios") {
            "Native (iOS)"
        } else {
            "Native (Other)"
        };

        PlatformBootConfig {
            platform_name,
            is_browser: false,
            requested_backend,
            requested_quality,
            initial_waypoint,
            headless_smoke_frames,
        }
    }

    pub fn publish_telemetry(_telemetry: &RuntimeTelemetry) {
        // Native telemetry is logged periodically or written by smoke harness if requested.
    }
}

pub fn detect_boot_config() -> PlatformBootConfig {
    #[cfg(target_arch = "wasm32")]
    {
        browser::detect_boot_config()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::detect_boot_config()
    }
}

pub fn publish_telemetry(telemetry: &RuntimeTelemetry) {
    #[cfg(target_arch = "wasm32")]
    {
        browser::publish_telemetry(telemetry);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::publish_telemetry(telemetry);
    }
}
