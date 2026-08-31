//! 后处理效果系统
//!
//! 提供 Bloom、景深（DOF）等后处理效果

use bevy::prelude::*;

/// 后处理效果类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostProcessEffect {
    None,
    Bloom,
    DepthOfField,
    Both,
}

/// Bloom 效果参数
#[derive(Debug, Clone, Component)]
pub struct BloomEffect {
    /// 是否启用
    pub enabled: bool,
    /// 强度
    pub intensity: f32,
    /// 阈值（只有超过此亮度的像素才会发光）
    pub threshold: f32,
    /// 模糊半径
    pub blur_radius: f32,
    /// 迭代次数
    pub iterations: u32,
}

impl Default for BloomEffect {
    fn default() -> Self {
        Self {
            enabled: true,
            intensity: 0.5,
            threshold: 0.8,
            blur_radius: 4.0,
            iterations: 5,
        }
    }
}

impl BloomEffect {
    /// 创建新的 Bloom 效果
    pub fn new(intensity: f32, threshold: f32) -> Self {
        Self {
            intensity,
            threshold,
            ..default()
        }
    }

    /// 设置强度
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.clamp(0.0, 2.0);
        self
    }

    /// 设置阈值
    pub fn with_threshold(mut self, threshold: f32) -> Self {
        self.threshold = threshold.clamp(0.0, 1.0);
        self
    }
}

/// 景深（DOF）效果参数
#[derive(Debug, Clone, Component)]
pub struct DepthOfFieldEffect {
    /// 是否启用
    pub enabled: bool,
    /// 焦距（从相机到清晰平面的距离）
    pub focal_distance: f32,
    /// 焦距范围（清晰区域的深度范围）
    pub focal_range: f32,
    /// 光圈大小（值越大背景越模糊）
    pub aperture: f32,
    /// 最大模糊半径
    pub max_blur: f32,
}

impl Default for DepthOfFieldEffect {
    fn default() -> Self {
        Self {
            enabled: false,
            focal_distance: 10.0,
            focal_range: 5.0,
            aperture: 2.8,
            max_blur: 4.0,
        }
    }
}

impl DepthOfFieldEffect {
    /// 创建新的 DOF 效果
    pub fn new(focal_distance: f32, focal_range: f32) -> Self {
        Self {
            focal_distance,
            focal_range,
            ..default()
        }
    }

    /// 设置焦距
    pub fn with_focal_distance(mut self, distance: f32) -> Self {
        self.focal_distance = distance.max(0.1);
        self
    }

    /// 设置光圈
    pub fn with_aperture(mut self, aperture: f32) -> Self {
        self.aperture = aperture.clamp(1.0, 16.0);
        self
    }
}

/// 后处理管线配置
#[derive(Resource, Default)]
pub struct PostProcessPipeline {
    /// 当前启用的效果
    pub active_effects: PostProcessEffect,
    /// Bloom 参数
    pub bloom: BloomEffect,
    /// DOF 参数
    pub depth_of_field: DepthOfFieldEffect,
    /// 是否需要重新构建管线
    pub dirty: bool,
}

impl PostProcessPipeline {
    pub fn new() -> Self {
        Self::default()
    }

    /// 启用 Bloom
    pub fn enable_bloom(&mut self, intensity: f32, threshold: f32) {
        self.bloom = BloomEffect::new(intensity, threshold);
        self.bloom.enabled = true;
        self.active_effects = match self.active_effects {
            PostProcessEffect::None => PostProcessEffect::Bloom,
            PostProcessEffect::Bloom => PostProcessEffect::Bloom,
            PostProcessEffect::DepthOfField => PostProcessEffect::Both,
            PostProcessEffect::Both => PostProcessEffect::Both,
        };
        self.dirty = true;
    }

    /// 禁用 Bloom
    pub fn disable_bloom(&mut self) {
        self.bloom.enabled = false;
        self.active_effects = match self.active_effects {
            PostProcessEffect::Bloom => PostProcessEffect::None,
            PostProcessEffect::Both => PostProcessEffect::DepthOfField,
            other => other,
        };
        self.dirty = true;
    }

    /// 启用景深
    pub fn enable_dof(&mut self, focal_distance: f32, focal_range: f32) {
        self.depth_of_field = DepthOfFieldEffect::new(focal_distance, focal_range);
        self.depth_of_field.enabled = true;
        self.active_effects = match self.active_effects {
            PostProcessEffect::None => PostProcessEffect::DepthOfField,
            PostProcessEffect::DepthOfField => PostProcessEffect::DepthOfField,
            PostProcessEffect::Bloom => PostProcessEffect::Both,
            PostProcessEffect::Both => PostProcessEffect::Both,
        };
        self.dirty = true;
    }

    /// 禁用景深
    pub fn disable_dof(&mut self) {
        self.depth_of_field.enabled = false;
        self.active_effects = match self.active_effects {
            PostProcessEffect::DepthOfField => PostProcessEffect::None,
            PostProcessEffect::Both => PostProcessEffect::Bloom,
            other => other,
        };
        self.dirty = true;
    }
}

/// Bloom Vertex Shader
pub const BLOOM_VERTEX_SHADER: &str = r#"
varying vec2 v_texCoord;

void main() {
    v_texCoord = uv;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}
"#;

/// Bloom Extract Shader - 提取高亮区域
pub const BLOOM_EXTRACT_SHADER: &str = r#"
precision highp float;

uniform sampler2D t_diffuse;
uniform float u_threshold;

varying vec2 v_texCoord;

void main() {
    vec4 color = texture2D(t_diffuse, v_texCoord);
    float brightness = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    
    if (brightness > u_threshold) {
        gl_FragColor = color;
    } else {
        gl_FragColor = vec4(0.0);
    }
}
"#;

/// Bloom Blur Shader - 高斯模糊
pub const BLOOM_BLUR_SHADER: &str = r#"
precision highp float;

uniform sampler2D t_diffuse;
uniform vec2 u_direction;
uniform vec2 u_resolution;

varying vec2 v_texCoord;

void main() {
    vec2 texelSize = 1.0 / u_resolution;
    vec4 result = vec4(0.0);
    
    // 9-tap 高斯模糊
    float weights[5];
    weights[0] = 0.227027;
    weights[1] = 0.1945946;
    weights[2] = 0.1216216;
    weights[3] = 0.054054;
    weights[4] = 0.016216;
    
    result += texture2D(t_diffuse, v_texCoord) * weights[0];
    
    for (int i = 1; i < 5; i++) {
        vec2 offset = u_direction * texelSize * float(i);
        result += texture2D(t_diffuse, v_texCoord + offset) * weights[i];
        result += texture2D(t_diffuse, v_texCoord - offset) * weights[i];
    }
    
    gl_FragColor = result;
}
"#;

/// Bloom Composite Shader - 合成
pub const BLOOM_COMPOSITE_SHADER: &str = r#"
precision highp float;

uniform sampler2D t_diffuse;
uniform sampler2D t_bloom;
uniform float u_intensity;

varying vec2 v_texCoord;

void main() {
    vec4 original = texture2D(t_diffuse, v_texCoord);
    vec4 bloom = texture2D(t_bloom, v_texCoord);
    
    gl_FragColor = original + bloom * u_intensity;
}
"#;

/// DOF Shader - 景深效果
pub const DOF_SHADER: &str = r#"
precision highp float;

uniform sampler2D t_diffuse;
uniform sampler2D t_depth;
uniform float u_focalDistance;
uniform float u_focalRange;
uniform float u_maxBlur;
uniform vec2 u_resolution;
uniform float u_near;
uniform float u_far;

varying vec2 v_texCoord;

float getDepth(vec2 coord) {
    float depth = texture2D(t_depth, coord).x;
    // 线性化深度
    float z = depth * 2.0 - 1.0;
    return (2.0 * u_near * u_far) / (u_far + u_near - z * (u_far - u_near));
}

float getBlurSize(float depth) {
    float factor = abs(depth - u_focalDistance);
    return clamp(factor / u_focalRange, 0.0, 1.0) * u_maxBlur;
}

void main() {
    float depth = getDepth(v_texCoord);
    float blurSize = getBlurSize(depth);
    
    vec2 texelSize = 1.0 / u_resolution;
    vec4 color = texture2D(t_diffuse, v_texCoord);
    vec4 sum = color;
    
    // 简单的散景模糊
    int samples = 0;
    for (float x = -4.0; x <= 4.0; x += 1.0) {
        for (float y = -4.0; y <= 4.0; y += 1.0) {
            vec2 offset = vec2(x, y) * texelSize * blurSize;
            sum += texture2D(t_diffuse, v_texCoord + offset);
            samples += 1;
        }
    }
    
    gl_FragColor = sum / float(samples);
}
"#;