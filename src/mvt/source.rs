//! VectorTileSource - 矢量瓦片源
//!
//! 类似 MapLibre GL JS 的 VectorTileSource
//! 支持 tile URL 模板 {z}/{x}/{y}.mvt
//! 支持 TileJSON 加载
//! 支持 minzoom/maxzoom/bounds 配置

use std::collections::HashMap;
use std::sync::Arc;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::tiles::TileCoord;
use super::decoder::{MvtTile, MvtDecoder};

/// VectorTileSource 错误
#[derive(Error, Debug)]
pub enum VectorSourceError {
    #[error("Network error: {0}")]
    NetworkError(String),
    
    #[error("Parse error: {0}")]
    ParseError(String),
    
    #[error("Tile not found: {0}")]
    TileNotFound(String),
    
    #[error("Invalid URL template: {0}")]
    InvalidUrlTemplate(String),
}

/// TileJSON 配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TileJson {
    /// TileJSON 版本
    pub tilestats: Option<TileStats>,
    pub scheme: Option<String>,
    pub tiles: Vec<String>,
    pub minzoom: Option<u32>,
    pub maxzoom: Option<u32>,
    pub bounds: Option<[f64; 4]>,
    pub center: Option<[f64; 2]>,
    pub name: Option<String>,
    pub attribution: Option<String>,
    pub description: Option<String>,
    pub vector_layers: Option<Vec<VectorLayerInfo>>,
}

impl Default for TileJson {
    fn default() -> Self {
        Self {
            tilestats: None,
            scheme: Some("xyz".to_string()),
            tiles: Vec::with_capacity(4), // 典型瓦片服务器 URL 数量
            minzoom: Some(0),
            maxzoom: Some(14),
            bounds: Some([-180.0, -85.0511287798066, 180.0, 85.0511287798066]),
            center: None,
            name: None,
            attribution: None,
            description: None,
            vector_layers: None,
        }
    }
}

/// Tile 统计信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TileStats {
    pub layers: Vec<LayerStats>,
}

/// Layer 统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerStats {
    pub layer: String,
    pub count: u64,
    pub attributes: Vec<AttributeStats>,
}

/// 属性统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttributeStats {
    pub attribute: String,
    #[serde(rename = "type")]
    pub attr_type: String,
    pub count: u64,
    pub unique: Option<u64>,
    pub values: Option<Vec<serde_json::Value>>,
}

/// Vector Layer 信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VectorLayerInfo {
    pub id: String,
    pub fields: HashMap<String, String>,
    #[serde(rename = "minzoom")]
    pub min_zoom: Option<u32>,
    #[serde(rename = "maxzoom")]
    pub max_zoom: Option<u32>,
}

/// 瓦片数据缓存
#[derive(Clone)]
pub struct CachedTile {
    pub tile: MvtTile,
    pub timestamp: u64,
}

/// VectorTileSource 配置
#[derive(Debug, Clone)]
pub struct VectorTileSourceConfig {
    /// 瓦片 URL 模板
    pub url_template: String,
    /// 最小缩放级别
    pub min_zoom: u32,
    /// 最大缩放级别
    pub max_zoom: u32,
    /// 覆盖范围 [min_lon, min_lat, max_lon, max_lat]
    pub bounds: Option<[f64; 4]>,
    /// 默认扇区大小
    pub tile_size: u32,
    /// 矢量图层列表
    pub layers: Vec<String>,
}

impl Default for VectorTileSourceConfig {
    fn default() -> Self {
        Self {
            url_template: String::new(),
            min_zoom: 0,
            max_zoom: 14,
            bounds: Some([-180.0, -85.0511287798066, 180.0, 85.0511287798066]),
            tile_size: 4096,
            layers: Vec::with_capacity(8), // 典型图层数量
        }
    }
}

/// VectorTileSource - 矢量瓦片源
///
/// 类似 MapLibre GL JS 的 VectorTileSource
/// 用于加载和缓存 MVT 矢量瓦片
///
/// # 示例
///
/// ```rust
/// use bevy_earth::mvt::VectorTileSource;
///
/// // 使用 URL 模板创建源
/// let source = VectorTileSource::with_url(
///     "openstreetmap",
///     "https://tile.openstreetmap.org/{z}/{x}/{y}.pbf"
/// );
/// ```
#[derive(Debug, Clone, Component)]
pub struct VectorTileSource {
    /// 源 ID
    pub id: String,
    /// 配置
    pub config: VectorTileSourceConfig,
    /// 瓦片缓存
    tile_cache: Arc<parking_lot::RwLock<HashMap<TileCoord, CachedTile>>>,
    /// HTTP 客户端
    #[allow(dead_code)]
    client: reqwest::Client,
}

impl VectorTileSource {
    /// 使用 URL 模板创建源
    pub fn with_url<S: Into<String>>(id: S, url_template: &str) -> Self {
        Self {
            id: id.into(),
            config: VectorTileSourceConfig {
                url_template: url_template.to_string(),
                ..Default::default()
            },
            tile_cache: Arc::new(parking_lot::RwLock::new(HashMap::with_capacity(256))),
            client: reqwest::Client::new(),
        }
    }

    /// 使用 TileJSON 创建源
    pub fn from_tilejson(id: &str, tilejson: TileJson) -> Self {
        let url_template = tilejson.tiles.first()
            .cloned()
            .unwrap_or_default();

        let bounds = tilejson.bounds;
        let min_zoom = tilejson.min_zoom.unwrap_or(0);
        let max_zoom = tilejson.maxzoom.unwrap_or(14);

        Self {
            id: id.to_string(),
            config: VectorTileSourceConfig {
                url_template,
                min_zoom,
                max_zoom,
                bounds,
                ..Default::default()
            },
            tile_cache: Arc::new(parking_lot::RwLock::new(HashMap::with_capacity(256))),
            client: reqwest::Client::new(),
        }
    }

    /// 创建自定义配置
    pub fn with_config(id: &str, config: VectorTileSourceConfig) -> Self {
        Self {
            id: id.to_string(),
            config,
            tile_cache: Arc::new(parking_lot::RwLock::new(HashMap::with_capacity(256))),
            client: reqwest::Client::new(),
        }
    }

    /// 从 URL 加载 TileJSON
    pub async fn load_tilejson(url: &str) -> Result<TileJson, VectorSourceError> {
        let response = reqwest::get(url)
            .await
            .map_err(|e| VectorSourceError::NetworkError(e.to_string()))?;
        
        let tilejson: TileJson = response.json()
            .await
            .map_err(|e| VectorSourceError::ParseError(e.to_string()))?;
        
        Ok(tilejson)
    }

    /// 生成瓦片 URL
    pub fn get_tile_url(&self, coord: &TileCoord) -> Result<String, VectorSourceError> {
        let url = self.config.url_template
            .replace("{z}", &coord.level.to_string())
            .replace("{x}", &coord.x.to_string())
            .replace("{y}", &coord.y.to_string());
        
        if url.is_empty() {
            return Err(VectorSourceError::InvalidUrlTemplate(
                "URL template is empty".to_string()
            ));
        }
        
        Ok(url)
    }

    /// 检查瓦片是否在有效范围内
    pub fn is_tile_valid(&self, coord: &TileCoord) -> bool {
        // 检查缩放级别
        if coord.level < self.config.min_zoom || coord.level > self.config.max_zoom {
            return false;
        }
        
        // 检查边界
        if let Some(_bounds) = self.config.bounds {
            // 简化检查：只检查层级范围
            return true;
        }
        
        true
    }

    /// 加载瓦片
    pub async fn load_tile(&self, coord: TileCoord) -> Result<MvtTile, VectorSourceError> {
        // 检查缓存
        {
            let cache = self.tile_cache.read();
            if let Some(cached) = cache.get(&coord) {
                return Ok(cached.tile.clone());
            }
        }

        // 生成 URL
        let url = self.get_tile_url(&coord)?;

        // 获取数据
        let response = reqwest::get(&url)
            .await
            .map_err(|e| VectorSourceError::NetworkError(e.to_string()))?;

        if !response.status().is_success() {
            return Err(VectorSourceError::TileNotFound(format!(
                "Tile {} not found (status: {})", coord, response.status()
            )));
        }

        let data = response.bytes()
            .await
            .map_err(|e| VectorSourceError::NetworkError(e.to_string()))?;

        // 解析 MVT
        let tile = MvtDecoder::decode(&data)
            .map_err(|e| VectorSourceError::ParseError(e.to_string()))?;

        // 缓存
        {
            let mut cache = self.tile_cache.write();
            cache.insert(coord, CachedTile {
                tile: tile.clone(),
                timestamp: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            });
        }

        Ok(tile)
    }

    /// 获取已缓存的瓦片
    pub fn get_cached_tile(&self, coord: &TileCoord) -> Option<MvtTile> {
        let cache = self.tile_cache.read();
        cache.get(coord).map(|c| c.tile.clone())
    }

    /// 清除缓存
    pub fn clear_cache(&self) {
        let mut cache = self.tile_cache.write();
        cache.clear();
    }

    /// 获取指定层的数据
    pub fn get_layer(&self, coord: &TileCoord, layer_name: &str) -> Option<super::layer::MvtLayer> {
        let cache = self.tile_cache.read();
        cache.get(coord)
            .and_then(|c| c.tile.layer(layer_name))
            .cloned()
    }

    /// 查询指定位置的要素
    pub fn query_features(
        &self,
        coord: &TileCoord,
        layer_name: &str,
        x: f64,
        y: f64,
        radius: f64,
    ) -> Vec<super::layer::MvtFeatureQueryResult> {
        if let Some(layer) = self.get_layer(coord, layer_name) {
            super::layer::query_features_in_layer(&layer, x, y, radius)
        } else {
            Vec::new()
        }
    }

    /// 设置配置
    pub fn with_config(mut self, config: VectorTileSourceConfig) -> Self {
        self.config = config;
        self
    }

    /// 设置缩放范围
    pub fn with_zoom_range(mut self, min: u32, max: u32) -> Self {
        self.config.min_zoom = min;
        self.config.max_zoom = max;
        self
    }

    /// 设置边界
    pub fn with_bounds(mut self, bounds: [f64; 4]) -> Self {
        self.config.bounds = Some(bounds);
        self
    }
}

/// 瓦片源资源（用于 Bevy）
#[derive(Resource, Default)]
pub struct VectorTileSources {
    pub sources: HashMap<String, VectorTileSource>,
}

impl VectorTileSources {
    pub fn new() -> Self {
        Self {
            sources: HashMap::new(),
        }
    }

    pub fn add(&mut self, source: VectorTileSource) {
        self.sources.insert(source.id.clone(), source);
    }

    pub fn get(&self, id: &str) -> Option<&VectorTileSource> {
        self.sources.get(id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut VectorTileSource> {
        self.sources.get_mut(id)
    }

    pub fn remove(&mut self, id: &str) -> Option<VectorTileSource> {
        self.sources.remove(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &VectorTileSource)> {
        self.sources.iter().map(|(k, v)| (k.as_str(), v))
    }
}

/// 预定义的矢量瓦片源
pub mod presets {
    use super::*;

    /// OpenStreetMap 矢量瓦片
    pub fn openstreetmap() -> VectorTileSource {
        VectorTileSource::with_url(
            "openstreetmap",
            "https://tile.openstreetmap.org/{z}/{x}/{y}.pbf"
        ).with_config(VectorTileSourceConfig {
            min_zoom: 0,
            max_zoom: 19,
            ..Default::default()
        })
    }

    /// CartoDB 矢量瓦片
    pub fn cartodb() -> VectorTileSource {
        VectorTileSource::with_url(
            "carto",
            "https://basemaps.cartocdn.com/vectortiles/carto_all/{z}/{x}/{y}.pbf"
        ).with_config(VectorTileSourceConfig {
            min_zoom: 0,
            max_zoom: 18,
            ..Default::default()
        })
    }

    /// Mapbox Streets（需要 API key）
    #[allow(dead_code)]
    pub fn mapbox_streets(access_token: &str) -> VectorTileSource {
        VectorTileSource::with_url(
            "mapbox-streets",
            &format!(
                "https://api.mapbox.com/v4/mapbox.streets/{{z}}/{{x}}/{{y}}.pbf?access_token={}",
                access_token
            )
        ).with_config(VectorTileSourceConfig {
            min_zoom: 0,
            max_zoom: 16,
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tile_url() {
        let source = VectorTileSource::with_url(
            "test",
            "https://example.com/{z}/{x}/{y}.pbf"
        );
        
        let coord = TileCoord::new(1, 2, 3);
        if let Ok(url) = source.get_tile_url(&coord) {
            assert_eq!(url, "https://example.com/3/1/2.pbf");
        } else {
            panic!("Failed to get tile URL");
        }
    }

    #[test]
    fn test_zoom_range() {
        let source = VectorTileSource::with_url("test", "https://example.com/{z}/{x}/{y}.pbf")
            .with_zoom_range(2, 10);
        
        assert!(source.is_tile_valid(&TileCoord::new(0, 0, 1)));
        assert!(!source.is_tile_valid(&TileCoord::new(0, 0, 0)));
        assert!(!source.is_tile_valid(&TileCoord::new(0, 0, 11)));
    }

    #[test]
    fn test_vector_sources() {
        let mut sources = VectorTileSources::new();
        sources.add(presets::openstreetmap());
        
        assert!(sources.get("openstreetmap").is_some());
        assert!(sources.get("nonexistent").is_none());
    }
}