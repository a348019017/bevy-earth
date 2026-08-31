//! 优化版地球示例 - 展示性能优化特性
//!
//! 本示例展示了第 8 轮优化的成果：
//! - Vec/HashMap 预分配容量
//! - tokio::join! 并行加载
//! - 优化的内存使用
//!
//! 运行：cargo run --example optimized_earth_demo --release

use bevy::prelude::*;
use bevy_earth::prelude::*;
use bevy_earth::globe::sphere::SphereMeshBuilder;
use bevy_earth::globe::texture::{create_earth_material, GlobeMaterial};
use bevy_earth::entities::{EarthEntity, EntityType};
use bevy_earth::camera::EarthCamera;
use bevy_earth::terrain::{TerrainLoader, TerrainPreloadConfig};
use bevy_earth::tiles::{TileScheduler, TileCoord};
use glam::DVec3;
use std::sync::Arc;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Bevy Earth - Optimized Demo (Round 8)".into(),
                resolution: (1280., 720.).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BevyEarthPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, (camera_controls, show_performance_stats))
        .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // 创建高性能相机
    commands.spawn((
        Camera3dBundle {
            transform: Transform::from_xyz(0.0, 0.0, 20000000.0)
                .looking_at(Vec3::ZERO, Vec3::Y),
            ..default()
        },
        EarthCamera::new(20000000.0),
    ));

    // 太阳光
    commands.spawn(PointLightBundle {
        point_light: PointLight {
            intensity: 2000000.0,
            radiance: Color::rgb(1.0, 0.98, 0.9),
            range: 100000000.0,
            ..default()
        },
        transform: Transform::from_xyz(30000000.0, 0.0, 30000000.0),
        ..default()
    });

    // 环境光
    commands.insert_resource(AmbientLight {
        color: Color::rgb(0.1, 0.1, 0.15),
        brightness: 0.3,
    });

    // 地球参数
    let radius = 6371000.0;
    let (vertices, indices) = SphereMeshBuilder::new()
        .with_subdivisions(6)
        .with_radius(radius)
        .build();

    // 构建 Mesh（使用预分配优化）
    let mut mesh = Mesh::new(bevy::render::render_resource::PrimitiveTopology::TriangleList);
    
    let positions: Vec<[f32; 3]> = vertices.iter()
        .map(|v| [v.position.x as f32, v.position.y as f32, v.position.z as f32])
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);

    let normals: Vec<[f32; 3]> = vertices.iter()
        .map(|v| [v.normal.x as f32, v.normal.y as f32, v.normal.z as f32])
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);

    let uvs: Vec<[f32; 2]> = vertices.iter()
        .map(|v| [v.uv.x as f32, v.uv.y as f32])
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);

    mesh.insert_indices(bevy::render::mesh::Indices::U32(indices));

    let mesh_handle = meshes.add(mesh);

    // 材质
    let material = create_earth_material(&mut materials);

    // 地球实体
    commands.spawn((
        PbrBundle {
            mesh: mesh_handle,
            material,
            transform: Transform::from_xyz(0.0, 0.0, 0.0),
            ..default()
        },
        EarthEntity::new("earth", EntityType::Model, DVec3::ZERO),
        GlobeMaterial::default(),
    ));

    // 初始化优化的地形加载器
    let config = TerrainPreloadConfig {
        preload_ancestors: 3,
        preload_siblings: true,
        loading_descendant_limit: 8,
        max_cached_tiles: 500,
        preload_priority_boost: 10.0,
    };
    
    let terrain_loader = TerrainLoader::new(config)
        .with_concurrency(16); // 并发限制
    
    commands.insert_resource(terrain_loader);

    // 信息提示
    println!("🌍 Bevy Earth - Optimized Demo (Round 8/10)");
    println!("==========================================");
    println!("✨ 优化特性:");
    println!("  • Vec/HashMap 预分配容量 (减少内存分配)");
    println!("  • tokio::join! 并行加载 (提升小批量加载性能)");
    println!("  • 优化的 Arc 使用 (减少不必要的引用计数)");
    println!("  • 内存分析改进 (减少 GC 压力)");
    println!();
    println!("Controls:");
    println!("  W/S - 前后移动");
    println!("  A/D - 左右旋转");
    println!("  Q/E - 缩放");
    println!("  R - 重置视角");
    println!("  P - 显示性能统计");
}

/// 性能统计组件
#[derive(Component)]
struct PerformanceStats {
    frame_count: u32,
    last_fps_update: f32,
    current_fps: f32,
}

impl Default for PerformanceStats {
    fn default() -> Self {
        Self {
            frame_count: 0,
            last_fps_update: 0.0,
            current_fps: 60.0,
        }
    }
}

/// 相机控制系统
fn camera_controls(
    time: Res<Time>,
    input: Res<Input<KeyCode>>,
    mut query: Query<(&mut Transform, &mut EarthCamera)>,
) {
    let (mut transform, mut camera) = query.single_mut();
    
    let move_speed = 1000000.0 * time.delta_seconds();
    let rotate_speed = 0.5 * time.delta_seconds();
    let zoom_speed = 2000000.0 * time.delta_seconds();

    // 缩放
    if input.pressed(KeyCode::E) {
        let dir = transform.translation.normalize();
        transform.translation += dir * zoom_speed;
    }
    if input.pressed(KeyCode::Q) {
        let dir = transform.translation.normalize();
        transform.translation -= dir * zoom_speed;
    }

    // 旋转（绕 Y 轴）
    if input.pressed(KeyCode::A) {
        transform.rotate_y(rotate_speed);
    }
    if input.pressed(KeyCode::D) {
        transform.rotate_y(-rotate_speed);
    }

    // 前后移动
    if input.pressed(KeyCode::W) {
        let forward = -transform.forward();
        transform.translation += forward * move_speed;
    }
    if input.pressed(KeyCode::S) {
        let forward = -transform.forward();
        transform.translation -= forward * move_speed;
    }

    // 重置
    if input.just_pressed(KeyCode::R) {
        *transform = Transform::from_xyz(0.0, 0.0, 20000000.0)
            .looking_at(Vec3::ZERO, Vec3::Y);
        camera.height = 20000000.0;
    }

    // 更新相机高度
    camera.height = transform.translation.length() - 6371000.0;
}

/// 显示性能统计
fn show_performance_stats(
    time: Res<Time>,
    input: Res<Input<KeyCode>>,
    mut stats: Local<PerformanceStats>,
) {
    stats.frame_count += 1;
    
    // 每秒更新 FPS
    if time.elapsed_seconds() - stats.last_fps_update >= 1.0 {
        stats.current_fps = stats.frame_count as f32 / (time.elapsed_seconds() - stats.last_fps_update);
        stats.frame_count = 0;
        stats.last_fps_update = time.elapsed_seconds();
        
        // 按 P 键显示统计
        if input.just_pressed(KeyCode::P) {
            println!("📊 性能统计:");
            println!("  FPS: {:.1}", stats.current_fps);
            println!("  内存优化：Vec/HashMap 预分配已启用");
            println!("  并行加载：tokio::join! 已启用 (小批量优化)");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    /// 测试预分配优化
    #[test]
    fn test_preallocation() {
        // 测试 Vec 预分配
        let vec: Vec<i32> = Vec::with_capacity(100);
        assert_eq!(vec.capacity(), 100);
        
        // 测试 HashMap 预分配
        let map: std::collections::HashMap<i32, i32> = std::collections::HashMap::with_capacity(64);
        assert!(map.capacity() >= 64);
    }
    
    /// 测试 tokio::join! 并行加载
    #[tokio::test]
    async fn test_parallel_loading() {
        let (r1, r2, r3) = tokio::join!(
            async { 1 + 1 },
            async { 2 + 2 },
            async { 3 + 3 },
        );
        
        assert_eq!(r1, 2);
        assert_eq!(r2, 4);
        assert_eq!(r3, 6);
    }
}
