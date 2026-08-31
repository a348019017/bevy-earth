//! 标签/标注组件
//!
//! 支持文本标注、字体、颜色等属性

use bevy::prelude::*;
use crate::core::Cartesian3;

/// 标签对齐方式
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LabelAlignment {
    /// 左对齐
    Left,
    /// 居中
    Center,
    /// 右对齐
    Right,
}

/// 标签显示模式
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LabelDisplayMode {
    /// 始终显示
    Always,
    /// 距离小于阈值时显示
    Distance,
    /// 随相机距离缩放
    ScaleWithDistance,
    /// 仅在俯视角度显示
    Fading,
}

/// 标签组件
#[derive(Component, Debug, Clone)]
pub struct Label {
    /// 文本内容
    pub text: String,
    /// 位置（地心坐标）
    pub position: Cartesian3,
    /// 位置（经纬度，高度）
    pub coordinates: Option<(f64, f64, f64)>,
    /// 字体名称
    pub font: Option<String>,
    /// 字体大小（像素）
    pub font_size: f32,
    /// 文本颜色
    pub color: Color,
    /// 背景颜色
    pub background_color: Option<Color>,
    /// 边框颜色
    pub border_color: Option<Color>,
    /// 边框宽度
    pub border_width: Option<Vec2>,
    /// 内边距
    pub padding: Vec4,
    /// 对齐方式
    pub alignment: LabelAlignment,
    /// 水平偏移（像素）
    pub horizontal_offset: f32,
    /// 垂直偏移（像素）
    pub vertical_offset: f32,
    /// 是否启用描边
    pub outline_enabled: bool,
    /// 描边颜色
    pub outline_color: Color,
    /// 描边宽度
    pub outline_width: f32,
    /// 显示模式
    pub display_mode: LabelDisplayMode,
    /// 距离阈值（当 display_mode 为 Distance 时）
    pub distance_threshold: f64,
    /// 最小缩放（用于 ScaleWithDistance）
    pub min_scale: f32,
    /// 最大缩放（用于 ScaleWithDistance）
    pub max_scale: f32,
    /// 淡入距离
    pub fade_in_distance: f64,
    /// 淡出距离
    pub fade_out_distance: f64,
    /// 是否始终面向相机
    pub face_camera: bool,
    /// 是否显示在地面
    pub clamp_to_ground: bool,
    /// 是否可见
    pub visible: bool,
    /// 禁用深度测试（始终在最前）
    pub disable_depth_test: bool,
}

impl Default for Label {
    fn default() -> Self {
        Self {
            text: String::new(),
            position: Cartesian3::ZERO,
            coordinates: None,
            font: None,
            font_size: 16.0,
            color: Color::WHITE,
            background_color: Some(Color::rgba(0.0, 0.0, 0.0, 0.5)),
            border_color: None,
            border_width: None,
            padding: Vec4::new(4.0, 2.0, 4.0, 2.0),
            alignment: LabelAlignment::Center,
            horizontal_offset: 0.0,
            vertical_offset: 0.0,
            outline_enabled: true,
            outline_color: Color::BLACK,
            outline_width: 2.0,
            display_mode: LabelDisplayMode::Always,
            distance_threshold: 1000000.0,
            min_scale: 0.5,
            max_scale: 2.0,
            fade_in_distance: 500000.0,
            fade_out_distance: 2000000.0,
            face_camera: true,
            clamp_to_ground: false,
            visible: true,
            disable_depth_test: false,
        }
    }
}

impl Label {
    /// 从文本创建标签
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..default()
        }
    }

    /// 从经纬度创建标签
    pub fn from_lat_lon(text: impl Into<String>, latitude: f64, longitude: f64, height: f64) -> Self {
        let position = crate::core::WGS84.geodetic_to_cartesian(latitude, longitude, height);
        Self {
            text: text.into(),
            position,
            coordinates: Some((latitude, longitude, height)),
            ..default()
        }
    }

    /// 从地心坐标创建标签
    pub fn from_cartesian(text: impl Into<String>, position: Cartesian3) -> Self {
        Self {
            text: text.into(),
            position,
            ..default()
        }
    }

    /// 设置字体大小
    pub fn with_font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    /// 设置颜色
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// 设置背景颜色
    pub fn with_background(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// 无背景
    pub fn without_background(mut self) -> Self {
        self.background_color = None;
        self.border_color = None;
        self
    }

    /// 设置水平偏移
    pub fn with_offset(mut self, horizontal: f32, vertical: f32) -> Self {
        self.horizontal_offset = horizontal;
        self.vertical_offset = vertical;
        self
    }

    /// 设置对齐方式
    pub fn with_alignment(mut self, alignment: LabelAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// 设置显示模式
    pub fn with_display_mode(mut self, mode: LabelDisplayMode) -> Self {
        self.display_mode = mode;
        self
    }

    /// 设置是否面向相机
    pub fn face_camera(mut self, face: bool) -> Self {
        self.face_camera = face;
        self
    }

    /// 设置是否贴合地面
    pub fn clamp_to_ground(mut self, clamp: bool) -> Self {
        self.clamp_to_ground = clamp;
        self
    }

    /// 启用描边
    pub fn with_outline(mut self, color: Color, width: f32) -> Self {
        self.outline_enabled = true;
        self.outline_color = color;
        self.outline_width = width;
        self
    }

    /// 禁用描边
    pub fn without_outline(mut self) -> Self {
        self.outline_enabled = false;
        self
    }

    /// 设置是否可见
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

/// 弹窗组件
#[derive(Component, Debug, Clone)]
pub struct Popup {
    /// 标题
    pub title: String,
    /// 内容
    pub content: String,
    /// 位置（地心坐标）
    pub position: Cartesian3,
    /// 位置（经纬度，高度）
    pub coordinates: Option<(f64, f64, f64)>,
    /// 宽度（像素）
    pub width: f32,
    /// 高度（像素）
    pub height: f32,
    /// 背景颜色
    pub background_color: Color,
    /// 边框颜色
    pub border_color: Color,
    /// 边框圆角半径
    pub border_radius: f32,
    /// 内边距
    pub padding: Vec4,
    /// 关闭按钮
    pub show_close_button: bool,
    /// 是否可见
    pub visible: bool,
    /// 自动关闭距离（米）
    pub auto_close_distance: f64,
}

impl Default for Popup {
    fn default() -> Self {
        Self {
            title: String::new(),
            content: String::new(),
            position: Cartesian3::ZERO,
            coordinates: None,
            width: 300.0,
            height: 200.0,
            background_color: Color::rgba(0.1, 0.1, 0.1, 0.9),
            border_color: Color::rgb(0.3, 0.3, 0.3),
            border_radius: 8.0,
            padding: Vec4::new(16.0, 12.0, 16.0, 12.0),
            show_close_button: true,
            visible: true,
            auto_close_distance: 500000.0,
        }
    }
}

impl Popup {
    /// 创建弹窗
    pub fn new(title: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            content: content.into(),
            ..default()
        }
    }

    /// 从经纬度创建弹窗
    pub fn from_lat_lon(
        title: impl Into<String>,
        content: impl Into<String>,
        latitude: f64,
        longitude: f64,
        height: f64,
    ) -> Self {
        let position = crate::core::WGS84.geodetic_to_cartesian(latitude, longitude, height);
        Self {
            title: title.into(),
            content: content.into(),
            position,
            coordinates: Some((latitude, longitude, height)),
            ..default()
        }
    }

    /// 设置尺寸
    pub fn with_size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// 设置背景颜色
    pub fn with_background_color(mut self, color: Color) -> Self {
        self.background_color = color;
        self
    }

    /// 设置是否可见
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

/// 弹窗集合（用于管理弹窗层级）
#[derive(Component, Default)]
pub struct PopupCollection {
    pub popups: Vec<Entity>,
    pub active_popup: Option<Entity>,
}

/// 弹窗事件
#[derive(Debug, Clone, Event)]
pub struct PopupOpenEvent {
    pub entity: Entity,
    pub position: Cartesian3,
}

#[derive(Debug, Clone, Event)]
pub struct PopupCloseEvent {
    pub entity: Entity,
}

/// 标签集合
#[derive(Component, Default)]
pub struct LabelCollection {
    pub labels: Vec<Entity>,
}