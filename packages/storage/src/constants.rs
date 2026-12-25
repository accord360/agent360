pub(crate) const BUSY_TIMEOUT_SECONDS: u64 = 5;
pub(crate) const SQLITE_MIGRATION: &str = include_str!("../migrations/sqlite.sql");
pub(crate) const POSTGRES_MIGRATION: &str = concat!(
    include_str!("../migrations/postgres.sql"),
    "
BEGIN; SELECT pg_advisory_xact_lock(360,3);
",
    include_str!("../migrations/catalog.sql"),
    include_str!("../migrations/source_reviews.sql"),
    "
COMMIT;"
);
