//! 点几何体组件
//!
//! 支持点标记、图标、颜色、大小等属性

use bevy::prelude::*;
use crate::core::Cartesian3;

/// 点渲染类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointRenderType {
    /// 简单点
    Pixel,
    /// 圆形点
    Circle,
    /// 方形点
    Square,
    /// 公告板（始终朝向相机）
    Billboard,
    /// 自定义图标
    Icon,
}

/// 点几何体组件
#[derive(Component, Debug, Clone)]
pub struct PointGeometry {
    /// 位置（地心坐标）
    pub position: Cartesian3,
    /// 位置（经纬度，高度）
    pub coordinates: Option<(f64, f64, f64)>, // (lat, lon, height)
    /// 渲染类型
    pub render_type: PointRenderType,
    /// 颜色
    pub color: Color,
    /// 点大小（像素或米）
    pub size: f32,
    /// 图标名称（当 render_type 为 Icon 时使用）
    pub icon: Option<String>,
    /// 是否随距离衰减大小
    pub pixel_size_aligned: bool,
    /// 是否启用深度测试
    pub depth_test: bool,
    /// 可见性
    pub visible: bool,
}

impl Default for PointGeometry {
    fn default() -> Self {
        Self {
            position: Cartesian3::ZERO,
            coordinates: None,
            render_type: PointRenderType::Circle,
            color: Color::WHITE,
            size: 10.0,
            icon: None,
            pixel_size_aligned: true,
            depth_test: true,
            visible: true,
        }
    }
}

impl PointGeometry {
    /// 从经纬度创建点
    pub fn from_lat_lon(latitude: f64, longitude: f64, height: f64) -> Self {
        let position = crate::core::WGS84.geodetic_to_cartesian(latitude, longitude, height);
        Self {
            position,
            coordinates: Some((latitude, longitude, height)),
            ..default()
        }
    }

    /// 从地心坐标创建点
    pub fn from_cartesian(position: Cartesian3) -> Self {
        Self {
            position,
            coordinates: None,
            ..default()
        }
    }

    /// 设置颜色
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// 设置大小
    pub fn with_size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// 设置渲染类型
    pub fn with_render_type(mut self, render_type: PointRenderType) -> Self {
        self.render_type = render_type;
        self
    }

    /// 设置图标
    pub fn with_icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self.render_type = PointRenderType::Icon;
        self
    }

    /// 设置是否可见
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

/// 点几何体样式（用于批量设置）
#[derive(Component, Debug, Clone)]
pub struct PointStyle {
    pub default_color: Color,
    pub default_size: f32,
    pub hover_color: Color,
    pub hover_size: f32,
    pub selected_color: Color,
    pub selected_size: f32,
}

impl Default for PointStyle {
    fn default() -> Self {
        Self {
            default_color: Color::WHITE,
            default_size: 10.0,
            hover_color: Color::YELLOW,
            hover_size: 12.0,
            selected_color: Color::ORANGE,
            selected_size: 14.0,
        }
    }
}

/// 点集合（用于批量管理点）
#[derive(Component, Default)]
pub struct PointCollection {
    pub points: Vec<Entity>,
}

/// 点事件
#[derive(Debug, Clone, Event)]
pub struct PointClickEvent {
    pub entity: Entity,
    pub position: Cartesian3,
    pub coordinates: Option<(f64, f64, f64)>,
}

#[derive(Debug, Clone, Event)]
pub struct PointHoverEvent {
    pub entity: Entity,
    pub position: Cartesian3,
    pub entering: bool,
}