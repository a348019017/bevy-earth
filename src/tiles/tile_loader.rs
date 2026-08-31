//! 瓦片异步加载系统
//!
//! 提供瓦片加载、缓存管理、重试机制等功能

use super::{Tile, TileCoord, TileState};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::RwLock;
use std::time::Duration;

/// 瓦片加载器
/// 
/// 提供异步瓦片加载、缓存管理和重试机制
///
/// # 示例
///
/// ```
/// use bevy_earth::tiles::TileLoader;
///
/// // 创建瓦片加载器
/// let loader = TileLoader::new("https://example.com/{z}/{x}/{y}.png");
///
/// // 使用构建器模式配置
/// let loader = TileLoader::new("https://example.com/{z}/{x}/{y}.png")
///     .with_max_concurrent(32)
///     .with_cache_size(2000)
///     .with_retry(5, 2000); // 最多重试 5 次，间隔 2 秒
/// ```
pub struct TileLoader {
    /// 已加载的瓦片
    loaded_tiles: Arc<RwLock<HashMap<TileCoord, Tile>>>,
    /// 正在加载的瓦片
    loading_tiles: Arc<RwLock<HashSet<TileCoord>>>,
    /// 瓦片 URL 模板
    url_template: String,
    /// 最大同时加载数
    max_concurrent: usize,
    /// 缓存大小
    cache_size: usize,
    /// 最大重试次数
    max_retries: u32,
    /// 重试延迟（毫秒）
    retry_delay_ms: u64,
}

impl TileLoader {
    /// 创建新的瓦片加载器
    ///
    /// # 参数
    /// * `url_template` - 瓦片 URL 模板，支持 {z}, {x}, {y} 占位符
    ///
    /// # 示例
    ///
    /// ```
    /// use bevy_earth::tiles::TileLoader;
    ///
    /// // 使用标准 XYZ 瓦片模板
    /// let loader = TileLoader::new("https://tile.openstreetmap.org/{z}/{x}/{y}.png");
    /// ```
    pub fn new(url_template: impl Into<String>) -> Self {
        Self {
            loaded_tiles: Arc::new(RwLock::new(HashMap::with_capacity(1000))),
            loading_tiles: Arc::new(RwLock::new(HashSet::with_capacity(64))),
            url_template: url_template.into(),
            max_concurrent: 16,
            cache_size: 1000,
            max_retries: 3,
            retry_delay_ms: 1000,
        }
    }

    /// 设置 URL 模板
    pub fn with_url_template(mut self, template: impl Into<String>) -> Self {
        self.url_template = template.into();
        self
    }

    /// 设置最大并发数
    pub fn with_max_concurrent(mut self, max: usize) -> Self {
        self.max_concurrent = max;
        self
    }

    /// 设置缓存大小
    pub fn with_cache_size(mut self, size: usize) -> Self {
        self.cache_size = size;
        self
    }

    /// 设置重试机制
    ///
    /// 针对网络错误等可恢复错误启用自动重试
    ///
    /// # 参数
    /// * `max_retries` - 最大重试次数
    /// * `retry_delay_ms` - 重试间隔（毫秒）
    ///
    /// # 示例
    ///
    /// ```
    /// use bevy_earth::tiles::TileLoader;
    ///
    /// let loader = TileLoader::new("https://example.com/{z}/{x}/{y}.png")
    ///     .with_retry(5, 2000); // 最多重试 5 次，间隔 2 秒
    /// ```
    pub fn with_retry(mut self, max_retries: u32, retry_delay_ms: u64) -> Self {
        self.max_retries = max_retries;
        self.retry_delay_ms = retry_delay_ms;
        self
    }

    /// 获取瓦片 URL
    ///
    /// 根据瓦片坐标和 URL 模板生成完整的瓦片 URL
    ///
    /// # 参数
    /// * `coord` - 瓦片坐标
    ///
    /// # 返回
    /// 完整的瓦片 URL 字符串
    ///
    /// # 示例
    ///
    /// ```
    /// use bevy_earth::tiles::{TileLoader, TileCoord};
    ///
    /// let loader = TileLoader::new("https://example.com/{z}/{x}/{y}.png");
    /// let coord = TileCoord::new(5, 10, 3);
    ///
    /// let url = loader.get_tile_url(&coord);
    /// assert_eq!(url, "https://example.com/3/5/10.png");
    /// ```
    pub fn get_tile_url(&self, coord: &TileCoord) -> String {
        self.url_template
            .replace("{z}", &coord.level.to_string())
            .replace("{x}", &coord.x.to_string())
            .replace("{y}", &coord.y.to_string())
    }

    /// 带重试机制的瓦片加载
    ///
    /// 针对网络错误等可恢复错误自动重试，使用指数退避策略
    ///
    /// # 参数
    /// * `coord` - 瓦片坐标
    /// * `client` - HTTP 客户端
    ///
    /// # 返回
    /// 加载结果，成功返回图像数据，失败返回错误
    ///
    /// # 重试策略
    /// - 仅对可恢复错误（网络错误、超时）进行重试
    /// - 使用指数退避：delay = base_delay * 2^(retry_count)
    /// - 最大重试次数由 `max_retries` 配置
    ///
    /// # 示例
    ///
    /// ```rust,no_run
    /// use bevy_earth::tiles::{TileLoader, TileCoord};
    ///
    /// # async fn example() {
    /// let loader = TileLoader::new("https://example.com/{z}/{x}/{y}.png")
    ///     .with_retry(3, 1000);
    ///
    /// let client = reqwest::Client::new();
    /// let coord = TileCoord::new(5, 10, 3);
    ///
    /// match loader.load_tile_with_retry(coord, &client).await {
    ///     Ok(data) => println!("Tile loaded: {} bytes", data.len()),
    ///     Err(e) => println!("Failed after retries: {}", e),
    /// }
    /// # }
    /// ```
    pub async fn load_tile_with_retry(
        &self,
        coord: TileCoord,
        client: &reqwest::Client,
    ) -> Result<Vec<u8>, crate::error::EarthError> {
        let url = self.get_tile_url(&coord);
        let mut last_error: Option<crate::error::EarthError> = None;

        for attempt in 0..=self.max_retries {
            // 执行加载
            match self.load_tile_once(&url, client).await {
                Ok(data) => {
                    if attempt > 0 {
                        log::info!("Tile {} loaded successfully after {} retries", coord, attempt);
                    }
                    return Ok(data);
                }
                Err(e) => {
                    // 检查是否可恢复
                    if !e.is_recoverable() || attempt >= self.max_retries {
                        log::error!(
                            "Tile {} load failed (attempt {}/{}): {}",
                            coord,
                            attempt + 1,
                            self.max_retries + 1,
                            e
                        );
                        last_error = Some(e);
                        break;
                    }

                    // 记录重试
                    log::warn!(
                        "Tile {} load failed (attempt {}/{}), retrying in {}ms: {}",
                        coord,
                        attempt + 1,
                        self.max_retries + 1,
                        self.retry_delay_ms * (1 << attempt),
                        e
                    );

                    last_error = Some(e);

                    // 指数退避延迟
                    let delay = self.retry_delay_ms * (1 << attempt);
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                }
            }
        }

        Err(last_error.unwrap_or_else(|| crate::error::EarthError::tile(
            format!("Failed to load tile {} after {} retries", coord, self.max_retries)
        )))
    }

    /// 单次瓦片加载（无重试）
    async fn load_tile_once(
        &self,
        url: &str,
        client: &reqwest::Client,
    ) -> Result<Vec<u8>, crate::error::EarthError> {
        let response = client
            .get(url)
            .send()
            .await
            .map_err(crate::error::EarthError::from)?;

        if !response.status().is_success() {
            return Err(crate::error::EarthError::not_found(
                format!("HTTP {}: {}", response.status(), url)
            ));
        }

        let data = response
            .bytes()
            .await
            .map_err(crate::error::EarthError::from)?
            .to_vec();

        Ok(data)
    }

    /// 请求加载瓦片
    pub async fn request_tile(&self, coord: TileCoord) -> Option<Tile> {
        let loaded = self.loaded_tiles.read().await;
        
        // 检查是否已加载
        if let Some(tile) = loaded.get(&coord) {
            if tile.state == TileState::Loaded {
                return Some(tile.clone());
            }
        }
        drop(loaded);
        
        // 检查是否正在加载
        let loading = self.loading_tiles.read().await;
        if loading.contains(&coord) {
            return None;
        }
        drop(loading);
        
        // 添加到加载队列
        let mut loading = self.loading_tiles.write().await;
        loading.insert(coord);
        drop(loading);
        
        // 创建瓦片并开始加载
        let mut tile = Tile::new(coord);
        tile.state = TileState::Loading;
        
        Some(tile)
    }

    /// 标记瓦片加载完成
    pub async fn tile_loaded(&self, coord: TileCoord, tile: Tile) {
        // 移除加载中标记
        {
            let mut loading = self.loading_tiles.write().await;
            loading.remove(&coord);
        }
        
        // 添加到已加载
        {
            let mut loaded = self.loaded_tiles.write().await;
            
            // 缓存满时清理最旧的瓦片
            if loaded.len() >= self.cache_size {
                self.evict_oldest(&mut loaded).await;
            }
            
            loaded.insert(coord, tile);
        }
    }

    /// 标记瓦片加载失败
    pub async fn tile_failed(&self, coord: TileCoord, error: String) {
        let mut loading = self.loading_tiles.write().await;
        loading.remove(&coord);
        
        let mut loaded = self.loaded_tiles.write().await;
        
        let mut tile = Tile::new(coord);
        tile.state = TileState::Failed(error);
        loaded.insert(coord, tile);
    }

    /// 清理最旧的瓦片
    async fn evict_oldest(&self, loaded: &mut HashMap<TileCoord, Tile>) {
        // 按最后访问时间排序，删除最旧的
        let mut items: Vec<_> = loaded.iter().collect();
        items.sort_by_key(|(_, t)| t.last_access_time);
        
        for (coord, _) in items.iter().take(loaded.len() / 4) {
            loaded.remove(coord);
        }
    }

    /// 获取需要加载的瓦片列表
    pub async fn get_tiles_to_load(
        &self,
        visible_coords: &[TileCoord],
        max_level: u32,
    ) -> Vec<TileCoord> {
        let loaded = self.loaded_tiles.read().await;
        let loading = self.loading_tiles.read().await;
        
        // 预分配容量，最多为 visible_coords 的长度
        let mut to_load = Vec::with_capacity(visible_coords.len().min(self.max_concurrent));
        
        for coord in visible_coords {
            // 检查层级
            if coord.level > max_level {
                continue;
            }
            
            // 检查是否已加载或正在加载
            if !loaded.contains_key(coord) && !loading.contains(coord) {
                to_load.push(*coord);
            }
        }
        
        // 按优先级排序（层级低的先加载）
        to_load.sort_by_key(|c| c.level);
        
        // 限制并发数
        to_load.truncate(self.max_concurrent);
        
        to_load
    }

    /// 清理不可见的瓦片
    pub async fn cleanup_invisible(
        &self,
        visible_coords: &HashSet<TileCoord>,
    ) {
        let mut loaded = self.loaded_tiles.write().await;
        
        let to_remove: Vec<_> = loaded
            .keys()
            .filter(|coord| !visible_coords.contains(coord))
            .cloned()
            .collect();
        
        for coord in to_remove {
            loaded.remove(&coord);
        }
    }

    /// 获取已加载瓦片数量
    pub async fn loaded_count(&self) -> usize {
        self.loaded_tiles.read().await.len()
    }
}

/// 瓦片加载任务
/// 
/// 包含重试机制的瓦片加载任务
#[derive(Debug, Clone)]
pub struct TileLoadTask {
    pub coord: TileCoord,
    pub url: String,
    pub retry_count: u32,
    /// 最大重试次数
    pub max_retries: u32,
    /// 重试延迟（毫秒）
    pub retry_delay_ms: u64,
}

impl TileLoadTask {
    pub fn new(coord: TileCoord, url: String) -> Self {
        Self {
            coord,
            url,
            retry_count: 0,
            max_retries: 3,
            retry_delay_ms: 1000,
        }
    }
    
    pub fn with_retry(mut self, count: u32) -> Self {
        self.retry_count = count;
        self
    }
    
    /// 设置重试配置
    pub fn with_retry_config(mut self, max_retries: u32, retry_delay_ms: u64) -> Self {
        self.max_retries = max_retries;
        self.retry_delay_ms = retry_delay_ms;
        self
    }
    
    /// 检查是否可以重试
    pub fn can_retry(&self) -> bool {
        self.retry_count < self.max_retries
    }
    
    /// 增加重试计数
    pub fn increment_retry(&mut self) {
        self.retry_count += 1;
    }
}