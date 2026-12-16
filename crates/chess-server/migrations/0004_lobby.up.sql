CREATE TABLE chess.tickets (
    principal uuid PRIMARY KEY,
    generation uuid UNIQUE NOT NULL,
    owner_hash bytea NOT NULL REFERENCES chess.sessions(token_hash) ON DELETE CASCADE,
    invite bytea UNIQUE CHECK (octet_length(invite)=32),
    variant text NOT NULL CHECK (variant IN ('Standard','Chess960')),
    preset text NOT NULL,
    ranked boolean NOT NULL,
    rating integer CHECK (rating BETWEEN 100 AND 4000),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires_at timestamptz NOT NULL,
    CHECK (ranked = (rating IS NOT NULL))
);
CREATE VIEW chess.valid_tickets AS SELECT t.* FROM chess.tickets t
JOIN chess.sessions s ON s.token_hash=t.owner_hash
WHERE LEAST(s.expires_at,t.expires_at)>clock_timestamp();
CREATE INDEX public_queue ON chess.tickets (variant,preset,ranked,created_at) WHERE invite IS NULL;
CREATE INDEX ticket_owner ON chess.tickets (owner_hash);

CREATE TABLE chess.seats (
    principal uuid NOT NULL,
    game_id uuid NOT NULL REFERENCES chess.matches(id),
    white boolean NOT NULL,
    active boolean NOT NULL DEFAULT true,
    PRIMARY KEY (principal, game_id),
    UNIQUE (game_id, white)
);
CREATE UNIQUE INDEX one_game ON chess.seats(principal) WHERE active;
CREATE INDEX ranked_pair ON chess.match_accounts(account_id,game_id);

-- Restricted operator review signal only. No automatic sanction or score modifier.
CREATE VIEW chess.repeated_resignations AS
SELECT w.principal AS first_player,b.principal AS second_player,count(*) AS short_resignations
FROM chess.seats w JOIN chess.seats b USING(game_id)
JOIN chess.matches m ON m.id=w.game_id JOIN chess.live_matches l ON l.game_id=m.id
WHERE w.principal<b.principal AND m.mode IN ('public_ranked','friend_ranked')
AND m.created_at>now()-interval '24 hours' AND m.closed_at<m.created_at+interval '90 seconds'
AND l.projection->'terminal'->>'termination'='resignation'
GROUP BY w.principal,b.principal HAVING count(*)>=2;
