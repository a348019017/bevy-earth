//! 线几何体组件
//!
//! 支持折线、多段线、颜色、宽度等属性

use bevy::prelude::*;
use crate::core::Cartesian3;

/// 线渲染类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineRenderType {
    /// 实线
    Solid,
    /// 虚线
    Dash,
    /// 点线
    Dot,
    /// 虚点混合
    DashDot,
}

/// 线几何体组件
#[derive(Component, Debug, Clone)]
pub struct LineGeometry {
    /// 顶点位置（地心坐标）
    pub positions: Vec<Cartesian3>,
    /// 顶点坐标（经纬度，高度）- 与 positions 索引对应
    pub coordinates: Vec<(f64, f64, f64)>, // (lat, lon, height)
    /// 颜色
    pub color: Color,
    /// 线宽（像素）
    pub width: f32,
    /// 渲染类型
    pub render_type: LineRenderType,
    /// 是否跟随地球曲率（对于长距离线段）
    pub follow_earth_curvature: bool,
    /// 是否闭合（首尾相连）
    pub closed: bool,
    /// 线段数量（用于 LOD）
    pub segments: u32,
    /// 可见性
    pub visible: bool,
    /// 是否启用深度测试
    pub depth_test: bool,
}

impl Default for LineGeometry {
    fn default() -> Self {
        Self {
            positions: Vec::with_capacity(16), // 典型折线顶点数
            coordinates: Vec::with_capacity(16),
            color: Color::WHITE,
            width: 2.0,
            render_type: LineRenderType::Solid,
            follow_earth_curvature: true,
            closed: false,
            segments: 64,
            visible: true,
            depth_test: true,
        }
    }
}

impl LineGeometry {
    /// 从经纬度坐标创建折线
    pub fn from_coordinates(coords: Vec<(f64, f64, f64)>) -> Self {
        let positions: Vec<Cartesian3> = coords
            .iter()
            .map(|(lat, lon, h)| crate::core::WGS84.geodetic_to_cartesian(*lat, *lon, *h))
            .collect();
        
        Self {
            positions,
            coordinates: coords,
            ..default()
        }
    }

    /// 从地心坐标创建折线
    pub fn from_cartesian(positions: Vec<Cartesian3>) -> Self {
        let len = positions.len();
        Self {
            positions,
            coordinates: Vec::with_capacity(len),
            ..default()
        }
    }

    /// 添加顶点
    pub fn add_position(&mut self, lat: f64, lon: f64, height: f64) {
        let pos = crate::core::WGS84.geodetic_to_cartesian(lat, lon, height);
        self.positions.push(pos);
        self.coordinates.push((lat, lon, height));
    }

    /// 设置颜色
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// 设置线宽
    pub fn with_width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// 设置渲染类型
    pub fn with_render_type(mut self, render_type: LineRenderType) -> Self {
        self.render_type = render_type;
        self
    }

    /// 设置是否闭合
    pub fn with_closed(mut self, closed: bool) -> Self {
        self.closed = closed;
        self
    }

    /// 设置是否跟随地球曲率
    pub fn with_curvature(mut self, follow: bool) -> Self {
        self.follow_earth_curvature = follow;
        self
    }

    /// 获取顶点数量
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    /// 获取总长度（米）
    pub fn length(&self) -> f64 {
        let mut total = 0.0;
        for i in 0..self.positions.len().saturating_sub(1) {
            total += (self.positions[i + 1] - self.positions[i]).length();
        }
        total
    }
}

/// 折线样式
#[derive(Component, Debug, Clone)]
pub struct LineStyle {
    pub default_color: Color,
    pub default_width: f32,
    pub hover_color: Color,
    pub selected_color: Color,
}

impl Default for LineStyle {
    fn default() -> Self {
        Self {
            default_color: Color::WHITE,
            default_width: 2.0,
            hover_color: Color::YELLOW,
            selected_color: Color::ORANGE,
        }
    }
}

/// 线段事件
#[derive(Debug, Clone, Event)]
pub struct LineClickEvent {
    pub entity: Entity,
    pub position: Cartesian3,
    pub segment_index: usize,
}

#[derive(Debug, Clone, Event)]
pub struct LineHoverEvent {
    pub entity: Entity,
    pub segment_index: usize,
    pub entering: bool,
}

/// 折线集合
#[derive(Component, Default)]
pub struct LineCollection {
    pub lines: Vec<Entity>,
}