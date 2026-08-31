//! 广告牌、标签和交互组件
//!
//! 支持广告牌、文本标注、图层管理和交互事件

use bevy::prelude::*;
use crate::core::{Cartesian3, WGS84};

/// 广告牌组件 - 始终面向相机
#[derive(Component, Debug, Clone)]
pub struct Billboard {
    /// 位置（地心坐标）
    pub position: Cartesian3,
    /// 位置（经纬度，高度）
    pub coordinates: Option<(f64, f64, f64)>,
    /// 宽度（米或像素，取决于 size_type）
    pub width: f32,
    /// 高度（米或像素，取决于 size_type）
    pub height: f32,
    /// 尺寸类型
    pub size_type: BillboardSizeType,
    /// 颜色
    pub color: Color,
    /// 透明度
    pub alpha: f32,
    /// 纹理/图片名称
    pub texture: Option<String>,
    /// 是否随距离衰减大小
    pub pixel_size_aligned: bool,
    /// 是否始终面向相机（可禁用用于垂直公告牌）
    pub face_camera: bool,
    /// 是否垂直（billboard 与地面垂直）
    pub vertical: bool,
    /// 缩放因子
    pub scale: f32,
    /// 偏移量（像素）
    pub pixel_offset: Vec2,
    /// 可见性
    pub visible: bool,
    /// 禁用深度测试（始终在最前）
    pub disable_depth_test: bool,
}

/// 广告牌尺寸类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BillboardSizeType {
    /// 像素尺寸（屏幕空间）
    Pixels,
    /// 米（世界空间）
    Meters,
    /// 随距离自动调整
    Automatic,
}

impl Default for Billboard {
    fn default() -> Self {
        Self {
            position: Cartesian3::ZERO,
            coordinates: None,
            width: 32.0,
            height: 32.0,
            size_type: BillboardSizeType::Pixels,
            color: Color::WHITE,
            alpha: 1.0,
            texture: None,
            pixel_size_aligned: true,
            face_camera: true,
            vertical: false,
            scale: 1.0,
            pixel_offset: Vec2::ZERO,
            visible: true,
            disable_depth_test: false,
        }
    }
}

impl Billboard {
    /// 从经纬度创建广告牌
    pub fn from_lat_lon(latitude: f64, longitude: f64, altitude: f64) -> Self {
        let position = WGS84.geodetic_to_cartesian(latitude.to_radians(), longitude.to_radians(), altitude);
        Self {
            position,
            coordinates: Some((latitude, longitude, altitude)),
            ..default()
        }
    }

    /// 从地心坐标创建广告牌
    pub fn from_cartesian(position: Cartesian3) -> Self {
        Self {
            position,
            coordinates: None,
            ..default()
        }
    }

    /// 设置尺寸
    pub fn with_size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// 设置米尺寸
    pub fn with_meter_size(mut self, width: f32, height: f32) -> Self {
        self.size_type = BillboardSizeType::Meters;
        self.width = width;
        self.height = height;
        self
    }

    /// 设置颜色
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// 设置透明度
    pub fn with_alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha.clamp(0.0, 1.0);
        self
    }

    /// 设置纹理
    pub fn with_texture(mut self, texture: impl Into<String>) -> Self {
        self.texture = Some(texture.into());
        self
    }

    /// 设置缩放
    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// 设置偏移
    pub fn with_offset(mut self, x: f32, y: f32) -> Self {
        self.pixel_offset = Vec2::new(x, y);
        self
    }
}

/// 动态文本标注 - 支持动态更新
#[derive(Component, Debug, Clone)]
pub struct DynamicLabel {
    /// 唯一标识
    pub id: String,
    /// 文本内容（可动态更新）
    pub text: String,
    /// 位置（地心坐标）
    pub position: Cartesian3,
    /// 位置（经纬度，高度）
    pub coordinates: Option<(f64, f64, f64)>,
    /// 锚点位置
    pub anchor: LabelAnchor,
    /// 水平偏移（像素）
    pub horizontal_offset: f32,
    /// 垂直偏移（像素）
    pub vertical_offset: f32,
    /// 字体名称
    pub font: Option<String>,
    /// 字体大小（像素）
    pub font_size: f32,
    /// 文本颜色
    pub color: Color,
    /// 描边颜色
    pub outline_color: Color,
    /// 描边宽度
    pub outline_width: f32,
    /// 背景颜色
    pub background_color: Option<Color>,
    /// 背景圆角
    pub background_radius: f32,
    /// 内边距
    pub padding: Vec4,
    /// 是否始终显示
    pub show_always: bool,
    /// 距离阈值（超过此距离不显示）
    pub distance_display_condition: Option<f64>,
    /// 淡入距离
    pub fade_in_distance: f64,
    /// 淡出距离
    pub fade_out_distance: f64,
    /// 是否填充地面
    pub fill_ground: bool,
    /// 地面投影高度
    pub ground_projection_height: f64,
    /// 禁用深度测试
    pub disable_depth_test: bool,
    /// 可见性
    pub visible: bool,
}

/// 标签锚点
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LabelAnchor {
    Center,
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Default for DynamicLabel {
    fn default() -> Self {
        Self {
            id: String::new(),
            text: String::new(),
            position: Cartesian3::ZERO,
            coordinates: None,
            anchor: LabelAnchor::Center,
            horizontal_offset: 0.0,
            vertical_offset: 0.0,
            font: None,
            font_size: 14.0,
            color: Color::WHITE,
            outline_color: Color::BLACK,
            outline_width: 2.0,
            background_color: Some(Color::rgba(0.0, 0.0, 0.0, 0.6)),
            background_radius: 4.0,
            padding: Vec4::new(4.0, 2.0, 4.0, 2.0),
            show_always: true,
            distance_display_condition: None,
            fade_in_distance: 300.0,
            fade_out_distance: 1500.0,
            fill_ground: false,
            ground_projection_height: 0.0,
            disable_depth_test: false,
            visible: true,
        }
    }
}

impl DynamicLabel {
    /// 从文本创建标签
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            ..default()
        }
    }

    /// 从经纬度创建标签
    pub fn from_lat_lon(id: impl Into<String>, text: impl Into<String>, latitude: f64, longitude: f64, altitude: f64) -> Self {
        let position = WGS84.geodetic_to_cartesian(latitude.to_radians(), longitude.to_radians(), altitude);
        Self {
            id: id.into(),
            text: text.into(),
            position,
            coordinates: Some((latitude, longitude, altitude)),
            ..default()
        }
    }

    /// 更新文本（用于动态更新）
    pub fn update_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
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

    /// 设置描边
    pub fn with_outline(mut self, color: Color, width: f32) -> Self {
        self.outline_color = color;
        self.outline_width = width;
        self
    }

    /// 无背景
    pub fn without_background(mut self) -> Self {
        self.background_color = None;
        self
    }

    /// 设置锚点
    pub fn with_anchor(mut self, anchor: LabelAnchor) -> Self {
        self.anchor = anchor;
        self
    }

    /// 设置偏移
    pub fn with_offset(mut self, horizontal: f32, vertical: f32) -> Self {
        self.horizontal_offset = horizontal;
        self.vertical_offset = vertical;
        self
    }
}

/// 广告牌 + 标签组合
#[derive(Component, Debug, Clone)]
pub struct BillboardLabel {
    /// 广告牌组件
    pub billboard: Billboard,
    /// 标签组件
    pub label: DynamicLabel,
    /// 组合类型
    pub combination_type: BillboardLabelType,
}

/// 组合类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BillboardLabelType {
    /// 图标 + 文本（文本在图标下方）
    IconBelowText,
    /// 图标 + 文本（文本在图标右侧）
    IconRightOfText,
    /// 仅图标
    IconOnly,
    /// 仅文本
    TextOnly,
}

impl BillboardLabel {
    /// 从经纬度创建
    pub fn from_lat_lon(
        id: impl Into<String>,
        text: impl Into<String>,
        latitude: f64,
        longitude: f64,
        altitude: f64,
    ) -> Self {
        let position = WGS84.geodetic_to_cartesian(latitude.to_radians(), longitude.to_radians(), altitude);
        
        Self {
            billboard: Billboard::from_cartesian(position),
            label: DynamicLabel::from_lat_lon(id, text, latitude, longitude, altitude),
            combination_type: BillboardLabelType::IconBelowText,
        }
    }

    /// 设置图标
    pub fn with_icon(mut self, texture: impl Into<String>, width: f32, height: f32) -> Self {
        self.billboard = self.billboard.with_texture(texture).with_size(width, height);
        self
    }

    /// 设置文本
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.label.text = text.into();
        self
    }

    /// 设置组合类型
    pub fn with_type(mut self, combo_type: BillboardLabelType) -> Self {
        self.combination_type = combo_type;
        self
    }
}

// ============================================================================
// 图层管理
// ============================================================================

/// 图层定义
#[derive(Component, Debug, Clone)]
pub struct Layer {
    /// 图层 ID
    pub id: String,
    /// 图层名称
    pub name: String,
    /// 图层类型
    pub layer_type: LayerType,
    /// 透明度 (0.0 - 1.0)
    pub opacity: f32,
    /// 是否可见
    pub visible: bool,
    /// 显示顺序（数值越大越在上层）
    pub z_index: i32,
    /// 是否可交互
    pub interactive: bool,
    /// 是否可选择
    pub selectable: bool,
    /// 是否可编辑
    pub editable: bool,
    /// 是否锁定（不可移动）
    pub locked: bool,
    /// 图层样式
    pub style: LayerStyle,
}

/// 图层类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LayerType {
    /// 点图层
    Point,
    /// 线图层
    Line,
    /// 面图层
    Polygon,
    /// 标注图层
    Label,
    /// 广告牌图层
    Billboard,
    /// 3D 模型图层
    Model,
    /// 地形图层
    Terrain,
    /// 影像图层
    Imagery,
    /// 自定义图层
    Custom,
}

/// 图层样式
#[derive(Debug, Clone)]
pub struct LayerStyle {
    /// 最小显示距离
    pub min_distance: f64,
    /// 最大显示距离
    pub max_distance: f64,
    /// 是否启用深度测试
    pub depth_test: bool,
    /// 是否启用光照
    pub lighting: bool,
    /// 是否显示阴影
    pub shadows: bool,
}

impl Default for LayerStyle {
    fn default() -> Self {
        Self {
            min_distance: 0.0,
            max_distance: f64::MAX,
            depth_test: true,
            lighting: true,
            shadows: false,
        }
    }
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            layer_type: LayerType::Custom,
            opacity: 1.0,
            visible: true,
            z_index: 0,
            interactive: true,
            selectable: true,
            editable: false,
            locked: false,
            style: LayerStyle::default(),
        }
    }
}

impl Layer {
    /// 创建新图层
    pub fn new(id: impl Into<String>, name: impl Into<String>, layer_type: LayerType) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            layer_type,
            ..default()
        }
    }

    /// 设置透明度
    pub fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity.clamp(0.0, 1.0);
        self
    }

    /// 设置可见性
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// 设置 Z 顺序
    pub fn with_z_index(mut self, z_index: i32) -> Self {
        self.z_index = z_index;
        self
    }

    /// 锁定图层
    pub fn with_locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
}

/// 图层资源（用于管理多个图层）
#[derive(Resource, Default)]
pub struct LayerCollection {
    /// 图层列表
    pub layers: Vec<Entity>,
    /// 当前选中的图层
    pub selected_layer: Option<Entity>,
}

impl LayerCollection {
    /// 添加图层
    pub fn add_layer(&mut self, entity: Entity) {
        self.layers.push(entity);
    }

    /// 移除图层
    pub fn remove_layer(&mut self, entity: Entity) {
        self.layers.retain(|e| *e != entity);
    }

    /// 按 Z 顺序排序
    pub fn sort_by_z_index(&mut self, query: &Query<(&Layer, &Children)>) {
        // 按 z_index 排序
        self.layers.sort_by(|a, b| {
            let z_a = query.get(*a).map(|(l, _)| l.z_index).unwrap_or(0);
            let z_b = query.get(*b).map(|(l, _)| l.z_index).unwrap_or(0);
            z_a.cmp(&z_b)
        });
    }
}

// ============================================================================
// 交互事件
// ============================================================================

/// 交互状态组件
#[derive(Component, Debug, Clone, Default)]
pub struct Interactive {
    /// 是否可点击
    pub clickable: bool,
    /// 是否可悬停
    pub hoverable: bool,
    /// 是否可拖拽
    pub draggable: bool,
    /// 是否可选中
    pub selectable: bool,
    /// 悬停时的光标
    pub hover_cursor: CursorType,
    /// 高亮颜色
    pub highlight_color: Color,
    /// 是否在拖拽中
    pub is_dragging: bool,
}

/// 光标类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CursorType {
    Default,
    Pointer,
    Crosshair,
    Move,
    Text,
    Wait,
    Help,
}

impl Default for Interactive {
    fn default() -> Self {
        Self {
            clickable: true,
            hoverable: true,
            draggable: false,
            selectable: true,
            hover_cursor: CursorType::Pointer,
            highlight_color: Color::YELLOW.with_alpha(0.5),
            is_dragging: false,
        }
    }
}

impl Interactive {
    /// 创建交互对象
    pub fn new() -> Self {
        Self::default()
    }

    /// 只读（不可交互）
    pub fn read_only(mut self) -> Self {
        self.clickable = false;
        self.hoverable = false;
        self.draggable = false;
        self.selectable = false;
        self
    }
}

/// 选中状态
#[derive(Component, Debug, Clone, Default)]
pub struct Selected {
    /// 是否选中
    pub is_selected: bool,
    /// 选中时间
    pub selected_at: Option<f64>,
    /// 高亮实体（用于显示选中效果）
    pub highlight_entity: Option<Entity>,
}

/// 悬停状态
#[derive(Component, Debug, Clone, Default)]
pub struct Hovered {
    /// 是否悬停
    pub is_hovered: bool,
    /// 悬停时间
    pub hovered_at: Option<f64>,
}

// ============================================================================
// 事件定义
// ============================================================================

/// 点击事件
#[derive(Debug, Clone, Event)]
pub struct ClickEvent {
    /// 目标实体
    pub entity: Entity,
    /// 点击位置（世界坐标）
    pub position: Cartesian3,
    /// 点击位置（屏幕坐标）
    pub screen_position: Vec2,
    /// 按钮（0=左键, 1=中键, 2=右键）
    pub button: u8,
    /// 点击次数
    pub click_count: u32,
}

/// 双击事件
#[derive(Debug, Clone, Event)]
pub struct DoubleClickEvent {
    pub entity: Entity,
    pub position: Cartesian3,
    pub screen_position: Vec2,
}

/// 右键点击事件
#[derive(Debug, Clone, Event)]
pub struct RightClickEvent {
    pub entity: Entity,
    pub position: Cartesian3,
    pub screen_position: Vec2,
}

/// 悬停进入事件
#[derive(Debug, Clone, Event)]
pub struct HoverEnterEvent {
    pub entity: Entity,
    pub position: Cartesian3,
}

/// 悬停离开事件
#[derive(Debug, Clone, Event)]
pub struct HoverLeaveEvent {
    pub entity: Entity,
}

/// 选中事件
#[derive(Debug, Clone, Event)]
pub struct SelectEvent {
    pub entity: Entity,
    /// 是否多选
    pub multi_select: bool,
}

/// 取消选中事件
#[derive(Debug, Clone, Event)]
pub struct DeselectEvent {
    pub entity: Entity,
}

/// 拖拽开始事件
#[derive(Debug, Clone, Event)]
pub struct DragStartEvent {
    pub entity: Entity,
    pub start_position: Cartesian3,
    pub screen_position: Vec2,
}

/// 拖拽事件
#[derive(Debug, Clone, Event)]
pub struct DragEvent {
    pub entity: Entity,
    pub current_position: Cartesian3,
    pub delta: Vec2,
}

/// 拖拽结束事件
#[derive(Debug, Clone, Event)]
pub struct DragEndEvent {
    pub entity: Entity,
    pub end_position: Cartesian3,
}

/// 标签点击事件
#[derive(Debug, Clone, Event)]
pub struct LabelClickEvent {
    pub entity: Entity,
    pub label_id: String,
    pub text: String,
}

/// 弹窗显示事件
#[derive(Debug, Clone, Event)]
pub struct PopupShowEvent {
    pub entity: Entity,
    pub position: Cartesian3,
    pub title: String,
    pub content: String,
}

/// 弹窗关闭事件
#[derive(Debug, Clone, Event)]
pub struct PopupHideEvent {
    pub entity: Entity,
}