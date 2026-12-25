//! Physical storage identities survive owner retirement; matching bytes alone
//! never transfer an endpoint's retained receipt or recovery authority.

use super::*;

fn replace_lock(key: &FileEndpointRecovery) -> PathBuf {
    let original = key.directory().join("original.lock");
    fs::rename(key.directory().join(LOCK), &original).unwrap();
    fs::write(key.directory().join(LOCK), b"replacement lock").unwrap();
    original
}

fn assert_custody_failure(endpoint: &PublicationEndpoint, visible_revision: u64) {
    let status = endpoint.file_storage_status().unwrap();
    assert_eq!(status.visible_revision, visible_revision);
    assert_eq!(status.synchronized_revision, visible_revision);
    let failure = status.failure.unwrap();
    assert_eq!(failure.stage, StorageStage::VerifyCustody);
    assert!(!failure.publication_visible);
}

#[test]
fn replaced_lock_blocks_delivery_until_original_custody_is_recovered() {
    let (_root, mut endpoint, key) = setup(limits());
    let envelope = message(&endpoint, 1);
    let before = fs::read(key.directory().join(STATE)).unwrap();
    let revision = key.visible_revision();
    let original = replace_lock(&key);
    assert_eq!(endpoint.deliver(&envelope), Err(Error::Incomplete));
    assert_custody_failure(&endpoint, revision);
    assert_eq!(endpoint.execution_count(), 0);
    assert_eq!(fs::read(key.directory().join(STATE)).unwrap(), before);
    assert!(!key.directory().join(PENDING).exists());
    drop(endpoint);
    assert!(key.reopen().is_err());

    fs::rename(original, key.directory().join(LOCK)).unwrap();
    let mut recovered = key.reopen().unwrap();
    assert_eq!(recovered.deliver(&envelope), Err(Error::Incomplete));
    recovered.observe_time(ElapsedTick(1)).unwrap();
    let receipt = recovered.deliver(&envelope).unwrap();
    assert_eq!(
        receipt.outcome(),
        EndpointOutcome::Executed {
            resulting_version: 2
        }
    );
    assert_eq!(recovered.deliver(&envelope).unwrap(), receipt);
    assert_eq!(recovered.execution_count(), 1);
}

#[test]
fn idempotent_receipt_clock_and_fence_recheck_original_custody() {
    for operation in 0..3 {
        let (_root, mut endpoint, key) = setup(limits());
        let envelope = message(&endpoint, 1);
        endpoint.deliver(&envelope).unwrap();
        let revision = key.visible_revision();
        let before = fs::read(key.directory().join(STATE)).unwrap();
        let original = replace_lock(&key);
        let result = match operation {
            0 => endpoint.deliver(&envelope).map(|_| ()),
            1 => endpoint.observe_time(ElapsedTick(1)),
            _ => endpoint
                .install_fence(FenceRequest {
                    binding: Rc::clone(&endpoint.binding),
                    epoch: 0,
                })
                .map(|_| ()),
        };
        assert_eq!(result, Err(Error::Incomplete), "operation {operation}");
        assert_custody_failure(&endpoint, revision);
        assert_eq!(endpoint.execution_count(), 1);
        assert_eq!(fs::read(key.directory().join(STATE)).unwrap(), before);
        // Merely putting the names back cannot clear a detected owner failure.
        fs::rename(original, key.directory().join(LOCK)).unwrap();
        assert_eq!(endpoint.deliver(&envelope), Err(Error::Incomplete));
        drop(endpoint);
        let mut recovered = key.reopen().unwrap();
        recovered.observe_time(ElapsedTick(1)).unwrap();
        assert!(matches!(
            recovered.deliver(&envelope).unwrap().outcome(),
            EndpointOutcome::Executed {
                resulting_version: 2
            }
        ));
        assert_eq!(recovered.execution_count(), 1);
    }
}

#[test]
fn read_only_status_rejects_replaced_publication_and_latches_owner_failure() {
    let (_root, mut endpoint, key) = setup(limits());
    let envelope = message(&endpoint, 1);
    let receipt = endpoint.deliver(&envelope).unwrap();
    let query = StatusQuery(envelope);
    let revision = key.visible_revision();
    let original = key.directory().join("original.bin");
    fs::rename(key.directory().join(STATE), &original).unwrap();
    fs::copy(&original, key.directory().join(STATE)).unwrap();
    assert_eq!(endpoint.status(&query), Err(Error::Incomplete));
    assert_custody_failure(&endpoint, revision);
    fs::rename(original, key.directory().join(STATE)).unwrap();
    assert_eq!(endpoint.status(&query), Err(Error::Incomplete));
    drop(endpoint);
    let mut recovered = key.reopen().unwrap();
    recovered.observe_time(ElapsedTick(1)).unwrap();
    assert_eq!(
        recovered.status(&query).unwrap(),
        EndpointStatus::Resolved(receipt)
    );
    assert_eq!(recovered.execution_count(), 1);
}

#[test]
fn surviving_key_pins_original_objects_and_refuses_cloned_directory() {
    let (root, endpoint, key) = setup(limits());
    let original_directory = root.0.join("original-endpoint");
    fs::rename(key.directory(), &original_directory).unwrap();
    fs::create_dir(key.directory()).unwrap();
    for name in [STATE, LOCK] {
        fs::copy(original_directory.join(name), key.directory().join(name)).unwrap();
    }
    drop(endpoint);
    assert!(key.reopen().is_err());
    assert_eq!(
        key.state.directory_handle.metadata().unwrap().ino(),
        fs::metadata(&original_directory).unwrap().ino()
    );
    let original_lock = original_directory.join(LOCK);
    let held_lock = key.state.lock_handle.metadata().unwrap();
    assert_eq!(held_lock.ino(), fs::metadata(&original_lock).unwrap().ino());
    assert_ne!(
        held_lock.ino(),
        fs::metadata(key.directory().join(LOCK)).unwrap().ino()
    );
    // No renamed replacement may be adopted, but restoring the exact original
    // directory preserves the useful surviving-controller recovery path.
    fs::rename(key.directory(), root.0.join("replacement-endpoint")).unwrap();
    fs::rename(original_directory, key.directory()).unwrap();
    let mut recovered = key.reopen().unwrap();
    recovered.observe_time(ElapsedTick(1)).unwrap();
    assert_eq!(recovered.payload(), b"before");
    assert_eq!(recovered.execution_count(), 0);
}

#[test]
fn dropped_owner_keeps_unlinked_lock_inode_alive_without_keeping_it_locked() {
    let (_root, endpoint, key) = setup(limits());
    let lock_inode = key.state.lock_handle.metadata().unwrap().ino();
    drop(endpoint);
    // A separately opened description can acquire the same OS lock once the
    // owner retires, even though the recovery handle still pins its inode.
    let lock = open_lock(key.directory(), false).unwrap();
    lock.unlock().unwrap();
    drop(lock);
    fs::remove_file(key.directory().join(LOCK)).unwrap();
    fs::write(key.directory().join(LOCK), b"new lock").unwrap();
    assert_eq!(key.state.lock_handle.metadata().unwrap().ino(), lock_inode);
    assert_eq!(key.state.lock_handle.metadata().unwrap().nlink(), 0);
    assert_ne!(
        fs::metadata(key.directory().join(LOCK)).unwrap().ino(),
        lock_inode
    );
    assert!(key.reopen().is_err());
}
