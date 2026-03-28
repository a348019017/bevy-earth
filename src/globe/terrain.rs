//! 地形系统 - 高度图加载和渲染

use bevy::prelude::*;

/// 地形瓦片
#[derive(Component, Debug, Clone)]
pub struct TerrainTile {
    pub x: u32,
    pub y: u32,
    pub level: u32,
    pub height_data: Vec<f32>,
    pub width: u32,
    pub height: u32,
}

impl TerrainTile {
    pub fn new(x: u32, y: u32, level: u32) -> Self {
        Self {
            x,
            y,
            level,
            height_data: Vec::new(),
            width: 0,
            height: 0,
        }
    }

    /// 从高度图数据创建
    pub fn from_heightmap(x: u32, y: u32, level: u32, data: Vec<f32>, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            level,
            height_data: data,
            width,
            height,
        }
    }

    /// 获取指定位置的高度（双线性插值）
    pub fn get_height(&self, u: f32, v: f32) -> f32 {
        if self.height_data.is_empty() {
            return 0.0;
        }

        let w = self.width as f32;
        let h = self.height as f32;

        let x = (u * (w - 1.0)).clamp(0.0, w - 1.0);
        let y = (v * (h - 1.0)).clamp(0.0, h - 1.0);

        let x0 = x.floor() as usize;
        let y0 = y.floor() as usize;
        let x1 = (x0 + 1).min(self.width as usize - 1);
        let y1 = (y0 + 1).min(self.height as usize - 1);

        let xf = x.fract();
        let yf = y.fract();

        let i00 = y0 * self.width as usize + x0;
        let i01 = y0 * self.width as usize + x1;
        let i10 = y1 * self.width as usize + x0;
        let i11 = y1 * self.width as usize + x1;

        let h00 = self.height_data.get(i00).copied().unwrap_or(0.0);
        let h01 = self.height_data.get(i01).copied().unwrap_or(0.0);
        let h10 = self.height_data.get(i10).copied().unwrap_or(0.0);
        let h11 = self.height_data.get(i11).copied().unwrap_or(0.0);

        // 双线性插值
        let h0 = h00 * (1.0 - xf) + h01 * xf;
        let h1 = h10 * (1.0 - xf) + h11 * xf;

        h0 * (1.0 - yf) + h1 * yf
    }
}

/// 地形提供商
pub struct TerrainProvider {
    pub url_template: String,
    pub ellipsoid: crate::core::Ellipsoid,
    pub height_scale: f64,
    pub maximum_geometric_error: f64,
}

impl Default for TerrainProvider {
    fn default() -> Self {
        Self {
            url_template: String::new(),
            ellipsoid: crate::core::WGS84,
            height_scale: 1.0,
            maximum_geometric_error: 0.0,
        }
    }
}

impl TerrainProvider {
    pub fn new(url_template: impl Into<String>) -> Self {
        Self {
            url_template: url_template.into(),
            ..Default::default()
        }
    }

    /// 获取地形瓦片 URL
    pub fn get_tile_url(&self, x: u32, y: u32, level: u32) -> String {
        self.url_template
            .replace("{z}", &level.to_string())
            .replace("{x}", &x.to_string())
            .replace("{y}", &y.to_string())
    }

    /// 计算指定位置的地形高度
    pub fn get_height(&self, latitude: f64, longitude: f64) -> f64 {
        // 简化实现：返回 0
        // 实际需要加载高度图并插值
        0.0
    }
}

/// 地形加载请求
#[derive(Debug, Clone)]
pub struct TerrainRequest {
    pub x: u32,
    pub y: u32,
    pub level: u32,
}

/// 预设地形提供商
pub mod presets {
    use super::*;

    /// 谷歌地形
    pub fn google_terrain() -> TerrainProvider {
        TerrainProvider::new(
            "https://mt1.google.com/vt/lyrs=t&x={x}&y={y}&z={z}"
        )
    }

    /// 天地图地形
    pub fn tianditu_terrain(token: &str) -> TerrainProvider {
        TerrainProvider::new(
            format!("https://t0.tianditu.gov.cn/ter_w/matrix{{z}}/{{y}}/{{x}}.png?tk={}", token)
        )
    }

    /// 阿里云地形（示例）
    pub fn aliyun_terrain() -> TerrainProvider {
        TerrainProvider::new(
            "https://dgm{}s0.glb.chinamass.com.cn/terrain/{z}/{x}/{y}.png"
        )
    }
}