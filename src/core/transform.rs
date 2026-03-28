//! 坐标变换模块

use glam::{DMat4, DVec3, Mat4, Vec3};

/// 坐标变换矩阵
pub type Matrix4 = Mat4;
pub type Matrix4d = DMat4;

/// 从视口坐标获取射线
pub fn get_pick_ray(
    canvas_width: f64,
    canvas_height: f64,
    mouse_x: f64,
    mouse_y: f64,
    view_matrix: &Matrix4d,
    projection_matrix: &Matrix4d,
) -> (DVec3, DVec3) {
    // 归一化设备坐标 (-1 到 1)
    let ndc_x = (mouse_x / canvas_width) * 2.0 - 1.0;
    let ndc_y = 1.0 - (mouse_y / canvas_height) * 2.0;
    
    // 逆投影矩阵
    let inv_proj = projection_matrix.inverse();
    let inv_view = view_matrix.inverse();
    
    // 近平面和远平面上的点
    let near_point = inv_proj * DVec3::new(ndc_x, ndc_y, -1.0);
    let far_point = inv_proj * DVec3::new(ndc_x, ndc_y, 1.0);
    
    let near_world = inv_view * DVec3::new(
        near_point.x / near_point.w,
        near_point.y / near_point.w,
        near_point.z / near_point.w,
    );
    
    let far_world = inv_view * DVec3::new(
        far_point.x / far_point.w,
        far_point.y / far_point.w,
        far_point.z / far_point.w,
    );
    
    let origin = near_world;
    let direction = (far_world - near_world).normalize();
    
    (origin, direction)
}

/// 计算视图矩阵（从相机位置和目标）
pub fn compute_view_matrix(
    eye: DVec3,
    target: DVec3,
    up: DVec3,
) -> Matrix4d {
    let z_axis = (eye - target).normalize();
    let x_axis = up.cross(z_axis).normalize();
    let y_axis = z_axis.cross(x_axis);
    
    Matrix4d::from_cols(
        DVec4::new(x_axis.x, y_axis.x, z_axis.x, 0.0),
        DVec4::new(x_axis.y, y_axis.y, z_axis.y, 0.0),
        DVec4::new(x_axis.z, y_axis.z, z_axis.z, 0.0),
        DVec4::new(-x_axis.dot(eye), -y_axis.dot(eye), -z_axis.dot(eye), 1.0),
    )
}

/// 计算透视投影矩阵
pub fn compute_perspective_matrix(
    fov_y: f64,
    aspect: f64,
    near: f64,
    far: f64,
) -> Matrix4d {
    let tan_half_fov = (fov_y / 2.0).tan();
    
    let mut result = Matrix4d::ZERO;
    result.x_axis.x = 1.0 / (aspect * tan_half_fov);
    result.y_axis.y = 1.0 / tan_half_fov;
    result.z_axis.z = -(far + near) / (far - near);
    result.z_axis.w = -1.0;
    result.w_axis.z = -(2.0 * far * near) / (far - near);
    
    result
}

/// 计算正交投影矩阵
pub fn compute_orthographic_matrix(
    left: f64,
    right: f64,
    bottom: f64,
    top: f64,
    near: f64,
    far: f64,
) -> Matrix4d {
    let mut result = Matrix4d::ZERO;
    
    result.x_axis.x = 2.0 / (right - left);
    result.y_axis.y = 2.0 / (top - bottom);
    result.z_axis.z = -2.0 / (far - near);
    
    result.w_axis.x = -(right + left) / (right - left);
    result.w_axis.y = -(top + bottom) / (top - bottom);
    result.w_axis.z = -(far + near) / (far - near);
    result.w_axis.w = 1.0;
    
    result
}

/// 视口变换矩阵（3D 到 2D）
pub fn compute_viewport_transform(
    viewport_width: f64,
    viewport_height: f64,
) -> Matrix4d {
    Matrix4d::from_cols(
        DVec4::new(viewport_width / 2.0, 0.0, 0.0, 0.0),
        DVec4::new(0.0, viewport_height / 2.0, 0.0, 0.0),
        DVec4::new(0.0, 0.0, 1.0, 0.0),
        DVec4::new(viewport_width / 2.0, viewport_height / 2.0, 0.0, 1.0),
    )
}

// 辅助类型
use glam::DVec4;