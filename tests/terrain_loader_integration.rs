//! TerrainLoader 集成测试
//!
//! 测试地形加载器的核心功能，包括：
//! - 优先级计算
//! - 预加载策略
//! - 加载状态追踪
//! - 并发加载

use bevy_earth::terrain::loader::*;
use bevy_earth::tiles::TileCoord;

/// 测试优先级计算基础功能
#[test]
fn test_priority_calculation_basic() {
    let config = TerrainPreloadConfig::default();
    let calc = TerrainPriorityCalculator::new(config);
    
    let coord = TileCoord::new(0, 0, 5);
    
    // 距离越近优先级越高
    let priority_close = calc.calculate_priority(&coord, 100_000.0, 5);
    let priority_far = calc.calculate_priority(&coord, 1_000_000.0, 5);
    
    assert!(priority_close > 0.0, "Priority should be positive");
    assert!(priority_close > priority_far, "Closer tiles should have higher priority");
}

/// 测试层级优先级
#[test]
fn test_priority_level_bonus() {
    let config = TerrainPreloadConfig::default();
    let calc = TerrainPriorityCalculator::new(config);
    
    // 相机在层级 5
    let camera_level = 5;
    
    // 相同层级的瓦片应该有较高的层级奖励
    let same_level = TileCoord::new(0, 0, 5);
    let different_level = TileCoord::new(0, 0, 10);
    
    let priority_same = calc.calculate_priority(&same_level, 500_000.0, camera_level);
    let priority_diff = calc.calculate_priority(&different_level, 500_000.0, camera_level);
    
    // 相同层级应该有更高的优先级
    assert!(priority_same > priority_diff, 
        "Same level tiles should have higher priority than different level");
}

/// 测试预加载祖先瓦片
#[test]
fn test_preload_ancestors() {
    let config = TerrainPreloadConfig {
        preload_ancestors: 3,
        preload_siblings: false,
        ..Default::default()
    };
    let calc = TerrainPriorityCalculator::new(config);
    
    let visible = vec![TileCoord::new(8, 8, 5)];
    let preload = calc.get_preload_tiles(&visible, 5);
    
    // 应该预加载 3 级祖先
    assert!(preload.iter().any(|c| c.level == 4));
    assert!(preload.iter().any(|c| c.level == 3));
    assert!(preload.iter().any(|c| c.level == 2));
    
    // 验证祖先坐标
    assert!(preload.iter().any(|c| c.x == 4 && c.y == 4 && c.level == 4));
    assert!(preload.iter().any(|c| c.x == 2 && c.y == 2 && c.level == 3));
    assert!(preload.iter().any(|c| c.x == 1 && c.y == 1 && c.level == 2));
}

/// 测试预加载兄弟瓦片
#[test]
fn test_preload_siblings() {
    let config = TerrainPreloadConfig {
        preload_ancestors: 0,
        preload_siblings: true,
        ..Default::default()
    };
    let calc = TerrainPriorityCalculator::new(config);
    
    let visible = vec![TileCoord::new(2, 2, 2)];
    let preload = calc.get_preload_tiles(&visible, 2);
    
    // 应该预加载 3 个兄弟瓦片
    assert!(preload.iter().any(|c| c.x == 3 && c.y == 2 && c.level == 2));
    assert!(preload.iter().any(|c| c.x == 2 && c.y == 3 && c.level == 2));
    assert!(preload.iter().any(|c| c.x == 3 && c.y == 3 && c.level == 2));
}

/// 测试预加载去重
#[test]
fn test_preload_deduplication() {
    let config = TerrainPreloadConfig::default();
    let calc = TerrainPriorityCalculator::new(config);
    
    // 多个可见瓦片可能有重叠的祖先
    let visible = vec![
        TileCoord::new(0, 0, 2),
        TileCoord::new(1, 0, 2),
        TileCoord::new(0, 1, 2),
        TileCoord::new(1, 1, 2),
    ];
    let preload = calc.get_preload_tiles(&visible, 2);
    
    // 所有瓦片的祖先都是 (0, 0, 0) 和 (0, 0, 1)，应该去重
    let level_0_count = preload.iter().filter(|c| c.level == 0).count();
    assert_eq!(level_0_count, 1, "Should deduplicate ancestor tiles");
}

/// 测试加载状态追踪
#[test]
fn test_load_state_tracking() {
    let mut state = TerrainLoadState::new();
    let coord = TileCoord::new(5, 5, 3);
    
    // 初始状态
    assert!(!state.is_loading(&coord));
    assert!(!state.is_loaded(&coord));
    assert!(!state.is_failed(&coord));
    
    // 开始加载
    state.start_loading(coord);
    assert!(state.is_loading(&coord));
    assert!(!state.is_loaded(&coord));
    assert_eq!(state.loading_count(), 1);
    
    // 加载完成
    state.finish_loading(coord);
    assert!(!state.is_loading(&coord));
    assert!(state.is_loaded(&coord));
    assert_eq!(state.loading_count(), 0);
    assert_eq!(state.loaded_count(), 1);
}

/// 测试加载失败追踪
#[test]
fn test_load_failure_tracking() {
    let mut state = TerrainLoadState::new();
    let coord = TileCoord::new(5, 5, 3);
    
    // 第一次失败
    state.start_loading(coord);
    state.mark_failed(coord);
    assert!(!state.is_failed(&coord)); // 失败 1 次，未达到阈值
    
    // 第二次失败
    state.start_loading(coord);
    state.mark_failed(coord);
    assert!(!state.is_failed(&coord)); // 失败 2 次，未达到阈值
    
    // 第三次失败
    state.start_loading(coord);
    state.mark_failed(coord);
    assert!(state.is_failed(&coord)); // 失败 3 次，达到阈值
}

/// 测试 TerrainLoader 基本功能
#[test]
fn test_terrain_loader_basic() {
    let config = TerrainPreloadConfig::default();
    let mut loader = TerrainLoader::new(config);
    let coord = TileCoord::new(0, 0, 0);
    
    // 首次请求应该成功
    assert!(loader.request_load(coord));
    
    // 重复请求应该失败（已经在加载）
    assert!(!loader.request_load(coord));
    
    // 完成加载后可以再次请求
    loader.complete_load(coord);
    // 注意：complete_load 后 coord 仍在 loaded 中，request_load 会返回 false
}

/// 测试加载并发限制
#[test]
fn test_concurrent_load_limit() {
    let config = TerrainPreloadConfig {
        loading_descendant_limit: 3,
        ..Default::default()
    };
    let mut loader = TerrainLoader::new(config);
    
    // 请求 3 个瓦片应该成功
    assert!(loader.request_load(TileCoord::new(0, 0, 0)));
    assert!(loader.request_load(TileCoord::new(1, 0, 0)));
    assert!(loader.request_load(TileCoord::new(2, 0, 0)));
    
    // 第 4 个应该失败（达到限制）
    assert!(!loader.request_load(TileCoord::new(3, 0, 0)));
}

/// 测试缓存清理
#[test]
fn test_cache_cleanup() {
    let config = TerrainPreloadConfig {
        max_cached_tiles: 5,
        ..Default::default()
    };
    let mut loader = TerrainLoader::new(config);
    
    // 加载 7 个瓦片
    for i in 0..7 {
        let coord = TileCoord::new(i, 0, 0);
        loader.request_load(coord);
        loader.complete_load(coord);
    }
    
    // 缓存应该被清理到最大限制
    assert!(loader.get_state().loaded_count() <= 5);
}

/// 测试优先级计算器配置
#[test]
fn test_priority_calculator_config() {
    let config = TerrainPreloadConfig {
        preload_ancestors: 5,
        preload_siblings: false,
        preload_priority_boost: 20.0,
        ..Default::default()
    };
    
    let calc = TerrainPriorityCalculator::new(config.clone());
    
    // 使用自定义配置验证预加载行为
    let visible = vec![TileCoord::new(16, 16, 6)];
    let preload = calc.get_preload_tiles(&visible, 6);
    
    // 应该预加载 5 级祖先
    assert!(preload.iter().any(|c| c.level == 5));
    assert!(preload.iter().any(|c| c.level == 4));
    assert!(preload.iter().any(|c| c.level == 3));
    assert!(preload.iter().any(|c| c.level == 2));
    assert!(preload.iter().any(|c| c.level == 1));
    
    // 不应该有兄弟瓦片
    assert!(!preload.iter().any(|c| c.level == 6 && (c.x != 16 || c.y != 16)));
}

/// 测试加载状态查询
#[test]
fn test_load_state_queries() {
    let mut state = TerrainLoadState::new();
    
    // 初始状态
    assert_eq!(state.loading_count(), 0);
    assert_eq!(state.loaded_count(), 0);
    
    // 添加一些加载中的瓦片
    state.start_loading(TileCoord::new(0, 0, 0));
    state.start_loading(TileCoord::new(1, 0, 0));
    assert_eq!(state.loading_count(), 2);
    
    // 完成一个加载
    state.finish_loading(TileCoord::new(0, 0, 0));
    assert_eq!(state.loading_count(), 1);
    assert_eq!(state.loaded_count(), 1);
}

/// 测试预加载配置默认值
#[test]
fn test_preload_config_defaults() {
    let config = TerrainPreloadConfig::default();
    
    assert_eq!(config.preload_ancestors, DEFAULT_PRELOAD_ANCESTORS);
    assert_eq!(config.preload_siblings, true);
    assert_eq!(config.loading_descendant_limit, DEFAULT_LOADING_DESCENDANT_LIMIT);
    assert_eq!(config.max_cached_tiles, DEFAULT_MAX_CACHED_TILES);
    assert_eq!(config.preload_priority_boost, DEFAULT_PRELOAD_PRIORITY_BOOST);
}
