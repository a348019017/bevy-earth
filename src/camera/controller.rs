//! 相机控制器模块
//!
//! 实现类似 Cesium ScreenSpaceCameraController 的相机控制器
//! 支持鼠标拖拽、滚轮缩放、惯性滑动、键盘控制、飞行模式等功能

use bevy::prelude::*;
use glam::{DVec2, DVec3, DMat4};
use std::collections::VecDeque;

use crate::core::WGS84;
use crate::camera::EarthCamera;

/// 地球半径（米）
const EARTH_RADIUS: f64 = 6371000.0;

/// 相机路径记录的最大帧数
const MAX_PATH_FRAMES: usize = 3600; // 约 1 分钟 @ 60fps

/// EarthCameraController 组件
/// 
/// 类似 Cesium 的 ScreenSpaceCameraController，提供完整的相机控制功能
#[derive(Component, Debug, Clone)]
pub struct EarthCameraController {
    // ============ 控制标志 ============
    /// 是否允许平移
    pub enable_translate: bool,
    /// 是否允许旋转
    pub enable_rotate: bool,
    /// 是否允许缩放
    pub enable_zoom: bool,
    /// 是否允许倾斜
    pub enable_tilt: bool,
    /// 是否允许自由视角（类似 Cesium 的 trackball）
    pub enable_look: bool,

    // ============ 惯性设置 ============
    /// 旋转惯性 (0-1, 越大惯性越大)
    pub inertia_spin: f64,
    /// 平移惯性 (0-1)
    pub inertia_translate: f64,
    /// 缩放惯性 (0-1)
    pub inertia_zoom: f64,

    // ============ 距离限制 ============
    /// 最小缩放距离（米，相对于地球表面）
    pub minimum_zoom_distance: f64,
    /// 最大缩放距离（米，相对于地球表面）
    pub maximum_zoom_distance: f64,
    /// 切换到自由视角的最小高度（米）
    pub minimum_trackball_height: f64,

    // ============ 角度限制 ============
    /// 最大倾斜角度（弧度）
    pub maximum_tilt_angle: f64,

    // ============ 敏感度设置 ============
    /// 旋转敏感度
    pub rotation_sensitivity: f64,
    /// 缩放敏感度
    pub zoom_sensitivity: f64,
    /// 平移敏感度
    pub translate_sensitivity: f64,
    /// 倾斜敏感度
    pub tilt_sensitivity: f64,
    /// 键盘移动敏感度
    pub keyboard_sensitivity: f64,

    // ============ 飞行模式设置 ============
    /// 是否启用飞行模式
    pub fly_mode_enabled: bool,
    /// 飞行速度（米/秒）
    pub flight_speed: f64,

    // ============ 路径录制设置 ============
    /// 是否正在录制路径
    pub path_recording: bool,
    /// 是否正在回放路径
    pub path_playback: bool,
    /// 录制路径索引
    pub playback_index: usize,

    // ============ 内部状态（运行时） ============
    /// 惯性状态 - 当前速度
    pub(in crate::camera) inertia_velocity: InertiaVelocity,
    /// 当前交互模式
    pub(in crate::camera) interaction_mode: InteractionMode,
    /// 上一帧鼠标位置
    pub(in crate::camera) last_mouse_position: Option<DVec2>,
    /// 触控状态 - 上一帧两指距离
    pub(in crate::camera) last_touch_distance: Option<f64>,
    /// 触控状态 - 上一帧两指角度
    pub(in crate::camera) last_touch_angle: Option<f64>,
    /// 是否处于 3D 模式（vs 2D 模式）
    pub(in crate::camera) is_3d_mode: bool,
    /// 键盘输入状态
    pub(in crate::camera) keyboard_state: KeyboardState,
    /// 相机路径记录
    pub(in crate::camera) camera_path: VecDeque<CameraPathFrame>,
    /// 动画目标（用于平滑过渡）
    pub(in crate::camera) animation_target: Option<AnimationTarget>,
}

/// 键盘输入状态
#[derive(Debug, Clone, Default)]
pub struct KeyboardState {
    /// 前进
    pub forward: bool,
    /// 后退
    pub backward: bool,
    /// 左移
    pub left: bool,
    /// 右移
    pub right: bool,
    /// 上升
    pub up: bool,
    /// 下降
    pub down: bool,
    /// 加速
    pub speed_up: bool,
    /// 减速
    pub speed_down: bool,
}

/// 惯性速度
#[derive(Debug, Clone, Default)]
pub struct InertiaVelocity {
    /// 旋转速度（经度，纬度）
    pub rotation: DVec2,
    /// 平移速度
    pub translate: DVec3,
    /// 缩放速度
    pub zoom: f64,
    /// 倾斜速度
    pub tilt: f64,
}

/// 交互模式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InteractionMode {
    /// 无交互
    #[default]
    None,
    /// 左键拖拽（旋转/平移）
    LeftDrag,
    /// 右键拖拽（缩放）
    RightDrag,
    /// 中键拖拽（倾斜）
    MiddleDrag,
    /// 滚轮（缩放）
    Wheel,
    /// 触控旋转
    TouchRotate,
    /// 触控缩放
    TouchZoom,
    /// 触控双指旋转+缩放
    TouchPinchRotate,
    /// 键盘控制
    Keyboard,
}

/// 相机路径帧
#[derive(Debug, Clone)]
pub struct CameraPathFrame {
    /// 位置
    pub position: DVec3,
    /// 经度
    pub longitude: f64,
    /// 纬度
    pub latitude: f64,
    /// 高度
    pub height: f64,
    /// 时间戳
    pub timestamp: f64,
}

/// 动画目标
#[derive(Debug, Clone)]
pub struct AnimationTarget {
    /// 目标位置
    pub target_position: DVec3,
    /// 目标高度
    pub target_height: f64,
    /// 动画开始时间
    pub start_time: f64,
    /// 动画持续时间（秒）
    pub duration: f64,
    /// 动画类型
    pub anim_type: AnimationType,
}

/// 动画类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnimationType {
    /// 飞向指定位置
    FlyTo,
    /// 平滑缩放
    ZoomTo,
    /// 平滑旋转
    RotateTo,
}

impl Default for EarthCameraController {
    fn default() -> Self {
        Self {
            // 控制标志
            enable_translate: true,
            enable_rotate: true,
            enable_zoom: true,
            enable_tilt: true,
            enable_look: true,

            // 惯性设置
            inertia_spin: 0.9,
            inertia_translate: 0.9,
            inertia_zoom: 0.9,

            // 距离限制
            minimum_zoom_distance: 100.0,
            maximum_zoom_distance: 50000000.0,
            minimum_trackball_height: 5000000.0,

            // 角度限制
            maximum_tilt_angle: 1.2, // 约 68.75 度

            // 敏感度
            rotation_sensitivity: 0.005,
            zoom_sensitivity: 0.5,
            translate_sensitivity: 0.1,
            tilt_sensitivity: 0.005,
            keyboard_sensitivity: 1000.0,

            // 飞行模式
            fly_mode_enabled: false,
            flight_speed: 1000.0,

            // 路径录制
            path_recording: false,
            path_playback: false,
            playback_index: 0,

            // 内部状态
            inertia_velocity: InertiaVelocity::default(),
            interaction_mode: InteractionMode::None,
            last_mouse_position: None,
            last_touch_distance: None,
            last_touch_angle: None,
            is_3d_mode: true,
            keyboard_state: KeyboardState::default(),
            camera_path: VecDeque::with_capacity(MAX_PATH_FRAMES),
            animation_target: None,
        }
    }
}

impl EarthCameraController {
    /// 开始录制相机路径
    pub fn start_path_recording(&mut self) {
        self.path_recording = true;
        self.camera_path.clear();
    }

    /// 停止录制相机路径
    pub fn stop_path_recording(&mut self) {
        self.path_recording = false;
    }

    /// 开始回放相机路径
    pub fn start_path_playback(&mut self) {
        self.path_playback = true;
        self.playback_index = 0;
    }

    /// 停止回放相机路径
    pub fn stop_path_playback(&mut self) {
        self.path_playback = false;
    }

    /// 飞向指定位置（带动画）
    pub fn fly_to(&mut self, latitude: f64, longitude: f64, height: f64, duration: f64) {
        self.animation_target = Some(AnimationTarget {
            target_position: WGS84.geodetic_to_cartesian(latitude, longitude, height),
            target_height: height,
            start_time: 0.0, // 将在系统设置
            duration,
            anim_type: AnimationType::FlyTo,
        });
    }

    /// 切换飞行模式
    pub fn toggle_fly_mode(&mut self) {
        self.fly_mode_enabled = !self.fly_mode_enabled;
    }
}

/// CameraControllerPlugin 插件
pub struct CameraControllerPlugin;

impl Plugin for CameraControllerPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        app.add_systems(
            bevy::prelude::Update,
            (
                camera_controller_update,
                handle_keyboard_input,
                handle_mouse_input,
                handle_touch_input,
                apply_inertia,
                apply_animation,
                record_camera_path,
                playback_camera_path,
                constrain_camera,
            )
                .chain(),
        );
    }
}

/// 主更新系统
fn camera_controller_update(
    mut query: Query<(&EarthCamera, &mut EarthCameraController)>,
) {
    for (camera, mut controller) in query.iter_mut() {
        // 根据高度判断是否 3D 模式
        controller.is_3d_mode = camera.height > controller.minimum_trackball_height;
    }
}

/// 处理键盘输入（WASD + 方向键 + Q/E 上升/下降）
fn handle_keyboard_input(
    mut query: Query<(&mut EarthCamera, &mut EarthCameraController)>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
) {
    for (mut camera, mut controller) in query.iter_mut() {
        // 读取键盘状态
        let mut keyboard_state = &mut controller.keyboard_state;
        
        // WASD 控制
        keyboard_state.forward = keyboard_input.pressed(KeyCode::KeyW) 
            || keyboard_input.pressed(KeyCode::ArrowUp);
        keyboard_state.backward = keyboard_input.pressed(KeyCode::KeyS) 
            || keyboard_input.pressed(KeyCode::ArrowDown);
        keyboard_state.left = keyboard_input.pressed(KeyCode::KeyA) 
            || keyboard_input.pressed(KeyCode::ArrowLeft);
        keyboard_state.right = keyboard_input.pressed(KeyCode::KeyD) 
            || keyboard_input.pressed(KeyCode::ArrowRight);
        
        // Q/E 上升/下降
        keyboard_state.up = keyboard_input.pressed(KeyCode::KeyQ);
        keyboard_state.down = keyboard_input.pressed(KeyCode::KeyE);
        
        // Shift 加速
        keyboard_state.speed_up = keyboard_input.pressed(KeyCode::ShiftLeft) 
            || keyboard_input.pressed(KeyCode::ShiftRight);
        
        // Space 切换飞行模式
        if keyboard_input.just_pressed(KeyCode::Space) {
            controller.toggle_fly_mode();
        }

        // 计算移动
        let has_keyboard_input = keyboard_state.forward 
            || keyboard_state.backward 
            || keyboard_state.left 
            || keyboard_state.right
            || keyboard_state.up 
            || keyboard_state.down;

        if has_keyboard_input {
            controller.interaction_mode = InteractionMode::Keyboard;
            
            // 计算速度
            let base_speed = controller.keyboard_sensitivity;
            let speed_multiplier = if keyboard_state.speed_up { 5.0 } else { 1.0 };
            let dt = time.delta_seconds() as f64;
            let move_speed = base_speed * speed_multiplier * dt;

            // 计算相机方向
            let (lat, lon, height) = WGS84.cartesian_to_geodetic(camera.position);
            let surface_normal = WGS84.geodetic_surface_normal(lat, lon);
            
            // 获取东向和北向向量
            let east = DVec3::new(-lon.sin(), lon.cos(), 0.0).normalize();
            let north = surface_normal.cross(east).normalize();
            
            let mut move_delta = DVec3::ZERO;

            if controller.fly_mode_enabled {
                // 飞行模式：自由移动
                // 前/后：沿视线方向
                let camera_direction = camera.position.normalize();
                
                if keyboard_state.forward {
                    move_delta += camera_direction * move_speed;
                }
                if keyboard_state.backward {
                    move_delta -= camera_direction * move_speed;
                }
                if keyboard_state.left {
                    move_delta -= east * move_speed;
                }
                if keyboard_state.right {
                    move_delta += east * move_speed;
                }
                if keyboard_state.up {
                    move_delta += surface_normal * move_speed;
                }
                if keyboard_state.down {
                    move_delta -= surface_normal * move_speed;
                }
            } else {
                // 地理模式：只能在地球表面移动
                if keyboard_state.forward {
                    move_delta += north * move_speed;
                }
                if keyboard_state.backward {
                    move_delta -= north * move_speed;
                }
                if keyboard_state.left {
                    move_delta -= east * move_speed;
                }
                if keyboard_state.right {
                    move_delta += east * move_speed;
                }
            }

            // 应用移动
            if move_delta.length() > 0.0 {
                if controller.fly_mode_enabled {
                    camera.position += move_delta;
                    camera.height = camera.position.length() - EARTH_RADIUS;
                } else {
                    // 保持高度恒定
                    camera.position += move_delta;
                    camera.position = camera.position.normalize() * (height + EARTH_RADIUS);
                    camera.height = height;
                }
            }
        } else if controller.interaction_mode == InteractionMode::Keyboard {
            controller.interaction_mode = InteractionMode::None;
        }
    }
}

/// 处理鼠标输入
fn handle_mouse_input(
    mut query: Query<(&mut EarthCamera, &mut EarthCameraController)>,
    mouse_button_input: Res<ButtonInput<MouseButton>>,
    mouse_wheel_events: EventReader<MouseWheel>,
    windows: Query<&Window>,
) {
    let window = windows.single();
    let Some(cursor_position) = window.cursor_position() else {
        return;
    };
    let current_mouse = DVec2::new(cursor_position.x as f64, cursor_position.y as f64);

    // 获取屏幕尺寸用于归一化
    let screen_size = DVec2::new(
        window.width() as f64,
        window.height() as f64,
    );

    for (mut camera, mut controller) in query.iter_mut() {
        // 处理滚轮缩放
        for event in mouse_wheel_events.read() {
            if controller.enable_zoom {
                let zoom_delta = -event.y as f64 * controller.zoom_sensitivity * 1000.0;
                camera.zoom(zoom_delta);
                controller.inertia_velocity.zoom = zoom_delta;
            }
        }

        // 处理鼠标按钮
        let left_pressed = mouse_button_input.pressed(MouseButton::Left);
        let right_pressed = mouse_button_input.pressed(MouseButton::Right);
        let middle_pressed = mouse_button_input.pressed(MouseButton::Middle);
        
        // Ctrl+左键 = 倾斜
        let ctrl_pressed = mouse_button_input.pressed(KeyCode::ControlLeft) 
            || mouse_button_input.pressed(KeyCode::ControlRight);

        // 更新交互模式
        if left_pressed && !ctrl_pressed {
            if controller.interaction_mode == InteractionMode::None 
                || controller.interaction_mode == InteractionMode::Keyboard {
                controller.interaction_mode = InteractionMode::LeftDrag;
                controller.last_mouse_position = Some(current_mouse);
                controller.inertia_velocity = InertiaVelocity::default();
            }
        } else if right_pressed {
            if controller.interaction_mode == InteractionMode::None 
                || controller.interaction_mode == InteractionMode::Keyboard {
                controller.interaction_mode = InteractionMode::RightDrag;
                controller.last_mouse_position = Some(current_mouse);
                controller.inertia_velocity = InertiaVelocity::default();
            }
        } else if middle_pressed || (left_pressed && ctrl_pressed) {
            if controller.interaction_mode == InteractionMode::None 
                || controller.interaction_mode == InteractionMode::Keyboard {
                controller.interaction_mode = InteractionMode::MiddleDrag;
                controller.last_mouse_position = Some(current_mouse);
                controller.inertia_velocity = InertiaVelocity::default();
            }
        } else {
            if controller.interaction_mode != InteractionMode::None 
                && controller.interaction_mode != InteractionMode::Keyboard {
                controller.interaction_mode = InteractionMode::None;
            }
        }

        // 处理拖拽
        if let Some(last_pos) = controller.last_mouse_position {
            let delta = current_mouse - last_pos;

            match controller.interaction_mode {
                InteractionMode::LeftDrag => {
                    if controller.is_3d_mode && controller.enable_rotate {
                        // 3D 模式：旋转
                        let rot_delta = DVec2::new(
                            -delta.x * controller.rotation_sensitivity,
                            delta.y * controller.rotation_sensitivity,
                        );
                        camera.rotate(rot_delta.x, rot_delta.y);
                        controller.inertia_velocity.rotation = rot_delta;
                    } else if controller.enable_translate {
                        // 2D 模式：平移
                        let translate_delta = calculate_translate_delta(
                            &camera,
                            delta * controller.translate_sensitivity,
                        );
                        camera.position += translate_delta;
                        camera.position = camera.position.normalize() 
                            * (camera.height + EARTH_RADIUS);
                        controller.inertia_velocity.translate = translate_delta;
                    }
                }
                InteractionMode::RightDrag => {
                    if controller.enable_zoom {
                        // 右键拖拽：垂直移动缩放
                        let zoom_delta = -delta.y * controller.zoom_sensitivity * 100.0;
                        camera.zoom(zoom_delta);
                        controller.inertia_velocity.zoom = zoom_delta;
                    }
                }
                InteractionMode::MiddleDrag => {
                    if controller.enable_tilt {
                        // 倾斜
                        let tilt_delta = -delta.x * controller.tilt_sensitivity;
                        apply_tilt(&mut camera, tilt_delta, controller.maximum_tilt_angle);
                        controller.inertia_velocity.tilt = tilt_delta;
                    }
                }
                _ => {}
            }

            // 更新最后位置
            if controller.interaction_mode != InteractionMode::None {
                controller.last_mouse_position = Some(current_mouse);
            }
        }
    }
}

/// 处理触控输入（优化版：支持双指旋转+缩放）
fn handle_touch_input(
    mut query: Query<(&mut EarthCamera, &mut EarthCameraController)>,
    mut touch_events: EventReader<TouchInput>,
) {
    // 收集所有触控点
    let touches: Vec<_> = touch_events.read().collect();
    
    if touches.is_empty() {
        return;
    }

    for (mut camera, mut controller) in query.iter_mut() {
        match touches.len() {
            1 => {
                // 单指触控：旋转或平移
                if let Some(touch) = touches.first() {
                    let touch_pos = DVec2::new(touch.position.x as f64, touch.position.y as f64);
                    
                    if let Some(last_pos) = controller.last_mouse_position {
                        let delta = touch_pos - last_pos;
                        
                        if controller.is_3d_mode && controller.enable_rotate {
                            // 3D 模式：旋转
                            let rot_delta = DVec2::new(
                                -delta.x * controller.rotation_sensitivity,
                                delta.y * controller.rotation_sensitivity,
                            );
                            camera.rotate(rot_delta.x, rot_delta.y);
                            controller.inertia_velocity.rotation = rot_delta;
                        } else if controller.enable_translate {
                            // 2D 模式：平移
                            let translate_delta = calculate_translate_delta(
                                &camera,
                                delta * controller.translate_sensitivity,
                            );
                            camera.position += translate_delta;
                            camera.position = camera.position.normalize() 
                                * (camera.height + EARTH_RADIUS);
                            controller.inertia_velocity.translate = translate_delta;
                        }
                    }
                    
                    controller.last_mouse_position = Some(touch_pos);
                    controller.interaction_mode = InteractionMode::TouchRotate;
                }
            }
            2 => {
                // 双指触控：缩放 + 旋转
                let touch0 = touches[0].position;
                let touch1 = touches[1].position;
                
                let current_distance = (touch0 - touch1).length() as f64;
                let current_center = DVec2::new(
                    (touch0.x + touch1.x) as f64 / 2.0,
                    (touch0.y + touch1.y) as f64 / 2.0,
                );
                
                // 计算双指角度（用于旋转）
                let current_angle = (touch1.y - touch0.y).atan2(touch1.x - touch0.x) as f64;

                // 处理距离变化（缩放）
                if let Some(last_dist) = controller.last_touch_distance {
                    let distance_delta = current_distance - last_dist;
                    
                    if controller.enable_zoom {
                        let zoom_delta = distance_delta * controller.zoom_sensitivity * 2.0;
                        camera.zoom(zoom_delta);
                        controller.inertia_velocity.zoom = zoom_delta;
                    }
                }

                // 处理角度变化（旋转）
                if let Some(last_angle) = controller.last_touch_angle {
                    let angle_delta = current_angle - last_angle;
                    
                    if controller.enable_rotate && angle_delta.abs() > 0.01 {
                        // 双指旋转：绕垂直轴旋转
                        camera.rotate(angle_delta, 0.0);
                        controller.inertia_velocity.rotation = DVec2::new(angle_delta, 0.0);
                    }
                }

                // 更新状态
                controller.last_touch_distance = Some(current_distance);
                controller.last_touch_angle = Some(current_angle);
                controller.last_mouse_position = Some(current_center);
                controller.interaction_mode = InteractionMode::TouchPinchRotate;
            }
            _ => {
                // 三指或更多：暂不处理
            }
        }
    }
}

/// 应用惯性
fn apply_inertia(
    mut query: Query<(&mut EarthCamera, &mut EarthCameraController)>,
) {
    let inertia_decay = 0.95; // 每帧衰减

    for (mut camera, mut controller) in query.iter_mut() {
        // 跳过键盘和触控模式下的惯性应用
        if controller.interaction_mode == InteractionMode::Keyboard 
            || controller.interaction_mode == InteractionMode::TouchRotate
            || controller.interaction_mode == InteractionMode::TouchPinchRotate {
            continue;
        }

        // 应用旋转惯性
        if controller.inertia_velocity.rotation.length() > 0.0001 {
            if controller.enable_rotate {
                camera.rotate(
                    controller.inertia_velocity.rotation.x,
                    controller.inertia_velocity.rotation.y,
                );
            }
            controller.inertia_velocity.rotation *= controller.inertia_spin * inertia_decay;
        }

        // 应用平移惯性
        if controller.inertia_velocity.translate.length() > 0.001 {
            if controller.enable_translate {
                camera.position += controller.inertia_velocity.translate;
                camera.position = camera.position.normalize() 
                    * (camera.height + EARTH_RADIUS);
            }
            controller.inertia_velocity.translate *= controller.inertia_translate * inertia_decay;
        }

        // 应用缩放惯性
        if controller.inertia_velocity.zoom.abs() > 0.1 {
            if controller.enable_zoom {
                camera.zoom(controller.inertia_velocity.zoom);
            }
            controller.inertia_velocity.zoom *= controller.inertia_zoom * inertia_decay;
        }

        // 应用倾斜惯性
        if controller.inertia_velocity.tilt.abs() > 0.0001 {
            if controller.enable_tilt {
                apply_tilt(&mut camera, controller.inertia_velocity.tilt, controller.maximum_tilt_angle);
            }
            controller.inertia_velocity.tilt *= controller.inertia_spin * inertia_decay;
        }
    }
}

/// 应用动画过渡
fn apply_animation(
    mut query: Query<(&mut EarthCamera, &mut EarthCameraController)>,
    time: Res<Time>,
) {
    for (mut camera, mut controller) in query.iter_mut() {
        if let Some(ref mut anim) = controller.animation_target {
            let elapsed = time.elapsed_seconds() as f64 - anim.start_time;
            let t = (elapsed / anim.duration).clamp(0.0, 1.0);
            
            // 使用缓动函数
            let eased_t = ease_in_out_cubic(t);

            match anim.anim_type {
                AnimationType::FlyTo => {
                    // 插值位置
                    let start_pos = camera.position;
                    let target_pos = anim.target_position;
                    
                    camera.position = start_pos.lerp(target_pos, eased_t);
                    camera.height = camera.position.length() - EARTH_RADIUS;
                }
                AnimationType::ZoomTo => {
                    // 插值高度
                    let start_height = camera.height;
                    let target_height = anim.target_height;
                    let new_height = start_height + (target_height - start_height) * eased_t;
                    
                    let direction = camera.position.normalize();
                    camera.position = direction * (new_height + EARTH_RADIUS);
                    camera.height = new_height;
                }
                AnimationType::RotateTo => {
                    // 实现旋转动画：绕地球自转
                    let start_pos = camera.position;
                    let rotation_angle = anim.target_position.x; // 使用 x 分量存储旋转角度
                    
                    // 计算旋转矩阵
                    let rotation = DMat4::from_rotation_y(rotation_angle * eased_t);
                    camera.position = rotation.transform_point3(start_pos);
                    camera.height = camera.position.length() - EARTH_RADIUS;
                }
            }

            // 动画结束
            if t >= 1.0 {
                controller.animation_target = None;
            }
        }
    }
}

/// 缓动函数：Ease-In-Out Cubic
fn ease_in_out_cubic(t: f64) -> f64 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// 录制相机路径
fn record_camera_path(
    mut query: Query<(&EarthCamera, &mut EarthCameraController)>,
    time: Res<Time>,
) {
    for (camera, mut controller) in query.iter_mut() {
        if controller.path_recording {
            let (lat, lon, height) = WGS84.cartesian_to_geodetic(camera.position);
            
            let frame = CameraPathFrame {
                position: camera.position,
                longitude: lon,
                latitude: lat,
                height,
                timestamp: time.elapsed_seconds() as f64,
            };
            
            // 添加到路径，移除旧帧
            if controller.camera_path.len() >= MAX_PATH_FRAMES {
                controller.camera_path.pop_front();
            }
            controller.camera_path.push_back(frame);
        }
    }
}

/// 回放相机路径
fn playback_camera_path(
    mut query: Query<(&mut EarthCamera, &mut EarthCameraController)>,
) {
    for (mut camera, mut controller) in query.iter_mut() {
        if controller.path_playback {
            if let Some(frame) = controller.camera_path.get(controller.playback_index) {
                camera.position = frame.position;
                camera.height = frame.height;
                
                controller.playback_index += 1;
                
                // 循环播放
                if controller.playback_index >= controller.camera_path.len() {
                    controller.playback_index = 0;
                }
            }
        }
    }
}

/// 限制相机
fn constrain_camera(
    mut query: Query<(&mut EarthCamera, &mut EarthCameraController)>,
) {
    for (mut camera, controller) in query.iter_mut() {
        // 限制最小/最大缩放距离
        let min_dist = EARTH_RADIUS + controller.minimum_zoom_distance;
        let max_dist = EARTH_RADIUS + controller.maximum_zoom_distance;
        
        let distance = camera.position.length();
        if distance < min_dist {
            camera.position = camera.position.normalize() * min_dist;
            camera.height = controller.minimum_zoom_distance;
        } else if distance > max_dist {
            camera.position = camera.position.normalize() * max_dist;
            camera.height = controller.maximum_zoom_distance;
        }

        // 限制相机不穿过地球表面
        let surface_distance = camera.position.length() - EARTH_RADIUS;
        if surface_distance < controller.minimum_zoom_distance {
            camera.position = camera.position.normalize() 
                * (EARTH_RADIUS + controller.minimum_zoom_distance);
            camera.height = controller.minimum_zoom_distance;
        }

        // 更新高度
        camera.height = camera.position.length() - EARTH_RADIUS;

        // 限制纬度范围（防止翻转）
        let (lat, lon, height) = WGS84.cartesian_to_geodetic(camera.position);
        if lat.abs() > 1.55 {
            // 约 ±88.8 度
            let clamped_lat = lat.signum() * 1.55;
            camera.position = WGS84.geodetic_to_cartesian(clamped_lat, lon, height);
            camera.height = height;
        }
    }
}

/// 计算平移增量
fn calculate_translate_delta(camera: &EarthCamera, pixel_delta: DVec2) -> DVec3 {
    let (lat, lon, height) = WGS84.cartesian_to_geodetic(camera.position);
    
    // 根据高度调整缩放
    let scale = height / 1000000.0;
    
    let east = DVec3::new(-lon.sin(), lon.cos(), 0.0).normalize();
    let north = camera.position.normalize().cross(east).normalize();
    
    east * (-pixel_delta.x * scale) + north * (pixel_delta.y * scale)
}

/// 应用倾斜
fn apply_tilt(camera: &mut EarthCamera, tilt_delta: f64, max_tilt: f64) {
    let (lat, lon, height) = WGS84.cartesian_to_geodetic(camera.position);
    
    // 计算当前倾斜角（相机方向与表面法线的夹角）
    let surface_normal = WGS84.geodetic_surface_normal(lat, lon);
    let camera_direction = camera.position.normalize();
    let current_tilt = surface_normal.dot(camera_direction).acos();
    
    // 应用倾斜变化，但限制在最大角度内
    let new_tilt = (current_tilt + tilt_delta).clamp(0.0, max_tilt);
    let tilt_ratio = if current_tilt > 0.001 {
        new_tilt / current_tilt
    } else {
        1.0
    };
    
    // 调整相机位置以实现倾斜效果
    if tilt_ratio > 0.0 && tilt_ratio < 10.0 {
        let new_direction = camera_direction * tilt_ratio;
        let new_pos = new_direction * (height + EARTH_RADIUS);
        
        if new_pos.length() >= EARTH_RADIUS + 100.0 {
            camera.position = new_pos;
        }
    }
}

impl EarthCamera {
    /// 缩放（改变高度）
    pub fn zoom(&mut self, delta: f64) {
        let current_height = self.height;
        self.height = (current_height + delta).max(100.0);
        self.position = self.position.normalize() * (self.height + EARTH_RADIUS);
    }

    /// 旋转
    pub fn rotate(&mut self, delta_longitude: f64, delta_latitude: f64) {
        let (lat, lon, height) = WGS84.cartesian_to_geodetic(self.position);
        
        let new_lat = (lat + delta_latitude).clamp(-1.55, 1.55); // 约 ±88.8 度
        let new_lon = lon + delta_longitude;
        
        self.position = WGS84.geodetic_to_cartesian(new_lat, new_lon, height);
        self.height = height;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_controller() {
        let controller = EarthCameraController::default();
        
        assert!(controller.enable_rotate);
        assert!(controller.enable_zoom);
        assert!(controller.enable_translate);
        assert!(controller.enable_tilt);
        assert!(controller.enable_look);
        
        assert_eq!(controller.minimum_zoom_distance, 100.0);
        assert_eq!(controller.maximum_zoom_distance, 50000000.0);
        
        // 验证默认飞行模式关闭
        assert!(!controller.fly_mode_enabled);
        assert!(!controller.path_recording);
        assert!(!controller.path_playback);
    }

    #[test]
    fn test_interaction_mode() {
        let mode = InteractionMode::None;
        assert_eq!(mode, InteractionMode::None);
        
        let mode = InteractionMode::LeftDrag;
        assert_ne!(mode, InteractionMode::None);
        
        let mode = InteractionMode::TouchPinchRotate;
        assert_eq!(mode as u8, InteractionMode::TouchPinchRotate as u8);
    }

    #[test]
    fn test_keyboard_state() {
        let mut state = KeyboardState::default();
        
        assert!(!state.forward);
        assert!(!state.backward);
        assert!(!state.left);
        assert!(!state.right);
        
        state.forward = true;
        state.speed_up = true;
        
        assert!(state.forward);
        assert!(state.speed_up);
    }

    #[test]
    fn test_animation_target() {
        let target = AnimationTarget {
            target_position: DVec3::new(1.0, 2.0, 3.0),
            target_height: 10000.0,
            start_time: 0.0,
            duration: 2.0,
            anim_type: AnimationType::FlyTo,
        };
        
        assert_eq!(target.anim_type, AnimationType::FlyTo);
        assert_eq!(target.duration, 2.0);
    }

    #[test]
    fn test_ease_in_out_cubic() {
        // 测试边界值
        assert!((ease_in_out_cubic(0.0) - 0.0).abs() < 0.001);
        assert!((ease_in_out_cubic(1.0) - 1.0).abs() < 0.001);
        
        // 测试中间值
        let mid = ease_in_out_cubic(0.5);
        assert!((mid - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_camera_path_frame() {
        let frame = CameraPathFrame {
            position: DVec3::new(0.0, 0.0, 7000000.0),
            longitude: 116.4074f64.to_radians(),
            latitude: 39.9042f64.to_radians(),
            height: 100000.0,
            timestamp: 0.0,
        };
        
        assert_eq!(frame.longitude.to_degrees(), 116.4074);
        assert_eq!(frame.latitude.to_degrees(), 39.9042);
        assert_eq!(frame.height, 100000.0);
    }

    #[test]
    fn test_inertia_velocity() {
        let velocity = InertiaVelocity {
            rotation: DVec2::new(0.1, 0.2),
            translate: DVec3::new(1.0, 2.0, 3.0),
            zoom: 100.0,
            tilt: 0.05,
        };
        
        assert_eq!(velocity.rotation.length(), 0.1f64.powi(2) + 0.2f64.powi(2)).sqrt();
        assert!(velocity.translate.length() > 0.0);
    }

    #[test]
    fn test_controller_toggle_fly_mode() {
        let mut controller = EarthCameraController::default();
        
        assert!(!controller.fly_mode_enabled);
        
        controller.toggle_fly_mode();
        assert!(controller.fly_mode_enabled);
        
        controller.toggle_fly_mode();
        assert!(!controller.fly_mode_enabled);
    }

    #[test]
    fn test_controller_path_recording() {
        let mut controller = EarthCameraController::default();
        
        assert!(!controller.path_recording);
        assert_eq!(controller.camera_path.len(), 0);
        
        controller.start_path_recording();
        assert!(controller.path_recording);
        
        controller.stop_path_recording();
        assert!(!controller.path_recording);
    }

    #[test]
    fn test_controller_fly_to() {
        let mut controller = EarthCameraController::default();
        
        controller.fly_to(39.9042f64.to_radians(), 116.4074f64.to_radians(), 10000.0, 2.0);
        
        assert!(controller.animation_target.is_some());
        
        if let Some(anim) = controller.animation_target {
            assert_eq!(anim.anim_type, AnimationType::FlyTo);
            assert_eq!(anim.duration, 2.0);
        }
    }
}
