//! Serialize per-user render admission without making Redis authoritative.
use super::sql::{Db, Dialect};
use crate::core::error::ReportError;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};

type Locks = Mutex<HashMap<String, Weak<AsyncMutex<()>>>>;
static LOCKS: OnceLock<Locks> = OnceLock::new();

pub struct UserRenderLock {
    _local: OwnedMutexGuard<()>,
    _transaction: Option<sqlx::Transaction<'static, sqlx::Any>>,
}

pub async fn acquire(db: &Db, owner: &str) -> Result<UserRenderLock, ReportError> {
    let lock = {
        let mut locks = LOCKS
            .get_or_init(Default::default)
            .lock()
            .map_err(|_| ReportError::Internal("Render admission lock unavailable".into()))?;
        locks.retain(|_, lock| lock.strong_count() > 0);
        let lock = locks
            .get(owner)
            .and_then(Weak::upgrade)
            .unwrap_or_else(|| Arc::new(AsyncMutex::new(())));
        locks.insert(owner.to_owned(), Arc::downgrade(&lock));
        lock
    };
    let local = lock.lock_owned().await;
    let transaction = if db.dialect == Dialect::Postgres {
        let mut transaction = db.pool.begin().await?;
        let hash = Sha256::digest(format!("reports:user-render:{owner}").as_bytes());
        let key = i64::from_be_bytes(hash[..8].try_into().expect("eight hash bytes"));
        sqlx::query("SELECT 1 FROM pg_advisory_xact_lock($1)")
            .bind(key)
            .execute(&mut *transaction)
            .await?;
        Some(transaction)
    } else {
        None
    };
    Ok(UserRenderLock {
        _local: local,
        _transaction: transaction,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn postgres_admission_lock_is_visible_to_an_independent_transaction() {
        let Ok(url) = std::env::var("REPORTS_RENDER_LOCK_TEST_DATABASE_URL") else {
            return;
        };
        let parsed = url::Url::parse(&url).unwrap();
        assert!(
            parsed.path().ends_with("_test")
                && matches!(parsed.host_str(), Some("127.0.0.1" | "localhost"))
        );
        let db = Db::connect(&url).unwrap();
        let user = "00000000-0000-4000-8000-000000000073";
        let held = acquire(&db, user).await.unwrap();
        let digest = Sha256::digest(format!("reports:user-render:{user}").as_bytes());
        let key = i64::from_be_bytes(digest[..8].try_into().unwrap());
        let mut other = db.pool.begin().await.unwrap();
        let acquired: i64 = sqlx::query_scalar(
            "SELECT CAST(CASE WHEN pg_try_advisory_xact_lock($1) THEN 1 ELSE 0 END AS BIGINT)",
        )
        .bind(key)
        .fetch_one(&mut *other)
        .await
        .unwrap();
        assert!(
            acquired == 0,
            "another transaction must not enter active admission"
        );
        drop(held);
        let mut acquired = 0_i64;
        for _ in 0..50 {
            acquired = sqlx::query_scalar(
                "SELECT CAST(CASE WHEN pg_try_advisory_xact_lock($1) THEN 1 ELSE 0 END AS BIGINT)",
            )
            .bind(key)
            .fetch_one(&mut *other)
            .await
            .unwrap();
            if acquired == 1 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_eq!(acquired, 1, "lock must be released when admission exits");
        other.rollback().await.unwrap();
    }
}
