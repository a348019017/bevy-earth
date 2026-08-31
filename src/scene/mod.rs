//! 场景模块 - 场景状态管理、视锥体裁剪和后处理效果
//!
//! 参考 Cesium Scene 模块，提供场景状态、渲染模式和上下文管理
//!
//! # 模块结构
//!
//! - [`mod@frustum`] - 视锥体定义和裁剪算法
//! - [`mod@post_process`] - 后处理效果（Bloom、DOF）
//!
//! # 主要功能
//!
//! - 场景状态管理（Scene State）
//! - 视锥体裁剪（Culling）
//! - 后处理管线（Post Processing）

use bevy::prelude::*;
use std::time::Instant;

/// 场景渲染模式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneMode {
    /// 3D 模式
    ThreeD,
    /// 2D 模式（正交）
    TwoD,
    /// Columbus 视图（2.5D）
    ColumbusView,
    /// 虚拟现实
    VR,
}

impl Default for SceneMode {
    fn default() -> Self {
        Self::ThreeD
    }
}

/// 场景状态
#[derive(Debug, Clone)]
pub struct SceneState {
    /// 当前渲染模式
    pub mode: SceneMode,
    /// 是否启用请求渲染模式（Cesium requestRenderMode）
    pub request_render_mode: bool,
    /// 渲染请求计数器
    pub render_request_count: u32,
    /// 上一帧时间戳
    pub last_frame_time: f64,
    /// 帧序号
    pub frame_number: u64,
    /// 场景是否需要渲染
    pub needs_render: bool,
    /// 是否启用深度测试
    pub depth_test_enabled: bool,
    /// 是否启用背面剔除
    pub cull_back_faces: bool,
    /// 场景时间（用于动画）
    pub time: f64,
}

impl Default for SceneState {
    fn default() -> Self {
        Self {
            mode: SceneMode::ThreeD,
            request_render_mode: false,
            render_request_count: 0,
            last_frame_time: 0.0,
            frame_number: 0,
            needs_render: true,
            depth_test_enabled: true,
            cull_back_faces: true,
            time: 0.0,
        }
    }
}

impl SceneState {
    /// 请求渲染（用于 requestRenderMode）
    pub fn request_render(&mut self) {
        self.render_request_count += 1;
        self.needs_render = true;
    }

    /// 帧完成
    pub fn frame_complete(&mut self, delta_time: f64) {
        self.frame_number += 1;
        self.last_frame_time = delta_time;
        
        if !self.request_render_mode {
            self.needs_render = true;
        }
    }

    /// 切换渲染模式
    pub fn set_mode(&mut self, mode: SceneMode) {
        if self.mode != mode {
            self.mode = mode;
            self.request_render();
        }
    }

    /// 启用/禁用请求渲染模式
    pub fn set_request_render_mode(&mut self, enabled: bool) {
        self.request_render_mode = enabled;
        if enabled {
            self.needs_render = false;
        } else {
            self.needs_render = true;
        }
    }
}

/// 场景渲染配置
#[derive(Debug, Clone)]
pub struct SceneOptions {
    /// 天空盒可见
    pub show_sky_box: bool,
    /// 天空大气可见
    pub show_sky_atmosphere: bool,
    /// 地球可见
    pub show_earth: bool,
    /// 地球大气可见
    pub show_ground_atmosphere: bool,
    /// 海洋可见
    pub show_ocean: bool,
    /// 地面可见
    pub show_ground: bool,
    /// 阴影启用
    pub shadows_enabled: bool,
    /// 高亮渲染
    pub high_dlight: bool,
    /// 帧率显示
    pub show_fps: bool,
    /// 抗锯齿
    pub antialias: bool,
}

impl Default for SceneOptions {
    fn default() -> Self {
        Self {
            show_sky_box: true,
            show_sky_atmosphere: true,
            show_earth: true,
            show_ground_atmosphere: true,
            show_ocean: true,
            show_ground: true,
            shadows_enabled: false,
            high_dlight: false,
            show_fps: false,
            antialias: true,
        }
    }
}

/// 场景上下文（传递给渲染系统）
#[derive(Debug, Clone)]
pub struct SceneContext {
    /// 场景状态
    pub state: SceneState,
    /// 场景选项
    pub options: SceneOptions,
    /// 相机位置
    pub camera_position: DVec3,
    /// 相机方向
    pub camera_direction: DVec3,
    /// 视图矩阵
    pub view_matrix: DMat4,
    /// 投影矩阵
    pub projection_matrix: DMat4,
    /// 视锥体
    pub frustum: Option<super::frustum::Frustum>,
}

impl Default for SceneContext {
    fn default() -> Self {
        Self {
            state: SceneState::default(),
            options: SceneOptions::default(),
            camera_position: DVec3::ZERO,
            camera_direction: DVec3::new(0.0, 0.0, -1.0),
            view_matrix: DMat4::IDENTITY,
            projection_matrix: DMat4::IDENTITY,
            frustum: None,
        }
    }
}

impl SceneContext {
    /// 更新相机参数
    pub fn update_camera(
        &mut self,
        position: DVec3,
        direction: DVec3,
        view: DMat4,
        projection: DMat4,
    ) {
        self.camera_position = position;
        self.camera_direction = direction;
        self.view_matrix = view;
        self.projection_matrix = projection;
        
        // 更新视锥体
        let vp = projection * view;
        self.frustum = Some(super::frustum::Frustum::from_matrix(vp));
    }
}

use glam::DMat4;
use crate::core::DVec3;

/// 场景资源
#[derive(Resource, Default)]
pub struct Scene {
    pub context: SceneContext,
}

impl Scene {
    pub fn new() -> Self {
        Self {
            context: SceneContext::default(),
        }
    }

    /// 请求渲染
    pub fn request_render(&mut self) {
        self.context.state.request_render();
    }

    /// 检查是否需要渲染
    pub fn needs_render(&self) -> bool {
        self.context.state.needs_render
    }
}

/// 场景系统（更新场景状态）
pub fn update_scene_state(
    mut scene: ResMut<Scene>,
    time: Res<Time>,
) {
    // 更新时间
    scene.context.state.time += time.delta_seconds_f64();
    
    // 如果不是请求渲染模式，标记需要渲染
    if !scene.context.state.request_render_mode {
        scene.context.state.needs_render = true;
    }
}