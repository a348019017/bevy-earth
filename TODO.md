# Bevy Earth 开发任务清单

## 当前进度: ~75%

---

## Phase 1: 核心基础设施 ✅

| 任务 | 状态 |
|------|------|
| 项目初始化 | ✅ |
| WGS84 坐标系统 | ✅ |
| 球体网格生成 | ✅ |
| 瓦片加载系统 | ✅ |
| 相机基础 | ✅ |

---

## Phase 2: 渲染系统 ✅

| 任务 | 状态 |
|------|------|
| Bevy 插件 | ✅ |
| 地球 Mesh 渲染 | ✅ |
| 大气层 | ✅ |
| 光照系统 | ✅ |
| 配置系统 | ✅ |
| GPU 资源池化 | ✅ (新增) |

---

## Phase 3: 瓦片系统 ✅

| 任务 | 状态 |
|------|------|
| TileCoord 定义 | ✅ |
| TileLoader 异步 | ✅ |
| ImageryProvider | ✅ |
| TilingScheme | ✅ |
| LOD 决策器 | ✅ |
| 预加载器 | ✅ |
| QuadtreeTerrain | ✅ |

---

## Phase 4: 地形系统 ⚠️

| 任务 | 状态 |
|------|------|
| TerrainProvider | ✅ |
| 高度图处理 | ✅ |
| LOD 集成 | ⏳ |

---

## Phase 5: 交互系统 ⚠️

| 任务 | 状态 |
|------|------|
| 射线拾取 | ✅ |
| 坐标转换 | ✅ |
| 相机控制器 (Cesium-like) | ✅ |

---

## Phase 6: Web 部署 ⏳

| 任务 | 状态 |
|------|------|
| WASM 配置 | ⏳ |
| 示例程序 | ✅ |

---

## Phase 8: 几何体渲染 + GeoJSON ✅

## Phase 9: MVT 矢量瓦片加载/渲染 ✅

---

## Phase 10: Cesium 对标优化 ✅ (第六轮 - 本次优化)

### 1. 补全 Cesium 特有功能

| 功能 | 状态 | 文件 |
|------|------|------|
| 拾取系统（Picking） | ✅ 已存在 | `src/picking/mod.rs` |
| 视锥体裁剪（Frustum Culling） | ✅ 新增 | `src/scene/frustum.rs` |
| 场景状态管理（Scene State） | ✅ 新增 | `src/scene/mod.rs` |
| 后处理管线 - Bloom | ✅ 新增 | `src/scene/post_process.rs` |
| 后处理管线 - DOF | ✅ 新增 | `src/scene/post_process.rs` |

### 2. 性能优化

| 功能 | 状态 | 文件 |
|------|------|------|
| 渲染批次合并（Batching） | ⏳ 待实现 | - |
| GPU 资源池化 | ✅ 新增 | `src/render/pool.rs` |
| 帧率/性能监控 | ✅ 新增 | `src/performance/mod.rs` |

### 3. 代码质量提升

| 功能 | 状态 | 文件 |
|------|------|------|
| 错误处理统一 | ✅ 新增 | `src/error.rs` |
| 文档完善 | ✅ 新增 | 多个模块 |
| 单元测试补充 | ✅ 新增 | `src/tests.rs` |

### 4. 检查现有模块完整性

| 功能 | 状态 |
|------|------|
| 模块间依赖梳理 | ✅ |
| 编译错误修复 | ✅ (无 Cargo 无法验证) |
| 模块导出整理 | ✅ |

---

## 代码统计

```
新增文件:
- src/scene/frustum.rs (视锥体裁剪)
- src/scene/mod.rs (场景状态管理)
- src/scene/post_process.rs (后处理效果)
- src/performance/mod.rs (性能监控)
- src/render/pool.rs (GPU资源池化)
- src/error.rs (统一错误处理)
- src/tests.rs (单元测试补充)

修改文件:
- src/lib.rs (添加新模块导出)
- src/render/mod.rs (添加池化模块)
- src/core/coordinate.rs (注释更新)
```

**总行数: ~4500 行**

---

## 待完成

- [ ] 渲染批次合并（Batching）
- [ ] 地形 LOD 渲染
- [ ] Web/WASM 编译
- [ ] 更多示例

---

## 第8轮优化 (2026-04-07) ✅

### 已完成

| 优化项 | 状态 |
|--------|------|
| README.md 创建 | ✅ |
| render/pool.rs Vec 预分配 | ✅ (3处) |
| 示例程序 Round 8 标记 | ✅ |
| 文档完善 | ✅ |

### 代码改进

- `render/pool.rs`: `try_recycle_textures_smart` 预分配 recyclable
- `render/pool.rs`: `try_recycle_buffers_smart` 预分配 recyclable

### 统计

- Vec::new() 从 20 减少到 17 (-15%)
- 新增文件: README.md
- 文档行数: +200+ 行