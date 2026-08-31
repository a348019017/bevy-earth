//! GeoJSON 模块集成测试
//!
//! 测试 GeoJSON 解析器、加载器和坐标转换的核心功能

use bevy_earth::geojson::*;

/// 测试 GeoJSON 类型解析
#[test]
fn test_geojson_type_parsing() {
    // Point
    let point_json = r#"{"type": "Point", "coordinates": [102.0, 0.5, 100.0]}"#;
    let result = GeoJsonParser::parse(point_json);
    assert!(result.is_ok());
    
    // LineString
    let line_json = r#"{
        "type": "LineString",
        "coordinates": [[102.0, 0.0], [103.0, 1.0], [104.0, 0.0]]
    }"#;
    let result = GeoJsonParser::parse(line_json);
    assert!(result.is_ok());
    
    // Feature
    let feature_json = r#"{
        "type": "Feature",
        "geometry": {"type": "Point", "coordinates": [102.0, 0.5]},
        "properties": {"name": "test"}
    }"#;
    let result = GeoJsonParser::parse(feature_json);
    assert!(result.is_ok());
    
    // FeatureCollection
    let collection_json = r#"{
        "type": "FeatureCollection",
        "features": [
            {"type": "Feature", "geometry": {"type": "Point", "coordinates": [102.0, 0.5]}, "properties": {}}
        ]
    }"#;
    let result = GeoJsonParser::parse(collection_json);
    assert!(result.is_ok());
}

/// 测试 Point 解析
#[test]
fn test_point_parsing() {
    let json = r#"{
        "type": "Point",
        "coordinates": [102.0, 0.5, 100.0]
    }"#;
    
    if let Ok(GeoJson::Geometry(geom)) = GeoJsonParser::parse(json) {
        if let Ok(ParsedGeometry::Point(pos)) = GeoJsonParser::parse_geometry(&geom) {
            assert!(pos.length() > 0.0, "Point should have non-zero length");
        } else {
            panic!("Failed to parse Point geometry");
        }
    } else {
        panic!("Failed to parse GeoJSON");
    }
}

/// 测试 LineString 解析
#[test]
fn test_line_string_parsing() {
    let json = r#"{
        "type": "LineString",
        "coordinates": [
            [102.0, 0.0],
            [103.0, 1.0],
            [104.0, 0.0]
        ]
    }"#;
    
    if let Ok(GeoJson::Geometry(geom)) = GeoJsonParser::parse(json) {
        if let Ok(ParsedGeometry::LineString(points)) = GeoJsonParser::parse_geometry(&geom) {
            assert_eq!(points.len(), 3, "LineString should have 3 points");
        } else {
            panic!("Failed to parse LineString geometry");
        }
    } else {
        panic!("Failed to parse GeoJSON");
    }
}

/// 测试 Polygon 解析
#[test]
fn test_polygon_parsing() {
    let json = r#"{
        "type": "Polygon",
        "coordinates": [
            [[100.0, 0.0], [101.0, 0.0], [101.0, 1.0], [100.0, 1.0], [100.0, 0.0]],
            [[100.2, 0.2], [100.8, 0.2], [100.8, 0.8], [100.2, 0.8], [100.2, 0.2]]
        ]
    }"#;
    
    if let Ok(GeoJson::Geometry(geom)) = GeoJsonParser::parse(json) {
        if let Ok(ParsedGeometry::Polygon { exterior, holes }) = GeoJsonParser::parse_geometry(&geom) {
            assert!(!exterior.is_empty(), "Exterior ring should not be empty");
            assert_eq!(holes.len(), 1, "Should have 1 hole");
            assert!(!holes[0].is_empty(), "Hole should not be empty");
        } else {
            panic!("Failed to parse Polygon geometry");
        }
    } else {
        panic!("Failed to parse GeoJSON");
    }
}

/// 测试 Feature 解析
#[test]
fn test_feature_parsing() {
    let json = r#"{
        "type": "Feature",
        "geometry": {
            "type": "Point",
            "coordinates": [102.0, 0.5, 100.0]
        },
        "properties": {
            "name": "Test Point",
            "value": 42
        },
        "id": "feature-1"
    }"#;
    
    if let Ok(GeoJson::Feature(feature)) = GeoJsonParser::parse(json) {
        assert!(feature.geometry.is_some(), "Feature should have geometry");
        assert_eq!(feature.properties.get("name").and_then(|v| v.as_str()), Some("Test Point"));
        assert_eq!(feature.properties.get("value").and_then(|v| v.as_i64()), Some(42));
        assert!(feature.id.is_some(), "Feature should have id");
    } else {
        panic!("Failed to parse Feature");
    }
}

/// 测试 FeatureCollection 解析
#[test]
fn test_feature_collection_parsing() {
    let json = r#"{
        "type": "FeatureCollection",
        "features": [
            {
                "type": "Feature",
                "geometry": {"type": "Point", "coordinates": [102.0, 0.5]},
                "properties": {"type": "A"}
            },
            {
                "type": "Feature",
                "geometry": {"type": "Point", "coordinates": [103.0, 1.5]},
                "properties": {"type": "B"}
            }
        ]
    }"#;
    
    if let Ok(GeoJson::FeatureCollection(collection)) = GeoJsonParser::parse(json) {
        assert_eq!(collection.features.len(), 2, "Should have 2 features");
        
        let (geom1, props1) = GeoJsonParser::parse_feature(&collection.features[0]).unwrap();
        assert!(matches!(geom1, ParsedGeometry::Point(_)));
        assert_eq!(props1.get("type").and_then(|v| v.as_str()), Some("A"));
        
        let (geom2, props2) = GeoJsonParser::parse_feature(&collection.features[1]).unwrap();
        assert!(matches!(geom2, ParsedGeometry::Point(_)));
        assert_eq!(props2.get("type").and_then(|v| v.as_str()), Some("B"));
    } else {
        panic!("Failed to parse FeatureCollection");
    }
}

/// 测试坐标转换
#[test]
fn test_coordinate_transform() {
    // WGS84 转 Cartesian3
    let pos = CoordinateTransform::wgs84_to_cartesian(0.0, 0.0, 0.0);
    assert!(pos.length() > 0.0, "Cartesian position should have non-zero length");
    
    // Cartesian3 转 WGS84
    let (lat, lon, height) = CoordinateTransform::cartesian_to_wgs84(pos);
    assert!((lat - 0.0).abs() < 0.001, "Latitude should be near 0");
    assert!((lon - 0.0).abs() < 0.001, "Longitude should be near 0");
    assert!((height - 0.0).abs() < 1.0, "Height should be near 0");
}

/// 测试批量坐标转换
#[test]
fn test_batch_coordinate_transform() {
    let coords = vec![
        (0.0, 0.0, 0.0),
        (45.0, 45.0, 100.0),
        (-45.0, -45.0, 200.0),
    ];
    
    let positions = CoordinateTransform::wgs84_batch_to_cartesian(&coords);
    assert_eq!(positions.len(), 3, "Should convert 3 coordinates");
    
    // 所有位置都应该有非零长度
    for pos in &positions {
        assert!(pos.length() > 0.0);
    }
}

/// 测试 GeoJsonSource 枚举
#[test]
fn test_geojson_source_variants() {
    // 文件源
    let file_source = GeoJsonSource::File("/path/to/file.geojson".to_string());
    match &file_source {
        GeoJsonSource::File(path) => assert!(path.contains("file.geojson")),
        _ => panic!("Wrong variant"),
    }
    
    // URL 源
    let url_source = GeoJsonSource::Url("https://example.com/data.geojson".to_string());
    match &url_source {
        GeoJsonSource::Url(url) => assert!(url.contains("example.com")),
        _ => panic!("Wrong variant"),
    }
    
    // 内联源
    let inline_source = GeoJsonSource::Inline(r#"{"type": "Point", "coordinates": [0, 0]}"#.to_string());
    match &inline_source {
        GeoJsonSource::Inline(json) => assert!(json.contains("Point")),
        _ => panic!("Wrong variant"),
    }
}

/// 测试 GeoJsonLoader 构建器模式
#[test]
fn test_geojson_loader_builder() {
    use bevy::prelude::Color;
    
    let loader = GeoJsonLoader::from_file("/path/to/file.geojson")
        .with_point_color(Color::RED)
        .with_line_color(Color::BLUE)
        .with_polygon_color(Color::GREEN)
        .with_height_offset(100.0)
        .with_labels("name");
    
    assert!(matches!(loader.source, GeoJsonSource::File(_)));
    assert_eq!(loader.height_offset, 100.0);
    assert!(loader.load_labels);
    assert_eq!(loader.label_field, Some("name".to_string()));
}

/// 测试 GeoJsonLoader 从 URL 创建
#[test]
fn test_geojson_loader_from_url() {
    let loader = GeoJsonLoader::from_url("https://example.com/data.geojson");
    
    match &loader.source {
        GeoJsonSource::Url(url) => assert!(url.contains("example.com")),
        _ => panic!("Wrong source type"),
    }
    
    assert!(loader.auto_spawn);
    assert_eq!(loader.height_offset, 0.0);
}

/// 测试 GeoJsonLoader 从 JSON 创建
#[test]
fn test_geojson_loader_from_json() {
    let json = r#"{"type": "Point", "coordinates": [102.0, 0.5]}"#;
    let loader = GeoJsonLoader::from_json(json);
    
    match &loader.source {
        GeoJsonSource::Inline(data) => assert!(data.contains("Point")),
        _ => panic!("Wrong source type"),
    }
}

/// 测试 GeoJsonLoadResult
#[test]
fn test_geojson_load_result() {
    let result = GeoJsonLoadResult {
        point_count: 10,
        line_count: 5,
        polygon_count: 3,
        entities: vec![],
    };
    
    assert_eq!(result.point_count, 10);
    assert_eq!(result.line_count, 5);
    assert_eq!(result.polygon_count, 3);
    assert!(result.entities.is_empty());
}

/// 测试 GeoJsonLoadingState
#[test]
fn test_geojson_loading_state() {
    let mut state = GeoJsonLoadingState::default();
    
    assert!(!state.is_loading);
    assert!(!state.is_complete);
    assert!(state.error.is_none());
    assert!(state.result.is_none());
    
    state.is_loading = true;
    assert!(state.is_loading);
    
    state.is_loading = false;
    state.is_complete = true;
    assert!(state.is_complete);
}

/// 测试解析错误处理
#[test]
fn test_parse_error_handling() {
    // 无效 JSON
    let invalid_json = r#"{"type": "Point", "coordinates": [}"#;
    let result = GeoJsonParser::parse(invalid_json);
    assert!(result.is_err());
    
    // 缺少必要字段
    let missing_type = r#"{"coordinates": [102.0, 0.5]}"#;
    let result = GeoJsonParser::parse(missing_type);
    // 这可能会解析失败或者解析为其他类型
    
    // 坐标不足
    let insufficient_coords = r#"{"type": "Point", "coordinates": [102.0]}"#;
    if let Ok(GeoJson::Geometry(geom)) = GeoJsonParser::parse(insufficient_coords) {
        let result = GeoJsonParser::parse_geometry(&geom);
        assert!(result.is_err(), "Should fail with insufficient coordinates");
    }
}

/// 测试 MultiPoint 解析
#[test]
fn test_multi_point_parsing() {
    let json = r#"{
        "type": "MultiPoint",
        "coordinates": [
            [100.0, 0.0],
            [101.0, 1.0],
            [102.0, 2.0]
        ]
    }"#;
    
    if let Ok(GeoJson::Geometry(geom)) = GeoJsonParser::parse(json) {
        if let Ok(ParsedGeometry::MultiPoint(points)) = GeoJsonParser::parse_geometry(&geom) {
            assert_eq!(points.len(), 3, "MultiPoint should have 3 points");
        } else {
            panic!("Failed to parse MultiPoint geometry");
        }
    } else {
        panic!("Failed to parse GeoJSON");
    }
}

/// 测试 MultiLineString 解析
#[test]
fn test_multi_line_string_parsing() {
    let json = r#"{
        "type": "MultiLineString",
        "coordinates": [
            [[100.0, 0.0], [101.0, 1.0]],
            [[102.0, 2.0], [103.0, 3.0]]
        ]
    }"#;
    
    if let Ok(GeoJson::Geometry(geom)) = GeoJsonParser::parse(json) {
        if let Ok(ParsedGeometry::MultiLineString(lines)) = GeoJsonParser::parse_geometry(&geom) {
            assert_eq!(lines.len(), 2, "MultiLineString should have 2 lines");
            assert_eq!(lines[0].len(), 2, "First line should have 2 points");
            assert_eq!(lines[1].len(), 2, "Second line should have 2 points");
        } else {
            panic!("Failed to parse MultiLineString geometry");
        }
    } else {
        panic!("Failed to parse GeoJSON");
    }
}
