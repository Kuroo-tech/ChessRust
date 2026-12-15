-- Stop v1 writers and drain reservations before upgrading. Never reinterpret an active snapshot.
DO $$ BEGIN
    IF EXISTS (SELECT FROM chess.active_ranked_locks) THEN
        RAISE EXCEPTION 'drain ranked reservations before the pool migration';
    END IF;
END $$;

CREATE TABLE chess.pool_ratings (
    account_id uuid REFERENCES chess.accounts(id),
    pool text CHECK (pool IN ('bullet','blitz','rapid','daily','chess960')),
    initial integer NOT NULL DEFAULT 1200 CHECK (initial = 1200),
    rating integer NOT NULL DEFAULT 1200 CHECK (rating BETWEEN 100 AND 4000),
    peak integer NOT NULL DEFAULT 1200 CHECK (peak BETWEEN rating AND 4000),
    rated_games bigint NOT NULL DEFAULT 0 CHECK (rated_games >= 0),
    rating_revision bigint NOT NULL DEFAULT 0 CHECK (rating_revision BETWEEN rated_games AND 9007199254740991),
    wins bigint NOT NULL DEFAULT 0 CHECK (wins >= 0),
    draws bigint NOT NULL DEFAULT 0 CHECK (draws >= 0),
    losses bigint NOT NULL DEFAULT 0 CHECK (losses >= 0),
    CHECK (wins + draws + losses = rated_games),
    PRIMARY KEY (account_id, pool)
);

ALTER TABLE chess.rating_events
    DROP CONSTRAINT rating_events_account_id_rating_revision_key,
    ADD COLUMN pool text,
    ADD FOREIGN KEY (account_id, pool) REFERENCES chess.pool_ratings,
    ADD UNIQUE NULLS NOT DISTINCT (account_id, pool, rating_revision);


ALTER TABLE chess.rating_corrections
    DROP CONSTRAINT rating_corrections_account_id_rating_revision_key,
    ADD COLUMN pool text,
    ADD FOREIGN KEY (account_id, pool) REFERENCES chess.pool_ratings,
    ADD UNIQUE NULLS NOT DISTINCT (account_id, pool, rating_revision);
ALTER TABLE chess.rating_events ADD UNIQUE (game_id, account_id, pool);
ALTER TABLE chess.rating_corrections ADD FOREIGN KEY (game_id, account_id, pool)
    REFERENCES chess.rating_events(game_id, account_id, pool);

-- PostgreSQL row locking requires UPDATE on a column. Only permit a constant guard.
ALTER TABLE chess.accounts ADD COLUMN reservation_guard boolean NOT NULL DEFAULT false CHECK (NOT reservation_guard);
