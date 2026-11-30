//! Backwards-compatible aliases for HTTP handlers and existing adapters.
//! New domain/application code should use `core::errors::CoreError`.

pub use crate::core::errors::{CoreError as AppError, CoreResult as AppResult};
