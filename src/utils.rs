//! 实用工具函数

use glam::{DVec2, DVec3, Vec2, Vec3};

/// 角度转换为弧度
pub fn deg_to_rad(degrees: f64) -> f64 {
    degrees * std::f64::consts::PI / 180.0
}

/// 弧度转换为角度
pub fn rad_to_deg(radians: f64) -> f64 {
    radians * 180.0 / std::f64::consts::PI
}

/// 线性插值
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// 双线性插值
pub fn bilinear_interpolate(
    v00: f64, v01: f64,
    v10: f64, v11: f64,
    tx: f64, ty: f64,
) -> f64 {
    let v0 = lerp(v00, v01, tx);
    let v1 = lerp(v10, v11, tx);
    lerp(v0, v1, ty)
}

/// 平滑步进（用于光照过渡）
pub fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 缓动函数
pub mod easing {
    pub fn ease_in_out_cubic(t: f64) -> f64 {
        if t < 0.5 {
            4.0 * t * t * t
        } else {
            1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
        }
    }

    pub fn ease_out_cubic(t: f64) -> f64 {
        1.0 - (1.0 - t).powi(3)
    }

    pub fn ease_in_cubic(t: f64) -> f64 {
        t.powi(3)
    }
}

/// 坐标转换工具
pub mod transform {
    use super::*;
    
    /// 屏幕坐标转标准化设备坐标（NDC）
    pub fn screen_to_ndc(screen_x: f64, screen_y: f64, width: f64, height: f64) -> Vec2 {
        Vec2::new(
            (screen_x / width) * 2.0 - 1.0,
            1.0 - (screen_y / height) * 2.0
        )
    }
    
    /// NDC 转屏幕坐标
    pub fn ndc_to_screen(ndc_x: f64, ndc_y: f64, width: f64, height: f64) -> Vec2 {
        Vec2::new(
            (ndc_x + 1.0) * width / 2.0,
            (1.0 - ndc_y) * height / 2.0
        )
    }
}

/// 数学常量
pub mod constants {
    pub const EARTH_RADIUS_METERS: f64 = 6371000.0;
    pub const METERS_TO_KILOMETERS: f64 = 0.001;
    pub const DEGREES_TO_RADIANS: f64 = std::f64::consts::PI / 180.0;
    pub const RADIANS_TO_DEGREES: f64 = 180.0 / std::f64::consts::PI;
}