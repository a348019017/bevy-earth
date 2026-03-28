//! 坐标定义和转换

use glam::{DVec3, Vec3};

/// 地理坐标（弧度）
#[derive(Debug, Clone, Copy, Default)]
pub struct Cartographic {
    pub longitude: f64,  // 经度 (-π 到 π)
    pub latitude: f64,   // 纬度 (-π/2 到 π/2)
    pub height: f64,    // 高度（米）
}

impl Cartographic {
    pub fn new(longitude: f64, latitude: f64, height: f64) -> Self {
        Self { longitude, latitude, height }
    }

    pub fn from_radians(longitude: f64, latitude: f64, height: f64) -> Self {
        Self { longitude, latitude, height }
    }

    pub fn from_degrees(longitude: f64, latitude: f64, height: f64) -> Self {
        Self {
            longitude: longitude.to_radians(),
            latitude: latitude.to_radians(),
            height,
        }
    }

    pub fn to_radians(&self) -> (f64, f64, f64) {
        (self.longitude, self.latitude, self.height)
    }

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
    pub x: f64,
    pub y: f64,
}

impl ScreenCoordinates {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 射线（用于拾取）
#[derive(Debug, Clone)]
pub struct Ray {
    pub origin: DVec3,
    pub direction: DVec3,
}

impl Ray {
    pub fn new(origin: DVec3, direction: DVec3) -> Self {
        Self {
            direction: direction.normalize(),
            origin,
        }
    }

    /// 射线与椭球体的交点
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
        
        let t1 = (-b - discriminant.sqrt()) / (2.0 * a);
        let t2 = (-b + discriminant.sqrt()) / (2.0 * a);
        
        if t1 > 0.0 {
            Some((t1, t2))
        } else if t2 > 0.0 {
            Some((t2, t2))
        } else {
            None
        }
    }

    /// 获取射线上的点
    pub fn point_at(&self, t: f64) -> DVec3 {
        self.origin + self.direction * t
    }
}

/// 视锥体（用于视锥剔除）
#[derive(Debug, Clone)]
pub struct Frustum {
    pub near: f64,
    pub far: f64,
    pub fov: f64,       // 垂直视野角度
    pub aspect: f64,    // 宽高比
}

impl Frustum {
    pub fn new(fov: f64, aspect: f64, near: f64, far: f64) -> Self {
        Self { fov, aspect, near, far }
    }

    /// 判断点是否在视锥内
    pub fn contains_point(&self, _position: DVec3) -> bool {
        // 简化实现
        true
    }

    /// 判断球体是否与视锥相交
    pub fn intersects_sphere(&self, center: DVec3, radius: f64) -> bool {
        // 简化实现
        let distance = center.length();
        distance - radius < self.far
    }
}