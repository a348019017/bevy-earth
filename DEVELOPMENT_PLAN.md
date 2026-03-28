# BevyEarth - 基于 Rust Bevy 的 3D 地球引擎开发计划

## 项目概述

目标：用 Rust + Bevy 实现一个类似 Cesium 的三维地球引擎

## 1. Cesium 核心架构分析

### 1.1 核心模块

```
Cesium 核心模块：
├── Core/
│   ├── Cartesian/           # 笛卡尔坐标系统
│   ├── Cartographic/        # 地理坐标系统 (经纬度)
│   ├── Matrix/              # 矩阵变换
│   ├── Quaternion/          # 四元数
│   ├── JulianDate/          # 时间系统
│   └── BoundingVolume/      # 包围盒
│
├── Scene/
│   ├── Globe/              # 地球球体渲染
│   ├── Terrain/            # 地形系统
│   ├── Camera/             # 相机控制
│   ├── Picking/            # 拾取/交互
│   └── Sun/                # 太阳光照
│
├── Renderer/
│   ├── WebGL/              # WebGL 渲染
│   ├── State/              # 渲染状态
│   └── Shader/             # GLSL Shader
│
├── DataProviders/
│   ├── ImageryProvider/    # 影像/瓦片加载
│   ├── TerrainProvider/   # 地形数据
│   └── TilesetProvider/    # 3D Tiles
│
├── Entities/
│   ├── Entity/             # 实体（点/线/面/模型）
│   ├── Billboard/          # 广告牌（图标）
│   ├── Label/              # 标签
│   ├── Model/              # 3D 模型
│   └── Polyline/           # 线条
│
└── Widgets/
    ├── Timeline/           # 时间轴
    ├── Animation/          # 动画控件
    └── InfoBox/            # 信息框
```

### 1.2 关键技术点

| 功能 | Cesium 实现 |
|------|-------------|
| 球体渲染 | GPU 渲染球体网格 + 纹理映射 |
| 地图瓦片 | XYZ 瓦片加载 + LOD (Level of Detail) |
| 地形 | 高度图纹理 + 法线计算 |
| 坐标转换 | WGS84 ↔ 笛卡尔 ↔ 屏幕 |
| 大气层 | Rayleigh/Mie 散射 Shader |
| 拾取 | GPU 拾取 + Ray Casting |
| 时间系统 | 儒略日 + 动画插值 |

---

## 2. 技术选型

### 2.1 渲染引擎

| 技术 | 选择 | 原因 |
|------|------|------|
| 基础框架 | Bevy 0.13+ | Rust 最成熟的 ECS 游戏引擎 |
| GPU 渲染 | WGPU | 跨平台（桌面/Web/移动） |
| 数学库 | glam | Rust 高性能数学库 |

### 2.2 项目结构

```
bevy-earth/
├── Cargo.toml
├── src/
│   ├── lib.rs              # 入口
│   │
│   ├── core/               # 核心数学/坐标
│   │   ├── mod.rs
│   │   ├── coordinate.rs   # 坐标系统
│   │   ├── transform.rs   # 坐标转换
│   │   ├── ellipsoid.rs    # 椭球体
│   │   └── time.rs         # 时间系统
│   │
│   ├── globe/              # 地球渲染
│   │   ├── mod.rs
│   │   ├── sphere.rs       # 球体网格
│   │   ├── material.rs     # 材质/纹理
│   │   ├── atmosphere.rs   # 大气层
│   │   └── terrain.rs      # 地形系统
│   │
│   ├── tiles/              # 瓦片系统
│   │   ├── mod.rs
│   │   ├── tile.rs         # 瓦片定义
│   │   ├── tile_coverage.rs # 可见性判断
│   │   ├── tile_loader.rs  # 异步加载
│   │   └── imagery.rs      # 影像瓦片
│   │
│   ├── camera/             # 相机系统
│   │   ├── mod.rs
│   │   ├── controller.rs   # 相机控制
│   │   └── view.rs         # 视锥剔除
│   │
│   ├── entities/           # 实体系统
│   │   ├── mod.rs
│   │   ├── entity.rs       # 实体定义
│   │   ├── point.rs        # 点
│   │   ├── billboard.rs    # 广告牌
│   │   ├── label.rs        # 标签
│   │   └── model.rs        # 3D 模型
│   │
│   ├── picking/            # 拾取系统
│   │   ├── mod.rs
│   │   └── ray.rs          # 射线检测
│   │
│   └── io/                 # 数据加载
│       ├── mod.rs
│       ├── http.rs         # HTTP 客户端
│       └── cache.rs        # 缓存管理
│
├── examples/               # 示例
│   └── basic_globe.rs
│
└── tests/                  # 测试
```

---

## 3. 开发阶段规划

### Phase 1: 基础架构（Week 1-2）
- [x] 项目初始化
- [ ] 核心坐标系统实现
- [ ] 基础球体渲染
- [ ] 相机控制

### Phase 2: 瓦片系统（Week 3-4）
- [ ] XYZ 瓦片加载
- [ ] LOD 细节层次
- [ ] 瓦片缓存
- [ ] 影像叠加

### Phase 3: 地形系统（Week 5-6）
- [ ] 高度图加载
- [ ] 法线计算
- [ ] 地形缩放

### Phase 4: 大气层效果（Week 7）
- [ ] 大气层 Shader
- [ ] 星空背景
- [ ] 光照效果

### Phase 5: 实体系统（Week 8-9）
- [ ] 点/线/面实体
- [ ] 3D 模型加载
- [ ] 标签系统

### Phase 6: 交互系统（Week 10）
- [ ] 拾取/点击
- [ ] 鼠标交互
- [ ] 框选

### Phase 7: Web 部署（Week 11-12）
- [ ] WASM 编译
- [ ] Web 适配

---

## 4. 关键技术实现思路

### 4.1 坐标系统

```rust
// WGS84 椭球体参数
pub struct WGS84 {
    pub semi_major_axis: f64 = 6378137.0,        // 长半轴
    pub semi_minor_axis: f64 = 6356752.314245,  // 短半轴
    pub flattening: f64 = 1.0 / 298.257223563,  // 扁率
}

// 经纬度 (弧度) <-> 笛卡尔坐标
pub fn geodetic_to_cartesian(lat: f64, lon: f64, alt: f64) -> Vec3
pub fn cartesian_to_geodetic(pos: Vec3) -> (f64, f64, f64)
```

### 4.2 球体渲染

```rust
// 使用 Icosahedron 细分生成球体网格
// UV 坐标映射到 Web Mercator 投影
// LOD 根据相机距离动态调整细节
```

### 4.3 瓦片加载

```rust
// 瓦片 URL 模板
// https://tile.openstreetmap.org/{z}/{x}/{y}.png

// 异步加载流程
// 1. 根据相机位置计算需要加载的瓦片
// 2. 检测瓦片是否在缓存中
// 3. 发起 HTTP 请求
// 4. 解码图片 -> 上传 GPU
// 5. 渲染
```

### 4.4 大气层 Shader

```rust
// 使用 Rayleigh 和 Mie 散射
// 计算视线与大气层的交点
// 根据散射方程计算颜色
```

---

## 5. 里程碑

| 阶段 | 目标 | 预计时间 |
|------|------|----------|
| M1 | 基础球体 + 相机控制 | Week 2 |
| M2 | 瓦片加载 + 纹理映射 | Week 4 |
| M3 | 地形高度图 | Week 6 |
| M4 | 大气层效果 | Week 7 |
| M5 | 实体系统 | Week 9 |
| M6 | Web 部署 | Week 12 |

---

## 6. 研究进展（持续更新）

### 2026-03-27 第一次迭代

#### 已完成
- [x] 开发计划文档 (DEVELOPMENT_PLAN.md)
- [x] 项目基础结构 (Cargo.toml)
- [x] 核心坐标系统：
  - [x] 椭球体模块 - WGS84 参数和坐标转换
  - [x] 坐标定义 - Cartographic, Ray, Frustum
  - [x] 坐标变换 - 视图/投影矩阵
  - [x] 时间系统 - 儒略日

- [x] 地球渲染模块：
  - [x] 球体网格生成 - Icosahedron 细分
  - [x] 材质系统 - 纹理/大气参数
  - [x] 大气层 Shader - Rayleigh/Mie 散射

- [x] 瓦片系统：
  - [x] 瓦片定义 - XYZ 坐标和覆盖范围
  - [x] 瓦片加载器 - 异步加载和缓存
  - [x] 影像瓦片 - OSM/天地图等数据源

- [x] 相机系统 (camera/mod.rs)
- [x] 实体系统 (entities/)

#### 待实现
- [ ] 渲染系统与 Bevy 集成
- [ ] 地形系统（高度图）
- [ ] 拾取系统
- [ ] 框选系统
- [ ] Web/WASM 部署

#### 关键技术决策

| 决策 | 选择 | 理由 |
|------|------|------|
| 坐标系 | WGS84 | 与 Cesium 兼容 |
| 球体生成 | Icosahedron 细分 | UV 展开方便 |
| 瓦片缓存 | LRU + 内存 | 简单高效 |
| 异步加载 | tokio | 跨平台 |

---

## 7. 参考资源

- Cesium 源码: https://github.com/CesiumGS/cesium
- Cesium 文档: https://cesium.com/docs/
- Bevy 文档: https://bevyengine.org/
- WGPU: https://wgpu.rs/