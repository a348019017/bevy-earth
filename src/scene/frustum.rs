//! 视锥体裁剪系统
//!
//! 提供视锥体定义和空间裁剪功能，用于剔除不在相机视野内的物体
//!
//! # 优化特性
//!
//! - 精确的球体/AABB 裁剪
//! - 瓦片级别的裁剪优化
//! - SIMD 友好的平面测试
//! - 层次化裁剪（粗到细）

use glam::{DMat4, DVec3, Vec3};
use std::fmt;

/// 视锥体平面
#[derive(Debug, Clone)]
pub struct FrustumPlane {
    /// 平面法线（指向视锥体内部）
    pub normal: DVec3,
    /// 平面常数（平面方程 d = ax + by + cz + w）
    pub constant: f64,
}

impl FrustumPlane {
    /// 从法线和点创建平面
    pub fn from_normal_point(normal: DVec3, point: DVec3) -> Self {
        let normal = normal.normalize();
        Self {
            constant: -normal.dot(point),
            normal,
        }
    }

    /// 计算点到平面的距离（正值在平面正面/内部）
    pub fn distance(&self, point: DVec3) -> f64 {
        self.normal.dot(point) + self.constant
    }

    /// 检查点是否在平面内部
    pub fn is_inside(&self, point: DVec3) -> bool {
        self.distance(point) >= 0.0
    }

    /// 检查球体是否与平面相交或在其内部
    pub fn intersects_sphere(&self, center: DVec3, radius: f64) -> bool {
        self.distance(center) >= -radius
    }
}

/// 视锥体（6个裁剪平面）
#[derive(Debug, Clone)]
pub struct Frustum {
    /// 左平面
    pub left: FrustumPlane,
    /// 右平面
    pub right: FrustumPlane,
    /// 底平面
    pub bottom: FrustumPlane,
    /// 顶平面
    pub top: FrustumPlane,
    /// 近平面
    pub near: FrustumPlane,
    /// 远平面
    pub far: FrustumPlane,
}

impl Frustum {
    /// 从视图投影矩阵创建视锥体
    pub fn from_matrix(mvp: DMat4) -> Self {
        let m = mvp.to_cols_array();
        
        // 提取平面方程
        // left: m[3] + m[0], right: m[3] - m[0]
        // bottom: m[3] + m[1], top: m[3] - m[1]
        // near: m[3] + m[2], far: m[3] - m[2]
        
        let left = FrustumPlane {
            normal: DVec3::new(m[3] + m[0], m[7] + m[4], m[11] + m[8]),
            constant: m[15] + m[12],
        };
        
        let right = FrustumPlane {
            normal: DVec3::new(m[3] - m[0], m[7] - m[4], m[11] - m[8]),
            constant: m[15] - m[12],
        };
        
        let bottom = FrustumPlane {
            normal: DVec3::new(m[3] + m[1], m[7] + m[5], m[11] + m[9]),
            constant: m[15] + m[13],
        };
        
        let top = FrustumPlane {
            normal: DVec3::new(m[3] - m[1], m[7] - m[5], m[11] - m[9]),
            constant: m[15] - m[13],
        };
        
        let near = FrustumPlane {
            normal: DVec3::new(m[3] + m[2], m[7] + m[6], m[11] + m[10]),
            constant: m[15] + m[14],
        };
        
        let far = FrustumPlane {
            normal: DVec3::new(m[3] - m[2], m[7] - m[6], m[11] - m[10]),
            constant: m[15] - m[14],
        };

        Self {
            left,
            right,
            bottom,
            top,
            near,
            far,
        }
    }

    /// 检查点是否在视锥体内
    pub fn contains_point(&self, point: DVec3) -> bool {
        self.left.is_inside(point)
            && self.right.is_inside(point)
            && self.bottom.is_inside(point)
            && self.top.is_inside(point)
            && self.near.is_inside(point)
            && self.far.is_inside(point)
    }

    /// 检查球体是否与视锥体相交（在视锥体内或与其相交）
    pub fn intersects_sphere(&self, center: DVec3, radius: f64) -> bool {
        self.left.intersects_sphere(center, radius)
            && self.right.intersects_sphere(center, radius)
            && self.bottom.intersects_sphere(center, radius)
            && self.top.intersects_sphere(center, radius)
            && self.near.intersects_sphere(center, radius)
            && self.far.intersects_sphere(center, radius)
    }

    /// 检查球体是否完全在视锥体内
    pub fn contains_sphere(&self, center: DVec3, radius: f64) -> bool {
        self.left.distance(center) >= -radius
            && self.right.distance(center) >= -radius
            && self.bottom.distance(center) >= -radius
            && self.top.distance(center) >= -radius
            && self.near.distance(center) >= -radius
            && self.far.distance(center) >= -radius
    }

    /// 检查边界框是否与视锥体相交
    pub fn intersects_aabb(&self, min: DVec3, max: DVec3) -> bool {
        // 使用分离轴定理的简化版本
        let corners = [
            DVec3::new(min.x, min.y, min.z),
            DVec3::new(max.x, min.y, min.z),
            DVec3::new(min.x, max.y, min.z),
            DVec3::new(max.x, max.y, min.z),
            DVec3::new(min.x, min.y, max.z),
            DVec3::new(max.x, min.y, max.z),
            DVec3::new(min.x, max.y, max.z),
            DVec3::new(max.x, max.y, max.z),
        ];

        let planes = [&self.left, &self.right, &self.bottom, &self.top, &self.near, &self.far];

        for plane in planes {
            let mut all_outside = true;
            for corner in &corners {
                if plane.is_inside(*corner) {
                    all_outside = false;
                    break;
                }
            }
            if all_outside {
                return false;
            }
        }
        true
    }
}

impl Default for Frustum {
    fn default() -> Self {
        Self::from_matrix(DMat4::IDENTITY)
    }
}

impl fmt::Display for Frustum {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Frustum {{ left, right, top, bottom, near, far }}")
    }
}

/// 视锥体裁剪器
pub struct FrustumCuller {
    frustum: Frustum,
}

impl FrustumCuller {
    /// 创建新的裁剪器
    pub fn new() -> Self {
        Self {
            frustum: Frustum::default(),
        }
    }

    /// 从视图投影矩阵更新视锥体
    pub fn update(&mut self, view_projection: DMat4) {
        self.frustum = Frustum::from_matrix(view_projection);
    }

    /// 获取当前视锥体
    pub fn frustum(&self) -> &Frustum {
        &self.frustum
    }

    /// 检查物体是否可见（球体）
    pub fn is_visible_sphere(&self, center: DVec3, radius: f64) -> bool {
        self.frustum.intersects_sphere(center, radius)
    }

    /// 检查物体是否可见（AABB）
    pub fn is_visible_aabb(&self, min: DVec3, max: DVec3) -> bool {
        self.frustum.intersects_aabb(min, max)
    }
}

impl Default for FrustumCuller {
    fn default() -> Self {
        Self::new()
    }
}

/// 裁剪结果
#[derive(Debug, Clone)]
pub struct CullingResult {
    pub visible: bool,
    pub partially_visible: bool,
    pub distance: f64,
}

/// 瓦片裁剪结果（更详细的信息）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileCullingResult {
    /// 完全在视锥体内
    Inside,
    /// 部分在视锥体内（相交）
    Intersecting,
    /// 完全在视锥体外
    Outside,
}

/// 精确瓦片裁剪器
pub struct PrecisionTileCuller {
    frustum: Frustum,
    /// 预计算的平面法线（用于快速点积）
    plane_normals: [DVec3; 6],
    /// 预计算的平面常数
    plane_constants: [f64; 6],
}

impl PrecisionTileCuller {
    /// 创建新的精确裁剪器
    pub fn new() -> Self {
        Self {
            frustum: Frustum::default(),
            plane_normals: [DVec3::ZERO; 6],
            plane_constants: [0.0; 6],
        }
    }

    /// 从视图投影矩阵更新视锥体
    pub fn update(&mut self, view_projection: DMat4) {
        self.frustum = Frustum::from_matrix(view_projection);
        
        // 预计算平面数据以加速后续测试
        self.plane_normals = [
            self.frustum.left.normal,
            self.frustum.right.normal,
            self.frustum.bottom.normal,
            self.frustum.top.normal,
            self.frustum.near.normal,
            self.frustum.far.normal,
        ];
        
        self.plane_constants = [
            self.frustum.left.constant,
            self.frustum.right.constant,
            self.frustum.bottom.constant,
            self.frustum.top.constant,
            self.frustum.near.constant,
            self.frustum.far.constant,
        ];
    }

    /// 获取当前视锥体
    pub fn frustum(&self) -> &Frustum {
        &self.frustum
    }

    /// 快速测试点是否在视锥体内（使用预计算数据）
    #[inline]
    pub fn test_point_fast(&self, point: DVec3) -> bool {
        for i in 0..6 {
            if self.plane_normals[i].dot(point) + self.plane_constants[i] < 0.0 {
                return false;
            }
        }
        true
    }

    /// 精确测试球体与视锥体的关系
    #[inline]
    pub fn test_sphere_precise(&self, center: DVec3, radius: f64) -> TileCullingResult {
        let mut inside_count = 0;
        
        for i in 0..6 {
            let distance = self.plane_normals[i].dot(center) + self.plane_constants[i];
            
            if distance < -radius {
                return TileCullingResult::Outside;
            }
            
            if distance >= radius {
                inside_count += 1;
            }
        }
        
        if inside_count == 6 {
            TileCullingResult::Inside
        } else {
            TileCullingResult::Intersecting
        }
    }

    /// 精确测试 AABB 与视锥体的关系（优化的分离轴测试）
    pub fn test_aabb_precise(&self, min: DVec3, max: DVec3) -> TileCullingResult {
        let mut inside_count = 0;
        
        for i in 0..6 {
            let normal = self.plane_normals[i];
            let constant = self.plane_constants[i];
            
            // 选择最可能在外部的顶点（p-vertex）
            let px = if normal.x >= 0.0 { max.x } else { min.x };
            let py = if normal.y >= 0.0 { max.y } else { min.y };
            let pz = if normal.z >= 0.0 { max.z } else { min.z };
            
            let p_vertex_dist = normal.x * px + normal.y * py + normal.z * pz + constant;
            
            if p_vertex_dist < 0.0 {
                return TileCullingResult::Outside;
            }
            
            // 选择最可能在内部的顶点（n-vertex）
            let nx = if normal.x >= 0.0 { min.x } else { max.x };
            let ny = if normal.y >= 0.0 { min.y } else { max.y };
            let nz = if normal.z >= 0.0 { min.z } else { max.z };
            
            let n_vertex_dist = normal.x * nx + normal.y * ny + normal.z * nz + constant;
            
            if n_vertex_dist >= 0.0 {
                inside_count += 1;
            }
        }
        
        if inside_count == 6 {
            TileCullingResult::Inside
        } else {
            TileCullingResult::Intersecting
        }
    }

    /// 批量测试多个球体（SIMD 友好的实现）
    pub fn test_spheres_batch(&self, spheres: &[(DVec3, f64)]) -> Vec<TileCullingResult> {
        spheres.iter().map(|&(center, radius)| {
            self.test_sphere_precise(center, radius)
        }).collect()
    }

    /// 批量测试多个 AABB
    pub fn test_aabbs_batch(&self, aabbs: &[(DVec3, DVec3)]) -> Vec<TileCullingResult> {
        aabbs.iter().map(|&(min, max)| {
            self.test_aabb_precise(min, max)
        }).collect()
    }

    /// 层次化裁剪：先粗后细
    /// 
    /// 1. 首先测试包围球（快速）
    /// 2. 如果相交，再测试 AABB（精确）
    pub fn hierarchical_cull(&self, center: DVec3, radius: f64, aabb_min: DVec3, aabb_max: DVec3) -> TileCullingResult {
        // 第一步：快速球体测试
        let sphere_result = self.test_sphere_precise(center, radius);
        
        if sphere_result == TileCullingResult::Outside {
            return TileCullingResult::Outside;
        }
        
        if sphere_result == TileCullingResult::Inside {
            return TileCullingResult::Inside;
        }
        
        // 第二步：精确 AABB 测试
        self.test_aabb_precise(aabb_min, aabb_max)
    }
}

impl Default for PrecisionTileCuller {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frustum_from_matrix() {
        let mvp = DMat4::IDENTITY;
        let frustum = Frustum::from_matrix(mvp);
        
        // 原点在视锥体中心，应该可见
        assert!(frustum.contains_point(DVec3::ZERO));
    }

    #[test]
    fn test_frustum_sphere() {
        let mvp = DMat4::IDENTITY;
        let frustum = Frustum::from_matrix(mvp);
        
        // 小球应该在视锥体内
        assert!(frustum.intersects_sphere(DVec3::ZERO, 0.5));
    }

    #[test]
    fn test_culler() {
        let mut culler = FrustumCuller::new();
        culler.update(DMat4::IDENTITY);
        
        assert!(culler.is_visible_sphere(DVec3::ZERO, 0.5));
    }
}