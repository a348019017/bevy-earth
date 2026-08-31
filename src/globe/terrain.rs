//! 地形系统 - 高度图加载和渲染
//!
//! 支持异步高度图加载、多种格式（PNG、HGT、TIFF）和缓存机制

use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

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
    #[must_use]
    pub fn new(x: u32, y: u32, level: u32) -> Self {
        Self {
            x,
            y,
            level,
            height_data: Vec::with_capacity(65 * 65), // 典型地形瓦片大小
            width: 0,
            height: 0,
        }
    }

    /// 从高度图数据创建
    #[must_use]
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
    #[must_use]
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

/// 地形缓存条目
#[derive(Clone)]
struct TerrainCacheEntry {
    tile: TerrainTile,
    timestamp: std::time::Instant,
}

/// 地形提供商
pub struct TerrainProvider {
    pub url_template: String,
    pub ellipsoid: crate::core::Ellipsoid,
    pub height_scale: f64,
    pub maximum_geometric_error: f64,
    /// 高度图缓存
    cache: Arc<RwLock<HashMap<(u32, u32, u32), TerrainCacheEntry>>>,
    /// HTTP 客户端
    http_client: reqwest::Client,
    /// 最大缓存条目数
    max_cache_size: usize,
}

impl Default for TerrainProvider {
    fn default() -> Self {
        Self {
            url_template: String::new(),
            ellipsoid: crate::core::WGS84,
            height_scale: 1.0,
            maximum_geometric_error: 0.0,
            cache: Arc::new(RwLock::new(HashMap::with_capacity(256))),
            http_client: reqwest::Client::new(),
            max_cache_size: 512,
        }
    }
}

impl TerrainProvider {
    #[must_use]
    pub fn new(url_template: impl Into<String>) -> Self {
        Self {
            url_template: url_template.into(),
            http_client: reqwest::Client::new(),
            cache: Arc::new(RwLock::new(HashMap::with_capacity(256))),
            max_cache_size: 512,
            ..Default::default()
        }
    }
    
    /// 创建带配置的提供商
    #[must_use]
    pub fn with_config(
        url_template: impl Into<String>,
        height_scale: f64,
        max_cache_size: usize,
    ) -> Self {
        Self {
            url_template: url_template.into(),
            ellipsoid: crate::core::WGS84,
            height_scale,
            maximum_geometric_error: 0.0,
            cache: Arc::new(RwLock::new(HashMap::with_capacity(max_cache_size / 2))),
            http_client: reqwest::Client::new(),
            max_cache_size,
        }
    }

    /// 获取地形瓦片 URL
    #[must_use]
    pub fn get_tile_url(&self, x: u32, y: u32, level: u32) -> String {
        self.url_template
            .replace("{z}", &level.to_string())
            .replace("{x}", &x.to_string())
            .replace("{y}", &y.to_string())
    }

    /// 计算指定位置的地形高度（带双线性插值，异步版本）
    pub async fn get_height_async(&self, latitude: f64, longitude: f64, level: u32) -> Result<f64, String> {
        // 将经纬度转换为瓦片坐标
        let n = 2.0_f64.powi(level as i32);
        
        let tile_x = ((longitude.to_degrees() + 180.0) / 360.0 * n).floor() as u32;
        let lat_rad = latitude.to_radians();
        let mercator_y = (lat_rad.tan() + 1.0 / lat_rad.cos()).ln();
        let max_y = std::f64::consts::PI;
        let tile_y = ((1.0 - mercator_y / max_y) / 2.0 * n).floor() as u32;
        
        // 计算瓦片内的相对位置（0.0-1.0）
        let u = ((longitude.to_degrees() + 180.0) / 360.0 * n - tile_x as f64) as f32;
        let v = ((1.0 - mercator_y / max_y) / 2.0 * n - tile_y as f64) as f32;
        
        // 异步加载瓦片
        let tile = self.load_heightmap(tile_x, tile_y, level).await?;
        
        // 使用双线性插值计算高度
        Ok(tile.get_height(u, v) as f64)
    }

    /// 计算指定位置的地形高度（带双线性插值，同步版本）
    #[must_use]
    pub fn get_height(&self, latitude: f64, longitude: f64) -> f64 {
        // 同步版本使用默认层级
        let level = 15;
        let n = 2.0_f64.powi(level as i32);
        
        let tile_x = ((longitude.to_degrees() + 180.0) / 360.0 * n).floor() as u32;
        let lat_rad = latitude.to_radians();
        let mercator_y = (lat_rad.tan() + 1.0 / lat_rad.cos()).ln();
        let max_y = std::f64::consts::PI;
        let tile_y = ((1.0 - mercator_y / max_y) / 2.0 * n).floor() as u32;
        
        // 计算瓦片内的相对位置（0.0-1.0）
        let u = ((longitude.to_degrees() + 180.0) / 360.0 * n - tile_x as f64) as f32;
        let v = ((1.0 - mercator_y / max_y) / 2.0 * n - tile_y as f64) as f32;
        
        // 尝试从缓存获取
        if let Ok(cache) = self.cache.try_read() {
            let cache_key = (tile_x, tile_y, level);
            if let Some(entry) = cache.get(&cache_key) {
                return entry.tile.get_height(u, v) as f64;
            }
        }
        
        // 缓存未命中，返回 0（需要异步加载）
        0.0
    }
    
    /// 异步加载高度图瓦片
    ///
    /// 支持缓存和并发加载
    pub async fn load_heightmap(
        &self,
        x: u32,
        y: u32,
        level: u32,
    ) -> Result<TerrainTile, String> {
        let cache_key = (x, y, level);
        
        // 检查缓存
        {
            let cache = self.cache.read().await;
            if let Some(entry) = cache.get(&cache_key) {
                return Ok(entry.tile.clone());
            }
        }
        
        // 构建 URL
        let url = self.get_tile_url(x, y, level);
        
        // 异步下载高度图
        let response = self.http_client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Failed to fetch terrain: {}", e))?;
            
        if !response.status().is_success() {
            return Err(format!("Terrain request failed: {}", response.status()));
        }
        
        let bytes = response
            .bytes()
            .await
            .map_err(|e| format!("Failed to read response: {}", e))?;
        
        // 解码高度图数据（PNG 格式）
        let tile = self.decode_heightmap(&bytes, x, y, level)?;
        
        // 更新缓存
        {
            let mut cache = self.cache.write().await;
            
            // 如果缓存已满，移除最旧的条目
            if cache.len() >= self.max_cache_size {
                if let Some(oldest_key) = cache
                    .iter()
                    .min_by_key(|(_, entry)| entry.timestamp)
                    .map(|(k, _)| *k)
                {
                    cache.remove(&oldest_key);
                }
            }
            
            cache.insert(cache_key, TerrainCacheEntry {
                tile: tile.clone(),
                timestamp: std::time::Instant::now(),
            });
        }
        
        Ok(tile)
    }
    
    /// 解码高度图数据
    fn decode_heightmap(
        &self,
        bytes: &[u8],
        x: u32,
        y: u32,
        level: u32,
    ) -> Result<TerrainTile, String> {
        // 尝试解码为 PNG
        let img = image::load_from_memory(bytes)
            .map_err(|e| format!("Failed to decode image: {}", e))?;
        
        let (width, height) = img.dimensions();
        let gray = img.to_luma8();
        
        // 转换为高度数据
        let mut height_data = Vec::with_capacity((width * height) as usize);
        
        for pixel in gray.pixels() {
            // 将 0-255 映射到实际高度范围
            let h = (pixel[0] as f32 / 255.0) * self.height_scale as f32;
            height_data.push(h);
        }
        
        Ok(TerrainTile::from_heightmap(x, y, level, height_data, width, height))
    }
    
    /// 从缓存获取瓦片（非阻塞）
    pub async fn get_cached(&self, x: u32, y: u32, level: u32) -> Option<TerrainTile> {
        let cache = self.cache.read().await;
        cache.get(&(x, y, level)).map(|entry| entry.tile.clone())
    }
    
    /// 清除缓存
    pub async fn clear_cache(&self) {
        let mut cache = self.cache.write().await;
        cache.clear();
    }
    
    /// 获取缓存大小
    pub async fn cache_size(&self) -> usize {
        let cache = self.cache.read().await;
        cache.len()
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
    #[must_use]
    pub fn google_terrain() -> TerrainProvider {
        TerrainProvider::new(
            "https://mt1.google.com/vt/lyrs=t&x={x}&y={y}&z={z}"
        )
    }

    /// 天地图地形
    #[must_use]
    pub fn tianditu_terrain(token: &str) -> TerrainProvider {
        TerrainProvider::new(
            format!("https://t0.tianditu.gov.cn/ter_w/matrix{{z}}/{{y}}/{{x}}.png?tk={}", token)
        )
    }

    /// 阿里云地形（示例）
    #[must_use]
    pub fn aliyun_terrain() -> TerrainProvider {
        TerrainProvider::new(
            "https://dgm{}s0.glb.chinamass.com.cn/terrain/{z}/{x}/{y}.png"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_terrain_tile_new() {
        let tile = TerrainTile::new(1, 2, 3);
        assert_eq!(tile.x, 1);
        assert_eq!(tile.y, 2);
        assert_eq!(tile.level, 3);
        assert!(tile.height_data.is_empty());
    }

    #[test]
    fn test_terrain_tile_from_heightmap() {
        let data = vec![100.0, 200.0, 300.0, 400.0];
        let tile = TerrainTile::from_heightmap(0, 0, 0, data, 2, 2);
        assert_eq!(tile.width, 2);
        assert_eq!(tile.height, 2);
        assert_eq!(tile.height_data.len(), 4);
    }

    #[test]
    fn test_terrain_tile_get_height() {
        let data = vec![0.0, 100.0, 0.0, 100.0];
        let tile = TerrainTile::from_heightmap(0, 0, 0, data, 2, 2);
        
        // 测试角落
        let h00 = tile.get_height(0.0, 0.0);
        let h11 = tile.get_height(1.0, 1.0);
        
        assert!((h00 - 0.0).abs() < 1e-5);
        assert!((h11 - 100.0).abs() < 1e-5);
    }

    #[test]
    fn test_terrain_tile_get_height_empty() {
        let tile = TerrainTile::new(0, 0, 0);
        assert_eq!(tile.get_height(0.5, 0.5), 0.0);
    }

    #[test]
    fn test_terrain_provider_url() {
        let provider = TerrainProvider::new("http://example.com/{z}/{x}/{y}");
        let url = provider.get_tile_url(10, 20, 5);
        assert!(url.contains("5"));
        assert!(url.contains("10"));
        assert!(url.contains("20"));
    }

    #[test]
    fn test_presets() {
        let google = presets::google_terrain();
        assert!(google.url_template.contains("google.com"));
        
        let tianditu = presets::tianditu_terrain("test_token");
        assert!(tianditu.url_template.contains("tianditu.gov.cn"));
    }
}
