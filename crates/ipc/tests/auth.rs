use std::time::Duration;

use ipc::{client_hello, connect, Address, HandshakeError, Server, ServerConfig, Token, CONTRACT_VERSION};

fn cfg(token: &Token) -> ServerConfig {
    ServerConfig {
        address: Address::unique("acs-test"),
        token: token.clone(),
        contract_version: CONTRACT_VERSION.to_string(),
        hello_timeout: Duration::from_millis(300),
    }
}

#[tokio::test]
async fn correct_token_and_version_is_accepted() {
    let token = Token::generate();
    let cfg = cfg(&token);
    let server = Server::bind(&cfg).unwrap();
    let addr = cfg.address.clone();
    let client = tokio::spawn(async move {
        let mut c = connect(&addr).await.unwrap();
        client_hello(&mut c, token.as_str(), CONTRACT_VERSION, "worker-1").await
    });
    let mut conn = server.next_connection().await.unwrap();
    let hello = cfg.authenticate(&mut conn).await.unwrap();
    assert_eq!(hello.peer_id, "worker-1");
    client.await.unwrap().unwrap();
}

#[tokio::test]
async fn wrong_token_is_rejected_on_both_sides() {
    let token = Token::generate();
    let cfg = cfg(&token);
    let server = Server::bind(&cfg).unwrap();
    let addr = cfg.address.clone();
    let client = tokio::spawn(async move {
        let mut c = connect(&addr).await.unwrap();
        client_hello(&mut c, "deadbeef", CONTRACT_VERSION, "intruder").await
    });
    let mut conn = server.next_connection().await.unwrap();
    assert!(matches!(cfg.authenticate(&mut conn).await, Err(HandshakeError::BadToken)));
    drop(conn);
    assert!(matches!(client.await.unwrap(), Err(HandshakeError::Rejected(_))));
}

#[tokio::test]
async fn contract_version_mismatch_is_rejected() {
    let token = Token::generate();
    let cfg = cfg(&token);
    let server = Server::bind(&cfg).unwrap();
    let addr = cfg.address.clone();
    let t = token.clone();
    let client = tokio::spawn(async move {
        let mut c = connect(&addr).await.unwrap();
        client_hello(&mut c, t.as_str(), "0.9", "old-worker").await
    });
    let mut conn = server.next_connection().await.unwrap();
    match cfg.authenticate(&mut conn).await {
        Err(HandshakeError::VersionMismatch { server, client }) => {
            assert_eq!(server, CONTRACT_VERSION);
            assert_eq!(client, "0.9");
        }
        other => panic!("expected VersionMismatch, got {other:?}"),
    }
    drop(conn);
    assert!(client.await.unwrap().is_err());
}

#[tokio::test]
async fn silent_client_times_out() {
    let token = Token::generate();
    let cfg = cfg(&token);
    let server = Server::bind(&cfg).unwrap();
    let addr = cfg.address.clone();
    let _client = tokio::spawn(async move {
        let _c = connect(&addr).await.unwrap();
        tokio::time::sleep(Duration::from_secs(2)).await;
    });
    let mut conn = server.next_connection().await.unwrap();
    assert!(matches!(cfg.authenticate(&mut conn).await, Err(HandshakeError::Timeout)));
}

#[test]
fn tokens_are_random_64_hex_chars() {
    let a = Token::generate();
    let b = Token::generate();
    assert_eq!(a.as_str().len(), 64);
    assert!(a.as_str().chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(a.as_str(), b.as_str());
}
