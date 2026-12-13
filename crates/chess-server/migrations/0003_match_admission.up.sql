CREATE TABLE chess.queue_tickets (
    principal uuid PRIMARY KEY,
    guest boolean NOT NULL,
    generation uuid NOT NULL UNIQUE,
    settings text NOT NULL CHECK (octet_length(settings) <= 512),
    joined_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires_at timestamptz NOT NULL,
    game_id uuid REFERENCES chess.matches(id),
    CHECK (expires_at > joined_at)
);
CREATE INDEX queue_ticket_expiry ON chess.queue_tickets (expires_at);

CREATE TABLE chess.friend_invites (
    token_hash bytea PRIMARY KEY CHECK (octet_length(token_hash) = 32),
    host uuid NOT NULL UNIQUE,
    guest boolean NOT NULL,
    settings text NOT NULL CHECK (octet_length(settings) <= 512),
    expires_at timestamptz NOT NULL
);
CREATE INDEX friend_invite_expiry ON chess.friend_invites (expires_at);

CREATE TABLE chess.match_guests (
    game_id uuid NOT NULL REFERENCES chess.matches(id),
    guest_id uuid NOT NULL,
    PRIMARY KEY (game_id, guest_id)
);
CREATE INDEX match_guest_lookup ON chess.match_guests (guest_id, game_id);
CREATE INDEX match_account_lookup ON chess.match_accounts (account_id, game_id);

CREATE TABLE chess.match_admission_policy (
    singleton boolean PRIMARY KEY CHECK (singleton),
    human_pair_limit integer NOT NULL CHECK (human_pair_limit BETWEEN 1 AND 1000),
    bot_anchor_limit integer NOT NULL CHECK (bot_anchor_limit BETWEEN 1 AND 1000)
);
INSERT INTO chess.match_admission_policy VALUES (true, 5, 10);

CREATE TABLE chess.play_restrictions (
    account_id uuid PRIMARY KEY REFERENCES chess.accounts(id),
    ends_at timestamptz NOT NULL
);

CREATE TABLE chess.match_fairness_flags (
    game_id uuid PRIMARY KEY REFERENCES chess.live_matches(game_id),
    account_id uuid NOT NULL REFERENCES chess.accounts(id),
    reason text NOT NULL CHECK (reason = 'early_resign'),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX match_fairness_recent ON chess.match_fairness_flags (account_id, created_at);

ALTER TABLE chess.live_matches ADD COLUMN ready_until timestamptz;
CREATE INDEX match_ready_expiry ON chess.live_matches (ready_until)
    WHERE ready_until IS NOT NULL;
