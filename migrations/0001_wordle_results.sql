-- One row per player per Wordle puzzle, so re-posting a result can't
-- score twice.
CREATE TABLE wordle_results (
    user_id   INTEGER NOT NULL,
    username  TEXT    NOT NULL,
    puzzle    INTEGER NOT NULL,
    -- 1-6, or NULL for a failed puzzle (X/6)
    guesses   INTEGER,
    points    INTEGER NOT NULL,
    posted_at TEXT    NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, puzzle)
);
