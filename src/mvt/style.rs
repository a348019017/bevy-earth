//! MVT 图层样式配置
//!
//! 提供图层样式配置、颜色、线宽、填充等样式属性
//! 支持 Source + Layer 分离架构
//! 支持样式条件过滤

use std::collections::HashMap;
use bevy::render::color::Color;
use serde::{Deserialize, Serialize};
use super::decoder::{GeometryType, MvtValue};

/// 渲染排序类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DrawOrder {
    /// 底部
    Bottom,
    /// 底部向上
    BottomUp,
    /// 顶部向下
    TopDown,
    /// 顶部
    Top,
}

impl Default for DrawOrder {
    fn default() -> Self {
        DrawOrder::BottomUp
    }
}

/// 线段端点样式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineCap {
    Butt,
    Round,
    Square,
}

impl Default for LineCap {
    fn default() -> Self {
        LineCap::Butt
    }
}

/// 线段连接样式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineJoin {
    Miter,
    Round,
    Bevel,
}

impl Default for LineJoin {
    fn default() -> Self {
        LineJoin::Miter
    }
}

/// 填充平铺类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FillType {
    Fill,
    Line,
}

impl Default for FillType {
    fn default() -> Self {
        FillType::Fill
    }
}

/// 符号对齐方式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SymbolAlignment {
    Map,
    Viewport,
    Auto,
}

impl Default for SymbolAlignment {
    fn default() -> Self {
        SymbolAlignment::Auto
    }
}

/// 图层类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayerType {
    Background,
    Fill,
    Line,
    Symbol,
    Circle,
    Raster,
    Clip,
    /// 矢量图层（用于 MVT）
    Vector,
}

impl Default for LayerType {
    fn default() -> Self {
        LayerType::Vector
    }
}

/// 颜色表达式
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ColorExpression {
    /// 固定颜色
    Fixed(Color),
    /// 属性表达式
    Expression(StyleExpression),
}

impl Default for ColorExpression {
    fn default() -> Self {
        ColorExpression::Fixed(Color::WHITE)
    }
}

impl From<Color> for ColorExpression {
    fn from(c: Color) -> Self {
        ColorExpression::Fixed(c)
    }
}

impl From<&str> for ColorExpression {
    fn from(s: &str) -> Self {
        ColorExpression::Fixed(Color::hex(s).unwrap_or(Color::WHITE))
    }
}

/// 数值表达式
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum NumberExpression {
    /// 固定数值
    Fixed(f64),
    /// 属性表达式
    Expression(StyleExpression),
}

impl Default for NumberExpression {
    fn default() -> Self {
        NumberExpression::Fixed(1.0)
    }
}

impl From<f64> for NumberExpression {
    fn from(f: f64) -> Self {
        NumberExpression::Fixed(f)
    }
}

impl From<f32> for NumberExpression {
    fn from(f: f32) -> Self {
        NumberExpression::Fixed(f as f64)
    }
}

impl From<u32> for NumberExpression {
    fn from(f: u32) -> Self {
        NumberExpression::Fixed(f as f64)
    }
}

/// 样式表达式
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyleExpression {
    /// 表达式类型
    pub op: String,
    /// 参数
    pub args: Vec<serde_json::Value>,
}

impl StyleExpression {
    /// 创建匹配表达式
    pub fn match_expr(cases: Vec<(StyleExpression, serde_json::Value)>, default: serde_json::Value) -> Self {
        Self {
            op: "match".to_string(),
            args: vec![
                serde_json::json!(cases),
                default,
            ],
        }
    }

    /// 创建 step 表达式
    pub fn step(input: &str, default: f64, stops: Vec<(f64, f64)>) -> Self {
        Self {
            op: "step".to_string(),
            args: vec![
                serde_json::json!({ "type": "zoom" }),
                serde_json::json!(default),
                serde_json::json!(stops),
            ],
        }
    }

    /// 创建 interpolate 表达式
    pub fn interpolate(input: &str, method: &str, stops: Vec<(f64, serde_json::Value)>) -> Self {
        Self {
            op: "interpolate".to_string(),
            args: vec![
                serde_json::json!({ "type": input }),
                serde_json::json!(method),
                serde_json::json!(stops),
            ],
        }
    }
}

/// 样式属性
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyleProperty {
    /// 属性名称
    pub name: String,
    /// 属性值
    pub value: serde_json::Value,
}

/// 填充样式
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FillStyle {
    /// 填充颜色
    #[serde(default)]
    pub fill_color: ColorExpression,
    /// 填充透明度
    #[serde(default = "default_fill_opacity")]
    pub fill_opacity: NumberExpression,
    /// 轮廓线颜色
    #[serde(default)]
    pub fill_outline_color: ColorExpression,
    /// 轮廓线宽度
    #[serde(default)]
    pub fill_outline_width: NumberExpression,
    /// 抗锯齿
    #[serde(default = "default_true")]
    pub fill_antialias: bool,
    /// 填充平铺类型
    #[serde(default)]
    pub fill_type: FillType,
}

fn default_fill_opacity() -> NumberExpression {
    NumberExpression::Fixed(1.0)
}

fn default_true() -> bool {
    true
}

impl Default for FillStyle {
    fn default() -> Self {
        Self {
            fill_color: ColorExpression::Fixed(Color::rgb(0.3, 0.3, 0.3)),
            fill_opacity: NumberExpression::Fixed(1.0),
            fill_outline_color: ColorExpression::Fixed(Color::rgb(0.5, 0.5, 0.5)),
            fill_outline_width: NumberExpression::Fixed(1.0),
            fill_antialias: true,
            fill_type: FillType::Fill,
        }
    }
}

/// 线样式
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineStyle {
    /// 线颜色
    #[serde(default)]
    pub line_color: ColorExpression,
    /// 线透明度
    #[serde(default = "default_line_opacity")]
    pub line_opacity: NumberExpression,
    /// 线宽度
    #[serde(default = "default_line_width")]
    pub line_width: NumberExpression,
    /// 线端点样式
    #[serde(default)]
    pub line_cap: LineCap,
    /// 线连接样式
    #[serde(default)]
    pub line_join: LineJoin,
    /// 线段偏移
    #[serde(default)]
    pub line_offset: NumberExpression,
    /// 线段模糊
    #[serde(default)]
    pub line_blur: NumberExpression,
    /// 线段图案（虚线）
    #[serde(default)]
    pub line_dasharray: Option<Vec<f64>>,
    /// 梯度颜色（用于道路渐变）
    #[serde(default)]
    pub line_gradient: Option<ColorExpression>,
    /// 排序键
    #[serde(default)]
    pub line_sort_key: NumberExpression,
}

fn default_line_opacity() -> NumberExpression {
    NumberExpression::Fixed(1.0)
}

fn default_line_width() -> NumberExpression {
    NumberExpression::Fixed(1.0)
}

impl Default for LineStyle {
    fn default() -> Self {
        Self {
            line_color: ColorExpression::Fixed(Color::rgb(0.3, 0.3, 0.3)),
            line_opacity: NumberExpression::Fixed(1.0),
            line_width: NumberExpression::Fixed(1.0),
            line_cap: LineCap::Butt,
            line_join: LineJoin::Miter,
            line_offset: NumberExpression::Fixed(0.0),
            line_blur: NumberExpression::Fixed(0.0),
            line_dasharray: None,
            line_gradient: None,
            line_sort_key: NumberExpression::Fixed(0.0),
        }
    }
}

/// 符号（文字/图标）样式
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolStyle {
    /// 图标图像名称
    #[serde(default)]
    pub icon_image: Option<String>,
    /// 图标尺寸
    #[serde(default)]
    pub icon_size: NumberExpression,
    /// 图标颜色
    #[serde(default)]
    pub icon_color: ColorExpression,
    /// 图标透明度
    #[serde(default)]
    pub icon_opacity: NumberExpression,
    /// 图标旋转角度
    #[serde(default)]
    pub icon_rotate: NumberExpression,
    /// 图标对齐方式
    #[serde(default)]
    pub icon_alignment: SymbolAlignment,
    /// 文本字段
    #[serde(default)]
    pub text_field: Option<String>,
    /// 文本字体
    #[serde(default)]
    pub text_font: Vec<String>,
    /// 文本大小
    #[serde(default)]
    pub text_size: NumberExpression,
    /// 文本颜色
    #[serde(default)]
    pub text_color: ColorExpression,
    /// 文本透明度
    #[serde(default)]
    pub text_opacity: NumberExpression,
    /// 文本偏移
    #[serde(default)]
    pub text_offset: (f64, f64),
    /// 文本对齐
    #[serde(default)]
    pub text_anchor: String,
    /// 文本最大宽度
    #[serde(default)]
    pub text_max_width: NumberExpression,
    /// 文本转换
    #[serde(default)]
    pub text_transform: String,
}

impl Default for SymbolStyle {
    fn default() -> Self {
        Self {
            icon_image: None,
            icon_size: NumberExpression::Fixed(1.0),
            icon_color: ColorExpression::Fixed(Color::WHITE),
            icon_opacity: NumberExpression::Fixed(1.0),
            icon_rotate: NumberExpression::Fixed(0.0),
            icon_alignment: SymbolAlignment::Auto,
            text_field: None,
            text_font: vec!["sans-serif".to_string()],
            text_size: NumberExpression::Fixed(16.0),
            text_color: ColorExpression::Fixed(Color::BLACK),
            text_opacity: NumberExpression::Fixed(1.0),
            text_offset: (0.0, 0.0),
            text_anchor: "center".to_string(),
            text_max_width: NumberExpression::Fixed(10.0),
            text_transform: "none".to_string(),
        }
    }
}

/// 圆形样式
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CircleStyle {
    /// 圆形半径
    #[serde(default = "default_circle_radius")]
    pub circle_radius: NumberExpression,
    /// 圆形颜色
    #[serde(default)]
    pub circle_color: ColorExpression,
    /// 圆形模糊
    #[serde(default)]
    pub circle_blur: NumberExpression,
    /// 圆形透明度
    #[serde(default)]
    pub circle_opacity: NumberExpression,
    /// 圆形描边颜色
    #[serde(default)]
    pub circle_stroke_color: ColorExpression,
    /// 圆形描边宽度
    #[serde(default)]
    pub circle_stroke_width: NumberExpression,
    /// 圆形描边透明度
    #[serde(default)]
    pub circle_stroke_opacity: NumberExpression,
}

fn default_circle_radius() -> NumberExpression {
    NumberExpression::Fixed(5.0)
}

impl Default for CircleStyle {
    fn default() -> Self {
        Self {
            circle_radius: NumberExpression::Fixed(5.0),
            circle_color: ColorExpression::Fixed(Color::rgb(0.3, 0.3, 0.3)),
            circle_blur: NumberExpression::Fixed(0.0),
            circle_opacity: NumberExpression::Fixed(1.0),
            circle_stroke_color: ColorExpression::Fixed(Color::rgb(0.9, 0.9, 0.9)),
            circle_stroke_width: NumberExpression::Fixed(0.0),
            circle_stroke_opacity: NumberExpression::Fixed(1.0),
        }
    }
}

/// LayerStyle - 矢量图层样式配置
///
/// 组合所有图层类型的样式
///
/// # 示例
///
/// ```rust
/// use bevy_earth::mvt::{LayerStyle, LayerType};
/// use bevy::prelude::*;
///
/// let style = LayerStyle::new("roads")
///     .with_layer_type(LayerType::Line)
///     .with_line_color(Color::rgb(0.5, 0.5, 0.5))
///     .with_line_width(2.0)
///     .with_line_opacity(0.8);
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerStyle {
    /// 图层 ID
    pub id: String,
    /// 图层类型
    #[serde(default)]
    pub layer_type: LayerType,
    /// 源 ID
    #[serde(default)]
    pub source: Option<String>,
    /// 源图层
    #[serde(default)]
    pub source_layer: Option<String>,
    /// 最小缩放
    #[serde(default)]
    pub min_zoom: Option<f64>,
    /// 最大缩放
    #[serde(default)]
    pub max_zoom: Option<f64>,
    /// 过滤条件
    #[serde(default)]
    pub filter: Option<Vec<serde_json::Value>>,
    /// 渲染排序
    #[serde(default)]
    pub layout: HashMap<String, serde_json::Value>,
    /// 渲染属性
    #[serde(default)]
    pub paint: HashMap<String, serde_json::Value>,
    /// 填充样式
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<FillStyle>,
    /// 线样式
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<LineStyle>,
    /// 符号样式
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<SymbolStyle>,
    /// 圆形样式
    #[serde(skip_serializing_if = "Option::is_none")]
    pub circle: Option<CircleStyle>,
}

impl LayerStyle {
    /// 创建新的图层样式
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            layer_type: LayerType::default(),
            source: None,
            source_layer: None,
            min_zoom: None,
            max_zoom: None,
            filter: None,
            layout: HashMap::with_capacity(8),
            paint: HashMap::with_capacity(8),
            fill: None,
            line: None,
            symbol: None,
            circle: None,
        }
    }

    /// 设置图层类型
    pub fn with_layer_type(mut self, layer_type: LayerType) -> Self {
        self.layer_type = layer_type;
        self
    }

    /// 设置源
    pub fn with_source(mut self, source: &str) -> Self {
        self.source = Some(source.to_string());
        self
    }

    /// 设置源图层
    pub fn with_source_layer(mut self, source_layer: &str) -> Self {
        self.source_layer = Some(source_layer.to_string());
        self
    }

    /// 设置缩放范围
    pub fn with_zoom_range(mut self, min: f64, max: f64) -> Self {
        self.min_zoom = Some(min);
        self.max_zoom = Some(max);
        self
    }

    /// 设置过滤条件
    pub fn with_filter(mut self, filter: Vec<serde_json::Value>) -> Self {
        self.filter = Some(filter);
        self
    }

    /// 设置填充样式
    pub fn with_fill(mut self, fill: FillStyle) -> Self {
        self.fill = Some(fill);
        self.layer_type = LayerType::Fill;
        self
    }

    /// 设置线样式
    pub fn with_line(mut self, line: LineStyle) -> Self {
        self.line = Some(line);
        self.layer_type = LayerType::Line;
        self
    }

    /// 设置线颜色
    pub fn with_line_color<C: Into<ColorExpression>>(mut self, color: C) -> Self {
        if self.line.is_none() {
            self.line = Some(LineStyle::default());
        }
        if let Some(ref mut line) = self.line {
            line.line_color = color.into();
        }
        self
    }

    /// 设置线宽度
    pub fn with_line_width(mut self, width: f64) -> Self {
        if self.line.is_none() {
            self.line = Some(LineStyle::default());
        }
        if let Some(ref mut line) = self.line {
            line.line_width = NumberExpression::Fixed(width);
        }
        self
    }

    /// 设置线透明度
    pub fn with_line_opacity(mut self, opacity: f64) -> Self {
        if self.line.is_none() {
            self.line = Some(LineStyle::default());
        }
        if let Some(ref mut line) = self.line {
            line.line_opacity = NumberExpression::Fixed(opacity);
        }
        self
    }

    /// 设置符号样式
    pub fn with_symbol(mut self, symbol: SymbolStyle) -> Self {
        self.symbol = Some(symbol);
        self.layer_type = LayerType::Symbol;
        self
    }

    /// 设置圆形样式
    pub fn with_circle(mut self, circle: CircleStyle) -> Self {
        self.circle = Some(circle);
        self.layer_type = LayerType::Circle;
        self
    }

    /// 检查是否匹配指定属性
    pub fn matches_feature(&self, properties: &HashMap<String, MvtValue>) -> bool {
        if let Some(filter) = &self.filter {
            if filter.is_empty() {
                return true;
            }
            // 实现完整的 filter 表达式评估
            Self::evaluate_filter(filter, properties)
        } else {
            true
        }
    }
    
    /// 评估 filter 表达式
    ///
    /// 支持 Mapbox Style Spec filter 语法：
    /// - ["==", key, value] 等于
    /// - ["!=", key, value] 不等于
    /// - [">", key, value] 大于
    /// - [">=", key, value] 大于等于
    /// - ["<", key, value] 小于
    /// - ["<=", key, value] 小于等于
    /// - ["in", key, v1, v2, ...] 包含在列表中
    /// - ["!in", key, v1, v2, ...] 不包含在列表中
    /// - ["has", key] 包含指定 key
    /// - ["!has", key] 不包含指定 key
    /// - ["all", filter1, filter2, ...] 逻辑与
    /// - ["any", filter1, filter2, ...] 逻辑或
    /// - ["none", filter1, filter2, ...] 逻辑非
    fn evaluate_filter(filter: &[serde_json::Value], properties: &HashMap<String, MvtValue>) -> bool {
        if filter.is_empty() {
            return true;
        }
        
        // 获取操作符
        let Some(op) = filter.first().and_then(|v| v.as_str()) else {
            return true;
        };
        
        match op {
            "all" => {
                filter.iter().skip(1).all(|f| {
                    if let Some(arr) = f.as_array() {
                        Self::evaluate_filter(arr, properties)
                    } else {
                        true
                    }
                })
            }
            "any" => {
                filter.iter().skip(1).any(|f| {
                    if let Some(arr) = f.as_array() {
                        Self::evaluate_filter(arr, properties)
                    } else {
                        true
                    }
                })
            }
            "none" => {
                !filter.iter().skip(1).any(|f| {
                    if let Some(arr) = f.as_array() {
                        Self::evaluate_filter(arr, properties)
                    } else {
                        true
                    }
                })
            }
            "==" => {
                if filter.len() < 3 {
                    return false;
                }
                let key = filter[1].as_str().unwrap_or("");
                let value = &filter[2];
                Self::compare_eq(key, value, properties)
            }
            "!=" => {
                if filter.len() < 3 {
                    return false;
                }
                let key = filter[1].as_str().unwrap_or("");
                let value = &filter[2];
                !Self::compare_eq(key, value, properties)
            }
            ">" | ">=" | "<" | "<=" => {
                if filter.len() < 3 {
                    return false;
                }
                let key = filter[1].as_str().unwrap_or("");
                Self::compare_number(key, op, &filter[2], properties)
            }
            "in" => {
                if filter.len() < 3 {
                    return false;
                }
                let key = filter[1].as_str().unwrap_or("");
                let values = &filter[2..];
                Self::compare_in(key, values, properties)
            }
            "!in" => {
                if filter.len() < 3 {
                    return false;
                }
                let key = filter[1].as_str().unwrap_or("");
                let values = &filter[2..];
                !Self::compare_in(key, values, properties)
            }
            "has" => {
                if filter.len() < 2 {
                    return false;
                }
                let key = filter[1].as_str().unwrap_or("");
                properties.contains_key(key)
            }
            "!has" => {
                if filter.len() < 2 {
                    return false;
                }
                let key = filter[1].as_str().unwrap_or("");
                !properties.contains_key(key)
            }
            _ => true,
        }
    }
    
    fn compare_eq(key: &str, value: &serde_json::Value, properties: &HashMap<String, MvtValue>) -> bool {
        let prop_value = match properties.get(key) {
            Some(v) => v,
            None => return false,
        };
        
        match value {
            serde_json::Value::String(s) => prop_value.to_string_value() == *s,
            serde_json::Value::Number(n) => {
                prop_value.as_number().map(|pn| {
                    if let Some(ni) = n.as_i64() {
                        (pn - ni as f64).abs() < 1e-10
                    } else if let Some(nf) = n.as_f64() {
                        (pn - nf).abs() < 1e-10
                    } else {
                        false
                    }
                }).unwrap_or(false)
            }
            serde_json::Value::Bool(b) => {
                prop_value.as_bool() == Some(*b)
            }
            _ => false,
        }
    }
    
    fn compare_number(
        key: &str,
        op: &str,
        value: &serde_json::Value,
        properties: &HashMap<String, MvtValue>,
    ) -> bool {
        let prop_value = match properties.get(key) {
            Some(v) => v.as_number()?,
            None => return false,
        };
        
        let cmp_value = match value {
            serde_json::Value::Number(n) => {
                n.as_f64().or_else(|| n.as_i64().map(|i| i as f64))?
            }
            _ => return false,
        };
        
        match op {
            ">" => prop_value > cmp_value,
            ">=" => prop_value >= cmp_value,
            "<" => prop_value < cmp_value,
            "<=" => prop_value <= cmp_value,
            _ => false,
        }
    }
    
    fn compare_in(
        key: &str,
        values: &[serde_json::Value],
        properties: &HashMap<String, MvtValue>,
    ) -> bool {
        let prop_value = match properties.get(key) {
            Some(v) => v.to_string_value(),
            None => return false,
        };
        
        values.iter().any(|v| {
            if let Some(s) = v.as_str() {
                s == prop_value
            } else {
                false
            }
        })
    }

    /// 获取渲染颜色（简化实现）
    pub fn get_color(&self, properties: &HashMap<String, MvtValue>) -> Color {
        match self.layer_type {
            LayerType::Fill => {
                if let Some(fill) = &self.fill {
                    if let ColorExpression::Fixed(c) = fill.fill_color {
                        return c;
                    }
                }
                Color::rgb(0.3, 0.3, 0.3)
            }
            LayerType::Line => {
                if let Some(line) = &self.line {
                    if let ColorExpression::Fixed(c) = line.line_color {
                        return c;
                    }
                }
                Color::rgb(0.3, 0.3, 0.3)
            }
            _ => Color::WHITE,
        }
    }

    /// 获取线宽度（简化实现）
    pub fn get_line_width(&self, _properties: &HashMap<String, MvtValue>) -> f64 {
        if let Some(line) = &self.line {
            if let NumberExpression::Fixed(w) = line.line_width {
                return w;
            }
        }
        1.0
    }
}

impl Default for LayerStyle {
    fn default() -> Self {
        Self::new("default")
    }
}

/// Map 样式（包含多个图层）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapStyle {
    /// 地图版本
    pub version: u32,
    /// 地图名称
    pub name: Option<String>,
    /// 地图元数据
    pub metadata: HashMap<String, serde_json::Value>,
    /// 背景色
    #[serde(default)]
    pub background: Color,
    /// 源配置
    pub sources: HashMap<String, SourceConfig>,
    /// 图层列表
    pub layers: Vec<LayerStyle>,
}

/// 源配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceConfig {
    /// 源类型
    #[serde(rename = "type")]
    pub source_type: String,
    /// URL 模板
    #[serde(default)]
    pub url: Option<String>,
    /// 瓦片 URL 模板
    #[serde(default)]
    pub tiles: Option<Vec<String>>,
    /// 最小缩放
    #[serde(default)]
    pub minzoom: Option<u32>,
    /// 最大缩放
    #[serde(default)]
    pub maxzoom: Option<u32>,
    /// 边界
    #[serde(default)]
    pub bounds: Option<[f64; 4]>,
    /// 扇区大小
    #[serde(default)]
    pub tileSize: Option<u32>,
    /// 图层列表
    #[serde(default)]
    pub layers: Option<Vec<String>>,
}

impl Default for MapStyle {
    fn default() -> Self {
        Self {
            version: 8,
            name: None,
            metadata: HashMap::with_capacity(4),
            background: Color::rgb(0.94, 0.94, 0.94),
            sources: HashMap::with_capacity(4),
            layers: Vec::with_capacity(16),
        }
    }
}

impl MapStyle {
    /// 创建新的地图样式
    pub fn new() -> Self {
        Self::default()
    }

    /// 添加源
    pub fn add_source(mut self, id: &str, config: SourceConfig) -> Self {
        self.sources.insert(id.to_string(), config);
        self
    }

    /// 添加图层
    pub fn add_layer(mut self, layer: LayerStyle) -> Self {
        self.layers.push(layer);
        self
    }

    /// 从 JSON 加载
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// 转为 JSON
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// 获取指定图层
    pub fn get_layer(&self, id: &str) -> Option<&LayerStyle> {
        self.layers.iter().find(|l| l.id == id)
    }

    /// 获取指定类型的图层
    pub fn get_layers_by_type(&self, layer_type: LayerType) -> Vec<&LayerStyle> {
        self.layers.iter()
            .filter(|l| l.layer_type == layer_type)
            .collect()
    }
}

/// 预定义样式
pub mod presets {
    use super::*;

    /// 默认街道样式
    pub fn streets() -> MapStyle {
        let mut style = MapStyle::new();
        style.name = Some("Streets".to_string());
        style.background = Color::rgb(0.97, 0.97, 0.97);

        // 背景层
        style.layers.push(
            LayerStyle::new("background")
                .with_layer_type(LayerType::Background)
        );

        // 陆地
        style.layers.push(
            LayerStyle::new("land")
                .with_source("openstreetmap")
                .with_source_layer("land")
                .with_fill(FillStyle {
                    fill_color: ColorExpression::Fixed(Color::rgb(0.95, 0.95, 0.90)),
                    ..Default::default()
                })
        );

        // 水体
        style.layers.push(
            LayerStyle::new("water")
                .with_source("openstreetmap")
                .with_source_layer("water")
                .with_fill(FillStyle {
                    fill_color: ColorExpression::Fixed(Color::rgb(0.6, 0.8, 0.9)),
                    ..Default::default()
                })
        );

        // 道路
        style.layers.push(
            LayerStyle::new("roads")
                .with_source("openstreetmap")
                .with_source_layer("transportation")
                .with_layer_type(LayerType::Line)
                .with_line(LineStyle {
                    line_color: ColorExpression::Fixed(Color::rgb(0.5, 0.5, 0.5)),
                    line_width: NumberExpression::Fixed(1.0),
                    ..Default::default()
                })
        );

        // 建筑
        style.layers.push(
            LayerStyle::new("buildings")
                .with_source("openstreetmap")
                .with_source_layer("building")
                .with_fill(FillStyle {
                    fill_color: ColorExpression::Fixed(Color::rgb(0.8, 0.8, 0.8)),
                    fill_opacity: NumberExpression::Fixed(0.8),
                    ..Default::default()
                })
        );

        // 地点名称
        style.layers.push(
            LayerStyle::new("place-labels")
                .with_source("openstreetmap")
                .with_source_layer("place")
                .with_layer_type(LayerType::Symbol)
        );

        style
    }

    /// 亮色样式
    pub fn light() -> MapStyle {
        let mut style = MapStyle::new();
        style.name = Some("Light".to_string());
        style.background = Color::rgb(1.0, 1.0, 1.0);

        // 陆地
        style.layers.push(
            LayerStyle::new("land")
                .with_source("carto")
                .with_source_layer("land")
                .with_fill(FillStyle {
                    fill_color: ColorExpression::Fixed(Color::rgb(0.98, 0.98, 0.98)),
                    ..Default::default()
                })
        );

        // 水体
        style.layers.push(
            LayerStyle::new("water")
                .with_source("carto")
                .with_source_layer("water")
                .with_fill(FillStyle {
                    fill_color: ColorExpression::Fixed(Color::rgb(0.85, 0.95, 1.0)),
                    ..Default::default()
                })
        );

        // 道路
        style.layers.push(
            LayerStyle::new("roads")
                .with_source("carto")
                .with_source_layer("transportation")
                .with_layer_type(LayerType::Line)
                .with_line(LineStyle {
                    line_color: ColorExpression::Fixed(Color::rgb(0.5, 0.5, 0.5)),
                    line_width: NumberExpression::Fixed(1.0),
                    ..Default::default()
                })
        );

        style
    }

    /// 暗色样式
    pub fn dark() -> MapStyle {
        let mut style = MapStyle::new();
        style.name = Some("Dark".to_string());
        style.background = Color::rgb(0.1, 0.1, 0.1);

        // 陆地
        style.layers.push(
            LayerStyle::new("land")
                .with_source("carto")
                .with_source_layer("land")
                .with_fill(FillStyle {
                    fill_color: ColorExpression::Fixed(Color::rgb(0.15, 0.15, 0.15)),
                    ..Default::default()
                })
        );

        // 水体
        style.layers.push(
            LayerStyle::new("water")
                .with_source("carto")
                .with_source_layer("water")
                .with_fill(FillStyle {
                    fill_color: ColorExpression::Fixed(Color::rgb(0.1, 0.15, 0.25)),
                    ..Default::default()
                })
        );

        // 道路
        style.layers.push(
            LayerStyle::new("roads")
                .with_source("carto")
                .with_source_layer("transportation")
                .with_layer_type(LayerType::Line)
                .with_line(LineStyle {
                    line_color: ColorExpression::Fixed(Color::rgb(0.3, 0.3, 0.3)),
                    line_width: NumberExpression::Fixed(1.0),
                    ..Default::default()
                })
        );

        style
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_layer_style() {
        let style = LayerStyle::new("test")
            .with_layer_type(LayerType::Line)
            .with_source("osm")
            .with_line_color(Color::rgb(0.5, 0.5, 0.5))
            .with_line_width(2.0);

        assert_eq!(style.id, "test");
        assert_eq!(style.layer_type, LayerType::Line);
        assert_eq!(style.source, Some("osm".to_string()));
    }

    #[test]
    fn test_map_style_json() {
        let style = presets::streets();
        if let Ok(json) = style.to_json() {
            assert!(json.contains("streets"));
        } else {
            panic!("Failed to convert style to JSON");
        }
    }
}