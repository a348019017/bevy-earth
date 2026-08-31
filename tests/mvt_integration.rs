//! MVT 模块集成测试
//!
//! 测试 MVT 解码器、图层和源的核心功能

use bevy_earth::mvt::*;
use bevy_earth::tiles::TileCoord;

/// 测试 MVT 值类型转换
#[test]
fn test_mvt_value_conversions() {
    // 字符串值
    let str_val = MvtValue::String("test".to_string());
    assert_eq!(str_val.as_string(), Some("test"));
    assert_eq!(str_val.as_number(), None);
    assert_eq!(str_val.to_string_value(), "test");
    
    // 数值
    let float_val = MvtValue::Float(3.14);
    assert!((float_val.as_number().unwrap() - 3.14).abs() < 0.001);
    
    let int_val = MvtValue::Int64(42);
    assert_eq!(int_val.as_number(), Some(42.0));
    
    // 布尔值
    let bool_val = MvtValue::Bool(true);
    assert_eq!(bool_val.as_bool(), Some(true));
    assert_eq!(bool_val.to_string_value(), "true");
}

/// 测试 RawPoint 墨卡托转换
#[test]
fn test_raw_point_mercator() {
    let point = RawPoint { x: 2048, y: 2048 };
    let (mx, my) = point.to_mercator(DEFAULT_EXTENT);
    
    // 中点应该在 0.5 附近
    assert!((mx - 0.5).abs() < 0.01);
    assert!((my - 0.5).abs() < 0.01);
}

/// 测试 DecodedGeometry 点提取
#[test]
fn test_decoded_geometry_points() {
    // 单点
    let point = DecodedGeometry::Point(RawPoint { x: 100, y: 200 });
    let points = point.points();
    assert_eq!(points.len(), 1);
    
    // 多点
    let multi_point = DecodedGeometry::MultiPoint(vec![
        RawPoint { x: 100, y: 200 },
        RawPoint { x: 300, y: 400 },
    ]);
    let points = multi_point.points();
    assert_eq!(points.len(), 2);
    
    // 线
    let line = DecodedGeometry::LineString(vec![
        RawPoint { x: 0, y: 0 },
        RawPoint { x: 100, y: 100 },
        RawPoint { x: 200, y: 200 },
    ]);
    let points = line.points();
    assert_eq!(points.len(), 3);
}

/// 测试 DecodedGeometry 空检查
#[test]
fn test_decoded_geometry_is_empty() {
    // 非空点
    let point = DecodedGeometry::Point(RawPoint { x: 100, y: 200 });
    assert!(!point.is_empty());
    
    // 空点（坐标为 0）
    let empty_point = DecodedGeometry::Point(RawPoint { x: 0, y: 0 });
    assert!(empty_point.is_empty());
    
    // 空多点
    let empty_multi = DecodedGeometry::MultiPoint(Vec::new());
    assert!(empty_multi.is_empty());
    
    // 空线
    let empty_line = DecodedGeometry::LineString(Vec::new());
    assert!(empty_line.is_empty());
}

/// 测试 MVT Layer 查询
#[test]
fn test_mvt_layer_queries() {
    let feature1 = MvtFeature {
        id: Some(1),
        geometry_type: GeometryType::Point,
        geometry: DecodedGeometry::Point(RawPoint { x: 100, y: 100 }),
        properties: std::collections::HashMap::new(),
    };
    
    let feature2 = MvtFeature {
        id: Some(2),
        geometry_type: GeometryType::LineString,
        geometry: DecodedGeometry::LineString(vec![RawPoint { x: 0, y: 0 }]),
        properties: std::collections::HashMap::new(),
    };
    
    let layer = MvtLayer {
        name: "test_layer".to_string(),
        version: 2,
        extent: 4096,
        features: vec![feature1, feature2],
    };
    
    // 测试按 ID 查询
    let found = layer.feature(1);
    assert!(found.is_some());
    assert_eq!(found.unwrap().id, Some(1));
    
    // 测试不存在的 ID
    let not_found = layer.feature(999);
    assert!(not_found.is_none());
}

/// 测试 MVT Layer 过滤
#[test]
fn test_mvt_layer_filter() {
    let mut props1 = std::collections::HashMap::new();
    props1.insert("type".to_string(), MvtValue::String("building".to_string()));
    props1.insert("height".to_string(), MvtValue::Int64(100));
    
    let mut props2 = std::collections::HashMap::new();
    props2.insert("type".to_string(), MvtValue::String("road".to_string()));
    props2.insert("name".to_string(), MvtValue::String("Main St".to_string()));
    
    let feature1 = MvtFeature {
        id: Some(1),
        geometry_type: GeometryType::Polygon,
        geometry: DecodedGeometry::Polygon(vec![vec![RawPoint { x: 0, y: 0 }]]),
        properties: props1,
    };
    
    let feature2 = MvtFeature {
        id: Some(2),
        geometry_type: GeometryType::LineString,
        geometry: DecodedGeometry::LineString(vec![RawPoint { x: 0, y: 0 }]),
        properties: props2,
    };
    
    let layer = MvtLayer {
        name: "test".to_string(),
        version: 2,
        extent: 4096,
        features: vec![feature1, feature2],
    };
    
    // 过滤出 type 为 building 的要素
    let buildings = layer.filter(|v| {
        v.as_string() == Some("building")
    });
    assert_eq!(buildings.len(), 1);
    
    // 过滤出有 height 属性的要素
    let with_height = layer.filter(|v| {
        v.as_number().is_some()
    });
    assert_eq!(with_height.len(), 1);
}

/// 测试 MVT Tile 层查询
#[test]
fn test_mvt_tile_layer_lookup() {
    let layer1 = MvtLayer {
        name: "buildings".to_string(),
        version: 2,
        extent: 4096,
        features: vec![],
    };
    
    let layer2 = MvtLayer {
        name: "roads".to_string(),
        version: 2,
        extent: 4096,
        features: vec![],
    };
    
    let tile = MvtTile {
        layers: vec![layer1, layer2],
    };
    
    // 测试按名称查询层
    let buildings = tile.layer("buildings");
    assert!(buildings.is_some());
    assert_eq!(buildings.unwrap().name, "buildings");
    
    let roads = tile.layer("roads");
    assert!(roads.is_some());
    
    // 测试不存在的层
    let water = tile.layer("water");
    assert!(water.is_none());
    
    // 测试获取所有层名称
    let names = tile.layer_names();
    assert_eq!(names.len(), 2);
    assert!(names.contains(&"buildings"));
    assert!(names.contains(&"roads"));
}

/// 测试 VectorTileSource URL 生成
#[test]
fn test_vector_tile_source_url() {
    let source = VectorTileSource::with_url(
        "test",
        "https://example.com/{z}/{x}/{y}.pbf"
    );
    
    let coord = TileCoord::new(1, 2, 3);
    let url = source.get_tile_url(&coord).unwrap();
    
    assert_eq!(url, "https://example.com/3/1/2.pbf");
}

/// 测试 VectorTileSource 缩放范围
#[test]
fn test_vector_tile_source_zoom_range() {
    let source = VectorTileSource::with_url(
        "test",
        "https://example.com/{z}/{x}/{y}.pbf"
    ).with_zoom_range(2, 10);
    
    // 有效层级
    assert!(source.is_tile_valid(&TileCoord::new(0, 0, 2)));
    assert!(source.is_tile_valid(&TileCoord::new(0, 0, 5)));
    assert!(source.is_tile_valid(&TileCoord::new(0, 0, 10)));
    
    // 无效层级
    assert!(!source.is_tile_valid(&TileCoord::new(0, 0, 0)));
    assert!(!source.is_tile_valid(&TileCoord::new(0, 0, 1)));
    assert!(!source.is_tile_valid(&TileCoord::new(0, 0, 11)));
}

/// 测试 VectorTileSource 配置
#[test]
fn test_vector_tile_source_config() {
    let config = VectorTileSourceConfig {
        url_template: "https://example.com/{z}/{x}/{y}.pbf".to_string(),
        min_zoom: 0,
        max_zoom: 16,
        bounds: Some([-180.0, -85.0, 180.0, 85.0]),
        tile_size: 512,
        layers: vec!["buildings".to_string(), "roads".to_string()],
    };
    
    let source = VectorTileSource::with_config("test", config.clone());
    
    assert_eq!(source.config.url_template, config.url_template);
    assert_eq!(source.config.min_zoom, 0);
    assert_eq!(source.config.max_zoom, 16);
    assert_eq!(source.config.tile_size, 512);
}

/// 测试 VectorTileSources 集合
#[test]
fn test_vector_tile_sources_collection() {
    let mut sources = VectorTileSources::new();
    
    let source1 = VectorTileSource::with_url("osm", "https://tile.openstreetmap.org/{z}/{x}/{y}.pbf");
    let source2 = VectorTileSource::with_url("carto", "https://basemaps.cartocdn.com/vectortiles/carto_all/{z}/{x}/{y}.pbf");
    
    sources.add(source1);
    sources.add(source2);
    
    // 测试查询
    assert!(sources.get("osm").is_some());
    assert!(sources.get("carto").is_some());
    assert!(sources.get("nonexistent").is_none());
    
    // 测试迭代
    let count = sources.iter().count();
    assert_eq!(count, 2);
    
    // 测试移除
    sources.remove("osm");
    assert!(sources.get("osm").is_none());
    assert!(sources.get("carto").is_some());
}

/// 测试 MVT 解码器 sint32 解码
#[test]
fn test_mvt_decoder_sint32() {
    // ZigZag 编码测试
    assert_eq!(MvtDecoder::decode_sint32(0), 0);
    assert_eq!(MvtDecoder::decode_sint32(1), -1);
    assert_eq!(MvtDecoder::decode_sint32(2), 1);
    assert_eq!(MvtDecoder::decode_sint32(3), -2);
    assert_eq!(MvtDecoder::decode_sint32(4), 2);
}

/// 测试 MVT 坐标到地理坐标转换
#[test]
fn test_mvt_raw_to_geo() {
    // 层级 0，瓦片 (0, 0)，中点
    let coord = RawPoint { x: 2048, y: 2048 };
    let (lat, lon) = MvtDecoder::raw_to_geo(&coord, DEFAULT_EXTENT, 0, 0, 0);
    
    // 层级 0 的中点应该接近赤道和本初子午线
    assert!((lat - 0.0).abs() < 1.0, "Latitude should be near 0");
    assert!((lon - 0.0).abs() < 1.0, "Longitude should be near 0");
}

/// 测试 MVT 坐标到墨卡托转换
#[test]
fn test_mvt_raw_to_mercator() {
    // 层级 2，瓦片 (1, 1)，中点
    let coord = RawPoint { x: 2048, y: 2048 };
    let (mx, my) = MvtDecoder::raw_to_mercator(&coord, DEFAULT_EXTENT, 1, 1, 2);
    
    // 应该在 0.375 附近
    assert!((mx - 0.375).abs() < 0.01);
    assert!((my - 0.375).abs() < 0.01);
}

/// 测试预定义的矢量瓦片源
#[test]
fn test_vector_tile_source_presets() {
    let osm = presets::openstreetmap();
    assert_eq!(osm.id, "openstreetmap");
    assert!(osm.config.url_template.contains("openstreetmap.org"));
    assert_eq!(osm.config.max_zoom, 19);
    
    let carto = presets::cartodb();
    assert_eq!(carto.id, "carto");
    assert!(carto.config.url_template.contains("cartocdn.com"));
}
