//! 海洋渲染系统
//! 
//! 支持水体法线贴图、海洋反射效果、水体波浪动画

use bevy::prelude::*;

/// 海洋材质配置
#[derive(Debug, Clone, Component)]
pub struct OceanMaterial {
    /// 水体颜色
    pub water_color: Color,
    /// 深水颜色
    pub deep_color: Color,
    /// 水体透明度
    pub opacity: f32,
    /// 法线贴图强度
    pub normal_strength: f32,
    /// 波浪高度
    pub wave_height: f32,
    /// 波浪速度
    pub wave_speed: f32,
    /// 反射强度
    pub reflection_strength: f32,
    /// 镜面高光强度
    pub specular_strength: f32,
    /// 水体闪烁强度
    pub sparkle_intensity: f32,
    /// 是否启用反射
    pub enable_reflection: bool,
}

impl Default for OceanMaterial {
    fn default() -> Self {
        Self {
            water_color: Color::rgb(0.0, 0.3, 0.5),
            deep_color: Color::rgb(0.0, 0.05, 0.1),
            opacity: 0.85,
            normal_strength: 1.0,
            wave_height: 0.5,
            wave_speed: 1.0,
            reflection_strength: 0.5,
            specular_strength: 2.0,
            sparkle_intensity: 0.3,
            enable_reflection: true,
        }
    }
}

/// 海洋 Wave 参数
#[derive(Debug, Clone, Component)]
pub struct OceanWaves {
    /// 波浪方向数组
    pub directions: Vec<Vec2>,
    /// 波浪陡度
    pub steepness: f32,
    /// 波浪波长
    pub wavelength: f32,
}

impl Default for OceanWaves {
    fn default() -> Self {
        Self {
            directions: vec![
                Vec2::new(1.0, 0.0),
                Vec2::new(0.0, 1.0),
                Vec2::new(0.7, 0.7),
            ],
            steepness: 0.25,
            wavelength: 60.0,
        }
    }
}

/// 海洋 Vertex Shader
pub const OCEAN_VERTEX_SHADER: &str = r#"
precision highp float;

uniform float u_time;
uniform float u_waveHeight;
uniform float u_waveSpeed;

varying vec3 v_worldPosition;
varying vec3 v_viewDirection;
varying vec3 v_normal;
varying vec2 v_uv;
varying float v_waveHeight;

// 简单的正弦波浪
float wave(vec2 position, vec2 direction, float steepness, float wavelength, float time) {
    float k = 2.0 * 3.14159265 / wavelength;
    float c = sqrt(9.8 / k);
    float f = k * (dot(direction, position) - c * time);
    float a = steepness / k;
    
    return a * sin(f);
}

// Gerstner 波浪（更真实的波浪）
vec3 gerstnerWave(vec2 position, vec2 direction, float steepness, float wavelength, float time, float height) {
    float k = 2.0 * 3.14159265 / wavelength;
    float c = sqrt(9.8 / k);
    float f = k * (dot(normalize(direction), position) - c * time);
    float a = steepness / k;
    
    return vec3(
        direction.x * (a * cos(f)),
        height * a * sin(f),
        direction.y * (a * cos(f))
    );
}

void main() {
    v_uv = uv;
    v_normal = normalize(normalMatrix * normal);
    
    vec3 pos = position;
    
    // 应用波浪动画
    float time = u_time * u_waveSpeed;
    vec3 waveOffset = vec3(0.0);
    
    // 叠加多个波浪
    waveOffset += gerstnerWave(pos.xz, vec2(1.0, 0.0), 0.15, 60.0, time, u_waveHeight);
    waveOffset += gerstnerWave(pos.xz, vec2(0.0, 1.0), 0.1, 31.0, time * 1.1, u_waveHeight * 0.8);
    waveOffset += gerstnerWave(pos.xz, vec2(0.7, 0.7), 0.08, 18.0, time * 0.9, u_waveHeight * 0.5);
    
    pos += waveOffset;
    v_waveHeight = waveOffset.y;
    
    vec4 worldPosition = modelMatrix * vec4(pos, 1.0);
    v_worldPosition = worldPosition.xyz;
    v_viewDirection = normalize(cameraPosition - worldPosition.xyz);
    
    // 计算波浪法线（扰动）
    vec3 tangent = vec3(1.0, 0.0, 0.0);
    vec3 bitangent = vec3(0.0, 0.0, 1.0);
    
    gl_Position = projectionMatrix * viewMatrix * worldPosition;
}
"#;

/// 海洋 Fragment Shader - 带法线贴图和反射
pub const OCEAN_FRAGMENT_SHADER: &str = r#"
precision highp float;

uniform vec3 u_waterColor;
uniform vec3 u_deepColor;
uniform float u_opacity;
uniform float u_normalStrength;
uniform float u_reflectionStrength;
uniform float u_specularStrength;
uniform float u_sparkleIntensity;
uniform vec3 u_sunDirection;
uniform float u_sunIntensity;
uniform samplerCube u_reflectionMap;
uniform bool u_enableReflection;
uniform float u_time;

varying vec3 v_worldPosition;
varying vec3 v_viewDirection;
varying vec3 v_normal;
varying vec2 v_uv;
varying float v_waveHeight;

const float PI = 3.14159265359;

// 简化的噪声函数
float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    
    float a = hash(i);
    float b = hash(i + vec2(1.0, 0.0));
    float c = hash(i + vec2(0.0, 1.0));
    float d = hash(i + vec2(1.0, 1.0));
    
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// 法线贴图生成
vec3 getWaveNormal(vec2 uv, float time) {
    float scale = 50.0;
    vec2 p = uv * scale;
    
    float n1 = noise(p + time * 0.5);
    float n2 = noise(p + vec2(1.0, 0.0) + time * 0.3);
    float n3 = noise(p + vec2(0.0, 1.0) + time * 0.4);
    
    vec3 normal = normalize(vec3(
        (n1 - n2) * u_normalStrength,
        1.0,
        (n1 - n3) * u_normalStrength
    ));
    
    return normal;
}

// 菲涅尔效果
float fresnel(vec3 viewDir, vec3 normal) {
    float cosTheta = clamp(dot(viewDir, normal), 0.0, 1.0);
    float f0 = 0.02; // 水的 F0
    return f0 + (1.0 - f0) * pow(1.0 - cosTheta, 5.0);
}

// 太阳高光
float sunSpecular(vec3 viewDir, vec3 normal, vec3 sunDir) {
    vec3 halfDir = normalize(viewDir + sunDir);
    float spec = pow(max(dot(normal, halfDir), 0.0), 256.0);
    return spec;
}

// 水面闪烁
float waterSparkle(vec2 uv, vec3 viewDir, vec3 normal, float time) {
    vec2 sparkUV = uv * 200.0 + time * 2.0;
    float spark = noise(sparkUV);
    spark = pow(spark, 20.0);
    
    float viewDot = max(dot(viewDir, normal), 0.0);
    return spark * viewDot * u_sparkleIntensity;
}

void main() {
    vec3 viewDir = normalize(v_viewDirection);
    vec3 normal = normalize(v_normal);
    vec3 sunDir = normalize(u_sunDirection);
    
    // 生成波浪法线扰动
    vec3 waveNormal = getWaveNormal(v_uv, u_time);
    normal = normalize(normal + waveNormal * 0.3 * u_normalStrength);
    
    // 基础水色 - 基于波浪高度混合
    float depth = smoothstep(-1.0, 1.0, v_waveHeight);
    vec3 waterCol = mix(u_deepColor, u_waterColor, depth);
    
    // 反射
    vec3 reflection = vec3(0.0);
    if (u_enableReflection) {
        vec3 reflectDir = reflect(-viewDir, normal);
        reflection = textureCube(u_reflectionMap, reflectDir).rgb;
    }
    
    // 菲涅尔混合
    float fresnelFactor = fresnel(viewDir, normal);
    waterCol = mix(waterCol, reflection, fresnelFactor * u_reflectionStrength);
    
    // 太阳高光
    float specular = sunSpecular(viewDir, normal, sunDir);
    vec3 specularColor = vec3(1.0, 0.95, 0.8) * specular * u_specularStrength * u_sunIntensity;
    
    // 水面闪烁
    float sparkle = waterSparkle(v_uv, viewDir, normal, u_time);
    vec3 sparkleColor = vec3(1.0) * sparkle;
    
    // 边缘高光（波浪尖端）
    float edgeHighlight = smoothstep(0.3, 0.8, v_waveHeight) * 0.3;
    
    // 组合最终颜色
    vec3 finalColor = waterCol + specularColor + sparkleColor + edgeHighlight * u_waterColor;
    
    // 深度透明度
    float alpha = u_opacity;
    alpha = mix(alpha, 1.0, fresnelFactor * 0.5);
    
    gl_FragColor = vec4(finalColor, alpha);
}
"#;

/// 海洋配置组件
#[derive(Debug, Clone, Component)]
pub struct Ocean {
    /// 海洋半径（米）
    pub radius: f64,
    /// 海洋厚度（米）
    pub thickness: f64,
    /// 是否显示
    pub visible: bool,
}

impl Default for Ocean {
    fn default() -> Self {
        use crate::utils::constants::EARTH_RADIUS_METERS;
        Self {
            radius: EARTH_RADIUS_METERS,
            thickness: 100.0,
            visible: true,
        }
    }
}

/// 水体遮罩数据
#[derive(Debug, Clone)]
pub struct WaterMask {
    /// 遮罩数据（每个字节代表一个区域是否水域）
    pub data: Vec<u8>,
    /// 宽度
    pub width: u32,
    /// 高度
    pub height: u32,
}

impl WaterMask {
    /// 创建空的水体遮罩
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            data: vec![0u8; (width * height) as usize],
            width,
            height,
        }
    }
    
    /// 判断指定经纬度是否为水域
    pub fn is_water(&self, lat: f64, lon: f64) -> bool {
        // 简化的经纬度到遮罩坐标转换
        let x = ((lon + 180.0) / 360.0 * self.width as f64) as u32;
        let y = ((90.0 - lat) / 180.0 * self.height as f64) as u32;
        
        let x = x.min(self.width - 1);
        let y = y.min(self.height - 1);
        
        let index = (y * self.width + x) as usize;
        self.data.get(index).copied().unwrap_or(0) != 0
    }
    
    /// 设置指定经纬度为水域/陆地
    pub fn set(&mut self, lat: f64, lon: f64, is_water: bool) {
        let x = ((lon + 180.0) / 360.0 * self.width as f64) as u32;
        let y = ((90.0 - lat) / 180.0 * self.height as f64) as u32;
        
        if x < self.width && y < self.height {
            let index = (y * self.width + x) as usize;
            self.data[index] = if is_water { 1 } else { 0 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_water_mask() {
        let mut mask = WaterMask::new(360, 180);
        
        // 设置太平洋区域为水域
        mask.set(0.0, -150.0, true);
        
        assert!(mask.is_water(0.0, -150.0));
        assert!(!mask.is_water(0.0, 0.0));
    }
}