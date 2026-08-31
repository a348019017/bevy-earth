//! IO 模块 - 提供 HTTP 客户端和缓存管理功能
//!
//! 本模块封装了常用的 I/O 操作，为瓦片加载和地形系统提供支持

use reqwest::{Client, ClientBuilder, Response};
use std::time::Duration;
use crate::error::{EarthError, EarthResult};

/// HTTP 客户端模块
pub mod http {
    use super::*;
    
    /// 配置化的 HTTP 客户端
    /// 
    /// 提供重试、超时等功能的 HTTP 客户端封装
    pub struct HttpClient {
        client: Client,
        max_retries: u32,
        retry_delay: Duration,
    }
    
    impl HttpClient {
        /// 创建新的 HTTP 客户端
        /// 
        /// # Arguments
        /// * `timeout` - 请求超时时间
        /// * `max_retries` - 最大重试次数
        /// * `retry_delay` - 重试间隔
        pub fn new(
            timeout: Duration,
            max_retries: u32,
            retry_delay: Duration,
        ) -> EarthResult<Self> {
            let client = ClientBuilder::new()
                .timeout(timeout)
                .build()
                .map_err(|e| EarthError::Network(e))?;
            
            Ok(Self {
                client,
                max_retries,
                retry_delay,
            })
        }
        
        /// 创建默认配置的 HTTP 客户端
        /// 
        /// 默认配置：
        /// - 超时：30 秒
        /// - 最大重试：3 次
        /// - 重试间隔：1 秒
        pub fn default() -> EarthResult<Self> {
            Self::new(
                Duration::from_secs(30),
                3,
                Duration::from_secs(1),
            )
        }
        
        /// 发送 GET 请求（带重试机制）
        /// 
        /// # Arguments
        /// * `url` - 请求 URL
        /// 
        /// # Returns
        /// 返回 Response 或 EarthError
        /// 
        /// # 重试策略
        /// - 网络错误：重试
        /// - 超时：重试
        /// - 4xx 错误：不重试
        /// - 5xx 错误：重试
        pub async fn get_with_retry(&self, url: &str) -> EarthResult<Response> {
            let mut last_error = None;
            
            for attempt in 0..=self.max_retries {
                match self.client.get(url).send().await {
                    Ok(response) => {
                        // 检查状态码
                        let status = response.status();
                        if status.is_success() {
                            return Ok(response);
                        } else if status.is_client_error() {
                            // 4xx 错误不重试
                            return Err(EarthError::Network(
                                reqwest::Error::from(
                                    std::io::Error::new(
                                        std::io::ErrorKind::Other,
                                        format!("HTTP {}", status),
                                    )
                                )
                            ));
                        } else {
                            // 5xx 错误，记录错误并可能重试
                            last_error = Some(EarthError::Network(
                                reqwest::Error::from(
                                    std::io::Error::new(
                                        std::io::ErrorKind::Other,
                                        format!("HTTP {}", status),
                                    )
                                )
                            ));
                        }
                    }
                    Err(e) => {
                        // 网络错误或超时，记录错误并可能重试
                        last_error = Some(EarthError::Network(e));
                    }
                }
                
                // 如果不是最后一次尝试，等待后重试
                if attempt < self.max_retries {
                    log::warn!(
                        "Request to {} failed (attempt {}/{}), retrying in {:?}...",
                        url,
                        attempt + 1,
                        self.max_retries + 1,
                        self.retry_delay
                    );
                    tokio::time::sleep(self.retry_delay).await;
                }
            }
            
            // 所有重试都失败了
            Err(last_error.unwrap_or_else(|| {
                EarthError::Network(
                    std::io::Error::new(
                        std::io::ErrorKind::Other,
                        "Unknown error after all retries",
                    ).into()
                )
            }))
        }
        
        /// 发送简单的 GET 请求（无重试）
        pub async fn get(&self, url: &str) -> EarthResult<Response> {
            self.client
                .get(url)
                .send()
                .await
                .map_err(|e| EarthError::Network(e))
        }
        
        /// 获取底层 reqwest Client
        pub fn client(&self) -> &Client {
            &self.client
        }
    }
}

/// 缓存管理模块
pub mod cache {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    
    /// 缓存条目
    #[derive(Debug, Clone)]
    pub struct CacheEntry<T> {
        pub value: T,
        pub expires_at: Option<Instant>,
        pub last_accessed: Instant,
    }
    
    /// 线程安全的 LRU 缓存
    pub struct Cache<K, V> {
        entries: Arc<Mutex<HashMap<K, CacheEntry<V>>>>,
        max_size: usize,
        default_ttl: Option<Duration>,
    }
    
    impl<K: Eq + std::hash::Hash + Clone, V: Clone> Cache<K, V> {
        /// 创建新的缓存
        pub fn new(max_size: usize, default_ttl: Option<Duration>) -> Self {
            Self {
                entries: Arc::new(Mutex::new(HashMap::with_capacity(max_size / 2))),
                max_size,
                default_ttl,
            }
        }
        
        /// 创建带初始容量的缓存
        pub fn with_capacity(initial_capacity: usize, max_size: usize, default_ttl: Option<Duration>) -> Self {
            Self {
                entries: Arc::new(Mutex::new(HashMap::with_capacity(initial_capacity))),
                max_size,
                default_ttl,
            }
        }
        
        /// 获取缓存值
        pub fn get(&self, key: &K) -> Option<V> {
            let mut entries = self.entries.lock()
                .map_err(|e| {
                    log::error!("Failed to lock cache entries: {}", e);
                })
                .ok()?;
            
            if let Some(entry) = entries.get_mut(key) {
                // 检查是否过期
                if let Some(expires_at) = entry.expires_at {
                    if Instant::now() > expires_at {
                        entries.remove(key);
                        return None;
                    }
                }
                
                // 更新最后访问时间
                entry.last_accessed = Instant::now();
                Some(entry.value.clone())
            } else {
                None
            }
        }
        
        /// 放入缓存
        pub fn put(&self, key: K, value: V, ttl: Option<Duration>) {
            let mut entries = self.entries.lock()
                .unwrap_or_else(|e| {
                    log::error!("Failed to lock cache entries: {}", e);
                    // 返回一个虚拟的 MutexGuard 是不可能的，这里只是日志记录
                    // 实际使用中应该返回 Result
                    panic!("Cache lock poisoned");
                });
            
            // 如果缓存已满，移除最久未使用的条目
            if entries.len() >= self.max_size && !entries.contains_key(&key) {
                if let Some(oldest_key) = entries
                    .iter()
                    .min_by_key(|(_, entry)| entry.last_accessed)
                    .map(|(k, _)| k.clone())
                {
                    entries.remove(&oldest_key);
                }
            }
            
            let now = Instant::now();
            let entry = CacheEntry {
                value,
                expires_at: ttl.or(self.default_ttl).map(|d| now + d),
                last_accessed: now,
            };
            
            entries.insert(key, entry);
        }
        
        /// 从缓存中移除
        pub fn remove(&self, key: &K) -> Option<V> {
            self.entries.lock()
                .ok()?
                .remove(key)
                .map(|entry| entry.value)
        }
        
        /// 清除所有缓存
        pub fn clear(&self) {
            if let Ok(mut entries) = self.entries.lock() {
                entries.clear();
            }
        }
        
        /// 获取缓存大小
        pub fn len(&self) -> usize {
            self.entries.lock()
                .map(|e| e.len())
                .unwrap_or(0)
        }
        
        /// 检查缓存是否为空
        pub fn is_empty(&self) -> bool {
            self.len() == 0
        }
    }
    
    impl<K: Eq + std::hash::Hash + Clone, V: Clone> Default for Cache<K, V> {
        fn default() -> Self {
            Self::new(1000, Some(Duration::from_secs(3600)))
        }
    }
}

// 重新导出常用类型
pub use http::HttpClient;
pub use cache::Cache;