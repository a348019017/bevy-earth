//! 完整大气层和光照系统 - 基于 Cesium Atmosphere

use bevy::prelude::*;

/// 大气层参数（与 Cesium Atmosphere 对应）
#[derive(Debug, Clone, Component)]
pub struct Atmosphere {
    /// 太阳方向
    pub sun_direction: Vec3,
    /// 大气层半径（米）
    pub atmosphere_radius: f64,
    /// 地球半径（米）
    pub earth_radius: f64,
    /// Rayleigh 散射系数
    pub rayleigh_scattering: Vec3,
    /// Mie 散射系数
    pub mie_scattering: f64,
    /// Mie 定向 G
    pub mie_g: f64,
    /// 大气层强度
    pub intensity: f64,
    /// 是否启用
    pub enabled: bool,
}

impl Default for Atmosphere {
    fn default() -> Self {
        use crate::utils::constants::EARTH_RADIUS_METERS;
        Self {
            sun_direction: Vec3::new(0.5, 0.5, 0.5).normalize(),
            atmosphere_radius: EARTH_RADIUS_METERS + 100000.0,
            earth_radius: EARTH_RADIUS_METERS,
            // 天空蓝色 Rayleigh 散射
            rayleigh_scattering: Vec3::new(5.8e-6, 13.5e-6, 33.1e-6),
            // 白色 Mie 散射
            mie_scattering: 21e-6,
            // Henyey-Greenstein G 参数
            mie_g: 0.76,
            intensity: 1.0,
            enabled: true,
        }
    }
}

impl Atmosphere {
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置太阳方向
    pub fn with_sun_direction(mut self, direction: Vec3) -> Self {
        self.sun_direction = direction.normalize();
        self
    }

    /// 设置大气层厚度
    pub fn with_atmosphere_height(mut self, height: f64) -> Self {
        self.atmosphere_radius = self.earth_radius + height;
        self
    }

    /// 设置散射强度
    pub fn with_intensity(mut self, intensity: f64) -> Self {
        self.intensity = intensity;
        self
    }
}

/// 天空盒组件
#[derive(Component)]
pub struct SkyBox {
    pub stars_density: f32,
    pub stars_brightness: f32,
    pub milky_way_brightness: f32,
    pub haze_color: Color,
    pub haze_density: f32,
}

impl Default for SkyBox {
    fn default() -> Self {
        Self {
            stars_density: 0.0001,
            stars_brightness: 1.0,
            milky_way_brightness: 0.3,
            haze_color: Color::rgb(0.5, 0.6, 0.8),
            haze_density: 0.0,
        }
    }
}

impl SkyBox {
    pub fn with_stars_density(mut self, density: f32) -> Self {
        self.stars_density = density;
        self
    }
}

/// 光照系统资源
#[derive(Resource)]
pub struct LightingConfig {
    pub ambient_intensity: f32,
    pub sun_intensity: f32,
    pub enable_shadows: bool,
    pub shadow_quality: ShadowQuality,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadowQuality {
    Low,
    Medium,
    High,
    Ultra,
}

impl Default for LightingConfig {
    fn default() -> Self {
        Self {
            ambient_intensity: 0.3,
            sun_intensity: 1.0,
            enable_shadows: false,
            shadow_quality: ShadowQuality::Medium,
        }
    }
}

/// 太阳位置计算
pub fn compute_sun_position(time: f64) -> Vec3 {
    // 简化：基于时间计算太阳位置
    // 实际需要更精确的天文计算
    let angle = time * 0.1; // 每10秒一圈
    Vec3::new(
        angle.cos(),
        0.3, // 保持一定高度
        angle.sin()
    ).normalize()
}

/// 大气层 Shader 参数
pub fn get_atmosphere_uniforms(atmosphere: &Atmosphere) -> AtmosphereUniforms {
    AtmosphereUniforms {
        rayleigh_scattering: atmosphere.rayleigh_scattering * atmosphere.intensity as f32,
        mie_scattering: atmosphere.mie_scattering * atmosphere.intensity as f32,
        mie_g: atmosphere.mie_g,
        atmosphere_radius: atmosphere.atmosphere_radius as f32,
        earth_radius: atmosphere.earth_radius as f32,
        sun_direction: atmosphere.sun_direction,
    }
}

#[derive(Debug, Clone)]
pub struct AtmosphereUniforms {
    pub rayleigh_scattering: Vec3,
    pub mie_scattering: f32,
    pub mie_g: f64,
    pub atmosphere_radius: f32,
    pub earth_radius: f32,
    pub sun_direction: Vec3,
}