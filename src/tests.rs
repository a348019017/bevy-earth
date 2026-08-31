//! 单元测试补充模块
//!
//! 包含更多单元测试以提高代码覆盖率

#[cfg(test)]
mod additional_tests {
    use crate::scene::frustum::{Frustum, FrustumCuller, FrustumPlane};
    use crate::performance::{PerformanceMonitor, PerformanceSummary};
    use crate::error::{EarthError, ErrorContext};
    use crate::render::pool::{GpuResourcePool, TextureResource, BufferResource, PoolConfig, BufferUsage, ResourceState};
    use crate::scene::post_process::{BloomEffect, DepthOfFieldEffect, PostProcessPipeline, PostProcessEffect};
    use glam::DMat4;
    use std::sync::Arc;
    use parking_lot::RwLock;

    // ==================== Frustum Tests ====================

    #[test]
    fn test_frustum_plane_distance() {
        let plane = FrustumPlane::from_normal_point(
            glam::DVec3::new(0.0, 0.0, 1.0),
            glam::DVec3::new(0.0, 0.0, 0.0),
        );
        
        let point = glam::DVec3::new(0.0, 0.0, 5.0);
        let distance = plane.distance(point);
        assert!((distance - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_frustum_plane_is_inside() {
        let plane = FrustumPlane::from_normal_point(
            glam::DVec3::new(0.0, 0.0, 1.0),
            glam::DVec3::new(0.0, 0.0, 0.0),
        );
        
        assert!(plane.is_inside(glam::DVec3::new(0.0, 0.0, 5.0)));
        assert!(!plane.is_inside(glam::DVec3::new(0.0, 0.0, -5.0)));
    }

    #[test]
    fn test_frustum_plane_intersects_sphere() {
        let plane = FrustumPlane::from_normal_point(
            glam::DVec3::new(0.0, 0.0, 1.0),
            glam::DVec3::new(0.0, 0.0, 0.0),
        );
        
        // 球心在平面内部（5.0），半径 10.0，应该相交
        assert!(plane.intersects_sphere(glam::DVec3::new(0.0, 0.0, 5.0), 10.0));
        
        // 球心在平面背面，距离大于半径
        assert!(!plane.intersects_sphere(glam::DVec3::new(0.0, 0.0, -15.0), 10.0));
    }

    #[test]
    fn test_frustum_contains_aabb() {
        let frustum = Frustum::from_matrix(DMat4::IDENTITY);
        
        let min = glam::DVec3::new(-1.0, -1.0, -1.0);
        let max = glam::DVec3::new(1.0, 1.0, 1.0);
        
        // AABB 在视锥体内（对于单位矩阵的视锥体）
        assert!(frustum.intersects_aabb(min, max));
    }

    // ==================== Performance Tests ====================

    #[test]
    fn test_performance_summary_default() {
        let summary = PerformanceSummary::default();
        assert_eq!(summary.avg_fps, 0.0);
        assert_eq!(summary.min_fps, f64::MAX);
        assert_eq!(summary.max_fps, 0.0);
    }

    #[test]
    fn test_performance_monitor_frame_times() {
        let mut monitor = PerformanceMonitor::new(5);
        
        for _ in 0..10 {
            monitor.begin_frame();
            std::thread::sleep(std::time::Duration::from_millis(10));
            monitor.end_frame();
        }
        
        let summary = monitor.get_summary();
        assert!(summary.total_frames >= 10);
        assert!(summary.avg_fps > 0.0);
    }

    // ==================== Error Tests ====================

    #[test]
    fn test_earth_error_codes() {
        let errors = vec![
            (EarthError::coordinate("test"), "E_COORD"),
            (EarthError::tile("test"), "E_TILE"),
            (EarthError::terrain("test"), "E_TERRAIN"),
            (EarthError::render("test"), "E_RENDER"),
            (EarthError::imagery("test"), "E_IMAGERY"),
            (EarthError::not_found("test"), "E_NOT_FOUND"),
            (EarthError::invalid_argument("test"), "E_INVALID_ARG"),
            (EarthError::unsupported("test"), "E_UNSUPPORTED"),
            (EarthError::internal("test"), "E_INTERNAL"),
        ];
        
        for (err, code) in errors {
            assert_eq!(err.error_code(), code);
        }
    }

    #[test]
    fn test_error_context_with_nested_source() {
        let ctx = ErrorContext::new("E_OUTER", "outer error")
            .with_source(EarthError::coordinate("inner error"));
        
        let err = ctx.to_error();
        let err_str = err.to_string();
        
        assert!(err_str.contains("E_OUTER"));
        assert!(err_str.contains("inner error"));
    }

    // ==================== Post Process Tests ====================

    #[test]
    fn test_bloom_effect() {
        let bloom = BloomEffect::new(0.8, 0.7);
        
        assert!(bloom.enabled);
        assert!((bloom.intensity - 0.8).abs() < 0.001);
        assert!((bloom.threshold - 0.7).abs() < 0.001);
    }

    #[test]
    fn test_bloom_effect_clamp() {
        let bloom = BloomEffect::default();
        
        // 测试边界值
        assert!(bloom.intensity >= 0.0 && bloom.intensity <= 2.0);
        assert!(bloom.threshold >= 0.0 && bloom.threshold <= 1.0);
    }

    #[test]
    fn test_dof_effect() {
        let dof = DepthOfFieldEffect::new(15.0, 8.0);
        
        assert!(dof.enabled);
        assert!((dof.focal_distance - 15.0).abs() < 0.001);
        assert!((dof.focal_range - 8.0).abs() < 0.001);
    }

    #[test]
    fn test_dof_effect_clamp() {
        let mut dof = DepthOfFieldEffect::default();
        
        // 测试光圈边界
        dof.aperture = 20.0;
        assert!(dof.aperture <= 16.0);
        
        dof.aperture = 0.5;
        assert!(dof.aperture >= 1.0);
    }

    #[test]
    fn test_post_process_pipeline() {
        let mut pipeline = PostProcessPipeline::new();
        
        pipeline.enable_bloom(0.5, 0.8);
        assert_eq!(pipeline.active_effects, PostProcessEffect::Bloom);
        assert!(pipeline.bloom.enabled);
        
        pipeline.disable_bloom();
        assert_eq!(pipeline.active_effects, PostProcessEffect::None);
    }

    #[test]
    fn test_post_process_pipeline_both_effects() {
        let mut pipeline = PostProcessPipeline::new();
        
        pipeline.enable_bloom(0.5, 0.8);
        pipeline.enable_dof(10.0, 5.0);
        
        assert_eq!(pipeline.active_effects, PostProcessEffect::Both);
        
        pipeline.disable_dof();
        assert_eq!(pipeline.active_effects, PostProcessEffect::Bloom);
        
        pipeline.disable_bloom();
        assert_eq!(pipeline.active_effects, PostProcessEffect::None);
    }

    // ==================== GPU Resource Pool Tests ====================

    #[test]
    fn test_texture_pool_acquire_release() {
        let pool = GpuResourcePool::default();
        
        let tex = pool.acquire_texture(256, 256, "RGBA8");
        {
            let tex = tex.read();
            assert_eq!(tex.width, 256);
            assert_eq!(tex.height, 256);
            assert_eq!(tex.state(), ResourceState::InUse);
        }
        
        pool.release_texture(tex);
        
        // 再次获取应该复用
        let tex2 = pool.acquire_texture(256, 256, "RGBA8");
        let tex2 = tex2.read();
        assert_eq!(tex2.state(), ResourceState::InUse);
    }

    #[test]
    fn test_buffer_pool_acquire_release() {
        let pool = GpuResourcePool::default();
        
        let buf = pool.acquire_buffer(1024, BufferUsage::Vertex);
        {
            let buf = buf.read();
            assert_eq!(buf.size, 1024);
            assert_eq!(buf.usage, BufferUsage::Vertex);
        }
        
        pool.release_buffer(buf);
        
        let stats = pool.stats();
        assert!(stats.available_buffers >= 1);
    }

    #[test]
    fn test_mesh_pool() {
        let pool = GpuResourcePool::default();
        
        let mesh = pool.acquire_mesh(100, 300, crate::render::pool::PrimitiveType::Triangles);
        {
            let mesh = mesh.read();
            assert_eq!(mesh.vertex_count, 100);
        }
        
        pool.release_mesh(mesh);
        
        let stats = pool.stats();
        assert!(stats.available_meshes >= 1);
    }

    #[test]
    fn test_pool_stats() {
        let pool = GpuResourcePool::default();
        
        // 创建一些资源
        pool.acquire_texture(64, 64, "RGBA8");
        pool.acquire_buffer(256, BufferUsage::Index);
        
        let stats = pool.stats();
        
        assert_eq!(stats.texture_pool_size, 1);
        assert_eq!(stats.buffer_pool_size, 1);
    }

    #[test]
    fn test_pool_clear() {
        let pool = GpuResourcePool::default();
        
        pool.acquire_texture(64, 64, "RGBA8");
        pool.acquire_buffer(256, BufferUsage::Index);
        
        pool.clear();
        
        let stats = pool.stats();
        assert_eq!(stats.texture_pool_size, 0);
        assert_eq!(stats.buffer_pool_size, 0);
    }

    #[test]
    fn test_custom_pool_config() {
        let config = PoolConfig {
            texture_pool_size: 10,
            buffer_pool_size: 20,
            mesh_pool_size: 15,
            auto_recycle_threshold_secs: 60,
            enable_lru_eviction: true,
        };
        
        let pool = GpuResourcePool::new(config);
        let stats = pool.stats();
        
        assert_eq!(stats.texture_pool_size, 0);
    }
}