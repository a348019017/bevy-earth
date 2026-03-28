//! 大气层效果
//! 
//! 基于 Rayleigh 和 Mie 散射的大气层渲染

/// 大气层 Shader 参数
#[derive(Debug, Clone)]
pub struct AtmosphereShader {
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
}

impl Default for AtmosphereShader {
    fn default() -> Self {
        Self {
            scattering_strength: 1.0,
            // 大气散射颜色（天空蓝）
            rayleigh_scattering: [5.8e-6, 13.5e-6, 33.1e-6],
            mie_scattering: 21e-6,
            atmosphere_radius: 6471000.0,
            earth_radius: 6371000.0,
            sun_intensity: 22.0,
        }
    }
}

/// 大气层 Shader 代码
pub const ATMOSPHERE_VERTEX_SHADER: &str = r#"
varying vec3 v_worldPosition;
varying vec3 v_viewDirection;
varying vec3 v_normal;

void main() {
    v_worldPosition = (modelMatrix * vec4(position, 1.0)).xyz;
    v_normal = normalize(normalMatrix * normal);
    v_viewDirection = normalize(cameraPosition - v_worldPosition);
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}
"#;

pub const ATMOSPHERE_FRAGMENT_SHADER: &str = r#"
uniform vec3 u_rayleighScattering;
uniform float u_mieScattering;
uniform float u_atmosphereRadius;
uniform float u_earthRadius;
uniform vec3 u_sunDirection;
uniform float u_sunIntensity;

varying vec3 v_worldPosition;
varying vec3 v_viewDirection;
varying vec3 v_normal;

// Rayleigh 相位函数
float rayleighPhase(float cosTheta) {
    return (3.0 / (16.0 * 3.14159265)) * (1.0 + cosTheta * cosTheta);
}

// Mie 相位函数
float miePhase(float cosTheta) {
    float g = 0.76;
    float g2 = g * g;
    float denom = 1.0 + g2 - 2.0 * g * cosTheta;
    return (3.0 / (8.0 * 3.14159265)) * ((1.0 - g2) / (2.0 + g2)) * (1.0 + cosTheta * cosTheta) / pow(denom, 1.5);
}

// 计算大气层厚度
float computeOpticalDepth(vec3 ray, vec3 samplePoint, float radius) {
    vec3 dir = samplePoint - ray;
    float b = dot(dir, ray);
    float c = dot(ray, ray) - radius * radius;
    float delta = b * b - c;
    
    if (delta < 0.0) return 0.0;
    
    float t = -b - sqrt(delta);
    return t / radius;
}

void main() {
    vec3 viewDir = normalize(v_viewDirection);
    vec3 sunDir = normalize(u_sunDirection);
    
    float cosTheta = dot(viewDir, sunDir);
    
    // 计算视线与大气层的交点
    vec3 origin = vec3(0.0);
    float rayLength = 10000000.0;
    
    // 简化的大气散射计算
    float rayleigh = rayleighPhase(cosTheta);
    float mie = miePhase(cosTheta);
    
    // 大气颜色（基于太阳角度）
    float sunAngle = max(0.0, dot(sunDir, vec3(0.0, 1.0, 0.0)));
    vec3 atmosphereColor = mix(
        vec3(0.4, 0.6, 1.0),  // 蓝色天空
        vec3(0.8, 0.5, 0.3),  // 日落橙红
        1.0 - sunAngle
    );
    
    // 计算大气层边缘
    float atmosphereDensity = pow(1.0 - abs(dot(v_normal, viewDir)), 2.0);
    
    vec3 finalColor = atmosphereColor * atmosphereDensity * 0.5;
    
    gl_FragColor = vec4(finalColor, atmosphereDensity * 0.8);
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