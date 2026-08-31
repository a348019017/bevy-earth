//! 影像瓦片加载 - 参考 Cesium ImageryProvider
//! 
//! # 功能特性
//! - 多种瓦片方案支持（WebMercator, Geographic）
//! - 灵活的瓦片丢弃策略
//! - 完整的版权管理系统
//! - LRU 内存缓存
//! - 性能监控与统计

use super::{TileCoord, TileLoader};
use image::{DynamicImage, GenericImageView};
use reqwest::Client;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
// 使用 lru crate 替换自定义 LRU 实现，提供更好的性能和线程安全性
use lru::LruCache;
// 使用 SmallVec 优化小数组性能，减少堆分配
use smallvec::SmallVec;
use std::num::NonZeroUsize;

// ========== 性能监控模块 ==========

/// 性能统计信息
#[derive(Debug, Clone, Default)]
pub struct PerformanceStats {
    /// 总请求数
    pub total_requests: AtomicU32,
    /// 成功请求数
    pub successful_requests: AtomicU32,
    /// 失败请求数
    pub failed_requests: AtomicU32,
    /// 缓存命中数
    pub cache_hits: AtomicU32,
    /// 缓存未命中数
    pub cache_misses: AtomicU32,
    /// 总下载字节数
    pub total_bytes_downloaded: Mutex<u64>,
    /// 请求耗时统计（毫秒）
    pub request_latencies: Mutex<Vec<u64>>,
    /// 最后一次请求时间
    pub last_request_time: Mutex<Option<Instant>>,
}

impl PerformanceStats {
    pub fn new() -> Self {
        Self::default()
    }

    /// 记录请求开始
    pub fn record_request_start(&self) -> Instant {
        self.total_requests.fetch_add(1, Ordering::Release);
        Instant::now()
    }

    /// 记录请求成功
    pub fn record_success(&self, latency: Instant, bytes: u64) {
        self.successful_requests.fetch_add(1, Ordering::Release);
        let elapsed = latency.elapsed().as_millis() as u64;
        if let Ok(mut latencies) = self.request_latencies.lock() {
            latencies.push(elapsed);
            // 只保留最近 1000 条记录
            if latencies.len() > 1000 {
                latencies.remove(0);
            }
        }
        if let Ok(mut total) = self.total_bytes_downloaded.lock() {
            *total += bytes;
        }
        if let Ok(mut last_time) = self.last_request_time.lock() {
            *last_time = Some(Instant::now());
        }
    }

    /// 记录请求失败
    pub fn record_failure(&self) {
        self.failed_requests.fetch_add(1, Ordering::Release);
    }

    /// 记录缓存命中
    pub fn record_cache_hit(&self) {
        self.cache_hits.fetch_add(1, Ordering::Release);
    }

    /// 记录缓存未命中
    pub fn record_cache_miss(&self) {
        self.cache_misses.fetch_add(1, Ordering::Release);
    }

    /// 获取缓存命中率
    pub fn cache_hit_rate(&self) -> f64 {
        let hits = self.cache_hits.load(Ordering::Acquire);
        let misses = self.cache_misses.load(Ordering::Acquire);
        let total = hits + misses;
        if total == 0 {
            0.0
        } else {
            hits as f64 / total as f64
        }
    }

    /// 获取平均延迟（毫秒）
    pub fn average_latency_ms(&self) -> f64 {
        if let Ok(latencies) = self.request_latencies.lock() {
            if latencies.is_empty() {
                return 0.0;
            }
            let sum: u64 = latencies.iter().sum();
            sum as f64 / latencies.len() as f64
        } else {
            0.0
        }
    }

    /// 获取成功率
    pub fn success_rate(&self) -> f64 {
        let total = self.total_requests.load(Ordering::Acquire);
        let successful = self.successful_requests.load(Ordering::Acquire);
        if total == 0 {
            1.0
        } else {
            successful as f64 / total as f64
        }
    }

    /// 获取统计数据摘要
    pub fn summary(&self) -> PerformanceSummary {
        let total_bytes = self.total_bytes_downloaded.lock()
            .map(|guard| *guard)
            .unwrap_or(0);
        PerformanceSummary {
            total_requests: self.total_requests.load(Ordering::Acquire),
            successful_requests: self.successful_requests.load(Ordering::Acquire),
            failed_requests: self.failed_requests.load(Ordering::Acquire),
            cache_hits: self.cache_hits.load(Ordering::Acquire),
            cache_misses: self.cache_misses.load(Ordering::Acquire),
            cache_hit_rate: self.cache_hit_rate(),
            average_latency_ms: self.average_latency_ms(),
            success_rate: self.success_rate(),
            total_bytes,
        }
    }

    /// 重置统计
    pub fn reset(&self) {
        self.total_requests.store(0, Ordering::Release);
        self.successful_requests.store(0, Ordering::Release);
        self.failed_requests.store(0, Ordering::Release);
        self.cache_hits.store(0, Ordering::Release);
        self.cache_misses.store(0, Ordering::Release);
        if let Ok(mut total) = self.total_bytes_downloaded.lock() {
            *total = 0;
        }
        if let Ok(mut latencies) = self.request_latencies.lock() {
            latencies.clear();
        }
        if let Ok(mut last_time) = self.last_request_time.lock() {
            *last_time = None;
        }
    }
}

/// 性能统计摘要
#[derive(Debug, Clone)]
pub struct PerformanceSummary {
    pub total_requests: u32,
    pub successful_requests: u32,
    pub failed_requests: u32,
    pub cache_hits: u32,
    pub cache_misses: u32,
    pub cache_hit_rate: f64,
    pub average_latency_ms: f64,
    pub success_rate: f64,
    pub total_bytes: u64,
}

impl std::fmt::Display for PerformanceSummary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Performance: {} requests ({} success, {} failed), {:.1}% success rate, {:.1}% cache hit rate, {:.1}ms avg latency, {} bytes downloaded",
            self.total_requests,
            self.successful_requests,
            self.failed_requests,
            self.success_rate * 100.0,
            self.cache_hit_rate * 100.0,
            self.average_latency_ms,
            self.total_bytes
        )
    }
}

// ========== LRU 缓存模块 ==========

/// LRU 瓦片缓存
/// 
/// 使用 lru crate 替换自定义实现，提供更好的性能和线程安全性
#[derive(Debug)]
pub struct TileCache {
    /// 缓存存储 - 使用标准 LruCache
    cache: Mutex<LruCache<TileCoord, CachedTile>>,
    /// 最大缓存条目数
    max_entries: usize,
    /// 最大缓存字节数（估计）
    max_bytes: usize,
    /// 当前缓存大小（估计）
    current_bytes: Mutex<usize>,
}

/// 缓存的瓦片数据
#[derive(Debug, Clone)]
pub struct CachedTile {
    pub image: Arc<DynamicImage>,
    pub has_alpha: bool,
    pub credits: Arc<Credits>,
    pub size_bytes: usize,
    pub cached_at: Instant,
}

impl CachedTile {
    /// 创建新的缓存瓦片
    pub fn new(image: DynamicImage, has_alpha: bool, credits: Credits, size_bytes: usize) -> Self {
        Self {
            image: Arc::new(image),
            has_alpha,
            credits: Arc::new(credits),
            size_bytes,
            cached_at: Instant::now(),
        }
    }
    
    /// 获取图片引用
    pub fn image(&self) -> &DynamicImage {
        &self.image
    }
    
    /// 获取版权引用
    pub fn credits(&self) -> &Credits {
        &self.credits
    }
}

impl TileCache {
    /// 创建新的缓存
    ///
    /// 如果 max_entries 为 0，使用默认值 1
    pub fn new(max_entries: usize, max_bytes: usize) -> Self {
        let capacity = NonZeroUsize::new(max_entries.max(1))
            .unwrap_or_else(|| NonZeroUsize::MIN);
        Self {
            cache: Mutex::new(LruCache::new(capacity)),
            max_entries,
            max_bytes,
            current_bytes: Mutex::new(0),
        }
    }

    /// 创建默认大小的缓存（100 MB）
    pub fn default_cache() -> Self {
        Self::new(500, 100 * 1024 * 1024) // 500 个条目，约 100MB
    }

    /// 获取缓存的瓦片
    pub fn get(&self, coord: &TileCoord) -> Option<CachedTile> {
        if let Ok(mut cache) = self.cache.lock() {
            cache.get(coord).cloned()
        } else {
            None
        }
    }

    /// 放入缓存
    pub fn put(&self, coord: TileCoord, tile: CachedTile) {
        if let Ok(mut cache) = self.cache.lock() {
            // 估算图片大小 (RGBA 字节数)
            let estimated_size = tile.size_bytes;
            
            // 检查是否需要清理
            let mut current_bytes_guard = self.current_bytes.lock().ok();
            while let Some(ref mut current_bytes) = current_bytes_guard {
                if **current_bytes + estimated_size <= self.max_bytes && cache.len() < self.max_entries {
                    break;
                }
                if let Some((_, evicted)) = cache.pop_lru() {
                    **current_bytes = current_bytes.saturating_sub(evicted.size_bytes);
                } else {
                    break;
                }
            }
            
            cache.put(coord, tile);
            if let Some(ref mut current_bytes) = current_bytes_guard {
                *current_bytes += estimated_size;
            }
        }
    }

    /// 检查是否包含
    pub fn contains(&self, coord: &TileCoord) -> bool {
        if let Ok(cache) = self.cache.lock() {
            cache.contains(coord)
        } else {
            false
        }
    }

    /// 清除所有缓存
    pub fn clear(&self) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.clear();
            if let Ok(mut current_bytes) = self.current_bytes.lock() {
                *current_bytes = 0;
            }
        }
    }

    /// 获取缓存条目数
    pub fn len(&self) -> usize {
        if let Ok(cache) = self.cache.lock() {
            cache.len()
        } else {
            0
        }
    }

    /// 缓存是否为空
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 获取当前缓存大小（字节）
    pub fn current_size(&self) -> usize {
        self.current_bytes.lock()
            .map(|guard| *guard)
            .unwrap_or(0)
    }
}

// 注意：自定义 LRU 实现已移除，改用 lru crate
// 原因：lru crate 经过充分优化，提供更好的性能和线程安全性

/// 瓦片方案类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TilingSchemeType {
    /// Web 墨卡托投影（WebMercator）
    WebMercator,
    /// 地理坐标系（Geographic/Equirectangular）
    Geographic,
}

/// 瓦片方案
#[derive(Debug, Clone)]
pub struct TilingScheme {
    /// 方案类型
    pub scheme_type: TilingSchemeType,
    /// 地球椭球体半长轴
    pub ellipsoid: Option<Ellipsoid>,
    /// 影像覆盖范围
    pub rectangle: Rectangle,
}

impl Default for TilingScheme {
    fn default() -> Self {
        Self::web_mercator()
    }
}

impl TilingScheme {
    /// 创建 Web 墨卡托方案
    pub fn web_mercator() -> Self {
        Self {
            scheme_type: TilingSchemeType::WebMercator,
            ellipsoid: Some(Ellipsoid::wgs84()),
            rectangle: Rectangle::web_mercator(),
        }
    }

    /// 创建地理坐标方案
    pub fn geographic() -> Self {
        Self {
            scheme_type: TilingSchemeType::Geographic,
            ellipsoid: Some(Ellipsoid::wgs84()),
            rectangle: Rectangle::geographic(),
        }
    }

    /// 获取指定层级的瓦片数量
    pub fn get_tile_count(&self, level: u32) -> u32 {
        2u32.pow(level)
    }

    /// 坐标转换：经纬度到瓦片坐标
    pub fn position_to_tile_coords(&self, longitude: f64, latitude: f64, level: u32) -> TileCoord {
        let n = 2.0_f64.powi(level as i32);
        
        match self.scheme_type {
            TilingSchemeType::WebMercator => {
                // Web Mercator: y 从北到南
                let x = ((longitude + 180.0) / 360.0 * n).floor() as u32;
                let lat_rad = latitude.to_radians();
                let mercator_y = (lat_rad.tan() + 1.0 / lat_rad.cos()).ln();
                let max_y = std::f64::consts::PI;
                let y = ((1.0 - mercator_y / max_y) / 2.0 * n).floor() as u32;
                TileCoord::new(x.max(0), y.max(0), level)
            }
            TilingSchemeType::Geographic => {
                // Geographic: y 从南到北
                let x = ((longitude + 180.0) / 360.0 * n).floor() as u32;
                let y = ((90.0 - latitude) / 180.0 * n).floor() as u32;
                TileCoord::new(x.max(0), y.max(0), level)
            }
        }
    }

    /// 瓦片坐标转经纬度（瓦片左上角）
    pub fn tile_coords_to_position(&self, coord: &TileCoord) -> (f64, f64) {
        let n = 2.0_f64.powi(coord.level as i32);
        
        match self.scheme_type {
            TilingSchemeType::WebMercator => {
                let longitude = coord.x as f64 / n * 360.0 - 180.0;
                let mercator_y = (1.0 - 2.0 * coord.y as f64 / n) * std::f64::consts::PI;
                let latitude = (mercator_y.exp().atan() - (1.0 / mercator_y.cos()).atan()).to_degrees();
                (longitude, latitude)
            }
            TilingSchemeType::Geographic => {
                let longitude = coord.x as f64 / n * 360.0 - 180.0;
                let latitude = 90.0 - coord.y as f64 / n * 180.0;
                (longitude, latitude)
            }
        }
    }
}

/// 地球椭球体
#[derive(Debug, Clone, Copy)]
pub struct Ellipsoid {
    /// 半长轴 (米)
    pub semi_major_axis: f64,
    /// 半短轴 (米)
    pub semi_minor_axis: f64,
}

impl Ellipsoid {
    /// WGS84 椭球体
    pub fn wgs84() -> Self {
        Self {
            semi_major_axis: 6378137.0,
            semi_minor_axis: 6356752.314245,
        }
    }
}

/// 矩形区域（经纬度或墨卡托坐标）
#[derive(Debug, Clone, Copy)]
pub struct Rectangle {
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

impl Default for Rectangle {
    fn default() -> Self {
        Self::web_mercator()
    }
}

impl Rectangle {
    /// Web 墨卡托全范围
    pub fn web_mercator() -> Self {
        Self {
            west: -std::f64::consts::PI,
            south: -std::f64::consts::PI,
            east: std::f64::consts::PI,
            north: std::f64::consts::PI,
        }
    }

    /// 地理坐标全范围
    pub fn geographic() -> Self {
        Self {
            west: -180.0,
            south: -90.0,
            east: 180.0,
            north: 90.0,
        }
    }

    /// 检查是否包含指定点
    pub fn contains(&self, longitude: f64, latitude: f64) -> bool {
        longitude >= self.west && longitude <= self.east &&
        latitude >= self.south && latitude <= self.north
    }
}

/// 瓦片丢弃策略
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TileDiscardPolicy {
    /// 不丢弃任何瓦片
    NeverDiscard,
    /// 使用 1x1 透明像素丢弃策略
    DiscardIfAlphaIsZero,
    /// 丢弃错误率高于阈值的瓦片
    DiscardOnError(f32),
}

impl Default for TileDiscardPolicy {
    fn default() -> Self {
        Self::NeverDiscard
    }
}

/// 影像加载错误
#[derive(Debug, Clone)]
pub enum ImageryError {
    /// 网络错误
    Network(String),
    /// HTTP 错误（404 等）
    Http(u16, String),
    /// 图片解码错误
    Decode(String),
    /// 瓦片不存在（404）
    TileNotFound,
    /// 超出层级范围
    OutOfLevelRange {
        level: u32,
        minimum: u32,
        maximum: u32,
    },
    /// 瓦片被丢弃
    TileDiscarded,
}

impl std::fmt::Display for ImageryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Network(msg) => write!(f, "Network error: {}", msg),
            Self::Http(code, msg) => write!(f, "HTTP {}: {}", code, msg),
            Self::Decode(msg) => write!(f, "Decode error: {}", msg),
            Self::TileNotFound => write!(f, "Tile not found (404)"),
            Self::OutOfLevelRange { level, minimum, maximum } => {
                write!(f, "Level {} out of range [{}-{}]", level, minimum, maximum)
            }
            Self::TileDiscarded => write!(f, "Tile was discarded"),
        }
    }
}

impl std::error::Error for ImageryError {}

/// 版权信息
#[derive(Debug, Clone, Default)]
pub struct Credits {
    /// 主要版权列表
    pub credits: Vec<CreditItem>,
}

impl Credits {
    pub fn new() -> Self {
        Self { credits: Vec::with_capacity(4) }
    }

    pub fn with_credit(mut self, text: impl Into<String>, link: Option<String>) -> Self {
        self.credits.push(CreditItem {
            text: text.into(),
            link,
        });
        self
    }

    pub fn add(&mut self, text: impl Into<String>, link: Option<String>) {
        self.credits.push(CreditItem {
            text: text.into(),
            link,
        });
    }

    pub fn is_empty(&self) -> bool {
        self.credits.is_empty()
    }

    pub fn len(&self) -> usize {
        self.credits.len()
    }

    /// 合并版权信息（使用 clone on write 优化）
    pub fn extend(&mut self, other: &Credits) {
        for credit in &other.credits {
            if !self.credits.iter().any(|c| c.text == credit.text) {
                self.credits.push(CreditItem {
                    text: credit.text.to_string(),
                    link: credit.link.as_ref().map(|s| s.to_string()),
                });
            }
        }
    }
}

impl Extend<CreditItem> for Credits {
    fn extend<T: IntoIterator<Item = CreditItem>>(&mut self, iter: T) {
        for item in iter {
            if !self.credits.iter().any(|c| c.text == item.text) {
                self.credits.push(item);
            }
        }
    }
}

impl FromIterator<CreditItem> for Credits {
    fn from_iter<T: IntoIterator<Item = CreditItem>>(iter: T) -> Self {
        let mut credits = Credits::new();
        credits.extend(iter);
        credits
    }
}

/// 单个版权项
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CreditItem {
    pub text: String,
    pub link: Option<String>,
}

/// 瓦片加载结果
#[derive(Debug, Clone)]
pub struct TileResult {
    pub image: Arc<DynamicImage>,
    pub has_alpha: bool,
    pub credits: Arc<Credits>,
}

impl TileResult {
    /// 创建新的瓦片结果
    pub fn new(image: DynamicImage, has_alpha: bool, credits: Credits) -> Self {
        Self {
            image: Arc::new(image),
            has_alpha,
            credits: Arc::new(credits),
        }
    }
}

/// 影像瓦片数据源 - 参考 Cesium ImageryProvider
pub struct ImageryProvider {
    /// 提供商名称
    pub name: String,
    /// URL 模板
    pub url_template: String,
    /// 版权信息（已废弃，请使用 credits）
    pub attribution: Option<String>,
    /// 版权信息
    pub credits: Credits,
    /// 子域名列表
    pub subdomains: Vec<String>,
    /// 瓦片加载器
    pub tile_loader: TileLoader,
    /// 瓦片方案
    pub tiling_scheme: TilingScheme,
    /// 最小层级
    pub minimum_level: u32,
    /// 最大层级
    pub maximum_level: u32,
    /// 瓦片丢弃策略
    pub tile_discard_policy: TileDiscardPolicy,
    /// HTTP 客户端
    http_client: Client,
    /// 是否已检测 alpha 通道
    has_alpha_channel: AtomicBool,
    /// 错误回调计数
    error_count: AtomicU32,
    /// 启用缓存
    pub enable_cache: bool,
    /// 瓦片缓存
    pub tile_cache: TileCache,
    /// 性能统计
    pub stats: PerformanceStats,
    /// 请求超时时间
    pub timeout: Duration,
}

impl ImageryProvider {
    /// 创建新的影像提供商
    pub fn new(name: impl Into<String>, url_template: impl Into<String>) -> Self {
        let url = url_template.into();
        Self {
            name: name.into(),
            url_template: url.to_string(),
            attribution: None,
            credits: Credits::new(),
            subdomains: Vec::with_capacity(4), // 典型子域名数量
            tile_loader: TileLoader::new(&url),
            tiling_scheme: TilingScheme::default(),
            minimum_level: 0,
            maximum_level: 19, // 默认最大层级
            tile_discard_policy: TileDiscardPolicy::default(),
            http_client: Client::new(),
            has_alpha_channel: AtomicBool::new(false),
            error_count: AtomicU32::new(0),
            enable_cache: true,
            tile_cache: TileCache::default_cache(),
            stats: PerformanceStats::new(),
            timeout: Duration::from_secs(10),
        }
    }

    /// 设置 URL（链式调用，避免 clone）
    pub fn with_url(mut self, url: impl Into<String>) -> Self {
        let url = url.into();
        self.tile_loader = TileLoader::new(&url);
        self.url_template = url;
        self
    }

    /// 添加子域名
    pub fn with_subdomains(mut self, subdomains: Vec<String>) -> Self {
        self.subdomains = subdomains;
        self
    }

    /// 添加版权信息（已废弃，请使用 with_credits）
    pub fn with_attribution(mut self, attribution: impl Into<String>) -> Self {
        let attr = attribution.into();
        self.attribution = Some(attr.to_string());
        self.credits.add(attr, None);
        self
    }

    /// 添加版权信息
    pub fn with_credits(mut self, credits: Credits) -> Self {
        self.credits = credits;
        self
    }

    /// 添加单个版权项
    pub fn with_credit(mut self, text: impl Into<String>, link: Option<String>) -> Self {
        self.credits.add(text, link);
        self
    }

    /// 设置瓦片方案
    pub fn with_tiling_scheme(mut self, scheme: TilingScheme) -> Self {
        self.tiling_scheme = scheme;
        self
    }

    /// 设置层级范围
    pub fn with_level_range(mut self, minimum: u32, maximum: u32) -> Self {
        self.minimum_level = minimum;
        self.maximum_level = maximum;
        self
    }

    /// 设置最小层级
    pub fn with_minimum_level(mut self, level: u32) -> Self {
        self.minimum_level = level;
        self
    }

    /// 设置最大层级
    pub fn with_maximum_level(mut self, level: u32) -> Self {
        self.maximum_level = level;
        self
    }

    /// 设置瓦片丢弃策略
    pub fn with_tile_discard_policy(mut self, policy: TileDiscardPolicy) -> Self {
        self.tile_discard_policy = policy;
        self
    }

    /// 启用/禁用缓存
    pub fn with_cache_enabled(mut self, enabled: bool) -> Self {
        self.enable_cache = enabled;
        self
    }

    /// 设置缓存大小
    pub fn with_cache_size(mut self, max_entries: usize, max_bytes: usize) -> Self {
        self.tile_cache = TileCache::new(max_entries, max_bytes);
        self
    }

    /// 设置请求超时
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// 设置 HTTP 客户端
    pub fn with_http_client(mut self, client: Client) -> Self {
        self.http_client = client;
        self
    }

    // ========== Getter 方法 ==========

    /// 获取提供商名称
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 获取 URL 模板
    pub fn url_template(&self) -> &str {
        &self.url_template
    }

    /// 获取版权信息
    pub fn credits(&self) -> &Credits {
        &self.credits
    }

    /// 获取瓦片方案
    pub fn tiling_scheme(&self) -> &TilingScheme {
        &self.tiling_scheme
    }

    /// 获取最小层级
    pub fn minimum_level(&self) -> u32 {
        self.minimum_level
    }

    /// 获取最大层级
    pub fn maximum_level(&self) -> u32 {
        self.maximum_level
    }

    /// 获取瓦片丢弃策略
    pub fn tile_discard_policy(&self) -> &TileDiscardPolicy {
        &self.tile_discard_policy
    }

    /// 检查是否有 alpha 通道（缓存值）
    pub fn has_alpha_channel(&self) -> bool {
        self.has_alpha_channel.load(Ordering::Acquire)
    }

    /// 获取错误计数
    pub fn error_count(&self) -> u32 {
        self.error_count.load(Ordering::Acquire)
    }

    /// 获取性能统计
    pub fn stats(&self) -> &PerformanceStats {
        &self.stats
    }

    /// 获取缓存
    pub fn cache(&self) -> &TileCache {
        &self.tile_cache
    }

    /// 清除缓存
    pub fn clear_cache(&self) {
        self.tile_cache.clear();
    }

    /// 检查指定层级是否在有效范围内
    pub fn is_level_valid(&self, level: u32) -> bool {
        level >= self.minimum_level && level <= self.maximum_level
    }

    /// 获取瓦片 URL（优化：减少中间分配）
    pub fn get_tile_url(&self, coord: &TileCoord) -> String {
        let mut url = self.url_template.as_str();
        
        // 使用 String::from 和 replace 链式调用
        let mut result = String::from(url);
        result = result.replace("{z}", &coord.level.to_string());
        result = result.replace("{x}", &coord.x.to_string());
        result = result.replace("{y}", &coord.y.to_string());
        
        // 子域名轮换
        if !self.subdomains.is_empty() {
            let subdomain = &self.subdomains[(coord.x as usize) % self.subdomains.len()];
            result = result.replace("{s}", subdomain);
        }
        
        result
    }

    /// 加载瓦片（带错误处理）
    pub async fn load_tile(&self, coord: TileCoord) -> Result<TileResult, ImageryError> {
        let request_start = self.stats.record_request_start();

        // 检查层级范围
        if !self.is_level_valid(coord.level) {
            self.stats.record_failure();
            return Err(ImageryError::OutOfLevelRange {
                level: coord.level,
                minimum: self.minimum_level,
                maximum: self.maximum_level,
            });
        }

        // 尝试从缓存获取
        if self.enable_cache {
            if let Some(cached) = self.tile_cache.get(&coord) {
                self.stats.record_cache_hit();
                // 检查缓存是否过期（1小时）
                if cached.cached_at.elapsed() < Duration::from_secs(3600) {
                    return Ok(TileResult {
                        image: Arc::clone(&cached.image),
                        has_alpha: cached.has_alpha,
                        credits: Arc::clone(&cached.credits),
                    });
                }
            } else {
                self.stats.record_cache_miss();
            }
        }

        let url = self.get_tile_url(coord);
        
        // 发送请求
        let response = self.http_client
            .get(&url)
            .timeout(self.timeout)
            .send()
            .await
            .map_err(|e| {
                self.error_count.fetch_add(1, Ordering::Release);
                self.stats.record_failure();
                ImageryError::Network(e.to_string())
            })?;

        // 检查 HTTP 状态码
        let status = response.status();
        if status.as_u16() == 404 {
            self.stats.record_failure();
            return Err(ImageryError::TileNotFound);
        }
        if !status.is_success() {
            self.error_count.fetch_add(1, Ordering::Release);
            self.stats.record_failure();
            return Err(ImageryError::Http(
                status.as_u16(),
                status.canonical_reason().unwrap_or("Unknown").to_string()
            ));
        }

        let bytes = response.bytes().await
            .map_err(|e| {
                self.error_count.fetch_add(1, Ordering::Release);
                self.stats.record_failure();
                ImageryError::Network(e.to_string())
            })?;

        let bytes_len = bytes.len() as u64;

        // 解码图片
        let img = image::load_from_memory(&bytes).map_err(|e| {
            self.error_count.fetch_add(1, Ordering::Release);
            self.stats.record_failure();
            ImageryError::Decode(e.to_string())
        })?;

        // 检测 alpha 通道
        let has_alpha = detect_alpha_channel(&img);
        if has_alpha {
            self.has_alpha_channel.store(true, Ordering::Release);
        }

        // 根据丢弃策略检查是否需要丢弃
        let should_discard = match &self.tile_discard_policy {
            TileDiscardPolicy::NeverDiscard => false,
            TileDiscardPolicy::DiscardIfAlphaIsZero => {
                has_alpha && is_opaque(&img)
            }
            TileDiscardPolicy::DiscardOnError(_) => false,
        };

        if should_discard {
            self.stats.record_failure();
            return Err(ImageryError::TileDiscarded);
        }

        // 记录成功
        self.stats.record_success(request_start, bytes_len);

        // 放入缓存（使用 Arc 避免 clone）
        if self.enable_cache {
            let cached_tile = CachedTile::new(
                img.to_owned(),
                has_alpha,
                (*self.credits).to_owned(),
                bytes_len as usize,
            );
            self.tile_cache.put(coord, cached_tile);
        }

        Ok(TileResult {
            image: Arc::new(img),
            has_alpha,
            credits: Arc::new(self.credits.to_owned()),
        })
    }

    /// 加载瓦片（简化版，返回 DynamicImage）
    pub async fn load_tile_image(&self, coord: TileCoord) -> Result<DynamicImage, ImageryError> {
        let result = self.load_tile(coord).await?;
        Ok(result.image)
    }

    /// 加载瓦片到 GPU 纹理
    pub async fn load_tile_to_texture(
        &self,
        coord: TileCoord,
    ) -> Result<bevy::render::texture::Image, ImageryError> {
        let result = self.load_tile(coord).await?;
        
        // 转换为 RGBA8
        let rgba = result.image.to_rgba8();
        let (width, height) = rgba.dimensions();
        
        // 创建 Bevy 纹理
        let texture = bevy::render::texture::Image::from_partial(
            bevy::render::render_resource::ImageFormatPreference::default(),
            &rgba,
            bevy::render::render_resource::ImageDataDims::D2 { width, height },
        );
        
        Ok(texture)
    }

    /// 同步加载瓦片（简化版）
    pub fn load_tile_sync(&self, coord: TileCoord) -> Result<DynamicImage, ImageryError> {
        // 同步版本简化错误处理
        let rt = tokio::runtime::Handle::current();
        rt.block_on(self.load_tile_image(coord))
    }

    /// 尝试加载瓦片，失败时返回 None
    pub async fn try_load_tile(&self, coord: TileCoord) -> Option<TileResult> {
        self.load_tile(coord).await.ok()
    }
}

/// 检测图片是否有 alpha 通道
fn detect_alpha_channel(img: &DynamicImage) -> bool {
    match img {
        DynamicImage::ImageLuma8(_) => false,
        DynamicImage::ImageLumaA8(_) => true,
        DynamicImage::ImageRgb8(_) => false,
        DynamicImage::ImageRgba8(img) => {
            img.pixels().any(|(_, _, pixel)| pixel.0[3] < 255)
        }
        DynamicImage::ImageLuma16(_) => false,
        DynamicImage::ImageLumaA16(_) => true,
        DynamicImage::ImageRgb16(_) => false,
        DynamicImage::ImageRgba16(img) => {
            img.pixels().any(|(_, _, pixel)| pixel.0[3] < u16::MAX)
        }
        DynamicImage::ImageRgb32F(_) => false,
        DynamicImage::ImageRgba32F(img) => {
            img.pixels().any(|(_, _, pixel)| pixel.0[3] < 1.0)
        }
    }
}

/// 检查图片是否完全不透明（用于 DiscardIfAlphaIsZero 策略）
fn is_opaque(img: &DynamicImage) -> bool {
    match img {
        DynamicImage::ImageRgba8(img) => {
            // 检查是否有任何非透明的像素
            !img.pixels().any(|(_, _, pixel)| pixel.0[3] < 255)
        }
        DynamicImage::ImageRgba16(img) => {
            !img.pixels().any(|(_, _, pixel)| pixel.0[3] < u16::MAX)
        }
        DynamicImage::ImageRgba32F(img) => {
            !img.pixels().any(|(_, _, pixel)| pixel.0[3] < 1.0)
        }
        _ => false,
    }
}

/// 常用影像图层预设
pub mod presets {
    use super::*;

    /// OpenStreetMap
    pub fn openstreetmap() -> ImageryProvider {
        ImageryProvider::new(
            "OpenStreetMap",
            "https://tile.openstreetmap.org/{z}/{x}/{y}.png",
        )
        .with_attribution("© OpenStreetMap contributors")
        .with_level_range(0, 19)
        .with_tile_discard_policy(TileDiscardPolicy::DiscardIfAlphaIsZero)
    }

    /// 天地图影像
    pub fn tianditu_imagery(token: &str) -> ImageryProvider {
        let url = format!(
            "https://t0.tianditu.gov.cn/img_w/matrix{{z}}/{{y}}/{{x}}.png?tk={}",
            token
        );
        ImageryProvider::new("天地图影像", url)
            .with_attribution("© 天地图")
            .with_level_range(0, 18)
    }

    /// 天地图电子地图
    pub fn tianditu_terrain(token: &str) -> ImageryProvider {
        let url = format!(
            "https://t0.tianditu.gov.cn/ter_w/matrix{{z}}/{{y}}/{{x}}.png?tk={}",
            token
        );
        ImageryProvider::new("天地图地形", url)
            .with_attribution("© 天地图")
            .with_level_range(0, 18)
    }

    /// 谷歌地图（卫星）
    pub fn google_satellite() -> ImageryProvider {
        ImageryProvider::new(
            "Google Satellite",
            "https://mt1.google.com/vt/lyrs=s&x={x}&y={y}&z={z}",
        )
        .with_subdomains(vec!["mt1".to_string(), "mt2".to_string(), "mt3".to_string()])
        .with_level_range(0, 20)
    }

    /// 谷歌地图（电子）
    pub fn google_maps() -> ImageryProvider {
        ImageryProvider::new(
            "Google Maps",
            "https://mt1.google.com/vt/lyrs=m&x={x}&y={y}&z={z}",
        )
        .with_subdomains(vec!["mt1".to_string(), "mt2".to_string(), "mt3".to_string()])
        .with_level_range(0, 20)
    }

    /// 必应地图
    pub fn bing() -> ImageryProvider {
        ImageryProvider::new(
            "Bing",
            "https://ecn.t0.tiles.virtualearth.net/tiles/a{quad}.png?g=1",
        )
        .with_level_range(0, 19)
    }

    /// 高德地图
    pub fn amap_satellite() -> ImageryProvider {
        ImageryProvider::new(
            "高德卫星",
            "https://webst0{s}.is.autonavi.com/appmaptile?style=6&x={x}&y={y}&z={z}",
        )
        .with_subdomains(vec!["1".to_string(), "2".to_string(), "3".to_string(), "4".to_string()])
        .with_attribution("© 高德地图")
        .with_level_range(0, 18)
    }

    /// 地形图
    pub fn terrain() -> ImageryProvider {
        ImageryProvider::new(
            "Terrain",
            "https://tile.opentopomap.org/{z}/{x}/{y}.png",
        )
        .with_attribution("© OpenTopoMap")
        .with_level_range(0, 17)
    }

    // ========== 新增预设 ==========

    /// Stamen Terrain - 地形图（带标签）
    pub fn stamen_terrain() -> ImageryProvider {
        ImageryProvider::new(
            "Stamen Terrain",
            "https://stamen-tiles.a.ssl.fastly.net/terrain/{z}/{x}/{y}.png",
        )
        .with_subdomains(vec!["a".to_string(), "b".to_string(), "c".to_string(), "d".to_string()])
        .with_attribution("© Stamen Design, OpenStreetMap contributors")
        .with_level_range(0, 18)
        .with_tile_discard_policy(TileDiscardPolicy::DiscardIfAlphaIsZero)
    }

    /// Stamen Terrain Background - 地形图（无标签）
    pub fn stamen_terrain_background() -> ImageryProvider {
        ImageryProvider::new(
            "Stamen Terrain Background",
            "https://stamen-tiles.a.ssl.fastly.net/terrain-background/{z}/{x}/{y}.png",
        )
        .with_subdomains(vec!["a".to_string(), "b".to_string(), "c".to_string(), "d".to_string()])
        .with_attribution("© Stamen Design, OpenStreetMap contributors")
        .with_level_range(0, 18)
        .with_tile_discard_policy(TileDiscardPolicy::DiscardIfAlphaIsZero)
    }

    /// Stamen Toner - 黑白城市地图
    pub fn stamen_toner() -> ImageryProvider {
        ImageryProvider::new(
            "Stamen Toner",
            "https://stamen-tiles.a.ssl.fastly.net/toner/{z}/{x}/{y}.png",
        )
        .with_subdomains(vec!["a".to_string(), "b".to_string(), "c".to_string(), "d".to_string()])
        .with_attribution("© Stamen Design, OpenStreetMap contributors")
        .with_level_range(0, 18)
        .with_tile_discard_policy(TileDiscardPolicy::DiscardIfAlphaIsZero)
    }

    /// Stamen Watercolor - 水彩风格地图
    pub fn stamen_watercolor() -> ImageryProvider {
        ImageryProvider::new(
            "Stamen Watercolor",
            "https://stamen-tiles.a.ssl.fastly.net/watercolor/{z}/{x}/{y}.jpg",
        )
        .with_subdomains(vec!["a".to_string(), "b".to_string(), "c".to_string(), "d".to_string()])
        .with_attribution("© Stamen Design, OpenStreetMap contributors")
        .with_level_range(0, 16)
        .with_tile_discard_policy(TileDiscardPolicy::DiscardIfAlphaIsZero)
    }

    /// ESRI World Imagery - ESRI 卫星影像
    pub fn esri_world_imagery() -> ImageryProvider {
        ImageryProvider::new(
            "ESRI World Imagery",
            "https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{z}/{y}/{x}",
        )
        .with_attribution("© ESRI")
        .with_level_range(0, 19)
    }

    /// ESRI World Street Map - ESRI 街道地图
    pub fn esri_world_street_map() -> ImageryProvider {
        ImageryProvider::new(
            "ESRI World Street Map",
            "https://server.arcgisonline.com/ArcGIS/rest/services/World_Street_Map/MapServer/tile/{z}/{y}/{x}",
        )
        .with_attribution("© ESRI")
        .with_level_range(0, 19)
    }

    /// ESRI World Topo Map - ESRI 地形图
    pub fn esri_world_topo_map() -> ImageryProvider {
        ImageryProvider::new(
            "ESRI World Topo Map",
            "https://server.arcgisonline.com/ArcGIS/rest/services/World_Topo_Map/MapServer/tile/{z}/{y}/{x}",
        )
        .with_attribution("© ESRI")
        .with_level_range(0, 19)
    }

    /// ESRI National Geographic - 国家地理风格
    pub fn esri_national_geographic() -> ImageryProvider {
        ImageryProvider::new(
            "ESRI National Geographic",
            "https://server.arcgisonline.com/ArcGIS/rest/services/NatGeo_World_Map/MapServer/tile/{z}/{y}/{x}",
        )
        .with_attribution("© ESRI")
        .with_level_range(0, 12)
    }

    /// CartoDB Positron - 简约浅色地图
    pub fn cartodb_positron() -> ImageryProvider {
        ImageryProvider::new(
            "CartoDB Positron",
            "https://a.basemaps.cartocdn.com/light_all/{z}/{x}/{y}.png",
        )
        .with_subdomains(vec!["a".to_string(), "b".to_string(), "c".to_string(), "d".to_string()])
        .with_attribution("© CartoDB, OpenStreetMap contributors")
        .with_level_range(0, 20)
        .with_tile_discard_policy(TileDiscardPolicy::DiscardIfAlphaIsZero)
    }

    /// CartoDB Dark Matter - 简约深色地图
    pub fn cartodb_dark_matter() -> ImageryProvider {
        ImageryProvider::new(
            "CartoDB Dark Matter",
            "https://a.basemaps.cartocdn.com/dark_all/{z}/{x}/{y}.png",
        )
        .with_subdomains(vec!["a".to_string(), "b".to_string(), "c".to_string(), "d".to_string()])
        .with_attribution("© CartoDB, OpenStreetMap contributors")
        .with_level_range(0, 20)
        .with_tile_discard_policy(TileDiscardPolicy::DiscardIfAlphaIsZero)
    }

    /// CartoDB Voyager - 明亮地图
    pub fn cartodb_voyager() -> ImageryProvider {
        ImageryProvider::new(
            "CartoDB Voyager",
            "https://a.basemaps.cartocdn.com/rastertiles/voyager/{z}/{x}/{y}.png",
        )
        .with_subdomains(vec!["a".to_string(), "b".to_string(), "c".to_string(), "d".to_string()])
        .with_attribution("© CartoDB, OpenStreetMap contributors")
        .with_level_range(0, 20)
        .with_tile_discard_policy(TileDiscardPolicy::DiscardIfAlphaIsZero)
    }

    /// OpenStreetMap DE - 德国镜像
    pub fn openstreetmap_de() -> ImageryProvider {
        ImageryProvider::new(
            "OpenStreetMap (DE)",
            "https://tile.openstreetmap.de/{z}/{x}/{y}.png",
        )
        .with_attribution("© OpenStreetMap contributors")
        .with_level_range(0, 18)
        .with_tile_discard_policy(TileDiscardPolicy::DiscardIfAlphaIsZero)
    }

    /// OpenStreetMap CH - 瑞士镜像
    pub fn openstreetmap_ch() -> ImageryProvider {
        ImageryProvider::new(
            "OpenStreetMap (CH)",
            "https://tile.osm.ch/{z}/{x}/{y}.png",
        )
        .with_tiling_scheme(TilingScheme::geographic())
        .with_attribution("© OpenStreetMap contributors")
        .with_level_range(0, 18)
        .with_tile_discard_policy(TileDiscardPolicy::DiscardIfAlphaIsZero)
    }

    /// 腾讯地图（卫星）
    pub fn tencent_satellite() -> ImageryProvider {
        ImageryProvider::new(
            "腾讯卫星",
            "https://p2.map.gtimg.com/sateTiles/{z}/{x32}/{y32}/{x}_{y}.jpg",
        )
        .with_attribution("© 腾讯地图")
        .with_level_range(0, 18)
    }

    /// 百度地图（卫星）
    pub fn baidu_satellite() -> ImageryProvider {
        ImageryProvider::new(
            "百度卫星",
            "https://maponline0.bdimg.com/tile/?qt=tile&x={x}&y={y}&z={z}&styles=pl&scaler=1",
        )
        .with_attribution("© 百度地图")
        .with_level_range(0, 18)
        .with_tiling_scheme(TilingScheme::geographic())
    }

    /// Mapbox Streets
    pub fn mapbox_streets() -> ImageryProvider {
        ImageryProvider::new(
            "Mapbox Streets",
            "https://api.mapbox.com/styles/v1/mapbox/streets-v12/tiles/{z}/{x}/{y}",
        )
        .with_attribution("© Mapbox, OpenStreetMap contributors")
        .with_level_range(0, 16)
    }

    /// Mapbox Satellite
    pub fn mapbox_satellite() -> ImageryProvider {
        ImageryProvider::new(
            "Mapbox Satellite",
            "https://api.mapbox.com/v4/mapbox.satellite/{z}/{x}/{y}.jpg?access_token=YOUR_TOKEN",
        )
        .with_attribution("© Mapbox")
        .with_level_range(0, 16)
    }

    /// NASA Blue Marble - NASA 蓝色弹珠
    pub fn nasa_blue_marble() -> ImageryProvider {
        ImageryProvider::new(
            "NASA Blue Marble",
            "https://tiles.earthdata.nasa.gov/wmts/epsg3857/best/BlueMarble_NextGeneration/default/{z}/{y}/{x}.jpg",
        )
        .with_attribution("© NASA")
        .with_level_range(0, 8)
    }

    /// NASA Earth at Night - 夜景图
    pub fn nasa_earth_night() -> ImageryProvider {
        ImageryProvider::new(
            "NASA Earth at Night",
            "https://tiles.earthdata.nasa.gov/wmts/epsg3857/best/VIIRS_CityLights_2012/default/{z}/{y}/{x}.jpg",
        )
        .with_attribution("© NASA")
        .with_level_range(0, 8)
    }

    /// 创建自定义影像提供商（使用构建器模式）
    pub fn custom(name: impl Into<String>, url_template: impl Into<String>) -> ImageryProvider {
        ImageryProvider::new(name, url_template)
    }
}

// ========== 单元测试 ==========

#[cfg(test)]
mod tests {
    use super::*;

    // ========== TilingScheme 测试 ==========

    #[test]
    fn test_tiling_scheme_web_mercator_default() {
        let scheme = TilingScheme::default();
        assert_eq!(scheme.scheme_type, TilingSchemeType::WebMercator);
        assert!(scheme.ellipsoid.is_some());
    }

    #[test]
    fn test_tiling_scheme_geographic() {
        let scheme = TilingScheme::geographic();
        assert_eq!(scheme.scheme_type, TilingSchemeType::Geographic);
    }

    #[test]
    fn test_tiling_scheme_tile_count() {
        let scheme = TilingScheme::web_mercator();
        assert_eq!(scheme.get_tile_count(0), 1);
        assert_eq!(scheme.get_tile_count(1), 2);
        assert_eq!(scheme.get_tile_count(2), 4);
        assert_eq!(scheme.get_tile_count(10), 1024);
    }

    #[test]
    fn test_position_to_tile_coords_web_mercator() {
        let scheme = TilingScheme::web_mercator();
        
        // 原点 (0, 0) 应该对应瓦片 (0, 0) at level 0
        let coord = scheme.position_to_tile_coords(0.0, 0.0, 0);
        assert_eq!(coord.x, 0);
        assert_eq!(coord.y, 0);
        
        // 经度 180 应该对应 x = 1 (在 level 0)
        let coord = scheme.position_to_tile_coords(180.0, 0.0, 0);
        assert_eq!(coord.x, 1);
    }

    #[test]
    fn test_position_to_tile_coords_geographic() {
        let scheme = TilingScheme::geographic();
        
        // 纬度 90 (北) 应该对应 y = 0
        let coord = scheme.position_to_tile_coords(0.0, 90.0, 0);
        assert_eq!(coord.y, 0);
        
        // 纬度 -90 (南) 应该对应 y = 1
        let coord = scheme.position_to_tile_coords(0.0, -90.0, 0);
        assert_eq!(coord.y, 1);
    }

    #[test]
    fn test_tile_coords_to_position_roundtrip() {
        let scheme = TilingScheme::web_mercator();
        
        // 测试往返转换
        for level in 0..5 {
            for x in 0..4 {
                for y in 0..4 {
                    let coord = TileCoord::new(x, y, level);
                    let (lon, lat) = scheme.tile_coords_to_position(&coord);
                    let coord2 = scheme.position_to_tile_coords(lon, lat, level);
                    assert_eq!(coord.x, coord2.x, "x mismatch at level {}", level);
                    assert_eq!(coord.y, coord2.y, "y mismatch at level {}", level);
                }
            }
        }
    }

    // ========== Rectangle 测试 ==========

    #[test]
    fn test_rectangle_web_mercator() {
        let rect = Rectangle::web_mercator();
        assert_eq!(rect.west, -std::f64::consts::PI);
        assert_eq!(rect.east, std::f64::consts::PI);
        assert_eq!(rect.south, -std::f64::consts::PI);
        assert_eq!(rect.north, std::f64::consts::PI);
    }

    #[test]
    fn test_rectangle_geographic() {
        let rect = Rectangle::geographic();
        assert_eq!(rect.west, -180.0);
        assert_eq!(rect.east, 180.0);
        assert_eq!(rect.south, -90.0);
        assert_eq!(rect.north, 90.0);
    }

    #[test]
    fn test_rectangle_contains() {
        let rect = Rectangle::geographic();
        assert!(rect.contains(0.0, 0.0));
        assert!(rect.contains(-180.0, 90.0));
        assert!(rect.contains(180.0, -90.0));
        assert!(!rect.contains(200.0, 0.0));
        assert!(!rect.contains(0.0, 100.0));
    }

    // ========== Credits 测试 ==========

    #[test]
    fn test_credits_empty() {
        let credits = Credits::new();
        assert!(credits.is_empty());
        assert_eq!(credits.len(), 0);
    }

    #[test]
    fn test_credits_add() {
        let mut credits = Credits::new();
        credits.add("Test Credit", Some("https://example.com"));
        assert!(!credits.is_empty());
        assert_eq!(credits.len(), 1);
        
        let item = &credits.credits[0];
        assert_eq!(item.text, "Test Credit");
        assert_eq!(item.link, Some("https://example.com".to_string()));
    }

    #[test]
    fn test_credits_extend() {
        let mut credits1 = Credits::new();
        credits1.add("Credit 1", None);
        
        let mut credits2 = Credits::new();
        credits2.add("Credit 2", None);
        credits2.add("Credit 1", None); // 重复
        
        credits1.extend(&credits2);
        assert_eq!(credits1.len(), 2); // 应该去重
    }

    #[test]
    fn test_credits_builder() {
        let credits = Credits::new()
            .with_credit("Credit 1", None)
            .with_credit("Credit 2", Some("https://example.com"));
        
        assert_eq!(credits.len(), 2);
    }

    // ========== TileDiscardPolicy 测试 ==========

    #[test]
    fn test_tile_discard_policy_default() {
        let policy = TileDiscardPolicy::default();
        assert_eq!(policy, TileDiscardPolicy::NeverDiscard);
    }

    #[test]
    fn test_tile_discard_policy_variants() {
        let _ = TileDiscardPolicy::NeverDiscard;
        let _ = TileDiscardPolicy::DiscardIfAlphaIsZero;
        let _ = TileDiscardPolicy::DiscardOnError(0.5);
    }

    // ========== ImageryError 测试 ==========

    #[test]
    fn test_imagery_error_display() {
        let err = ImageryError::Network("Connection timeout".to_string());
        assert!(err.to_string().contains("Network"));
        
        let err = ImageryError::Http(404, "Not Found".to_string());
        assert!(err.to_string().contains("404"));
        
        let err = ImageryError::TileNotFound;
        assert!(err.to_string().contains("404"));
        
        let err = ImageryError::OutOfLevelRange { level: 20, minimum: 0, maximum: 18 };
        assert!(err.to_string().contains("20"));
        assert!(err.to_string().contains("0"));
        assert!(err.to_string().contains("18"));
    }

    // ========== ImageryProvider 测试 ==========

    #[test]
    fn test_imagery_provider_default() {
        let provider = ImageryProvider::new("Test", "https://example.com/{z}/{x}/{y}.png");
        
        assert_eq!(provider.name(), "Test");
        assert_eq!(provider.url_template(), "https://example.com/{z}/{x}/{y}.png");
        assert_eq!(provider.minimum_level(), 0);
        assert_eq!(provider.maximum_level(), 19);
    }

    #[test]
    fn test_imagery_provider_builder() {
        let provider = ImageryProvider::new("Test", "https://example.com/{z}/{x}/{y}.png")
            .with_minimum_level(2)
            .with_maximum_level(15)
            .with_attribution("Test Attribution")
            .with_tile_discard_policy(TileDiscardPolicy::DiscardIfAlphaIsZero);
        
        assert_eq!(provider.minimum_level(), 2);
        assert_eq!(provider.maximum_level(), 15);
        assert_eq!(provider.tile_discard_policy(), &TileDiscardPolicy::DiscardIfAlphaIsZero);
    }

    #[test]
    fn test_imagery_provider_is_level_valid() {
        let provider = ImageryProvider::new("Test", "https://example.com/{z}/{x}/{y}.png")
            .with_level_range(2, 10);
        
        assert!(!provider.is_level_valid(0));
        assert!(!provider.is_level_valid(1));
        assert!(provider.is_level_valid(2));
        assert!(provider.is_level_valid(5));
        assert!(provider.is_level_valid(10));
        assert!(!provider.is_level_valid(11));
    }

    #[test]
    fn test_imagery_provider_get_tile_url() {
        let provider = ImageryProvider::new("Test", "https://example.com/{z}/{x}/{y}.png");
        
        let coord = TileCoord::new(5, 10, 3);
        let url = provider.get_tile_url(&coord);
        
        assert!(url.contains("/3/"));
        assert!(url.contains("/5/"));
        assert!(url.contains("/10/"));
    }

    #[test]
    fn test_imagery_provider_get_tile_url_with_subdomains() {
        let provider = ImageryProvider::new("Test", "https://{s}.example.com/{z}/{x}/{y}.png")
            .with_subdomains(vec!["a".to_string(), "b".to_string(), "c".to_string()]);
        
        let coord = TileCoord::new(0, 0, 0);
        let url = provider.get_tile_url(&coord);
        assert!(url.contains(".a."));
        
        let coord = TileCoord::new(5, 0, 0);
        let url = provider.get_tile_url(&coord);
        assert!(url.contains(".b."));
        
        let coord = TileCoord::new(10, 0, 0);
        let url = provider.get_tile_url(&coord);
        assert!(url.contains(".c."));
        
        let coord = TileCoord::new(15, 0, 0);
        let url = provider.get_tile_url(&coord);
        assert!(url.contains(".a."));
    }

    // ========== TileCache 测试 ==========

    #[test]
    fn test_tile_cache_basic() {
        let cache = TileCache::new(3, 1000);
        
        assert!(cache.is_empty());
        assert_eq!(cache.len(), 0);
        
        // 添加缓存
        let img = DynamicImage::new_rgba8(256, 256);
        let cached = CachedTile {
            image: img,
            has_alpha: false,
            credits: Credits::new(),
            size_bytes: 256 * 256 * 4,
            cached_at: Instant::now(),
        };
        
        let coord = TileCoord::new(0, 0, 0);
        cache.put(coord, cached);
        
        assert_eq!(cache.len(), 1);
        assert!(!cache.is_empty());
        assert!(cache.contains(&coord));
    }

    #[test]
    fn test_tile_cache_lru_eviction() {
        let cache = TileCache::new(2, 10000);
        
        // 添加 3 个瓦片（应该触发 LRU 驱逐）
        for i in 0..3 {
            let img = DynamicImage::new_rgba8(256, 256);
            let cached = CachedTile {
                image: img,
                has_alpha: false,
                credits: Credits::new(),
                size_bytes: 256 * 256 * 4,
                cached_at: Instant::now(),
            };
            cache.put(TileCoord::new(i, 0, 0), cached);
        }
        
        // 只应该有 2 个（最老的被驱逐）
        assert_eq!(cache.len(), 2);
    }

    // ========== PerformanceStats 测试 ==========

    #[test]
    fn test_performance_stats_basic() {
        let stats = PerformanceStats::new();
        
        assert_eq!(stats.total_requests.load(Ordering::Acquire), 0);
        assert_eq!(stats.success_rate(), 1.0);
        assert_eq!(stats.cache_hit_rate(), 0.0);
    }

    #[test]
    fn test_performance_stats_record() {
        let stats = PerformanceStats::new();
        
        let start = stats.record_request_start();
        stats.record_success(start, 1000);
        
        assert_eq!(stats.total_requests.load(Ordering::Acquire), 1);
        assert_eq!(stats.successful_requests.load(Ordering::Acquire), 1);
        assert_eq!(stats.success_rate(), 1.0);
    }

    #[test]
    fn test_performance_stats_cache() {
        let stats = PerformanceStats::new();
        
        stats.record_cache_hit();
        stats.record_cache_hit();
        stats.record_cache_miss();
        
        assert_eq!(stats.cache_hit_rate(), 2.0 / 3.0);
    }

    // ========== Presets 测试 ==========

    #[test]
    fn test_presets_openstreetmap() {
        let provider = presets::openstreetmap();
        assert_eq!(provider.name(), "OpenStreetMap");
        assert!(provider.url_template().contains("openstreetmap.org"));
        assert_eq!(provider.minimum_level(), 0);
        assert_eq!(provider.maximum_level(), 19);
    }

    #[test]
    fn test_presets_stamen_terrain() {
        let provider = presets::stamen_terrain();
        assert_eq!(provider.name(), "Stamen Terrain");
        assert!(provider.url_template().contains("stamen"));
    }

    #[test]
    fn test_presets_esri() {
        let provider = presets::esri_world_imagery();
        assert_eq!(provider.name(), "ESRI World Imagery");
        assert!(provider.url_template().contains("arcgisonline"));
    }

    #[test]
    fn test_presets_cartodb() {
        let provider = presets::cartodb_positron();
        assert_eq!(provider.name(), "CartoDB Positron");
        assert!(provider.url_template().contains("cartocdn.com"));
    }

    #[test]
    fn test_presets_nasa() {
        let provider = presets::nasa_blue_marble();
        assert_eq!(provider.name(), "NASA Blue Marble");
        assert!(provider.url_template().contains("earthdata.nasa.gov"));
    }

    #[test]
    fn test_presets_custom() {
        let provider = presets::custom("My Provider", "https://my-tiles.com/{z}/{x}/{y}.png");
        assert_eq!(provider.name(), "My Provider");
        assert_eq!(provider.url_template(), "https://my-tiles.com/{z}/{x}/{y}.png");
    }

    // ========== Ellipsoid 测试 ==========

    #[test]
    fn test_ellipsoid_wgs84() {
        let ellipsoid = Ellipsoid::wgs84();
        assert!((ellipsoid.semi_major_axis - 6378137.0).abs() < 1.0);
        assert!((ellipsoid.semi_minor_axis - 6356752.314245).abs() < 1.0);
    }

    // ========== ImageryError 类型测试 ==========

    #[test]
    fn test_imagery_error_trait_impls() {
        let err = ImageryError::Decode("Invalid image format".to_string());
        // 测试实现了 Error trait
        let _ = err.to_string();
    }

    #[test]
    fn test_imagery_error_tile_discard() {
        let err = ImageryError::TileDiscarded;
        let msg = err.to_string();
        assert!(msg.contains("discard"));
    }

    // ========== 坐标转换边界测试 ==========

    #[test]
    fn test_position_to_tile_coords_boundaries() {
        let scheme = TilingScheme::web_mercator();
        
        // 边界情况
        let coord = scheme.position_to_tile_coords(-180.0, 85.0, 10);
        assert!(coord.x >= 0);
        assert!(coord.y >= 0);
        
        let coord = scheme.position_to_tile_coords(180.0, -85.0, 10);
        assert!(coord.x >= 0);
        assert!(coord.y >= 0);
    }
}