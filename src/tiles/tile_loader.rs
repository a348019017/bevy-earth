//! 瓦片异步加载系统

use super::{Tile, TileCoord, TileState};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::RwLock;

/// 瓦片加载器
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
}

impl TileLoader {
    pub fn new(url_template: impl Into<String>) -> Self {
        Self {
            loaded_tiles: Arc::new(RwLock::new(HashMap::new())),
            loading_tiles: Arc::new(RwLock::new(HashSet::new())),
            url_template: url_template.into(),
            max_concurrent: 16,
            cache_size: 1000,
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

    /// 获取瓦片 URL
    pub fn get_tile_url(&self, coord: &TileCoord) -> String {
        self.url_template
            .replace("{z}", &coord.level.to_string())
            .replace("{x}", &coord.x.to_string())
            .replace("{y}", &coord.y.to_string())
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
        
        let mut to_load = Vec::new();
        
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
#[derive(Debug, Clone)]
pub struct TileLoadTask {
    pub coord: TileCoord,
    pub url: String,
    pub retry_count: u32,
}

impl TileLoadTask {
    pub fn new(coord: TileCoord, url: String) -> Self {
        Self {
            coord,
            url,
            retry_count: 0,
        }
    }
    
    pub fn with_retry(mut self, count: u32) -> Self {
        self.retry_count = count;
        self
    }
}