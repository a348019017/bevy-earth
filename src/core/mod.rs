//! 核心坐标系统模块
//! 
//! 提供 WGS84 坐标系统、经纬度与笛卡尔坐标转换等功能

pub mod coordinate;
pub mod ellipsoid;
pub mod transform;
pub mod time;

pub use coordinate::Cartographic;
pub use ellipsoid::WGS84;
pub use transform::*;
pub use time::JulianDate;

use glam::{DVec3, Vec3};

/// 地理坐标（经纬度）
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeoCoordinate {
    /// 纬度 (-90 到 90 度)
    pub latitude: f64,
    /// 经度 (-180 到 180 度)
    pub longitude: f64,
    /// 高度（米）
    pub altitude: f64,
}

impl GeoCoordinate {
    pub fn new(latitude: f64, longitude: f64, altitude: f64) -> Self {
        Self {
            latitude,
            longitude,
            altitude,
        }
    }

    /// 转换为笛卡尔坐标
    pub fn to_cartesian(&self) -> DVec3 {
        WGS84.geodetic_to_cartesian(self.latitude, self.longitude, self.altitude)
    }

    /// 从笛卡尔坐标创建
    pub fn from_cartesian(pos: DVec3) -> Self {
        let (lat, lon, alt) = WGS84.cartesian_to_geodetic(pos);
        Self::new(lat, lon, alt)
    }

    /// 从度转换为弧度
    pub fn from_degrees(latitude: f64, longitude: f64, altitude: f64) -> Self {
        Self {
            latitude: latitude.to_radians(),
            longitude: longitude.to_radians(),
            altitude,
        }
    }

    /// 转换为度
    pub fn to_degrees(&self) -> (f64, f64, f64) {
        (self.latitude.to_degrees(), self.longitude.to_degrees(), self.altitude)
    }
}

impl Default for GeoCoordinate {
    fn default() -> Self {
        Self::new(0.0, 0.0, 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_coordinate_conversion() {
        // 北京坐标
        let beijing = GeoCoordinate::from_degrees(39.9042, 116.4074, 0.0);
        let cartesian = beijing.to_cartesian();
        let back = GeoCoordinate::from_cartesian(cartesian);
        
        assert!((back.latitude.to_degrees() - 39.9042).abs() < 0.001);
        assert!((back.longitude.to_degrees() - 116.4074).abs() < 0.001);
    }
}