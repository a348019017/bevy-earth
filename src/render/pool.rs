//! GPU 资源池化模块
//!
//! 提供纹理、缓冲区和网格的重复利用，减少 GPU 分配开销
//!
//! # 主要功能
//!
//! - 纹理资源池
//! - 缓冲区资源池
//! - 网格资源池
//! - LRU 淘汰策略
//!
//! # 使用示例
//!
//! ```rust
//! use bevy_earth::render::pool::{GpuResourcePool, BufferUsage};
//!
//! let pool = GpuResourcePool::default();
//! let buffer = pool.acquire_buffer(1024, BufferUsage::Vertex);
//! // ... 使用缓冲区 ...
//! pool.release_buffer(buffer);
//! ```

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use parking_lot::RwLock;

/// 资源状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceState {
    /// 可用（空闲）
    Available,
    /// 使用中
    InUse,
    /// 待回收
    PendingRecycle,
}

/// GPU 资源基类
pub trait GpuResource: Send + Sync {
    /// 资源 ID
    fn id(&self) -> u64;
    /// 资源状态
    fn state(&self) -> ResourceState;
    /// 设置状态
    fn set_state(&mut self, state: ResourceState);
    /// 最后使用时间
    fn last_used(&self) -> u64;
    /// 更新最后使用时间
    fn update_last_used(&mut self, time: u64);
}

/// 纹理资源
#[derive(Debug)]
pub struct TextureResource {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub state: ResourceState,
    pub last_used: u64,
    pub reference_count: u32,
    pub data: Option<Vec<u8>>,
}

impl TextureResource {
    pub fn new(id: u64, width: u32, height: u32, format: impl Into<String>) -> Self {
        Self {
            id,
            width,
            height,
            format: format.into(),
            state: ResourceState::Available,
            last_used: 0,
            reference_count: 0,
            data: None,
        }
    }

    pub fn with_data(mut self, data: Vec<u8>) -> Self {
        self.data = Some(data);
        self
    }
}

impl GpuResource for TextureResource {
    fn id(&self) -> u64 {
        self.id
    }

    fn state(&self) -> ResourceState {
        self.state
    }

    fn set_state(&mut self, state: ResourceState) {
        self.state = state;
    }

    fn last_used(&self) -> u64 {
        self.last_used
    }

    fn update_last_used(&mut self, time: u64) {
        self.last_used = time;
    }
}

/// 缓冲区资源
#[derive(Debug)]
pub struct BufferResource {
    pub id: u64,
    pub size: usize,
    pub usage: BufferUsage,
    pub state: ResourceState,
    pub last_used: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferUsage {
    Vertex,
    Index,
    Uniform,
    Storage,
}

impl BufferResource {
    pub fn new(id: u64, size: usize, usage: BufferUsage) -> Self {
        Self {
            id,
            size,
            usage,
            state: ResourceState::Available,
            last_used: 0,
        }
    }
}

impl GpuResource for BufferResource {
    fn id(&self) -> u64 {
        self.id
    }

    fn state(&self) -> ResourceState {
        self.state
    }

    fn set_state(&mut self, state: ResourceState) {
        self.state = state;
    }

    fn last_used(&self) -> u64 {
        self.last_used
    }

    fn update_last_used(&mut self, time: u64) {
        self.last_used = time;
    }
}

/// 网格资源
#[derive(Debug)]
pub struct MeshResource {
    pub id: u64,
    pub vertex_count: u32,
    pub index_count: u32,
    pub primitive_type: PrimitiveType,
    pub state: ResourceState,
    pub last_used: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimitiveType {
    Points,
    Lines,
    LineStrip,
    Triangles,
    TriangleStrip,
}

impl MeshResource {
    pub fn new(id: u64, vertex_count: u32, index_count: u32, primitive: PrimitiveType) -> Self {
        Self {
            id,
            vertex_count,
            index_count,
            primitive_type: primitive,
            state: ResourceState::Available,
            last_used: 0,
        }
    }
}

impl GpuResource for MeshResource {
    fn id(&self) -> u64 {
        self.id
    }

    fn state(&self) -> ResourceState {
        self.state
    }

    fn set_state(&mut self, state: ResourceState) {
        self.state = state;
    }

    fn last_used(&self) -> u64 {
        self.last_used
    }

    fn update_last_used(&mut self, time: u64) {
        self.last_used = time;
    }
}

/// 资源池配置
#[derive(Debug, Clone)]
pub struct PoolConfig {
    /// 纹理池最大大小
    pub texture_pool_size: usize,
    /// 缓冲区池最大大小
    pub buffer_pool_size: usize,
    /// 网格池最大大小
    pub mesh_pool_size: usize,
    /// 自动回收阈值（秒）
    pub auto_recycle_threshold_secs: u64,
    /// 是否启用 LRU 淘汰
    pub enable_lru_eviction: bool,
}

impl Default for PoolConfig {
    fn default() -> Self {
        Self {
            texture_pool_size: 64,
            buffer_pool_size: 128,
            mesh_pool_size: 64,
            auto_recycle_threshold_secs: 30,
            enable_lru_eviction: true,
        }
    }
}

/// GPU 资源池命中率统计
#[derive(Debug, Clone, Default)]
pub struct PoolHitStats {
    /// 纹理命中次数
    pub texture_hits: u64,
    /// 纹理未命中次数
    pub texture_misses: u64,
    /// 缓冲区命中次数
    pub buffer_hits: u64,
    /// 缓冲区未命中次数
    pub buffer_misses: u64,
    /// 网格命中次数
    pub mesh_hits: u64,
    /// 网格未命中次数
    pub mesh_misses: u64,
    /// 回收触发次数
    pub recycle_count: u64,
    /// 最近访问时间戳
    pub last_access_time: u64,
}

impl PoolHitStats {
    /// 获取纹理命中率
    pub fn texture_hit_rate(&self) -> f64 {
        let total = self.texture_hits + self.texture_misses;
        if total == 0 {
            0.0
        } else {
            self.texture_hits as f64 / total as f64
        }
    }

    /// 获取缓冲区命中率
    pub fn buffer_hit_rate(&self) -> f64 {
        let total = self.buffer_hits + self.buffer_misses;
        if total == 0 {
            0.0
        } else {
            self.buffer_hits as f64 / total as f64
        }
    }

    /// 获取网格命中率
    pub fn mesh_hit_rate(&self) -> f64 {
        let total = self.mesh_hits + self.mesh_misses;
        if total == 0 {
            0.0
        } else {
            self.mesh_hits as f64 / total as f64
        }
    }

    /// 获取总体命中率
    pub fn overall_hit_rate(&self) -> f64 {
        let hits = self.texture_hits + self.buffer_hits + self.mesh_hits;
        let misses = self.texture_misses + self.buffer_misses + self.mesh_misses;
        let total = hits + misses;
        if total == 0 {
            0.0
        } else {
            hits as f64 / total as f64
        }
    }
}

/// GPU 资源池
pub struct GpuResourcePool {
    config: PoolConfig,
    texture_pool: RwLock<HashMap<u64, Arc<RwLock<TextureResource>>>>,
    buffer_pool: RwLock<HashMap<u64, Arc<RwLock<BufferResource>>>>,
    mesh_pool: RwLock<HashMap<u64, Arc<RwLock<MeshResource>>>>,
    available_textures: RwLock<VecDeque<u64>>,
    available_buffers: RwLock<VecDeque<u64>>,
    available_meshes: RwLock<VecDeque<u64>>,
    next_id: RwLock<u64>,
    /// 命中率统计
    stats: RwLock<PoolHitStats>,
    /// 访问频率追踪（用于 LFU 回收）
    access_frequency: RwLock<HashMap<u64, u32>>,
}

impl Default for GpuResourcePool {
    fn default() -> Self {
        Self::new(PoolConfig::default())
    }
}

impl GpuResourcePool {
    pub fn new(config: PoolConfig) -> Self {
        Self {
            config,
            texture_pool: RwLock::new(HashMap::with_capacity(config.texture_pool_size)),
            buffer_pool: RwLock::new(HashMap::with_capacity(config.buffer_pool_size)),
            mesh_pool: RwLock::new(HashMap::with_capacity(config.mesh_pool_size)),
            available_textures: RwLock::new(VecDeque::with_capacity(config.texture_pool_size / 4)),
            available_buffers: RwLock::new(VecDeque::with_capacity(config.buffer_pool_size / 4)),
            available_meshes: RwLock::new(VecDeque::with_capacity(config.mesh_pool_size / 4)),
            next_id: RwLock::new(1),
            stats: RwLock::new(PoolHitStats::default()),
            access_frequency: RwLock::new(HashMap::new()),
        }
    }

    /// 获取下一个资源 ID
    fn next_id(&self) -> u64 {
        let mut id = self.next_id.write();
        let current = *id;
        *id += 1;
        current
    }

    /// 记录资源访问
    fn record_access(&self, id: u64) {
        let mut freq = self.access_frequency.write();
        let count = freq.entry(id).or_insert(0);
        *count = count.saturating_add(1);
        
        let mut stats = self.stats.write();
        stats.last_access_time = current_time_secs();
    }

    /// 记录命中
    fn record_hit(&self, resource_type: ResourceType) {
        let mut stats = self.stats.write();
        match resource_type {
            ResourceType::Texture => stats.texture_hits += 1,
            ResourceType::Buffer => stats.buffer_hits += 1,
            ResourceType::Mesh => stats.mesh_hits += 1,
        }
    }

    /// 记录未命中
    fn record_miss(&self, resource_type: ResourceType) {
        let mut stats = self.stats.write();
        match resource_type {
            ResourceType::Texture => stats.texture_misses += 1,
            ResourceType::Buffer => stats.buffer_misses += 1,
            ResourceType::Mesh => stats.mesh_misses += 1,
        }
    }

    /// 记录回收操作
    fn record_recycle(&self) {
        let mut stats = self.stats.write();
        stats.recycle_count += 1;
    }
}

/// 资源类型枚举
#[derive(Debug, Clone, Copy)]
enum ResourceType {
    Texture,
    Buffer,
    Mesh,
}

    /// 从池中获取纹理
    pub fn acquire_texture(&self, width: u32, height: u32, format: &str) -> Arc<RwLock<TextureResource>> {
        let mut available = self.available_textures.write();
        
        // 查找可用的纹理（使用线性搜索，但记录访问频率）
        while let Some(id) = available.pop_front() {
            let pool = self.texture_pool.read();
            if let Some(resource) = pool.get(&id) {
                let resource = resource.read();
                if resource.width == width && resource.height == height && resource.state() == ResourceState::Available {
                    let mut resource = resource.clone();
                    resource.set_state(ResourceState::InUse);
                    drop(resource);
                    drop(pool);
                    drop(available);
                    
                    self.record_access(id);
                    self.record_hit(ResourceType::Texture);
                    
                    return Arc::new(RwLock::new(resource));
                }
            }
        }

        self.record_miss(ResourceType::Texture);

        // 池已满，使用智能回收策略
        if self.texture_pool.read().len() >= self.config.texture_pool_size {
            self.try_recycle_textures_smart();
        }

        // 创建新纹理
        let id = self.next_id();
        let texture = TextureResource::new(id, width, height, format);
        let texture = Arc::new(RwLock::new(texture));
        
        self.texture_pool.write().insert(id, texture.clone());
        texture
    }

    /// 释放纹理回池
    pub fn release_texture(&self, resource: Arc<RwLock<TextureResource>>) {
        let id = resource.read().id();
        let mut resource = resource.write();
        resource.set_state(ResourceState::Available);
        resource.update_last_used(current_time_secs());
        drop(resource);
        
        self.available_textures.write().push_back(id);
        self.record_access(id);
    }

    /// 从池中获取缓冲区
    pub fn acquire_buffer(&self, size: usize, usage: BufferUsage) -> Arc<RwLock<BufferResource>> {
        let mut available = self.available_buffers.write();
        
        while let Some(id) = available.pop_front() {
            let pool = self.buffer_pool.read();
            if let Some(resource) = pool.get(&id) {
                let resource = resource.read();
                if resource.size >= size && resource.state() == ResourceState::Available {
                    let mut resource = resource.clone();
                    resource.set_state(ResourceState::InUse);
                    drop(resource);
                    drop(pool);
                    drop(available);
                    
                    self.record_access(id);
                    self.record_hit(ResourceType::Buffer);
                    
                    return Arc::new(RwLock::new(resource));
                }
            }
        }

        self.record_miss(ResourceType::Buffer);

        // 池已满，使用智能回收策略
        if self.buffer_pool.read().len() >= self.config.buffer_pool_size {
            self.try_recycle_buffers_smart();
        }

        // 创建新缓冲区
        let id = self.next_id();
        let buffer = BufferResource::new(id, size, usage);
        let buffer = Arc::new(RwLock::new(buffer));
        
        self.buffer_pool.write().insert(id, buffer.clone());
        buffer
    }

    /// 释放缓冲区回池
    pub fn release_buffer(&self, resource: Arc<RwLock<BufferResource>>) {
        let id = resource.read().id();
        let mut resource = resource.write();
        resource.set_state(ResourceState::Available);
        resource.update_last_used(current_time_secs());
        drop(resource);
        
        self.available_buffers.write().push_back(id);
        self.record_access(id);
    }

    /// 从池中获取网格
    pub fn acquire_mesh(&self, vertex_count: u32, index_count: u32, primitive: PrimitiveType) -> Arc<RwLock<MeshResource>> {
        let mut available = self.available_meshes.write();
        
        while let Some(id) = available.pop_front() {
            let pool = self.mesh_pool.read();
            if let Some(resource) = pool.get(&id) {
                let resource = resource.read();
                if resource.vertex_count >= vertex_count 
                    && resource.index_count >= index_count
                    && resource.state() == ResourceState::Available 
                {
                    let mut resource = resource.clone();
                    resource.set_state(ResourceState::InUse);
                    drop(resource);
                    drop(pool);
                    drop(available);
                    
                    self.record_access(id);
                    self.record_hit(ResourceType::Mesh);
                    
                    return Arc::new(RwLock::new(resource));
                }
            }
        }

        self.record_miss(ResourceType::Mesh);

        // 池已满，使用智能回收策略
        if self.mesh_pool.read().len() >= self.config.mesh_pool_size {
            self.try_recycle_meshes_smart();
        }

        // 创建新网格
        let id = self.next_id();
        let mesh = MeshResource::new(id, vertex_count, index_count, primitive);
        let mesh = Arc::new(RwLock::new(mesh));
        
        self.mesh_pool.write().insert(id, mesh.clone());
        mesh
    }

    /// 释放网格回池
    pub fn release_mesh(&self, resource: Arc<RwLock<MeshResource>>) {
        let id = resource.read().id();
        let mut resource = resource.write();
        resource.set_state(ResourceState::Available);
        resource.update_last_used(current_time_secs());
        drop(resource);
        
        self.available_meshes.write().push_back(id);
        self.record_access(id);
    }

    /// 智能回收纹理（LRU + LFU 混合策略）
    fn try_recycle_textures_smart(&self) {
        self.record_recycle();
        
        if !self.config.enable_lru_eviction {
            return;
        }

        let threshold = self.config.auto_recycle_threshold_secs;
        let current = current_time_secs();
        
        // 收集所有可回收的纹理及其评分
        let pool_len = self.texture_pool.read().len();
        let mut recyclable = Vec::with_capacity(pool_len / 5 + 1);
        {
            let pool = self.texture_pool.read();
            let freq = self.access_frequency.read();
            
            for (&id, resource) in pool.iter() {
                let resource = resource.read();
                if resource.state() == ResourceState::Available {
                    let idle_time = current.saturating_sub(resource.last_used());
                    let access_count = freq.get(&id).copied().unwrap_or(0);
                    
                    // 评分：空闲时间越长分数越高，访问频率越低分数越高
                    let score = (idle_time as f64 * 0.7) + ((100.0 - access_count as f64).min(100.0) * 0.3);
                    
                    if idle_time > threshold || score > 50.0 {
                        recyclable.push((id, score));
                    }
                }
            }
        }
        
        // 按评分降序排序，回收评分最高的（最不需要的）
        recyclable.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        
        // 回收前 20% 的资源
        let to_recycle_count = (recyclable.len() as f64 * 0.2).ceil() as usize;
        let mut available = self.available_textures.write();
        
        for (id, _) in recyclable.into_iter().take(to_recycle_count) {
            available.retain(|&qid| qid != id);
            self.texture_pool.write().remove(&id);
            self.access_frequency.write().remove(&id);
        }
    }

    /// 智能回收缓冲区（LRU + LFU 混合策略）
    fn try_recycle_buffers_smart(&self) {
        self.record_recycle();
        
        if !self.config.enable_lru_eviction {
            return;
        }

        let threshold = self.config.auto_recycle_threshold_secs;
        let current = current_time_secs();
        
        let pool_len = self.buffer_pool.read().len();
        let mut recyclable = Vec::with_capacity(pool_len / 5 + 1);
        {
            let pool = self.buffer_pool.read();
            let freq = self.access_frequency.read();
            
            for (&id, resource) in pool.iter() {
                let resource = resource.read();
                if resource.state() == ResourceState::Available {
                    let idle_time = current.saturating_sub(resource.last_used());
                    let access_count = freq.get(&id).copied().unwrap_or(0);
                    
                    let score = (idle_time as f64 * 0.7) + ((100.0 - access_count as f64).min(100.0) * 0.3);
                    
                    if idle_time > threshold || score > 50.0 {
                        recyclable.push((id, score));
                    }
                }
            }
        }
        
        recyclable.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        
        let to_recycle_count = (recyclable.len() as f64 * 0.2).ceil() as usize;
        let mut available = self.available_buffers.write();
        
        for (id, _) in recyclable.into_iter().take(to_recycle_count) {
            available.retain(|&qid| qid != id);
            self.buffer_pool.write().remove(&id);
            self.access_frequency.write().remove(&id);
        }
    }

    /// 智能回收网格（LRU + LFU 混合策略）
    fn try_recycle_meshes_smart(&self) {
        self.record_recycle();
        
        if !self.config.enable_lru_eviction {
            return;
        }

        let threshold = self.config.auto_recycle_threshold_secs;
        let current = current_time_secs();
        
        let mut recyclable = Vec::new();
        {
            let pool = self.mesh_pool.read();
            let freq = self.access_frequency.read();
            
            for (&id, resource) in pool.iter() {
                let resource = resource.read();
                if resource.state() == ResourceState::Available {
                    let idle_time = current.saturating_sub(resource.last_used());
                    let access_count = freq.get(&id).copied().unwrap_or(0);
                    
                    let score = (idle_time as f64 * 0.7) + ((100.0 - access_count as f64).min(100.0) * 0.3);
                    
                    if idle_time > threshold || score > 50.0 {
                        recyclable.push((id, score));
                    }
                }
            }
        }
        
        recyclable.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        
        let to_recycle_count = (recyclable.len() as f64 * 0.2).ceil() as usize;
        let mut available = self.available_meshes.write();
        
        for (id, _) in recyclable.into_iter().take(to_recycle_count) {
            available.retain(|&qid| qid != id);
            self.mesh_pool.write().remove(&id);
            self.access_frequency.write().remove(&id);
        }
    }

    /// 获取池统计信息
    pub fn stats(&self) -> PoolStats {
        PoolStats {
            texture_pool_size: self.texture_pool.read().len(),
            available_textures: self.available_textures.read().len(),
            buffer_pool_size: self.buffer_pool.read().len(),
            available_buffers: self.available_buffers.read().len(),
            mesh_pool_size: self.mesh_pool.read().len(),
            available_meshes: self.available_meshes.read().len(),
        }
    }

    /// 获取命中率统计
    pub fn hit_stats(&self) -> PoolHitStats {
        self.stats.read().clone()
    }

    /// 重置统计信息
    pub fn reset_stats(&self) {
        *self.stats.write() = PoolHitStats::default();
        self.access_frequency.write().clear();
    }

    /// 清空所有池
    pub fn clear(&self) {
        self.texture_pool.write().clear();
        self.buffer_pool.write().clear();
        self.mesh_pool.write().clear();
        self.available_textures.write().clear();
        self.available_buffers.write().clear();
        self.available_meshes.write().clear();
    }
}

/// 资源池统计
#[derive(Debug, Clone, Default)]
pub struct PoolStats {
    pub texture_pool_size: usize,
    pub available_textures: usize,
    pub buffer_pool_size: usize,
    pub available_buffers: usize,
    pub mesh_pool_size: usize,
    pub available_meshes: usize,
}

/// 获取当前时间（秒）
fn current_time_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// GPU 资源池资源
#[derive(Resource, Default)]
pub struct GpuResourcePoolResource(pub GpuResourcePool);

impl GpuResourcePoolResource {
    pub fn new() -> Self {
        Self(GpuResourcePool::default())
    }

    pub fn with_config(config: PoolConfig) -> Self {
        Self(GpuResourcePool::new(config))
    }

    pub fn stats(&self) -> PoolStats {
        self.0.stats()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_texture_pool() {
        let pool = GpuResourcePool::default();
        
        let tex = pool.acquire_texture(256, 256, "RGBA8");
        assert!(tex.read().state() == ResourceState::InUse);
        
        pool.release_texture(tex);
        
        let tex2 = pool.acquire_texture(256, 256, "RGBA8");
        assert!(tex2.read().state() == ResourceState::InUse);
    }

    #[test]
    fn test_buffer_pool() {
        let pool = GpuResourcePool::default();
        
        let buf = pool.acquire_buffer(1024, BufferUsage::Vertex);
        assert!(buf.read().state() == ResourceState::InUse);
        
        pool.release_buffer(buf);
        
        let stats = pool.stats();
        assert_eq!(stats.available_buffers, 1);
    }

    #[test]
    fn test_hit_stats() {
        let pool = GpuResourcePool::default();
        
        // 第一次获取 - 未命中
        let tex1 = pool.acquire_texture(256, 256, "RGBA8");
        let stats = pool.hit_stats();
        assert_eq!(stats.texture_misses, 1);
        assert_eq!(stats.texture_hits, 0);
        
        pool.release_texture(tex1);
        
        // 第二次获取 - 命中（重用）
        let tex2 = pool.acquire_texture(256, 256, "RGBA8");
        let stats = pool.hit_stats();
        assert_eq!(stats.texture_hits, 1);
        assert_eq!(stats.texture_misses, 1);
        
        pool.release_texture(tex2);
    }

    #[test]
    fn test_hit_rate_calculation() {
        let mut hit_stats = PoolHitStats::default();
        hit_stats.texture_hits = 80;
        hit_stats.texture_misses = 20;
        
        assert!((hit_stats.texture_hit_rate() - 0.8).abs() < 0.01);
    }

    #[test]
    fn test_reset_stats() {
        let pool = GpuResourcePool::default();
        
        let _tex = pool.acquire_texture(256, 256, "RGBA8");
        let stats = pool.hit_stats();
        assert!(stats.texture_misses > 0);
        
        pool.reset_stats();
        
        let stats = pool.hit_stats();
        assert_eq!(stats.texture_hits, 0);
        assert_eq!(stats.texture_misses, 0);
    }
}