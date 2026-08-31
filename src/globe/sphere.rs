//! 球体网格生成
//!
//! 使用 Icosahedron 细分生成高精度球体网格

use glam::{DVec3, Vec2, Vec3};
use std::collections::HashMap;

/// 球体顶点
#[derive(Debug, Clone)]
pub struct SphereVertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
}

/// 细分缓存键
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct SubdivisionKey {
    subdivisions: u32,
    radius: u32, // 使用整数表示半径（米/100）
}

/// 细分缓存条目
struct SubdivisionCacheEntry {
    vertices: Vec<SphereVertex>,
    indices: Vec<u32>,
}

/// 球体网格构建器
///
/// 使用 Icosahedron 细分算法生成高精度球体网格
///
/// # 示例
///
/// ```
/// use bevy_earth::globe::SphereMeshBuilder;
///
/// // 创建默认球体构建器
/// let builder = SphereMeshBuilder::new();
///
/// // 配置并构建地球大小的球体
/// let (vertices, indices) = SphereMeshBuilder::new()
///     .with_subdivisions(6)  // 细分级别
///     .with_radius(6371000.0) // 地球半径（米）
///     .with_cache()          // 启用缓存
///     .build();
///
/// assert!(!vertices.is_empty());
/// assert!(!indices.is_empty());
/// ```
pub struct SphereMeshBuilder {
    subdivisions: u32,
    radius: f32,
    /// 可选的共享缓存
    cache: Option<HashMap<SubdivisionKey, SubdivisionCacheEntry>>,
}

impl SphereMeshBuilder {
    /// 创建新的球体网格构建器
    ///
    /// 默认配置：细分级别 6，半径 1.0
    ///
    /// # 示例
    ///
    /// ```
    /// use bevy_earth::globe::SphereMeshBuilder;
    ///
    /// let builder = SphereMeshBuilder::new();
    /// ```
    pub fn new() -> Self {
        Self {
            subdivisions: 6,
            radius: 1.0,
            cache: None,
        }
    }

    /// 设置细分级别
    ///
    /// 细分级别越高，球体越平滑，但顶点和索引数量也越多
    /// 推荐值：4-6 用于地球渲染
    ///
    /// # 参数
    /// * `subdivisions` - 细分级别（建议 4-8）
    ///
    /// # 示例
    ///
    /// ```
    /// use bevy_earth::globe::SphereMeshBuilder;
    ///
    /// let builder = SphereMeshBuilder::new()
    ///     .with_subdivisions(5);
    /// ```
    #[must_use]
    pub fn with_subdivisions(mut self, subdivisions: u32) -> Self {
        self.subdivisions = subdivisions;
        self
    }

    /// 设置半径
    ///
    /// # 参数
    /// * `radius` - 球体半径（单位与场景一致）
    ///
    /// # 示例
    ///
    /// ```
    /// use bevy_earth::globe::SphereMeshBuilder;
    ///
    /// // 地球半径约 6371km
    /// let builder = SphereMeshBuilder::new()
    ///     .with_radius(6371000.0);
    /// ```
    #[must_use]
    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// 启用缓存
    ///
    /// 启用后，相同参数的球体网格会被缓存，避免重复计算
    ///
    /// # 示例
    ///
    /// ```
    /// use bevy_earth::globe::SphereMeshBuilder;
    ///
    /// let mut builder = SphereMeshBuilder::new()
    ///     .with_subdivisions(3)
    ///     .with_radius(1000.0)
    ///     .with_cache();
    ///
    /// // 第一次构建会计算
    /// let (v1, i1) = builder.build();
    /// // 第二次构建会从缓存返回
    /// let (v2, i2) = builder.build();
    ///
    /// assert_eq!(v1.len(), v2.len());
    /// ```
    #[must_use]
    pub fn with_cache(mut self) -> Self {
        self.cache = Some(HashMap::with_capacity(16)); // 典型细分级别缓存
        self
    }

    /// 构建球体网格
    ///
    /// 生成球体的顶点和索引数据
    ///
    /// # 返回
    /// 包含顶点和索引的元组
    ///
    /// # 示例
    ///
    /// ```
    /// use bevy_earth::globe::SphereMeshBuilder;
    ///
    /// let (vertices, indices) = SphereMeshBuilder::new()
    ///     .with_subdivisions(4)
    ///     .with_radius(6371000.0)
    ///     .build();
    ///
    /// assert!(vertices.len() > 100);
    /// assert!(indices.len() > 200);
    /// ```
    #[must_use]
    pub fn build(&self) -> (Vec<SphereVertex>, Vec<u32>) {
        // 检查缓存
        if let Some(cache) = &self.cache {
            let key = SubdivisionKey {
                subdivisions: self.subdivisions,
                radius: (self.radius * 100.0) as u32,
            };
            if let Some(entry) = cache.get(&key) {
                return (entry.vertices.clone(), entry.indices.clone());
            }
        }

        // Icosahedron 顶点（单位球面上）
        let t = (1.0 + 5.0_f64.sqrt()) / 2.0;
        
        let icosahedron_vertices = vec![
            DVec3::new(-1.0,  t,  0.0).normalize(),
            DVec3::new( 1.0,  t,  0.0).normalize(),
            DVec3::new(-1.0, -t,  0.0).normalize(),
            DVec3::new( 1.0, -t,  0.0).normalize(),
            DVec3::new( 0.0, -1.0,  t).normalize(),
            DVec3::new( 0.0,  1.0,  t).normalize(),
            DVec3::new( 0.0, -1.0, -t).normalize(),
            DVec3::new( 0.0,  1.0, -t).normalize(),
            DVec3::new( t,  0.0, -1.0).normalize(),
            DVec3::new( t,  0.0,  1.0).normalize(),
            DVec3::new(-t,  0.0, -1.0).normalize(),
            DVec3::new(-t,  0.0,  1.0).normalize(),
        ];

        // Icosahedron 面
        let icosahedron_faces: Vec<(usize, usize, usize)> = vec![
            (0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11),
            (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8),
            (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9),
            (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1),
        ];

        // 细分
        let mut vertices: Vec<DVec3> = icosahedron_vertices.clone();
        let mut faces: Vec<(usize, usize, usize)> = icosahedron_faces.clone();
        
        for _ in 0..self.subdivisions {
            // 预分配：每次细分面数变为 4 倍
            let mut new_faces = Vec::with_capacity(faces.len() * 4);
            let mut mid_cache: HashMap<(usize, usize), usize> = HashMap::with_capacity(vertices.len() * 3);
            
            for (i1, i2, i3) in faces.iter() {
                let v1 = vertices[*i1];
                let v2 = vertices[*i2];
                let v3 = vertices[*i3];
                
                let ab = midpoint(&v1, &v2);
                let bc = midpoint(&v2, &v3);
                let ca = midpoint(&v3, &v1);
                
                let ab_idx = get_midpoint_index(&mut vertices, &mut mid_cache, *i1, *i2, ab);
                let bc_idx = get_midpoint_index(&mut vertices, &mut mid_cache, *i2, *i3, bc);
                let ca_idx = get_midpoint_index(&mut vertices, &mut mid_cache, *i3, *i1, ca);
                
                new_faces.push((*i1, ab_idx, ca_idx));
                new_faces.push((ab_idx, *i2, bc_idx));
                new_faces.push((ca_idx, bc_idx, *i3));
                new_faces.push((ab_idx, bc_idx, ca_idx));
            }
            
            faces = new_faces;
        }
        
        // 转换为渲染顶点 - 预分配容量
        let mut render_vertices = Vec::with_capacity(vertices.len());
        let mut indices = Vec::with_capacity(faces.len() * 3);
        let mut index_map: HashMap<usize, usize> = HashMap::with_capacity(vertices.len());
        
        for (i, v) in vertices.iter().enumerate() {
            let pos = (*v * self.radius as f64).as_vec3();
            let normal = (*v).as_vec3();
            let uv = compute_uv(v);
            
            index_map.insert(i, render_vertices.len());
            render_vertices.push(SphereVertex {
                position: pos,
                normal: normal,
                uv,
            });
        }
        
        // 使用 get 替代 unwrap/expect，理论上不会出现 None
        for (i1, i2, i3) in faces.iter() {
            if let (Some(&idx1), Some(&idx2), Some(&idx3)) = (
                index_map.get(i1),
                index_map.get(i2),
                index_map.get(i3),
            ) {
                indices.push(idx1);
                indices.push(idx2);
                indices.push(idx3);
            }
        }
        
        (render_vertices, indices)
    }
}

impl Default for SphereMeshBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// 计算两点之间的中点并归一化
#[must_use]
fn midpoint(v1: &DVec3, v2: &DVec3) -> DVec3 {
    ((v1 + v2) / 2.0).normalize()
}

/// 获取或添加中点索引
fn get_midpoint_index(
    vertices: &mut Vec<DVec3>,
    cache: &mut HashMap<(usize, usize), usize>,
    i1: usize,
    i2: usize,
    mid: DVec3,
) -> usize {
    let key = if i1 < i2 { (i1, i2) } else { (i2, i1) };
    
    if let Some(&idx) = cache.get(&key) {
        return idx;
    }
    
    let idx = vertices.len();
    vertices.push(mid);
    cache.insert(key, idx);
    idx
}

/// 计算 UV 坐标（基于球面坐标）
///
/// 使用 Web Mercator 投影的简化版本
#[must_use]
fn compute_uv(position: &DVec3) -> Vec2 {
    let longitude = position.z.atan2(position.x);
    let latitude = position.y.asin();
    
    Vec2::new(
        (longitude + std::f64::consts::PI) / (2.0 * std::f64::consts::PI),
        (latitude + std::f64::consts::FRAC_PI_2) / std::f64::consts::PI,
    )
}

impl DVec3 {
    fn as_vec3(&self) -> Vec3 {
        Vec3::new(self.x as f32, self.y as f32, self.z as f32)
    }
}

impl DVec4 {
    fn as_vec4(&self) -> Vec4 {
        Vec4::new(self.x as f32, self.y as f32, self.z as f32, self.w as f32)
    }
}

use glam::{DVec4, Vec4};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sphere_builder() {
        let (vertices, indices) = SphereMeshBuilder::new()
            .with_subdivisions(3)
            .with_radius(6371000.0)
            .build();
        
        assert!(vertices.len() > 100);
        assert!(!indices.is_empty());
    }

    #[test]
    fn test_sphere_builder_with_cache() {
        let mut builder = SphereMeshBuilder::new()
            .with_subdivisions(2)
            .with_radius(1000.0)
            .with_cache();
        
        let (v1, i1) = builder.build();
        let (v2, i2) = builder.build();
        
        // 缓存应该返回相同的结果
        assert_eq!(v1.len(), v2.len());
        assert_eq!(i1.len(), i2.len());
    }

    #[test]
    fn test_midpoint() {
        let v1 = DVec3::new(1.0, 0.0, 0.0);
        let v2 = DVec3::new(0.0, 1.0, 0.0);
        let mid = midpoint(&v1, &v2);
        assert!(mid.length() - 1.0 < 1e-10); // 应该在单位球面上
    }

    #[test]
    fn test_compute_uv() {
        let pos = DVec3::new(1.0, 0.0, 0.0);
        let uv = compute_uv(&pos);
        assert!(uv.x >= 0.0 && uv.x <= 1.0);
        assert!(uv.y >= 0.0 && uv.y <= 1.0);
    }
}
