ALTER TABLE chess.live_matches DROP COLUMN ready_until;
DROP TABLE chess.match_fairness_flags;
DROP TABLE chess.play_restrictions;
DROP TABLE chess.match_admission_policy;
DROP INDEX chess.match_account_lookup;
DROP TABLE chess.match_guests;
DROP TABLE chess.friend_invites;
DROP TABLE chess.queue_tickets;
