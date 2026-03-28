//! 增强的地球示例 - 带纹理和相机控制
//! 
//! 运行: cargo run --example earth_demo

use bevy::prelude::*;
use bevy_earth::prelude::*;
use bevy_earth::globe::sphere::SphereMeshBuilder;
use bevy_earth::globe::texture::{create_earth_material, GlobeMaterial};
use bevy_earth::entities::{EarthEntity, EntityType};
use bevy_earth::camera::EarthCamera;
use glam::DVec3;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Bevy Earth Demo".into(),
                resolution: (1280., 720.).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BevyEarthPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, camera_controls)
        .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // 创建相机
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

    // 构建 Mesh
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

    // 信息提示
    println!("Bevy Earth Demo");
    println!("Controls:");
    println!("  W/S - 前后移动");
    println!("  A/D - 左右旋转");
    println!("  Q/E - 缩放");
    println!("  R - 重置视角");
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