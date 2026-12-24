use super::RunTask;

#[test]
fn every_task_is_found_by_its_own_key() {
    for task in RunTask::all() {
        assert_eq!(RunTask::from_key(task.key()), Some(task));
    }

    assert_eq!(RunTask::from_key("rm-rf"), None);
}

#[test]
fn the_tasks_come_in_the_order_of_the_list() {
    let keys: Vec<&str> = RunTask::all().map(RunTask::key).collect();

    assert_eq!(
        keys,
        [
            "upgrade-system",
            "remove-orphans",
            "clean-package-cache",
            "refresh-keyring",
            "remove-database-lock",
            "aur-upgrade",
            "rank-mirrors",
            "chroot",
            "health-check",
            "health-fix",
            "remote-fix",
            "remote-keyring",
            "remote-full-fix",
            "remote-reset-audio",
            "remote-reset-snapper",
            "remote-reinstall",
        ]
    );
}
