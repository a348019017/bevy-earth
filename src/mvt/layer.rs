//! MVT 图层处理
//!
//! 提供图层管理和要素查询功能

use std::collections::HashMap;
use crate::core::Cartesian3;
use super::decoder::{MvtLayer, MvtFeature, RawPoint, DecodedGeometry, GeometryType};

/// 图层查询结果
#[derive(Debug, Clone)]
pub struct MvtFeatureQueryResult {
    /// 要素 ID
    pub id: Option<u64>,
    /// 几何类型
    pub geometry_type: GeometryType,
    /// 解析后的几何坐标
    pub geometry: Vec<Cartesian3>,
    /// 属性
    pub properties: HashMap<String, String>,
    /// 到查询点的距离
    pub distance: f64,
}

/// MVT 图层处理
pub struct MvtLayerHandler;

impl MvtLayerHandler {
    /// 获取指定名称的层
    pub fn get_layer(tile: &super::decoder::MvtTile, name: &str) -> Option<&MvtLayer> {
        tile.layer(name)
    }

    /// 解析几何体为 Cartesian3
    pub fn decode_geometry(
        geometry: &DecodedGeometry,
        tile_x: u32,
        tile_y: u32,
        zoom: u32,
        extent: u32,
    ) -> Vec<Cartesian3> {
        // 预分配容量，基于几何体类型估算
        let estimated_capacity = match geometry {
            DecodedGeometry::Point(_) => 1,
            DecodedGeometry::MultiPoint(pts) => pts.len(),
            DecodedGeometry::LineString(pts) => pts.len(),
            DecodedGeometry::MultiLineString(lines) => lines.iter().map(|l| l.len()).sum(),
            DecodedGeometry::Polygon(rings) => rings.iter().map(|r| r.len()).sum(),
            DecodedGeometry::MultiPolygon(polys) => polys.iter().flat_map(|p| p.iter()).map(|r| r.len()).sum(),
        };
        let mut points = Vec::with_capacity(estimated_capacity);

        match geometry {
            DecodedGeometry::Point(p) => {
                let pos = Self::raw_to_cartesian(p, tile_x, tile_y, zoom, extent);
                points.push(pos);
            }
            DecodedGeometry::MultiPoint(pts) => {
                for p in pts {
                    let pos = Self::raw_to_cartesian(p, tile_x, tile_y, zoom, extent);
                    points.push(pos);
                }
            }
            DecodedGeometry::LineString(pts) => {
                for p in pts {
                    let pos = Self::raw_to_cartesian(p, tile_x, tile_y, zoom, extent);
                    points.push(pos);
                }
            }
            DecodedGeometry::MultiLineString(lines) => {
                for line in lines {
                    for p in line {
                        let pos = Self::raw_to_cartesian(p, tile_x, tile_y, zoom, extent);
                        points.push(pos);
                    }
                }
            }
            DecodedGeometry::Polygon(rings) => {
                for ring in rings {
                    for p in ring {
                        let pos = Self::raw_to_cartesian(p, tile_x, tile_y, zoom, extent);
                        points.push(pos);
                    }
                }
            }
            DecodedGeometry::MultiPolygon(polys) => {
                for poly in polys {
                    for ring in poly {
                        for p in ring {
                            let pos = Self::raw_to_cartesian(p, tile_x, tile_y, zoom, extent);
                            points.push(pos);
                        }
                    }
                }
            }
        }

        points
    }

    /// 原始坐标转换为地心坐标
    fn raw_to_cartesian(
        raw: &RawPoint,
        tile_x: u32,
        tile_y: u32,
        zoom: u32,
        extent: u32,
    ) -> Cartesian3 {
        let n = 2.0_f64.powi(zoom as i32);
        
        // 计算经度
        let lon = (tile_x as f64 + raw.x as f64 / extent as f64) / n * 360.0 - 180.0;
        
        // 计算纬度（Web Mercator）
        let lat_rad = (1.0 - 2.0 * (tile_y as f64 + raw.y as f64 / extent as f64) / n).atan().sinh();
        let lat = lat_rad.to_degrees();
        
        // 转换为地心坐标（假设高度为 0）
        use crate::core::WGS84;
        WGS84.geodetic_to_cartesian(lat.to_radians(), lon.to_radians(), 0.0)
    }

    /// 过滤要素
    pub fn filter_features(
        layer: &MvtLayer,
        filter: &LayerFilter,
    ) -> Vec<&MvtFeature> {
        layer.features.iter()
            .filter(|f| filter.matches(&f.properties))
            .collect()
    }
}

/// 图层过滤器
#[derive(Debug, Clone)]
pub struct LayerFilter {
    /// 属性条件
    conditions: Vec<FilterCondition>,
}

impl LayerFilter {
    /// 创建新的过滤器
    pub fn new() -> Self {
        Self {
            conditions: Vec::with_capacity(4), // 典型过滤条件数量
        }
    }

    /// 添加等于条件
    pub fn eq(mut self, key: &str, value: &str) -> Self {
        self.conditions.push(FilterCondition::Eq(key.to_string(), value.to_string()));
        self
    }

    /// 添加不等于条件
    pub fn ne(mut self, key: &str, value: &str) -> Self {
        self.conditions.push(FilterCondition::Ne(key.to_string(), value.to_string()));
        self
    }

    /// 添加包含条件
    pub fn contains(mut self, key: &str, value: &str) -> Self {
        self.conditions.push(FilterCondition::Contains(key.to_string(), value.to_string()));
        self
    }

    /// 检查属性是否匹配
    pub fn matches(&self, properties: &HashMap<String, super::decoder::MvtValue>) -> bool {
        self.conditions.iter().all(|cond| cond.matches(properties))
    }
}

impl Default for LayerFilter {
    fn default() -> Self {
        Self::new()
    }
}

/// 过滤条件
#[derive(Debug, Clone)]
enum FilterCondition {
    Eq(String, String),
    Ne(String, String),
    Contains(String, String),
    Gt(String, f64),
    Lt(String, f64),
    Gte(String, f64),
    Lte(String, f64),
    In(String, Vec<String>),
}

impl FilterCondition {
    fn matches(&self, properties: &HashMap<String, super::decoder::MvtValue>) -> bool {
        match self {
            FilterCondition::Eq(key, value) => {
                properties.get(key)
                    .map(|v| v.to_string_value() == *value)
                    .unwrap_or(false)
            }
            FilterCondition::Ne(key, value) => {
                properties.get(key)
                    .map(|v| v.to_string_value() != *value)
                    .unwrap_or(true)
            }
            FilterCondition::Contains(key, value) => {
                properties.get(key)
                    .map(|v| v.to_string_value().contains(value))
                    .unwrap_or(false)
            }
            FilterCondition::Gt(key, value) => {
                properties.get(key)
                    .and_then(|v| v.as_number())
                    .map(|n| n > *value)
                    .unwrap_or(false)
            }
            FilterCondition::Lt(key, value) => {
                properties.get(key)
                    .and_then(|v| v.as_number())
                    .map(|n| n < *value)
                    .unwrap_or(false)
            }
            FilterCondition::Gte(key, value) => {
                properties.get(key)
                    .and_then(|v| v.as_number())
                    .map(|n| n >= *value)
                    .unwrap_or(false)
            }
            FilterCondition::Lte(key, value) => {
                properties.get(key)
                    .and_then(|v| v.as_number())
                    .map(|n| n <= *value)
                    .unwrap_or(false)
            }
            FilterCondition::In(key, values) => {
                properties.get(key)
                    .map(|v| values.contains(&v.to_string_value()))
                    .unwrap_or(false)
            }
        }
    }
}

/// 查询指定位置附近的要素
pub fn query_features_in_layer(
    layer: &MvtLayer,
    x: f64,
    y: f64,
    radius: f64,
) -> Vec<MvtFeatureQueryResult> {
    // 预分配结果向量，假设约 10% 的要素会匹配
    let mut results = Vec::with_capacity(layer.features.len() / 10 + 1);
    let mut min_distance = radius;

    for feature in &layer.features {
        match &feature.geometry {
            DecodedGeometry::Point(p) => {
                let d = distance_2d(x, y, p.x as f64, p.y as f64);
                if d <= min_distance {
                    min_distance = d;
                    results.push(MvtFeatureQueryResult {
                        id: feature.id,
                        geometry_type: feature.geometry_type,
                        geometry: Vec::new(),
                        properties: feature.properties.iter()
                            .map(|(k, v)| (k.as_str(), v.to_string_value()))
                            .collect(),
                        distance: d,
                    });
                }
            }
            DecodedGeometry::MultiPoint(pts) => {
                for p in pts {
                    let d = distance_2d(x, y, p.x as f64, p.y as f64);
                    if d <= min_distance {
                        min_distance = d;
                        results.push(MvtFeatureQueryResult {
                            id: feature.id,
                            geometry_type: feature.geometry_type,
                            geometry: Vec::new(),
                            properties: feature.properties.iter()
                                .map(|(k, v)| (k.as_str(), v.to_string_value()))
                                .collect(),
                            distance: d,
                        });
                    }
                }
            }
            DecodedGeometry::LineString(pts) => {
                let mut closest = f64::MAX;
                for p in pts {
                    let d = distance_2d(x, y, p.x as f64, p.y as f64);
                    if d < closest {
                        closest = d;
                    }
                }
                if closest <= min_distance {
                    min_distance = closest;
                    results.push(MvtFeatureQueryResult {
                        id: feature.id,
                        geometry_type: feature.geometry_type,
                        geometry: Vec::new(),
                        properties: feature.properties.iter()
                            .map(|(k, v)| (k.as_str(), v.to_string_value()))
                            .collect(),
                        distance: closest,
                    });
                }
            }
            DecodedGeometry::Polygon(rings) | DecodedGeometry::MultiPolygon(rings) => {
                // 实现多边形的点包含测试
                for ring in rings {
                    if ring.len() >= 3 && point_in_polygon(x, y, ring) {
                        results.push(MvtFeatureQueryResult {
                            id: feature.id,
                            geometry_type: feature.geometry_type,
                            geometry: Vec::new(),
                            properties: feature.properties.iter()
                                .map(|(k, v)| (k.as_str(), v.to_string_value()))
                                .collect(),
                            distance: 0.0,
                        });
                        break;
                    }
                }
            }
            _ => {}
        }
    }

    results
}

/// 检查点是否在多边形内（射线法）
fn point_in_polygon(x: f64, y: f64, ring: &[RawPoint]) -> bool {
    let mut inside = false;
    let n = ring.len();
    if n < 3 {
        return false;
    }
    
    let mut j = n - 1;
    for i in 0..n {
        let xi = ring[i].x as f64;
        let yi = ring[i].y as f64;
        let xj = ring[j].x as f64;
        let yj = ring[j].y as f64;
        
        if ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi) + xi) {
            inside = !inside;
        }
        j = i;
    }
    
    inside
}

/// 2D 欧几里得距离
fn distance_2d(x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    ((x1 - x2).powi(2) + (y1 - y2).powi(2)).sqrt()
}

/// 图层渲染数据
#[derive(Debug, Clone)]
pub struct LayerRenderData {
    /// 层名称
    pub name: String,
    /// 几何类型
    pub geometry_type: GeometryType,
    /// 所有几何点（已转换为 Cartesian3）
    pub points: Vec<Cartesian3>,
    /// 属性
    pub properties: Vec<HashMap<String, String>>,
}

impl LayerRenderData {
    /// 创建新的渲染数据
    pub fn new(name: String, geometry_type: GeometryType) -> Self {
        Self {
            name,
            geometry_type,
            points: Vec::new(),
            properties: Vec::new(),
        }
    }
    
    /// 预分配容量
    pub fn with_capacity(name: String, geometry_type: GeometryType, features: usize, avg_points: usize) -> Self {
        Self {
            name,
            geometry_type,
            points: Vec::with_capacity(features * avg_points),
            properties: Vec::with_capacity(features),
        }
    }
}

/// 将图层转换为渲染数据
pub fn layer_to_render_data(
    layer: &MvtLayer,
    tile_x: u32,
    tile_y: u32,
    zoom: u32,
) -> Option<LayerRenderData> {
    // 预分配容量
    let mut all_points = Vec::with_capacity(layer.features.len() * 4);
    let mut all_properties = Vec::with_capacity(layer.features.len());

    for feature in &layer.features {
        let points = MvtLayerHandler::decode_geometry(
            &feature.geometry,
            tile_x,
            tile_y,
            zoom,
            layer.extent,
        );
        
        all_points.extend(points);
        
        let props: HashMap<String, String> = feature.properties.iter()
            .map(|(k, v)| (k.to_string(), v.to_string_value()))
            .collect();
        all_properties.push(props);
    }

    if all_points.is_empty() {
        return None;
    }

    Some(LayerRenderData {
        name: layer.name.clone(),
        geometry_type: GeometryType::Unknown,
        points: all_points,
        properties: all_properties,
    })
}

/// 图层统计信息
#[derive(Debug, Clone, Default)]
pub struct LayerStatistics {
    /// 要素数量
    pub feature_count: usize,
    /// 按类型统计
    pub geometry_counts: HashMap<GeometryType, usize>,
    /// 属性列表
    pub properties: HashMap<String, String>,
}

impl LayerStatistics {
    /// 从图层计算统计信息
    pub fn from_layer(layer: &MvtLayer) -> Self {
        let mut stats = Self::default();
        stats.feature_count = layer.features.len();

        // 预分配 geometry_counts
        let mut geom_counts = HashMap::with_capacity(8);
        for feature in &layer.features {
            *geom_counts.entry(feature.geometry_type).or_insert(0) += 1;
        }
        stats.geometry_counts = geom_counts;

        // 收集属性名称 - 使用 with_capacity 优化
        let mut props = HashMap::with_capacity(layer.features.len().min(50));
        for feature in &layer.features {
            for (key, val) in &feature.properties {
                props.insert(key.as_str(), val.to_string_value());
            }
        }
        stats.properties = props;

        stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filter() {
        let mut props = HashMap::new();
        props.insert("class".to_string(), super::super::decoder::MvtValue::String("road".to_string()));
        props.insert("name".to_string(), super::super::decoder::MvtValue::String("Main St".to_string()));

        let filter = LayerFilter::new()
            .eq("class", "road")
            .contains("name", "Main");

        assert!(filter.matches(&props));
    }

    #[test]
    fn test_distance() {
        let d = distance_2d(0.0, 0.0, 3.0, 4.0);
        assert!((d - 5.0).abs() < 0.001);
    }
}