DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM chess.live_matches) THEN
        RAISE EXCEPTION 'live match history requires backup and manual rollback';
    END IF;
END
$$;
DROP TABLE chess.match_incidents;
DROP TABLE chess.rating_corrections;
DROP TABLE chess.move_inputs;
DROP TABLE chess.service_epoch;
DROP TABLE chess.live_matches;
