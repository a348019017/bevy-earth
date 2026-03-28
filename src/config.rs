//! 地球引擎全局配置

use bevy::prelude::*;

/// 全局引擎配置
#[derive(Resource)]
pub struct EarthEngineConfig {
    // 瓦片配置
    pub max_loading_tiles: usize,
    pub tile_cache_size: usize,
    pub enable_lod: bool,
    
    // 渲染配置  
    pub enable_atmosphere: bool,
    pub enable_shadows: bool,
    pub shadow_quality: super::lighting::ShadowQuality,
    pub antialiasing: Antialiasing,
    
    // 相机配置
    pub default_height: f64,
    pub min_height: f64,
    pub max_height: f64,
    
    // 性能配置
    pub vsync: bool,
    pub target_fps: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Antialiasing {
    None,
    FXAA,
    TAA,
}

impl Default for EarthEngineConfig {
    fn default() -> Self {
        Self {
            // 瓦片
            max_loading_tiles: 16,
            tile_cache_size: 1000,
            enable_lod: true,
            
            // 渲染
            enable_atmosphere: true,
            enable_shadows: false,
            shadow_quality: super::lighting::ShadowQuality::Medium,
            antialiasing: Antialiasing::FXAA,
            
            // 相机
            default_height: 20000000.0,
            min_height: 1000.0,
            max_height: 100000000.0,
            
            // 性能
            vsync: true,
            target_fps: 60,
        }
    }
}

impl EarthEngineConfig {
    pub fn new() -> Self {
        Self::default()
    }

    /// 移动端配置
    pub fn mobile() -> Self {
        Self {
            max_loading_tiles: 8,
            tile_cache_size: 256,
            enable_shadows: false,
            target_fps: 30,
            ..Default::default()
        }
    }

    /// 高性能配置
    pub fn high_performance() -> Self {
        Self {
            max_loading_tiles: 32,
            tile_cache_size: 5000,
            enable_shadows: true,
            antialiasing: Antialiasing::TAA,
            target_fps: 144,
            ..Default::default()
        }
    }
}

/// 预设场景配置
pub mod presets {
    use super::*;

    /// Cesium 风格配置
    pub fn cesium_like() -> EarthEngineConfig {
        EarthEngineConfig {
            max_loading_tiles: 16,
            tile_cache_size: 2000,
            enable_lod: true,
            enable_atmosphere: true,
            enable_shadows: true,
            shadow_quality: super::lighting::ShadowQuality::High,
            default_height: 3000000.0,
            target_fps: 60,
            vsync: true,
            ..Default::default()
        }
    }

    /// 轻量级配置（移动端/低性能）
    pub fn lightweight() -> EarthEngineConfig {
        EarthEngineConfig::mobile()
    }

    /// 高性能配置
    pub fn performance() -> EarthEngineConfig {
        EarthEngineConfig::high_performance()
    }
}