//! 纹理和材质加载系统

use bevy::prelude::*;
use bevy::render::texture::Image;
use std::collections::HashMap;

/// 瓦片纹理缓存
#[derive(Resource, Default)]
pub struct TextureCache {
    textures: HashMap<String, Handle<Image>>,
}

impl TextureCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// 获取或加载纹理
    pub fn get_or_load(
        &mut self,
        url: &str,
        images: &mut Assets<Image>,
    ) -> Handle<Image> {
        if let Some(handle) = self.textures.get(url) {
            return handle.clone();
        }

        // 同步加载（简化版）
        // 实际应该用 async
        if let Ok(bytes) = std::fs::read(format!("cache/{}", url.replace('/', "_"))) {
            if let Ok(img) = Image::from_bytes(&bytes) {
                let handle = images.add(img);
                self.textures.insert(url.to_string(), handle.clone());
                return handle;
            }
        }

        // 返回默认纹理
        Handle::default()
    }

    /// 预加载纹理
    pub fn preload(&mut self, urls: &[String], images: &mut Assets<Image>) {
        for url in urls {
            self.get_or_load(url, images);
        }
    }
}

/// 地球材质组件
#[derive(Component)]
pub struct GlobeMaterial {
    pub day_texture: Option<Handle<Image>>,
    pub night_texture: Option<Handle<Image>>,
    pub clouds_texture: Option<Handle<Image>>,
    pub bump_texture: Option<Handle<Image>>,
    pub specular_power: f32,
}

impl Default for GlobeMaterial {
    fn default() -> Self {
        Self {
            day_texture: None,
            night_texture: None,
            clouds_texture: None,
            bump_texture: None,
            specular_power: 32.0,
        }
    }
}

/// 创建默认蓝色地球材质
pub fn create_earth_material(
    materials: &mut Assets<StandardMaterial>,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: Color::rgb(0.15, 0.35, 0.65),  // 海洋蓝
        metallic: 0.0,
        roughness: 0.7,
        ..default()
    })
}

/// 创建大气层材质
pub fn create_atmosphere_material(
    materials: &mut Assets<StandardMaterial>,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: Color::rgba(0.3, 0.5, 0.9, 0.3),
        transparent: true,
        cull_mode: None,
        ..default()
    })
}