CREATE TABLE chess.live_matches (
    game_id uuid PRIMARY KEY REFERENCES chess.matches(id),
    reservation jsonb NOT NULL CHECK (jsonb_typeof(reservation) = 'object'),
    projection jsonb NOT NULL CHECK (jsonb_typeof(projection) = 'object'),
    due_ms bigint CHECK (due_ms >= 0),
    last_seq bigint NOT NULL DEFAULT 0 CHECK (last_seq BETWEEN 0 AND 9007199254740991)
);

CREATE INDEX live_deadlines ON chess.live_matches (due_ms) WHERE due_ms IS NOT NULL;

CREATE TABLE chess.service_epoch (
    singleton boolean PRIMARY KEY CHECK (singleton),
    epoch uuid
);
INSERT INTO chess.service_epoch (singleton) VALUES (true);

CREATE TABLE chess.move_inputs (
    game_id uuid NOT NULL,
    seq bigint NOT NULL,
    input jsonb NOT NULL CHECK (jsonb_typeof(input) = 'object'),
    PRIMARY KEY (game_id, seq),
    FOREIGN KEY (game_id, seq) REFERENCES chess.game_events(game_id, seq)
);

CREATE TABLE chess.rating_corrections (
    id uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES chess.accounts(id),
    game_id uuid NOT NULL,
    rating_revision bigint NOT NULL CHECK (rating_revision BETWEEN 1 AND 9007199254740991),
    rating_before integer NOT NULL CHECK (rating_before BETWEEN 100 AND 4000),
    rating_after integer NOT NULL CHECK (rating_after BETWEEN 100 AND 4000),
    reason text NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 512),
    operator_role name NOT NULL DEFAULT session_user,
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (game_id, account_id) REFERENCES chess.rating_events(game_id, account_id),
    UNIQUE (account_id, rating_revision)
);

CREATE TABLE chess.match_incidents (
    game_id uuid PRIMARY KEY REFERENCES chess.live_matches(game_id),
    reason text NOT NULL CHECK (reason IN ('clock_continuity_lost', 'reservation_expired')),
    created_at timestamptz NOT NULL DEFAULT now()
);
