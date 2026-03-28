//! 材质系统

use bevy::prelude::*;
use bevy::render::render_resource::*;

/// 地球材质
#[derive(Resource, Asset, Reflect)]
pub struct EarthMaterial {
    pub base_color: Color,
    pub day_texture: Option<Handle<Image>>,
    pub night_texture: Option<Handle<Image>>,
    pub specular_texture: Option<Handle<Image>>,
    pub clouds_texture: Option<Handle<Image>>,
    pub bump_texture: Option<Handle<Image>>,
}

impl Default for EarthMaterial {
    fn default() -> Self {
        Self {
            base_color: Color::rgb(0.2, 0.4, 0.8),
            day_texture: None,
            night_texture: None,
            specular_texture: None,
            clouds_texture: None,
            bump_texture: None,
        }
    }
}

/// 大气层参数
#[derive(Debug, Clone)]
pub struct AtmosphereParams {
    /// 大气层厚度（米）
    pub atmosphere_height: f64,
    /// 散射系数 - Rayleigh
    pub rayleigh_coefficient: Vec3,
    /// 散射系数 - Mie
    pub mie_coefficient: f64,
    /// 太阳方向
    pub sun_direction: Vec3,
    /// 大气层颜色
    pub atmosphere_color: Color,
}

impl Default for AtmosphereParams {
    fn default() -> Self {
        Self {
            atmosphere_height: 80000.0,
            rayleigh_coefficient: Vec3::new(5.8e-6, 13.5e-6, 33.1e-6),
            mie_coefficient: 21e-6,
            sun_direction: Vec3::new(0.0, 0.0, 1.0),
            atmosphere_color: Color::rgb(0.4, 0.6, 1.0),
        }
    }
}

/// 地形材质参数
#[derive(Debug, Clone)]
pub struct TerrainParams {
    pub min_height: f64,
    pub max_height: f64,
    pub height_exaggeration: f64,
    pub slope_exaggeration: f64,
}

impl Default for TerrainParams {
    fn default() -> Self {
        Self {
            min_height: 0.0,
            max_height: 9000.0,
            height_exaggeration: 1.0,
            slope_exaggeration: 1.0,
        }
    }
}

/// 纹理图层配置
#[derive(Debug, Clone)]
pub struct ImageryLayer {
    pub url: String,
    pub name: String,
    pub alpha: f32,
    pub show: bool,
}

impl ImageryLayer {
    pub fn new(url: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            name: name.into(),
            alpha: 1.0,
            show: true,
        }
    }

    pub fn with_alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha;
        self
    }
}

/// 瓦片加载状态
#[derive(Debug, Clone, PartialEq)]
pub enum TileLoadState {
    None,
    Loading,
    Loaded,
    Failed(String),
}