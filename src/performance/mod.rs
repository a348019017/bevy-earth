//! 性能监控模块
//!
//! 提供帧率统计、渲染性能监控和分析
//!
//! # 主要功能
//!
//! - 帧率（FPS）监控
//! - 帧时间统计
//! - 绘制调用计数
//! - 性能警告事件
//!
//! # 使用示例
//!
//! ```rust
//! use bevy_earth::performance::{PerformanceMonitor, PerformanceMonitorResource};
//!
//! let mut monitor = PerformanceMonitor::new(60);
//! monitor.begin_frame();
//! // ... 渲染代码 ...
//! monitor.end_frame();
//!
//! let sample = monitor.get_current_sample();
//! println!("FPS: {:.1}", sample.fps);
//! ```

use std::time::{Duration, Instant};

/// 性能统计类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerformanceMetric {
    Fps,
    FrameTime,
    DrawCalls,
    Triangles,
    TextureMemory,
    ShaderTime,
    UpdateTime,
    RenderTime,
}

/// 性能统计样本
#[derive(Debug, Clone)]
pub struct PerformanceSample {
    /// 帧率 (FPS)
    pub fps: f64,
    /// 帧时间 (毫秒)
    pub frame_time_ms: f64,
    /// 绘制调用次数
    pub draw_calls: u32,
    /// 三角形数量
    pub triangles: u64,
    /// 纹理内存 (MB)
    pub texture_memory_mb: f64,
    /// 更新耗时 (毫秒)
    pub update_time_ms: f64,
    /// 渲染耗时 (毫秒)
    pub render_time_ms: f64,
}

impl Default for PerformanceSample {
    fn default() -> Self {
        Self {
            fps: 0.0,
            frame_time_ms: 0.0,
            draw_calls: 0,
            triangles: 0,
            texture_memory_mb: 0.0,
            update_time_ms: 0.0,
            render_time_ms: 0.0,
        }
    }
}

/// 性能统计摘要
#[derive(Debug, Clone)]
pub struct PerformanceSummary {
    /// 平均帧率
    pub avg_fps: f64,
    /// 最低帧率
    pub min_fps: f64,
    /// 最高帧率
    pub max_fps: f64,
    /// 平均帧时间
    pub avg_frame_time_ms: f64,
    /// 总帧数
    pub total_frames: u64,
    /// 总绘制调用
    pub total_draw_calls: u64,
    /// 总三角形数量
    pub total_triangles: u64,
    /// 平均更新耗时
    pub avg_update_time_ms: f64,
    /// 平均渲染耗时
    pub avg_render_time_ms: f64,
}

impl Default for PerformanceSummary {
    fn default() -> Self {
        Self {
            avg_fps: 0.0,
            min_fps: f64::MAX,
            max_fps: 0.0,
            avg_frame_time_ms: 0.0,
            total_frames: 0,
            total_draw_calls: 0,
            total_triangles: 0,
            avg_update_time_ms: 0.0,
            avg_render_time_ms: 0.0,
        }
    }
}

/// 性能监视器
pub struct PerformanceMonitor {
    /// 帧时间历史（用于计算平均值）
    frame_times: Vec<f64>,
    /// FPS 历史
    fps_history: Vec<f64>,
    /// 更新耗时历史
    update_times: Vec<f64>,
    /// 渲染耗时历史
    render_times: Vec<f64>,
    /// 历史记录最大长度
    history_size: usize,
    /// 上一帧时间
    last_frame_time: Instant,
    /// 帧计数器
    frame_count: u64,
    /// 总绘制调用
    total_draw_calls: u64,
    /// 总三角形
    total_triangles: u64,
    /// 是否正在测量更新
    measuring_update: bool,
    /// 更新开始时间
    update_start: Instant,
    /// 是否正在测量渲染
    measuring_render: bool,
    /// 渲染开始时间
    render_start: Instant,
}

impl Default for PerformanceMonitor {
    fn default() -> Self {
        Self::new(60)
    }
}

impl PerformanceMonitor {
    /// 创建新的性能监视器
    pub fn new(history_size: usize) -> Self {
        Self {
            frame_times: Vec::with_capacity(history_size),
            fps_history: Vec::with_capacity(history_size),
            update_times: Vec::with_capacity(history_size),
            render_times: Vec::with_capacity(history_size),
            history_size,
            last_frame_time: Instant::now(),
            frame_count: 0,
            total_draw_calls: 0,
            total_triangles: 0,
            measuring_update: false,
            update_start: Instant::now(),
            measuring_render: false,
            render_start: Instant::now(),
        }
    }

    /// 开始帧
    pub fn begin_frame(&mut self) {
        self.last_frame_time = Instant::now();
    }

    /// 结束帧
    pub fn end_frame(&mut self) {
        let frame_time = self.last_frame_time.elapsed().as_secs_f64();
        self.frame_count += 1;

        // 计算 FPS
        let fps = if frame_time > 0.0 { 1.0 / frame_time } else { 0.0 };

        // 添加到历史
        self.frame_times.push(frame_time * 1000.0); // 转换为毫秒
        self.fps_history.push(fps);

        // 限制历史长度
        if self.frame_times.len() > self.history_size {
            self.frame_times.remove(0);
            self.fps_history.remove(0);
        }
    }

    /// 开始更新测量
    pub fn begin_update(&mut self) {
        self.measuring_update = true;
        self.update_start = Instant::now();
    }

    /// 结束更新测量
    pub fn end_update(&mut self) {
        if self.measuring_update {
            let update_time = self.update_start.elapsed().as_secs_f64() * 1000.0;
            self.update_times.push(update_time);
            
            if self.update_times.len() > self.history_size {
                self.update_times.remove(0);
            }
            self.measuring_update = false;
        }
    }

    /// 开始渲染测量
    pub fn begin_render(&mut self) {
        self.measuring_render = true;
        self.render_start = Instant::now();
    }

    /// 结束渲染测量
    pub fn end_render(&mut self) {
        if self.measuring_render {
            let render_time = self.render_start.elapsed().as_secs_f64() * 1000.0;
            self.render_times.push(render_time);
            
            if self.render_times.len() > self.history_size {
                self.render_times.remove(0);
            }
            self.measuring_render = false;
        }
    }

    /// 添加绘制调用
    pub fn add_draw_calls(&mut self, count: u32) {
        self.total_draw_calls += count as u64;
    }

    /// 添加三角形
    pub fn add_triangles(&mut self, count: u64) {
        self.total_triangles += count;
    }

    /// 获取当前帧性能样本
    pub fn get_current_sample(&self) -> PerformanceSample {
        let frame_time = self.frame_times.last().copied().unwrap_or(0.0);
        let fps = self.fps_history.last().copied().unwrap_or(0.0);

        PerformanceSample {
            fps,
            frame_time_ms: frame_time,
            draw_calls: 0, // 需要实时统计
            triangles: 0,
            texture_memory_mb: 0.0,
            update_time_ms: self.update_times.last().copied().unwrap_or(0.0),
            render_time_ms: self.render_times.last().copied().unwrap_or(0.0),
        }
    }

    /// 获取性能统计摘要
    pub fn get_summary(&self) -> PerformanceSummary {
        let avg_fps = if !self.fps_history.is_empty() {
            self.fps_history.iter().sum::<f64>() / self.fps_history.len() as f64
        } else {
            0.0
        };

        let min_fps = self.fps_history.iter().copied().fold(f64::MAX, f64::min);
        let max_fps = self.fps_history.iter().copied().fold(0.0, f64::max);

        let avg_frame_time = if !self.frame_times.is_empty() {
            self.frame_times.iter().sum::<f64>() / self.frame_times.len() as f64
        } else {
            0.0
        };

        let avg_update_time = if !self.update_times.is_empty() {
            self.update_times.iter().sum::<f64>() / self.update_times.len() as f64
        } else {
            0.0
        };

        let avg_render_time = if !self.render_times.is_empty() {
            self.render_times.iter().sum::<f64>() / self.render_times.len() as f64
        } else {
            0.0
        };

        PerformanceSummary {
            avg_fps,
            min_fps: if min_fps == f64::MAX { 0.0 } else { min_fps },
            max_fps,
            avg_frame_time_ms: avg_frame_time,
            total_frames: self.frame_count,
            total_draw_calls: self.total_draw_calls,
            total_triangles: self.total_triangles,
            avg_update_time_ms: avg_update_time,
            avg_render_time_ms: avg_render_time,
        }
    }

    /// 重置统计
    pub fn reset(&mut self) {
        self.frame_times.clear();
        self.fps_history.clear();
        self.update_times.clear();
        self.render_times.clear();
        self.frame_count = 0;
        self.total_draw_calls = 0;
        self.total_triangles = 0;
    }

    /// 获取帧数
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }
}

/// 性能监视器资源
#[derive(Resource, Default)]
pub struct PerformanceMonitorResource(pub PerformanceMonitor);

impl PerformanceMonitorResource {
    pub fn new() -> Self {
        Self(PerformanceMonitor::default())
    }

    /// 开始帧
    pub fn begin_frame(&mut self) {
        self.0.begin_frame();
    }

    /// 结束帧
    pub fn end_frame(&mut self) {
        self.0.end_frame();
    }

    /// 获取当前样本
    pub fn sample(&self) -> PerformanceSample {
        self.0.get_current_sample()
    }

    /// 获取摘要
    pub fn summary(&self) -> PerformanceSummary {
        self.0.get_summary()
    }
}

/// 性能分析系统
pub fn update_performance_stats(
    mut monitor: ResMut<PerformanceMonitorResource>,
) {
    monitor.begin_frame();
    // 在实际渲染后调用 end_frame
}

/// 性能事件
#[derive(Debug, Clone, Event)]
pub struct PerformanceWarningEvent {
    pub metric: PerformanceMetric,
    pub value: f64,
    pub threshold: f64,
    pub message: String,
}

/// 检查性能阈值
pub fn check_performance_thresholds(
    monitor: Res<PerformanceMonitorResource>,
    mut events: EventWriter<PerformanceWarningEvent>,
) {
    let summary = monitor.summary();
    
    // 低帧率警告
    if summary.avg_fps < 30.0 && summary.total_frames > 60 {
        events.send(PerformanceWarningEvent {
            metric: PerformanceMetric::Fps,
            value: summary.avg_fps,
            threshold: 30.0,
            message: format!("低帧率警告: {:.1} FPS", summary.avg_fps),
        });
    }
    
    // 帧时间过长警告
    if summary.avg_frame_time_ms > 50.0 && summary.total_frames > 60 {
        events.send(PerformanceWarningEvent {
            metric: PerformanceMetric::FrameTime,
            value: summary.avg_frame_time_ms,
            threshold: 50.0,
            message: format!("帧时间过长: {:.1}ms", summary.avg_frame_time_ms),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_monitor() {
        let mut monitor = PerformanceMonitor::new(10);
        
        monitor.begin_frame();
        std::thread::sleep(Duration::from_millis(16)); // ~60fps
        monitor.end_frame();
        
        let sample = monitor.get_current_sample();
        assert!(sample.fps > 0.0);
    }

    #[test]
    fn test_summary() {
        let monitor = PerformanceMonitor::new(10);
        let summary = monitor.get_summary();
        
        assert_eq!(summary.total_frames, 0);
    }
}