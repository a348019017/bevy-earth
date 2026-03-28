//! 瓦片系统增强 - 参考 Cesium QuadtreePrimitive

use super::TileCoord;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::cmp::Ordering;

/// 瓦片状态（与 Cesium 一致）
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TileState {
    /// 初始状态
    Initial,
    /// 正在加载
    Loading,
    /// 过渡中（纹理切换）
    Transitioning,
    /// 已就绪
    Ready,
    /// 加载失败
    Failed,
}

/// 瓦片优先级（用于请求调度）
#[derive(Debug, Clone)]
pub struct TilePriority {
    pub coord: TileCoord,
    pub distance: f64,    // 距离相机距离
    pub pixel_size: f64,  // 屏幕像素大小
}

impl PartialEq for TilePriority {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for TilePriority {}

impl PartialOrd for TilePriority {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for TilePriority {
    fn cmp(&self, other: &Self) -> Ordering {
        // 距离近的优先
        self.distance.partial_cmp(&other.distance).unwrap_or(Ordering::Equal)
    }
}

/// 请求调度器（参考 Cesium RequestScheduler）
pub struct TileRequestScheduler {
    pub max_requests: usize,           // 最大并发请求
    pub max_Requests_per_tile: usize, // 单个瓦片最大重试
    active_requests: HashSet<TileCoord>,
    pending_queue: BinaryHeap<TilePriority>,
}

impl Default for TileRequestScheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl TileRequestScheduler {
    pub fn new() -> Self {
        Self {
            max_requests: 16,
            max_Requests_per_tile: 3,
            active_requests: HashSet::new(),
            pending_queue: BinaryHeap::new(),
        }
    }

    /// 设置最大并发数
    pub fn with_max_requests(mut self, max: usize) -> Self {
        self.max_requests = max;
        self
    }

    /// 请求加入队列
    pub fn enqueue(&mut self, coord: TileCoord, distance: f64, pixel_size: f64) -> bool {
        if self.active_requests.contains(&coord) {
            return false; // 已在加载
        }

        self.pending_queue.push(TilePriority {
            coord,
            distance,
            pixel_size,
        });
        true
    }

    /// 获取下一个要加载的瓦片
    pub fn dequeue(&mut self) -> Option<TileCoord> {
        if self.active_requests.len() >= self.max_requests {
            return None;
        }

        while let Some(priority) = self.pending_queue.pop() {
            if !self.active_requests.contains(&priority.coord) {
                self.active_requests.insert(priority.coord);
                return Some(priority.coord);
            }
        }
        None
    }

    /// 标记完成
    pub fn complete(&mut self, coord: &TileCoord) {
        self.active_requests.remove(coord);
    }

    /// 获取活跃请求数
    pub fn active_count(&self) -> usize {
        self.active_requests.len()
    }

    /// 获取队列长度
    pub fn queue_length(&self) -> usize {
        self.pending_queue.len()
    }
}

/// 瓦片覆盖计算器（Cesium TilingScheme）
pub struct TilingScheme {
    pub ellipsoid: crate::core::Ellipsoid,
    pub rectangle: Rectangle,
    pub level_zero_tiles_x: u32,
    pub level_zero_tiles_y: u32,
}

#[derive(Debug, Clone)]
pub struct Rectangle {
    pub west: f64,   // 弧度
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

impl Default for TilingScheme {
    fn default() -> Self {
        Self::web_mercator()
    }
}

impl TilingScheme {
    /// Web Mercator 投影（与 OSM/Google 一致）
    pub fn web_mercator() -> Self {
        Self {
            ellipsoid: crate::core::WGS84,
            rectangle: Rectangle {
                west: -std::f64::consts::PI,
                south: -std::f64::consts::PI,
                east: std::f64::consts::PI,
                north: std::f64::consts::PI,
            },
            level_zero_tiles_x: 1,
            level_zero_tiles_y: 1,
        }
    }

    /// 经纬度投影
    pub fn geographic() -> Self {
        Self {
            ellipsoid: crate::core::WGS84,
            rectangle: Rectangle {
                west: -std::f64::consts::PI,
                south: -std::f64::consts::PI / 2.0,
                east: std::f64::consts::PI,
                north: std::f64::consts::PI / 2.0,
            },
            level_zero_tiles_x: 2,
            level_zero_tiles_y: 1,
        }
    }

    /// 计算给定层级的瓦片数量
    pub fn get_tiles_at_level(&self, level: u32) -> (u32, u32) {
        let x = self.level_zero_tiles_x * 2u32.pow(level);
        let y = self.level_zero_tiles_y * 2u32.pow(level);
        (x, y)
    }

    /// 瓦片坐标转地理范围
    pub fn tile_to_rectangle(&self, coord: &TileCoord) -> Rectangle {
        let (tiles_x, tiles_y) = self.get_tiles_at_level(coord.level);
        
        let tile_width = (self.rectangle.east - self.rectangle.west) / tiles_x as f64;
        let tile_height = (self.rectangle.north - self.rectangle.south) / tiles_y as f64;

        Rectangle {
            west: self.rectangle.west + coord.x as f64 * tile_width,
            south: self.rectangle.south + coord.y as f64 * tile_height,
            east: self.rectangle.west + (coord.x + 1) as f64 * tile_width,
            north: self.rectangle.south + (coord.y + 1) as f64 * tile_height,
        }
    }

    /// 地理坐标转瓦片坐标
    pub fn position_to_tile(&self, longitude: f64, latitude: f64, level: u32) -> TileCoord {
        let (tiles_x, tiles_y) = self.get_tiles_at_level(level);
        
        let x = ((longitude - self.rectangle.west) / 
            (self.rectangle.east - self.rectangle.west) * tiles_x as f64).floor() as u32;
        
        let y = ((latitude - self.rectangle.south) / 
            (self.rectangle.north - self.rectangle.south) * tiles_y as f64).floor() as u32;

        TileCoord::new(x.min(tiles_x - 1), y.min(tiles_y - 1), level)
    }
}

/// 视锥体（用于剔除）
#[derive(Debug, Clone)]
pub struct ViewFrustum {
    pub position: crate::core::Cartesian3,
    pub direction: crate::core::Cartesian3,
    pub up: crate::core::Cartesian3,
    pub fov: f64,
    pub aspect: f64,
    pub near: f64,
    pub far: f64,
}

impl ViewFrustum {
    /// 判断瓦片是否在视锥内
    pub fn intersects_tile(&self, scheme: &TilingScheme, coord: &TileCoord) -> bool {
        let rect = scheme.tile_to_rectangle(coord);
        
        // 简化的视锥剔除判断
        // 实际需要更复杂的球体/盒子相交测试
        true
    }
}

impl Default for TilingScheme {
    fn default() -> Self {
        Self::web_mercator()
    }
}