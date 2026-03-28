//! 椭球体定义
//! 
//! WGS84 椭球体参数和坐标转换

use glam::{DVec3, Vec3};

/// 地球椭球体
#[derive(Debug, Clone, Copy)]
pub struct Ellipsoid {
    /// 长半轴（米）
    pub semi_major_axis: f64,
    /// 短半轴（米）
    pub semi_minor_axis: f64,
    /// 扁率
    pub flattening: f64,
    /// 第一偏心率的平方
    pub eccentricity_squared: f64,
}

impl Default for Ellipsoid {
    fn default() -> Self {
        WGS84
    }
}

impl Ellipsoid {
    /// 根据长半轴和扁率创建椭球体
    pub fn new(semi_major_axis: f64, flattening: f64) -> Self {
        let semi_minor_axis = semi_major_axis * (1.0 - flattening);
        let eccentricity_squared = (semi_major_axis.powi(2) - semi_minor_axis.powi(2)) 
            / semi_major_axis.powi(2);
        
        Self {
            semi_major_axis,
            semi_minor_axis,
            flattening,
            eccentricity_squared,
        }
    }

    /// 地理坐标转换为笛卡尔坐标
    pub fn geodetic_to_cartesian(&self, latitude: f64, longitude: f64, altitude: f64) -> DVec3 {
        let sin_lat = latitude.sin();
        let cos_lat = latitude.cos();
        let sin_lon = longitude.sin();
        let cos_lon = longitude.cos();
        
        let N = self.semi_major_axis / (1.0 - self.eccentricity_squared * sin_lat * sin_lat).sqrt();
        
        let x = (N + altitude) * cos_lat * cos_lon;
        let y = (N + altitude) * cos_lat * sin_lon;
        let z = (N * (1.0 - self.eccentricity_squared) + altitude) * sin_lat;
        
        DVec3::new(x, y, z)
    }

    /// 笛卡尔坐标转换为地理坐标
    pub fn cartesian_to_geodetic(&self, position: DVec3) -> (f64, f64, f64) {
        let x = position.x;
        let y = position.y;
        let z = position.z;
        
        let p = (x * x + y * y).sqrt();
        let lon = y.atan2(x);
        
        let mut lat = z.atan2(p * (1.0 - self.eccentricity_squared));
        let mut sin_lat = lat.sin();
        let mut N = self.semi_major_axis / (1.0 - self.eccentricity_squared * sin_lat * sin_lat).sqrt();
        
        // 迭代计算纬度
        for _ in 0..5 {
            let sin_lat_prev = sin_lat;
            sin_lat = (z + self.eccentricity_squared * N * sin_lat).atan2(p);
            N = self.semi_major_axis / (1.0 - self.eccentricity_squared * sin_lat * sin_lat).sqrt();
            
            if (sin_lat - sin_lat_prev).abs() < 1e-12 {
                break;
            }
        }
        
        lat = z.atan2(p * (1.0 - self.eccentricity_squared * sin_lat * sin_lat));
        let alt = p / lat.cos() - N;
        
        (lat, lon, alt)
    }

    /// 计算表面法线
    pub fn geodetic_surface_normal(&self, latitude: f64, longitude: f64) -> DVec3 {
        let sin_lat = latitude.sin();
        let cos_lat = latitude.cos();
        let sin_lon = longitude.sin();
        let cos_lon = longitude.cos();
        
        DVec3::new(
            cos_lat * cos_lon,
            cos_lat * sin_lon,
            sin_lat
        ).normalize()
    }

    /// 计算局部切线框架
    pub fn local_frame(&self, position: DVec3) -> (DVec3, DVec3, DVec3) {
        let (lat, lon, _) = self.cartesian_to_geodetic(position);
        let normal = self.geodetic_surface_normal(lat, lon);
        
        let east = DVec3::new(-lon.sin(), lon.cos(), 0.0).normalize();
        let north = normal.cross(east).normalize();
        
        (east, north, normal)
    }
}

/// WGS84 标准地球椭球体
pub const WGS84: Ellipsoid = Ellipsoid {
    semi_major_axis: 6378137.0,
    semi_minor_axis: 6356752.314245,
    flattening: 1.0 / 298.257223563,
    eccentricity_squared: 0.00669437999014,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wgs84_conversion() {
        let pos = WGS84.geodetic_to_cartesian(0.0, 0.0, 0.0);
        assert!((pos.x - WGS84.semi_major_axis).abs() < 1.0);
        
        let (lat, lon, alt) = WGS84.cartesian_to_geodetic(pos);
        assert!(lat.abs() < 0.001);
        assert!(lon.abs() < 0.001);
    }
}