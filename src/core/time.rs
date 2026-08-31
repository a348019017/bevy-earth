//! 时间系统
//! 
//! 使用儒略日（Julian Date）进行时间计算

use std::time::{SystemTime, UNIX_EPOCH};

/// 儒略日（Julian Date）
/// 
/// 公元前 4713 年 1 月 1 日中午 12:00 UTC 起到现在经过的天数
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JulianDate {
    /// 儒略日数
    pub days: f64,
    /// 每天内的秒数
    pub seconds_of_day: f64,
}

impl JulianDate {
    /// 从 SystemTime 创建
    pub fn from_system_time(time: SystemTime) -> Self {
        let duration = time.duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        let days = duration / 86400.0;
        Self {
            days: 2440587.5 + days,  // Unix 起始日期的儒略日
            seconds_of_day: (duration % 86400.0).floor(),
        }
    }

    /// 从年月日时分秒创建
    pub fn from_ymd_hms(
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
    ) -> Self {
        // 计算儒略日（简化实现）
        let mut y = year;
        let mut m = month as i32;
        
        if m <= 2 {
            y -= 1;
            m += 12;
        }
        
        let a = y / 100;
        let b = 2 - a + a / 4;
        
        let jd = (365.25 * (y + 4716) as f64).floor()
            + (30.6001 * (m + 1) as f64).floor()
            + day as f64
            + b
            - 1524.5
            + (hour as f64 + minute as f64 / 60.0 + second as f64 / 3600.0) / 24.0;
        
        Self {
            days: jd.floor(),
            seconds_of_day: (jd.fract() * 86400.0).round(),
        }
    }

    /// 转换为 SystemTime
    pub fn to_system_time(&self) -> SystemTime {
        let total_days = self.days - 2440587.5;
        let total_seconds = (total_days * 86400.0 + self.seconds_of_day).round() as u64;
        UNIX_EPOCH + std::time::Duration::from_secs(total_seconds)
    }

    /// 获取当前时间
    pub fn now() -> Self {
        Self::from_system_time(SystemTime::now())
    }

    /// 加上秒数
    pub fn add_seconds(&self, seconds: f64) -> Self {
        let total = self.days * 86400.0 + self.seconds_of_day + seconds;
        Self {
            days: (total / 86400.0).floor(),
            seconds_of_day: total % 86400.0,
        }
    }

    /// 减去秒数
    pub fn subtract_seconds(&self, seconds: f64) -> Self {
        self.add_seconds(-seconds)
    }

    /// 获取总秒数
    pub fn total_seconds(&self) -> f64 {
        self.days * 86400.0 + self.seconds_of_day
    }

    /// 是否在另一个时间之前
    pub fn is_before(&self, other: &JulianDate) -> bool {
        self.days < other.days || 
            (self.days == other.days && self.seconds_of_day < other.seconds_of_day)
    }

    /// 是否在另一个时间之后
    pub fn is_after(&self, other: &JulianDate) -> bool {
        other.is_before(self)
    }
}

impl Default for JulianDate {
    fn default() -> Self {
        Self::now()
    }
}

impl std::fmt::Display for JulianDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "JD {:.2} + {:.2}s", self.days, self.seconds_of_day)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_julian_date() {
        let now = JulianDate::now();
        let later = now.add_seconds(3600.0);
        
        assert!(later.is_after(&now));
    }
}