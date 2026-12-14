use crate::net::hidden_cmd;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveNetApp {
    pub name: String,
    pub established: usize,
    pub total_connections: usize,
}

/// Lists apps on this PC with active internet/network TCP connections.
pub fn list_active_apps() -> Vec<ActiveNetApp> {
    let pid_map = load_pid_names();
    let out = match hidden_cmd("netstat").args(["-ano", "-p", "TCP"]).output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).to_string(),
        Err(_) => return Vec::new(),
    };

    let mut counts: HashMap<String, (usize, usize)> = HashMap::new();
    for line in out.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 5 || parts[0] != "TCP" {
            continue;
        }
        let remote = parts[2];
        // Ignore pure loopback / unbound listeners
        if remote.starts_with("0.0.0.0") || remote.starts_with("127.0.0.1") || remote.starts_with("[::") {
            continue;
        }
        let state = parts[3];
        let pid: u32 = match parts[4].parse() {
            Ok(p) if p > 0 => p,
            _ => continue,
        };
        let name = pid_map
            .get(&pid)
            .cloned()
            .unwrap_or_else(|| format!("PID {pid}"));
        let entry = counts.entry(name).or_insert((0, 0));
        entry.1 += 1;
        if state.eq_ignore_ascii_case("ESTABLISHED") {
            entry.0 += 1;
        }
    }

    let mut apps: Vec<ActiveNetApp> = counts
        .into_iter()
        .map(|(name, (established, total_connections))| ActiveNetApp {
            name,
            established,
            total_connections,
        })
        .collect();
    apps.sort_by(|a, b| {
        b.established
            .cmp(&a.established)
            .then_with(|| b.total_connections.cmp(&a.total_connections))
    });
    apps.truncate(25);
    apps
}

fn load_pid_names() -> HashMap<u32, String> {
    let mut map = HashMap::new();
    let Ok(out) = hidden_cmd("tasklist").args(["/FO", "CSV", "/NH"]).output() else {
        return map;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        // Format: "chrome.exe","1234","Console","1","123,456 K"
        let mut cols = line.split("\",\"");
        let Some(raw_name) = cols.next() else { continue };
        let Some(raw_pid) = cols.next() else { continue };
        let name = raw_name.trim_matches('"').trim();
        let pid_str = raw_pid.trim_matches('"').trim();
        if let Ok(pid) = pid_str.parse::<u32>() {
            map.insert(pid, name.to_string());
        }
    }
    map
}
