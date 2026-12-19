use super::*;

#[test]
fn acceptance_reads_only_a_bounded_plain_file_without_waiting_for_a_writer() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("accepted.json");
    let uid = nix::unistd::getuid().as_raw();
    let pairing = Pairing {
        ticket: "a".repeat(backstage_core::files::TOKEN_BYTES * 2),
        controller_uid: 7002,
        controller_name: "requester".into(),
        helper_uid: uid,
        helper_name: "helper".into(),
        helper_identity: Identity {
            uid,
            name: "helper".into(),
            generated_uid: "6DB4B7AF-BE3C-486C-BD46-1B4558946919".into(),
        },
    };
    let bytes = serde_json::to_vec(&pairing).unwrap();
    fs::write(&path, &bytes).unwrap();
    assert!(accepted_at(&path, &pairing));

    let link = dir.path().join("link.json");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    assert!(!accepted_at(&link, &pairing));
    fs::write(&path, [bytes, vec![b' '; 64 * 1024]].concat()).unwrap();
    assert!(!accepted_at(&path, &pairing));

    fs::remove_file(&path).unwrap();
    nix::unistd::mkfifo(&path, nix::sys::stat::Mode::S_IRUSR).unwrap();
    assert!(!accepted_at(&path, &pairing));
}
