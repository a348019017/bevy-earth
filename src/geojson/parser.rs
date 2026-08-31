//! GeoJSON 解析器
//!
//! 支持 Point/LineString/Polygon/MultiPoint/MultiLineString/MultiPolygon/FeatureCollection

use serde::{Deserialize, Serialize};
use crate::core::{Cartesian3, WGS84};

/// GeoJSON 类型
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GeoJsonType {
    Point,
    LineString,
    Polygon,
    MultiPoint,
    MultiLineString,
    MultiPolygon,
    GeometryCollection,
    Feature,
    FeatureCollection,
}

/// GeoJSON 坐标（经度, 纬度, 高度）
pub type GeoJsonCoordinate = [f64; 3];
pub type GeoJsonCoordinates = Vec<GeoJsonCoordinate>;
pub type GeoJsonRing = Vec<GeoJsonCoordinate>;
pub type GeoJsonRings = Vec<GeoJsonRing>;

/// GeoJSON Geometry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeoJsonGeometry {
    #[serde(rename = "type")]
    pub geometry_type: GeoJsonType,
    pub coordinates: serde_json::Value,
}

/// GeoJSON Feature
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeoJsonFeature {
    #[serde(rename = "type")]
    pub feature_type: GeoJsonType,
    pub geometry: Option<GeoJsonGeometry>,
    pub properties: serde_json::Map<String, serde_json::Value>,
    pub id: Option<serde_json::Value>,
}

/// GeoJSON FeatureCollection
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeoJsonFeatureCollection {
    #[serde(rename = "type")]
    pub collection_type: GeoJsonType,
    pub features: Vec<GeoJsonFeature>,
}

/// GeoJSON 根对象
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GeoJson {
    Geometry(GeoJsonGeometry),
    Feature(GeoJsonFeature),
    FeatureCollection(GeoJsonFeatureCollection),
}

/// 解析后的几何体
#[derive(Debug, Clone)]
pub enum ParsedGeometry {
    Point(Cartesian3),
    LineString(Vec<Cartesian3>),
    Polygon {
        exterior: Vec<Cartesian3>,
        holes: Vec<Vec<Cartesian3>>,
    },
    MultiPoint(Vec<Cartesian3>),
    MultiLineString(Vec<Vec<Cartesian3>>),
    MultiPolygon {
        polygons: Vec<PolygonGeometryData>,
    },
}

/// 多边形数据
#[derive(Debug, Clone)]
pub struct PolygonGeometryData {
    pub exterior: Vec<Cartesian3>,
    pub holes: Vec<Vec<Cartesian3>>,
}

/// GeoJSON 解析器
pub struct GeoJsonParser;

impl GeoJsonParser {
    /// 解析 GeoJSON 字符串
    pub fn parse(json: &str) -> Result<GeoJson, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }

    /// 解析坐标数组为 Cartesian3
    pub fn parse_coordinate(coord: &GeoJsonCoordinate) -> Cartesian3 {
        let lon = coord[0].to_radians();
        let lat = coord[1].to_radians();
        let height = coord.get(2).copied().unwrap_or(0.0);
        WGS84.geodetic_to_cartesian(lat, lon, height)
    }

    /// 解析坐标数组
    pub fn parse_coordinates(coords: &[GeoJsonCoordinate]) -> Vec<Cartesian3> {
        coords.iter().map(Self::parse_coordinate).collect()
    }

    /// 解析 Point
    pub fn parse_point(coord: &GeoJsonCoordinate) -> ParsedGeometry {
        ParsedGeometry::Point(Self::parse_coordinate(coord))
    }

    /// 解析 LineString
    pub fn parse_line_string(coords: &[GeoJsonCoordinate]) -> ParsedGeometry {
        ParsedGeometry::LineString(Self::parse_coordinates(coords))
    }

    /// 解析 Polygon
    pub fn parse_polygon(rings: &[GeoJsonRing]) -> ParsedGeometry {
        if rings.is_empty() {
            return ParsedGeometry::Polygon {
                exterior: Vec::with_capacity(0),
                holes: Vec::with_capacity(0),
            };
        }

        let exterior = Self::parse_coordinates(&rings[0]);
        let holes: Vec<Vec<Cartesian3>> = rings[1..]
            .iter()
            .map(|ring| Self::parse_coordinates(ring))
            .collect();

        ParsedGeometry::Polygon { exterior, holes }
    }

    /// 解析 MultiPoint
    pub fn parse_multi_point(coords: &[GeoJsonCoordinate]) -> ParsedGeometry {
        ParsedGeometry::MultiPoint(Self::parse_coordinates(coords))
    }

    /// 解析 MultiLineString
    pub fn parse_multi_line_string(lines: &[Vec<GeoJsonCoordinate>]) -> ParsedGeometry {
        let line_strings: Vec<Vec<Cartesian3>> = lines
            .iter()
            .map(|coords| Self::parse_coordinates(coords))
            .collect();
        ParsedGeometry::MultiLineString(line_strings)
    }

    /// 解析 MultiPolygon
    pub fn parse_multi_polygon(polygons: &[Vec<GeoJsonRing>]) -> ParsedGeometry {
        let parsed: Vec<PolygonGeometryData> = polygons
            .iter()
            .map(|rings| {
                if rings.is_empty() {
                    return PolygonGeometryData {
                        exterior: Vec::with_capacity(0),
                        holes: Vec::with_capacity(0),
                    };
                }
                let exterior = Self::parse_coordinates(&rings[0]);
                let holes: Vec<Vec<Cartesian3>> = rings[1..]
                    .iter()
                    .map(|ring| Self::parse_coordinates(ring))
                    .collect();
                PolygonGeometryData { exterior, holes }
            })
            .collect();

        ParsedGeometry::MultiPolygon { polygons: parsed }
    }

    /// 解析几何体
    pub fn parse_geometry(geometry: &GeoJsonGeometry) -> Result<ParsedGeometry, String> {
        match geometry.geometry_type {
            GeoJsonType::Point => {
                let coords = geometry.coordinates.as_array()
                    .ok_or("Point coordinates must be an array")?;
                if coords.len() < 2 {
                    return Err("Point requires at least 2 coordinates".to_string());
                }
                let coord = [
                    coords[0].as_f64().ok_or("Invalid longitude")?,
                    coords[1].as_f64().ok_or("Invalid latitude")?,
                    coords.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0),
                ];
                Ok(Self::parse_point(&coord))
            }
            GeoJsonType::LineString => {
                let coords = geometry.coordinates.as_array()
                    .ok_or("LineString coordinates must be an array")?;
                let parsed: Vec<GeoJsonCoordinate> = coords.iter()
                    .filter_map(|c| {
                        let arr = c.as_array()?;
                        if arr.len() >= 2 {
                            Some([
                                arr[0].as_f64()?,
                                arr[1].as_f64()?,
                                arr.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0),
                            ])
                        } else {
                            None
                        }
                    })
                    .collect();
                Ok(Self::parse_line_string(&parsed))
            }
            GeoJsonType::Polygon => {
                let rings = geometry.coordinates.as_array()
                    .ok_or("Polygon coordinates must be an array of rings")?;
                let parsed: Vec<GeoJsonRing> = rings.iter()
                    .filter_map(|ring| {
                        let arr = ring.as_array()?;
                        Some(arr.iter().filter_map(|c| {
                            let coord = c.as_array()?;
                            if coord.len() >= 2 {
                                Some([
                                    coord[0].as_f64()?,
                                    coord[1].as_f64()?,
                                    coord.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0),
                                ])
                            } else {
                                None
                            }
                        }).collect())
                    })
                    .collect();
                Ok(Self::parse_polygon(&parsed))
            }
            GeoJsonType::MultiPoint => {
                let coords = geometry.coordinates.as_array()
                    .ok_or("MultiPoint coordinates must be an array")?;
                let parsed: Vec<GeoJsonCoordinate> = coords.iter()
                    .filter_map(|c| {
                        let arr = c.as_array()?;
                        if arr.len() >= 2 {
                            Some([
                                arr[0].as_f64()?,
                                arr[1].as_f64()?,
                                arr.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0),
                            ])
                        } else {
                            None
                        }
                    })
                    .collect();
                Ok(Self::parse_multi_point(&parsed))
            }
            GeoJsonType::MultiLineString => {
                let lines = geometry.coordinates.as_array()
                    .ok_or("MultiLineString coordinates must be an array")?;
                let parsed: Vec<Vec<GeoJsonCoordinate>> = lines.iter()
                    .map(|line| {
                        line.as_array().map(|arr| {
                            arr.iter().filter_map(|c| {
                                let coord = c.as_array()?;
                                if coord.len() >= 2 {
                                    Some([
                                        coord[0].as_f64()?,
                                        coord[1].as_f64()?,
                                        coord.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0),
                                    ])
                                } else {
                                    None
                                }
                            }).collect()
                        }).unwrap_or_default()
                    })
                    .collect();
                Ok(Self::parse_multi_line_string(&parsed))
            }
            GeoJsonType::MultiPolygon => {
                let polygons = geometry.coordinates.as_array()
                    .ok_or("MultiPolygon coordinates must be an array")?;
                let parsed: Vec<Vec<GeoJsonRing>> = polygons.iter()
                    .map(|poly| {
                        poly.as_array().map(|rings| {
                            rings.iter().map(|ring| {
                                ring.as_array().map(|arr| {
                                    arr.iter().filter_map(|c| {
                                        let coord = c.as_array()?;
                                        if coord.len() >= 2 {
                                            Some([
                                                coord[0].as_f64()?,
                                                coord[1].as_f64()?,
                                                coord.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0),
                                            ])
                                        } else {
                                            None
                                        }
                                    }).collect()
                                }).unwrap_or_default()
                            }).collect()
                        }).unwrap_or_default()
                    })
                    .collect();
                Ok(Self::parse_multi_polygon(&parsed))
            }
            _ => Err(format!("Unsupported geometry type: {:?}", geometry.geometry_type)),
        }
    }

    /// 解析 Feature
    pub fn parse_feature(feature: &GeoJsonFeature) -> Result<(ParsedGeometry, serde_json::Map<String, serde_json::Value>), String> {
        let geometry = feature.geometry.as_ref()
            .ok_or("Feature must have a geometry")?;
        let parsed = Self::parse_geometry(geometry)?;
        Ok((parsed, feature.properties.clone()))
    }

    /// 解析 FeatureCollection
    pub fn parse_feature_collection(collection: &GeoJsonFeatureCollection) -> Vec<(ParsedGeometry, serde_json::Map<String, serde_json::Value>)> {
        collection.features.iter()
            .filter_map(|f| Self::parse_feature(f).ok())
            .collect()
    }
}

/// 坐标转换工具
pub struct CoordinateTransform;

impl CoordinateTransform {
    /// WGS84 转地心坐标
    pub fn wgs84_to_cartesian(lat: f64, lon: f64, height: f64) -> Cartesian3 {
        WGS84.geodetic_to_cartesian(lat.to_radians(), lon.to_radians(), height)
    }

    /// 地心坐标转 WGS84
    pub fn cartesian_to_wgs84(position: Cartesian3) -> (f64, f64, f64) {
        let (lat, lon, height) = WGS84.cartesian_to_geodetic(position);
        (lat.to_degrees(), lon.to_degrees(), height)
    }

    /// 批量转换
    pub fn wgs84_batch_to_cartesian(coords: &[(f64, f64, f64)]) -> Vec<Cartesian3> {
        coords.iter()
            .map(|(lat, lon, h)| Self::wgs84_to_cartesian(*lat, *lon, *h))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_point() {
        let json = r#"{
            "type": "Point",
            "coordinates": [102.0, 0.5, 100.0]
        }"#;
        
        if let Ok(GeoJson::Geometry(geom)) = GeoJsonParser::parse(json) {
            if let Ok(ParsedGeometry::Point(pos)) = GeoJsonParser::parse_geometry(&geom) {
                assert!(pos.length() > 0.0);
            } else {
                panic!("Failed to parse geometry");
            }
        } else {
            panic!("Failed to parse geojson");
        }
    }

    #[test]
    fn test_parse_line_string() {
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
                assert_eq!(points.len(), 3);
            } else {
                panic!("Failed to parse geometry");
            }
        } else {
            panic!("Failed to parse geojson");
        }
    }
}