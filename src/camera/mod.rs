//! 相机控制模块

mod controller;

pub use controller::*;

/// 地球相机组件
///
/// 用于控制三维地球场景中的相机视角
///
/// # 示例
///
/// ```
/// use bevy_earth::camera::EarthCamera;
///
/// // 创建默认相机（距离地球表面 20000km）
/// let camera = EarthCamera::default();
/// assert_eq!(camera.height, 20000000.0);
///
/// // 创建指定高度的相机
/// let camera = EarthCamera::new(1000000.0); // 1000km 高度
/// assert_eq!(camera.height, 1000000.0);
/// ```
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
    ///
    /// # 参数
    /// * `height` - 相机距离地球表面的高度（米）
    ///
    /// # 示例
    ///
    /// ```
    /// use bevy_earth::camera::EarthCamera;
    ///
    /// // 创建城市级别观察高度的相机（10km）
    /// let camera = EarthCamera::new(10000.0);
    /// assert_eq!(camera.height, 10000.0);
    /// assert!(camera.enabled);
    /// ```
    pub fn new(height: f64) -> Self {
        let mut camera = Self::default();
        camera.height = height;
        camera.position = DVec3::new(0.0, 0.0, height);
        camera
    }

    /// 飞向指定位置
    ///
    /// # 参数
    /// * `position` - 目标位置的笛卡尔坐标
    ///
    /// # 示例
    ///
    /// ```
    /// use bevy_earth::camera::EarthCamera;
    /// use glam::DVec3;
    ///
    /// let mut camera = EarthCamera::new(1000000.0);
    /// let target = DVec3::new(0.0, 0.0, 7371000.0); // 地球表面上方 1000km
    /// camera.fly_to(target);
    ///
    /// assert_eq!(camera.position, target);
    /// ```
    pub fn fly_to(&mut self, position: DVec3) {
        self.position = position;
        use crate::utils::constants::EARTH_RADIUS_METERS;
        self.height = position.length() - EARTH_RADIUS_METERS; // 减去地球半径
    }

    /// 飞向指定经纬度
    ///
    /// # 参数
    /// * `latitude` - 纬度（度，-90 到 90）
    /// * `longitude` - 经度（度，-180 到 180）
    /// * `height` - 高度（米）
    ///
    /// # 示例
    ///
    /// ```
    /// use bevy_earth::camera::EarthCamera;
    ///
    /// let mut camera = EarthCamera::new(1000000.0);
    /// // 飞向北京上空（约北纬 40°，东经 116°）
    /// camera.fly_to_lat_lon(40.0, 116.0, 500000.0);
    ///
    /// assert_eq!(camera.height, 500000.0);
    /// ```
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
        use crate::utils::constants::EARTH_RADIUS_METERS;
        self.height = (self.height + delta).max(100.0);
        self.position = self.position.normalize() * (self.height + EARTH_RADIUS_METERS);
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
/// 
/// 根据相机位置和高度计算可见的瓦片，用于优化瓦片加载
pub fn update_camera_visibility(
    mut query: Query<(&mut EarthCamera, &Transform)>,
    mut visibility: ResMut<CameraVisibility>,
    time: Res<bevy::prelude::Time>,
) {
    if let Ok((camera, _transform)) = query.get_single_mut() {
        // 根据相机高度确定最大层级
        // 高度越低，需要的细节层级越高
        let max_level = calculate_max_level_from_height(camera.height);
        
        // 计算可见瓦片
        let visible_tiles = calculate_visible_tiles(camera, max_level);
        
        visibility.visible_tiles = visible_tiles;
        visibility.max_level = max_level;
        visibility.last_update = (time.elapsed_seconds() * 1000.0) as u64;
    }
}

/// 根据高度计算最大层级
/// 
/// # Arguments
/// * `height` - 相机距离地球表面的高度（米）
/// 
/// # Returns
/// 推荐的最大瓦片层级
fn calculate_max_level_from_height(height: f64) -> u32 {
    // 地球半径约 6371km
    const EARTH_RADIUS: f64 = 6371000.0;
    
    // 根据高度和视野计算地面覆盖范围
    // 简化公式：覆盖范围 ≈ 2 * height * tan(fov/2)
    // 这里使用经验公式
    match height {
        h if h < 10000.0 => 19,      // < 10km: 城市级别，最高细节
        h if h < 50000.0 => 18,      // 10-50km: 区域级别
        h if h < 100000.0 => 17,     // 50-100km: 省份级别
        h if h < 500000.0 => 16,     // 100-500km
        h if h < 1000000.0 => 15,    // 500-1000km
        h if h < 5000000.0 => 12,    // 1000-5000km: 大洲级别
        h if h < 10000000.0 => 10,   // 5000-10000km: 半球级别
        h if h < 20000000.0 => 8,    // 10000-20000km: 全球级别
        h if h < 50000000.0 => 5,    // 20000-50000km: 远距离
        _ => 3,                       // > 50000km: 最低细节
    }
}

/// 计算可见瓦片列表
/// 
/// 使用简单的视锥体裁剪算法，计算相机能看到的瓦片
/// 
/// # Arguments
/// * `camera` - 地球相机
/// * `max_level` - 最大层级
/// 
/// # Returns
/// 可见瓦片坐标列表
fn calculate_visible_tiles(camera: &EarthCamera, max_level: u32) -> Vec<crate::tiles::TileCoord> {
    use crate::core::WGS84;
    use crate::tiles::TileCoord;
    use std::collections::HashSet;
    
    let mut visible_tiles = HashSet::new();
    
    // 获取相机当前位置的经纬度
    let (lat, lon, _) = WGS84.cartesian_to_geodetic(camera.position);
    
    // 计算相机覆盖的范围（简化版本）
    // 实际应用中应该使用视锥体裁剪
    let coverage_degrees = calculate_coverage_degrees(camera.height);
    
    // 计算覆盖的经纬度范围
    let lat_min = (lat - coverage_degrees).max(-90.0);
    let lat_max = (lat + coverage_degrees).min(90.0);
    let lon_min = (lon - coverage_degrees).max(-180.0);
    let lon_max = (lon + coverage_degrees).min(180.0);
    
    // 对于每个层级，计算覆盖的瓦片
    for level in 0..=max_level {
        let tiles_per_side = 2u32.pow(level);
        
        // 将经纬度范围转换为瓦片坐标范围
        let tile_x_min = ((lon_min + 180.0) / 360.0 * tiles_per_side as f64).floor() as u32;
        let tile_x_max = ((lon_max + 180.0) / 360.0 * tiles_per_side as f64).ceil() as u32;
        let tile_y_min = ((90.0 - lat_max) / 180.0 * tiles_per_side as f64).floor() as u32;
        let tile_y_max = ((90.0 - lat_min) / 180.0 * tiles_per_side as f64).ceil() as u32;
        
        // 添加范围内的所有瓦片
        for x in tile_x_min..=tile_x_min.min(tiles_per_side - 1) {
            for y in tile_y_min..=tile_y_min.min(tiles_per_side - 1) {
                if x < tiles_per_side && y < tiles_per_side {
                    visible_tiles.insert(TileCoord::new(x, y, level));
                }
            }
        }
    }
    
    visible_tiles.into_iter().collect()
}

/// 计算相机覆盖的角度范围（度）
/// 
/// # Arguments
/// * `height` - 相机高度（米）
/// 
/// # Returns
/// 覆盖的角度范围（度）
fn calculate_coverage_degrees(height: f64) -> f64 {
    use std::f64::consts::PI;
    
    const EARTH_RADIUS: f64 = 6371000.0;
    const FOV: f64 = 60.0_f64.to_radians(); // 默认 60 度视野
    
    // 使用三角函数计算覆盖角度
    // tan(coverage/2) = (height * tan(FOV/2)) / EARTH_RADIUS
    let fov_half = FOV / 2.0;
    let coverage_half = ((height * fov_half.tan()) / EARTH_RADIUS).atan();
    
    // 转换为度，并确保不会超过 180 度
    (coverage_half * 2.0).to_degrees().min(180.0)
}