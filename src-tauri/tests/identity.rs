#[cfg(target_os = "windows")]
#[test]
fn unpackaged_process_has_no_bench_identity() {
    assert!(!rmusic::has_identity_bench_package());
}
