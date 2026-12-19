//! The Wordle scoreboard, stored in SQLite.

use anyhow::Result;
use sqlx::SqlitePool;

use crate::fun::WordleResult;

/// Opens (creating if needed) the database and applies any new migrations
/// from the `migrations/` folder, which are compiled into the binary.
pub async fn connect(url: &str) -> Result<SqlitePool> {
    let pool = SqlitePool::connect(url).await?;
    sqlx::migrate!().run(&pool).await?;
    Ok(pool)
}

/// Records a result. Returns `false` if this user already posted this puzzle.
pub async fn record_wordle(
    pool: &SqlitePool,
    user_id: u64,
    username: &str,
    result: &WordleResult,
) -> Result<bool> {
    let inserted = sqlx::query(
        "INSERT INTO wordle_results (user_id, username, puzzle, guesses, points)
         VALUES (?, ?, ?, ?, ?)
         ON CONFLICT (user_id, puzzle) DO NOTHING",
    )
    // SQLite integers are signed 64-bit; Discord IDs fit in 63 bits.
    .bind(user_id.cast_signed())
    .bind(username)
    .bind(result.puzzle)
    .bind(result.guesses)
    .bind(result.points())
    .execute(pool)
    .await?
    .rows_affected();
    Ok(inserted == 1)
}

#[derive(Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Standing {
    pub username: String,
    pub points: i64,
    pub played: i64,
}

/// Total points per player, best first.
pub async fn leaderboard(pool: &SqlitePool) -> Result<Vec<Standing>> {
    let rows = sqlx::query_as(
        "SELECT
             -- the name from the player's most recent post
             (SELECT username FROM wordle_results r2
              WHERE r2.user_id = r.user_id
              ORDER BY posted_at DESC, puzzle DESC LIMIT 1) AS username,
             SUM(points) AS points,
             COUNT(*) AS played
         FROM wordle_results r
         GROUP BY user_id
         ORDER BY points DESC, played ASC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn clear(pool: &SqlitePool) -> Result<u64> {
    Ok(sqlx::query("DELETE FROM wordle_results")
        .execute(pool)
        .await?
        .rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(puzzle: i64, guesses: Option<u8>) -> WordleResult {
        WordleResult { puzzle, guesses }
    }

    #[tokio::test]
    async fn scoreboard_round_trip() -> Result<()> {
        let pool = connect("sqlite::memory:").await?;

        assert!(record_wordle(&pool, 1, "alice", &result(100, Some(3))).await?);
        // Same puzzle again: ignored.
        assert!(!record_wordle(&pool, 1, "alice", &result(100, Some(1))).await?);
        assert!(record_wordle(&pool, 1, "alice2", &result(101, None)).await?);
        assert!(record_wordle(&pool, 2, "bob", &result(100, Some(2))).await?);

        let board = leaderboard(&pool).await?;
        let s = |username: &str, points, played| Standing {
            username: username.into(),
            points,
            played,
        };
        assert_eq!(board, vec![s("bob", 5, 1), s("alice2", 4, 2)]);

        assert_eq!(clear(&pool).await?, 3);
        assert!(leaderboard(&pool).await?.is_empty());
        Ok(())
    }
}
