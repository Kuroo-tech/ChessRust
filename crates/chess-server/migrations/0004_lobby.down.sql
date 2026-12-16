DO $$ BEGIN
    IF EXISTS (SELECT FROM chess.seats) OR EXISTS (SELECT FROM chess.tickets) THEN
        RAISE EXCEPTION 'preserve admission history, restore the pre-upgrade backup instead';
    END IF;
END $$;
DROP VIEW chess.repeated_resignations;
DROP INDEX chess.ranked_pair;
DROP VIEW chess.valid_tickets;
DROP TABLE chess.seats, chess.tickets;
