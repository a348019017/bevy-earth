//! TerrainProvider trait 抽象
//!
//! 参考 Cesium 的 TerrainProvider 设计，支持多种地形格式
//!
//! # 已实现功能
//!
//! - ✅ Cesium 地形提供商（`CesiumTerrainProvider`）
//! - ✅ 地形瓦片异步加载
//! - ✅ 自动重试机制（针对网络错误）
//! - ✅ 几何误差计算
//! - ✅ 瓦片可用性检查
//!
//! # 待实现功能
//!
//! - 更多地形格式支持（Heightmap-1.0、STAC 等）
//! - 地形瓦片预加载策略优化
//! - LOD 切换动画

use crate::core::Ellipsoid;
use crate::tiles::{TileCoord, Rectangle};
use std::future::Future;
use std::pin::Pin;

/// 地形提供商错误
#[derive(Debug, thiserror::Error)]
pub enum TerrainProviderError {
    #[error("Failed to load tile at {coord:?} (level {level}): {message}")]
    LoadError {
        coord: Option<(u32, u32, u32)>,
        level: Option<u32>,
        message: String,
    },
    
    #[error("Tile not available at {coord:?}: {reason}")]
    NotAvailable {
        coord: Option<(u32, u32, u32)>,
        reason: String,
    },
    
    #[error("Invalid coordinates: expected valid (x, y, level) but got ({x}, {y}, {level})")]
    InvalidCoordinates {
        x: u32,
        y: u32,
        level: u32,
    },
    
    #[error("Provider not ready: {reason}")]
    NotReady {
        reason: String,
    },
    
    #[error("Network error while loading tile {coord:?}: {message}")]
    NetworkError {
        coord: Option<(u32, u32, u32)>,
        message: String,
    },
    
    #[error("Parse error for tile {coord:?}: {message}")]
    ParseError {
        coord: Option<(u32, u32, u32)>,
        message: String,
    },
}

impl TerrainProviderError {
    /// 创建加载错误（带坐标信息）
    pub fn load_error(message: impl Into<String>, x: u32, y: u32, level: u32) -> Self {
        Self::LoadError {
            coord: Some((x, y, level)),
            level: Some(level),
            message: message.into(),
        }
    }
    
    /// 创建加载错误（不带坐标信息）
    pub fn load_error_general(message: impl Into<String>) -> Self {
        Self::LoadError {
            coord: None,
            level: None,
            message: message.into(),
        }
    }
    
    /// 创建不可用错误（带坐标信息）
    pub fn not_available(message: impl Into<String>, x: u32, y: u32, level: u32) -> Self {
        Self::NotAvailable {
            coord: Some((x, y, level)),
            reason: message.into(),
        }
    }
    
    /// 创建网络错误（带坐标信息）
    pub fn network_error(message: impl Into<String>, x: u32, y: u32, level: u32) -> Self {
        Self::NetworkError {
            coord: Some((x, y, level)),
            message: message.into(),
        }
    }
    
    /// 创建解析错误（带坐标信息）
    pub fn parse_error(message: impl Into<String>, x: u32, y: u32, level: u32) -> Self {
        Self::ParseError {
            coord: Some((x, y, level)),
            message: message.into(),
        }
    }
    
    /// 获取错误涉及的坐标（如果有）
    #[must_use]
    pub fn coord(&self) -> Option<(u32, u32, u32)> {
        match self {
            Self::LoadError { coord, .. } |
            Self::NotAvailable { coord, .. } |
            Self::NetworkError { coord, .. } |
            Self::ParseError { coord, .. } => *coord,
            _ => None,
        }
    }
    
    /// 检查是否是可恢复的错误
    #[must_use]
    pub fn is_recoverable(&self) -> bool {
        match self {
            Self::NetworkError { .. } | Self::LoadError { .. } => true,
            Self::NotAvailable { .. } => false,
            Self::InvalidCoordinates { .. } => false,
            Self::NotReady { .. } => true,
            Self::ParseError { .. } => false,
        }
    }
}

/// 地形瓦片几何数据
#[derive(Debug, Clone)]
pub struct TerrainTileGeometry {
    /// 顶点位置
    pub vertices: Vec<f32>,
    /// 顶点法线
    pub normals: Vec<f32>,
    /// 索引
    pub indices: Vec<u32>,
    /// 边界盒最小点
    pub bounding_box_min: [f32; 3],
    /// 边界盒最大点
    pub bounding_box_max: [f32; 3],
    /// 最小高度
    pub min_height: f32,
    /// 最大高度
    pub max_height: f32,
}

/// 异步地形请求结果
pub type TerrainFuture = Pin<Box<dyn Future<Output = Result<TerrainTileGeometry, TerrainProviderError>> + Send>>;

/// TerrainProvider trait - 地形提供商抽象接口
pub trait TerrainProvider: Send + Sync {
    /// 请求指定坐标的地形瓦片几何数据
    fn request_tile_geometry(&self, x: u32, y: u32, level: u32) -> TerrainFuture;
    
    /// 获取指定层级的最大几何误差
    fn get_level_maximum_geometric_error(&self, level: u32) -> f64;
    
    /// 检查指定瓦片数据是否可用
    fn get_tile_data_available(&self, x: u32, y: u32, level: u32) -> bool;
    
    /// 获取可用范围
    fn get_availability(&self) -> &TileAvailability;
    
    /// 获取椭球体
    fn get_ellipsoid(&self) -> Ellipsoid;
    
    /// 是否支持水体遮罩
    fn has_water_mask(&self) -> bool;
    
    /// 是否支持顶点法线
    fn has_vertex_normals(&self) -> bool;
    
    /// 获取 tiling scheme 提供的瓦片数量
    fn get_number_of_tiles_at_level(&self, level: u32) -> (u32, u32);
    
    /// 预加载祖先瓦片
    fn preload_ancestors(&self, x: u32, y: u32, level: u32, levels_to_preload: u32) -> Vec<TileCoord>;
    
    /// 预加载兄弟瓦片
    fn preload_siblings(&self, x: u32, y: u32, level: u32) -> Vec<TileCoord>;
}

/// 瓦片可用性追踪
#[derive(Debug, Clone)]
pub struct TileAvailability {
    /// 矩形范围
    pub rectangle: Rectangle,
    /// 最小可用层级
    pub minimum_level: u32,
    /// 最大可用层级
    pub maximum_level: u32,
    /// 可用性矩阵（简化版）
    available_levels: Vec<Vec<bool>>,
}

impl TileAvailability {
    /// 创建新的可用性追踪
    #[must_use]
    pub fn new(rectangle: Rectangle, min_level: u32, max_level: u32) -> Self {
        Self {
            rectangle,
            minimum_level: min_level,
            maximum_level: max_level,
            available_levels: Vec::new(),
        }
    }
    
    /// 检查指定瓦片是否可用
    #[must_use]
    pub fn is_available(&self, x: u32, y: u32, level: u32) -> bool {
        if level < self.minimum_level || level > self.maximum_level {
            return false;
        }
        
        // 简化实现：假设所有瓦片在指定范围内都可用
        let tiles_x = 2u32.pow(level);
        x < tiles_x && y < tiles_x
    }
    
    /// 设置瓦片可用性
    pub fn set_available(&mut self, x: u32, y: u32, level: u32, available: bool) {
        // 确保向量有足够容量
        let level_index = level as usize;
        if self.available_levels.len() <= level_index {
            self.available_levels.resize(level_index + 1, Vec::new());
        }
        
        let tiles_x = 2u32.pow(level);
        let tiles_y = 2u32.pow(level);
        
        let level_data = &mut self.available_levels[level_index];
        if level_data.is_empty() {
            *level_data = vec![false; (tiles_x * tiles_y) as usize];
        }
        
        if x < tiles_x && y < tiles_y {
            level_data[(y * tiles_x + x) as usize] = available;
        }
    }
}

/// 抽象地形提供商 - 提供默认实现
pub struct BaseTerrainProvider {
    /// 椭球体
    ellipsoid: Ellipsoid,
    /// 水体遮罩支持
    has_water_mask: bool,
    /// 顶点法线支持
    has_vertex_normals: bool,
    /// 可用性
    availability: TileAvailability,
    /// 最大几何误差
    maximum_geometric_error: f64,
    /// 最小详细层级
    min_level: u32,
    /// 最大详细层级
    max_level: u32,
}

impl BaseTerrainProvider {
    pub fn new(ellipsoid: Ellipsoid) -> Self {
        Self {
            ellipsoid,
            has_water_mask: true,
            has_vertex_normals: true,
            availability: TileAvailability::new(
                Rectangle::new(-180.0, -90.0, 180.0, 90.0),
                0,
                18,
            ),
            maximum_geometric_error: 156543.03392804062, // 地球周长 / 256 / 2π
            min_level: 0,
            max_level: 18,
        }
    }
    
    #[must_use]
    pub fn with_levels(mut self, min_level: u32, max_level: u32) -> Self {
        self.min_level = min_level;
        self.max_level = max_level;
        self.availability = TileAvailability::new(
            Rectangle::new(-180.0, -90.0, 180.0, 90.0),
            min_level,
            max_level,
        );
        self
    }
    
    #[must_use]
    pub fn with_water_mask(mut self, has_mask: bool) -> Self {
        self.has_water_mask = has_mask;
        self
    }
    
    #[must_use]
    pub fn with_vertex_normals(mut self, has_normals: bool) -> Self {
        self.has_vertex_normals = has_normals;
        self
    }
}

impl TerrainProvider for BaseTerrainProvider {
    fn request_tile_geometry(&self, _x: u32, _y: u32, _level: u32) -> TerrainFuture {
        Box::pin(async {
            // 基础实现返回空几何
            // 注意：这是一个占位符实现，实际使用请使用 CesiumTerrainProvider
            Ok(TerrainTileGeometry {
                vertices: vec![],
                normals: vec![],
                indices: vec![],
                bounding_box_min: [0.0, 0.0, 0.0],
                bounding_box_max: [0.0, 0.0, 0.0],
                min_height: 0.0,
                max_height: 0.0,
            })
        })
    }
    
    fn get_level_maximum_geometric_error(&self, level: u32) -> f64 {
        self.maximum_geometric_error / 2_f64.powi(level as i32)
    }
    
    fn get_tile_data_available(&self, x: u32, y: u32, level: u32) -> bool {
        self.availability.is_available(x, y, level)
    }
    
    fn get_availability(&self) -> &TileAvailability {
        &self.availability
    }
    
    fn get_ellipsoid(&self) -> Ellipsoid {
        self.ellipsoid
    }
    
    fn has_water_mask(&self) -> bool {
        self.has_water_mask
    }
    
    fn has_vertex_normals(&self) -> bool {
        self.has_vertex_normals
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
        // 预分配容量：最多 3 个兄弟
        let mut coords = Vec::with_capacity(3);
        
        // 父节点
        if level > 0 {
            let parent_x = x / 2;
            let parent_y = y / 2;
            
            // 父节点的四个子瓦片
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

/// 预设地形提供商
///
/// 提供常用的地形提供商快速创建函数
pub mod presets {
    use super::*;
    
    /// 创建基于高度图的地形提供商
    ///
    /// # 参数
    /// * `url_template` - URL 模板（当前版本未使用，预留）
    ///
    /// # 返回
    /// 配置好的基础地形提供商
    ///
    /// # 注意
    /// 这是一个占位符函数，实际使用请使用 `CesiumTerrainProvider`
    #[must_use]
    pub fn create_heightmap_provider(_url_template: &str) -> BaseTerrainProvider {
        BaseTerrainProvider::new(crate::core::WGS84)
            .with_levels(0, 15)
            .with_water_mask(true)
            .with_vertex_normals(true)
    }
    
    /// 创建 QuantizedMesh 地形提供商
    ///
    /// # 参数
    /// * `url_template` - URL 模板（当前版本未使用，预留）
    ///
    /// # 返回
    /// 配置好的基础地形提供商
    ///
    /// # 注意
    /// 这是一个占位符函数，实际使用请使用 `CesiumTerrainProvider`
    #[must_use]
    pub fn create_quantized_mesh_provider(_url_template: &str) -> BaseTerrainProvider {
        BaseTerrainProvider::new(crate::core::WGS84)
            .with_levels(0, 18)
            .with_water_mask(true)
            .with_vertex_normals(true)
    }
    
    /// 创建简单球体地形提供商（无高度）
    #[must_use]
    pub fn create_simple_sphere_provider() -> BaseTerrainProvider {
        BaseTerrainProvider::new(crate::core::WGS84)
            .with_levels(0, 5)
            .with_water_mask(false)
            .with_vertex_normals(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_terrain_provider() {
        let provider = BaseTerrainProvider::new(crate::core::WGS84);
        
        // 测试层级几何误差
        let error_0 = provider.get_level_maximum_geometric_error(0);
        let error_1 = provider.get_level_maximum_geometric_error(1);
        
        assert!(error_1 < error_0);
    }
    
    #[test]
    fn test_preload_ancestors() {
        let provider = BaseTerrainProvider::new(crate::core::WGS84);
        
        let ancestors = provider.preload_ancestors(4, 4, 3, 2);
        
        assert_eq!(ancestors.len(), 2);
        assert!(ancestors.iter().any(|c| c.level == 2));
        assert!(ancestors.iter().any(|c| c.level == 1));
    }
    
    #[test]
    fn test_tile_availability() {
        let mut availability = TileAvailability::new(
            Rectangle::new(-180.0, -90.0, 180.0, 90.0),
            0,
            5,
        );
        
        assert!(availability.is_available(0, 0, 0));
        assert!(availability.is_available(1, 1, 2));
        assert!(!availability.is_available(0, 0, 10)); // 超出最大层级
    }
    
    #[test]
    fn test_base_terrain_provider_features() {
        let provider = BaseTerrainProvider::new(crate::core::WGS84)
            .with_water_mask(false)
            .with_vertex_normals(true);
        
        assert!(!provider.has_water_mask());
        assert!(provider.has_vertex_normals());
    }
}
