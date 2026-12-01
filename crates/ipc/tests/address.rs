use ipc::Address;

#[test]
fn well_known_names_differ_for_different_thai_usernames() {
    let a = Address::well_known_for("acs-gateway", "สมชาย");
    let b = Address::well_known_for("acs-gateway", "สมหญิง");
    assert_ne!(a, b);
    assert_eq!(a, Address::well_known_for("acs-gateway", "สมชาย"));
}

#[cfg(unix)]
#[tokio::test]
async fn unix_socket_is_never_world_accessible() {
    use std::os::unix::fs::PermissionsExt;
    let token = ipc::Token::generate();
    let cfg = ipc::ServerConfig {
        address: ipc::Address::unique("acs-perm-test"),
        token,
        contract_version: ipc::CONTRACT_VERSION.into(),
        hello_timeout: std::time::Duration::from_secs(1),
    };
    let _server = ipc::Server::bind(&cfg).unwrap();
    let mode = std::fs::metadata(cfg.address.client_path()).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "socket mode {mode:o}");
    // The restrictive umask used while binding is put back afterwards.
    let probe = std::env::temp_dir().join(format!("acs-umask-{}", std::process::id()));
    std::fs::write(&probe, b"x").unwrap();
    let file_mode = std::fs::metadata(&probe).unwrap().permissions().mode() & 0o777;
    std::fs::remove_file(&probe).unwrap();
    assert_ne!(file_mode, 0o600, "process umask was left at 0177");
}
