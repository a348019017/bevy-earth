//! Bevy Earth - 基于 Rust Bevy 的 3D 地球引擎
//!
//! 一个类似 Cesium 的三维地球引擎，使用 Rust 和 Bevy 构建
//!
//! # 核心特性
//!
//! - 球体渲染与纹理映射
//! - XYZ 瓦片加载系统
//! - 大气层效果
//! - 坐标系统（WGS84）
//! - 相机控制
//! - 实体系统
//! - MVT 矢量瓦片加载和渲染
//! - 视锥体裁剪
//! - 后处理效果 (Bloom/DOF)
//! - 性能监控
//! - GPU 资源池化
//!
//! # 快速开始
//!
//! ```rust
//! use bevy::prelude::*;
//! use bevy_earth::prelude::*;
//!
//! fn main() {
//!     App::new()
//!         .add_plugins(DefaultPlugins)
//!         .add_plugins(BevyEarthPlugin)
//!         .run();
//! }
//! ```

pub mod camera;
pub mod core;
pub mod entities;
pub mod error;
pub mod geometry;
pub mod geojson;
pub mod globe;
// pub mod io;  // TODO
pub mod mvt;
pub mod performance;
pub mod picking;
pub mod render;
pub mod scene;
pub mod tiles;
pub mod terrain;
pub mod tests;

pub use camera::*;
pub use core::*;
pub use error::*;
pub use entities::*;
pub use geometry::*;
pub use geojson::*;
pub use globe::*;
// pub use io::*;
pub use mvt::*;
pub use performance::*;
pub use picking::*;
pub use render::*;
pub use scene::*;
pub use tiles::*;
pub use terrain::*;

/// 预加载模块
pub mod prelude {
    pub use crate::core::*;
    pub use crate::globe::*;
    pub use crate::tiles::*;
    pub use crate::camera::*;
    pub use crate::entities::*;
    pub use crate::terrain::*;
    pub use crate::geometry::*;
    pub use crate::geojson::*;
    pub use crate::mvt::*;
    pub use crate::scene::*;
    pub use crate::performance::*;
    pub use crate::error::*;
    pub use crate::BevyEarthPlugin;
}

/// Bevy Earth 插件
///
/// 主插件，提供完整的三维地球渲染功能
///
/// # 快速开始
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use bevy_earth::prelude::*;
///
/// fn main() {
///     App::new()
///         .add_plugins(DefaultPlugins)
///         .add_plugins(BevyEarthPlugin)
///         .run();
/// }
/// ```
///
/// # 完整示例
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use bevy_earth::prelude::*;
///
/// fn main() {
///     App::new()
///         .add_plugins(DefaultPlugins)
///         .add_plugins(BevyEarthPlugin)
///         .add_systems(Startup, setup)
///         .run();
/// }
///
/// fn setup(mut commands: Commands) {
///     // 添加地球相机
///     commands.spawn((
///         Camera3d::default(),
///         EarthCamera::new(20000000.0), // 20000km 高度
///         Transform::from_xyz(0.0, 0.0, 20000000.0),
///     ));
/// }
/// ```
pub struct BevyEarthPlugin;

impl bevy::prelude::Plugin for BevyEarthPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        // 注册资源
        app.init_resource::<crate::globe::AtmosphereParams>();
        app.init_resource::<crate::globe::TerrainParams>();
        app.init_resource::<crate::scene::Scene>();
        app.init_resource::<crate::performance::PerformanceMonitorResource>::new();
        app.init_resource::<crate::render::GpuResourcePoolResource>::new();
        
        // 注册组件
        app.register_type::<crate::camera::EarthCamera>();
        app.register_type::<crate::entities::EarthEntity>();
        
        // 启动系统
        app.add_systems(bevy::prelude::Update, crate::camera::update_camera_visibility);
        app.add_systems(bevy::prelude::Update, crate::scene::update_scene_state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_coordinate_conversion() {
        use crate::core::WGS84;
        
        let pos = WGS84.geodetic_to_cartesian(0.0, 0.0, 0.0);
        assert!((pos.x - WGS84.semi_major_axis).abs() < 1.0);
    }

    #[test]
    fn test_tile_coord() {
        let coord = TileCoord::new(1, 1, 1);
        assert!(coord.is_valid());
        
        let parent = coord.parent();
        assert!(parent.is_some());
    }

    #[test]
    fn test_frustum_culling() {
        use crate::scene::frustum::{Frustum, FrustumCuller};
        use glam::DMat4;
        
        let frustum = Frustum::from_matrix(DMat4::IDENTITY);
        assert!(frustum.contains_point(DVec3::ZERO));
        
        let mut culler = FrustumCuller::new();
        culler.update(DMat4::IDENTITY);
        assert!(culler.is_visible_sphere(DVec3::ZERO, 0.5));
    }

    #[test]
    fn test_error_handling() {
        let err = EarthError::coordinate("invalid coord");
        assert_eq!(err.error_code(), "E_COORD");
        assert!(!err.is_recoverable());
        
        let err = EarthError::tile("tile not found");
        assert_eq!(err.error_code(), "E_TILE");
    }

    #[test]
    fn test_performance_monitor() {
        use crate::performance::{PerformanceMonitor, PerformanceSample};
        
        let mut monitor = PerformanceMonitor::new(10);
        monitor.begin_frame();
        std::thread::sleep(std::time::Duration::from_millis(16));
        monitor.end_frame();
        
        let sample = monitor.get_current_sample();
        assert!(sample.fps > 0.0);
    }
}