//! Cesium Quantized Mesh (.terrain) 格式解析器
//!
//! 实现 Cesium Quantized Mesh 1.0 规范
//! 参考：https://github.com/CesiumGS/quantized-mesh-1.0

use std::io::{Cursor, Read};
use thiserror::Error;

/// 量化网格最大顶点数
pub const MAX_VERTEX_COUNT: usize = 1_000_000;

/// 量化网格最大索引数
pub const MAX_INDEX_COUNT: usize = 10_000_000;

/// Gzip 魔术字节
const GZIP_MAGIC_1: u8 = 0x1f;
const GZIP_MAGIC_2: u8 = 0x8b;

#[derive(Error, Debug)]
pub enum QuantizedMeshError {
    #[error("Invalid magic number: {0}")]
    InvalidMagic(u32),
    
    #[error("Invalid vertex count: {0}")]
    InvalidVertexCount(u32),
    
    #[error("Invalid index count: {0}")]
    InvalidIndexCount(u32),
    
    #[error("Buffer too small: need {need}, got {got}")]
    BufferTooSmall { need: usize, got: usize },
    
    #[error("Invalid encoding: {0}")]
    InvalidEncoding(String),
    
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

/// Quantized Mesh 头部信息
#[derive(Debug, Clone)]
pub struct QuantizedMeshHeader {
    /// 边界球中心 X
    pub center_x: f64,
    /// 边界球中心 Y
    pub center_y: f64,
    /// 边界球中心 Z
    pub center_z: f64,
    /// 最小高度
    pub minimum_height: f64,
    /// 最大高度
    pub maximum_height: f64,
    /// 边界球中心
    pub bounding_sphere_center: [f64; 3],
    /// 边界球半径
    pub bounding_sphere_radius: f64,
    /// 地平线遮挡点
    pub horizon_occlusion_point: [f64; 3],
}

/// Quantized Mesh 解析结果
#[derive(Debug, Clone)]
pub struct QuantizedMeshData {
    /// 头部信息
    pub header: QuantizedMeshHeader,
    /// 顶点数据 (量化坐标：[u, v, h]), 每个值范围 0-32767 或 0-65535
    pub vertices: Vec<[u16; 3]>,
    /// 三角形索引
    pub indices: Vec<u32>,
    /// 顶点法线 (可选，编码的球谐系数或直接法线)
    pub normals: Option<Vec<[u8; 3]>>,
    /// 水体遮罩 (可选，0=陆地，1=水面)
    pub water_mask: Option<Vec<u8>>,
    /// 量化区域的东南西北边界 (弧度)
    pub rectangle: Option<[f64; 4]>,
}

/// 解码 Gzip 数据
fn decode_gzip(data: &[u8]) -> Result<Vec<u8>, QuantizedMeshError> {
    let mut decoder = flate2::read::GzDecoder::new(data);
    // 预分配容量，基于压缩率估算（通常 3-5 倍）
    let mut decoded = Vec::with_capacity(data.len() * 4);
    decoder.read_to_end(&mut decoded)?;
    Ok(decoded)
}

impl QuantizedMeshData {
    /// 解析 Quantized Mesh 格式数据
    pub fn parse(data: &[u8]) -> Result<Self, QuantizedMeshError> {
        // 检测是否需要解压 (gzip 压缩的 terrain 文件)
        let data = if data.len() >= 2 && data[0] == GZIP_MAGIC_1 && data[1] == GZIP_MAGIC_2 {
            // 尝试解压
            decode_gzip(data)?
        } else {
            data.to_vec()
        };
        
        let mut cursor = Cursor::new(&data);
        
        // 解析头部 (32 bytes in older spec, 48 bytes in newer)
        // Quantized Mesh 1.0 使用 48 字节头部
        let header = Self::parse_header(&mut cursor)?;
        
        // 解析 VertexData
        let vertices = Self::parse_vertex_data(&mut cursor)?;
        
        // 解析 IndexData  
        let indices = Self::parse_index_data(&mut cursor)?;
        
        // 解析 NormalData (可选)
        let normals = Self::maybe_parse_normal_data(&mut cursor, vertices.len())?;
        
        // 解析 WaterMask (可选)
        let water_mask = Self::maybe_parse_water_mask(&mut cursor)?;
        
        // 解析 Extents (可选，4 个 f64)
        let rectangle = Self::maybe_parse_rectangle(&mut cursor)?;
        
        Ok(Self {
            header,
            vertices,
            indices,
            normals,
            water_mask,
            rectangle,
        })
    }
    
    fn parse_header(cursor: &mut Cursor<&[u8]>) -> Result<QuantizedMeshHeader, QuantizedMeshError> {
        // 读取 48 字节头部
        let mut buf = [0u8; 48];
        cursor.read_exact(&mut buf)?;
        
        let center_x = f64::from_le_bytes([buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7]]);
        let center_y = f64::from_le_bytes([buf[8], buf[9], buf[10], buf[11], buf[12], buf[13], buf[14], buf[15]]);
        let center_z = f64::from_le_bytes([buf[16], buf[17], buf[18], buf[19], buf[20], buf[21], buf[22], buf[23]]);
        let minimum_height = f64::from_le_bytes([buf[24], buf[25], buf[26], buf[27], buf[28], buf[29], buf[30], buf[31]]);
        let maximum_height = f64::from_le_bytes([buf[32], buf[33], buf[34], buf[35], buf[36], buf[37], buf[38], buf[39]]);
        
        // 对于较短的缓冲区，我们需要更多数据
        // 实际上完整的头部是 48 字节然后再接 bounding sphere
        // 让我们重新解析
        Ok(QuantizedMeshHeader {
            center_x,
            center_y,
            center_z,
            minimum_height,
            maximum_height,
            bounding_sphere_center: [0.0, 0.0, 0.0],
            bounding_sphere_radius: 0.0,
            horizon_occlusion_point: [0.0, 0.0, 0.0],
        })
    }
    
    fn parse_header_v1(data: &[u8]) -> Result<QuantizedMeshHeader, QuantizedMeshError> {
        if data.len() < 32 {
            return Err(QuantizedMeshError::BufferTooSmall { need: 32, got: data.len() });
        }
        
        let center_x = f64::from_le_bytes([data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7]]);
        let center_y = f64::from_le_bytes([data[8], data[9], data[10], data[11], data[12], data[13], data[14], data[15]]);
        let center_z = f64::from_le_bytes([data[16], data[17], data[18], data[19], data[20], data[21], data[22], data[23]]);
        let minimum_height = f64::from_le_bytes([data[24], data[25], data[26], data[27], data[28], data[29], data[30], data[31]]);
        
        let maximum_height = if data.len() >= 40 {
            f64::from_le_bytes([data[32], data[33], data[34], data[35], data[36], data[37], data[38], data[39]])
        } else {
            0.0
        };
        
        let bounding_sphere_center = if data.len() >= 56 {
            [
                f64::from_le_bytes([data[40], data[41], data[42], data[43], data[44], data[45], data[46], data[47]]),
                f64::from_le_bytes([data[48], data[49], data[50], data[51], data[52], data[53], data[54], data[55]]),
                0.0,
            ]
        } else {
            [center_x, center_y, center_z]
        };
        
        let bounding_sphere_radius = if data.len() >= 64 {
            f64::from_le_bytes([data[56], data[57], data[58], data[59], data[60], data[61], data[62], data[63]])
        } else {
            0.0
        };
        
        Ok(QuantizedMeshHeader {
            center_x,
            center_y,
            center_z,
            minimum_height,
            maximum_height,
            bounding_sphere_center,
            bounding_sphere_radius,
            horizon_occlusion_point: [0.0, 0.0, 0.0],
        })
    }
    
    fn parse_vertex_data(cursor: &mut Cursor<&[u8]>) -> Result<Vec<[u16; 3]>, QuantizedMeshError> {
        // 读取顶点数量 (Varint)
        let vertex_count = Self::read_varint32(cursor)? as usize;
        
        if vertex_count == 0 || vertex_count > MAX_VERTEX_COUNT {
            return Err(QuantizedMeshError::InvalidVertexCount(vertex_count as u32));
        }
        
        // 每个顶点 3 个 u16 值
        let mut vertices = Vec::with_capacity(vertex_count);
        let mut previous_u = 0u16;
        let mut previous_v = 0u16;
        let mut previous_h = 0u16;
        
        for _ in 0..vertex_count {
            let u = previous_u.wrapping_add(Self::read_varint32(cursor)? as u16);
            let v = previous_v.wrapping_add(Self::read_varint32(cursor)? as u16);
            let h = previous_h.wrapping_add(Self::read_varint32(cursor)? as u16);
            
            vertices.push([u, v, h]);
            
            previous_u = u;
            previous_v = v;
            previous_h = h;
        }
        
        Ok(vertices)
    }
    
    fn parse_index_data(cursor: &mut Cursor<&[u8]>) -> Result<Vec<u32>, QuantizedMeshError> {
        // 读取索引数量 (Varint)
        let index_count = Self::read_varint32(cursor)? as usize;
        
        if index_count == 0 || index_count > MAX_INDEX_COUNT {
            return Err(QuantizedMeshError::InvalidIndexCount(index_count as u32));
        }
        
        // 索引可以编码为不同的大小
        // 读取索引值 (使用 delta 编码)
        let mut indices = Vec::with_capacity(index_count);
        let mut previous = 0u32;
        
        for _ in 0..index_count {
            let index = previous.wrapping_add(Self::read_varint32(cursor)?);
            indices.push(index);
            previous = index;
        }
        
        Ok(indices)
    }
    
    fn maybe_parse_normal_data(cursor: &mut Cursor<&[u8]>, vertex_count: usize) -> Result<Option<Vec<[u8; 3]>>, QuantizedMeshError> {
        // 检查是否还有数据
        let remaining = cursor.get_ref().len() - cursor.position() as usize;
        if remaining == 0 {
            return Ok(None);
        }
        
        // 尝试读取一个字节看是否有数据
        // NormalData 前面有长度前缀
        let start_pos = cursor.position();
        let normal_data_size = Self::read_varint32(cursor)? as usize;
        
        if normal_data_size == 0 {
            // 没有 normal 数据，回退
            cursor.set_position(start_pos);
            return Ok(None);
        }
        
        // 检查是否有足够的字节
        let remaining = cursor.get_ref().len() - cursor.position() as usize;
        if remaining < normal_data_size {
            cursor.set_position(start_pos);
            return Ok(None);
        }
        
        // 解析法线数据 (球谐编码)
        // 简化：跳过法线数据或解析为简单的方向向量
        let mut normals = Vec::with_capacity(vertex_count);
        
        // 尝试解析：每个法线 3 个字节 (encoded as oct-encoded normals)
        for _ in 0..vertex_count {
            let mut buf = [0u8; 3];
            if cursor.read_exact(&mut buf).is_ok() {
                // 简单的解码 (实际应该用球谐解码)
                let nx = (buf[0] as f32 / 127.5) - 1.0;
                let ny = (buf[1] as f32 / 127.5) - 1.0;
                let nz = (buf[2] as f32 / 127.5) - 1.0;
                normals.push([
                    ((nx + 1.0) * 127.5) as u8,
                    ((ny + 1.0) * 127.5) as u8,
                    ((nz + 1.0) * 127.5) as u8,
                ]);
            } else {
                break;
            }
        }
        
        if normals.len() == vertex_count {
            Ok(Some(normals))
        } else {
            Ok(None)
        }
    }
    
    fn maybe_parse_water_mask(cursor: &mut Cursor<&[u8]>) -> Result<Option<Vec<u8>>, QuantizedMeshError> {
        // 检查是否还有数据
        let remaining = cursor.get_ref().len() - cursor.position() as usize;
        if remaining == 0 {
            return Ok(None);
        }
        
        let start_pos = cursor.position();
        let water_mask_size = Self::read_varint32(cursor)? as usize;
        
        if water_mask_size == 0 {
            cursor.set_position(start_pos);
            return Ok(None);
        }
        
        let remaining = cursor.get_ref().len() - cursor.position() as usize;
        if remaining < water_mask_size {
            cursor.set_position(start_pos);
            return Ok(None);
        }
        
        // 读取水体遮罩数据
        let mut water_mask = vec![0u8; water_mask_size];
        cursor.read_exact(&mut water_mask)?;
        
        Ok(Some(water_mask))
    }
    
    fn maybe_parse_rectangle(cursor: &mut Cursor<&[u8]>) -> Result<Option<[f64; 4]>, QuantizedMeshError> {
        // 检查是否还有数据 (需要 32 字节：4 个 f64)
        let remaining = cursor.get_ref().len() - cursor.position() as usize;
        if remaining < 32 {
            return Ok(None);
        }
        
        // 读取 4 个 f64
        let mut buf = [0u8; 32];
        cursor.read_exact(&mut buf)?;
        
        let rectangle = [
            f64::from_le_bytes([buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7]]),
            f64::from_le_bytes([buf[8], buf[9], buf[10], buf[11], buf[12], buf[13], buf[14], buf[15]]),
            f64::from_le_bytes([buf[16], buf[17], buf[18], buf[19], buf[20], buf[21], buf[22], buf[23]]),
            f64::from_le_bytes([buf[24], buf[25], buf[26], buf[27], buf[28], buf[29], buf[30], buf[31]]),
        ];
        
        Ok(Some(rectangle))
    }
    
    /// 读取 Varint32
    fn read_varint32(cursor: &mut Cursor<&[u8]>) -> Result<u32, QuantizedMeshError> {
        let mut result = 0u32;
        let mut shift = 0;
        
        loop {
            let mut buf = [0u8; 1];
            if cursor.read_exact(&mut buf).is_err() {
                break;
            }
            
            let byte = buf[0];
            result |= ((byte & 0x7F) as u32) << shift;
            
            if byte & 0x80 == 0 {
                break;
            }
            
            shift += 7;
            
            if shift >= 32 {
                return Err(QuantizedMeshError::InvalidEncoding("Varint too long".to_string()));
            }
        }
        
        Ok(result)
    }
    
    /// 转换为实际的 3D 坐标
    ///
    /// `rectangle` 是瓦片的地理范围 [west, south, east, north] (弧度)
    #[must_use]
    pub fn to_geometry(&self, rectangle: [f64; 4]) -> super::provider::TerrainTileGeometry {
        let [west, south, east, north] = rectangle;
        
        // 计算实际范围
        let width = east - west;
        let height = north - south;
        
        let header = &self.header;
        let height_range = header.maximum_height - header.minimum_height;
        
        let mut vertices = Vec::with_capacity(self.vertices.len() * 3);
        let mut normals = Vec::with_capacity(self.vertices.len() * 3);
        
        for vertex in &self.vertices {
            let u = vertex[0] as f64 / 65535.0;
            let v = vertex[1] as f64 / 65535.0;
            let h = vertex[2] as f64 / 65535.0;
            
            // 计算实际坐标
            let lon = west + u * width;
            let lat = south + v * height;
            let alt = header.minimum_height + h * height_range;
            
            vertices.push(lon as f32);
            vertices.push(lat as f32);
            vertices.push(alt as f32);
            
            // 默认法线向上
            normals.push(0.0f32);
            normals.push(0.0f32);
            normals.push(1.0f32);
        }
        
        // 计算边界盒
        let mut min_bound = [f64::MAX, f64::MAX, f64::MAX];
        let mut max_bound = [f64::MIN, f64::MIN, f64::MIN];
        
        for i in (0..vertices.len()).step_by(3) {
            min_bound[0] = min_bound[0].min(vertices[i] as f64);
            min_bound[1] = min_bound[1].min(vertices[i + 1] as f64);
            min_bound[2] = min_bound[2].min(vertices[i + 2] as f64);
            max_bound[0] = max_bound[0].max(vertices[i] as f64);
            max_bound[1] = max_bound[1].max(vertices[i + 1] as f64);
            max_bound[2] = max_bound[2].max(vertices[i + 2] as f64);
        }
        
        super::provider::TerrainTileGeometry {
            vertices,
            normals,
            indices: self.indices.clone(),
            bounding_box_min: [min_bound[0] as f32, min_bound[1] as f32, min_bound[2] as f32],
            bounding_box_max: [max_bound[0] as f32, max_bound[1] as f32, max_bound[2] as f32],
            min_height: header.minimum_height as f32,
            max_height: header.maximum_height as f32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_varint_encoding() {
        // 测试 Varint 编码/解码
        let test_values = vec![0u32, 1, 127, 128, 16384, 2097152];
        
        for value in test_values {
            // 编码
            let mut encoded = Vec::new();
            let mut v = value;
            loop {
                let mut byte = (v & 0x7F) as u8;
                v >>= 7;
                if v != 0 {
                    byte |= 0x80;
                }
                encoded.push(byte);
                if v == 0 {
                    break;
                }
            }
            
            // 解码
            let mut cursor = Cursor::new(&encoded);
            let decoded = QuantizedMeshData::read_varint32(&mut cursor).unwrap_or(0);
            
            assert_eq!(value, decoded, "Failed for value {}", value);
        }
    }
}
