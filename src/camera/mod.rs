//! 相机控制模块

use bevy::prelude::*;
use glam::{DMat4, DVec3};

/// 地球相机组件
#[derive(Component, Debug, Clone)]
pub struct EarthCamera {
    /// 相机位置（笛卡尔坐标）
    pub position: DVec3,
    /// 目标点（地球中心）
    pub target: DVec3,
    /// 上方向
    pub up: DVec3,
    /// 距离地球表面的高度
    pub height: f64,
    /// 视野角度（度）
    pub fov: f64,
    /// 宽高比
    pub aspect: f64,
    /// 近裁剪面
    pub near: f64,
    /// 远裁剪面
    pub far: f64,
    /// 是否启用控制器
    pub enabled: bool,
}

impl Default for EarthCamera {
    fn default() -> Self {
        Self {
            position: DVec3::new(0.0, 0.0, 20000000.0),
            target: DVec3::ZERO,
            up: DVec3::new(0.0, 1.0, 0.0),
            height: 20000000.0,
            fov: 60.0,
            aspect: 16.0 / 9.0,
            near: 100.0,
            far: 100000000.0,
            enabled: true,
        }
    }
}

impl EarthCamera {
    /// 创建新相机
    pub fn new(height: f64) -> Self {
        let mut camera = Self::default();
        camera.height = height;
        camera.position = DVec3::new(0.0, 0.0, height);
        camera
    }

    /// 飞向指定位置
    pub fn fly_to(&mut self, position: DVec3) {
        self.position = position;
        self.height = position.length() - 6371000.0; // 减去地球半径
    }

    /// 飞向指定经纬度
    pub fn fly_to_lat_lon(&mut self, latitude: f64, longitude: f64, height: f64) {
        use crate::core::WGS84;
        self.position = WGS84.geodetic_to_cartesian(latitude, longitude, height);
        self.height = height;
    }

    /// 获取视图矩阵
    pub fn view_matrix(&self) -> DMat4 {
        crate::core::compute_view_matrix(self.position, self.target, self.up)
    }

    /// 获取投影矩阵
    pub fn projection_matrix(&self) -> DMat4 {
        crate::core::compute_perspective_matrix(
            self.fov.to_radians(),
            self.aspect,
            self.near,
            self.far,
        )
    }

    /// 获取视图投影矩阵
    pub fn view_projection_matrix(&self) -> DMat4 {
        self.projection_matrix() * self.view_matrix()
    }

    /// 缩放（改变高度）
    pub fn zoom(&mut self, delta: f64) {
        self.height = (self.height + delta).max(100.0);
        self.position = self.position.normalize() * (self.height + 6371000.0);
    }

    /// 旋转
    pub fn rotate(&mut self, delta_longitude: f64, delta_latitude: f64) {
        use crate::core::WGS84;
        
        let (lat, lon, _) = WGS84.cartesian_to_geodetic(self.position);
        
        let new_lat = (lat + delta_latitude).clamp(-89.0, 89.0);
        let new_lon = lon + delta_longitude;
        
        self.position = WGS84.geodetic_to_cartesian(new_lat, new_lon, self.height);
    }

    /// 获取当前经纬度
    pub fn get_lat_lon(&self) -> (f64, f64, f64) {
        crate::core::WGS84.cartesian_to_geodetic(self.position)
    }
}

/// 相机控制器（用于鼠标交互）
#[derive(Component)]
pub struct CameraController {
    /// 旋转敏感度
    pub rotation_sensitivity: f64,
    /// 缩放敏感度
    pub zoom_sensitivity: f64,
    /// 是否正在拖拽
    pub is_dragging: bool,
    /// 鼠标位置
    pub mouse_position: Vec2,
    /// 之前的鼠标位置
    pub previous_mouse_position: Vec2,
}

impl Default for CameraController {
    fn default() -> Self {
        Self {
            rotation_sensitivity: 0.005,
            zoom_sensitivity: 0.1,
            is_dragging: false,
            mouse_position: Vec2::ZERO,
            previous_mouse_position: Vec2::ZERO,
        }
    }
}

/// 相机可见瓦片（用于优化）
#[derive(Resource, Default)]
pub struct CameraVisibility {
    pub visible_tiles: Vec<super::tiles::TileCoord>,
    pub max_level: u32,
    pub last_update: u64,
}

/// 更新相机可见区域系统
pub fn update_camera_visibility(
    mut query: Query<(&mut EarthCamera, &Transform)>,
    mut visibility: ResMut<CameraVisibility>,
) {
    // TODO: 根据相机位置计算可见瓦片
    // 根据相机高度确定最大层级
    // height < 1000km -> level 10-15
    // height < 100km -> level 15-17
    // height < 10km -> level 17-19
}