#[path = "support/task14.rs"]
mod suite;

#[test]
fn fsrs6_again_hard_good_easy_reference_vectors() {
    assert_eq!(suite::reference_vectors().len(), 448);
}

#[test]
fn wrong_moves_hints_equivalents_explicit_grades_and_concurrent_attempts() {
    suite::attempts_and_idempotency();
}

#[test]
fn replay_permutation_clock_rollback_future_and_correction_migration() {
    suite::history_and_migration();
}

#[test]
fn bounded_queues_preserve_overdue_counts_at_utc_boundaries() {
    suite::queue_boundaries();
    assert_eq!(suite::benchmark(), (10_000, 5_000, 50));
}

#[test]
fn ids_use_system_entropy() {
    suite::id_entropy();
}

#[test]
fn finite_cache_intervals_and_rebuild_hold_across_seeded_histories() {
    suite::replay_properties();
}
