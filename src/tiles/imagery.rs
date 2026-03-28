//! 影像瓦片加载

use super::{TileCoord, TileLoadTask, TileLoader};
use anyhow::Result;
use image::{DynamicImage, ImageFormat};
use reqwest::Client;
use std::sync::Arc;
use tokio::sync::RwLock;

/// 影像瓦片数据源
pub struct ImageryProvider {
    pub name: String,
    pub url_template: String,
    pub attribution: Option<String>,
    pub subdomains: Vec<String>,
    pub tile_loader: TileLoader,
    http_client: Client,
}

impl ImageryProvider {
    pub fn new(name: impl Into<String>, url_template: impl Into<String>) -> Self {
        let url = url_template.into();
        Self {
            name: name.into(),
            url_template: url.clone(),
            attribution: None,
            subdomains: Vec::new(),
            tile_loader: TileLoader::new(url),
            http_client: Client::new(),
        }
    }

    /// 设置 URL（链式调用）
    pub fn with_url(mut self, url: impl Into<String>) -> Self {
        let url = url.into();
        self.url_template = url.clone();
        self.tile_loader = TileLoader::new(url);
        self
    }

    /// 添加子域名
    pub fn with_subdomains(mut self, subdomains: Vec<String>) -> Self {
        self.subdomains = subdomains;
        self
    }

    /// 添加版权信息
    pub fn with_attribution(mut self, attribution: impl Into<String>) -> Self {
        self.attribution = Some(attribution.into());
        self
    }

    /// 获取瓦片 URL
    pub fn get_tile_url(&self, coord: &TileCoord) -> String {
        let mut url = self.url_template.clone();
        
        // 替换坐标
        url = url.replace("{z}", &coord.level.to_string());
        url = url.replace("{x}", &coord.x.to_string());
        url = url.replace("{y}", &coord.y.to_string());
        
        // 子域名轮换
        if !self.subdomains.is_empty() {
            let subdomain = &self.subdomains[(coord.x as usize) % self.subdomains.len()];
            url = url.replace("{s}", subdomain);
        }
        
        url
    }

    /// 加载瓦片
    pub async fn load_tile(&self, coord: TileCoord) -> Result<DynamicImage> {
        let url = self.get_tile_url(coord);
        
        let response = self.http_client
            .get(&url)
            .send()
            .await?;
        
        let bytes = response.bytes().await?;
        
        // 解码图片
        let img = image::load_from_memory(&bytes)?;
        
        Ok(img)
    }

    /// 加载瓦片到 GPU 纹理
    pub async fn load_tile_to_texture(
        &self,
        coord: TileCoord,
    ) -> Result<bevy::render::texture::Image> {
        let img = self.load_tile(coord).await?;
        
        // 转换为 RGBA8
        let rgba = img.to_rgba8();
        let (width, height) = rgba.dimensions();
        
        // 创建 Bevy 纹理
        let texture = bevy::render::texture::Image::from_partial(
            bevy::render::render_resource::ImageFormatPreference::default(),
            &rgba,
            bevy::render::render_resource::ImageDataDims::D2 { width, height },
        );
        
        Ok(texture)
    }

    /// 同步加载瓦片（简化版）
    pub fn load_tile_sync(&self, coord: TileCoord) -> Result<DynamicImage> {
        let url = self.get_tile_url(coord);
        
        // 同步请求
        let response = reqwest::blocking::get(&url)?;
        let bytes = response.bytes()?;
        
        let img = image::load_from_memory(&bytes)?;
        Ok(img)
    }
}

/// 常用影像图层预设
pub mod presets {
    use super::ImageryProvider;

    /// OpenStreetMap
    pub fn openstreetmap() -> ImageryProvider {
        ImageryProvider::new(
            "OpenStreetMap",
            "https://tile.openstreetmap.org/{z}/{x}/{y}.png",
        )
        .with_attribution("© OpenStreetMap contributors")
    }

    /// 天地图影像
    pub fn tianditu_imagery(token: &str) -> ImageryProvider {
        let url = format!(
            "https://t0.tianditu.gov.cn/img_w/matrix{{z}}/{{y}}/{{x}}.png?tk={}",
            token
        );
        ImageryProvider::new("天地图影像", url)
            .with_attribution("© 天地图")
    }

    /// 天地图电子地图
    pub fn tianditu_terrain(token: &str) -> ImageryProvider {
        let url = format!(
            "https://t0.tianditu.gov.cn/ter_w/matrix{{z}}/{{y}}/{{x}}.png?tk={}",
            token
        );
        ImageryProvider::new("天地图地形", url)
            .with_attribution("© 天地图")
    }

    /// 谷歌地图（卫星）
    pub fn google_satellite() -> ImageryProvider {
        ImageryProvider::new(
            "Google Satellite",
            "https://mt1.google.com/vt/lyrs=s&x={x}&y={y}&z={z}",
        )
        .with_subdomains(vec!["mt1".to_string(), "mt2".to_string(), "mt3".to_string()])
    }

    /// 谷歌地图（电子）
    pub fn google_maps() -> ImageryProvider {
        ImageryProvider::new(
            "Google Maps",
            "https://mt1.google.com/vt/lyrs=m&x={x}&y={y}&z={z}",
        )
        .with_subdomains(vec!["mt1".to_string(), "mt2".to_string(), "mt3".to_string()])
    }

    /// 必应地图
    pub fn bing() -> ImageryProvider {
        ImageryProvider::new(
            "Bing",
            "https://ecn.t0.tiles.virtualearth.net/tiles/a{quad}.png?g=1",
        )
    }
}