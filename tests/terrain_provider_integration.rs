//! CesiumTerrainProvider 集成测试
//!
//! 测试地形提供商的核心功能，包括：
//! - URL 构建
//! - 瓦片坐标计算
//! - 几何误差计算
//! - 预加载策略

use bevy_earth::terrain::*;
use bevy_earth::tiles::{TileCoord, Rectangle};
use bevy_earth::core::WGS84;
use reqwest::Client;
use std::sync::Arc;

/// 测试 URL 模板构建
#[test]
fn test_cesium_provider_url_template() {
    let provider = CesiumTerrainProvider {
        config: CesiumProviderConfig {
            url: "https://example.com/terrain.json".to_string(),
            url_template: Some("https://example.com/{z}/{x}/{inverseY}.terrain".to_string()),
            timeout: 30,
            ellipsoid: WGS84,
            min_level: 0,
            max_level: 18,
            has_water_mask: true,
            has_vertex_normals: true,
        },
        http_client: Arc::new(Client::new()),
        availability: TileAvailability::new(
            Rectangle::new(-180.0, -90.0, 180.0, 90.0),
            0, 18,
        ),
        geometric_errors: Vec::new(),
        base_url: "https://example.com/terrain".to_string(),
        url_template: Some("https://example.com/{z}/{x}/{inverseY}.terrain".to_string()),
    };

    // 测试层级 0
    let url_0 = provider.build_tile_url(0, 0, 0);
    assert!(url_0.contains("/0/0/"));
    
    // 测试层级 1
    let url_1 = provider.build_tile_url(1, 1, 1);
    assert!(url_1.contains("/1/1/"));
    
    // 验证 URL 格式
    assert!(url_0.ends_with(".terrain"));
    assert!(url_1.ends_with(".terrain"));
}

/// 测试瓦片矩形计算
#[test]
fn test_tile_rectangle_calculation() {
    let provider = CesiumTerrainProvider {
        config: CesiumProviderConfig::default(),
        http_client: Arc::new(Client::new()),
        availability: TileAvailability::new(
            Rectangle::new(-180.0, -90.0, 180.0, 90.0),
            0, 18,
        ),
        geometric_errors: Vec::new(),
        base_url: "https://example.com/terrain".to_string(),
        url_template: None,
    };

    // 层级 0 应该覆盖全球
    let rect_0 = provider.get_tile_rectangle(0, 0, 0);
    assert!((rect_0[0] + std::f64::consts::PI).abs() < 0.01, "West should be -PI");
    assert!((rect_0[2] - std::f64::consts::PI).abs() < 0.01, "East should be PI");
    
    // 层级 1 的瓦片应该覆盖一半
    let rect_1 = provider.get_tile_rectangle(0, 0, 1);
    assert!(rect_1[0] < rect_1[2], "West should be less than East");
}

/// 测试几何误差计算
#[test]
fn test_geometric_error_calculation() {
    let mut provider = CesiumTerrainProvider {
        config: CesiumProviderConfig {
            max_level: 18,
            ..Default::default()
        },
        http_client: Arc::new(Client::new()),
        availability: TileAvailability::new(
            Rectangle::new(-180.0, -90.0, 180.0, 90.0),
            0, 18,
        ),
        geometric_errors: Vec::new(),
        base_url: String::new(),
        url_template: None,
    };

    provider.compute_geometric_errors();

    // 层级 0 误差应该最大
    let error_0 = provider.get_level_maximum_geometric_error(0);
    let error_1 = provider.get_level_maximum_geometric_error(1);
    let error_2 = provider.get_level_maximum_geometric_error(2);

    // 误差应该随层级递减
    assert!(error_0 > error_1, "Level 0 error should be greater than level 1");
    assert!(error_1 > error_2, "Level 1 error should be greater than level 2");
    
    // 验证误差递减比例（每层应该减半）
    assert!((error_0 / error_1 - 2.0).abs() < 0.01, "Error should halve each level");
}

/// 测试瓦片可用性检查
#[test]
fn test_tile_availability() {
    let provider = CesiumTerrainProvider {
        config: CesiumProviderConfig::default(),
        http_client: Arc::new(Client::new()),
        availability: TileAvailability::new(
            Rectangle::new(-180.0, -90.0, 180.0, 90.0),
            0, 5,
        ),
        geometric_errors: Vec::new(),
        base_url: String::new(),
        url_template: None,
    };

    // 有效范围内的瓦片应该可用
    assert!(provider.get_tile_data_available(0, 0, 0));
    assert!(provider.get_tile_data_available(1, 1, 2));
    assert!(provider.get_tile_data_available(31, 31, 5));
    
    // 超出最大层级的瓦片应该不可用
    assert!(!provider.get_tile_data_available(0, 0, 10));
    
    // 超出范围的瓦片应该不可用
    assert!(!provider.get_tile_data_available(100, 100, 5));
}

/// 测试祖先瓦片预加载
#[test]
fn test_preload_ancestors() {
    let provider = CesiumTerrainProvider {
        config: CesiumProviderConfig::default(),
        http_client: Arc::new(Client::new()),
        availability: TileAvailability::new(
            Rectangle::new(-180.0, -90.0, 180.0, 90.0),
            0, 18,
        ),
        geometric_errors: Vec::new(),
        base_url: String::new(),
        url_template: None,
    };

    // 预加载 3 级祖先
    let ancestors = provider.preload_ancestors(8, 8, 5, 3);
    
    assert_eq!(ancestors.len(), 3, "Should preload 3 ancestor levels");
    
    // 验证祖先层级
    let levels: Vec<u32> = ancestors.iter().map(|c| c.level).collect();
    assert!(levels.contains(&4));
    assert!(levels.contains(&3));
    assert!(levels.contains(&2));
    
    // 验证祖先坐标（应该是当前坐标的父节点）
    assert!(ancestors.iter().any(|c| c.x == 4 && c.y == 4 && c.level == 4));
    assert!(ancestors.iter().any(|c| c.x == 2 && c.y == 2 && c.level == 3));
    assert!(ancestors.iter().any(|c| c.x == 1 && c.y == 1 && c.level == 2));
}

/// 测试兄弟瓦片预加载
#[test]
fn test_preload_siblings() {
    let provider = CesiumTerrainProvider {
        config: CesiumProviderConfig::default(),
        http_client: Arc::new(Client::new()),
        availability: TileAvailability::new(
            Rectangle::new(-180.0, -90.0, 180.0, 90.0),
            0, 18,
        ),
        geometric_errors: Vec::new(),
        base_url: String::new(),
        url_template: None,
    };

    // 预加载兄弟瓦片
    let siblings = provider.preload_siblings(2, 2, 2);
    
    // 同一父节点的 4 个子瓦片，除去自身应该剩 3 个
    assert_eq!(siblings.len(), 3, "Should have 3 siblings");
    
    // 验证兄弟瓦片坐标
    assert!(siblings.iter().any(|c| c.x == 3 && c.y == 2 && c.level == 2));
    assert!(siblings.iter().any(|c| c.x == 2 && c.y == 3 && c.level == 2));
    assert!(siblings.iter().any(|c| c.x == 3 && c.y == 3 && c.level == 2));
    
    // 层级 0 没有兄弟瓦片
    let siblings_0 = provider.preload_siblings(0, 0, 0);
    assert!(siblings_0.is_empty());
}

/// 测试椭球体配置
#[test]
fn test_ellipsoid_configuration() {
    let provider = CesiumTerrainProvider {
        config: CesiumProviderConfig {
            ellipsoid: WGS84,
            ..Default::default()
        },
        http_client: Arc::new(Client::new()),
        availability: TileAvailability::new(
            Rectangle::new(-180.0, -90.0, 180.0, 90.0),
            0, 18,
        ),
        geometric_errors: Vec::new(),
        base_url: String::new(),
        url_template: None,
    };

    let ellipsoid = provider.get_ellipsoid();
    assert!((ellipsoid.semi_major_axis - 6378137.0).abs() < 0.01);
}

/// 测试水体遮罩和法线配置
#[test]
fn test_water_mask_and_normals() {
    let provider_with_features = CesiumTerrainProvider {
        config: CesiumProviderConfig {
            has_water_mask: true,
            has_vertex_normals: true,
            ..Default::default()
        },
        http_client: Arc::new(Client::new()),
        availability: TileAvailability::new(
            Rectangle::new(-180.0, -90.0, 180.0, 90.0),
            0, 18,
        ),
        geometric_errors: Vec::new(),
        base_url: String::new(),
        url_template: None,
    };

    assert!(provider_with_features.has_water_mask());
    assert!(provider_with_features.has_vertex_normals());

    let provider_without_features = CesiumTerrainProvider {
        config: CesiumProviderConfig {
            has_water_mask: false,
            has_vertex_normals: false,
            ..Default::default()
        },
        http_client: Arc::new(Client::new()),
        availability: TileAvailability::new(
            Rectangle::new(-180.0, -90.0, 180.0, 90.0),
            0, 18,
        ),
        geometric_errors: Vec::new(),
        base_url: String::new(),
        url_template: None,
    };

    assert!(!provider_without_features.has_water_mask());
    assert!(!provider_without_features.has_vertex_normals());
}

/// 测试层级瓦片数量计算
#[test]
fn test_tiles_per_level() {
    let provider = CesiumTerrainProvider {
        config: CesiumProviderConfig::default(),
        http_client: Arc::new(Client::new()),
        availability: TileAvailability::new(
            Rectangle::new(-180.0, -90.0, 180.0, 90.0),
            0, 18,
        ),
        geometric_errors: Vec::new(),
        base_url: String::new(),
        url_template: None,
    };

    // 层级 0: 1x1
    let (x0, y0) = provider.get_number_of_tiles_at_level(0);
    assert_eq!(x0, 1);
    assert_eq!(y0, 1);
    
    // 层级 1: 2x2
    let (x1, y1) = provider.get_number_of_tiles_at_level(1);
    assert_eq!(x1, 2);
    assert_eq!(y1, 2);
    
    // 层级 5: 32x32
    let (x5, y5) = provider.get_number_of_tiles_at_level(5);
    assert_eq!(x5, 32);
    assert_eq!(y5, 32);
    
    // 层级 10: 1024x1024
    let (x10, y10) = provider.get_number_of_tiles_at_level(10);
    assert_eq!(x10, 1024);
    assert_eq!(y10, 1024);
}
