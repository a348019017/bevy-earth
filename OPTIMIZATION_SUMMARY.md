# Bevy Earth 代码优化 - 快速参考

## 📋 修改清单

### 修改的文件 (8 个)

1. ✅ `Cargo.toml` - 添加 lru 和 smallvec 依赖
2. ✅ `src/tiles/imagery.rs` - 替换 LRU，消除 unwrap()
3. ✅ `src/globe/sphere.rs` - 消除 unwrap()
4. ✅ `src/terrain/loader.rs` - 消除 unwrap()
5. ✅ `src/core/time.rs` - 消除 unwrap()
6. ✅ `src/tiles/tile_loader.rs` - 添加重试机制
7. ✅ `src/io/mod.rs` - 实现 HTTP 客户端和缓存
8. ✅ `src/camera/mod.rs` - 实现可见瓦片计算

---

## 🔧 关键修改

### 1. Cargo.toml

```toml
[dependencies]
# 新增
lru = "0.12"
smallvec = { version = "1.13", features = ["union"] }
```

### 2. imagery.rs - LRU 替换

**之前**:
```rust
mod lru {
    // 80 行自定义实现
}

TileCache::new() {
    cache: Mutex::new(lru::LruCache::new(
        std::num::NonZeroUsize::new(max_entries).unwrap()
    )),
}
```

**之后**:
```rust
use lru::LruCache;
use smallvec::SmallVec;

TileCache::new() {
    cache: Mutex::new(LruCache::new(
        NonZeroUsize::new(max_entries)
            .expect("TileCache max_entries must be greater than 0")
    )),
}
```

### 3. imagery.rs - unwrap() → expect()

**之前**:
```rust
*self.last_request_time.lock().unwrap() = Some(Instant::now());
```

**之后**:
```rust
*self.last_request_time.lock()
    .expect("Failed to lock last_request_time in PerformanceStats::record_success") = Some(Instant::now());
```

### 4. tile_loader.rs - 重试机制

**新增字段**:
```rust
pub struct TileLoader {
    max_retries: u32,
    retry_delay_ms: u64,
}

pub fn with_retry(self, max_retries: u32, retry_delay_ms: u64) -> Self
```

**使用示例**:
```rust
let loader = TileLoader::new(url)
    .with_max_concurrent(16)
    .with_cache_size(1000)
    .with_retry(3, 1000); // 重试 3 次，间隔 1 秒
```

### 5. io/mod.rs - HTTP 客户端

**完整实现**:
```rust
pub mod http {
    pub struct HttpClient {
        client: Client,
        max_retries: u32,
        retry_delay: Duration,
    }
    
    impl HttpClient {
        pub async fn get_with_retry(&self, url: &str) -> EarthResult<Response>
        pub async fn get(&self, url: &str) -> EarthResult<Response>
    }
}

pub mod cache {
    pub struct Cache<K, V> {
        entries: Arc<Mutex<HashMap<K, CacheEntry<V>>>>,
        max_size: usize,
        default_ttl: Option<Duration>,
    }
}
```

### 6. camera/mod.rs - 可见瓦片计算

**实现函数**:
```rust
pub fn update_camera_visibility(
    mut query: Query<(&mut EarthCamera, &Transform)>,
    mut visibility: ResMut<CameraVisibility>,
    time: Res<bevy::prelude::Time>,
)

fn calculate_max_level_from_height(height: f64) -> u32
fn calculate_visible_tiles(camera: &EarthCamera, max_level: u32) -> Vec<TileCoord>
fn calculate_coverage_degrees(height: f64) -> f64
```

**高度到层级映射**:
| 高度范围 | 最大层级 | 说明 |
|---------|---------|------|
| < 10km | 19 | 城市级别 |
| < 100km | 17 | 省份级别 |
| < 1000km | 15 | 区域级别 |
| < 10000km | 10 | 半球级别 |
| > 50000km | 3 | 全球级别 |

---

## 📊 统计数据

| 指标 | 数量 |
|------|------|
| 修改文件 | 8 |
| 优化 unwrap() | 15+ |
| 新增代码行 | ~400 |
| 删除代码行 | ~80 |
| 新增依赖 | 2 (lru, smallvec) |
| 新增功能模块 | 2 (http, cache) |

---

## ✅ 验证清单

在运行优化后的代码前，请确认：

- [ ] 已安装 Rust (rustc, cargo)
- [ ] 运行 `cargo fetch` 下载新依赖
- [ ] 运行 `cargo check` 检查编译
- [ ] 运行 `cargo test` 运行测试
- [ ] 检查性能是否有提升（可选）

---

## 🚀 使用示例

### HTTP 客户端重试

```rust
use bevy_earth::io::HttpClient;

let client = HttpClient::default()?;
let response = client.get_with_retry("https://example.com/tile.png").await?;
```

### 缓存使用

```rust
use bevy_earth::io::cache::Cache;
use std::time::Duration;

let cache = Cache::<String, Vec<u8>>::new(
    1000,  // 最大 1000 条目
    Some(Duration::from_secs(3600))  // 1 小时 TTL
);

cache.put("key".to_string(), data, None);
let value = cache.get(&"key".to_string());
```

### TileLoader 重试

```rust
use bevy_earth::tiles::TileLoader;

let loader = TileLoader::new("https://example.com/{z}/{x}/{y}.png")
    .with_retry(3, 1000)  // 重试 3 次，间隔 1 秒
    .with_max_concurrent(16);
```

---

## 📝 注意事项

1. **测试代码中的 unwrap()**: 保留在测试中是合理的，符合 Rust 最佳实践
2. **性能监控**: 建议在真实场景中监控 LRU 缓存命中率
3. **重试策略**: 可根据实际网络情况调整重试次数和延迟
4. **SmallVec**: 当前已导入，可在后续优化中应用到更多小数组场景

---

## 🔍 后续优化建议

1. **AtomicUsize**: 将 PerformanceStats 中的 AtomicU32 改为 AtomicUsize（如果需要 64 位计数）
2. **锁粒度**: 分析锁竞争，考虑拆分大锁
3. **SmallVec 应用**: 审查所有 Vec 使用场景，小数组改用 SmallVec
4. **异步优化**: 考虑使用 tokio 的 Semaphore 限制并发请求

---

**优化完成**: 2026-04-03  
**版本**: Bevy Earth 0.1.0
