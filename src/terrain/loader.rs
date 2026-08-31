//! 地形预加载系统
//!
//! 支持预加载祖先/兄弟瓦片、加载策略配置、并发加载

use crate::tiles::TileCoord;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use tokio::task::JoinSet;
use tokio::sync::Semaphore;
use tokio::join;

/// 默认预加载祖先层级数
pub const DEFAULT_PRELOAD_ANCESTORS: u32 = 3;

/// 默认最大缓存瓦片数
pub const DEFAULT_MAX_CACHED_TILES: usize = 500;

/// 默认预加载优先级提升
pub const DEFAULT_PRELOAD_PRIORITY_BOOST: f32 = 10.0;

/// 默认加载中瓦片限制
pub const DEFAULT_LOADING_DESCENDANT_LIMIT: u32 = 8;

/// 预加载配置
#[derive(Debug, Clone)]
pub struct TerrainPreloadConfig {
    /// 预加载祖先层级数
    pub preload_ancestors: u32,
    /// 预加载兄弟节点
    pub preload_siblings: bool,
    /// 加载中的后代限制
    pub loading_descendant_limit: u32,
    /// 最大缓存瓦片数
    pub max_cached_tiles: usize,
    /// 预加载优先级提升
    pub preload_priority_boost: f32,
}

impl Default for TerrainPreloadConfig {
    fn default() -> Self {
        Self {
            preload_ancestors: DEFAULT_PRELOAD_ANCESTORS,
            preload_siblings: true,
            loading_descendant_limit: DEFAULT_LOADING_DESCENDANT_LIMIT,
            max_cached_tiles: DEFAULT_MAX_CACHED_TILES,
            preload_priority_boost: DEFAULT_PRELOAD_PRIORITY_BOOST,
        }
    }
}

/// 地形加载优先级计算器
pub struct TerrainPriorityCalculator {
    config: TerrainPreloadConfig,
}

impl TerrainPriorityCalculator {
    #[must_use]
    pub fn new(config: TerrainPreloadConfig) -> Self {
        Self { config }
    }
    
    /// 计算瓦片加载优先级
    ///
    /// 优先级公式：base_priority + distance_bonus + level_bonus + preload_bonus
    #[must_use]
    pub fn calculate_priority(
        &self,
        tile_coord: &TileCoord,
        distance_to_camera: f64,
        camera_level: u32,
    ) -> f32 {
        // 基础优先级：距离越近优先级越高
        let distance_bonus = (-distance_to_camera / 1_000_000.0).exp() * 1000.0;
        
        // 层级奖励：相机所在层级附近优先级高
        let level_diff = (tile_coord.level as i32 - camera_level as i32).abs() as f32;
        let level_bonus = (1.0 - level_diff / 10.0).max(0.0) * 500.0;
        
        // 预加载奖励
        let preload_bonus = if tile_coord.level < camera_level {
            self.config.preload_priority_boost * (camera_level - tile_coord.level) as f32
        } else {
            0.0
        };
        
        (distance_bonus + level_bonus + preload_bonus) as f32
    }
    
    /// 获取需要预加载的瓦片列表
    #[must_use]
    pub fn get_preload_tiles(
        &self,
        visible_tiles: &[TileCoord],
        camera_level: u32,
    ) -> Vec<TileCoord> {
        // 估算容量：每个瓦片最多有 ancestors + 3 siblings
        let max_per_tile = self.config.preload_ancestors as usize + 3;
        let mut preload_tiles = Vec::with_capacity(visible_tiles.len() * max_per_tile);
        
        for tile in visible_tiles {
            // 预加载祖先
            for i in 1..=self.config.preload_ancestors {
                if tile.level >= i {
                    let ancestor_level = tile.level - i;
                    let mut x = tile.x;
                    let mut y = tile.y;
                    
                    for _ in 0..i {
                        x /= 2;
                        y /= 2;
                    }
                    
                    preload_tiles.push(TileCoord::new(x, y, ancestor_level));
                }
            }
            
            // 预加载兄弟
            if self.config.preload_siblings && tile.level > 0 {
                let parent_x = tile.x / 2;
                let parent_y = tile.y / 2;
                
                for dx in 0..2 {
                    for dy in 0..2 {
                        let sibling_x = parent_x * 2 + dx;
                        let sibling_y = parent_y * 2 + dy;
                        
                        if sibling_x != tile.x || sibling_y != tile.y {
                            preload_tiles.push(TileCoord::new(sibling_x, sibling_y, tile.level));
                        }
                    }
                }
            }
        }
        
        // 去重
        preload_tiles.sort();
        preload_tiles.dedup();
        
        preload_tiles
    }
}

/// 瓦片加载状态追踪
#[derive(Debug, Clone)]
pub struct TerrainLoadState {
    /// 加载中的瓦片
    loading: HashMap<TileCoord, f64>, // coord -> start_time
    /// 已加载的瓦片（用于缓存）
    loaded: HashMap<TileCoord, u64>, // coord -> last_access_time
    /// 待加载队列
    pending: VecDeque<TileCoord>,
    /// 已失败的瓦片
    failed: HashMap<TileCoord, u32>, // coord -> failure_count
}

impl TerrainLoadState {
    #[must_use]
    pub fn new() -> Self {
        Self {
            loading: HashMap::with_capacity(64),
            loaded: HashMap::with_capacity(500),
            pending: VecDeque::with_capacity(128),
            failed: HashMap::with_capacity(32),
        }
    }
    
    /// 标记瓦片开始加载
    pub fn start_loading(&mut self, coord: TileCoord) {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        self.loading.insert(coord, timestamp);
    }
    
    /// 标记瓦片加载完成
    pub fn finish_loading(&mut self, coord: TileCoord) {
        self.loading.remove(&coord);
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.loaded.insert(coord, timestamp);
    }
    
    /// 标记瓦片加载失败
    pub fn mark_failed(&mut self, coord: TileCoord) {
        let count = self.failed.entry(coord).or_insert(0);
        *count += 1;
        self.loading.remove(&coord);
    }
    
    /// 检查瓦片是否正在加载
    #[must_use]
    pub fn is_loading(&self, coord: &TileCoord) -> bool {
        self.loading.contains_key(coord)
    }
    
    /// 检查瓦片是否已加载
    #[must_use]
    pub fn is_loaded(&self, coord: &TileCoord) -> bool {
        self.loaded.contains_key(coord)
    }
    
    /// 检查瓦片是否加载失败次数过多
    #[must_use]
    pub fn is_failed(&self, coord: &TileCoord) -> bool {
        self.failed.get(coord).copied().unwrap_or(0) >= 3
    }
    
    /// 获取当前加载中的瓦片数量
    #[must_use]
    pub fn loading_count(&self) -> usize {
        self.loading.len()
    }
    
    /// 获取已加载瓦片数量
    #[must_use]
    pub fn loaded_count(&self) -> usize {
        self.loaded.len()
    }
}

impl Default for TerrainLoadState {
    fn default() -> Self {
        Self::new()
    }
}

/// 瓦片加载器
pub struct TerrainLoader {
    config: TerrainPreloadConfig,
    state: TerrainLoadState,
    priority_calculator: TerrainPriorityCalculator,
    /// 并发信号量
    semaphore: Option<Arc<Semaphore>>,
}

impl TerrainLoader {
    /// 设置并发限制
    pub fn with_concurrency(mut self, max_concurrent: usize) -> Self {
        self.semaphore = Some(Arc::new(Semaphore::new(max_concurrent)));
        self
    }
}

impl TerrainLoader {
    #[must_use]
    pub fn new(config: TerrainPreloadConfig) -> Self {
        Self {
            config: config.clone(),
            state: TerrainLoadState::new(),
            priority_calculator: TerrainPriorityCalculator::new(config),
            semaphore: None,
        }
    }
    
    /// 请求加载瓦片
    pub fn request_load(&mut self, coord: TileCoord) -> bool {
        // 已经在加载或已加载
        if self.state.is_loading(&coord) || self.state.is_loaded(&coord) {
            return false;
        }
        
        // 失败次数过多
        if self.state.is_failed(&coord) {
            return false;
        }
        
        // 检查加载中数量限制
        if self.state.loading_count() >= self.config.loading_descendant_limit as usize {
            return false;
        }
        
        self.state.start_loading(coord);
        true
    }
    
    /// 完成瓦片加载
    pub fn complete_load(&mut self, coord: TileCoord) {
        self.state.finish_loading(coord);
        
        // 清理过多缓存
        while self.state.loaded_count() > self.config.max_cached_tiles {
            if let Some(oldest) = self.state.loaded.keys().min_by_key(|k| self.state.loaded[*k]) {
                self.state.loaded.remove(oldest);
            }
        }
    }
    
    /// 处理加载失败
    pub fn fail_load(&mut self, coord: TileCoord) {
        self.state.mark_failed(coord);
    }
    
    /// 获取当前状态
    #[must_use]
    pub fn get_state(&self) -> &TerrainLoadState {
        &self.state
    }
    
    /// 计算优先级
    #[must_use]
    pub fn calculate_priority(
        &self,
        coord: &TileCoord,
        distance: f64,
        camera_level: u32,
    ) -> f32 {
        self.priority_calculator.calculate_priority(coord, distance, camera_level)
    }
    
    /// 获取预加载瓦片
    #[must_use]
    pub fn get_preload_tiles(&self, visible_tiles: &[TileCoord], camera_level: u32) -> Vec<TileCoord> {
        self.priority_calculator.get_preload_tiles(visible_tiles, camera_level)
    }

    /// 并行加载多个瓦片（使用 tokio::join! 优化小批量加载）
    /// 
    /// 对于少量瓦片（<= 4），使用 tokio::join! 获得更好的性能
    /// 对于大量瓦片，使用 JoinSet 进行批量处理
    pub async fn load_tiles_concurrent<F, Fut>(
        &self,
        coords: Vec<TileCoord>,
        load_fn: F,
    ) -> Vec<(TileCoord, Result<(), String>)>
    where
        F: Fn(TileCoord) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let semaphore = self.semaphore.clone();
        let load_fn = Arc::new(load_fn);
        
        // 小批量使用 tokio::join! 优化
        if coords.len() <= 4 {
            return self.load_tiles_with_join(coords, load_fn, semaphore).await;
        }
        
        // 大批量使用 JoinSet
        let mut join_set = JoinSet::new();
        let mut results = Vec::with_capacity(coords.len());

        for coord in coords {
            let load_fn = load_fn.clone();
            let sem = semaphore.clone();

            join_set.spawn(async move {
                // 获取信号量许可（如果有）
                let _permit = if let Some(ref sem) = sem {
                    Some(sem.acquire().await.map_err(|e| e.to_string()).ok())
                } else {
                    None
                };

                let result = load_fn(coord).await;
                (coord, result)
            });
        }

        while let Some(result) = join_set.join_next().await {
            match result {
                Ok((coord, load_result)) => {
                    results.push((coord, load_result));
                }
                Err(e) => {
                    log::error!("Task panicked: {}", e);
                }
            }
        }

        results
    }
    
    /// 使用 tokio::join! 加载少量瓦片（2-4 个）
    async fn load_tiles_with_join<F, Fut>(
        &self,
        coords: Vec<TileCoord>,
        load_fn: Arc<F>,
        semaphore: Option<Arc<Semaphore>>,
    ) -> Vec<(TileCoord, Result<(), String>)>
    where
        F: Fn(TileCoord) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let mut results = Vec::with_capacity(coords.len());
        
        match coords.len() {
            0 => results,
            1 => {
                let coord = coords[0];
                let load_fn = load_fn.clone();
                let sem = semaphore.clone();
                let result = async move {
                    let _permit = if let Some(ref sem) = sem {
                        sem.acquire().await.map_err(|e| e.to_string()).ok()
                    } else {
                        None
                    };
                    let res = load_fn(coord).await;
                    (coord, res)
                }.await;
                results.push(result);
                results
            }
            2 => {
                let (r1, r2) = tokio::join!(
                    self.load_single_tile(coords[0], load_fn.clone(), semaphore.clone()),
                    self.load_single_tile(coords[1], load_fn.clone(), semaphore.clone()),
                );
                results.push(r1);
                results.push(r2);
                results
            }
            3 => {
                let (r1, r2, r3) = tokio::join!(
                    self.load_single_tile(coords[0], load_fn.clone(), semaphore.clone()),
                    self.load_single_tile(coords[1], load_fn.clone(), semaphore.clone()),
                    self.load_single_tile(coords[2], load_fn.clone(), semaphore.clone()),
                );
                results.push(r1);
                results.push(r2);
                results.push(r3);
                results
            }
            4 => {
                let (r1, r2) = tokio::join!(
                    self.load_single_tile(coords[0], load_fn.clone(), semaphore.clone()),
                    self.load_single_tile(coords[1], load_fn.clone(), semaphore.clone()),
                );
                let (r3, r4) = tokio::join!(
                    self.load_single_tile(coords[2], load_fn.clone(), semaphore.clone()),
                    self.load_single_tile(coords[3], load_fn.clone(), semaphore.clone()),
                );
                results.push(r1);
                results.push(r2);
                results.push(r3);
                results.push(r4);
                results
            }
            _ => unreachable!(),
        }
    }
    
    /// 加载单个瓦片的辅助函数
    async fn load_single_tile<F, Fut>(
        coord: TileCoord,
        load_fn: Arc<F>,
        semaphore: Option<Arc<Semaphore>>,
    ) -> (TileCoord, Result<(), String>)
    where
        F: Fn(TileCoord) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let _permit = if let Some(ref sem) = semaphore {
            sem.acquire().await.map_err(|e| e.to_string()).ok()
        } else {
            None
        };
        let result = load_fn(coord).await;
        (coord, result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_priority_calculation() {
        let config = TerrainPreloadConfig::default();
        let calc = TerrainPriorityCalculator::new(config);
        
        let coord = TileCoord::new(0, 0, 5);
        let priority = calc.calculate_priority(&coord, 1_000_000.0, 5);
        
        assert!(priority > 0.0);
    }
    
    #[test]
    fn test_preload_tiles() {
        let config = TerrainPreloadConfig::default();
        let calc = TerrainPriorityCalculator::new(config);
        
        let visible = vec![TileCoord::new(1, 1, 3)];
        let preload = calc.get_preload_tiles(&visible, 3);
        
        // 应该有祖先和兄弟
        assert!(!preload.is_empty());
    }
    
    #[test]
    fn test_load_state() {
        let mut state = TerrainLoadState::new();
        let coord = TileCoord::new(0, 0, 0);
        
        assert!(!state.is_loading(&coord));
        assert!(!state.is_loaded(&coord));
        
        state.start_loading(coord);
        assert!(state.is_loading(&coord));
        
        state.finish_loading(coord);
        assert!(!state.is_loading(&coord));
        assert!(state.is_loaded(&coord));
    }
    
    #[test]
    fn test_terrain_loader() {
        let config = TerrainPreloadConfig::default();
        let mut loader = TerrainLoader::new(config);
        let coord = TileCoord::new(0, 0, 0);
        
        assert!(loader.request_load(coord));
        assert!(!loader.request_load(coord)); // 已经在加载
    }
}
