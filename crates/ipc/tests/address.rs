use ipc::Address;

#[test]
fn well_known_names_differ_for_different_thai_usernames() {
    let a = Address::well_known_for("acs-gateway", "สมชาย");
    let b = Address::well_known_for("acs-gateway", "สมหญิง");
    assert_ne!(a, b);
    assert_eq!(a, Address::well_known_for("acs-gateway", "สมชาย"));
}

#[cfg(unix)]
fn server_cfg() -> ipc::ServerConfig {
    ipc::ServerConfig {
        address: ipc::Address::unique("acs-perm-test"),
        token: ipc::Token::generate(),
        contract_version: ipc::CONTRACT_VERSION.into(),
        hello_timeout: std::time::Duration::from_secs(1),
    }
}

#[cfg(unix)]
#[tokio::test]
async fn unix_socket_is_never_world_accessible() {
    use std::os::unix::fs::PermissionsExt;
    let cfg = server_cfg();
    let _server = ipc::Server::bind(&cfg).unwrap();
    let sock = std::path::PathBuf::from(cfg.address.client_path());
    let mode = std::fs::metadata(&sock).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "socket mode {mode:o}");
    // The socket lives in a private folder, so it is unreachable even before its own chmod.
    let dir_mode = std::fs::metadata(sock.parent().unwrap()).unwrap().permissions().mode() & 0o777;
    assert_eq!(dir_mode, 0o700, "socket folder mode {dir_mode:o}");
}

#[cfg(unix)]
#[test]
fn binding_never_changes_permissions_of_files_other_threads_create() {
    // A process-wide umask during bind once made folders created at the same moment unusable (0600).
    use std::os::unix::fs::PermissionsExt;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let binder = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let _s = rt.block_on(async { ipc::Server::bind(&server_cfg()).unwrap() });
            }
        })
    };
    let t = tempfile::tempdir().unwrap();
    for i in 0..300 {
        let d = t.path().join(format!("d{i}"));
        std::fs::create_dir(&d).unwrap();
        let mode = std::fs::metadata(&d).unwrap().permissions().mode() & 0o700;
        assert_eq!(mode, 0o700, "folder {i} created without owner access ({mode:o})");
    }
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    binder.join().unwrap();
}
