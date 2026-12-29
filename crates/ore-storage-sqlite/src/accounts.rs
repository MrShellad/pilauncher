//! SQLite implementation of [`AccountRepository`].

use async_trait::async_trait;
use ore_domain::{AccountSummary, OreError, OreResult};
use ore_ports::AccountRepository;
use sqlx::Row;
use uuid::Uuid;

use crate::SqliteDatabase;
use crate::convert::{db_err, parse_dt, parse_provider, parse_uuid};

fn row_to_account(row: &sqlx::sqlite::SqliteRow) -> OreResult<AccountSummary> {
    Ok(AccountSummary {
        id: parse_uuid("accounts.id", row.get::<&str, _>("id"))?,
        provider: parse_provider(row.get::<&str, _>("provider"))?,
        mc_uuid: parse_uuid("accounts.mc_uuid", row.get::<&str, _>("mc_uuid"))?,
        username: row.get::<String, _>("username"),
        avatar_url: row.get::<Option<String>, _>("avatar_url"),
        is_active: row.get::<i64, _>("is_active") != 0,
        token_expires_at: parse_dt(
            "accounts.token_expires_at",
            row.get::<&str, _>("token_expires_at"),
        )?,
        created_at: parse_dt("accounts.created_at", row.get::<&str, _>("created_at"))?,
        updated_at: parse_dt("accounts.updated_at", row.get::<&str, _>("updated_at"))?,
    })
}

#[async_trait]
impl AccountRepository for SqliteDatabase {
    async fn list(&self) -> OreResult<Vec<AccountSummary>> {
        let rows = sqlx::query(
            "SELECT id, provider, mc_uuid, username, avatar_url, is_active, token_expires_at, created_at, updated_at
             FROM accounts
             ORDER BY is_active DESC, updated_at DESC",
        )
        .fetch_all(self.pool())
        .await
        .map_err(|err| db_err("accounts.list", err))?;

        rows.iter().map(row_to_account).collect()
    }

    async fn get(&self, id: Uuid) -> OreResult<Option<AccountSummary>> {
        let row = sqlx::query(
            "SELECT id, provider, mc_uuid, username, avatar_url, is_active, token_expires_at, created_at, updated_at
             FROM accounts WHERE id = ?1",
        )
        .bind(id.to_string())
        .fetch_optional(self.pool())
        .await
        .map_err(|err| db_err("accounts.get", err))?;

        row.as_ref().map(row_to_account).transpose()
    }

    async fn get_active(&self) -> OreResult<Option<AccountSummary>> {
        let row = sqlx::query(
            "SELECT id, provider, mc_uuid, username, avatar_url, is_active, token_expires_at, created_at, updated_at
             FROM accounts WHERE is_active = 1 LIMIT 1",
        )
        .fetch_optional(self.pool())
        .await
        .map_err(|err| db_err("accounts.get_active", err))?;

        row.as_ref().map(row_to_account).transpose()
    }

    async fn upsert(&self, account: &AccountSummary) -> OreResult<()> {
        let mut tx = self
            .pool()
            .begin()
            .await
            .map_err(|err| db_err("accounts.upsert.begin", err))?;

        if account.is_active {
            sqlx::query("UPDATE accounts SET is_active = 0 WHERE is_active = 1")
                .execute(&mut *tx)
                .await
                .map_err(|err| db_err("accounts.upsert.clear_active", err))?;
        }

        sqlx::query(
            "INSERT INTO accounts (id, provider, mc_uuid, username, avatar_url, is_active, token_expires_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
               username = excluded.username,
               avatar_url = excluded.avatar_url,
               is_active = excluded.is_active,
               token_expires_at = excluded.token_expires_at,
               updated_at = excluded.updated_at",
        )
        .bind(account.id.to_string())
        .bind(account.provider.as_str())
        .bind(account.mc_uuid.to_string())
        .bind(&account.username)
        .bind(&account.avatar_url)
        .bind(i64::from(account.is_active))
        .bind(account.token_expires_at.to_rfc3339())
        .bind(account.created_at.to_rfc3339())
        .bind(account.updated_at.to_rfc3339())
        .execute(&mut *tx)
        .await
        .map_err(|err| db_err("accounts.upsert", err))?;

        tx.commit()
            .await
            .map_err(|err| db_err("accounts.upsert.commit", err))?;
        Ok(())
    }

    async fn set_active(&self, id: Uuid) -> OreResult<()> {
        let mut tx = self
            .pool()
            .begin()
            .await
            .map_err(|err| db_err("accounts.set_active.begin", err))?;

        sqlx::query("UPDATE accounts SET is_active = 0 WHERE is_active = 1")
            .execute(&mut *tx)
            .await
            .map_err(|err| db_err("accounts.set_active.clear", err))?;

        let result = sqlx::query("UPDATE accounts SET is_active = 1 WHERE id = ?1")
            .bind(id.to_string())
            .execute(&mut *tx)
            .await
            .map_err(|err| db_err("accounts.set_active.mark", err))?;

        if result.rows_affected() == 0 {
            return Err(OreError::NotFound {
                entity: "account",
                id: id.to_string(),
            });
        }

        tx.commit()
            .await
            .map_err(|err| db_err("accounts.set_active.commit", err))?;
        Ok(())
    }

    async fn delete(&self, id: Uuid) -> OreResult<bool> {
        let result = sqlx::query("DELETE FROM accounts WHERE id = ?1")
            .bind(id.to_string())
            .execute(self.pool())
            .await
            .map_err(|err| db_err("accounts.delete", err))?;
        Ok(result.rows_affected() > 0)
    }
}
