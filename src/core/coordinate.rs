//! 坐标定义和转换
//!
//! 提供地理坐标、笛卡尔坐标、屏幕坐标等坐标系统定义和转换

use glam::{DVec3, Vec3};

/// 地球半径常量（米）
pub const EARTH_RADIUS: f64 = 6_371_000.0;

/// 地理坐标（弧度）
#[derive(Debug, Clone, Copy, Default)]
pub struct Cartographic {
    /// 经度 (-π 到 π)
    pub longitude: f64,
    /// 纬度 (-π/2 到 π/2)
    pub latitude: f64,
    /// 高度（米）
    pub height: f64,
}

impl Cartographic {
    /// 创建新的地理坐标
    #[must_use]
    pub fn new(longitude: f64, latitude: f64, height: f64) -> Self {
        Self { longitude, latitude, height }
    }

    /// 从弧度创建地理坐标
    #[must_use]
    pub fn from_radians(longitude: f64, latitude: f64, height: f64) -> Self {
        Self { longitude, latitude, height }
    }

    /// 从角度创建地理坐标
    #[must_use]
    pub fn from_degrees(longitude: f64, latitude: f64, height: f64) -> Self {
        Self {
            longitude: longitude.to_radians(),
            latitude: latitude.to_radians(),
            height,
        }
    }

    /// 转换为弧度表示
    #[must_use]
    pub fn to_radians(&self) -> (f64, f64, f64) {
        (self.longitude, self.latitude, self.height)
    }

    /// 转换为角度表示
    #[must_use]
    pub fn to_degrees(&self) -> (f64, f64, f64) {
        (
            self.longitude.to_degrees(),
            self.latitude.to_degrees(),
            self.height,
        )
    }
}

/// 笛卡尔坐标（米）
pub type Cartesian3 = DVec3;

/// 屏幕坐标
#[derive(Debug, Clone, Copy, Default)]
pub struct ScreenCoordinates {
    /// X 坐标（像素）
    pub x: f64,
    /// Y 坐标（像素）
    pub y: f64,
}

impl ScreenCoordinates {
    /// 创建新的屏幕坐标
    #[must_use]
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 射线（用于拾取）
#[derive(Debug, Clone)]
pub struct Ray {
    /// 射线原点
    pub origin: DVec3,
    /// 射线方向（已归一化）
    pub direction: DVec3,
}

impl Ray {
    /// 创建新的射线
    #[must_use]
    pub fn new(origin: DVec3, direction: DVec3) -> Self {
        Self {
            direction: direction.normalize(),
            origin,
        }
    }

    /// 射线与椭球体的交点
    ///
    /// 返回两个交点参数 t1, t2（如果存在）
    #[must_use]
    pub fn intersect_ellipsoid(&self, radii: DVec3) -> Option<(f64, f64)> {
        let a = self.direction.x * self.direction.x / radii.x / radii.x
            + self.direction.y * self.direction.y / radii.y / radii.y
            + self.direction.z * self.direction.z / radii.z / radii.z;
        
        let b = 2.0 * (self.origin.x * self.direction.x / radii.x / radii.x
            + self.origin.y * self.direction.y / radii.y / radii.y
            + self.origin.z * self.direction.z / radii.z / radii.z);
        
        let c = self.origin.x * self.origin.x / radii.x / radii.x
            + self.origin.y * self.origin.y / radii.y / radii.y
            + self.origin.z * self.origin.z / radii.z / radii.z
            - 1.0;
        
        let discriminant = b * b - 4.0 * a * c;
        
        if discriminant < 0.0 {
            return None;
        }
        
        let sqrt_discriminant = discriminant.sqrt();
        let t1 = (-b - sqrt_discriminant) / (2.0 * a);
        let t2 = (-b + sqrt_discriminant) / (2.0 * a);
        
        if t1 > 0.0 {
            Some((t1, t2))
        } else if t2 > 0.0 {
            Some((t2, t2))
        } else {
            None
        }
    }

    /// 获取射线上的点
    #[must_use]
    pub fn point_at(&self, t: f64) -> DVec3 {
        self.origin + self.direction * t
    }
}

/// 简化的视锥体（用于视锥剔除）
/// 注意：更完整的视锥体实现在 scene::frustum 模块中
#[derive(Debug, Clone)]
pub struct Frustum {
    /// 近平面距离
    pub near: f64,
    /// 远平面距离
    pub far: f64,
    /// 垂直视野角度（弧度）
    pub fov: f64,
    /// 宽高比
    pub aspect: f64,
}

impl Frustum {
    /// 创建新的视锥体
    #[must_use]
    pub fn new(fov: f64, aspect: f64, near: f64, far: f64) -> Self {
        Self { fov, aspect, near, far }
    }

    /// 判断点是否在视锥内
    #[must_use]
    pub fn contains_point(&self, _position: DVec3) -> bool {
        // 简化实现
        true
    }

    /// 判断球体是否与视锥相交
    #[must_use]
    pub fn intersects_sphere(&self, center: DVec3, radius: f64) -> bool {
        // 简化实现
        let distance = center.length();
        distance - radius < self.far
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cartographic_from_degrees() {
        let coord = Cartographic::from_degrees(116.0, 39.0, 100.0);
        assert!((coord.latitude - 39.0_f64.to_radians()).abs() < 1e-10);
        assert!((coord.longitude - 116.0_f64.to_radians()).abs() < 1e-10);
        assert_eq!(coord.height, 100.0);
    }

    #[test]
    fn test_cartographic_to_degrees() {
        let coord = Cartographic::from_radians(std::f64::consts::PI, std::f64::consts::PI / 2.0, 0.0);
        let (lon, lat, h) = coord.to_degrees();
        assert!((lon - 180.0).abs() < 1e-10);
        assert!((lat - 90.0).abs() < 1e-10);
        assert_eq!(h, 0.0);
    }

    #[test]
    fn test_ray_intersect_ellipsoid() {
        let ray = Ray::new(DVec3::new(0.0, 0.0, 10.0), DVec3::new(0.0, 0.0, -1.0));
        let radii = DVec3::new(1.0, 1.0, 1.0);
        let result = ray.intersect_ellipsoid(radii);
        assert!(result.is_some());
    }

    #[test]
    fn test_ray_point_at() {
        let ray = Ray::new(DVec3::ZERO, DVec3::Z);
        let point = ray.point_at(5.0);
        assert_eq!(point, DVec3::new(0.0, 0.0, 5.0));
    }

    #[test]
    fn test_screen_coordinates() {
        let screen = ScreenCoordinates::new(100.0, 200.0);
        assert_eq!(screen.x, 100.0);
        assert_eq!(screen.y, 200.0);
    }
}
