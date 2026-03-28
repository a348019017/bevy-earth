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

/// 球体网格构建器
pub struct SphereMeshBuilder {
    subdivisions: u32,
    radius: f32,
}

impl SphereMeshBuilder {
    pub fn new() -> Self {
        Self {
            subdivisions: 6,
            radius: 1.0,
        }
    }

    /// 设置细分级别
    pub fn with_subdivisions(mut self, subdivisions: u32) -> Self {
        self.subdivisions = subdivisions;
        self
    }

    /// 设置半径
    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// 构建球体网格
    pub fn build(&self) -> (Vec<SphereVertex>, Vec<u32>) {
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
            let mut new_faces = Vec::new();
            let mut mid_cache: HashMap<(usize, usize), usize> = HashMap::new();
            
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
        
        // 转换为渲染顶点
        let mut render_vertices = Vec::new();
        let mut indices = Vec::new();
        let mut index_map: HashMap<usize, usize> = HashMap::new();
        
        for (i, v) in vertices.iter().enumerate() {
            let pos = (*v * self.radius as f64).as_vec3();
            let normal = (*v).as_vec3();
            let uv = compute_uv(&v);
            
            index_map.insert(i, render_vertices.len());
            render_vertices.push(SphereVertex {
                position: pos,
                normal: normal,
                uv,
            });
        }
        
        for (i1, i2, i3) in faces.iter() {
            indices.push(*index_map.get(i1).unwrap());
            indices.push(*index_map.get(i2).unwrap());
            indices.push(*index_map.get(i3).unwrap());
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
        assert!(indices.len() > 0);
    }
}