//! The errors of the subscriptions module, with empty messages.

use oxb_kernel_core::{AppError, codes};

pub fn invalid_purchase() -> AppError {
    AppError::new(400, codes::INVALID_PURCHASE, "")
}

pub fn unknown_product() -> AppError {
    AppError::new(400, codes::UNKNOWN_PRODUCT, "")
}

pub fn purchase_belongs_to_another_account() -> AppError {
    AppError::new(409, codes::PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT, "")
}

pub fn store_unavailable() -> AppError {
    AppError::new(503, codes::STORE_UNAVAILABLE, "")
}

pub fn store_not_supported() -> AppError {
    AppError::new(400, codes::STORE_NOT_SUPPORTED, "")
}
