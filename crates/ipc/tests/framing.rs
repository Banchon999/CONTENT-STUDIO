use ipc::{read_frame, write_frame, FrameError, MAX_FRAME_BYTES};
use serde_json::json;

#[tokio::test]
async fn frame_roundtrip_with_thai_text() {
    let (mut a, mut b) = tokio::io::duplex(1 << 16);
    let msg = json!({"jsonrpc": "2.0", "method": "echo", "params": {"text": "สวัสดีครับ"}});
    write_frame(&mut a, &msg).await.unwrap();
    assert_eq!(read_frame(&mut b).await.unwrap(), Some(msg));
}

#[tokio::test]
async fn clean_eof_is_none() {
    let (a, mut b) = tokio::io::duplex(64);
    drop(a);
    assert_eq!(read_frame(&mut b).await.unwrap(), None);
}

#[tokio::test]
async fn oversized_frame_is_rejected() {
    use tokio::io::AsyncWriteExt;
    let (mut a, mut b) = tokio::io::duplex(64);
    a.write_all(&((MAX_FRAME_BYTES as u32) + 1).to_le_bytes()).await.unwrap();
    assert!(matches!(read_frame(&mut b).await, Err(FrameError::TooLarge(_))));
}
