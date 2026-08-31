//! MVT (Mapbox Vector Tile) 模块
//!
//! 提供 MVT 矢量瓦片加载、解析和渲染功能
//! 参考 MapLibre GL JS 的 VectorTileSource 设计
//!
//! # 核心功能
//!
//! - MVT 瓦片解析（使用 prost）
//! - VectorTileSource 瓦片源管理
//! - 图层样式配置
//! - 要素查询和 hit testing
//!
//! # 使用示例
//!
//! ```rust
//! use bevy::prelude::*;
//! use bevy_earth::mvt::*;
//!
//! // 创建矢量瓦片源
//! let source = VectorTileSource::new("openstreetmap", "https://tile.openstreetmap.org/{z}/{x}/{y}.pbf");
//!
//! // 添加图层样式
//! let style = LayerStyle::default()
//!     .with_line_color(Color::rgb(0.3, 0.3, 0.3))
//!     .with_line_width(1.0);
//! ```

pub mod decoder;
pub mod source;
pub mod layer;
pub mod style;

pub use decoder::*;
pub use source::*;
pub use layer::*;
pub use style::*;

/// 预加载模块
pub mod prelude {
    pub use crate::mvt::*;
}