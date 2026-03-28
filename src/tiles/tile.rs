//! 瓦片定义

use std::fmt;

/// 瓦片坐标 (XYZ)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TileCoord {
    pub x: u32,
    pub y: u32,
    pub level: u32,
}

impl TileCoord {
    pub fn new(x: u32, y: u32, level: u32) -> Self {
        Self { x, y, level }
    }

    /// 获取父级瓦片坐标
    pub fn parent(&self) -> Option<Self> {
        if self.level == 0 {
            None
        } else {
            Some(Self {
                x: self.x / 2,
                y: self.y / 2,
                level: self.level - 1,
            })
        }
    }

    /// 获取子级瓦片坐标
    pub fn children(&self) -> [Self; 4] {
        let level = self.level + 1;
        let x = self.x * 2;
        let y = self.y * 2;
        [
            Self::new(x, y, level),
            Self::new(x + 1, y, level),
            Self::new(x, y + 1, level),
            Self::new(x + 1, y + 1, level),
        ]
    }

    /// 瓦片总数（2^level）
    pub fn max_tiles(&self) -> u32 {
        2u32.pow(self.level)
    }

    /// 验证坐标是否有效
    pub fn is_valid(&self) -> bool {
        self.level < 20 && 
        self.x < self.max_tiles() && 
        self.y < self.max_tiles()
    }
}

impl fmt::Display for TileCoord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "z:{}, x:{}, y:{}", self.level, self.x, self.y)
    }
}

/// 瓦片状态
#[derive(Debug, Clone, PartialEq)]
pub enum TileState {
    /// 未加载
    Unloaded,
    /// 加载中
    Loading,
    /// 已加载
    Loaded,
    /// 加载失败
    Failed(String),
    /// 需要更新
    NeedsUpdate,
}

/// 瓦片数据
#[derive(Debug, Clone)]
pub struct Tile {
    pub coord: TileCoord,
    pub state: TileState,
    pub texture_handle: Option<bevy::render::texture::Handle<bevy::render::render_resource::Image>>,
    pub priority: f32,
    pub distance_to_camera: f64,
    pub last_access_time: u64,
}

impl Tile {
    pub fn new(coord: TileCoord) -> Self {
        Self {
            coord,
            state: TileState::Unloaded,
            texture_handle: None,
            priority: 0.0,
            distance_to_camera: f64::MAX,
            last_access_time: 0,
        }
    }

    /// 是否应该被加载
    pub fn should_load(&self, max_level: u32) -> bool {
        self.state == TileState::Unloaded && self.coord.level <= max_level
    }

    /// 是否应该被卸载
    pub fn should_unload(&self, max_distance: f64) -> bool {
        self.distance_to_camera > max_distance && self.coord.level > 2
    }

    /// 优先级（距离越近优先级越高）
    pub fn update_priority(&mut self, camera_distance: f64) {
        self.distance_to_camera = camera_distance;
        // 优先级 = 层级权重 - 距离权重
        self.priority = (10.0 - self.coord.level as f32) * 100.0 - camera_distance as f32;
    }
}

/// 瓦片网格覆盖区域
#[derive(Debug, Clone)]
pub struct TileCoverage {
    pub min_lat: f64,
    pub max_lat: f64,
    pub min_lon: f64,
    pub max_lon: f64,
}

impl TileCoverage {
    pub fn new(min_lat: f64, max_lat: f64, min_lon: f64, max_lon: f64) -> Self {
        Self {
            min_lat,
            max_lat,
            min_lon,
            max_lon,
        }
    }

    /// 根据层级计算瓦片覆盖范围
    pub fn from_tile_coord(coord: &TileCoord) -> Self {
        let n = 2.0_f64.powi(coord.level as i32);
        let min_lon = coord.x as f64 / n * 360.0 - 180.0;
        let max_lon = (coord.x as f64 + 1.0) / n * 360.0 - 180.0;
        
        // Web Mercator Y 坐标转换
        let min_lat_rad = (1.0 - 2.0 * (coord.y as f64 + 1.0) / n).atan().sinh();
        let max_lat_rad = (1.0 - 2.0 * coord.y as f64 / n).atan().sinh();
        
        let min_lat = min_lat_rad.to_degrees();
        let max_lat = max_lat_rad.to_degrees();
        
        Self {
            min_lat,
            max_lat,
            min_lon,
            max_lon,
        }
    }

    /// 与另一个覆盖区域是否相交
    pub fn intersects(&self, other: &TileCoverage) -> bool {
        !(self.max_lat < other.min_lat ||
          self.min_lat > other.max_lat ||
          self.max_lon < other.min_lon ||
          self.min_lon > other.max_lon)
    }

    /// 是否包含指定点
    pub fn contains(&self, lat: f64, lon: f64) -> bool {
        lat >= self.min_lat && lat <= self.max_lat &&
        lon >= self.min_lon && lon <= self.max_lon
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tile_coord() {
        let tile = TileCoord::new(1, 1, 1);
        assert_eq!(tile.parent(), Some(TileCoord::new(0, 0, 0)));
        
        let children = tile.children();
        assert_eq!(children.len(), 4);
    }
}