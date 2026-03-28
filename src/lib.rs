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
pub mod globe;
// pub mod io;  // TODO
pub mod picking;
pub mod tiles;

pub use camera::*;
pub use core::*;
pub use entities::*;
pub use globe::*;
// pub use io::*;
pub use picking::*;
pub use tiles::*;

/// 预加载模块
pub mod prelude {
    pub use crate::core::*;
    pub use crate::globe::*;
    pub use crate::tiles::*;
    pub use crate::camera::*;
    pub use crate::entities::*;
    pub use crate::BevyEarthPlugin;
}

/// Bevy Earth 插件
pub struct BevyEarthPlugin;

impl bevy::prelude::Plugin for BevyEarthPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        // 注册资源
        app.init_resource::<crate::globe::AtmosphereParams>();
        app.init_resource::<crate::globe::TerrainParams>();
        
        // 注册组件
        app.register_type::<crate::camera::EarthCamera>();
        app.register_type::<crate::entities::EarthEntity>();
        
        // 启动系统
        app.add_systems(bevy::prelude::Update, crate::camera::update_camera_visibility);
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
}