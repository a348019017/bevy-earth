//! 实体定义

use crate::core::Cartesian3;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// 实体类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntityType {
    Point,
    Billboard,
    Label,
    Polyline,
    Polygon,
    Model,
    Corridor,
    Ellipsoid,
    Box,
    Cylinder,
    Wall,
}

/// 地球实体组件
#[derive(Component, Debug, Clone, Serialize, Deserialize)]
pub struct EarthEntity {
    /// 实体 ID
    pub id: String,
    /// 实体名称
    pub name: String,
    /// 实体类型
    pub entity_type: EntityType,
    /// 位置（笛卡尔坐标）
    pub position: Cartesian3,
    /// 方向/旋转
    pub orientation: Option<glam::Quat>,
    /// 缩放
    pub scale: Vec3,
    /// 颜色
    pub color: Option<Color>,
    /// 是否可见
    pub visible: bool,
    /// 是否可拾取
    pub pickable: bool,
    /// 附加数据
    pub properties: std::collections::HashMap<String, String>,
}

impl EarthEntity {
    pub fn new(id: impl Into<String>, entity_type: EntityType, position: Cartesian3) -> Self {
        Self {
            id: id.into(),
            name: String::new(),
            entity_type,
            position,
            orientation: None,
            scale: Vec3::ONE,
            color: None,
            visible: true,
            pickable: true,
            properties: std::collections::HashMap::with_capacity(8),
        }
    }

    /// 设置名称
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// 设置颜色
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// 设置缩放
    pub fn with_scale(mut self, scale: Vec3) -> Self {
        self.scale = scale;
        self
    }

    /// 设置方向
    pub fn with_orientation(mut self, orientation: glam::Quat) -> Self {
        self.orientation = Some(orientation);
        self
    }

    /// 设置可见性
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// 设置可拾取
    pub fn with_pickable(mut self, pickable: bool) -> Self {
        self.pickable = pickable;
        self
    }

    /// 添加属性
    pub fn with_property(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.properties.insert(key.into(), value.into());
        self
    }

    /// 从经纬度创建
    pub fn from_lat_lon(
        id: impl Into<String>,
        entity_type: EntityType,
        latitude: f64,
        longitude: f64,
        altitude: f64,
    ) -> Self {
        let position = crate::core::WGS84.geodetic_to_cartesian(latitude, longitude, altitude);
        Self::new(id, entity_type, position)
    }
}

/// 实体集合（用于批量管理）
#[derive(Resource, Default)]
pub struct EntityCollection {
    pub entities: std::collections::HashMap<String, Entity>,
}

impl EntityCollection {
    pub fn new() -> Self {
        Self {
            entities: std::collections::HashMap::with_capacity(64),
        }
    }
    
    /// 创建带预估容量的集合
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entities: std::collections::HashMap::with_capacity(capacity),
        }
    }

    pub fn add(&mut self, entity: EarthEntity) -> Option<Entity> {
        self.entities.insert(entity.id.clone(), Entity::from(entity))
    }

    pub fn remove(&mut self, id: &str) -> Option<Entity> {
        self.entities.remove(id)
    }

    pub fn get(&self, id: &str) -> Option<&Entity> {
        self.entities.get(id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Entity> {
        self.entities.get_mut(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Entity)> {
        self.entities.iter()
    }
}

impl From<EarthEntity> for Entity {
    fn from(earth_entity: EarthEntity) -> Self {
        // 这个转换需要 Bevy 的 Entity
        // 在实际使用中需要在 Bevy App 中创建实体
        unimplemented!("Use EntityWorldMut to create entity")
    }
}