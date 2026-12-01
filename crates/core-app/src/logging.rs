//! Structured JSON logs (one file per day, 14 kept) with secrets redacted before they reach disk.
use std::borrow::Cow;
use std::io::{self, Write};
use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;
use tracing_appender::non_blocking::{NonBlocking, WorkerGuard};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::EnvFilter;

fn patterns() -> &'static [(Regex, &'static str)] {
    static P: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    P.get_or_init(|| {
        vec![
            (Regex::new(r"(?i)(bearer\s+)[A-Za-z0-9._~+/=-]+").unwrap(), "${1}[REDACTED]"),
            (Regex::new(r"(ACS_CLIENT_TOKEN=)\S+").unwrap(), "${1}[REDACTED]"),
            (Regex::new(r"\bsk[-_][A-Za-z0-9_-]{16,}").unwrap(), "[REDACTED]"),
            (Regex::new(r"[0-9a-fA-F]{32,}").unwrap(), "[REDACTED]"),
        ]
    })
}

/// Replace tokens, API keys and bearer credentials with `[REDACTED]`. Borrows when nothing matches.
pub fn redact(s: &str) -> Cow<'_, str> {
    let mut out = Cow::Borrowed(s);
    for (re, rep) in patterns() {
        if re.is_match(&out) {
            out = Cow::Owned(re.replace_all(&out, *rep).into_owned());
        }
    }
    out
}

/// Writer that redacts each formatted event before writing it.
#[derive(Clone)]
struct RedactingWriter(NonBlocking);

impl Write for RedactingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let text = String::from_utf8_lossy(buf);
        self.0.write_all(redact(&text).as_bytes())?;
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl<'a> MakeWriter<'a> for RedactingWriter {
    type Writer = RedactingWriter;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Keeps the background writer alive; dropping it flushes pending lines.
pub struct LogGuard {
    _worker: WorkerGuard,
    _scoped: Option<tracing::subscriber::DefaultGuard>,
}

/// Install JSON logging to `logs_dir/acs.YYYY-MM-DD.log`. The first call sets the global subscriber;
/// later calls in the same process (tests) apply to the current thread only.
pub fn init_logging(logs_dir: &Path) -> io::Result<LogGuard> {
    std::fs::create_dir_all(logs_dir)?;
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("acs")
        .filename_suffix("log")
        .max_log_files(14)
        .build(logs_dir)
        .map_err(io::Error::other)?;
    let (nb, worker) = tracing_appender::non_blocking(appender);
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_env_filter(EnvFilter::try_from_env("ACS_LOG").unwrap_or_else(|_| EnvFilter::new("info")))
        .with_writer(RedactingWriter(nb))
        .with_ansi(false)
        .finish();
    let scoped = if tracing::dispatcher::has_been_set() {
        // Already initialised in this process (tests): apply to the current thread only.
        Some(tracing::subscriber::set_default(subscriber))
    } else {
        tracing::subscriber::set_global_default(subscriber).map_err(io::Error::other)?;
        None
    };
    Ok(LogGuard { _worker: worker, _scoped: scoped })
}
