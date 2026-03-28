//! 拾取系统 - 射线检测和交互

use bevy::prelude::*;
use glam::{DVec3, Vec3};
use crate::core::{Ray, Cartesian3, WGS84};

/// 拾取事件
#[derive(Debug, Clone, Event)]
pub struct PickEvent {
    pub entity: Entity,
    pub position: Vec3,
    pub cartographic: Option<(f64, f64, f64)>,  // lat, lon, height
}

/// 拾取结果
#[derive(Debug, Clone)]
pub struct PickResult {
    pub entity: Entity,
    pub position: Vec3,
    pub distance: f64,
}

/// 射线拾取器
pub struct Picker {
    pub enabled: bool,
}

impl Default for Picker {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// 创建从相机出发的射线
pub fn create_pick_ray(
    camera: &Camera,
    camera_transform: &Transform,
    viewport_size: Vec2,
    mouse_position: Vec2,
) -> Option<Ray> {
    // 计算 NDC 坐标
    let ndc_x = (mouse_position.x / viewport_size.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (mouse_position.y / viewport_size.y) * 2.0;

    // 获取相机投影和视图矩阵
    let projection_matrix = camera.projection_matrix();
    let view_matrix = camera.view_matrix();

    // 计算射线
    let inverse_projection = projection_matrix.inverse();
    let inverse_view = view_matrix.inverse();

    // 近平面和远平面上的点
    let near_point = inverse_projection * DVec4::new(ndc_x, ndc_y, -1.0, 1.0);
    let far_point = inverse_projection * DVec4::new(ndc_x, ndc_y, 1.0, 1.0);

    let near_world = inverse_view * DVec4::new(
        near_point.x / near_point.w,
        near_point.y / near_point.w,
        near_point.z / near_point.w,
        1.0,
    );

    let far_world = inverse_view * DVec4::new(
        far_point.x / far_point.w,
        far_point.y / far_point.w,
        far_point.z / far_point.w,
        1.0,
    );

    let origin = DVec3::new(near_world.x, near_world.y, near_world.z);
    let direction = (DVec3::new(far_world.x, far_world.y, far_world.z) - origin).normalize();

    Some(Ray::new(origin, direction))
}

/// 射线与球体相交检测
pub fn ray_intersects_sphere(
    ray: &Ray,
    center: Cartesian3,
    radius: f64,
) -> Option<f64> {
    let oc = ray.origin - center;
    let a = ray.direction.dot(ray.direction);
    let b = 2.0 * oc.dot(ray.direction);
    let c = oc.dot(oc) - radius * radius;
    let discriminant = b * b - 4.0 * a * c;

    if discriminant < 0.0 {
        return None;
    }

    let t1 = (-b - discriminant.sqrt()) / (2.0 * a);
    let t2 = (-b + discriminant.sqrt()) / (2.0 * a);

    if t1 > 0.0 {
        Some(t1)
    } else if t2 > 0.0 {
        Some(t2)
    } else {
        None
    }
}

/// 射线与地球相交检测
pub fn ray_intersects_earth(ray: &Ray) -> Option<Cartesian3> {
    // 使用 WGS84 椭球体
    let radii = DVec3::new(
        WGS84.semi_major_axis,
        WGS84.semi_major_axis,
        WGS84.semi_minor_axis,
    );

    let a = ray.direction.x * ray.direction.x / radii.x / radii.x
        + ray.direction.y * ray.direction.y / radii.y / radii.y
        + ray.direction.z * ray.direction.z / radii.z / radii.z;

    let b = 2.0 * (ray.origin.x * ray.direction.x / radii.x / radii.x
        + ray.origin.y * ray.direction.y / radii.y / radii.y
        + ray.origin.z * ray.direction.z / radii.z / radii.z);

    let c = ray.origin.x * ray.origin.x / radii.x / radii.x
        + ray.origin.y * ray.origin.y / radii.y / radii.y
        + ray.origin.z * ray.origin.z / radii.z / radii.z
        - 1.0;

    let discriminant = b * b - 4.0 * a * c;

    if discriminant < 0.0 {
        return None;
    }

    let t = (-b - discriminant.sqrt()) / (2.0 * a);

    if t > 0.0 {
        Some(ray.point_at(t))
    } else {
        None
    }
}

/// 屏幕坐标转地理坐标
pub fn screen_to_cartographic(
    camera: &Camera,
    camera_transform: &Transform,
    viewport_size: Vec2,
    mouse_position: Vec2,
) -> Option<(f64, f64, f64)> {
    let ray = create_pick_ray(camera, camera_transform, viewport_size, mouse_position)?;

    if let Some(cartesian) = ray_intersects_earth(&ray) {
        let (lat, lon, alt) = WGS84.cartesian_to_geodetic(cartesian);
        return Some((lat, lon, alt));
    }

    None
}