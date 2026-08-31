//! Cesium 地形服务提供商
//! 
//! 支持 Cesium World Terrain 和其他兼容的地形服务

use super::{provider::*, quantized_mesh::QuantizedMeshData};
use crate::core::Ellipsoid;
use crate::tiles::{TileCoord, Rectangle};
use reqwest::Client;
use serde::Deserialize;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Cesium terrain.json 元数据
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerrainJson {
    /// 格式版本
    pub format: String,
    /// 快速访问 URL 模板
    #[serde(default)]
    pub tile_url_template: Option<String>,
    /// 可用层级范围
    #[serde(default)]
    pub available_levels: Option<Vec<Vec<u32>>>,
    /// 瓦片范围
    #[serde(default)]
    pub bounding_box: Option<BoundingBox>,
    /// 子资源
    #[serde(default)]
    pub subresources: Option<Subresources>,
}

/// 地形边界框
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoundingBox {
    /// 西边界（经度）
    pub west: f64,
    /// 南边界（纬度）
    pub south: f64,
    /// 东边界（经度）
    pub east: f64,
    /// 北边界（纬度）
    pub north: f64,
}

/// 地形子资源支持标志
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subresources {
    /// 水体遮罩
    #[serde(default)]
    pub water_mask: Option<bool>,
    /// 顶点法线
    #[serde(default)]
    pub vertex_normals: Option<bool>,
}

/// Cesium 地形提供商配置
#[derive(Debug, Clone)]
pub struct CesiumProviderConfig {
    /// terrain.json URL
    pub url: String,
    /// URL 模板 (可用于快速访问)
    pub url_template: Option<String>,
    /// HTTP 客户端超时时间 (秒)
    pub timeout: u64,
    /// 椭球体
    pub ellipsoid: Ellipsoid,
    /// 最小层级
    pub min_level: u32,
    /// 最大层级
    pub max_level: u32,
    /// 是否支持水体遮罩
    pub has_water_mask: bool,
    /// 是否支持顶点法线
    pub has_vertex_normals: bool,
    /// 最大重试次数（针对网络错误）
    pub max_retries: u32,
    /// 重试基础延迟（毫秒）
    pub retry_delay_ms: u64,
}

impl CesiumProviderConfig {
    /// 创建配置的不可变引用视图（避免 clone）
    fn as_ref(&self) -> CesiumProviderConfigRef<'_> {
        CesiumProviderConfigRef {
            url: &self.url,
            url_template: self.url_template.as_deref(),
            timeout: self.timeout,
            ellipsoid: self.ellipsoid,
            min_level: self.min_level,
            max_level: self.max_level,
            has_water_mask: self.has_water_mask,
            has_vertex_normals: self.has_vertex_normals,
            max_retries: self.max_retries,
            retry_delay_ms: self.retry_delay_ms,
        }
    }

    /// 设置重试机制
    ///
    /// # 参数
    /// * `max_retries` - 最大重试次数
    /// * `retry_delay_ms` - 重试基础延迟（毫秒）
    ///
    /// # 示例
    ///
    /// ```
    /// use bevy_earth::terrain::CesiumProviderConfig;
    ///
    /// let config = CesiumProviderConfig::default()
    ///     .with_retry(5, 2000); // 最多重试 5 次，基础延迟 2 秒
    /// ```
    pub fn with_retry(mut self, max_retries: u32, retry_delay_ms: u64) -> Self {
        self.max_retries = max_retries;
        self.retry_delay_ms = retry_delay_ms;
        self
    }
}

/// Cesium 配置引用视图（零拷贝）
#[derive(Debug, Clone, Copy)]
struct CesiumProviderConfigRef<'a> {
    url: &'a str,
    url_template: Option<&'a str>,
    timeout: u64,
    ellipsoid: Ellipsoid,
    min_level: u32,
    max_level: u32,
    has_water_mask: bool,
    has_vertex_normals: bool,
    max_retries: u32,
    retry_delay_ms: u64,
}

impl Default for CesiumProviderConfig {
    fn default() -> Self {
        Self {
            url: String::new(),
            url_template: None,
            timeout: 30,
            ellipsoid: crate::core::WGS84,
            min_level: 0,
            max_level: 18,
            has_water_mask: true,
            has_vertex_normals: true,
            max_retries: 3,
            retry_delay_ms: 1000,
        }
    }
}

/// Cesium 地形服务提供商
pub struct CesiumTerrainProvider {
    config: CesiumProviderConfig,
    /// HTTP 客户端（使用 Arc 共享，避免 clone）
    http_client: Arc<Client>,
    availability: TileAvailability,
    /// 瓦片几何误差缓存
    geometric_errors: Vec<f64>,
    /// 基础 URL（已规范化）
    base_url: String,
    /// URL 模板（已规范化）
    url_template: Option<String>,
}

impl CesiumTerrainProvider {
    /// 获取配置引用
    fn config_ref(&self) -> CesiumProviderConfigRef<'_> {
        self.config.as_ref()
    }
}

/// 从 URL 模板推断最小层级
fn provider_min_level(url_template: &Option<String>) -> u32 {
    if let Some(template) = url_template {
        if template.contains("terrain.json") {
            0
        } else {
            0
        }
    } else {
        0
    }
}

/// 从 URL 模板推断最大层级
fn provider_max_level(url_template: &Option<String>) -> u32 {
    if let Some(template) = url_template {
        if template.contains("terrain.json") {
            18
        } else {
            18
        }
    } else {
        18
    }
}

impl CesiumTerrainProvider {
    /// 从 URL 创建新的 Cesium 地形提供商
    pub async fn new(url: &str) -> Result<Arc<RwLock<Self>>, TerrainProviderError> {
        let config = CesiumProviderConfig {
            url: url.to_string(),
            ..Default::default()
        };
        
        Self::with_config(config).await
    }
    
    /// 使用配置创建 Cesium 地形提供商
    pub async fn with_config(config: CesiumProviderConfig) -> Result<Arc<RwLock<Self>>, TerrainProviderError> {
        // 创建 HTTP 客户端（使用 Arc 共享，避免后续 clone）
        let http_client = Arc::new(
            Client::builder()
                .timeout(std::time::Duration::from_secs(config.timeout))
                .build()
                .map_err(|e| TerrainProviderError::LoadError(e.to_string()))?
        );
        
        // 获取基础 URL (移除 terrain.json)
        let base_url = config.url.trim_end_matches("terrain.json")
            .trim_end_matches('/');
        
        // 规范化 URL 模板（避免后续 clone）
        let url_template = config.url_template.as_ref().map(|s| s.as_str());
        
        // 尝试加载 terrain.json
        let mut provider = CesiumTerrainProvider {
            config,
            http_client,
            availability: TileAvailability::new(
                Rectangle::new(-180.0, -90.0, 180.0, 90.0),
                provider_min_level(&url_template.map(|s| s.to_string())),
                provider_max_level(&url_template.map(|s| s.to_string())),
            ),
            geometric_errors: Vec::new(),
            base_url: base_url.to_string(),
            url_template: url_template.map(|s| s.to_string()),
        };
        
        // 加载元数据
        if let Err(e) = provider.load_terrain_json().await {
            log::warn!("Failed to load terrain.json: {}", e);
        }
        
        // 预计算几何误差
        provider.compute_geometric_errors();
        
        Ok(Arc::new(RwLock::new(provider)))
    }
    
    /// 加载 terrain.json 元数据
    async fn load_terrain_json(&mut self) -> Result<(), TerrainProviderError> {
        let url = format!("{}/terrain.json", self.base_url);
        
        let response = self.http_client
            .get(&url)
            .send()
            .await
            .map_err(|e| TerrainProviderError::load_error_general(
                format!("Failed to fetch terrain.json from {}: {}", url, e)
            ))?;
        
        if !response.status().is_success() {
            return Err(TerrainProviderError::load_error_general(
                format!("HTTP {} while loading terrain.json from {}", response.status(), url)
            ));
        }
        
        let terrain_json: TerrainJson = response
            .json()
            .await
            .map_err(|e| TerrainProviderError::load_error_general(
                format!("Failed to parse terrain.json from {}: {}", url, e)
            ))?;
        
        // 应用元数据
        if let Some(levels) = terrain_json.available_levels {
            if !levels.is_empty() {
                // 解析可用层级
                if let Some(first) = levels.first() {
                    if !first.is_empty() {
                        self.config.min_level = 0;
                        self.config.max_level = first.len() as u32 - 1;
                    }
                }
            }
        }
        
        // 设置 URL 模板
        if let Some(template) = terrain_json.tile_url_template {
            self.url_template = Some(template);
        }
        
        // 设置水体遮罩和法线支持
        if let Some(subresources) = terrain_json.subresources {
            if let Some(has_water) = subresources.water_mask {
                self.config.has_water_mask = has_water;
            }
            if let Some(has_normals) = subresources.vertex_normals {
                self.config.has_vertex_normals = has_normals;
            }
        }
        
        // 更新可用性
        self.availability = TileAvailability::new(
            Rectangle::new(-180.0, -90.0, 180.0, 90.0),
            self.config.min_level,
            self.config.max_level,
        );
        
        log::info!("Loaded terrain.json: levels {}-{}", 
            self.config.min_level, self.config.max_level);
        
        Ok(())
    }
    
    /// 计算几何误差
    fn compute_geometric_errors(&mut self) {
        // 地球周长除以 256 作为基础误差
        let base_error = 156543.03392804062; // meters
        
        self.geometric_errors = (0..=self.config.max_level)
            .map(|level| base_error / 2_f64.powi(level as i32))
            .collect();
    }
    
    /// 构建瓦片 URL
    fn build_tile_url(&self, x: u32, y: u32, level: u32) -> String {
        // 使用 URL 模板或默认格式
        if let Some(template) = &self.url_template {
            let url = template
                .replace("{z}", &level.to_string())
                .replace("{x}", &x.to_string())
                .replace("{y}", &y.to_string());
            
            // 处理负 y (TMS 格式转换为 Google 格式)
            let total_tiles = 2u32.pow(level);
            let google_y = total_tiles - 1 - y;
            url.replace("{inverseY}", &google_y.to_string())
        } else {
            // 默认 Cesium 格式：/ {level}/{x}/{y}.terrain
            let total_tiles = 2u32.pow(level);
            let google_y = total_tiles - 1 - y;
            format!("{}/{}/{}.terrain", level, x, google_y)
        }
    }
    
    /// 加载并解析瓦片（带重试机制）
    async fn load_tile(&self, x: u32, y: u32, level: u32) -> Result<TerrainTileGeometry, TerrainProviderError> {
        let url = self.build_tile_url(x, y, level);
        let mut last_error: Option<TerrainProviderError> = None;

        for attempt in 0..=self.config.max_retries {
            match self.load_tile_once(&url, x, y, level).await {
                Ok(geometry) => {
                    if attempt > 0 {
                        log::info!(
                            "Terrain tile ({},{},{}) loaded successfully after {} retries",
                            x, y, level, attempt
                        );
                    }
                    return Ok(geometry);
                }
                Err(e) => {
                    // 检查是否可恢复
                    if !e.is_recoverable() || attempt >= self.config.max_retries {
                        log::error!(
                            "Terrain tile ({},{},{}) load failed (attempt {}/{}): {}",
                            x, y, level,
                            attempt + 1,
                            self.config.max_retries + 1,
                            e
                        );
                        last_error = Some(e);
                        break;
                    }

                    // 记录重试
                    log::warn!(
                        "Terrain tile ({},{},{}) load failed (attempt {}/{}), retrying in {}ms: {}",
                        x, y, level,
                        attempt + 1,
                        self.config.max_retries + 1,
                        self.config.retry_delay_ms * (1 << attempt),
                        e
                    );

                    last_error = Some(e);

                    // 指数退避延迟
                    let delay = self.config.retry_delay_ms * (1 << attempt);
                    tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
                }
            }
        }

        Err(last_error.unwrap_or_else(|| TerrainProviderError::load_error(
            format!("Failed to load tile ({},{},{}) after {} retries", x, y, level, self.config.max_retries),
            x, y, level
        )))
    }

    /// 单次瓦片加载（无重试）
    async fn load_tile_once(
        &self,
        url: &str,
        x: u32,
        y: u32,
        level: u32,
    ) -> Result<TerrainTileGeometry, TerrainProviderError> {
        let response = self.http_client
            .get(url)
            .send()
            .await
            .map_err(|e| TerrainProviderError::network_error(
                format!("Failed to send request: {}", e),
                x, y, level
            ))?;
        
        if !response.status().is_success() {
            return Err(TerrainProviderError::not_available(
                format!("HTTP {} - URL: {}", response.status(), url),
                x, y, level
            ));
        }
        
        let bytes = response
            .bytes()
            .await
            .map_err(|e| TerrainProviderError::load_error(
                format!("Failed to read response body: {}", e),
                x, y, level
            ))?;
        
        // 解析 Quantized Mesh 格式
        let mesh_data = QuantizedMeshData::parse(&bytes)
            .map_err(|e| TerrainProviderError::parse_error(
                format!("Failed to parse Quantized Mesh: {}", e),
                x, y, level
            ))?;
        
        // 获取瓦片地理范围
        let rectangle = self.get_tile_rectangle(x, y, level);
        
        Ok(mesh_data.to_geometry(rectangle))
    }
    
    /// 获取瓦片的地理范围
    fn get_tile_rectangle(&self, x: u32, y: u32, level: u32) -> [f64; 4] {
        let n = 2_f64.powi(level as i32);
        
        let west = (x as f64 / n) * std::f64::consts::TAU - std::f64::consts::PI;
        let east = ((x + 1) as f64 / n) * std::f64::consts::TAU - std::f64::consts::PI;
        
        // Web Mercator Y 坐标
        let total_y = 2u32.pow(level);
        let google_y = total_y - 1 - y;
        
        let south = (1.0 - (google_y + 1) as f64 / n).atan().sinh();
        let north = (1.0 - google_y as f64 / n).atan().sinh();
        
        [west, south, east, north]
    }
}

impl TerrainProvider for CesiumTerrainProvider {
    fn request_tile_geometry(&self, x: u32, y: u32, level: u32) -> TerrainFuture {
        // 使用 Arc 共享数据，零拷贝克隆（仅增加引用计数）
        let http_client = Arc::clone(&self.http_client);
        let base_url = Arc::new(self.base_url.as_str());
        let url_template = Arc::new(self.url_template.as_ref().map(|s| s.as_str()));
        let config_max_level = self.config.max_level;
        
        Box::pin(async move {
            // 构建 URL
            let total_tiles = 2u32.pow(level);
            let google_y = total_tiles - 1 - y;
            
            let url = if let Some(template) = url_template.as_ref() {
                template
                    .replace("{z}", &level.to_string())
                    .replace("{x}", &x.to_string())
                    .replace("{y}", &y.to_string())
                    .replace("{inverseY}", &google_y.to_string())
            } else {
                format!("{}/{}/{}.terrain", base_url.as_ref(), level, google_y)
            };
            
            // 发送请求
            let response = http_client
                .get(&url)
                .send()
                .await
                .map_err(|e| TerrainProviderError::network_error(
                    format!("Failed to send request: {}", e),
                    x, y, level
                ))?;
            
            if !response.status().is_success() {
                return Err(TerrainProviderError::not_available(
                    format!("HTTP {} - URL: {}", response.status(), url),
                    x, y, level
                ));
            }
            
            let bytes = response
                .bytes()
                .await
                .map_err(|e| TerrainProviderError::load_error(
                    format!("Failed to read response body: {}", e),
                    x, y, level
                ))?;
            
            // 解析 Quantized Mesh 格式
            let mesh_data = QuantizedMeshData::parse(&bytes)
                .map_err(|e| TerrainProviderError::parse_error(
                    format!("Failed to parse Quantized Mesh: {}", e),
                    x, y, level
                ))?;
            
            // 计算瓦片地理范围
            let n = 2_f64.powi(level as i32);
            let west = (x as f64 / n) * std::f64::consts::TAU - std::f64::consts::PI;
            let east = ((x + 1) as f64 / n) * std::f64::consts::TAU - std::f64::consts::PI;
            let south = (1.0 - (google_y + 1) as f64 / (total_tiles as f64)).atan().sinh();
            let north = (1.0 - google_y as f64 / (total_tiles as f64)).atan().sinh();
            let rectangle = [west, south, east, north];
            
            Ok(mesh_data.to_geometry(rectangle))
        })
    }
    
    fn get_level_maximum_geometric_error(&self, level: u32) -> f64 {
        self.geometric_errors
            .get(level as usize)
            .copied()
            .unwrap_or(156543.03392804062 / 2_f64.powi(level as i32))
    }
    
    fn get_tile_data_available(&self, x: u32, y: u32, level: u32) -> bool {
        self.availability.is_available(x, y, level)
    }
    
    fn get_availability(&self) -> &TileAvailability {
        &self.availability
    }
    
    fn get_ellipsoid(&self) -> Ellipsoid {
        self.config.ellipsoid
    }
    
    fn has_water_mask(&self) -> bool {
        self.config.has_water_mask
    }
    
    fn has_vertex_normals(&self) -> bool {
        self.config.has_vertex_normals
    }
    
    fn get_number_of_tiles_at_level(&self, level: u32) -> (u32, u32) {
        let n = 2u32.pow(level);
        (n, n)
    }
    
    fn preload_ancestors(&self, x: u32, y: u32, level: u32, levels_to_preload: u32) -> Vec<TileCoord> {
        // 预分配容量：最多 levels_to_preload 个祖先
        let mut coords = Vec::with_capacity(levels_to_preload as usize);
        
        for i in 1..=levels_to_preload {
            if level >= i {
                let ancestor_level = level - i;
                let mut curr_x = x;
                let mut curr_y = y;
                
                for _ in 0..i {
                    curr_x /= 2;
                    curr_y /= 2;
                }
                
                coords.push(TileCoord::new(curr_x, curr_y, ancestor_level));
            }
        }
        
        coords
    }
    
    fn preload_siblings(&self, x: u32, y: u32, level: u32) -> Vec<TileCoord> {
        // 预分配容量：最多 3 个兄弟（4 个减去自己）
        let mut coords = Vec::with_capacity(3);
        
        if level > 0 {
            let parent_x = x / 2;
            let parent_y = y / 2;
            
            for dx in 0..2 {
                for dy in 0..2 {
                    let sibling_x = parent_x * 2 + dx;
                    let sibling_y = parent_y * 2 + dy;
                    
                    if sibling_x != x || sibling_y != y {
                        coords.push(TileCoord::new(sibling_x, sibling_y, level));
                    }
                }
            }
        }
        
        coords
    }
}

/// 预设 Cesium 地形服务
pub mod presets {
    use super::*;
    
    /// Cesium World Terrain
    pub async fn create_cesium_world_terrain() -> Result<Arc<RwLock<CesiumTerrainProvider>>, TerrainProviderError> {
        CesiumTerrainProvider::new(
            "https://assets.cesium.com/1/terrain"
        ).await
    }
    
    /// Cesium World Terrain (备选 URL)
    pub async fn create_cesium_world_terrain_alt() -> Result<Arc<RwLock<CesiumTerrainProvider>>, TerrainProviderError> {
        CesiumTerrainProvider::new(
            "https://cesium.com/public/Sandcastle/SampleData/terrain"
        ).await
    }
    
    /// 创建自定义 Cesium 兼容服务
    pub async fn create_custom(url: &str) -> Result<Arc<RwLock<CesiumTerrainProvider>>, TerrainProviderError> {
        CesiumTerrainProvider::new(url).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_tile_url() {
        // 测试 URL 构建
        let provider = CesiumTerrainProvider {
            config: CesiumProviderConfig::default(),
            http_client: Arc::new(Client::new()),
            availability: TileAvailability::new(
                Rectangle::new(-180.0, -90.0, 180.0, 90.0),
                0, 18,
            ),
            geometric_errors: Vec::new(),
            base_url: "https://example.com/terrain".to_string(),
            url_template: None,
        };
        
        let url = provider.build_tile_url(1, 1, 1);
        assert!(url.contains("/1/"));
    }
}
