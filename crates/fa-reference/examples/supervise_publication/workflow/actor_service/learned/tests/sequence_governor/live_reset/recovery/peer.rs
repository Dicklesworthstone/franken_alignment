//! A separately authenticated governor retains its original finite custody
//! while an anchored owner restores a newly captured continuation checkpoint.
use super::*;

#[test]
fn independent_governor_after_recovered_reset() {
    let Some(root) = std::env::var_os(CHILD_ROOT) else {
        return;
    };
    let root = PathBuf::from(root);
    let epoch = fs::read_to_string(root.join("expected-reset-epoch"))
        .unwrap()
        .parse::<u64>()
        .unwrap();
    let epoch_text = epoch.to_string();
    wait(&root.join("defer-ready"));
    let selected = live_governor::Settings::read(&root.join("governor.json")).unwrap();
    let scope = live_governor::protocol::scope_json(selected.scope);
    let mut socket = crate::test_directory::connect(&selected.socket);
    selected.supervisor.verify(&socket).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    socket
        .set_write_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    let request = format!(
        r#"{{"schema":"fa.policy-governor-request/1","scope":{scope},"verb":"get","query":"1"}}"#
    );
    socket
        .write_all(&u32::try_from(request.len()).unwrap().to_be_bytes())
        .unwrap();
    socket.write_all(request.as_bytes()).unwrap();
    socket.flush().unwrap();
    write_complete(
        &root.join("governor-queued"),
        b"independent authenticated frame sent",
    );
    wait(&root.join("check-deferred"));
    socket.set_nonblocking(true).unwrap();
    let mut byte = [0; 1];
    assert!(
        matches!(socket.read(&mut byte), Err(error)
        if error.kind() == std::io::ErrorKind::WouldBlock),
        "governor was serviced while the original reset predecessor was frozen"
    );
    write_complete(
        &root.join("governor-deferred"),
        b"no governor response during reset",
    );
    if root.join("stop-only").exists() {
        wait(&root.join("stop-complete"));
        return;
    }
    socket.set_nonblocking(false).unwrap();
    let mut header = [0; 4];
    socket.read_exact(&mut header).unwrap();
    let length = usize::try_from(u32::from_be_bytes(header)).unwrap();
    assert!(length > 0 && length <= live_governor::protocol::MAX_RESPONSE_BYTES);
    let mut response = vec![0; length];
    socket.read_exact(&mut response).unwrap();
    let response = json(&response);
    let resumed = known(&response, "inspect");
    assert_eq!(
        field(resumed, "authority_epoch").as_str(),
        Some(epoch_text.as_str())
    );
    assert_eq!(field(resumed, "policy_generation").as_str(), Some("2"));
    assert_eq!(
        at(resumed, &["numerical_replay", "remaining_events"]).as_str(),
        Some("8192")
    );
    drop(socket);
    write_complete(
        &root.join("governor-resumed"),
        b"same finite role resumed after reset",
    );

    // A second explicit request uses the same live service while the restored
    // Message awaits its genuinely separate human key. Get cannot replay a
    // campaign, issue an approval, mutate policy, or replenish work.
    wait(&root.join("review-ready"));
    let inspected = exchange(
        &root,
        "recovered-reset-review-inspection.json",
        format!(
            r#"{{"schema":"fa.policy-governor-request/1","scope":{scope},"verb":"get","query":"2"}}"#
        ),
    );
    let current = known(&inspected, "inspect");
    assert_eq!(
        field(current, "authority_epoch").as_str(),
        Some(epoch_text.as_str())
    );
    assert_eq!(field(current, "policy_generation").as_str(), Some("2"));
    assert_eq!(
        at(current, &["numerical_replay", "remaining_events"]).as_str(),
        Some("8192")
    );
    assert!(
        number(field(current, "journal_revision")) > number(field(resumed, "journal_revision"))
    );
    write_complete(
        &root.join("governor-checked"),
        b"same governor observed fresh review without new authority",
    );
}
