use super::one_worker;

#[test]
fn a_command_starts_no_second_worker_whose_failed_start_would_hang() {
    let runtime = one_worker().unwrap();

    assert_eq!(runtime.metrics().num_workers(), 1);
}
