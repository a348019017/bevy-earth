//! MVT 瓦片解析器
//!
//! 手动解析 Mapbox Vector Tile (MVT) 格式的 .mvt/.pbf 文件
//! 支持解析 layers, features, geometry
//! 支持 Point, LineString, Polygon 类型
//!
//! MVT 使用 Protocol Buffers 格式，参考规范：
//! https://github.com/mapbox/vector-tile-spec/tree/master/2.1

use std::collections::HashMap;
use thiserror::Error;

/// MVT 默认扩展（瓦片坐标范围）
pub const DEFAULT_EXTENT: u32 = 4096;

/// MVT 默认版本号
pub const DEFAULT_VERSION: i32 = 2;

/// MVT protobuf 字段编号
mod field {
    pub const TILE_LAYERS: u32 = 3;
    pub const LAYER_NAME: u32 = 1;
    pub const LAYER_VERSION: u32 = 2;
    pub const LAYER_FEATURES: u32 = 3;
    pub const LAYER_KEYS: u32 = 4;
    pub const LAYER_VALUES: u32 = 5;
    pub const LAYER_EXTENT: u32 = 6;
    pub const FEATURE_ID: u32 = 1;
    pub const FEATURE_TAGS: u32 = 2;
    pub const FEATURE_TYPE: u32 = 3;
    pub const FEATURE_GEOMETRY: u32 = 4;
    pub const VALUE_STRING: u32 = 1;
    pub const VALUE_FLOAT: u32 = 2;
    pub const VALUE_DOUBLE: u32 = 3;
    pub const VALUE_INT: u32 = 4;
    pub const VALUE_UINT: u32 = 5;
    pub const VALUE_SINT: u32 = 6;
    pub const VALUE_BOOL: u32 = 7;
}

/// MVT 解析错误
#[derive(Error, Debug)]
pub enum MvtError {
    #[error("Failed to parse protobuf: {0}")]
    ProtobufError(String),
    
    #[error("Invalid geometry command: {0}")]
    InvalidGeometry(String),
    
    #[error("Invalid parameter: {0}")]
    InvalidParameter(String),
    
    #[error("Feature not found: {0}")]
    FeatureNotFound(String),
    
    #[error("Layer not found: {0}")]
    LayerNotFound(String),
    
    #[error("EOF reached prematurely")]
    Eof,
}

/// 几何类型（对应 MVT geometry_type）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeometryType {
    Unknown,
    Point,
    LineString,
    Polygon,
}

impl From<i32> for GeometryType {
    fn from(v: i32) -> Self {
        match v {
            1 => GeometryType::Point,
            2 => GeometryType::LineString,
            3 => GeometryType::Polygon,
            _ => GeometryType::Unknown,
        }
    }
}

/// 命令类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    MoveTo = 1,
    LineTo = 2,
    ClosePath = 7,
}

/// 解码后的几何体坐标（相对于瓦片的坐标 0-4096）
#[derive(Debug, Clone)]
pub struct RawPoint {
    pub x: i32,
    pub y: i32,
}

impl RawPoint {
    /// 转换为墨卡托坐标（0-1）
    #[must_use]
    pub fn to_mercator(&self, extent: u32) -> (f64, f64) {
        (self.x as f64 / extent as f64, self.y as f64 / extent as f64)
    }
}

/// 解码后的几何体
#[derive(Debug, Clone)]
pub enum DecodedGeometry {
    Point(RawPoint),
    MultiPoint(Vec<RawPoint>),
    LineString(Vec<RawPoint>),
    MultiLineString(Vec<Vec<RawPoint>>),
    Polygon(Vec<Vec<RawPoint>>),
    MultiPolygon(Vec<Vec<Vec<RawPoint>>>),
}

impl DecodedGeometry {
    /// 获取所有点
    #[must_use]
    pub fn points(&self) -> Vec<&RawPoint> {
        match self {
            DecodedGeometry::Point(p) => vec![p],
            DecodedGeometry::MultiPoint(points) => points.iter().collect(),
            DecodedGeometry::LineString(points) => points.iter().collect(),
            DecodedGeometry::MultiLineString(lines) => lines.iter().flat_map(|p| p.iter()).collect(),
            DecodedGeometry::Polygon(rings) => rings.iter().flat_map(|r| r.iter()).collect(),
            DecodedGeometry::MultiPolygon(polys) => polys.iter().flat_map(|r| r.iter().flat_map(|p| p.iter())).collect(),
        }
    }

    /// 判断是否为空
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            DecodedGeometry::Point(p) => p.x == 0 && p.y == 0,
            DecodedGeometry::MultiPoint(points) => points.is_empty(),
            DecodedGeometry::LineString(points) => points.is_empty(),
            DecodedGeometry::MultiLineString(lines) => lines.is_empty(),
            DecodedGeometry::Polygon(rings) => rings.is_empty(),
            DecodedGeometry::MultiPolygon(polys) => polys.is_empty(),
        }
    }
}

/// MVT Feature
#[derive(Debug, Clone)]
pub struct MvtFeature {
    pub id: Option<u64>,
    pub geometry_type: GeometryType,
    pub geometry: DecodedGeometry,
    pub properties: HashMap<String, MvtValue>,
}

/// MVT 属性值
#[derive(Debug, Clone, PartialEq)]
pub enum MvtValue {
    String(String),
    Float(f32),
    Double(f64),
    Int64(i64),
    Uint64(u64),
    Sint64(i64),
    Bool(bool),
}

impl MvtValue {
    /// 获取字符串值
    #[must_use]
    pub fn as_string(&self) -> Option<&str> {
        match self {
            MvtValue::String(s) => Some(s),
            _ => None,
        }
    }

    /// 获取数值
    #[must_use]
    pub fn as_number(&self) -> Option<f64> {
        match self {
            MvtValue::Float(f) => Some(*f as f64),
            MvtValue::Double(d) => Some(*d),
            MvtValue::Int64(i) => Some(*i as f64),
            MvtValue::Uint64(u) => Some(*u as f64),
            MvtValue::Sint64(i) => Some(*i as f64),
            _ => None,
        }
    }

    /// 获取布尔值
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            MvtValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// 转为字符串
    #[must_use]
    pub fn to_string_value(&self) -> String {
        match self {
            MvtValue::String(s) => s.clone(),
            MvtValue::Float(f) => f.to_string(),
            MvtValue::Double(d) => d.to_string(),
            MvtValue::Int64(i) => i.to_string(),
            MvtValue::Uint64(u) => u.to_string(),
            MvtValue::Sint64(i) => i.to_string(),
            MvtValue::Bool(b) => b.to_string(),
        }
    }
}

/// MVT Layer
#[derive(Debug, Clone)]
pub struct MvtLayer {
    pub name: String,
    pub version: i32,
    pub extent: u32,
    pub features: Vec<MvtFeature>,
}

impl MvtLayer {
    /// 获取指定名称的要素
    #[must_use]
    pub fn feature(&self, id: u64) -> Option<&MvtFeature> {
        self.features.iter().find(|f| f.id == Some(id))
    }

    /// 按属性过滤要素
    #[must_use]
    pub fn filter<F>(&self, predicate: F) -> Vec<&MvtFeature>
    where
        F: Fn(&MvtValue) -> bool,
    {
        self.features.iter()
            .filter(|f| f.properties.values().any(&predicate))
            .collect()
    }
}

/// MVT 瓦片（包含所有层）
#[derive(Debug, Clone)]
pub struct MvtTile {
    pub layers: Vec<MvtLayer>,
}

impl MvtTile {
    /// 获取指定名称的层
    #[must_use]
    pub fn layer(&self, name: &str) -> Option<&MvtLayer> {
        self.layers.iter().find(|l| l.name == name)
    }

    /// 获取所有层名称
    #[must_use]
    pub fn layer_names(&self) -> Vec<&str> {
        self.layers.iter().map(|l| l.name.as_str()).collect()
    }
}

/// Protobuf 读取器
struct ProtobufReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ProtobufReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    #[must_use]
    fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    fn read_byte(&mut self) -> Result<u8, MvtError> {
        if self.pos >= self.data.len() {
            return Err(MvtError::Eof);
        }
        let b = self.data[self.pos];
        self.pos += 1;
        Ok(b)
    }

    /// 读取 varint（可变长整数）
    fn read_varint(&mut self) -> Result<u64, MvtError> {
        let mut result: u64 = 0;
        let mut shift = 0;
        
        loop {
            if self.pos >= self.data.len() {
                return Err(MvtError::Eof);
            }
            let byte = self.data[self.pos];
            self.pos += 1;
            
            result |= ((byte & 0x7F) as u64) << shift;
            
            if byte & 0x80 == 0 {
                break;
            }
            shift += 7;
            
            if shift > 63 {
                return Err(MvtError::ProtobufError("Varint too long".to_string()));
            }
        }
        
        Ok(result)
    }

    /// 读取有符号 varint（ZigZag 编码）
    fn read_sint(&mut self) -> Result<i64, MvtError> {
        let u = self.read_varint()?;
        let mut v = (u >> 1) as i64;
        if u & 1 != 0 {
            v = !v;
        }
        Ok(v)
    }

    /// 读取 32 位固定长度数据
    fn read_fixed32(&mut self) -> Result<u32, MvtError> {
        if self.remaining() < 4 {
            return Err(MvtError::Eof);
        }
        let mut bytes = [0u8; 4];
        bytes.copy_from_slice(&self.data[self.pos..self.pos + 4]);
        self.pos += 4;
        Ok(u32::from_le_bytes(bytes))
    }

    /// 读取 64 位固定长度数据
    fn read_fixed64(&mut self) -> Result<u64, MvtError> {
        if self.remaining() < 8 {
            return Err(MvtError::Eof);
        }
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&self.data[self.pos..self.pos + 8]);
        self.pos += 8;
        Ok(u64::from_le_bytes(bytes))
    }

    /// 读取 length-delimited 数据
    fn read_length_delimited(&mut self) -> Result<&'a [u8], MvtError> {
        let len = self.read_varint()? as usize;
        if self.remaining() < len {
            return Err(MvtError::Eof);
        }
        let result = &self.data[self.pos..self.pos + len];
        self.pos += len;
        Ok(result)
    }

    /// 读取消息字段
    fn read_field(&mut self) -> Result<Option<(u32, FieldValue)>, MvtError> {
        if self.pos >= self.data.len() {
            return Ok(None);
        }

        let tag = self.read_varint()?;
        let field_number = (tag >> 3) as u32;
        let wire_type = (tag & 0x7) as u32;

        let value = match wire_type {
            0 => { // Varint
                FieldValue::Varint(self.read_varint()?)
            }
            1 => { // 64-bit
                FieldValue::Fixed64(self.read_fixed64()?)
            }
            2 => { // Length-delimited
                FieldValue::LengthDelimited(self.read_length_delimited()?)
            }
            5 => { // 32-bit
                FieldValue::Fixed32(self.read_fixed32()?)
            }
            _ => {
                return Err(MvtError::ProtobufError(format!("Unknown wire type: {}", wire_type)));
            }
        };

        Ok(Some((field_number, value)))
    }
}

/// Protobuf 字段值
#[derive(Debug)]
enum FieldValue<'a> {
    Varint(u64),
    Fixed64(u64),
    Fixed32(u32),
    LengthDelimited(&'a [u8]),
}

/// MVT 解码器
pub struct MvtDecoder;

impl MvtDecoder {
    /// 解码 MVT 瓦片数据
    pub fn decode(data: &[u8]) -> Result<MvtTile, MvtError> {
        let mut reader = ProtobufReader::new(data);
        let mut layers = Vec::with_capacity(8);

        while let Some((field_number, value)) = reader.read_field()? {
            if field_number == field::TILE_LAYERS {
                if let FieldValue::LengthDelimited(layer_data) = value {
                    if let Ok(layer) = Self::decode_layer(layer_data) {
                        layers.push(layer);
                    }
                }
            }
        }

        Ok(MvtTile { layers })
    }

    /// 解码单个 Layer
    fn decode_layer(data: &[u8]) -> Result<MvtLayer, MvtError> {
        let mut reader = ProtobufReader::new(data);
        
        let mut name = String::new();
        let mut version = DEFAULT_VERSION;
        let mut extent = DEFAULT_EXTENT;
        let mut keys: Vec<String> = Vec::with_capacity(16);
        let mut values: Vec<MvtValue> = Vec::with_capacity(32);
        let mut features: Vec<MvtFeature> = Vec::with_capacity(64);

        while let Some((field_number, value)) = reader.read_field()? {
            match field_number {
                field::LAYER_NAME => {
                    if let FieldValue::LengthDelimited(d) = value {
                        name = String::from_utf8_lossy(d).to_string();
                    }
                }
                field::LAYER_VERSION => {
                    if let FieldValue::Varint(v) = value {
                        version = v as i32;
                    }
                }
                field::LAYER_EXTENT => {
                    if let FieldValue::Varint(e) = value {
                        extent = e as u32;
                    }
                }
                field::LAYER_KEYS => {
                    if let FieldValue::LengthDelimited(d) = value {
                        keys.push(String::from_utf8_lossy(d).to_string());
                    }
                }
                field::LAYER_VALUES => {
                    if let FieldValue::LengthDelimited(d) = value {
                        if let Ok(v) = Self::decode_value(d) {
                            values.push(v);
                        }
                    }
                }
                field::LAYER_FEATURES => {
                    if let FieldValue::LengthDelimited(d) = value {
                        if let Ok(feature) = Self::decode_feature(d, &keys, &values) {
                            features.push(feature);
                        }
                    }
                }
                _ => {}
            }
        }

        Ok(MvtLayer {
            name,
            version,
            extent,
            features,
        })
    }

    /// 解码单个 Feature
    fn decode_feature(data: &[u8], keys: &[String], values: &[MvtValue]) -> Result<MvtFeature, MvtError> {
        let mut reader = ProtobufReader::new(data);
        
        let mut id: Option<u64> = None;
        let mut tags: Vec<u64> = Vec::with_capacity(16);
        let mut geometry_type = GeometryType::Unknown;
        let mut geometry_commands: Vec<u32> = Vec::with_capacity(32);

        while let Some((field_number, value)) = reader.read_field()? {
            match field_number {
                field::FEATURE_ID => {
                    if let FieldValue::Varint(v) = value {
                        id = Some(v);
                    }
                }
                field::FEATURE_TAGS => {
                    if let FieldValue::LengthDelimited(d) = value {
                        let mut tag_reader = ProtobufReader::new(d);
                        while let Ok(Some((_, FieldValue::Varint(tag)))) = tag_reader.read_field() {
                            tags.push(tag);
                        }
                    }
                }
                field::FEATURE_TYPE => {
                    if let FieldValue::Varint(t) = value {
                        geometry_type = GeometryType::from(t as i32);
                    }
                }
                field::FEATURE_GEOMETRY => {
                    if let FieldValue::LengthDelimited(d) = value {
                        let mut geo_reader = ProtobufReader::new(d);
                        while let Ok(Some((_, FieldValue::Varint(cmd)))) = geo_reader.read_field() {
                            geometry_commands.push(cmd as u32);
                        }
                    }
                }
                _ => {}
            }
        }

        // 解析属性 - 预分配容量
        let mut properties = HashMap::with_capacity(tags.len() / 2);
        for chunk in tags.chunks(2) {
            if chunk.len() == 2 {
                let key_idx = chunk[0] as usize;
                let val_idx = chunk[1] as usize;
                if key_idx < keys.len() && val_idx < values.len() {
                    properties.insert(keys[key_idx].clone(), values[val_idx].clone());
                }
            }
        }

        // 解码几何体
        let geometry = Self::decode_geometry(&geometry_commands, geometry_type)?;

        Ok(MvtFeature {
            id,
            geometry_type,
            geometry,
            properties,
        })
    }

    /// 解码属性值
    fn decode_value(data: &[u8]) -> Result<MvtValue, MvtError> {
        let mut reader = ProtobufReader::new(data);

        while let Some((field_number, value)) = reader.read_field()? {
            match field_number {
                field::VALUE_STRING => {
                    if let FieldValue::LengthDelimited(d) = value {
                        return Ok(MvtValue::String(String::from_utf8_lossy(d).to_string()));
                    }
                }
                field::VALUE_FLOAT => {
                    if let FieldValue::Fixed32(bits) = value {
                        return Ok(MvtValue::Float(f32::from_le_bytes(bits.to_le_bytes())));
                    }
                }
                field::VALUE_DOUBLE => {
                    if let FieldValue::Fixed64(bits) = value {
                        return Ok(MvtValue::Double(f64::from_le_bytes(bits.to_le_bytes())));
                    }
                }
                field::VALUE_INT => {
                    if let FieldValue::Varint(v) = value {
                        return Ok(MvtValue::Int64(v as i64));
                    }
                }
                field::VALUE_UINT => {
                    if let FieldValue::Varint(v) = value {
                        return Ok(MvtValue::Uint64(v));
                    }
                }
                field::VALUE_SINT => {
                    if let FieldValue::Varint(v) = value {
                        let mut s = (v >> 1) as i64;
                        if v & 1 != 0 {
                            s = !s;
                        }
                        return Ok(MvtValue::Sint64(s));
                    }
                }
                field::VALUE_BOOL => {
                    if let FieldValue::Varint(v) = value {
                        return Ok(MvtValue::Bool(v != 0));
                    }
                }
                _ => {}
            }
        }

        Err(MvtError::ProtobufError("No value found".to_string()))
    }

    /// 解码几何体命令
    fn decode_geometry(commands: &[u32], geometry_type: GeometryType) -> Result<DecodedGeometry, MvtError> {
        if commands.is_empty() {
            return Ok(DecodedGeometry::MultiPoint(Vec::with_capacity(0)));
        }

        let mut cursor = 0;
        let mut x: i32 = 0;
        let mut y: i32 = 0;

        // 预分配容量，基于命令数量估算
        let estimated_points = commands.len() / 3;
        let mut current_points: Vec<RawPoint> = Vec::with_capacity(estimated_points.min(64));
        let mut all_lines: Vec<Vec<RawPoint>> = Vec::with_capacity(8);
        let mut all_rings: Vec<Vec<RawPoint>> = Vec::with_capacity(8);
        let mut current_ring: Vec<RawPoint> = Vec::with_capacity(estimated_points.min(64));

        while cursor < commands.len() {
            let header = commands[cursor];
            cursor += 1;

            let command_id = (header & 0x7) as u8;
            let count = (header >> 3) as usize;

            if count == 0 {
                return Err(MvtError::InvalidGeometry("Invalid command count".to_string()));
            }

            match command_id {
                1 => { // MoveTo
                    for _ in 0..count {
                        if cursor + 1 >= commands.len() {
                            return Err(MvtError::InvalidGeometry("Insufficient command parameters".to_string()));
                        }
                        let dx = Self::decode_sint32(commands[cursor]);
                        let dy = Self::decode_sint32(commands[cursor + 1]);
                        x += dx;
                        y += dy;
                        cursor += 2;

                        current_points.push(RawPoint { x, y });
                    }
                }
                2 => { // LineTo
                    for _ in 0..count {
                        if cursor + 1 >= commands.len() {
                            return Err(MvtError::InvalidGeometry("Insufficient command parameters".to_string()));
                        }
                        let dx = Self::decode_sint32(commands[cursor]);
                        let dy = Self::decode_sint32(commands[cursor + 1]);
                        x += dx;
                        y += dy;
                        cursor += 2;

                        current_points.push(RawPoint { x, y });
                    }
                }
                7 => { // ClosePath
                    if !current_points.is_empty() {
                        // 复制第一个点作为最后一个点来闭合
                        if let Some(first) = current_points.first() {
                            current_points.push(RawPoint { x: first.x, y: first.y });
                        }
                        
                        match geometry_type {
                            GeometryType::Polygon | GeometryType::LineString => {
                                if !current_ring.is_empty() {
                                    all_rings.push(std::mem::take(&mut current_ring));
                                }
                                current_ring = std::mem::take(&mut current_points);
                            }
                            _ => {}
                        }
                        current_points = Vec::new();
                    }
                }
                _ => {
                    return Err(MvtError::InvalidGeometry(format!("Unknown command: {}", command_id)));
                }
            }
        }

        // 处理剩余的 geometry
        if !current_points.is_empty() {
            match geometry_type {
                GeometryType::Point => {
                    return Ok(DecodedGeometry::MultiPoint(current_points));
                }
                GeometryType::LineString => {
                    all_lines.push(current_points);
                }
                GeometryType::Polygon => {
                    all_rings.push(current_points);
                }
                _ => {}
            }
        }

        if !current_ring.is_empty() {
            all_rings.push(current_ring);
        }

        match geometry_type {
            GeometryType::Point => {
                Ok(DecodedGeometry::MultiPoint(Vec::new()))
            }
            GeometryType::LineString => {
                if all_lines.is_empty() {
                    Ok(DecodedGeometry::MultiLineString(Vec::new()))
                } else if all_lines.len() == 1 {
                    Ok(DecodedGeometry::LineString(all_lines.remove(0)))
                } else {
                    Ok(DecodedGeometry::MultiLineString(all_lines))
                }
            }
            GeometryType::Polygon => {
                if all_rings.is_empty() {
                    Ok(DecodedGeometry::MultiPolygon(Vec::new()))
                } else if all_rings.len() == 1 {
                    Ok(DecodedGeometry::Polygon(all_rings))
                } else {
                    Ok(DecodedGeometry::MultiPolygon(vec![all_rings]))
                }
            }
            _ => Ok(DecodedGeometry::MultiPoint(Vec::new())),
        }
    }

    /// 解码有符号 32 位整数（ZigZag 编码）
    #[inline]
    #[must_use]
    fn decode_sint32(value: u32) -> i32 {
        ((value >> 1) as i32) ^ -((value & 1) as i32)
    }

    /// 将原始坐标转换为经纬度
    #[must_use]
    pub fn raw_to_geo(coord: &RawPoint, extent: u32, tile_x: u32, tile_y: u32, zoom: u32) -> (f64, f64) {
        let n = 2.0_f64.powi(zoom as i32);
        
        let lon = (tile_x as f64 + coord.x as f64 / extent as f64) / n * 360.0 - 180.0;
        
        let lat_rad = (1.0 - 2.0 * (tile_y as f64 + coord.y as f64 / extent as f64) / n).atan().sinh();
        let lat = lat_rad.to_degrees();
        
        (lat, lon)
    }

    /// 将原始坐标转换为 Web 墨卡托坐标
    #[must_use]
    pub fn raw_to_mercator(coord: &RawPoint, extent: u32, tile_x: u32, tile_y: u32, zoom: u32) -> (f64, f64) {
        let n = 2.0_f64.powi(zoom as i32);
        
        let mx = (tile_x as f64 + coord.x as f64 / extent as f64) / n;
        let my = (tile_y as f64 + coord.y as f64 / extent as f64) / n;
        
        (mx, 1.0 - my) // 翻转 Y 轴
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_sint32() {
        // ZigZag encoding tests
        assert_eq!(MvtDecoder::decode_sint32(0), 0);
        assert_eq!(MvtDecoder::decode_sint32(1), -1);
        assert_eq!(MvtDecoder::decode_sint32(2), 1);
        assert_eq!(MvtDecoder::decode_sint32(3), -2);
    }

    #[test]
    fn test_mvt_value() {
        let val = MvtValue::String("test".to_string());
        assert_eq!(val.as_string(), Some("test"));
        
        let num = MvtValue::Float(3.14);
        assert_eq!(num.as_number(), Some(3.14));
        
        let b = MvtValue::Bool(true);
        assert_eq!(b.as_bool(), Some(true));
    }

    #[test]
    fn test_raw_point_mercator() {
        let point = RawPoint { x: 2048, y: 2048 };
        let (mx, my) = MvtDecoder::raw_to_mercator(&point, DEFAULT_EXTENT, 1, 1, 2);
        // For z=2, tile (1,1), point in middle should be around (0.375, 0.375)
        assert!((mx - 0.375).abs() < 0.01);
    }
}
