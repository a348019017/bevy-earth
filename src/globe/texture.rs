//! 纹理和材质加载系统
//!
//! 提供纹理缓存、异步加载和材质管理功能

use bevy::prelude::*;
use bevy::render::texture::Image;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use tokio::fs;

/// 默认最大缓存条目数
pub const DEFAULT_MAX_CACHE_ENTRIES: usize = 100;

/// 默认最大缓存字节数
pub const DEFAULT_MAX_CACHE_BYTES: usize = 500 * 1024 * 1024; // 500MB

/// 瓦片纹理缓存条目
#[derive(Debug, Clone)]
struct CacheEntry {
    handle: Handle<Image>,
    size_bytes: usize,
    last_access: std::time::Instant,
}

/// 瓦片纹理缓存
///
/// 使用 LRU 策略管理纹理缓存，限制最大条目数和总字节数
#[derive(Resource)]
pub struct TextureCache {
    textures: HashMap<String, CacheEntry>,
    /// LRU 队列（最新的在前面）
    lru_queue: VecDeque<String>,
    /// 最大缓存条目数
    max_entries: usize,
    /// 最大缓存字节数
    max_bytes: usize,
    /// 当前缓存字节数
    current_bytes: usize,
}

impl Default for TextureCache {
    fn default() -> Self {
        Self {
            textures: HashMap::with_capacity(DEFAULT_MAX_CACHE_ENTRIES / 2),
            lru_queue: VecDeque::with_capacity(DEFAULT_MAX_CACHE_ENTRIES),
            max_entries: DEFAULT_MAX_CACHE_ENTRIES,
            max_bytes: DEFAULT_MAX_CACHE_BYTES,
            current_bytes: 0,
        }
    }
}

impl TextureCache {
    /// 创建新的纹理缓存
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 创建带限制的纹理缓存
    #[must_use]
    pub fn with_limits(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            textures: HashMap::with_capacity(max_entries / 2),
            lru_queue: VecDeque::with_capacity(max_entries),
            max_entries: max_entries.max(1),
            max_bytes: max_bytes.max(1024),
            current_bytes: 0,
        }
    }

    /// 获取或加载纹理（同步版本）
    pub fn get_or_load(
        &mut self,
        url: &str,
        images: &mut Assets<Image>,
    ) -> Handle<Image> {
        // 检查缓存
        if let Some(entry) = self.textures.get_mut(url) {
            entry.last_access = std::time::Instant::now();
            // 更新 LRU 队列
            self.touch(url);
            return entry.handle.clone();
        }

        // 同步加载（简化版）
        // 实际应该用 async
        let cache_path = format!("cache/{}", url.replace('/', "_"));
        if let Ok(bytes) = std::fs::read(&cache_path) {
            if let Ok(img) = Image::from_bytes(&bytes) {
                let handle = images.add(img);
                let size = bytes.len();
                self.insert(url.to_string(), handle.clone(), size);
                return handle;
            }
        }

        // 返回默认纹理
        Handle::default()
    }

    /// 异步加载纹理
    pub async fn load_async(
        &mut self,
        url: &str,
        images: &mut Assets<Image>,
    ) -> Option<Handle<Image>> {
        // 检查缓存
        if let Some(entry) = self.textures.get_mut(url) {
            entry.last_access = std::time::Instant::now();
            self.touch(url);
            return Some(entry.handle.clone());
        }

        // 异步读取文件
        let cache_path = format!("cache/{}", url.replace('/', "_"));
        if let Ok(bytes) = fs::read(&cache_path).await {
            if let Ok(img) = Image::from_bytes(&bytes) {
                let handle = images.add(img);
                let size = bytes.len();
                self.insert(url.to_string(), handle.clone(), size);
                return Some(handle);
            }
        }

        None
    }

    /// 插入缓存条目
    fn insert(&mut self, url: String, handle: Handle<Image>, size: usize) {
        // 检查是否需要清理
        self.ensure_capacity(size);

        let entry = CacheEntry {
            handle,
            size_bytes: size,
            last_access: std::time::Instant::now(),
        };

        self.current_bytes += size;
        self.textures.insert(url.clone(), entry);
        self.lru_queue.push_front(url);
    }

    /// 确保有足够容量
    fn ensure_capacity(&mut self, new_size: usize) {
        // 清理直到有足够空间
        while !self.lru_queue.is_empty()
            && (self.textures.len() >= self.max_entries || self.current_bytes + new_size > self.max_bytes)
        {
            if let Some(oldest_url) = self.lru_queue.pop_back() {
                if let Some(entry) = self.textures.remove(&oldest_url) {
                    self.current_bytes = self.current_bytes.saturating_sub(entry.size_bytes);
                }
            }
        }
    }

    /// 更新 LRU 队列中的位置
    fn touch(&mut self, url: &str) {
        // 从队列中移除并添加到前面
        if let Some(pos) = self.lru_queue.iter().position(|u| u == url) {
            self.lru_queue.remove(pos);
            self.lru_queue.push_front(url.to_string());
        }
    }

    /// 预加载纹理
    pub fn preload(&mut self, urls: &[String], images: &mut Assets<Image>) {
        for url in urls {
            self.get_or_load(url, images);
        }
    }

    /// 异步预加载纹理
    pub async fn preload_async(&mut self, urls: &[String], images: &mut Assets<Image>) {
        for url in urls {
            let _ = self.load_async(url, images).await;
        }
    }

    /// 清除缓存
    pub fn clear(&mut self) {
        self.textures.clear();
        self.lru_queue.clear();
        self.current_bytes = 0;
    }

    /// 获取当前缓存条目数
    #[must_use]
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    /// 检查缓存是否为空
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }

    /// 获取当前缓存字节数
    #[must_use]
    pub fn current_bytes(&self) -> usize {
        self.current_bytes
    }

    /// 获取缓存命中率统计
    #[must_use]
    pub fn stats(&self) -> CacheStats {
        CacheStats {
            entries: self.textures.len(),
            total_bytes: self.current_bytes,
            max_entries: self.max_entries,
            max_bytes: self.max_bytes,
        }
    }
}

/// 缓存统计信息
#[derive(Debug, Clone)]
pub struct CacheStats {
    pub entries: usize,
    pub total_bytes: usize,
    pub max_entries: usize,
    pub max_bytes: usize,
}

impl CacheStats {
    /// 获取缓存使用率
    #[must_use]
    pub fn entry_usage(&self) -> f32 {
        if self.max_entries == 0 {
            return 0.0;
        }
        self.entries as f32 / self.max_entries as f32
    }

    /// 获取字节使用率
    #[must_use]
    pub fn byte_usage(&self) -> f32 {
        if self.max_bytes == 0 {
            return 0.0;
        }
        self.total_bytes as f32 / self.max_bytes as f32
    }
}

/// 地球材质组件
#[derive(Component)]
pub struct GlobeMaterial {
    pub day_texture: Option<Handle<Image>>,
    pub night_texture: Option<Handle<Image>>,
    pub clouds_texture: Option<Handle<Image>>,
    pub bump_texture: Option<Handle<Image>>,
    pub specular_power: f32,
}

impl Default for GlobeMaterial {
    fn default() -> Self {
        Self {
            day_texture: None,
            night_texture: None,
            clouds_texture: None,
            bump_texture: None,
            specular_power: 32.0,
        }
    }
}

/// 创建默认蓝色地球材质
#[must_use]
pub fn create_earth_material(
    materials: &mut Assets<StandardMaterial>,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: Color::rgb(0.15, 0.35, 0.65),  // 海洋蓝
        metallic: 0.0,
        roughness: 0.7,
        ..default()
    })
}

/// 创建大气层材质
#[must_use]
pub fn create_atmosphere_material(
    materials: &mut Assets<StandardMaterial>,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: Color::rgba(0.3, 0.5, 0.9, 0.3),
        transparent: true,
        cull_mode: None,
        ..default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_texture_cache_new() {
        let cache = TextureCache::new();
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
    }

    #[test]
    fn test_texture_cache_with_limits() {
        let cache = TextureCache::with_limits(50, 100 * 1024 * 1024);
        assert_eq!(cache.max_entries, 50);
        assert_eq!(cache.max_bytes, 100 * 1024 * 1024);
    }

    #[test]
    fn test_cache_stats() {
        let cache = TextureCache::with_limits(100, 500 * 1024 * 1024);
        let stats = cache.stats();
        assert_eq!(stats.entries, 0);
        assert_eq!(stats.max_entries, 100);
        assert_eq!(stats.entry_usage(), 0.0);
    }
}
