//! [`DbError`]: the database failures a caller may branch on, and the constraint mapping.

use sqlx::error::ErrorKind;

/// The kind of constraint a write violated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstraintKind {
    /// Unique index or primary key.
    Unique,
    /// Foreign key (inside one module only, ENG-129).
    ForeignKey,
    /// `CHECK` constraint.
    Check,
}

/// A database failure. Repositories return it; the use case turns it into its `AppError` at the
/// `app` boundary (ENG-585), by constraint name with [`map_constraint`] or with `From<DbError>`
/// for everything else (500 `INTERNAL`).
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    /// A write violated a named constraint.
    #[error("{kind:?} constraint {constraint} violated")]
    Constraint {
        /// Which kind of constraint.
        kind: ConstraintKind,
        /// The constraint (or index) name as Postgres reports it.
        constraint: String,
        /// The driver error.
        #[source]
        source: sqlx::Error,
    },
    /// Any other failure (connection, timeout, decode, a bug in the query).
    #[error("database error")]
    Other(#[source] sqlx::Error),
}

impl DbError {
    /// Classifies a driver error: a unique, foreign key or check violation with a constraint name
    /// becomes [`DbError::Constraint`], everything else [`DbError::Other`].
    pub fn from_sqlx(err: sqlx::Error) -> Self {
        let classified = match &err {
            sqlx::Error::Database(db) => {
                let kind = match db.kind() {
                    ErrorKind::UniqueViolation => Some(ConstraintKind::Unique),
                    ErrorKind::ForeignKeyViolation => Some(ConstraintKind::ForeignKey),
                    ErrorKind::CheckViolation => Some(ConstraintKind::Check),
                    _ => None,
                };
                kind.zip(db.constraint().map(str::to_owned))
            }
            _ => None,
        };
        match classified {
            Some((kind, constraint)) => DbError::Constraint {
                kind,
                constraint,
                source: err,
            },
            None => DbError::Other(err),
        }
    }

    /// The violated constraint's name, when this is a constraint violation.
    pub fn constraint(&self) -> Option<&str> {
        match self {
            DbError::Constraint { constraint, .. } => Some(constraint),
            DbError::Other(_) => None,
        }
    }

    /// The violated constraint's kind, when this is a constraint violation.
    pub fn constraint_kind(&self) -> Option<ConstraintKind> {
        match self {
            DbError::Constraint { kind, .. } => Some(*kind),
            DbError::Other(_) => None,
        }
    }
}

impl From<sqlx::Error> for DbError {
    fn from(err: sqlx::Error) -> Self {
        DbError::from_sqlx(err)
    }
}

/// Any database failure that no constraint rule claimed is a 500 `INTERNAL` whose cause is logged,
/// never returned (ENG-585).
impl From<DbError> for oxb_kernel_core::AppError {
    fn from(err: DbError) -> Self {
        oxb_kernel_core::AppError::internal(err)
    }
}

/// Whether `err`, or a failure in its source chain, is a lost race a caller may repeat once:
/// a serialization failure (`40001`), a deadlock (`40P01`) or a unique violation, which a
/// transaction under `REPEATABLE READ` gets when a concurrent insert of the same row commits
/// after its snapshot.
pub fn is_lost_race(err: &(dyn std::error::Error + 'static)) -> bool {
    let mut next = Some(err);
    while let Some(e) = next {
        if let Some(sqlx::Error::Database(db)) = e.downcast_ref::<sqlx::Error>() {
            return matches!(db.code().as_deref(), Some("40001" | "40P01" | "23505"));
        }
        if let Some(DbError::Constraint { kind, .. }) = e.downcast_ref::<DbError>() {
            return *kind == ConstraintKind::Unique;
        }
        next = e.source();
    }
    false
}

/// One line of a [`map_constraint`] table: a constraint name and the error it means.
pub type ConstraintRule<E> = (&'static str, fn() -> E);

/// Turns a constraint violation into the caller's error by constraint name; any other failure
/// (or an unlisted constraint) goes through `E: From<DbError>`.
///
/// ```no_run
/// # use oxb_kernel_db::{DbError, map_constraint};
/// # #[derive(Debug, PartialEq)] enum AppError { EmailTaken, Internal }
/// # impl From<DbError> for AppError { fn from(_: DbError) -> Self { AppError::Internal } }
/// fn email_taken() -> AppError { AppError::EmailTaken }
///
/// fn on_insert_error(err: DbError) -> AppError {
///     map_constraint(err, &[("users_email_key", email_taken)])
/// }
/// ```
pub fn map_constraint<E>(err: DbError, map: &[ConstraintRule<E>]) -> E
where
    E: From<DbError>,
{
    if let Some(name) = err.constraint()
        && let Some((_, build)) = map.iter().find(|(c, _)| *c == name)
    {
        return build();
    }
    E::from(err)
}
