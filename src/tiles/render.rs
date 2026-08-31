//! 完整瓦片渲染系统 - 参考 Cesium QuadtreePrimitive

use bevy::prelude::*;
use std::collections::HashMap;
use super::{TileCoord, TilingScheme, TileRequestScheduler, ViewFrustum};

/// 瓦片渲染节点
#[derive(Component, Debug, Clone)]
pub struct TerrainTileNode {
    pub coord: TileCoord,
    pub children: Vec<Entity>,       // 子瓦片
    pub parent: Option<Entity>,       // 父瓦片
    pub refinement: u32,             // 细分级别
    pub renderable: bool,             // 是否可渲染
    pub geometric_error: f64,        // 几何误差
    pub screen_space_error: f64,      // 屏幕空间误差
}

impl TerrainTileNode {
    pub fn new(coord: TileCoord) -> Self {
        let geometric_error = 156543.03392804062 / 2_f64.powi(coord.level as i32);
        
        Self {
            coord,
            children: Vec::with_capacity(4), // 四叉树最多 4 个子节点
            parent: None,
            refinement: 0,
            renderable: false,
            geometric_error,
            screen_space_error: 0.0,
        }
    }

    /// 计算屏幕空间误差
    pub fn compute_screen_space_error(&mut self, distance_to_camera: f64, fov: f64, pixel_ratio: f64) {
        if distance_to_camera <= 0.0 {
            self.screen_space_error = f64::MAX;
            return;
        }
        
        // Cesium 公式: error = geometricError * (pixelRatio / distance) * tan(fov/2)
        let height = distance_to_camera * (fov / 2.0).tan();
        let meters_per_pixel = height * 2.0 / 1000.0; // 假设1000像素高度
        self.screen_space_error = self.geometric_error / meters_per_pixel * pixel_ratio;
    }
}

/// 四叉树瓦片结构
#[derive(Component)]
pub struct QuadtreeTerrain {
    pub tiling_scheme: TilingScheme,
    pub max_tiles: usize,
    pub max_geometry_error: f64,
    pub min_zoom: u32,
    pub max_zoom: u32,
    tiles: HashMap<TileCoord, Entity>,
}

impl Default for QuadtreeTerrain {
    fn default() -> Self {
        Self::new()
    }
}

impl QuadtreeTerrain {
    pub fn new() -> Self {
        Self {
            tiling_scheme: TilingScheme::default(),
            max_tiles: 1000,
            max_geometry_error: 1000.0,
            min_zoom: 0,
            max_zoom: 19,
            tiles: HashMap::with_capacity(256),
        }
    }

    /// 创建瓦片
    pub fn create_tile(&mut self, coord: TileCoord) -> Entity {
        let entity = Entity::from_bits(coord.x as u64 | (coord.y as u64 << 32) | ((coord.level as u64) << 64));
        
        let node = TerrainTileNode::new(coord);
        self.tiles.insert(coord, entity);
        
        entity
    }

    /// 获取瓦片
    pub fn get_tile(&self, coord: &TileCoord) -> Option<Entity> {
        self.tiles.get(coord).copied()
    }

    /// 可见瓦片计算（核心算法）
    pub fn update_visible_tiles(
        &self,
        camera_position: &Vec3,
        camera_direction: &Vec3,
        frustum: &ViewFrustum,
    ) -> Vec<TileCoord> {
        let mut visible = Vec::with_capacity(self.max_tiles.min(500));
        
        // 从层级0开始遍历
        self.visit_tile(
            TileCoord::new(0, 0, 0),
            camera_position,
            &mut visible,
            frustum,
        );
        
        visible
    }

    fn visit_tile(
        &self,
        coord: TileCoord,
        camera_position: &Vec3,
        visible: &mut Vec<TileCoord>,
        frustum: &ViewFrustum,
    ) {
        // 1. 视锥剔除
        if !frustum.intersects_tile(&self.tiling_scheme, &coord) {
            return;
        }

        // 2. LOD 决策
        let distance = self.estimate_distance(coord, camera_position);
        let geometric_error = 156543.03392804062 / 2_f64.powi(coord.level as i32);
        
        let screen_error = if distance > 0.0 {
            geometric_error * 1000.0 / distance
        } else {
            f64::MAX
        };

        // 如果屏幕误差小于阈值，且不是最高层级，则加载子瓦片
        if screen_error > 0.5 && coord.level < self.max_zoom {
            for child in coord.children() {
                self.visit_tile(child, camera_position, visible, frustum);
            }
            return;
        }

        // 3. 达到渲染条件
        visible.push(coord);
    }

    fn estimate_distance(&self, coord: TileCoord, camera_position: &Vec3) -> f64 {
        let rect = self.tiling_scheme.tile_to_rectangle(&coord);
        
        // 瓦片中心点
        let center_lon = (rect.west + rect.east) / 2.0;
        let center_lat = (rect.south + rect.north) / 2.0;
        let center_pos = self.tiling_scheme.ellipsoid.geodetic_to_cartesian(center_lat, center_lon, 0.0);
        
        (center_pos - Vec3::to_dvec3(*camera_position).unwrap_or_default()).length()
    }
}

/// 瓦片纹理状态
#[derive(Debug, Clone)]
pub enum TextureState {
    Unloaded,
    Loading,
    Ready,
    Expired,
}

/// 影像图层组件
#[derive(Component)]
pub struct ImageryLayer {
    pub provider: super::ImageryProvider,
    pub alpha: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub hue: f32,
    pub saturation: f32,
    pub gamma: f32,
    pub show: bool,
}

impl Default for ImageryLayer {
    fn default() -> Self {
        Self {
            provider: super::ImageryProvider::new("default", "https://tile.openstreetmap.org/{z}/{x}/{y}.png"),
            alpha: 1.0,
            brightness: 1.0,
            contrast: 1.0,
            hue: 0.0,
            saturation: 1.0,
            gamma: 1.0,
            show: true,
        }
    }
}

impl ImageryLayer {
    pub fn with_alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha;
        self
    }
    
    pub fn with_brightness(mut self, brightness: f32) -> Self {
        self.brightness = brightness;
        self
    }
}