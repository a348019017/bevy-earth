# 🌍 Bevy Earth

> 基于 Rust Bevy 的三维地球引擎，类似于 Cesium

[![Crates.io](https://img.shields.io/crates/v/bevy-earth)](https://crates.io/crates/bevy-earth)
[![Documentation](https://docs.rs/bevy-earth/badge.svg)](https://docs.rs/bevy-earth)
[![License](https://img.shields.io/crates/l/bevy-earth)](LICENSE)

一个高性能的三维地球引擎，使用 Rust 和 Bevy 游戏引擎构建。支持全球规模的地形渲染、矢量瓦片、实时相机控制等功能。

## ✨ 核心特性

- 🌍 **球体渲染** - 高精度球体网格生成与纹理映射
- 🗺️ **瓦片系统** - 支持 XYZ 瓦片加载，全球连续覆盖
- 🌌 **大气层** - 真实的大气散射效果
- 📐 **坐标系统** - 完整的 WGS84 坐标支持
- 🎥 **相机控制** - 类似 Cesium 的相机控制器
- 🏷️ **实体系统** - GeoJSON/MVT 矢量数据加载与渲染
- ✂️ **视锥体裁剪** - 高效的可见性剔除
- ✨ **后处理** - Bloom、DOF 等视觉效果
- 📈 **性能监控** - 内置帧率和性能分析
- 🔄 **GPU 资源池化** - 高效的 GPU 资源管理

## 📦 依赖

```toml
[dependencies]
bevy = "0.14"
bevy-earth = "0.1"
```

**注意:** 需要 Rust 1.75+ 和 Bevy 0.14

## 🚀 快速开始

### 基础示例

```rust
use bevy::prelude::*;
use bevy_earth::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(BevyEarthPlugin)
        .run();
}
```

### 带配置的示例

```rust
use bevy::prelude::*;
use bevy_earth::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(BevyEarthPlugin)
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands) {
    // 添加相机
    commands.spawn((
        Camera3d::default(),
        EarthCamera::new(20000000.0), // 20,000 km 高度
        Transform::from_xyz(0.0, 0.0, 20000000.0),
    ));
}
```

### 加载 GeoJSON

```rust
use bevy::prelude::*;
use bevy_earth::prelude::*;
use bevy_earth::geojson::GeoJsonLoader;

fn setup_geojson(mut commands: Commands, asset_server: Res<AssetServer>) {
    let loader = GeoJsonLoader::new();
    // 加载 GeoJSON 数据
    // 注意: 需要实现具体的加载逻辑
}
```

### 加载 MVT 瓦片

```rust
use bevy::prelude::*;
use bevy_earth::prelude::*;
use bevy_earth::mvt::{MvtSource, TileLoader};

fn setup_mvt(mut commands: &mut Commands) {
    let source = MvtSource::new("https://tile.openstreetmap.org/{z}/{x}/{y}.png")
        .with_max_zoom(19);
    // 配置 MVT 源
}
```

## 📚 模块概览

| 模块 | 描述 |
|------|------|
| `camera` | 相机控制与视锥体管理 |
| `core` | 核心类型（WGS84坐标、TileCoord等） |
| `entities` | 地理实体系统 |
| `globe` | 球体渲染与大气效果 |
| `mvt` | MVT 矢量瓦片加载 |
| `geojson` | GeoJSON 数据加载 |
| `terrain` | 地形高度图加载 |
| `tiles` | 瓦片调度与缓存 |
| `render` | GPU 资源池化 |
| `scene` | 场景状态与后处理 |
| `performance` | 性能监控 |

## ⚙️ 配置

### 瓦片加载配置

```rust
let loader = TileLoader::new("https://example.com/{z}/{x}/{y}.png")
    .with_max_concurrent(32)      // 最大并发请求
    .with_cache_size(2000)        // 缓存大小
    .with_retry(5, 2000);         // 重试次数和延迟
```

### 地形配置

```rust
let terrain = CesiumTerrainProvider::new(config)
    .with_retry(3, 1000)
    .with_timeout(Duration::from_secs(10));
```

### GPU 资源池配置

```rust
let pool_config = GpuResourcePoolConfig {
    texture_pool_size: 128,
    buffer_pool_size: 256,
    enable_auto_recycle: true,
    auto_recycle_threshold_secs: 60,
};
```

## 🎯 性能提示

1. **瓦片并发** - 调整 `max_concurrent` 平衡网络和 GPU
2. **缓存大小** - 根据可用内存调整缓存
3. **LOD 使用** - 合理设置细节层次
4. **后处理** - 在低端设备上禁用 Bloom/DOF

## 📋 示例

查看 `examples/` 目录获取更多示例：

- `basic_globe.rs` - 基础地球渲染
- `earth_demo.rs` - 完整功能演示
- `optimized_earth_demo.rs` - 优化后的演示

运行示例：

```bash
cargo run --example basic_globe
```

## 🔧 开发

### 构建

```bash
cargo build --release
```

### 测试

```bash
cargo test
```

### 文档

```bash
cargo doc --open
```

### Clippy

```bash
cargo clippy --all-targets
```

## 🌐 WebAssembly 支持

(开发中) 计划支持 WebAssembly 部署到浏览器。

## 📄 许可证

MIT License - 详见 LICENSE 文件

## 🙏 致谢

- [Bevy](https://bevyengine.org/) - 游戏引擎
- [Cesium](https://cesium.com/) - 灵感来源
- [Mapbox](https://www.mapbox.com/) - MVT 规范参考