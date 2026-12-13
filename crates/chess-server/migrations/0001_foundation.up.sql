CREATE SCHEMA chess;
REVOKE ALL ON SCHEMA chess FROM PUBLIC;

CREATE TABLE chess.accounts (
    id uuid PRIMARY KEY,
    handle text COLLATE "C" UNIQUE,
    password_hash text,
    recovery_hash bytea,
    rating integer NOT NULL DEFAULT 1200 CHECK (rating BETWEEN 100 AND 4000),
    rated_games bigint NOT NULL DEFAULT 0 CHECK (rated_games BETWEEN 0 AND 9007199254740991),
    rating_revision bigint NOT NULL DEFAULT 0 CHECK (rating_revision BETWEEN rated_games AND 9007199254740991),
    created_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz,
    CHECK (handle IS NULL OR handle ~ '^[a-z0-9_]{3,24}$'),
    CHECK (recovery_hash IS NULL OR octet_length(recovery_hash) = 32),
    CHECK ((deleted_at IS NULL AND handle IS NOT NULL AND password_hash IS NOT NULL AND recovery_hash IS NOT NULL)
        OR (deleted_at IS NOT NULL AND handle IS NULL AND password_hash IS NULL AND recovery_hash IS NULL))
);

CREATE TABLE chess.sessions (
    token_hash bytea PRIMARY KEY CHECK (octet_length(token_hash) = 32),
    csrf_hash bytea CHECK (octet_length(csrf_hash) = 32),
    account_id uuid REFERENCES chess.accounts(id),
    guest_id uuid,
    expires_at timestamptz NOT NULL,
    CHECK ((account_id IS NULL) <> (guest_id IS NULL))
);
CREATE INDEX sessions_account ON chess.sessions(account_id);
CREATE INDEX sessions_expiry ON chess.sessions(expires_at);

CREATE TABLE chess.matches (
    id uuid PRIMARY KEY,
    mode text NOT NULL CHECK (mode IN ('casual', 'ai_ranked', 'public_ranked', 'friend_ranked', 'friend_correspondence_ranked')),
    revision bigint NOT NULL DEFAULT 0 CHECK (revision BETWEEN 0 AND 9007199254740991),
    created_at timestamptz NOT NULL DEFAULT now(),
    closed_at timestamptz
);
CREATE TABLE chess.match_accounts (
    game_id uuid NOT NULL REFERENCES chess.matches(id),
    account_id uuid NOT NULL REFERENCES chess.accounts(id),
    PRIMARY KEY (game_id, account_id)
);
CREATE TABLE chess.active_ranked_locks (
    account_id uuid PRIMARY KEY,
    game_id uuid NOT NULL,
    FOREIGN KEY (game_id, account_id) REFERENCES chess.match_accounts(game_id, account_id)
);
CREATE TABLE chess.game_events (
    game_id uuid NOT NULL REFERENCES chess.matches(id),
    seq bigint NOT NULL CHECK (seq BETWEEN 1 AND 9007199254740991),
    revision bigint NOT NULL CHECK (revision BETWEEN 0 AND 9007199254740991),
    event jsonb NOT NULL CHECK (jsonb_typeof(event) = 'object' AND octet_length(event::text) <= 1048576),
    PRIMARY KEY (game_id, seq)
);
CREATE TABLE chess.command_receipts (
    game_id uuid NOT NULL REFERENCES chess.matches(id),
    command_id text NOT NULL CHECK (char_length(command_id) BETWEEN 1 AND 128),
    seq bigint NOT NULL,
    request_hash bytea NOT NULL CHECK (octet_length(request_hash) = 32),
    PRIMARY KEY (game_id, command_id),
    FOREIGN KEY (game_id, seq) REFERENCES chess.game_events(game_id, seq)
);
CREATE TABLE chess.rating_events (
    game_id uuid NOT NULL,
    account_id uuid NOT NULL,
    rating_revision bigint NOT NULL CHECK (rating_revision BETWEEN 1 AND 9007199254740991),
    event jsonb NOT NULL CHECK (jsonb_typeof(event) = 'object' AND octet_length(event::text) <= 65536),
    PRIMARY KEY (game_id, account_id),
    UNIQUE (account_id, rating_revision),
    FOREIGN KEY (game_id, account_id) REFERENCES chess.match_accounts(game_id, account_id)
);
CREATE TABLE chess.final_receipts (
    game_id uuid PRIMARY KEY REFERENCES chess.matches(id),
    receipt text NOT NULL CHECK (octet_length(receipt) BETWEEN 2 AND 1048576 AND jsonb_typeof(receipt::jsonb) = 'object')
);
CREATE TABLE chess.snapshot_pages (
    game_id uuid NOT NULL REFERENCES chess.matches(id),
    from_ply bigint NOT NULL CHECK (from_ply BETWEEN 0 AND 9007199254740991),
    snapshot text NOT NULL CHECK (octet_length(snapshot) BETWEEN 2 AND 1048576 AND jsonb_typeof(snapshot::jsonb) = 'object'),
    PRIMARY KEY (game_id, from_ply)
);
