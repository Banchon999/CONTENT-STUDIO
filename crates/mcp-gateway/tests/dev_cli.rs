use std::process::Command;

fn cli(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_acs-studio-dev")).args(args).output().unwrap();
    (out.status.success(), String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr))
}

#[test]
fn setup_registers_probe_clients_writes_configs_and_queues_one_task_each() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().to_str().unwrap();
    let (ok, out) = cli(&["setup", "--data", data, "--bridge", "/opt/acs-mcp"]);
    assert!(ok, "{out}");
    for client in ["claude_code", "claude_desktop", "opencode", "cursor", "antigravity"] {
        let cfg = dir.path().join("mcp-configs").join(format!("{client}.txt"));
        let text = std::fs::read_to_string(&cfg).unwrap_or_else(|_| panic!("missing {}", cfg.display()));
        assert!(text.contains("/opt/acs-mcp"), "{client}: {text}");
        assert!(text.contains("ACS_CLIENT_TOKEN"), "{client}");
    }
    let (ok, out) = cli(&["status", "--data", data]);
    assert!(ok, "{out}");
    for client in ["claude_code", "claude_desktop", "opencode", "cursor", "antigravity"] {
        assert!(out.contains(client) && out.contains("ready_for_handoff"), "{out}");
    }
}
