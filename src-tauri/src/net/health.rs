use crate::net::db::{NetPlan, SpeedTestRecord};
use crate::net::hidden_cmd;
use serde::{Deserialize, Serialize};
use std::net::ToSocketAddrs;
use std::sync::Mutex;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticItem {
    /// "ok" | "warn" | "bad"
    pub severity: String,
    pub title: String,
    pub explanation: String,
    pub tip: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkSnapshot {
    /// "ethernet" | "wifi" | "disconnected"
    pub connection_type: String,
    pub adapter_name: String,
    pub ipv4: Option<String>,
    pub gateway: Option<String>,
    pub link_speed_mbps: Option<u64>,
    pub wifi_ssid: Option<String>,
    pub wifi_signal_pct: Option<u32>,
    pub wifi_band: Option<String>,
    pub router_ping_ms: Option<f64>,
    pub internet_ping_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub packet_loss_pct: f64,
    pub dns_ms: Option<f64>,
    pub live_down_mbps: f64,
    pub live_up_mbps: f64,
    /// "great" | "fair" | "poor" | "offline"
    pub overall_status: String,
    pub overall_summary: String,
    pub diagnostics: Vec<DiagnosticItem>,
}

struct TrafficSample {
    at: Instant,
    rx_bytes: u64,
    tx_bytes: u64,
}

static LAST_TRAFFIC: Mutex<Option<TrafficSample>> = Mutex::new(None);

fn sample_live_throughput() -> (f64, f64) {
    let Ok(out) = hidden_cmd("netstat").arg("-e").output() else {
        return (0.0, 0.0);
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut rx: Option<u64> = None;
    let mut tx: Option<u64> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Bytes") {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() >= 3 {
                rx = parts[1].parse::<u64>().ok();
                tx = parts[2].parse::<u64>().ok();
                break;
            }
        }
    }
    let (Some(rx_bytes), Some(tx_bytes)) = (rx, tx) else {
        return (0.0, 0.0);
    };

    let now = Instant::now();
    let mut guard = match LAST_TRAFFIC.lock() {
        Ok(g) => g,
        Err(_) => return (0.0, 0.0),
    };

    let result = if let Some(prev) = guard.as_ref() {
        let dt = now.duration_since(prev.at).as_secs_f64();
        if dt > 0.2 {
            let drx = rx_bytes.saturating_sub(prev.rx_bytes) as f64;
            let dtx = tx_bytes.saturating_sub(prev.tx_bytes) as f64;
            let down_mbps = (drx * 8.0) / (dt * 1_000_000.0);
            let up_mbps = (dtx * 8.0) / (dt * 1_000_000.0);
            ((down_mbps * 100.0).round() / 100.0, (up_mbps * 100.0).round() / 100.0)
        } else {
            (0.0, 0.0)
        }
    } else {
        (0.0, 0.0)
    };

    *guard = Some(TrafficSample {
        at: now,
        rx_bytes,
        tx_bytes,
    });
    result
}

struct WifiInfo {
    ssid: Option<String>,
    signal_pct: Option<u32>,
    band: Option<String>,
    link_speed_mbps: Option<u64>,
    adapter_name: Option<String>,
}

fn read_wifi_info() -> Option<WifiInfo> {
    let out = hidden_cmd("netsh")
        .args(["wlan", "show", "interfaces"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut connected = false;
    let mut ssid = None;
    let mut signal_pct = None;
    let mut radio = None;
    let mut channel: Option<u32> = None;
    let mut rx_rate: Option<u64> = None;
    let mut adapter_name = None;

    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        if key == "state" && val.eq_ignore_ascii_case("connected") {
            connected = true;
        } else if key == "name" && !val.is_empty() {
            adapter_name = Some(val.to_string());
        } else if key == "ssid" && !val.is_empty() {
            ssid = Some(val.to_string());
        } else if key == "signal" {
            signal_pct = val.trim_end_matches('%').trim().parse::<u32>().ok();
        } else if key == "radio type" {
            radio = Some(val.to_string());
        } else if key == "channel" {
            channel = val.parse::<u32>().ok();
        } else if key.starts_with("receive rate") {
            rx_rate = val.parse::<f64>().ok().map(|f| f.round() as u64);
        }
    }

    if !connected {
        return None;
    }

    let band = match (channel, radio.as_deref()) {
        (Some(ch), Some(r)) if ch <= 14 => Some(format!("2.4 GHz ({r})")),
        (Some(ch), Some(r)) if ch >= 36 => Some(format!("5 GHz ({r})")),
        (_, Some(r)) => Some(r.to_string()),
        _ => None,
    };

    Some(WifiInfo {
        ssid,
        signal_pct,
        band,
        link_speed_mbps: rx_rate,
        adapter_name,
    })
}

struct IpInfo {
    adapter_name: String,
    ipv4: Option<String>,
    gateway: Option<String>,
    is_wifi_name: bool,
}

fn read_ip_info() -> Option<IpInfo> {
    let out = hidden_cmd("ipconfig").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);

    let mut current_adapter = String::new();
    let mut current_ip: Option<String> = None;
    let mut current_gw: Option<String> = None;

    for line in text.lines() {
        if !line.starts_with(' ') && line.trim_end().ends_with(':') {
            if current_ip.is_some() && current_gw.is_some() {
                let lower = current_adapter.to_ascii_lowercase();
                return Some(IpInfo {
                    adapter_name: current_adapter,
                    ipv4: current_ip,
                    gateway: current_gw,
                    is_wifi_name: lower.contains("wi-fi") || lower.contains("wireless"),
                });
            }
            current_adapter = line.trim().trim_end_matches(':').to_string();
            current_ip = None;
            current_gw = None;
            continue;
        }
        let trimmed = line.trim();
        if trimmed.starts_with("IPv4 Address") {
            if let Some((_, v)) = trimmed.split_once(':') {
                let clean = v.trim().trim_end_matches("(Preferred)").trim().to_string();
                if !clean.is_empty() {
                    current_ip = Some(clean);
                }
            }
        } else if trimmed.starts_with("Default Gateway") {
            if let Some((_, v)) = trimmed.split_once(':') {
                let clean = v.trim().to_string();
                if clean.contains('.') {
                    current_gw = Some(clean);
                }
            }
        }
    }

    if current_ip.is_some() && current_gw.is_some() {
        let lower = current_adapter.to_ascii_lowercase();
        return Some(IpInfo {
            adapter_name: current_adapter,
            ipv4: current_ip,
            gateway: current_gw,
            is_wifi_name: lower.contains("wi-fi") || lower.contains("wireless"),
        });
    }
    None
}

fn read_ethernet_link_speed_mbps() -> Option<u64> {
    let out = hidden_cmd("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "(Get-NetAdapter | Where-Object { $_.Status -eq 'Up' -and $_.InterfaceDescription -notmatch 'Virtual|Loopback|TAP|VPN|Wi-Fi|Wireless' } | Select-Object -First 1).LinkSpeed",
        ])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    // Examples: "1 Gbps", "2.5 Gbps", "100 Mbps"
    let parts: Vec<&str> = text.split_whitespace().collect();
    if parts.len() >= 2 {
        let num = parts[0].parse::<f64>().ok()?;
        let unit = parts[1].to_ascii_lowercase();
        if unit.starts_with("gbps") {
            return Some((num * 1000.0).round() as u64);
        } else if unit.starts_with("mbps") {
            return Some(num.round() as u64);
        }
    }
    None
}

struct PingStats {
    avg_ms: Option<f64>,
    jitter_ms: Option<f64>,
    loss_pct: f64,
}

fn ping_host(host: &str, count: u32) -> PingStats {
    let Ok(out) = hidden_cmd("ping")
        .args(["-n", &count.to_string(), "-w", "1000", host])
        .output()
    else {
        return PingStats {
            avg_ms: None,
            jitter_ms: None,
            loss_pct: 100.0,
        };
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut samples: Vec<f64> = Vec::new();
    for line in text.lines() {
        if let Some(idx) = line.find("time=") {
            let rest = &line[idx + 5..];
            if let Some(ms_idx) = rest.find("ms") {
                if let Ok(v) = rest[..ms_idx].trim().parse::<f64>() {
                    samples.push(v);
                }
            }
        } else if line.contains("time<1ms") {
            samples.push(0.5);
        }
    }

    if samples.is_empty() {
        return PingStats {
            avg_ms: None,
            jitter_ms: None,
            loss_pct: 100.0,
        };
    }

    let avg = samples.iter().sum::<f64>() / samples.len() as f64;
    let jitter = if samples.len() > 1 {
        let diffs: f64 = samples
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .sum();
        Some(((diffs / (samples.len() - 1) as f64) * 10.0).round() / 10.0)
    } else {
        Some(0.0)
    };
    let lost = (count as usize).saturating_sub(samples.len());
    let loss_pct = ((lost as f64 / count as f64) * 100.0).round();

    PingStats {
        avg_ms: Some((avg * 10.0).round() / 10.0),
        jitter_ms: jitter,
        loss_pct,
    }
}

fn measure_dns_ms() -> Option<f64> {
    let start = Instant::now();
    let res = ("google.com", 443).to_socket_addrs();
    if res.is_ok() {
        Some((start.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0)
    } else {
        None
    }
}

/// Evaluates plain-English "Why Is It Slow?" diagnostics tailored to Ethernet vs Wi-Fi.
pub fn build_diagnostics(
    connection_type: &str,
    link_speed_mbps: Option<u64>,
    wifi_signal_pct: Option<u32>,
    wifi_band: Option<&str>,
    router_ping_ms: Option<f64>,
    internet_ping_ms: Option<f64>,
    jitter_ms: Option<f64>,
    packet_loss_pct: f64,
    dns_ms: Option<f64>,
    plan: &NetPlan,
    last_speed: Option<&SpeedTestRecord>,
) -> (String, String, Vec<DiagnosticItem>) {
    let mut items = Vec::new();

    if connection_type == "disconnected" {
        items.push(DiagnosticItem {
            severity: "bad".into(),
            title: "No active network connection".into(),
            explanation: "This computer is not connected to Wi-Fi or an Ethernet cable.".into(),
            tip: "Check your Wi-Fi toggle or make sure your Ethernet cable is firmly plugged in.".into(),
        });
        return (
            "offline".into(),
            "Offline — no active Wi-Fi or Ethernet connection.".into(),
            items,
        );
    }

    if internet_ping_ms.is_none() {
        if router_ping_ms.is_some() {
            items.push(DiagnosticItem {
                severity: "bad".into(),
                title: "Connected to router, but no internet".into(),
                explanation: "Your PC can reach your router, so your Wi-Fi/cable is fine — the outage is between your modem and your internet provider.".into(),
                tip: "Try restarting your modem, or check if your ISP has an outage.".into(),
            });
        } else {
            items.push(DiagnosticItem {
                severity: "bad".into(),
                title: "Cannot reach your router or the internet".into(),
                explanation: "Your computer has a network adapter up, but traffic isn't getting through.".into(),
                tip: "Restart your router or reconnect to your Wi-Fi network.".into(),
            });
        }
        return (
            "offline".into(),
            "No internet access detected.".into(),
            items,
        );
    }

    // Connection-specific checks (Hardwired vs Wi-Fi)
    if connection_type == "ethernet" {
        if let Some(speed) = link_speed_mbps {
            if speed <= 100 {
                items.push(DiagnosticItem {
                    severity: "warn".into(),
                    title: format!("Ethernet cable capped at {speed} Mbps"),
                    explanation: "Your wired connection is negotiating at Fast Ethernet (100 Mbps) instead of Gigabit (1000 Mbps). If you pay for faster internet, this cable or port is bottlenecking you.".into(),
                    tip: "Try a Cat5e or Cat6 Ethernet cable, or plug into a different port on your router.".into(),
                });
            } else {
                items.push(DiagnosticItem {
                    severity: "ok".into(),
                    title: format!("Healthy wired Ethernet ({speed} Mbps link)"),
                    explanation: "Your hardwired connection to the router is running at full speed.".into(),
                    tip: "If speeds still feel slow, the bottleneck is your internet provider or a busy device on the network.".into(),
                });
            }
        }
        if let Some(rp) = router_ping_ms {
            if rp > 5.0 {
                items.push(DiagnosticItem {
                    severity: "warn".into(),
                    title: format!("Router responding slowly over cable ({rp} ms)"),
                    explanation: "Over Ethernet, your router should normally respond in under 2 ms.".into(),
                    tip: "Your router may be overloaded or need a quick reboot.".into(),
                });
            }
        }
    } else if connection_type == "wifi" {
        if let Some(sig) = wifi_signal_pct {
            if sig < 55 {
                items.push(DiagnosticItem {
                    severity: "bad".into(),
                    title: format!("Weak Wi-Fi signal ({sig}%)"),
                    explanation: "Distance or walls between this PC and your router are cutting your speed and causing lag.".into(),
                    tip: "Move closer to the router, add a mesh node, or plug in an Ethernet cable.".into(),
                });
            } else if sig < 75 {
                items.push(DiagnosticItem {
                    severity: "warn".into(),
                    title: format!("Moderate Wi-Fi signal ({sig}%)"),
                    explanation: "Signal is usable for browsing, but downloads and video calls may be slower than your full plan.".into(),
                    tip: "Plugging in Ethernet or moving closer to the router will improve consistency.".into(),
                });
            } else {
                items.push(DiagnosticItem {
                    severity: "ok".into(),
                    title: format!("Strong Wi-Fi signal ({sig}%)"),
                    explanation: "Your Wi-Fi link to the router is strong.".into(),
                    tip: "If the internet still feels slow, it's likely your ISP or another device downloading heavily.".into(),
                });
            }
        }
        if let Some(band) = wifi_band {
            if band.contains("2.4 GHz") {
                items.push(DiagnosticItem {
                    severity: "warn".into(),
                    title: "Connected on slower 2.4 GHz Wi-Fi".into(),
                    explanation: "2.4 GHz reaches farther through walls, but it is much slower and more crowded than 5 GHz.".into(),
                    tip: "Switch to your router's 5 GHz Wi-Fi network for faster speeds.".into(),
                });
            }
        }
    }

    // Packet loss & jitter
    if packet_loss_pct > 0.0 {
        items.push(DiagnosticItem {
            severity: "bad".into(),
            title: format!("Dropping packets ({packet_loss_pct}% loss)"),
            explanation: "Some data is getting lost on the way to the internet, which causes stuttering, disconnects, and slow pages.".into(),
            tip: "If you're on Wi-Fi, test with an Ethernet cable. If it still drops packets, contact your ISP.".into(),
        });
    }

    if let Some(jit) = jitter_ms {
        if jit > 15.0 {
            items.push(DiagnosticItem {
                severity: "warn".into(),
                title: format!("High latency jitter ({jit} ms)"),
                explanation: "Your response time is jumping up and down, which makes video calls and games feel laggy.".into(),
                tip: "Often caused by another device uploading large files or weak Wi-Fi.".into(),
            });
        }
    }

    if let Some(dns) = dns_ms {
        if dns > 120.0 {
            items.push(DiagnosticItem {
                severity: "warn".into(),
                title: format!("Slow website lookups / DNS ({dns} ms)"),
                explanation: "Websites take a moment to start loading even if your download speed is fast.".into(),
                tip: "Click 'Flush DNS' above, or consider switching DNS to 1.1.1.1 (Cloudflare) or 8.8.8.8 (Google).".into(),
            });
        }
    }

    // Paid plan comparison
    if let (Some(plan_down), Some(test)) = (plan.plan_down_mbps, last_speed) {
        if plan_down > 0.0 {
            let pct = ((test.download_mbps / plan_down) * 100.0).round();
            if pct < 60.0 {
                items.push(DiagnosticItem {
                    severity: "warn".into(),
                    title: format!("Getting only {pct}% of your paid speed"),
                    explanation: format!(
                        "Your last speed test measured {:.1} Mbps out of your {:.0} Mbps plan.",
                        test.download_mbps, plan_down
                    ),
                    tip: "Check if another device is downloading, test over Ethernet, or share the Support Summary with your ISP.".into(),
                });
            } else {
                items.push(DiagnosticItem {
                    severity: "ok".into(),
                    title: format!("Getting {pct}% of your paid speed"),
                    explanation: format!(
                        "Your last speed test measured {:.1} Mbps out of your {:.0} Mbps plan.",
                        test.download_mbps, plan_down
                    ),
                    tip: "Your internet speed is performing right where it should be.".into(),
                });
            }
        }
    }

    let has_bad = items.iter().any(|i| i.severity == "bad");
    let has_warn = items.iter().any(|i| i.severity == "warn");

    let (status, summary) = if has_bad {
        (
            "poor".to_string(),
            "Issues detected — check the diagnostics below to see why it's slow.".to_string(),
        )
    } else if has_warn {
        (
            "fair".to_string(),
            "Connected, with a few things that may be slowing you down.".to_string(),
        )
    } else {
        let ping_str = internet_ping_ms
            .map(|p| format!("{p} ms ping"))
            .unwrap_or_default();
        let conn_label = if connection_type == "ethernet" {
            "Wired Ethernet"
        } else {
            "Wi-Fi"
        };
        (
            "great".to_string(),
            format!("Everything looks healthy on {conn_label} ({ping_str}, 0% packet loss)."),
        )
    };

    (status, summary, items)
}

pub fn collect_snapshot(plan: &NetPlan, last_speed: Option<&SpeedTestRecord>) -> NetworkSnapshot {
    let ip_info = read_ip_info();
    let wifi_info = read_wifi_info();

    let (connection_type, adapter_name, ipv4, gateway, link_speed_mbps, wifi_ssid, wifi_signal_pct, wifi_band) =
        match (ip_info, wifi_info) {
            (Some(ip), Some(w)) if ip.is_wifi_name => (
                "wifi".to_string(),
                w.adapter_name.unwrap_or(ip.adapter_name),
                ip.ipv4,
                ip.gateway,
                w.link_speed_mbps,
                w.ssid,
                w.signal_pct,
                w.band,
            ),
            (Some(ip), _) => (
                "ethernet".to_string(),
                ip.adapter_name,
                ip.ipv4,
                ip.gateway,
                read_ethernet_link_speed_mbps(),
                None,
                None,
                None,
            ),
            (None, Some(w)) => (
                "wifi".to_string(),
                w.adapter_name.unwrap_or_else(|| "Wi-Fi".to_string()),
                None,
                None,
                w.link_speed_mbps,
                w.ssid,
                w.signal_pct,
                w.band,
            ),
            (None, None) => (
                "disconnected".to_string(),
                "No Active Adapter".to_string(),
                None,
                None,
                None,
                None,
                None,
                None,
            ),
        };

    let router_ping = gateway
        .as_deref()
        .and_then(|gw| ping_host(gw, 2).avg_ms);
    let inet = if connection_type != "disconnected" {
        ping_host("1.1.1.1", 3)
    } else {
        PingStats {
            avg_ms: None,
            jitter_ms: None,
            loss_pct: 100.0,
        }
    };
    let dns_ms = if inet.avg_ms.is_some() {
        measure_dns_ms()
    } else {
        None
    };
    let (live_down_mbps, live_up_mbps) = sample_live_throughput();

    let (overall_status, overall_summary, diagnostics) = build_diagnostics(
        &connection_type,
        link_speed_mbps,
        wifi_signal_pct,
        wifi_band.as_deref(),
        router_ping,
        inet.avg_ms,
        inet.jitter_ms,
        inet.loss_pct,
        dns_ms,
        plan,
        last_speed,
    );

    NetworkSnapshot {
        connection_type,
        adapter_name,
        ipv4,
        gateway,
        link_speed_mbps,
        wifi_ssid,
        wifi_signal_pct,
        wifi_band,
        router_ping_ms: router_ping,
        internet_ping_ms: inet.avg_ms,
        jitter_ms: inet.jitter_ms,
        packet_loss_pct: inet.loss_pct,
        dns_ms,
        live_down_mbps,
        live_up_mbps,
        overall_status,
        overall_summary,
        diagnostics,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_100mbps_ethernet_cap() {
        let (status, _, items) = build_diagnostics(
            "ethernet",
            Some(100),
            None,
            None,
            Some(1.0),
            Some(15.0),
            Some(2.0),
            0.0,
            Some(25.0),
            &NetPlan::default(),
            None,
        );
        assert_eq!(status, "fair");
        assert!(items.iter().any(|i| i.title.contains("100 Mbps")));
    }

    #[test]
    fn flags_weak_wifi_and_24ghz() {
        let (status, _, items) = build_diagnostics(
            "wifi",
            Some(72),
            Some(42),
            Some("2.4 GHz (802.11n)"),
            Some(8.0),
            Some(28.0),
            Some(4.0),
            0.0,
            Some(30.0),
            &NetPlan::default(),
            None,
        );
        assert_eq!(status, "poor");
        assert!(items.iter().any(|i| i.title.contains("Weak Wi-Fi")));
        assert!(items.iter().any(|i| i.title.contains("2.4 GHz")));
    }
}
