//! 3D 几何体组件
//!
//! 支持椭圆、立方体、球体、圆柱体、多面体、圆环等 3D 几何体

use bevy::prelude::*;
use crate::core::{Cartesian3, WGS84};

/// 默认分段数常量
pub const DEFAULT_LAT_SEGMENTS: u32 = 32;
pub const DEFAULT_LON_SEGMENTS: u32 = 64;
pub const DEFAULT_SPHERE_RADIUS: f32 = 100.0;
pub const DEFAULT_BOX_SIZE: f32 = 100.0;
pub const DEFAULT_ELLIPSE_SEMI_MAJOR: f32 = 1000.0;
pub const DEFAULT_ELLIPSE_SEMI_MINOR: f32 = 500.0;
pub const DEFAULT_CYLINDER_RADIUS: f32 = 50.0;
pub const DEFAULT_CYLINDER_HEIGHT: f32 = 200.0;
pub const DEFAULT_POLYHEDRON_RADIUS: f32 = 100.0;
pub const DEFAULT_TORUS_RING_RADIUS: f32 = 100.0;
pub const DEFAULT_TORUS_TUBE_RADIUS: f32 = 30.0;

/// 3D 几何体类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Geometry3DType {
    Ellipse,
    Box,
    Sphere,
    Cylinder,
    Polyhedron,
    Torus,
}

/// 基础 3D 几何体组件
#[derive(Component, Debug, Clone)]
pub struct Geometry3D {
    /// 几何体类型
    pub geometry_type: Geometry3DType,
    /// 位置（地心坐标）
    pub position: Cartesian3,
    /// 位置（经纬度，高度）
    pub coordinates: Option<(f64, f64, f64)>,
    /// 尺寸参数 (x, y, z)
    pub dimensions: Vec3,
    /// 旋转（四元数）
    pub rotation: Quat,
    /// 颜色
    pub color: Color,
    /// 透明度 (0.0 - 1.0)
    pub alpha: f32,
    /// 是否线框模式
    pub wireframe: bool,
    /// 可见性
    pub visible: bool,
    /// 是否启用深度测试
    pub depth_test: bool,
}

impl Geometry3D {
    /// 从经纬度创建几何体
    #[must_use]
    pub fn from_lat_lon(
        geometry_type: Geometry3DType,
        latitude: f64,
        longitude: f64,
        altitude: f64,
    ) -> Self {
        let position = WGS84.geodetic_to_cartesian(latitude.to_radians(), longitude.to_radians(), altitude);
        Self {
            geometry_type,
            position,
            coordinates: Some((latitude, longitude, altitude)),
            dimensions: Vec3::ONE,
            rotation: Quat::IDENTITY,
            color: Color::WHITE,
            alpha: 1.0,
            wireframe: false,
            visible: true,
            depth_test: true,
        }
    }

    /// 从地心坐标创建几何体
    #[must_use]
    pub fn from_cartesian(geometry_type: Geometry3DType, position: Cartesian3) -> Self {
        Self {
            geometry_type,
            position,
            coordinates: None,
            dimensions: Vec3::ONE,
            rotation: Quat::IDENTITY,
            color: Color::WHITE,
            alpha: 1.0,
            wireframe: false,
            visible: true,
            depth_test: true,
        }
    }

    /// 设置尺寸
    #[must_use]
    pub fn with_dimensions(mut self, x: f32, y: f32, z: f32) -> Self {
        self.dimensions = Vec3::new(x, y, z);
        self
    }

    /// 设置颜色
    #[must_use]
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// 设置透明度
    #[must_use]
    pub fn with_alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha.clamp(0.0, 1.0);
        self
    }

    /// 设置旋转
    #[must_use]
    pub fn with_rotation(mut self, rotation: Quat) -> Self {
        self.rotation = rotation;
        self
    }

    /// 设置欧拉角旋转（度数）
    #[must_use]
    pub fn with_euler_rotation(mut self, pitch: f32, yaw: f32, roll: f32) -> Self {
        self.rotation = Quat::from_euler(glam::EulerRot::YXZ, yaw.to_radians(), pitch.to_radians(), roll.to_radians());
        self
    }

    /// 设置线框模式
    #[must_use]
    pub fn with_wireframe(mut self, wireframe: bool) -> Self {
        self.wireframe = wireframe;
        self
    }

    /// 设置是否可见
    #[must_use]
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

/// 椭圆几何体组件
#[derive(Component, Debug, Clone)]
pub struct EllipseGeometry {
    /// 位置（地心坐标）
    pub position: Cartesian3,
    /// 位置（经纬度，高度）
    pub coordinates: Option<(f64, f64, f64)>,
    /// 半长轴（米）
    pub semi_major_axis: f32,
    /// 半短轴（米）
    pub semi_minor_axis: f32,
    /// 旋转角度（度，从北顺时针）
    pub rotation: f32,
    /// 颜色
    pub color: Color,
    /// 填充透明度
    pub fill_alpha: f32,
    /// 边框宽度
    pub outline_width: f32,
    /// 边框颜色
    pub outline_color: Color,
    /// 段数（用于圆形近似）
    pub segments: u32,
    /// 是否填充
    pub filled: bool,
    /// 是否显示边框
    pub show_outline: bool,
    /// 可见性
    pub visible: bool,
}

impl Default for EllipseGeometry {
    fn default() -> Self {
        Self {
            position: Cartesian3::ZERO,
            coordinates: None,
            semi_major_axis: DEFAULT_ELLIPSE_SEMI_MAJOR,
            semi_minor_axis: DEFAULT_ELLIPSE_SEMI_MINOR,
            rotation: 0.0,
            color: Color::BLUE,
            fill_alpha: 0.3,
            outline_width: 2.0,
            outline_color: Color::WHITE,
            segments: 64,
            filled: true,
            show_outline: true,
            visible: true,
        }
    }
}

impl EllipseGeometry {
    /// 从经纬度创建椭圆
    #[must_use]
    pub fn from_lat_lon(latitude: f64, longitude: f64, altitude: f64) -> Self {
        let position = WGS84.geodetic_to_cartesian(latitude.to_radians(), longitude.to_radians(), altitude);
        Self {
            position,
            coordinates: Some((latitude, longitude, altitude)),
            ..default()
        }
    }

    /// 设置半轴
    #[must_use]
    pub fn with_radii(mut self, semi_major: f32, semi_minor: f32) -> Self {
        self.semi_major_axis = semi_major;
        self.semi_minor_axis = semi_minor;
        self
    }

    /// 设置旋转角度
    #[must_use]
    pub fn with_rotation(mut self, degrees: f32) -> Self {
        self.rotation = degrees;
        self
    }

    /// 设置颜色
    #[must_use]
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
}

/// 立方体/书籍几何体组件
#[derive(Component, Debug, Clone)]
pub struct BoxGeometry {
    /// 位置（地心坐标）
    pub position: Cartesian3,
    /// 位置（经纬度，高度）
    pub coordinates: Option<(f64, f64, f64)>,
    /// 尺寸（长，宽，高）
    pub dimensions: Vec3,
    /// 旋转（四元数）
    pub rotation: Quat,
    /// 颜色（可以多个面不同）
    pub colors: BoxColors,
    /// 透明度
    pub alpha: f32,
    /// 是否线框
    pub wireframe: bool,
    /// 边缘颜色
    pub edge_color: Color,
    /// 边缘宽度
    pub edge_width: f32,
    /// 圆角半径
    pub corner_radius: f32,
    /// 可见性
    pub visible: bool,
}

/// 立方体各面颜色
#[derive(Debug, Clone)]
pub struct BoxColors {
    pub px: Color,  // +X
    pub nx: Color,  // -X
    pub py: Color,  // +Y
    pub ny: Color,  // -Y
    pub pz: Color,  // +Z
    pub nz: Color,  // -Z
}

impl Default for BoxColors {
    fn default() -> Self {
        Self {
            px: Color::rgb(0.8, 0.2, 0.2),
            nx: Color::rgb(0.2, 0.8, 0.2),
            py: Color::rgb(0.2, 0.2, 0.8),
            ny: Color::rgb(0.8, 0.8, 0.2),
            pz: Color::rgb(0.2, 0.8, 0.8),
            nz: Color::rgb(0.8, 0.2, 0.8),
        }
    }
}

impl Default for BoxGeometry {
    fn default() -> Self {
        Self {
            position: Cartesian3::ZERO,
            coordinates: None,
            dimensions: Vec3::new(DEFAULT_BOX_SIZE, DEFAULT_BOX_SIZE, DEFAULT_BOX_SIZE),
            rotation: Quat::IDENTITY,
            colors: BoxColors::default(),
            alpha: 1.0,
            wireframe: false,
            edge_color: Color::WHITE,
            edge_width: 1.0,
            corner_radius: 0.0,
            visible: true,
        }
    }
}

impl BoxGeometry {
    /// 从经纬度创建立方体
    #[must_use]
    pub fn from_lat_lon(latitude: f64, longitude: f64, altitude: f64) -> Self {
        let position = WGS84.geodetic_to_cartesian(latitude.to_radians(), longitude.to_radians(), altitude);
        Self {
            position,
            coordinates: Some((latitude, longitude, altitude)),
            ..default()
        }
    }

    /// 设置尺寸
    #[must_use]
    pub fn with_dimensions(mut self, width: f32, height: f32, depth: f32) -> Self {
        self.dimensions = Vec3::new(width, height, depth);
        self
    }

    /// 设置旋转
    #[must_use]
    pub fn with_rotation(mut self, rotation: Quat) -> Self {
        self.rotation = rotation;
        self
    }

    /// 设置统一颜色
    #[must_use]
    pub fn with_color(mut self, color: Color) -> Self {
        self.colors = BoxColors {
            px: color, nx: color,
            py: color, ny: color,
            pz: color, nz: color,
        };
        self
    }
}

/// 球体几何体组件
#[derive(Component, Debug, Clone)]
pub struct SphereGeometry {
    /// 位置（地心坐标）
    pub position: Cartesian3,
    /// 位置（经纬度，高度）
    pub coordinates: Option<(f64, f64, f64)>,
    /// 半径（米）
    pub radius: f32,
    /// 经向分段数
    pub lat_segments: u32,
    /// 纬向分段数
    pub lon_segments: u32,
    /// 颜色
    pub color: Color,
    /// 透明度
    pub alpha: f32,
    /// 是否线框
    pub wireframe: bool,
    /// 边缘颜色
    pub edge_color: Color,
    /// 边缘宽度
    pub edge_width: f32,
    /// 是否使用渐变
    pub use_gradient: bool,
    /// 顶部颜色（用于渐变）
    pub top_color: Color,
    /// 底部颜色（用于渐变）
    pub bottom_color: Color,
    /// 可见性
    pub visible: bool,
}

impl Default for SphereGeometry {
    fn default() -> Self {
        Self {
            position: Cartesian3::ZERO,
            coordinates: None,
            radius: DEFAULT_SPHERE_RADIUS,
            lat_segments: DEFAULT_LAT_SEGMENTS,
            lon_segments: DEFAULT_LON_SEGMENTS,
            color: Color::rgb(0.3, 0.5, 0.8),
            alpha: 1.0,
            wireframe: false,
            edge_color: Color::WHITE,
            edge_width: 1.0,
            use_gradient: false,
            top_color: Color::BLUE,
            bottom_color: Color::RED,
            visible: true,
        }
    }
}

impl SphereGeometry {
    /// 从经纬度创建球体
    #[must_use]
    pub fn from_lat_lon(latitude: f64, longitude: f64, altitude: f64) -> Self {
        let position = WGS84.geodetic_to_cartesian(latitude.to_radians(), longitude.to_radians(), altitude);
        Self {
            position,
            coordinates: Some((latitude, longitude, altitude)),
            ..default()
        }
    }

    /// 设置半径
    #[must_use]
    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// 设置分段数
    #[must_use]
    pub fn with_segments(mut self, lat: u32, lon: u32) -> Self {
        self.lat_segments = lat;
        self.lon_segments = lon;
        self
    }

    /// 设置颜色
    #[must_use]
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
}

/// 圆柱体几何体组件
#[derive(Component, Debug, Clone)]
pub struct CylinderGeometry {
    /// 位置（地心坐标）
    pub position: Cartesian3,
    /// 位置（经纬度，高度）
    pub coordinates: Option<(f64, f64, f64)>,
    /// 顶面半径（米）
    pub top_radius: f32,
    /// 底面半径（米）
    pub bottom_radius: f32,
    /// 高度（米）
    pub height: f32,
    /// 径向分段数
    pub radial_segments: u32,
    /// 高度分段数
    pub height_segments: u32,
    /// 顶面是否开放
    pub top_open: bool,
    /// 底面是否开放
    pub bottom_open: bool,
    /// 颜色
    pub color: Color,
    /// 透明度
    pub alpha: f32,
    /// 是否线框
    pub wireframe: bool,
    /// 边缘颜色
    pub edge_color: Color,
    /// 旋转（度，从 +Z 轴）
    pub rotation: f32,
    /// 可见性
    pub visible: bool,
}

impl Default for CylinderGeometry {
    fn default() -> Self {
        Self {
            position: Cartesian3::ZERO,
            coordinates: None,
            top_radius: DEFAULT_CYLINDER_RADIUS,
            bottom_radius: DEFAULT_CYLINDER_RADIUS,
            height: DEFAULT_CYLINDER_HEIGHT,
            radial_segments: 32,
            height_segments: 1,
            top_open: false,
            bottom_open: false,
            color: Color::rgb(0.6, 0.6, 0.6),
            alpha: 1.0,
            wireframe: false,
            edge_color: Color::WHITE,
            rotation: 0.0,
            visible: true,
        }
    }
}

impl CylinderGeometry {
    /// 从经纬度创建圆柱体
    #[must_use]
    pub fn from_lat_lon(latitude: f64, longitude: f64, altitude: f64) -> Self {
        let position = WGS84.geodetic_to_cartesian(latitude.to_radians(), longitude.to_radians(), altitude);
        Self {
            position,
            coordinates: Some((latitude, longitude, altitude)),
            ..default()
        }
    }

    /// 设置半径和高度
    #[must_use]
    pub fn with_dimensions(mut self, top: f32, bottom: f32, height: f32) -> Self {
        self.top_radius = top;
        self.bottom_radius = bottom;
        self.height = height;
        self
    }

    /// 设置统一半径
    #[must_use]
    pub fn with_radius(mut self, radius: f32) -> Self {
        self.top_radius = radius;
        self.bottom_radius = radius;
        self
    }

    /// 设置颜色
    #[must_use]
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
}

/// 多面体类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PolyhedronType {
    Tetrahedron,      // 正四面体
    Octahedron,       // 正八面体
    Dodecahedron,     // 正十二面体
    Icosahedron,      // 正二十面体
    Custom,           // 自定义
}

/// 多面体几何体组件
#[derive(Component, Debug, Clone)]
pub struct PolyhedronGeometry {
    /// 位置（地心坐标）
    pub position: Cartesian3,
    /// 位置（经纬度，高度）
    pub coordinates: Option<(f64, f64, f64)>,
    /// 多面体类型
    pub polyhedron_type: PolyhedronType,
    /// 外接圆半径
    pub radius: f32,
    /// 缩放 (x, y, z)
    pub scale: Vec3,
    /// 旋转（四元数）
    pub rotation: Quat,
    /// 面颜色
    pub face_color: Color,
    /// 边缘颜色
    pub edge_color: Color,
    /// 边缘宽度
    pub edge_width: f32,
    /// 透明度
    pub alpha: f32,
    /// 是否显示边缘
    pub show_edges: bool,
    /// 是否线框
    pub wireframe: bool,
    /// 可见性
    pub visible: bool,
}

impl Default for PolyhedronGeometry {
    fn default() -> Self {
        Self {
            position: Cartesian3::ZERO,
            coordinates: None,
            polyhedron_type: PolyhedronType::Icosahedron,
            radius: DEFAULT_POLYHEDRON_RADIUS,
            scale: Vec3::ONE,
            rotation: Quat::IDENTITY,
            face_color: Color::rgb(0.4, 0.6, 0.8),
            edge_color: Color::WHITE,
            edge_width: 1.5,
            alpha: 1.0,
            show_edges: true,
            wireframe: false,
            visible: true,
        }
    }
}

impl PolyhedronGeometry {
    /// 从经纬度创建多面体
    #[must_use]
    pub fn from_lat_lon(latitude: f64, longitude: f64, altitude: f64) -> Self {
        let position = WGS84.geodetic_to_cartesian(latitude.to_radians(), longitude.to_radians(), altitude);
        Self {
            position,
            coordinates: Some((latitude, longitude, altitude)),
            ..default()
        }
    }

    /// 设置类型
    #[must_use]
    pub fn with_type(mut self, polyhedron_type: PolyhedronType) -> Self {
        self.polyhedron_type = polyhedron_type;
        self
    }

    /// 设置半径
    #[must_use]
    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// 设置缩放
    #[must_use]
    pub fn with_scale(mut self, scale: Vec3) -> Self {
        self.scale = scale;
        self
    }

    /// 设置颜色
    #[must_use]
    pub fn with_color(mut self, color: Color) -> Self {
        self.face_color = color;
        self
    }
}

/// 圆环几何体组件
#[derive(Component, Debug, Clone)]
pub struct TorusGeometry {
    /// 位置（地心坐标）
    pub position: Cartesian3,
    /// 位置（经纬度，高度）
    pub coordinates: Option<(f64, f64, f64)>,
    /// 圆环半径（中心到管中心）
    pub ring_radius: f32,
    /// 管半径
    pub tube_radius: f32,
    /// 圆环分段数
    pub radial_segments: u32,
    /// 管分段数
    pub tubular_segments: u32,
    /// 旋转（四元数）
    pub rotation: Quat,
    /// 颜色
    pub color: Color,
    /// 透明度
    pub alpha: f32,
    /// 是否线框
    pub wireframe: bool,
    /// 边缘颜色
    pub edge_color: Color,
    /// 可见性
    pub visible: bool,
}

impl Default for TorusGeometry {
    fn default() -> Self {
        Self {
            position: Cartesian3::ZERO,
            coordinates: None,
            ring_radius: DEFAULT_TORUS_RING_RADIUS,
            tube_radius: DEFAULT_TORUS_TUBE_RADIUS,
            radial_segments: 48,
            tubular_segments: 24,
            rotation: Quat::IDENTITY,
            color: Color::rgb(0.7, 0.3, 0.3),
            alpha: 1.0,
            wireframe: false,
            edge_color: Color::WHITE,
            visible: true,
        }
    }
}

impl TorusGeometry {
    /// 从经纬度创建圆环
    #[must_use]
    pub fn from_lat_lon(latitude: f64, longitude: f64, altitude: f64) -> Self {
        let position = WGS84.geodetic_to_cartesian(latitude.to_radians(), longitude.to_radians(), altitude);
        Self {
            position,
            coordinates: Some((latitude, longitude, altitude)),
            ..default()
        }
    }

    /// 设置半径
    #[must_use]
    pub fn with_radii(mut self, ring: f32, tube: f32) -> Self {
        self.ring_radius = ring;
        self.tube_radius = tube;
        self
    }

    /// 设置分段数
    #[must_use]
    pub fn with_segments(mut self, radial: u32, tubular: u32) -> Self {
        self.radial_segments = radial;
        self.tubular_segments = tubular;
        self
    }

    /// 设置旋转
    #[must_use]
    pub fn with_rotation(mut self, rotation: Quat) -> Self {
        self.rotation = rotation;
        self
    }

    /// 设置颜色
    #[must_use]
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
}

/// 3D 几何体集合
#[derive(Component, Default)]
pub struct Geometry3DCollection {
    pub entities: Vec<Entity>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_geometry3d_from_lat_lon() {
        let geom = Geometry3D::from_lat_lon(Geometry3DType::Sphere, 39.0, 116.0, 100.0);
        assert!(geom.coordinates.is_some());
        assert_eq!(geom.geometry_type, Geometry3DType::Sphere);
    }

    #[test]
    fn test_sphere_geometry_default() {
        let sphere = SphereGeometry::default();
        assert_eq!(sphere.radius, DEFAULT_SPHERE_RADIUS);
        assert_eq!(sphere.lat_segments, DEFAULT_LAT_SEGMENTS);
        assert_eq!(sphere.lon_segments, DEFAULT_LON_SEGMENTS);
    }

    #[test]
    fn test_box_geometry_with_dimensions() {
        let box_geom = BoxGeometry::default()
            .with_dimensions(10.0, 20.0, 30.0);
        assert_eq!(box_geom.dimensions, Vec3::new(10.0, 20.0, 30.0));
    }

    #[test]
    fn test_ellipse_geometry_with_radii() {
        let ellipse = EllipseGeometry::default()
            .with_radii(500.0, 250.0);
        assert_eq!(ellipse.semi_major_axis, 500.0);
        assert_eq!(ellipse.semi_minor_axis, 250.0);
    }

    #[test]
    fn test_cylinder_geometry_with_radius() {
        let cylinder = CylinderGeometry::default()
            .with_radius(100.0);
        assert_eq!(cylinder.top_radius, 100.0);
        assert_eq!(cylinder.bottom_radius, 100.0);
    }
}
