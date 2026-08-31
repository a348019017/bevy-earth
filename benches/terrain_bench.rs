//! 地形系统基准测试
//!
//! 测试高度图插值、缓存性能等

use bevy_earth::globe::terrain::{TerrainProvider, TerrainTile};
use bevy_earth::core::WGS84;
use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};

/// 创建测试用地形瓦片
fn create_test_tile(width: u32, height: u32) -> TerrainTile {
    let size = (width * height) as usize;
    let mut height_data = Vec::with_capacity(size);
    
    // 生成正弦波高度图
    for y in 0..height {
        for x in 0..width {
            let h = ((x as f32 / width as f32 * std::f32::consts::PI * 4.0).sin()
                * (y as f32 / height as f32 * std::f32::consts::PI * 4.0).sin()
                * 1000.0) + 500.0;
            height_data.push(h);
        }
    }
    
    TerrainTile::from_heightmap(0, 0, 10, height_data, width, height)
}

/// 基准测试：高度图插值性能
fn bench_height_interpolation(c: &mut Criterion) {
    let tile_256 = create_test_tile(256, 256);
    let tile_512 = create_test_tile(512, 512);
    let tile_1024 = create_test_tile(1024, 1024);
    
    let mut group = c.benchmark_group("height_interpolation");
    
    group.bench_function("256x256_corner", |b| {
        b.iter(|| {
            black_box(tile_256.get_height(0.0, 0.0))
        })
    });
    
    group.bench_function("256x256_center", |b| {
        b.iter(|| {
            black_box(tile_256.get_height(0.5, 0.5))
        })
    });
    
    group.bench_function("512x512_center", |b| {
        b.iter(|| {
            black_box(tile_512.get_height(0.5, 0.5))
        })
    });
    
    group.bench_function("1024x1024_center", |b| {
        b.iter(|| {
            black_box(tile_1024.get_height(0.5, 0.5))
        })
    });
    
    group.finish();
}

/// 基准测试：不同插值位置的性能
fn bench_interpolation_positions(c: &mut Criterion) {
    let tile = create_test_tile(512, 512);
    
    let mut group = c.benchmark_group("interpolation_positions");
    
    for (name, u, v) in [
        ("corner_00", 0.0, 0.0),
        ("corner_11", 1.0, 1.0),
        ("center", 0.5, 0.5),
        ("edge", 0.5, 0.0),
        ("random", 0.37, 0.63),
    ] {
        group.bench_with_input(BenchmarkId::from_parameter(name), &(u, v), |b, &(u, v)| {
            b.iter(|| {
                black_box(tile.get_height(u, v))
            })
        });
    }
    
    group.finish();
}

/// 基准测试：瓦片创建性能
fn bench_tile_creation(c: &mut Criterion) {
    let mut group = c.benchmark_group("tile_creation");
    
    for size in [64, 128, 256, 512] {
        group.bench_with_input(BenchmarkId::from_parameter(size), &size, |b, &size| {
            b.iter(|| {
                black_box(create_test_tile(size, size))
            })
        });
    }
    
    group.finish();
}

/// 基准测试：地形提供商 URL 构建
fn bench_url_building(c: &mut Criterion) {
    let provider = TerrainProvider::new("https://example.com/terrain/{z}/{x}/{y}.png");
    
    let mut group = c.benchmark_group("url_building");
    
    group.bench_function("build_url", |b| {
        b.iter(|| {
            black_box(provider.get_tile_url(
                black_box(123),
                black_box(456),
                black_box(10),
            ))
        })
    });
    
    group.finish();
}

/// 基准测试：缓存性能
fn bench_cache_performance(c: &mut Criterion) {
    use std::sync::Arc;
    use tokio::runtime::Runtime;
    use tokio::sync::RwLock;
    
    let rt = Runtime::new().unwrap();
    let provider = TerrainProvider::new("https://example.com/terrain/{z}/{x}/{y}.png");
    let provider = Arc::new(RwLock::new(provider));
    
    let mut group = c.benchmark_group("cache_operations");
    
    group.bench_function("cache_read_empty", |b| {
        b.to_async(&rt).iter(|| async {
            let provider = provider.read().await;
            black_box(provider.get_cached(0, 0, 10).await)
        })
    });
    
    group.finish();
}

criterion_group!(
    benches,
    bench_height_interpolation,
    bench_interpolation_positions,
    bench_tile_creation,
    bench_url_building,
    bench_cache_performance,
);

criterion_main!(benches);
