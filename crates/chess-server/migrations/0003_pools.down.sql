DO $$ BEGIN
    IF EXISTS (SELECT FROM chess.pool_ratings WHERE rating_revision > 0)
       OR EXISTS (SELECT FROM chess.active_ranked_locks) THEN
        RAISE EXCEPTION 'restore a verified backup instead of dropping pool history';
    END IF;
END $$;
ALTER TABLE chess.rating_corrections DROP COLUMN pool, ADD UNIQUE (account_id, rating_revision);
ALTER TABLE chess.rating_events DROP COLUMN pool, ADD UNIQUE (account_id, rating_revision);
DROP TABLE chess.pool_ratings;
ALTER TABLE chess.accounts DROP COLUMN reservation_guard;
