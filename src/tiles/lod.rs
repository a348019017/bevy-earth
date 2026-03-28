//! Cesium 风格的 LOD 和细节层次系统

use super::{TileCoord, TilingScheme};

/// LOD 细节层次配置
#[derive(Debug, Clone)]
pub struct LODConfig {
    /// 屏幕空间误差阈值（像素）
    pub screen_space_error_threshold: f64,
    /// 最大加载层级
    pub max_loading_level: u32,
    /// 预加载层级数
    pub preload_level: u32,
    /// 是否启用动态加载
    pub dynamic_load: bool,
}

impl Default for LODConfig {
    fn default() -> Self {
        Self {
            screen_space_error_threshold: 2.0, // 2像素
            max_loading_level: 18,
            preload_level: 3,
            dynamic_load: true,
        }
    }
}

/// LOD 决策器
pub struct LODDecider {
    config: LODConfig,
}

impl LODDecider {
    pub fn new(config: LODConfig) -> Self {
        Self { config }
    }

    /// 判断是否需要加载更高分辨率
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
        screen_space_error > self.config.screen_space_error_threshold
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
    pub fn compute_required_level(
        &self,
        distance: f64,
        fov: f64,
        pixel_ratio: f64,
    ) -> u32 {
        // 基于距离计算需要的细节层级
        // Cesium 公式简化
        let base_error = 156543.03392804062; // 地球周长 / 256 / 2π
        
        for level in 0..=self.config.max_loading_level {
            let error = base_error / 2_f64.powi(level as i32);
            let screen_error = error * pixel_ratio / distance;
            
            if screen_error < self.config.screen_space_error_threshold {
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
}

/// 预加载器
pub struct TilePreloader {
    config: LODConfig,
    scheme: TilingScheme,
}

impl TilePreloader {
    pub fn new(config: LODConfig, scheme: TilingScheme) -> Self {
        Self { config, scheme }
    }

    /// 预测相机移动方向，预加载前方瓦片
    pub fn predict_and_preload(
        &self,
        camera_position: (f64, f64, f64), // lat, lon, height
        camera_heading: f64,
    ) -> Vec<TileCoord> {
        let mut preload_coords = Vec::new();
        
        // 简单的预测：加载相机周围区域
        let current = self.scheme.position_to_tile(camera_position.0, camera_position.1, 10);
        
        // 加载当前层级 + 预加载层级
        let (min_level, max_level) = self.config.compute_preload_bounds(10);
        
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