//! Cesium 风格的 LOD 和细节层次系统
//! 
//! 提供基于屏幕空间误差的自动细化控制

use super::{TileCoord, TilingScheme};
use bevy::prelude::*;

/// LOD 细节层次配置
#[derive(Debug, Clone, Component)]
pub struct LODConfig {
    /// 屏幕空间误差阈值（像素）- Cesium 的 maximumScreenSpaceError
    pub maximum_screen_space_error: f64,
    /// 最大加载层级
    pub max_loading_level: u32,
    /// 预加载层级数
    pub preload_level: u32,
    /// 是否启用动态加载
    pub dynamic_load: bool,
    /// 距离缩放因子
    pub distance_scale: f64,
    /// 基础地球半径（米）
    pub earth_radius: f64,
    /// 像素比例
    pub pixel_ratio: f64,
    /// 视场角（弧度）
    pub fov: f64,
    /// 是否启用平滑过渡
    pub enable_smoothing: bool,
    /// 细化延迟（帧数）
    pub refine_delay_frames: u32,
}

impl Default for LODConfig {
    fn default() -> Self {
        Self {
            maximum_screen_space_error: 2.0, // Cesium 默认值
            max_loading_level: 18,
            preload_level: 3,
            dynamic_load: true,
            distance_scale: 1.0,
            earth_radius: crate::utils::constants::EARTH_RADIUS_METERS,
            pixel_ratio: 1.0,
            fov: std::f64::consts::PI / 3.0, // 60度
            enable_smoothing: true,
            refine_delay_frames: 0,
        }
    }
}

impl LODConfig {
    /// 创建配置
    pub fn new(maximum_screen_space_error: f64) -> Self {
        Self {
            maximum_screen_space_error,
            ..Default::default()
        }
    }
    
    /// 设置屏幕空间误差阈值
    pub fn with_screen_space_error(mut self, error: f64) -> Self {
        self.maximum_screen_space_error = error;
        self
    }
    
    /// 设置最大层级
    pub fn with_max_level(mut self, level: u32) -> Self {
        self.max_loading_level = level;
        self
    }
    
    /// 设置预加载层级
    pub fn with_preload(mut self, level: u32) -> Self {
        self.preload_level = level;
        self
    }
    
    /// 设置像素比例
    pub fn with_pixel_ratio(mut self, ratio: f64) -> Self {
        self.pixel_ratio = ratio;
        self
    }
    
    /// 设置视场角
    pub fn with_fov(mut self, fov: f64) -> Self {
        self.fov = fov;
        self
    }
}

/// LOD 决策器 - 基于屏幕空间误差控制瓦片细化
pub struct LODDecider {
    config: LODConfig,
}

impl LODDecider {
    pub fn new(config: LODConfig) -> Self {
        Self { config }
    }

    /// 从组件创建
    pub fn from_entity(world: &World, entity: Entity) -> Option<Self> {
        world.query::<&LODConfig>()
            .get(world.entity(entity))
            .map(|config| Self::new(config.clone()))
    }

    /// 判断是否需要加载更高分辨率
    /// 
    /// 基于屏幕空间误差和距离进行判断
    pub fn should_load_children(
        &self,
        coord: &TileCoord,
        screen_space_error: f64,
        distance: f64,
    ) -> bool {
        if coord.level >= self.config.max_loading_level {
            return false;
        }

        // 屏幕误差大于阈值，需要细分
        screen_space_error > self.config.maximum_screen_space_error
    }
    
    /// 计算屏幕空间误差
    /// 
    /// 基于 Cesium 公式：
    /// screenError = geometricError * pixelRatio / distance
    pub fn compute_screen_space_error(
        &self,
        geometric_error: f64,
        distance: f64,
    ) -> f64 {
        if distance <= 0.0 {
            return f64::MAX;
        }
        geometric_error * self.config.pixel_ratio * self.config.distance_scale / distance
    }

    /// 获取指定层级的几何误差
    pub fn get_geometric_error(&self, level: u32) -> f64 {
        // 地球周长 / 256 / 2π = 156543.03392804062
        // 每提升一级，误差减半
        self.config.earth_radius * 2.0 * std::f64::consts::PI / 256.0 / 2_f64.powi(level as i32)
    }

    /// 判断是否需要卸载（父节点是否已准备好）
    pub fn should_unload_parent(
        &self,
        parent_coord: &TileCoord,
        parent_ready: bool,
    ) -> bool {
        !parent_ready && parent_coord.level > 0
    }

    /// 计算应该加载的层级
    /// 
    /// 基于距离和视场角计算需要的细节层级
    pub fn compute_required_level(
        &self,
        distance: f64,
        fov: Option<f64>,
        pixel_ratio: Option<f64>,
    ) -> u32 {
        let fov = fov.unwrap_or(self.config.fov);
        let pixel_ratio = pixel_ratio.unwrap_or(self.config.pixel_ratio);
        
        let base_error = self.config.earth_radius * 2.0 * std::f64::consts::PI / 256.0;
        
        for level in 0..=self.config.max_loading_level {
            let geometric_error = base_error / 2_f64.powi(level as i32);
            let screen_error = geometric_error * pixel_ratio / distance;
            
            if screen_error < self.config.maximum_screen_space_error {
                return level;
            }
        }
        
        self.config.max_loading_level
    }
    
    /// 基于相机参数计算需要的层级
    pub fn compute_required_level_for_camera(
        &self,
        camera_distance: f64,
        fov_rad: f64,
        screen_height: f64,
    ) -> u32 {
        // Cesium 公式
        let pixel_height = screen_height;
        let height = pixel_height * self.config.maximum_screen_space_error;
        
        // tan(fov/2) = (height/2) / distance
        let visible_height = 2.0 * camera_distance * (fov_rad / 2.0).tan();
        let meters_per_pixel = visible_height / height;
        
        let base_error = self.config.earth_radius * 2.0 * std::f64::consts::PI / 256.0;
        
        for level in 0..=self.config.max_loading_level {
            let geometric_error = base_error / 2_f64.powi(level as i32);
            
            if geometric_error <= meters_per_pixel * 2.0 {
                return level;
            }
        }
        
        self.config.max_loading_level
    }

    /// 计算预加载范围
    pub fn compute_preload_bounds(
        &self,
        current_level: u32,
    ) -> (u32, u32) {
        let min_level = current_level.saturating_sub(self.config.preload_level);
        let max_level = (current_level + self.config.preload_level).min(self.config.max_loading_level);
        (min_level, max_level)
    }
    
    /// 计算预加载层级数
    pub fn compute_preload_levels(&self, distance: f64) -> u32 {
        let base_error = self.config.earth_radius * 2.0 * std::f64::consts::PI / 256.0;
        
        let mut levels = 0;
        for level in 0..self.config.max_loading_level {
            let geometric_error = base_error / 2_f64.powi(level as i32);
            let screen_error = geometric_error * self.config.pixel_ratio / distance;
            
            if screen_error < self.config.maximum_screen_space_error * 4.0 {
                levels = level + 1;
            } else {
                break;
            }
        }
        
        levels.min(self.config.preload_level)
    }
}

/// 预加载器 - 基于相机位置预测并预加载瓦片
#[derive(Debug, Clone, Component)]
pub struct TilePreloader {
    config: LODConfig,
    pub scheme: TilingScheme,
}

impl TilePreloader {
    pub fn new(config: LODConfig, scheme: TilingScheme) -> Self {
        Self { config, scheme }
    }
    
    pub fn from_entity(world: &World, entity: Entity) -> Option<Self> {
        let config = world.query::<&LODConfig>()
            .get(world.entity(entity))?
            .clone();
        
        // 需要 TilingScheme，这里简化返回 None
        // 实际实现应该从组件获取
        let scheme = TilingScheme::new();
        
        Some(Self::new(config, scheme))
    }

    /// 预测相机移动方向，预加载前方瓦片
    pub fn predict_and_preload(
        &self,
        camera_position: (f64, f64, f64), // lat, lon, height
        _camera_heading: f64,
    ) -> Vec<TileCoord> {
        let (min_level, max_level) = self.config.compute_preload_bounds(10);
        let levels = (max_level - min_level + 1) as usize;
        // 预分配容量：每层 9 个瓦片（3x3）
        let mut preload_coords = Vec::with_capacity(levels * 9);
        
        // 简单的预测：加载相机周围区域
        let current = self.scheme.position_to_tile(camera_position.0, camera_position.1, 10);
        
        // 加载当前层级 + 预加载层级
        for level in min_level..=max_level {
            let (tiles_x, tiles_y) = self.scheme.get_tiles_at_level(level);
            
            // 加载相机周围 3x3 区域
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let x = (current.x as i32 + dx).max(0).min(tiles_x as i32 - 1) as u32;
                    let y = (current.y as i32 + dy).max(0).min(tiles_y as i32 - 1) as u32;
                    preload_coords.push(TileCoord::new(x, y, level));
                }
            }
        }
        
        preload_coords
    }
    
    /// 基于视锥体获取需要加载的瓦片
    pub fn get_visible_tiles(
        &self,
        camera_position: [f64; 3],
        camera_direction: [f64; 3],
        fov: f64,
        aspect_ratio: f64,
        far_distance: f64,
    ) -> Vec<TileCoord> {
        // 简化实现：返回相机周围区域
        // 实际需要实现视锥体裁剪
        let (lat, lon, height) = (camera_position[0], camera_position[1], camera_position[2]);
        
        if height > 0.0 {
            // 计算大概的层级
            let level = self.config.compute_required_level_for_camera(
                height,
                fov,
                1080.0, // 假设屏幕高度
            );
            
            let tile = self.scheme.position_to_tile(lat, lon, level);
            let (tiles_x, tiles_y) = self.scheme.get_tiles_at_level(level);
            
            // 预分配容量：5x5 = 25 个瓦片
            let mut tiles = Vec::with_capacity(25);
            for dx in -2i32..=2 {
                for dy in -2i32..=2 {
                    let x = (tile.x as i32 + dx).max(0).min(tiles_x as i32 - 1) as u32;
                    let y = (tile.y as i32 + dy).max(0).min(tiles_y as i32 - 1) as u32;
                    tiles.push(TileCoord::new(x, y, level));
                }
            }
            
            tiles
        } else {
            vec![]
        }
    }
}

/// LOD 状态组件 - 跟踪 LOD 决策状态
#[derive(Debug, Clone, Component)]
pub struct LODState {
    /// 当前相机距离
    pub camera_distance: f64,
    /// 当前计算的层级
    pub current_level: u32,
    /// 上次更新时间
    pub last_update_frame: u64,
}

impl Default for LODState {
    fn default() -> Self {
        Self {
            camera_distance: f64::MAX,
            current_level: 0,
            last_update_frame: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lod_decider() {
        let config = LODConfig::default();
        let decider = LODDecider::new(config);
        
        // 距离远，应该不加载子瓦片
        let should_load = decider.should_load_children(
            &TileCoord::new(0, 0, 0),
            1.0,  // 小误差
            1000000.0, // 远距离
        );
        assert!(!should_load);
    }
}