//! 大气层效果
//! 
//! 基于 Rayleigh 和 Mie 散射的大气层渲染，支持日夜变化和地面大气效果

use bevy::prelude::*;

/// 大气层 Shader 参数
#[derive(Debug, Clone, Component)]
pub struct AtmosphereShader {
    /// 是否启用日照光照（日夜变化）
    pub enable_lighting: bool,
    /// 是否显示地面大气
    pub show_ground_atmosphere: bool,
    /// 散射强度
    pub scattering_strength: f32,
    ///  Rayleigh 散射系数（RGB）
    pub rayleigh_scattering: [f32; 3],
    /// Mie 散射系数
    pub mie_scattering: f32,
    /// 大气层半径（米）
    pub atmosphere_radius: f32,
    /// 地球半径（米）
    pub earth_radius: f32,
    /// 太阳强度
    pub sun_intensity: f32,
    /// 太阳方向（归一化）
    pub sun_direction: Vec3,
}

impl Default for AtmosphereShader {
    fn default() -> Self {
        use crate::utils::constants::EARTH_RADIUS_METERS;
        Self {
            enable_lighting: true,
            show_ground_atmosphere: true,
            scattering_strength: 1.0,
            // 大气散射颜色（天空蓝）
            rayleigh_scattering: [5.8e-6, 13.5e-6, 33.1e-6],
            mie_scattering: 21e-6,
            atmosphere_radius: (EARTH_RADIUS_METERS + 100000.0) as f32,
            earth_radius: EARTH_RADIUS_METERS as f32,
            sun_intensity: 22.0,
            // 太阳默认方向（从东方升起）
            sun_direction: Vec3::new(0.5, 0.3, 0.5).normalize(),
        }
    }
}

/// 更新太阳方向（基于时间）
impl AtmosphereShader {
    /// 根据本地时间更新太阳方向
    /// hour: 0-24 小时
    pub fn update_sun_direction(&mut self, hour: f32) {
        let angle = (hour - 12.0) / 12.0 * std::f32::consts::PI;
        self.sun_direction = Vec3::new(
            angle.cos() * 0.5,
            angle.sin().max(0.0),
            0.5,
        ).normalize();
    }
    
    /// 设置自定义太阳方向
    pub fn set_sun_direction(&mut self, direction: Vec3) {
        self.sun_direction = direction.normalize();
    }
}

/// 大气层 Vertex Shader - 支持日夜变化
pub const ATMOSPHERE_VERTEX_SHADER: &str = r#"
varying vec3 v_worldPosition;
varying vec3 v_viewDirection;
varying vec3 v_normal;
varying vec3 v_localPosition;

void main() {
    v_worldPosition = (modelMatrix * vec4(position, 1.0)).xyz;
    v_localPosition = position;
    v_normal = normalize(normalMatrix * normal);
    v_viewDirection = normalize(cameraPosition - v_worldPosition);
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}
"#;

/// 大气层 Fragment Shader - 支持 enableLighting 和 showGroundAtmosphere
pub const ATMOSPHERE_FRAGMENT_SHADER: &str = r#"
precision highp float;

uniform vec3 u_rayleighScattering;
uniform float u_mieScattering;
uniform float u_atmosphereRadius;
uniform float u_earthRadius;
uniform vec3 u_sunDirection;
uniform float u_sunIntensity;
uniform float u_scatteringStrength;
uniform bool u_enableLighting;
uniform bool u_showGroundAtmosphere;

varying vec3 v_worldPosition;
varying vec3 v_viewDirection;
varying vec3 v_normal;
varying vec3 v_localPosition;

// 常量
const float PI = 3.14159265359;

// Rayleigh 相位函数 - 各向同性散射
float rayleighPhase(float cosTheta) {
    return (3.0 / (16.0 * PI)) * (1.0 + cosTheta * cosTheta);
}

// Mie 相位函数 - Henyey-Greenstein 相位函数
float miePhase(float cosTheta) {
    float g = 0.76;
    float g2 = g * g;
    float denom = 1.0 + g2 - 2.0 * g * cosTheta;
    return (3.0 / (8.0 * PI)) * ((1.0 - g2) / (2.0 + g2)) * (1.0 + cosTheta * cosTheta) / pow(denom, 1.5);
}

// 大气密度函数
float atmosphereDensity(vec3 position, float radius) {
    float height = length(position) - u_earthRadius;
    float scaleHeight = 8000.0; // 大气标高约 8km
    return exp(-height / scaleHeight);
}

// 计算光线与球体交点
float raySphereIntersect(vec3 rayOrigin, vec3 rayDir, float radius) {
    float a = dot(rayDir, rayDir);
    float b = 2.0 * dot(rayDir, rayOrigin);
    float c = dot(rayOrigin, rayOrigin) - radius * radius;
    float d = b * b - 4.0 * a * c;
    
    if (d < 0.0) return -1.0;
    return (-b - sqrt(d)) / (2.0 * a);
}

// 简化的散射计算
vec3 computeScattering(vec3 viewDir, vec3 sunDir) {
    float cosTheta = dot(viewDir, sunDir);
    
    float rayleigh = rayleighPhase(cosTheta);
    float mie = miePhase(cosTheta);
    
    // 大气颜色基于 Rayleigh 散射
    vec3 rayleighColor = u_rayleighScattering * rayleigh * u_sunIntensity;
    vec3 mieColor = vec3(u_mieScattering) * mie * u_sunIntensity;
    
    return (rayleighColor + mieColor) * u_scatteringStrength;
}

// 获取日夜颜色
vec3 getDayNightColor(vec3 baseColor, vec3 nightColor, float sunAngle) {
    // 夜间区域使用夜间颜色
    float nightFactor = 1.0 - smoothstep(-0.2, 0.3, sunAngle);
    return mix(baseColor, nightColor, nightFactor);
}

void main() {
    vec3 viewDir = normalize(v_viewDirection);
    vec3 sunDir = normalize(u_sunDirection);
    vec3 normal = normalize(v_normal);
    
    float sunAngle = dot(sunDir, vec3(0.0, 1.0, 0.0));
    
    // 基础散射计算
    vec3 scattering = computeScattering(viewDir, sunDir);
    
    // 计算大气层边缘（ Fresnel 效果）
    float viewDot = dot(normal, viewDir);
    float atmosphereDensity = pow(1.0 - abs(viewDot), 3.0);
    
    // 日夜变化颜色
    vec3 dayColor = vec3(0.4, 0.6, 1.0);  // 蓝天
    vec3 sunsetColor = vec3(0.9, 0.5, 0.3); // 日落
    vec3 nightColor = vec3(0.02, 0.02, 0.08); // 夜晚
    
    // 根据太阳角度混合颜色
    float t = clamp(sunAngle, 0.0, 1.0);
    vec3 skyColor = mix(sunsetColor, dayColor, t);
    
    // 夜间效果
    if (u_enableLighting) {
        // 日照模式下应用日夜变化
        float nightFactor = 1.0 - smoothstep(-0.1, 0.2, sunAngle);
        skyColor = mix(skyColor, nightColor, nightFactor * 0.7);
    }
    
    // 地面大气效果（地面雾气）
    vec3 groundAtmosphere = vec3(0.0);
    if (u_showGroundAtmosphere) {
        // 地面视角的大气雾效
        float groundFog = atmosphereDensity * 0.3;
        
        // 太阳在地平线附近时，大气更明显
        float horizonGlow = 1.0 - abs(sunAngle);
        horizonGlow = pow(horizonGlow, 3.0);
        
        vec3 horizonColor = vec3(0.9, 0.7, 0.5);
        groundAtmosphere = horizonColor * horizonGlow * groundFog;
    }
    
    // 组合最终颜色
    vec3 finalColor = (scattering + skyColor * 0.5) * atmosphereDensity + groundAtmosphere;
    
    // 边缘衰减
    float alpha = atmosphereDensity * 0.8 + groundAtmosphere.r * 0.5;
    alpha = clamp(alpha, 0.0, 0.9);
    
    gl_FragColor = vec4(finalColor, alpha);
}
"#;

/// 地面大气 Fragment Shader - 专门用于地面附近的大气效果
pub const GROUND_ATMOSPHERE_FRAGMENT_SHADER: &str = r#"
precision highp float;

uniform vec3 u_sunDirection;
uniform float u_sunIntensity;
uniform bool u_enableLighting;

varying vec3 v_worldPosition;
varying vec3 v_viewDirection;
varying vec3 v_normal;

const float PI = 3.14159265359;

// 指数雾效
float exponentialFog(float distance, float density) {
    return 1.0 - exp(-distance * density);
}

// Rayleigh 相位函数
float rayleighPhase(float cosTheta) {
    return (3.0 / (16.0 * PI)) * (1.0 + cosTheta * cosTheta);
}

void main() {
    vec3 viewDir = normalize(v_viewDirection);
    vec3 sunDir = normalize(u_sunDirection);
    vec3 normal = normalize(v_normal);
    
    float sunAngle = dot(sunDir, vec3(0.0, 1.0, 0.0));
    float cosTheta = dot(viewDir, sunDir);
    
    // 地平线雾效
    float horizonFactor = 1.0 - abs(dot(normal, viewDir));
    horizonFactor = pow(horizonFactor, 2.0);
    
    // 雾颜色
    vec3 fogColor;
    if (u_enableLighting) {
        // 白天雾颜色
        float t = clamp(sunAngle, 0.0, 1.0);
        vec3 dayFog = vec3(0.7, 0.8, 0.95);
        vec3 sunsetFog = vec3(0.9, 0.6, 0.4);
        vec3 nightFog = vec3(0.05, 0.05, 0.1);
        
        fogColor = mix(sunsetFog, dayFog, t);
        
        // 夜间混合
        float nightFactor = 1.0 - smoothstep(-0.1, 0.2, sunAngle);
        fogColor = mix(fogColor, nightFog, nightFactor * 0.8);
    } else {
        fogColor = vec3(0.7, 0.8, 0.95);
    }
    
    // 添加太阳方向的后向散射光晕
    float backscatter = rayleighPhase(-cosTheta);
    vec3 sunGlow = vec3(1.0, 0.9, 0.7) * backscatter * u_sunIntensity * 0.1;
    
    vec3 finalColor = fogColor * horizonFactor + sunGlow * horizonFactor;
    float alpha = horizonFactor * 0.6;
    
    gl_FragColor = vec4(finalColor, alpha);
}
"#;

/// 星空背景
#[derive(Debug, Clone)]
pub struct SkyBox {
    pub stars_density: f32,
    pub stars_brightness: f32,
    pub milky_way_brightness: f32,
}

impl Default for SkyBox {
    fn default() -> Self {
        Self {
            stars_density: 0.0001,
            stars_brightness: 1.0,
            milky_way_brightness: 0.3,
        }
    }
}