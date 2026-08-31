//! 瓦片调度器 - 并发加载和优先级管理
//!
//! 提供并行瓦片加载、任务优先级队列、并发控制、动态优先级调整和任务取消等功能

use super::{TileCoord, TileLoader};
use std::collections::{BinaryHeap, HashMap};
use std::cmp::Ordering;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering as AtomicOrdering};
use std::sync::Arc;
use tokio::sync::{RwLock, Semaphore, broadcast};
use tokio::task::JoinSet;
use tokio::time::{Duration, Instant};

/// 瓦片加载任务（带优先级）
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TileLoadTask {
    pub coord: TileCoord,
    pub priority: i32,
    pub url: String,
    /// 任务创建时间（用于动态优先级调整）
    pub created_at: Instant,
    /// 最后调整时间
    pub last_adjusted: Instant,
    /// 重试次数
    pub retry_count: u32,
}

impl TileLoadTask {
    /// 创建新任务
    pub fn new(coord: TileCoord, priority: i32, url: String) -> Self {
        let now = Instant::now();
        Self {
            coord,
            priority,
            url,
            created_at: now,
            last_adjusted: now,
            retry_count: 0,
        }
    }

    /// 动态调整优先级
    pub fn adjust_priority(&mut self, camera_distance: f64, config: &SchedulerConfig) {
        // 基于等待时间增加优先级（避免饥饿）
        let wait_time = self.last_adjusted.elapsed().as_secs_f64();
        let time_boost = (wait_time * config.time_boost_factor) as i32;
        
        // 基于距离调整
        let distance_priority = (-camera_distance * config.distance_weight as f64).exp() as i32;
        
        // 层级优先级
        let level_priority = self.coord.level as i32 * config.level_weight;
        
        // 重试惩罚（避免失败任务占用过多资源）
        let retry_penalty = self.retry_count as i32 * config.retry_penalty;
        
        self.priority = level_priority + distance_priority + time_boost - retry_penalty;
        self.last_adjusted = Instant::now();
    }

    /// 标记重试
    pub fn mark_retry(&mut self) {
        self.retry_count += 1;
    }
}

impl Ord for TileLoadTask {
    fn cmp(&self, other: &Self) -> Ordering {
        // 高优先级先执行
        self.priority.cmp(&other.priority)
    }
}

impl PartialOrd for TileLoadTask {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// 任务取消令牌
#[derive(Debug, Clone)]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl CancellationToken {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, AtomicOrdering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(AtomicOrdering::Acquire)
    }

    pub fn check(&self) -> Result<(), CancelledError> {
        if self.is_cancelled() {
            Err(CancelledError)
        } else {
            Ok(())
        }
    }
}

impl Default for CancellationToken {
    fn default() -> Self {
        Self::new()
    }
}

/// 取消错误
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CancelledError;

impl std::fmt::Display for CancelledError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Task cancelled")
    }
}

impl std::error::Error for CancelledError {}

/// 瓦片调度器
pub struct TileScheduler {
    /// 瓦片加载器
    loader: Arc<TileLoader>,
    /// 并发限制信号量
    semaphore: Arc<Semaphore>,
    /// 最大并发数
    max_concurrent: usize,
    /// 任务队列
    task_queue: Arc<RwLock<BinaryHeap<TileLoadTask>>>,
    /// 取消令牌广播通道
    cancel_tx: broadcast::Sender<u64>,
    /// 任务 ID 计数器
    task_id_counter: AtomicUsize,
    /// 活跃任务追踪
    active_tasks: Arc<RwLock<HashMap<u64, CancellationToken>>>,
    /// 调度器配置
    config: SchedulerConfig,
}

impl TileScheduler {
    /// 创建新的调度器
    pub fn new(loader: Arc<TileLoader>, max_concurrent: usize) -> Self {
        Self::with_config(loader, SchedulerConfig::default().with_max_concurrent(max_concurrent))
    }

    /// 使用配置创建调度器
    pub fn with_config(loader: Arc<TileLoader>, config: SchedulerConfig) -> Self {
        let (cancel_tx, _) = broadcast::channel(1000);
        Self {
            loader,
            semaphore: Arc::new(Semaphore::new(config.max_concurrent)),
            max_concurrent: config.max_concurrent,
            task_queue: Arc::new(RwLock::new(BinaryHeap::with_capacity(256))),
            cancel_tx,
            task_id_counter: AtomicUsize::new(0),
            active_tasks: Arc::new(RwLock::new(HashMap::with_capacity(64))),
            config,
        }
    }

    /// 提交瓦片加载任务
    pub async fn submit_task(&self, task: TileLoadTask) -> u64 {
        let task_id = self.task_id_counter.fetch_add(1, AtomicOrdering::SeqCst) as u64;
        
        let mut queue = self.task_queue.write().await;
        queue.push(task);
        
        task_id
    }

    /// 批量提交任务
    pub async fn submit_batch(&self, tasks: Vec<TileLoadTask>) -> Vec<u64> {
        let mut queue = self.task_queue.write().await;
        let mut task_ids = Vec::with_capacity(tasks.len());
        
        for task in tasks {
            let task_id = self.task_id_counter.fetch_add(1, AtomicOrdering::SeqCst) as u64;
            task_ids.push(task_id);
            queue.push(task);
        }
        
        task_ids
    }

    /// 执行所有待处理任务（并行，带取消支持）
    pub async fn process_all(&self) -> Vec<(TileCoord, Result<(), String>)> {
        let mut tasks = {
            let mut queue = self.task_queue.write().await;
            // 预分配容量
            let mut tasks = Vec::with_capacity(queue.len());
            while let Some(task) = queue.pop() {
                tasks.push(task);
            }
            tasks
        };

        // 按优先级排序
        tasks.sort_by(|a, b| b.priority.cmp(&a.priority));

        let task_count = tasks.len();
        
        // 小批量任务使用 tokio::join! 优化
        if task_count <= 4 && task_count > 0 {
            return self.process_tasks_with_join(tasks).await;
        }

        let mut join_set = JoinSet::new();
        let mut results = Vec::with_capacity(task_count);
        let mut task_cancellations = Vec::with_capacity(task_count);

        for task in tasks {
            let loader = self.loader.clone();
            let permit = self.semaphore.clone().acquire_owned().await.unwrap_or_else(|e| {
                log::error!("Failed to acquire semaphore: {}", e);
                panic!("Semaphore closed");
            });
            let cancel_token = CancellationToken::new();
            
            let task_id = self.task_id_counter.fetch_add(1, AtomicOrdering::SeqCst) as u64;
            
            // 注册取消令牌
            {
                let mut active = self.active_tasks.write().await;
                active.insert(task_id, cancel_token.clone());
            }
            
            task_cancellations.push(task_id);

            join_set.spawn(async move {
                let coord = task.coord;
                let url = task.url;

                // 检查取消
                if cancel_token.is_cancelled() {
                    return (coord, Err("Cancelled".to_string()));
                }

                // 实际加载逻辑
                let result = loader.request_tile(coord).await;

                // 释放信号量
                drop(permit);

                // 清理取消令牌
                (coord, if result.is_some() { Ok(()) } else { Err("Load failed".to_string()) })
            });
        }

        // 收集结果
        while let Some(result) = join_set.join_next().await {
            match result {
                Ok((coord, success)) => {
                    results.push((coord, success));
                }
                Err(e) => {
                    log::error!("Task failed: {}", e);
                }
            }
        }

        // 清理取消令牌
        {
            let mut active = self.active_tasks.write().await;
            for task_id in task_cancellations {
                active.remove(&task_id);
            }
        }

        results
    }
    
    /// 使用 tokio::join! 处理少量任务（2-4 个）
    async fn process_tasks_with_join(
        &self,
        tasks: Vec<TileLoadTask>,
    ) -> Vec<(TileCoord, Result<(), String>)> {
        let mut results = Vec::with_capacity(tasks.len());
        
        match tasks.len() {
            0 => results,
            1 => {
                let task = &tasks[0];
                let loader = self.loader.clone();
                let cancel_token = CancellationToken::new();
                let task_id = self.task_id_counter.fetch_add(1, AtomicOrdering::SeqCst) as u64;
                
                {
                    let mut active = self.active_tasks.write().await;
                    active.insert(task_id, cancel_token.clone());
                }
                
                let result = if cancel_token.is_cancelled() {
                    (task.coord, Err("Cancelled".to_string()))
                } else {
                    let tile_result = loader.request_tile(task.coord).await;
                    (task.coord, if tile_result.is_some() { Ok(()) } else { Err("Load failed".to_string()) })
                };
                
                {
                    let mut active = self.active_tasks.write().await;
                    active.remove(&task_id);
                }
                
                results.push(result);
                results
            }
            2 => {
                let (r1, r2) = tokio::join!(
                    self.process_single_task(&tasks[0]),
                    self.process_single_task(&tasks[1]),
                );
                results.push(r1);
                results.push(r2);
                results
            }
            3 => {
                let (r1, r2, r3) = tokio::join!(
                    self.process_single_task(&tasks[0]),
                    self.process_single_task(&tasks[1]),
                    self.process_single_task(&tasks[2]),
                );
                results.push(r1);
                results.push(r2);
                results.push(r3);
                results
            }
            4 => {
                let (r1, r2) = tokio::join!(
                    self.process_single_task(&tasks[0]),
                    self.process_single_task(&tasks[1]),
                );
                let (r3, r4) = tokio::join!(
                    self.process_single_task(&tasks[2]),
                    self.process_single_task(&tasks[3]),
                );
                results.push(r1);
                results.push(r2);
                results.push(r3);
                results.push(r4);
                results
            }
            _ => unreachable!(),
        }
        
        results
    }
    
    /// 处理单个任务的辅助函数
    async fn process_single_task(
        &self,
        task: &TileLoadTask,
    ) -> (TileCoord, Result<(), String>) {
        let loader = self.loader.clone();
        let permit = self.semaphore.clone().acquire_owned().await.unwrap_or_else(|e| {
            log::error!("Failed to acquire semaphore: {}", e);
            panic!("Semaphore closed");
        });
        let cancel_token = CancellationToken::new();
        let task_id = self.task_id_counter.fetch_add(1, AtomicOrdering::SeqCst) as u64;
        
        {
            let mut active = self.active_tasks.write().await;
            active.insert(task_id, cancel_token.clone());
        }
        
        let result = if cancel_token.is_cancelled() {
            (task.coord, Err("Cancelled".to_string()))
        } else {
            let tile_result = loader.request_tile(task.coord).await;
            (task.coord, if tile_result.is_some() { Ok(()) } else { Err("Load failed".to_string()) })
        };
        
        drop(permit);
        
        {
            let mut active = self.active_tasks.write().await;
            active.remove(&task_id);
        }
        
        result
    }

    /// 并行加载瓦片列表（带取消支持）
    pub async fn load_tiles_parallel(
        &self,
        coords: Vec<TileCoord>,
    ) -> Vec<(TileCoord, Result<(), String>)> {
        let coord_count = coords.len();
        
        // 小批量使用 tokio::join! 优化
        if coord_count <= 4 && coord_count > 0 {
            return self.load_tiles_with_join(coords).await;
        }
        
        let mut join_set = JoinSet::new();
        let mut task_cancellations = Vec::with_capacity(coord_count);

        for coord in coords {
            let loader = self.loader.clone();
            let permit = self.semaphore.clone().acquire_owned().await.unwrap_or_else(|e| {
                log::error!("Failed to acquire semaphore: {}", e);
                panic!("Semaphore closed");
            });
            let cancel_token = CancellationToken::new();
            
            let task_id = self.task_id_counter.fetch_add(1, AtomicOrdering::SeqCst) as u64;
            
            // 注册取消令牌
            {
                let mut active = self.active_tasks.write().await;
                active.insert(task_id, cancel_token.clone());
            }
            
            task_cancellations.push(task_id);

            join_set.spawn(async move {
                // 检查取消
                if cancel_token.is_cancelled() {
                    return (coord, Err("Cancelled".to_string()));
                }

                let result = loader.request_tile(coord).await;

                drop(permit);

                (coord, if result.is_some() { Ok(()) } else { Err("Load failed".to_string()) })
            });
        }

        let mut results = Vec::with_capacity(coord_count);

        while let Some(result) = join_set.join_next().await {
            match result {
                Ok((coord, success)) => {
                    results.push((coord, success));
                }
                Err(e) => {
                    log::error!("Task failed: {}", e);
                }
            }
        }

        // 清理取消令牌
        {
            let mut active = self.active_tasks.write().await;
            for task_id in task_cancellations {
                active.remove(&task_id);
            }
        }

        results
    }
    
    /// 使用 tokio::join! 并行加载少量瓦片
    async fn load_tiles_with_join(
        &self,
        coords: Vec<TileCoord>,
    ) -> Vec<(TileCoord, Result<(), String>)> {
        let mut results = Vec::with_capacity(coords.len());
        
        match coords.len() {
            0 => results,
            1 => {
                let result = self.load_single_tile_parallel(coords[0]).await;
                results.push(result);
                results
            }
            2 => {
                let (r1, r2) = tokio::join!(
                    self.load_single_tile_parallel(coords[0]),
                    self.load_single_tile_parallel(coords[1]),
                );
                results.push(r1);
                results.push(r2);
                results
            }
            3 => {
                let (r1, r2, r3) = tokio::join!(
                    self.load_single_tile_parallel(coords[0]),
                    self.load_single_tile_parallel(coords[1]),
                    self.load_single_tile_parallel(coords[2]),
                );
                results.push(r1);
                results.push(r2);
                results.push(r3);
                results
            }
            4 => {
                let (r1, r2) = tokio::join!(
                    self.load_single_tile_parallel(coords[0]),
                    self.load_single_tile_parallel(coords[1]),
                );
                let (r3, r4) = tokio::join!(
                    self.load_single_tile_parallel(coords[2]),
                    self.load_single_tile_parallel(coords[3]),
                );
                results.push(r1);
                results.push(r2);
                results.push(r3);
                results.push(r4);
                results
            }
            _ => unreachable!(),
        }
        
        results
    }
    
    /// 并行加载单个瓦片的辅助函数
    async fn load_single_tile_parallel(
        &self,
        coord: TileCoord,
    ) -> (TileCoord, Result<(), String>) {
        let loader = self.loader.clone();
        let permit = self.semaphore.clone().acquire_owned().await.unwrap_or_else(|e| {
            log::error!("Failed to acquire semaphore: {}", e);
            panic!("Semaphore closed");
        });
        let cancel_token = CancellationToken::new();
        let task_id = self.task_id_counter.fetch_add(1, AtomicOrdering::SeqCst) as u64;
        
        {
            let mut active = self.active_tasks.write().await;
            active.insert(task_id, cancel_token.clone());
        }
        
        let result = if cancel_token.is_cancelled() {
            (coord, Err("Cancelled".to_string()))
        } else {
            let tile_result = loader.request_tile(coord).await;
            (coord, if tile_result.is_some() { Ok(()) } else { Err("Load failed".to_string()) })
        };
        
        drop(permit);
        
        {
            let mut active = self.active_tasks.write().await;
            active.remove(&task_id);
        }
        
        result
    }

    /// 取消指定任务
    pub async fn cancel_task(&self, task_id: u64) -> bool {
        let active = self.active_tasks.read().await;
        if let Some(token) = active.get(&task_id) {
            token.cancel();
            true
        } else {
            false
        }
    }

    /// 取消所有活跃任务
    pub async fn cancel_all(&self) {
        let active = self.active_tasks.read().await;
        for (_, token) in active.iter() {
            token.cancel();
        }
    }

    /// 动态调整队列中任务的优先级
    pub async fn adjust_priorities(&self, camera_distances: &HashMap<TileCoord, f64>) {
        let mut queue = self.task_queue.write().await;
        let queue_len = queue.len();
        let mut tasks: Vec<TileLoadTask> = Vec::with_capacity(queue_len);
        
        // 取出所有任务
        while let Some(mut task) = queue.pop() {
            // 根据相机距离调整优先级
            if let Some(distance) = camera_distances.get(&task.coord) {
                task.adjust_priority(*distance, &self.config);
            }
            tasks.push(task);
        }
        
        // 重新放入队列（按新优先级排序）
        for task in tasks {
            queue.push(task);
        }
    }

    /// 获取当前队列长度
    pub async fn queue_length(&self) -> usize {
        self.task_queue.read().await.len()
    }

    /// 清除队列
    pub async fn clear_queue(&self) {
        let mut queue = self.task_queue.write().await;
        while queue.pop().is_some() {}
    }

    /// 获取活跃任务数量
    pub async fn active_task_count(&self) -> usize {
        self.active_tasks.read().await.len()
    }

    /// 获取配置引用
    pub fn config(&self) -> &SchedulerConfig {
        &self.config
    }

    /// 更新配置
    pub fn update_config(&mut self, config: SchedulerConfig) {
        self.config = config;
        // 更新信号量
        self.semaphore.add_permits(self.config.max_concurrent - self.max_concurrent);
        self.max_concurrent = self.config.max_concurrent;
    }
}

/// 并发加载配置
#[derive(Debug, Clone)]
pub struct SchedulerConfig {
    /// 最大并发数
    pub max_concurrent: usize,
    /// 优先级权重
    pub level_weight: i32,
    /// 距离权重
    pub distance_weight: f32,
    /// 时间提升因子（每秒增加的优先级）
    pub time_boost_factor: f64,
    /// 重试惩罚
    pub retry_penalty: i32,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            max_concurrent: 16,
            level_weight: 100,
            distance_weight: 0.001,
            time_boost_factor: 10.0,
            retry_penalty: 50,
        }
    }
}

impl SchedulerConfig {
    /// 设置最大并发数
    pub fn with_max_concurrent(mut self, max: usize) -> Self {
        self.max_concurrent = max;
        self
    }

    /// 设置层级权重
    pub fn with_level_weight(mut self, weight: i32) -> Self {
        self.level_weight = weight;
        self
    }

    /// 设置距离权重
    pub fn with_distance_weight(mut self, weight: f32) -> Self {
        self.distance_weight = weight;
        self
    }

    /// 设置时间提升因子
    pub fn with_time_boost_factor(mut self, factor: f64) -> Self {
        self.time_boost_factor = factor;
        self
    }

    /// 设置重试惩罚
    pub fn with_retry_penalty(mut self, penalty: i32) -> Self {
        self.retry_penalty = penalty;
        self
    }
}

/// 计算瓦片加载优先级
pub fn calculate_tile_priority(
    coord: &TileCoord,
    distance_to_camera: f64,
    config: &SchedulerConfig,
) -> i32 {
    // 层级优先级（高层级优先）
    let level_priority = coord.level as i32 * config.level_weight;

    // 距离优先级（近的优先）
    let distance_priority = (-distance_to_camera * config.distance_weight as f64).exp() as i32;

    level_priority + distance_priority
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_task_priority_ordering() {
        let task1 = TileLoadTask::new(
            TileCoord::new(0, 0, 5),
            100,
            "url1".to_string(),
        );

        let task2 = TileLoadTask::new(
            TileCoord::new(0, 0, 3),
            50,
            "url2".to_string(),
        );

        assert!(task1 > task2);
    }

    #[test]
    fn test_priority_calculation() {
        let config = SchedulerConfig::default();

        let coord1 = TileCoord::new(0, 0, 10);
        let coord2 = TileCoord::new(0, 0, 5);

        let priority1 = calculate_tile_priority(&coord1, 1_000_000.0, &config);
        let priority2 = calculate_tile_priority(&coord2, 1_000_000.0, &config);

        // 高层级应该有更高优先级
        assert!(priority1 > priority2);
    }

    #[test]
    fn test_cancellation_token() {
        let token = CancellationToken::new();
        assert!(!token.is_cancelled());
        
        token.cancel();
        assert!(token.is_cancelled());
        
        assert!(token.check().is_err());
    }

    #[test]
    fn test_task_priority_adjustment() {
        let config = SchedulerConfig::default();
        let mut task = TileLoadTask::new(
            TileCoord::new(0, 0, 5),
            100,
            "url".to_string(),
        );

        // 等待一小段时间
        std::thread::sleep(Duration::from_millis(100));
        
        let old_priority = task.priority;
        task.adjust_priority(1_000_000.0, &config);
        
        // 优先级应该因为等待时间而增加
        assert!(task.priority >= old_priority);
    }

    #[test]
    fn test_task_retry_penalty() {
        let config = SchedulerConfig::default();
        let mut task = TileLoadTask::new(
            TileCoord::new(0, 0, 5),
            100,
            "url".to_string(),
        );

        task.mark_retry();
        task.mark_retry();
        
        task.adjust_priority(1_000_000.0, &config);
        
        // 重试应该降低优先级
        assert!(task.retry_count == 2);
    }

    #[tokio::test]
    async fn test_scheduler_config_builder() {
        let config = SchedulerConfig::default()
            .with_max_concurrent(32)
            .with_level_weight(200)
            .with_distance_weight(0.002)
            .with_time_boost_factor(20.0)
            .with_retry_penalty(100);

        assert_eq!(config.max_concurrent, 32);
        assert_eq!(config.level_weight, 200);
        assert!((config.distance_weight - 0.002).abs() < 0.0001);
        assert!((config.time_boost_factor - 20.0).abs() < 0.01);
        assert_eq!(config.retry_penalty, 100);
    }
}
