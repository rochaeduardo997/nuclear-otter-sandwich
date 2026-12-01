use std::sync::{Arc, Mutex};

use ::diesel::connection::SimpleConnection;
use ::diesel::prelude::*;
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};

pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

#[derive(::diesel::MultiConnection)]
pub enum AnyConnection {
    Postgresql(::diesel::PgConnection),
    Sqlite(::diesel::SqliteConnection),
}

#[derive(Clone)]
pub struct DbPool {
    conn: Arc<Mutex<AnyConnection>>,
}

impl DbPool {
    pub async fn connect(database_url: &str) -> Result<Self, anyhow::Error> {
        let normalized = normalize_database_url(database_url)?;
        let mut conn = establish_connection(&normalized)?;

        if matches!(conn, AnyConnection::Sqlite(_)) {
            conn.batch_execute("PRAGMA foreign_keys = ON")?;
        }

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub async fn migrate(&self) -> Result<(), anyhow::Error> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| anyhow::anyhow!("database connection poisoned"))?;
        conn.run_pending_migrations(MIGRATIONS)
            .map_err(|err| anyhow::anyhow!("migration failed: {err}"))?;
        Ok(())
    }

    pub(crate) fn with_conn<T>(
        &self,
        f: impl FnOnce(&mut AnyConnection) -> Result<T, anyhow::Error>,
    ) -> Result<T, anyhow::Error> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| anyhow::anyhow!("database connection poisoned"))?;
        f(&mut conn)
    }
}

fn normalize_database_url(database_url: &str) -> Result<String, anyhow::Error> {
    if database_url == "sqlite::memory:" || database_url == ":memory:" {
        return Ok(":memory:".to_string());
    }

    if let Some(rest) = database_url.strip_prefix("sqlite://") {
        if rest.is_empty() {
            return Err(anyhow::anyhow!(
                "invalid sqlite DATABASE_URL: {database_url}"
            ));
        }
        return Ok(rest.to_string());
    }

    if database_url.starts_with("postgres://") || database_url.starts_with("postgresql://") {
        return Ok(database_url.to_string());
    }

    Err(anyhow::anyhow!(
        "unsupported DATABASE_URL scheme (expected sqlite: or postgres://): {database_url}"
    ))
}

fn establish_connection(database_url: &str) -> Result<AnyConnection, anyhow::Error> {
    if database_url.starts_with("postgres://") || database_url.starts_with("postgresql://") {
        let conn = ::diesel::PgConnection::establish(database_url)?;
        Ok(AnyConnection::Postgresql(conn))
    } else {
        let conn = ::diesel::SqliteConnection::establish(database_url)?;
        Ok(AnyConnection::Sqlite(conn))
    }
}
