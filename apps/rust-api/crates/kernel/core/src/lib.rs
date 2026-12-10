//! `oxb_kernel_core`: the vocabulary every crate shares (ENG-580, ENG-585, ENG-596, ENG-598).
//!
//! - [`error`] / [`problem`]: [`AppError`] and the `application/problem+json` body ([`Problem`]),
//!   with no HTTP framework dependency (`kernel/http` maps it to a response).
//! - [`codes`]: the error code strings mirrored from `packages/core` `ErrorCode`.
//! - [`ids`]: UUID v7 row ids.
//! - [`paging`]: cursor (keyset) pages, `first` / `after` in, `{ data, pageInfo }` out.
//! - [`clock`]: the [`Clock`] trait with system and fixed clocks.
//! - [`validate`]: input checks a schema cannot express.
//! - [`enums`]: the enums mirrored from `packages/core`.
//! - [`span`]: the request and job spans of OBS-1.

#![deny(missing_docs)]
pub mod clock;
pub mod codes;
pub mod enums;
pub mod error;
pub mod ids;
pub mod paging;
pub mod problem;
pub mod signing;
pub mod span;
pub mod validate;

pub use clock::{Clock, FixedClock, SystemClock, day_start};
pub use error::{AppError, FieldError};
pub use paging::{Page, PageInfo, PageInput};
pub use problem::Problem;
