//! 地形遮罩系统
//! 
//! 支持水体遮罩、坡度遮罩等

use std::path::Path;

/// 水体遮罩数据
#[derive(Debug, Clone)]
pub struct WaterMaskData {
    /// 遮罩图像数据
    pub data: Vec<u8>,
    /// 宽度
    pub width: u32,
    /// 高度
    pub height: u32,
}

impl WaterMaskData {
    /// 从内存创建水体遮罩
    pub fn from_raw(data: Vec<u8>, width: u32, height: u32) -> Self {
        Self { data, width, height }
    }
    
    /// 加载默认的全球水体遮罩（简化版）
    /// 
    /// 这是一个程序生成的简化遮罩，标记主要海洋区域
    pub fn create_default() -> Self {
        let width = 360;
        let height = 180;
        let mut data = vec![0u8; (width * height) as usize];
        
        for y in 0..height {
            for x in 0..width {
                let lon = x as f64 / width as f64 * 360.0 - 180.0;
                let lat = 90.0 - y as f64 / height as f64 * 180.0;
                
                // 简化：赤道区域大部分是海洋
                let is_ocean = Self::is_ocean_zone(lat, lon);
                
                let index = (y * width + x) as usize;
                data[index] = if is_ocean { 1 } else { 0 };
            }
        }
        
        Self { data, width, height }
    }
    
    /// 简单判断是否在海洋区域
    fn is_ocean_zone(lat: f64, lon: f64) -> bool {
        // 简化的主要海洋区域判定
        // 太平洋
        if lon < -100.0 && lon > -180.0 && lat < 60.0 && lat > -60.0 {
            return true;
        }
        // 大西洋
        if lon > -80.0 && lon < 0.0 && lat < 60.0 && lat > -60.0 {
            return true;
        }
        // 印度洋
        if lon > 30.0 && lon < 130.0 && lat < 30.0 && lat > -60.0 {
            return true;
        }
        
        // 北冰洋
        if lat > 66.0 {
            return true;
        }
        
        false
    }
    
    /// 查询指定经纬度是否为水域
    /// 
    /// 使用双线性插值获得更平滑的边界
    pub fn sample(&self, lat: f64, lon: f64) -> f32 {
        let x = (lon + 180.0) / 360.0 * self.width as f64;
        let y = (90.0 - lat) / 180.0 * self.height as f64;
        
        let x0 = x.floor() as i32;
        let y0 = y.floor() as i32;
        let x1 = (x0 + 1).min(self.width as i32 - 1);
        let y1 = (y0 + 1).min(self.height as i32 - 1);
        
        let xf = x.fract() as f32;
        let yf = y.fract() as f32;
        
        // 获取四个角的值
        let get_val = |xi, yi| -> f32 {
            if xi < 0 || yi < 0 || xi >= self.width as i32 || yi >= self.height as i32 {
                return 0.0;
            }
            self.data[(yi as u32 * self.width + xi as u32) as usize] as f32
        };
        
        let v00 = get_val(x0, y0);
        let v01 = get_val(x1, y0);
        let v10 = get_val(x0, y1);
        let v11 = get_val(x1, y1);
        
        // 双线性插值
        let v0 = v00 * (1.0 - xf) + v01 * xf;
        let v1 = v10 * (1.0 - xf) + v11 * xf;
        
        v0 * (1.0 - yf) + v1 * yf
    }
    
    /// 采样原始像素值（无插值）
    pub fn sample_raw(&self, lat: f64, lon: f64) -> bool {
        let x = ((lon + 180.0) / 360.0 * self.width as f64) as u32;
        let y = ((90.0 - lat) / 180.0 * self.height as f64) as u32;
        
        if x < self.width && y < self.height {
            self.data[(y * self.width + x) as usize] != 0
        } else {
            false
        }
    }
}

/// 坡度遮罩配置
#[derive(Debug, Clone)]
pub struct SlopeMaskConfig {
    /// 最大允许坡度（度）
    pub max_slope: f32,
    /// 缓冲坡度（度）
    pub buffer_slope: f32,
}

impl Default for SlopeMaskConfig {
    fn default() -> Self {
        Self {
            max_slope: 45.0,
            buffer_slope: 5.0,
        }
    }
}

/// 坡度遮罩计算
pub struct SlopeMask;

impl SlopeMask {
    /// 根据高度数据计算坡度
    /// 
    /// height_data: 高度图数据
    /// width, height: 图像尺寸
    /// cell_size: 单元格大小（米）
    pub fn calculate(
        height_data: &[f32],
        width: u32,
        height: u32,
        cell_size: f32,
        config: &SlopeMaskConfig,
    ) -> Vec<f32> {
        let mut slope_data = vec![0.0f32; height_data.len()];
        
        for y in 1..height - 1 {
            for x in 1..width - 1 {
                let idx = (y * width + x) as usize;
                
                // 获取相邻高度
                let h_left = height_data[(y * width + x - 1) as usize];
                let h_right = height_data[(y * width + x + 1) as usize];
                let h_up = height_data[((y - 1) * width + x) as usize];
                let h_down = height_data[((y + 1) * width + x) as usize];
                
                // 计算梯度
                let dz_dx = (h_right - h_left) / (2.0 * cell_size);
                let dz_dy = (h_down - h_up) / (2.0 * cell_size);
                
                // 计算坡度（度）
                let slope = (dz_dx * dz_dx + dz_dy * dz_dy).sqrt().atan() * 180.0 / std::f32::consts::PI;
                
                // 转换为可通行性（0 = 不可通行，1 = 可通行）
                let passable = ((config.max_slope - slope) / config.buffer_slope).clamp(0.0, 1.0);
                
                slope_data[idx] = passable;
            }
        }
        
        slope_data
    }
}

/// 综合地形遮罩
#[derive(Debug, Clone)]
pub struct TerrainMask {
    /// 水体遮罩
    pub water: Option<WaterMaskData>,
    /// 坡度遮罩
    pub slope: Option<Vec<f32>>,
    /// 雪线（雪覆盖海拔高度）
    pub snow_line: Option<f32>,
}

impl TerrainMask {
    pub fn new() -> Self {
        Self {
            water: None,
            slope: None,
            snow_line: None,
        }
    }
    
    /// 加载默认水体遮罩
    pub fn with_default_water_mask(mut self) -> Self {
        self.water = Some(WaterMaskData::create_default());
        self
    }
    
    /// 加载水体遮罩
    pub fn with_water_mask(mut self, data: WaterMaskData) -> Self {
        self.water = Some(data);
        self
    }
    
    /// 添加坡度遮罩
    pub fn with_slope_mask(mut self, data: Vec<f32>) -> Self {
        self.slope = Some(data);
        self
    }
    
    /// 设置雪线
    pub fn with_snow_line(mut self, line: f32) -> Self {
        self.snow_line = Some(line);
        self
    }
    
    /// 获取可通行性
    /// 
    /// 返回 0-1 之间的值，1 表示完全可通行
    pub fn get_passability(&self, lat: f64, lon: f64, height: f32) -> f32 {
        let mut passability = 1.0;
        
        // 水体检查
        if let Some(water) = &self.water {
            if water.sample(lat, lon) > 0.5 {
                // 浅水可以通行，深水不行
                passability *= if height < 0.0 { 0.5 } else { 0.0 };
            }
        }
        
        // 雪线检查
        if let Some(snow_line) = self.snow_line {
            if height as f32 > snow_line {
                // 雪地降低可通行性
                passability *= 0.7;
            }
        }
        
        // 坡度遮罩需要 x,y 坐标，这里简化处理
        // 实际实现中应该根据位置查找 slope 数组
        
        passability
    }
}

impl Default for TerrainMask {
    fn default() -> Self {
        Self::new()
    }
}

/// 遮罩管理器
pub struct MaskManager {
    masks: Vec<TerrainMask>,
}

impl MaskManager {
    pub fn new() -> Self {
        Self {
            masks: Vec::with_capacity(8), // 典型遮罩数量
        }
    }
    
    pub fn add_mask(&mut self, mask: TerrainMask) {
        self.masks.push(mask);
    }
    
    /// 查询综合可通行性
    pub fn query_passability(&self, lat: f64, lon: f64, height: f32) -> f32 {
        let mut passability = 1.0;
        
        for mask in &self.masks {
            passability *= mask.get_passability(lat, lon, height);
        }
        
        passability
    }
}

impl Default for MaskManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_water_mask() {
        let mask = WaterMaskData::create_default();
        
        // 测试主要海洋区域
        assert!(mask.sample_raw(0.0, -120.0)); // 太平洋
        assert!(mask.sample_raw(30.0, -40.0)); // 大西洋
        
        // 测试陆地
        assert!(!mask.sample_raw(39.9, 116.4)); // 北京
    }
    
    #[test]
    fn test_terrain_mask() {
        let mask = TerrainMask::new()
            .with_default_water_mask();
        
        let pass = mask.get_passability(0.0, -120.0, 0.0);
        // 海洋区域应该不可通行
        assert!(pass < 0.5);
    }
}