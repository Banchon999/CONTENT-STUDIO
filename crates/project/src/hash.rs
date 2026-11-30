use std::io::{self, Read, Write};

use sha2::{Digest, Sha256};

/// Copy `r` into `w`, returning (sha256 hex, byte count).
pub fn copy_hashed(r: &mut impl Read, w: &mut impl Write) -> io::Result<(String, u64)> {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut n = 0u64;
    loop {
        let k = r.read(&mut buf)?;
        if k == 0 {
            break;
        }
        h.update(&buf[..k]);
        w.write_all(&buf[..k])?;
        n += k as u64;
    }
    Ok((hex::encode(h.finalize()), n))
}

pub fn file_sha256(path: &std::path::Path) -> io::Result<(String, u64)> {
    copy_hashed(&mut std::fs::File::open(path)?, &mut io::sink())
}
