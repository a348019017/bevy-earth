//! 统一错误处理模块
//!
//! 提供所有模块使用的统一错误类型

use thiserror::Error;

/// Bevy Earth 错误类型
#[derive(Error, Debug)]
pub enum EarthError {
    /// 坐标系统错误
    #[error("Coordinate error: {0}")]
    Coordinate(String),

    /// 瓦片系统错误
    #[error("Tile error: {0}")]
    Tile(String),

    /// 地形系统错误
    #[error("Terrain error: {0}")]
    Terrain(String),

    /// 渲染系统错误
    #[error("Render error: {0}")]
    Render(String),

    /// 影像层错误
    #[error("Imagery error: {0}")]
    Imagery(String),

    /// I/O 错误
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// 网络错误
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    /// JSON 解析错误
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// 图像处理错误
    #[error("Image error: {0}")]
    Image(#[from] image::ImageError),

    /// 资源未找到
    #[error("Resource not found: {0}")]
    NotFound(String),

    /// 无效参数
    #[error("Invalid argument: {0}")]
    InvalidArgument(String),

    /// 不支持的操作
    #[error("Unsupported operation: {0}")]
    Unsupported(String),

    /// 内部错误
    #[error("Internal error: {0}")]
    Internal(String),

    /// 超时错误
    #[error("Timeout: {0}")]
    Timeout(String),
}

impl EarthError {
    /// 创建坐标错误
    pub fn coordinate(msg: impl Into<String>) -> Self {
        Self::Coordinate(msg.into())
    }

    /// 创建瓦片错误
    pub fn tile(msg: impl Into<String>) -> Self {
        Self::Tile(msg.into())
    }

    /// 创建地形错误
    pub fn terrain(msg: impl Into<String>) -> Self {
        Self::Terrain(msg.into())
    }

    /// 创建渲染错误
    pub fn render(msg: impl Into<String>) -> Self {
        Self::Render(msg.into())
    }

    /// 创建影像错误
    pub fn imagery(msg: impl Into<String>) -> Self {
        Self::Imagery(msg.into())
    }

    /// 创建未找到错误
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::NotFound(msg.into())
    }

    /// 创建无效参数错误
    pub fn invalid_argument(msg: impl Into<String>) -> Self {
        Self::InvalidArgument(msg.into())
    }

    /// 创建不支持错误
    pub fn unsupported(msg: impl Into<String>) -> Self {
        Self::Unsupported(msg.into())
    }

    /// 创建内部错误
    pub fn internal(msg: impl Into<String>) -> Self {
        Self::Internal(msg.into())
    }

    /// 获取错误代码
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::Coordinate(_) => "E_COORD",
            Self::Tile(_) => "E_TILE",
            Self::Terrain(_) => "E_TERRAIN",
            Self::Render(_) => "E_RENDER",
            Self::Imagery(_) => "E_IMAGERY",
            Self::Io(_) => "E_IO",
            Self::Network(_) => "E_NETWORK",
            Self::Json(_) => "E_JSON",
            Self::Image(_) => "E_IMAGE",
            Self::NotFound(_) => "E_NOT_FOUND",
            Self::InvalidArgument(_) => "E_INVALID_ARG",
            Self::Unsupported(_) => "E_UNSUPPORTED",
            Self::Internal(_) => "E_INTERNAL",
            Self::Timeout(_) => "E_TIMEOUT",
        }
    }

    /// 检查是否是可恢复错误
    pub fn is_recoverable(&self) -> bool {
        match self {
            Self::Network(_) | Self::Timeout(_) | Self::Io(_) => true,
            _ => false,
        }
    }
}

/// 错误结果类型
pub type EarthResult<T> = Result<T, EarthError>;

/// 错误上下文（用于链式错误信息）
#[derive(Debug, Clone)]
pub struct ErrorContext {
    pub code: &'static str,
    pub message: String,
    pub source: Option<Box<EarthError>>,
    pub timestamp: f64,
}

impl ErrorContext {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            source: None,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0),
        }
    }

    pub fn with_source(mut self, source: EarthError) -> Self {
        self.source = Some(Box::new(source));
        self
    }

    pub fn to_error(self) -> EarthError {
        if let Some(source) = self.source {
            EarthError::internal(format!("{}: {} (caused by: {})", 
                self.code, self.message, source))
        } else {
            EarthError::internal(format!("{}: {}", self.code, self.message))
        }
    }
}

/// 错误码定义
pub mod error_codes {
    /// 成功
    pub const SUCCESS: &str = "S_OK";
    /// 通用错误
    pub const GENERAL: &str = "E_GENERAL";
    /// 无效参数
    pub const INVALID_ARG: &str = "E_INVALID_ARG";
    /// 资源未找到
    pub const NOT_FOUND: &str = "E_NOT_FOUND";
    /// 权限不足
    pub const ACCESS_DENIED: &str = "E_ACCESS_DENIED";
    /// 网络错误
    pub const NETWORK: &str = "E_NETWORK";
    /// 超时
    pub const TIMEOUT: &str = "E_TIMEOUT";
    /// 不支持
    pub const UNSUPPORTED: &str = "E_UNSUPPORTED";
    /// 渲染错误
    pub const RENDER: &str = "E_RENDER";
    /// 瓦片错误
    pub const TILE: &str = "E_TILE";
    /// 地形错误
    pub const TERRAIN: &str = "E_TERRAIN";
    /// 坐标错误
    pub const COORDINATE: &str = "E_COORDINATE";
}

/// 错误处理宏
#[macro_export]
macro_rules! earth_try {
    ($expr:expr, $context:expr) => {
        match $expr {
            Ok(val) => val,
            Err(e) => {
                return Err($context.with_source(e).to_error());
            }
        }
    };
}

/// 便捷的错误创建函数
pub fn coordinate_error(msg: &str) -> EarthError {
    EarthError::coordinate(msg)
}

pub fn tile_error(msg: &str) -> EarthError {
    EarthError::tile(msg)
}

pub fn terrain_error(msg: &str) -> EarthError {
    EarthError::terrain(msg)
}

pub fn render_error(msg: &str) -> EarthError {
    EarthError::render(msg)
}

pub fn imagery_error(msg: &str) -> EarthError {
    EarthError::imagery(msg)
}

pub fn not_found_error(msg: &str) -> EarthError {
    EarthError::not_found(msg)
}

pub fn invalid_argument_error(msg: &str) -> EarthError {
    EarthError::invalid_argument(msg)
}

pub fn unsupported_error(msg: &str) -> EarthError {
    EarthError::unsupported(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_code() {
        let err = EarthError::coordinate("invalid coordinate");
        assert_eq!(err.error_code(), "E_COORD");
        assert!(!err.is_recoverable());
    }

    #[test]
    fn test_network_error_recoverable() {
        let err = EarthError::Network(reqwest::Error::new(
            reqwest::error::Kind::Request,
            None::<reqwest::Response>,
        ));
        assert!(err.is_recoverable());
    }

    #[test]
    fn test_error_context() {
        let ctx = ErrorContext::new("E_TEST", "test error");
        let err = ctx.to_error();
        assert_eq!(err.error_code(), "E_INTERNAL");
    }

    #[test]
    fn test_error_context_with_source() {
        let ctx = ErrorContext::new("E_OUTER", "outer error")
            .with_source(EarthError::coordinate("inner error"));
        let err = ctx.to_error();
        assert!(err.to_string().contains("inner error"));
    }
}