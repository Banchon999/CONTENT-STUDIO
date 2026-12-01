use interprocess::local_socket::tokio::Listener;
use interprocess::local_socket::{ListenerOptions, Name};

/// Where a server listens. Windows: named pipe `\\.\pipe\<name>`. Unix: socket file in a private
/// per-user folder `<temp>/acs-<uid>` (mode 0700).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    id: String,
}

impl Address {
    pub fn unique(prefix: &str) -> Address {
        let mut b = [0u8; 8];
        getrandom::fill(&mut b).expect("os randomness");
        Address { id: format!("{prefix}-{}", hex::encode(b)) }
    }

    /// A stable, per-user address (e.g. the MCP gateway that bridges find without configuration).
    pub fn well_known(service: &str) -> Address {
        let user = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "user".into());
        Self::well_known_for(service, &user)
    }

    /// Stable per-user name; the user name is hashed so non-ASCII (e.g. Thai) names never collide.
    pub fn well_known_for(service: &str, user: &str) -> Address {
        use sha2::{Digest, Sha256};
        let h = hex::encode(Sha256::digest(user.to_lowercase().as_bytes()));
        Address { id: format!("{service}-{}", &h[..16]) }
    }

    pub fn from_client_path(path: &str) -> Address {
        #[cfg(windows)]
        let id = path.trim_start_matches(r"\\.\pipe\").to_string();
        #[cfg(not(windows))]
        let id = std::path::Path::new(path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        Address { id }
    }

    /// The path a client opens (also what the Python worker receives in `ACS_IPC_ADDRESS`).
    pub fn client_path(&self) -> String {
        #[cfg(windows)]
        return format!(r"\\.\pipe\{}", self.id);
        #[cfg(not(windows))]
        return socket_dir().join(format!("{}.sock", self.id)).to_string_lossy().to_string();
    }

    pub(crate) fn name(&self) -> std::io::Result<Name<'static>> {
        #[cfg(windows)]
        {
            use interprocess::local_socket::{GenericNamespaced, ToNsName};
            self.id.clone().to_ns_name::<GenericNamespaced>()
        }
        #[cfg(not(windows))]
        {
            use interprocess::local_socket::{GenericFilePath, ToFsName};
            self.client_path().to_fs_name::<GenericFilePath>()
        }
    }

    pub(crate) fn listen(&self) -> std::io::Result<Listener> {
        #[cfg(not(windows))]
        let _ = std::fs::remove_file(self.client_path());
        let opts = ListenerOptions::new().name(self.name()?);
        #[cfg(windows)]
        let opts = {
            use interprocess::os::windows::local_socket::ListenerOptionsExt;
            use interprocess::os::windows::security_descriptor::SecurityDescriptor;
            // Protected DACL: full access for the owner (the current user) and SYSTEM only.
            let sddl = widestring::U16CString::from_str("D:P(A;;GA;;;OW)(A;;GA;;;SY)").expect("static sddl");
            opts.security_descriptor(SecurityDescriptor::deserialize(&sddl)?)
        };
        #[cfg(unix)]
        ensure_private_socket_dir()?;
        let listener = opts.create_tokio()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(self.client_path(), std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(listener)
    }

    pub(crate) fn cleanup(&self) {
        #[cfg(not(windows))]
        let _ = std::fs::remove_file(self.client_path());
    }
}

#[cfg(unix)]
fn socket_dir() -> std::path::PathBuf {
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    std::env::temp_dir().join(format!("acs-{uid}"))
}

/// Create (or check) the socket folder: owned by us, mode 0700. Sockets inside are unreachable by other
/// users from the moment they exist. (A process-wide umask is not used: it races with other threads.)
#[cfg(unix)]
fn ensure_private_socket_dir() -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    let dir = socket_dir();
    match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    let meta = std::fs::symlink_metadata(&dir)?;
    // SAFETY: as above.
    let uid = unsafe { libc::getuid() };
    if !meta.is_dir() || meta.uid() != uid {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!("{} is not a folder owned by this user", dir.display()),
        ));
    }
    if meta.permissions().mode() & 0o777 != 0o700 {
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}
