//! 基础地球示例
//! 
//! 运行: cargo run --example basic_globe

use bevy::prelude::*;
use bevy_earth::prelude::*;
use bevy_earth::globe::sphere::SphereMeshBuilder;
use bevy_earth::entities::EntityType;
use bevy_earth::entities::EarthEntity;
use glam::DVec3;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Bevy Earth".into(),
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
    // 相机
    commands.spawn(Camera3dBundle {
        transform: Transform::from_xyz(0.0, 0.0, 15.0)
            .looking_at(Vec3::ZERO, Vec3::Y),
        ..default()
    });

    // 光源
    commands.spawn(PointLightBundle {
        point_light: PointLight {
            intensity: 1500000.0,
            radiance: Color::rgb(1.0, 0.98, 0.95),
            ..default()
        },
        transform: Transform::from_xyz(10.0, 10.0, 10.0),
        ..default()
    });

    // 地球球体
    let (vertices, indices) = SphereMeshBuilder::new()
        .with_subdivisions(5)
        .with_radius(6371000.0)
        .build();

    // 构建 Bevy Mesh
    let mut mesh = Mesh::new(bevy::render::render_resource::PrimitiveTopology::TriangleList);
    
    // 顶点位置
    let positions: Vec<[f32; 3]> = vertices.iter()
        .map(|v| [v.position.x as f32, v.position.y as f32, v.position.z as f32])
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);

    // 法线
    let normals: Vec<[f32; 3]> = vertices.iter()
        .map(|v| [v.normal.x as f32, v.normal.y as f32, v.normal.z as f32])
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);

    // UV
    let uvs: Vec<[f32; 2]> = vertices.iter()
        .map(|v| [v.uv.x as f32, v.uv.y as f32])
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);

    // 索引
    mesh.insert_indices(bevy::render::mesh::Indices::U32(indices));

    let mesh_handle = meshes.add(mesh);

    // 材质（蓝色地球）
    let material = materials.add(StandardMaterial {
        base_color: Color::rgb(0.2, 0.4, 0.8),
        metallic: 0.0,
        roughness: 0.8,
        ..default()
    });

    // 创建地球实体
    commands.spawn((
        PbrBundle {
            mesh: mesh_handle,
            material,
            transform: Transform::from_xyz(0.0, 0.0, 0.0),
            ..default()
        },
        EarthEntity::new("earth", EntityType::Model, DVec3::ZERO),
    ));

    // 添加相机控制组件
    commands.insert_resource(CameraController::default());
}

fn camera_controls(
    time: Res<Time>,
    input: Res<Input<KeyCode>>,
    mut query: Query<&mut Transform, With<Camera3d>>,
    mut camera: ResMut<CameraController>,
) {
    let mut transform = query.single_mut();
    let mut rotation = Vec3::ZERO;

    // 简单的旋转控制
    if input.pressed(KeyCode::Left) {
        rotation.y += 1.0;
    }
    if input.pressed(KeyCode::Right) {
        rotation.y -= 1.0;
    }
    if input.pressed(KeyCode::Up) {
        rotation.x += 1.0;
    }
    if input.pressed(KeyCode::Down) {
        rotation.x -= 1.0;
    }

    // 缩放
    if input.pressed(KeyCode::Q) {
        transform.translation.z += 100000.0 * time.delta_seconds();
    }
    if input.pressed(KeyCode::E) {
        transform.translation.z -= 100000.0 * time.delta_seconds();
    }

    transform.rotation *= Quat::from_rotation_y(rotation.y * time.delta_seconds());
}