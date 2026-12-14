use crate::net::db::{NetDb, SpeedTestRecord};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedTestProgress {
    pub phase: String,
    pub percent: u32,
    pub current_mbps: Option<f64>,
}

pub fn run_speed_test(
    app: &AppHandle,
    db: &Arc<NetDb>,
    connection_type: String,
    link_speed_mbps: Option<u64>,
) -> Result<SpeedTestRecord, String> {
    let client = reqwest::blocking::Client::builder()
        .pool_max_idle_per_host(0)
        .timeout(Duration::from_secs(30))
        .user_agent("ChaosSuite/1.1")
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    // 1. Ping & Jitter (5 lightweight requests)
    let _ = app.emit(
        "net://speedtest-progress",
        SpeedTestProgress {
            phase: "Measuring ping…".into(),
            percent: 10,
            current_mbps: None,
        },
    );
    let mut pings = Vec::new();
    for _ in 0..5 {
        let t0 = Instant::now();
        if client
            .get("https://speed.cloudflare.com/__down?bytes=0")
            .send()
            .is_ok()
        {
            pings.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
    if pings.is_empty() {
        return Err("Could not reach speed test server. Check your internet connection.".into());
    }
    let ping_ms = (pings.iter().sum::<f64>() / pings.len() as f64 * 10.0).round() / 10.0;
    let jitter_ms = if pings.len() > 1 {
        let d: f64 = pings.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        ((d / (pings.len() - 1) as f64) * 10.0).round() / 10.0
    } else {
        0.0
    };

    // 2. Download test (20 MB)
    let _ = app.emit(
        "net://speedtest-progress",
        SpeedTestProgress {
            phase: "Testing download speed…".into(),
            percent: 35,
            current_mbps: None,
        },
    );
    let dl_start = Instant::now();
    let dl_bytes = client
        .get("https://speed.cloudflare.com/__down?bytes=20000000")
        .send()
        .map_err(|e| format!("Download test failed: {e}"))?
        .bytes()
        .map_err(|e| format!("Download read failed: {e}"))?;
    let dl_secs = dl_start.elapsed().as_secs_f64().max(0.05);
    let download_mbps = ((dl_bytes.len() as f64 * 8.0) / (dl_secs * 1_000_000.0) * 10.0).round() / 10.0;

    // 3. Upload test (8 MB)
    let _ = app.emit(
        "net://speedtest-progress",
        SpeedTestProgress {
            phase: "Testing upload speed…".into(),
            percent: 70,
            current_mbps: Some(download_mbps),
        },
    );
    let payload = vec![0u8; 8_000_000];
    let ul_start = Instant::now();
    let _ = client
        .post("https://speed.cloudflare.com/__up")
        .body(payload)
        .send()
        .map_err(|e| format!("Upload test failed: {e}"))?;
    let ul_secs = ul_start.elapsed().as_secs_f64().max(0.05);
    let upload_mbps = ((8_000_000.0 * 8.0) / (ul_secs * 1_000_000.0) * 10.0).round() / 10.0;

    let _ = app.emit(
        "net://speedtest-progress",
        SpeedTestProgress {
            phase: "Done".into(),
            percent: 100,
            current_mbps: Some(download_mbps),
        },
    );

    let plan = db.get_plan();
    let rec = SpeedTestRecord {
        id: 0,
        created_at: Utc::now().to_rfc3339(),
        download_mbps,
        upload_mbps,
        ping_ms,
        jitter_ms,
        connection_type,
        link_speed_mbps,
        plan_down_mbps: plan.plan_down_mbps,
    };

    db.insert_speed_test(&rec)
}
