//! GeoJSON 加载器
//!
//! 从文件/URL 加载 GeoJSON 并转换为 Bevy 实体

use bevy::prelude::*;
use std::path::Path;
use crate::core::Cartesian3;
use crate::geometry::{PointGeometry, LineGeometry, PolygonGeometry, Label};
use super::parser::{GeoJson, GeoJsonParser, ParsedGeometry};

/// GeoJSON 加载结果
#[derive(Debug, Clone, Resource)]
pub struct GeoJsonLoadResult {
    /// 加载的实体数量
    pub point_count: usize,
    pub line_count: usize,
    pub polygon_count: usize,
    /// 实体列表
    pub entities: Vec<Entity>,
}

/// GeoJSON 加载器配置
#[derive(Component, Debug, Clone)]
pub struct GeoJsonLoader {
    /// 源路径（文件路径或 URL）
    pub source: GeoJsonSource,
    /// 加载后是否自动创建实体
    pub auto_spawn: bool,
    /// 默认点颜色
    pub default_point_color: Color,
    /// 默认线颜色
    pub default_line_color: Color,
    /// 默认面颜色
    pub default_polygon_color: Color,
    /// 默认高度偏移（米）
    pub height_offset: f64,
    /// 是否加载属性作为标签
    pub load_labels: bool,
    /// 标签字段名
    pub label_field: Option<String>,
}

impl Default for GeoJsonLoader {
    fn default() -> Self {
        Self {
            source: GeoJsonSource::File(String::new()),
            auto_spawn: true,
            default_point_color: Color::RED,
            default_line_color: Color::BLUE,
            default_polygon_color: Color::rgba(0.0, 1.0, 0.0, 0.5),
            height_offset: 0.0,
            load_labels: false,
            label_field: None,
        }
    }
}

/// GeoJSON 数据源
#[derive(Debug, Clone)]
pub enum GeoJsonSource {
    /// 文件路径
    File(String),
    /// URL
    Url(String),
    /// 内联 JSON
    Inline(String),
}

impl GeoJsonLoader {
    /// 从文件路径创建加载器
    pub fn from_file(path: impl Into<String>) -> Self {
        Self {
            source: GeoJsonSource::File(path.into()),
            ..default()
        }
    }

    /// 从 URL 创建加载器
    pub fn from_url(url: impl Into<String>) -> Self {
        Self {
            source: GeoJsonSource::Url(url.into()),
            ..default()
        }
    }

    /// 从内联 JSON 创建加载器
    pub fn from_json(json: impl Into<String>) -> Self {
        Self {
            source: GeoJsonSource::Inline(json.into()),
            ..default()
        }
    }

    /// 设置默认点颜色
    pub fn with_point_color(mut self, color: Color) -> Self {
        self.default_point_color = color;
        self
    }

    /// 设置默认线颜色
    pub fn with_line_color(mut self, color: Color) -> Self {
        self.default_line_color = color;
        self
    }

    /// 设置默认面颜色
    pub fn with_polygon_color(mut self, color: Color) -> Self {
        self.default_polygon_color = color;
        self
    }

    /// 设置高度偏移
    pub fn with_height_offset(mut self, offset: f64) -> Self {
        self.height_offset = offset;
        self
    }

    /// 启用标签
    pub fn with_labels(mut self, field: impl Into<String>) -> Self {
        self.load_labels = true;
        self.label_field = Some(field.into());
        self
    }
}

/// GeoJSON 加载系统
#[derive(Component)]
pub struct GeoJsonLoadingState {
    pub is_loading: bool,
    pub is_complete: bool,
    pub error: Option<String>,
    pub result: Option<GeoJsonLoadResult>,
}

impl Default for GeoJsonLoadingState {
    fn default() -> Self {
        Self {
            is_loading: false,
            is_complete: false,
            error: None,
            result: None,
        }
    }
}

/// 加载 GeoJSON 数据的系统参数
pub struct GeoJsonLoadParams<'a> {
    pub source: &'a GeoJsonSource,
    pub loader: &'a GeoJsonLoader,
}

impl GeoJsonLoader {
    /// 加载 GeoJSON 数据
    pub fn load(&self) -> Result<String, String> {
        match &self.source {
            GeoJsonSource::File(path) => {
                std::fs::read_to_string(path)
                    .map_err(|e| format!("Failed to read file: {}", e))
            }
            GeoJsonSource::Url(url) => {
                // 同步加载（生产环境应使用异步）
                let response = ureq::get(url)
                    .call()
                    .map_err(|e| format!("Failed to fetch URL: {}", e))?;
                let mut body = String::new();
                response.into_reader().read_to_string(&mut body)
                    .map_err(|e| format!("Failed to read response: {}", e))?;
                Ok(body)
            }
            GeoJsonSource::Inline(json) => {
                Ok(json.clone())
            }
        }
    }

    /// 解析 GeoJSON
    pub fn parse(&self, json: &str) -> Result<GeoJson, String> {
        GeoJsonParser::parse(json)
    }

    /// 将解析结果转换为 Bevy 实体
    pub fn create_entities(
        &self,
        json: &str,
        commands: &mut Commands,
    ) -> Result<GeoJsonLoadResult, String> {
        let geojson = self.parse(json)?;
        
        // 预估实体数量，预分配容量
        let estimated_count = match &geojson {
            GeoJson::Geometry(_) => 1,
            GeoJson::Feature(_) => 1,
            GeoJson::FeatureCollection(c) => c.features.len(),
        };
        
        let mut entities = Vec::with_capacity(estimated_count);
        let mut point_count = 0;
        let mut line_count = 0;
        let mut polygon_count = 0;
        
        match &geojson {
            GeoJson::Geometry(geometry) => {
                let parsed = GeoJsonParser::parse_geometry(geometry)?;
                let entity = self.spawn_geometry(&parsed, None, commands);
                entities.push(entity);
                
                match &parsed {
                    ParsedGeometry::Point(_) => point_count = 1,
                    ParsedGeometry::LineString(_) => line_count = 1,
                    ParsedGeometry::Polygon { .. } => polygon_count = 1,
                    ParsedGeometry::MultiPoint(_) => point_count = 1,
                    ParsedGeometry::MultiLineString(_) => line_count = 1,
                    ParsedGeometry::MultiPolygon { .. } => polygon_count = 1,
                }
            }
            GeoJson::Feature(feature) => {
                if let Some(geometry) = &feature.geometry {
                    let parsed = GeoJsonParser::parse_geometry(geometry)?;
                    let entity = self.spawn_geometry(&parsed, Some(&feature.properties), commands);
                    entities.push(entity);
                    
                    match &parsed {
                        ParsedGeometry::Point(_) => point_count = 1,
                        ParsedGeometry::LineString(_) => line_count = 1,
                        ParsedGeometry::Polygon { .. } => polygon_count = 1,
                        _ => {}
                    }
                }
            }
            GeoJson::FeatureCollection(collection) => {
                for feature in &collection.features {
                    if let Some(geometry) = &feature.geometry {
                        let parsed = GeoJsonParser::parse_geometry(geometry)?;
                        let entity = self.spawn_geometry(&parsed, Some(&feature.properties), commands);
                        entities.push(entity);
                        
                        match &parsed {
                            ParsedGeometry::Point(_) => point_count += 1,
                            ParsedGeometry::LineString(_) => line_count += 1,
                            ParsedGeometry::Polygon { .. } => polygon_count += 1,
                            ParsedGeometry::MultiPoint(_) => point_count += 1,
                            ParsedGeometry::MultiLineString(_) => line_count += 1,
                            ParsedGeometry::MultiPolygon { polygons } => polygon_count += polygons.len(),
                        }
                    }
                }
            }
        }
        
        Ok(GeoJsonLoadResult {
            point_count,
            line_count,
            polygon_count,
            entities,
        })
    }

    fn spawn_geometry(
        &self,
        geometry: &ParsedGeometry,
        properties: Option<&serde_json::Map<String, serde_json::Value>>,
        commands: &mut Commands,
    ) -> Entity {
        let offset = self.height_offset;
        
        match geometry {
            ParsedGeometry::Point(position) => {
                let pos = *position + Cartesian3::new(0.0, 0.0, offset);
                let mut builder = commands.spawn((
                    PointGeometry::from_cartesian(pos)
                        .with_color(self.default_point_color),
                ));
                
                // 添加标签
                if self.load_labels {
                    if let Some(props) = properties {
                        if let Some(field) = &self.label_field {
                            if let Some(value) = props.get(field) {
                                let text = value.as_str().unwrap_or("");
                                if !text.is_empty() {
                                    builder.insert(Label::from_cartesian(text, pos));
                                }
                            }
                        }
                    }
                }
                
                builder.id()
            }
            ParsedGeometry::LineString(positions) => {
                let adjusted: Vec<Cartesian3> = positions
                    .iter()
                    .map(|p| *p + Cartesian3::new(0.0, 0.0, offset))
                    .collect();
                commands.spawn(
                    LineGeometry::from_cartesian(adjusted)
                        .with_color(self.default_line_color)
                ).id()
            }
            ParsedGeometry::Polygon { exterior, holes } => {
                let adjusted_exterior: Vec<Cartesian3> = exterior
                    .iter()
                    .map(|p| *p + Cartesian3::new(0.0, 0.0, offset))
                    .collect();
                let adjusted_holes: Vec<Vec<Cartesian3>> = holes
                    .iter()
                    .map(|hole| {
                        hole.iter()
                            .map(|p| *p + Cartesian3::new(0.0, 0.0, offset))
                            .collect()
                    })
                    .collect();
                
                let mut polygon = PolygonGeometry::from_cartesian(adjusted_exterior)
                    .with_fill_color(self.default_polygon_color);
                
                for hole in adjusted_holes {
                    polygon.add_hole(self.cartesian_to_coords(&hole));
                }
                
                commands.spawn(polygon).id()
            }
            ParsedGeometry::MultiPoint(positions) => {
                let mut entities = Vec::with_capacity(positions.len());
                for (i, pos) in positions.iter().enumerate() {
                    let adjusted = *pos + Cartesian3::new(0.0, 0.0, offset);
                    entities.push(
                        commands.spawn(
                            PointGeometry::from_cartesian(adjusted)
                                .with_color(self.default_point_color)
                        ).id()
                    );
                }
                entities.first().copied().unwrap_or(Entity::PLACEHOLDER)
            }
            ParsedGeometry::MultiLineString(lines) => {
                let mut all_entities = Vec::with_capacity(lines.len());
                for (i, line) in lines.iter().enumerate() {
                    let adjusted: Vec<Cartesian3> = line
                        .iter()
                        .map(|p| *p + Cartesian3::new(0.0, 0.0, offset))
                        .collect();
                    all_entities.push(
                        commands.spawn(
                            LineGeometry::from_cartesian(adjusted)
                                .with_color(self.default_line_color)
                        ).id()
                    );
                }
                all_entities.first().copied().unwrap_or(Entity::PLACEHOLDER)
            }
            ParsedGeometry::MultiPolygon { polygons: polys } => {
                let mut all_entities = Vec::with_capacity(polys.len());
                for poly in polys {
                    let adjusted_exterior: Vec<Cartesian3> = poly.exterior
                        .iter()
                        .map(|p| *p + Cartesian3::new(0.0, 0.0, offset))
                        .collect();
                    let adjusted_holes: Vec<Vec<Cartesian3>> = poly.holes
                        .iter()
                        .map(|hole| {
                            hole.iter()
                                .map(|p| *p + Cartesian3::new(0.0, 0.0, offset))
                                .collect()
                        })
                        .collect();
                    
                    let mut polygon = PolygonGeometry::from_cartesian(adjusted_exterior)
                        .with_fill_color(self.default_polygon_color);
                    
                    for hole in adjusted_holes {
                        polygon.add_hole(self.cartesian_to_coords(&hole));
                    }
                    
                    all_entities.push(commands.spawn(polygon).id());
                }
                all_entities.first().copied().unwrap_or(Entity::PLACEHOLDER)
            }
        }
    }

    fn cartesian_to_coords(&self, positions: &[Cartesian3]) -> Vec<(f64, f64, f64)> {
        positions.iter()
            .map(|p| crate::core::WGS84.cartesian_to_geodetic(*p))
            .map(|(lat, lon, h)| (lat.to_degrees(), lon.to_degrees(), h))
            .collect()
    }
}

/// 便捷函数：从文件加载并创建实体
pub fn load_geojson_file(
    path: &str,
    commands: &mut Commands,
) -> Result<GeoJsonLoadResult, String> {
    let loader = GeoJsonLoader::from_file(path);
    let json = loader.load()?;
    loader.create_entities(&json, commands)
}

/// 便捷函数：从 URL 加载并创建实体
pub fn load_geojson_url(
    url: &str,
    commands: &mut Commands,
) -> Result<GeoJsonLoadResult, String> {
    let loader = GeoJsonLoader::from_url(url);
    let json = loader.load()?;
    loader.create_entities(&json, commands)
}

/// 便捷函数：从内联 JSON 创建实体
pub fn load_geojson_json(
    json: &str,
    commands: &mut Commands,
) -> Result<GeoJsonLoadResult, String> {
    let loader = GeoJsonLoader::from_json(json);
    loader.create_entities(json, commands)
}