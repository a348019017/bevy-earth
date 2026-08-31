//! 面几何体组件
//!
//! 支持填充面、边框、透明度等属性

use bevy::prelude::*;
use crate::core::Cartesian3;

/// 面渲染类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PolygonRenderType {
    /// 填充面
    Fill,
    /// 边框线
    Outline,
    /// 填充 + 边框
    FillAndOutline,
    /// 拉伸到高度
    Extruded,
}

/// 面的材质类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PolygonMaterialType {
    /// 纯色
    Color,
    /// 图案填充
    Pattern,
    /// 纹理填充
    Texture,
}

/// 边框样式
#[derive(Debug, Clone)]
pub struct OutlineStyle {
    pub color: Color,
    pub width: f32,
    /// 虚线模式 [实线段长度, 间隔长度]
    pub dash_pattern: Option<(f32, f32)>,
}

impl Default for OutlineStyle {
    fn default() -> Self {
        Self {
            color: Color::BLACK,
            width: 1.0,
            dash_pattern: None,
        }
    }
}

/// 面几何体组件
#[derive(Component, Debug, Clone)]
pub struct PolygonGeometry {
    /// 外环顶点（地心坐标）
    pub exterior_ring: Vec<Cartesian3>,
    /// 外环坐标（经纬度，高度）
    pub exterior_coordinates: Vec<(f64, f64, f64)>,
    /// 内环（孔洞）
    pub interior_rings: Vec<Vec<Cartesian3>>,
    /// 内环坐标
    pub interior_coordinates: Vec<Vec<(f64, f64, f64)>>,
    /// 填充颜色
    pub fill_color: Color,
    /// 填充透明度 (0.0 - 1.0)
    pub fill_alpha: f32,
    /// 边框样式
    pub outline: Option<OutlineStyle>,
    /// 渲染类型
    pub render_type: PolygonRenderType,
    /// 拉伸高度（用于 Extruded 类型，米）
    pub extruded_height: f64,
    /// 材质类型
    pub material_type: PolygonMaterialType,
    /// 纹理名称（当 material_type 为 Texture 时使用）
    pub texture: Option<String>,
    /// 图案名称（当 material_type 为 Pattern 时使用）
    pub pattern: Option<String>,
    /// 可见性
    pub visible: bool,
    /// 是否启用深度测试
    pub depth_test: bool,
}

impl Default for PolygonGeometry {
    fn default() -> Self {
        Self {
            exterior_ring: Vec::with_capacity(8), // 典型多边形顶点数
            exterior_coordinates: Vec::with_capacity(8),
            interior_rings: Vec::with_capacity(2), // 典型孔洞数
            interior_coordinates: Vec::with_capacity(2),
            fill_color: Color::GRAY,
            fill_alpha: 0.5,
            outline: Some(OutlineStyle::default()),
            render_type: PolygonRenderType::FillAndOutline,
            extruded_height: 0.0,
            material_type: PolygonMaterialType::Color,
            texture: None,
            pattern: None,
            visible: true,
            depth_test: true,
        }
    }
}

impl PolygonGeometry {
    /// 从经纬度坐标创建多边形
    pub fn from_coordinates(coords: Vec<(f64, f64, f64)>) -> Self {
        let positions: Vec<Cartesian3> = coords
            .iter()
            .map(|(lat, lon, h)| crate::core::WGS84.geodetic_to_cartesian(*lat, *lon, *h))
            .collect();
        
        Self {
            exterior_ring: positions,
            exterior_coordinates: coords,
            ..default()
        }
    }

    /// 从地心坐标创建多边形
    pub fn from_cartesian(positions: Vec<Cartesian3>) -> Self {
        let len = positions.len();
        Self {
            exterior_ring: positions,
            exterior_coordinates: Vec::with_capacity(len),
            ..default()
        }
    }

    /// 从带孔洞的坐标创建多边形
    pub fn with_holes(
        exterior: Vec<(f64, f64, f64)>,
        holes: Vec<Vec<(f64, f64, f64)>>,
    ) -> Self {
        let exterior_ring: Vec<Cartesian3> = exterior
            .iter()
            .map(|(lat, lon, h)| crate::core::WGS84.geodetic_to_cartesian(*lat, *lon, *h))
            .collect();
        
        let interior_rings: Vec<Vec<Cartesian3>> = holes
            .iter()
            .map(|hole| {
                hole.iter()
                    .map(|(lat, lon, h)| crate::core::WGS84.geodetic_to_cartesian(*lat, *lon, *h))
                    .collect()
            })
            .collect();
        
        Self {
            exterior_ring,
            exterior_coordinates: exterior,
            interior_rings,
            interior_coordinates: holes,
            ..default()
        }
    }

    /// 添加内环（孔洞）
    pub fn add_hole(&mut self, hole: Vec<(f64, f64, f64)>) {
        let hole_positions: Vec<Cartesian3> = hole
            .iter()
            .map(|(lat, lon, h)| crate::core::WGS84.geodetic_to_cartesian(*lat, *lon, *h))
            .collect();
        
        self.interior_rings.push(hole_positions);
        self.interior_coordinates.push(hole);
    }

    /// 设置填充颜色
    pub fn with_fill_color(mut self, color: Color) -> Self {
        self.fill_color = color;
        self
    }

    /// 设置填充透明度
    pub fn with_fill_alpha(mut self, alpha: f32) -> Self {
        self.fill_alpha = alpha.clamp(0.0, 1.0);
        self
    }

    /// 设置边框样式
    pub fn with_outline(mut self, outline: OutlineStyle) -> Self {
        self.outline = Some(outline);
        self
    }

    /// 无边框
    pub fn without_outline(mut self) -> Self {
        self.outline = None;
        self
    }

    /// 设置拉伸高度
    pub fn with_extruded_height(mut self, height: f64) -> Self {
        self.extruded_height = height;
        if height > 0.0 {
            self.render_type = PolygonRenderType::Extruded;
        }
        self
    }

    /// 设置是否可见
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// 获取顶点数量
    pub fn vertex_count(&self) -> usize {
        self.exterior_ring.len()
    }

    /// 获取孔洞数量
    pub fn hole_count(&self) -> usize {
        self.interior_rings.len()
    }

    /// 计算面积（近似，在球面上）
    pub fn approximate_area(&self) -> f64 {
        use crate::utils::constants::EARTH_RADIUS_METERS;
        // 简化的面积计算（适用于小面积多边形）
        let mut area = 0.0;
        let n = self.exterior_coordinates.len();
        
        if n < 3 {
            return 0.0;
        }
        
        for i in 0..n {
            let (lat1, lon1, _) = self.exterior_coordinates[i];
            let (lat2, lon2, _) = self.exterior_coordinates[(i + 1) % n];
            
            area += (lon2 - lon1) * (2.0 + lat1.sin() + lat2.sin());
        }
        
        area = (area / 2.0).abs() * EARTH_RADIUS_METERS * EARTH_RADIUS_METERS;
        area
    }
}

/// 多边形样式
#[derive(Component, Debug, Clone)]
pub struct PolygonStyle {
    pub default_fill_color: Color,
    pub default_fill_alpha: f32,
    pub default_outline_color: Color,
    pub default_outline_width: f32,
    pub hover_fill_color: Color,
    pub hover_outline_color: Color,
    pub selected_fill_color: Color,
    pub selected_outline_color: Color,
}

impl Default for PolygonStyle {
    fn default() -> Self {
        Self {
            default_fill_color: Color::GRAY,
            default_fill_alpha: 0.5,
            default_outline_color: Color::BLACK,
            default_outline_width: 1.0,
            hover_fill_color: Color::YELLOW.with_alpha(0.6),
            hover_outline_color: Color::YELLOW,
            selected_fill_color: Color::ORANGE.with_alpha(0.6),
            selected_outline_color: Color::ORANGE,
        }
    }
}

/// 多边形事件
#[derive(Debug, Clone, Event)]
pub struct PolygonClickEvent {
    pub entity: Entity,
    pub position: Cartesian3,
    /// 点击位置在外环上的顶点索引
    pub vertex_index: Option<usize>,
}

#[derive(Debug, Clone, Event)]
pub struct PolygonHoverEvent {
    pub entity: Entity,
    pub entering: bool,
}

/// 多边形集合
#[derive(Component, Default)]
pub struct PolygonCollection {
    pub polygons: Vec<Entity>,
}