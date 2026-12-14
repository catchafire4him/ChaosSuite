use crate::net::apps::{self, ActiveNetApp};
use crate::net::db::{NetPlan, NetworkDevice, SpeedTestRecord};
use crate::net::devices;
use crate::net::health::{self, NetworkSnapshot};
use crate::net::{hidden_cmd, speedtest, NetState};
use std::sync::Arc;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn net_get_snapshot(state: State<'_, NetState>) -> Result<NetworkSnapshot, String> {
    let db = Arc::clone(&state.db);
    tokio::task::spawn_blocking(move || {
        let plan = db.get_plan();
        let last_speed = db.list_speed_tests(1).ok().and_then(|v| v.into_iter().next());
        health::collect_snapshot(&plan, last_speed.as_ref())
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn net_run_speed_test(
    app: AppHandle,
    state: State<'_, NetState>,
) -> Result<SpeedTestRecord, String> {
    let db = Arc::clone(&state.db);
    tokio::task::spawn_blocking(move || {
        let plan = db.get_plan();
        let snap = health::collect_snapshot(&plan, None);
        speedtest::run_speed_test(&app, &db, snap.connection_type, snap.link_speed_mbps)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn net_list_speed_tests(state: State<'_, NetState>) -> Result<Vec<SpeedTestRecord>, String> {
    state.db.list_speed_tests(20)
}

#[tauri::command]
pub async fn net_scan_devices(state: State<'_, NetState>) -> Result<Vec<NetworkDevice>, String> {
    let db = Arc::clone(&state.db);
    tokio::task::spawn_blocking(move || {
        let plan = db.get_plan();
        let snap = health::collect_snapshot(&plan, None);
        devices::scan_local_network(&db, snap.ipv4.as_deref())?;
        db.list_devices()
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn net_list_devices(state: State<'_, NetState>) -> Result<Vec<NetworkDevice>, String> {
    state.db.list_devices()
}

#[tauri::command]
pub fn net_set_device_nickname(
    state: State<'_, NetState>,
    mac: String,
    nickname: String,
) -> Result<(), String> {
    state.db.set_device_nickname(&mac, &nickname)
}

#[tauri::command]
pub async fn net_list_active_apps() -> Result<Vec<ActiveNetApp>, String> {
    tokio::task::spawn_blocking(apps::list_active_apps)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn net_get_plan(state: State<'_, NetState>) -> NetPlan {
    state.db.get_plan()
}

#[tauri::command]
pub fn net_set_plan(state: State<'_, NetState>, plan: NetPlan) -> Result<NetPlan, String> {
    state.db.set_plan(&plan)?;
    Ok(plan)
}

#[tauri::command]
pub async fn net_flush_dns() -> Result<String, String> {
    tokio::task::spawn_blocking(|| {
        let out = hidden_cmd("ipconfig")
            .arg("/flushdns")
            .output()
            .map_err(|e| format!("Failed to flush DNS: {e}"))?;
        if out.status.success() {
            Ok("DNS cache flushed successfully.".to_string())
        } else {
            Err("Could not flush DNS cache.".to_string())
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn net_copy_support_summary(state: State<'_, NetState>) -> Result<String, String> {
    let db = Arc::clone(&state.db);
    tokio::task::spawn_blocking(move || {
        let plan = db.get_plan();
        let last = db.list_speed_tests(1).ok().and_then(|v| v.into_iter().next());
        let snap = health::collect_snapshot(&plan, last.as_ref());

        let mut lines = vec![
            "Chaos Suite — Network Diagnostic Summary".to_string(),
            format!("Status: {} ({})", snap.overall_status.to_uppercase(), snap.overall_summary),
            format!(
                "Connection: {} ({}){}",
                snap.connection_type,
                snap.adapter_name,
                snap.link_speed_mbps
                    .map(|s| format!(" @ {s} Mbps"))
                    .unwrap_or_default()
            ),
        ];
        if let Some(ssid) = &snap.wifi_ssid {
            lines.push(format!(
                "Wi-Fi: {} | Signal: {}% | Band: {}",
                ssid,
                snap.wifi_signal_pct.unwrap_or(0),
                snap.wifi_band.as_deref().unwrap_or("Unknown")
            ));
        }
        lines.push(format!(
            "Router Ping: {} | Internet Ping (1.1.1.1): {} | Jitter: {} | Loss: {}% | DNS: {}",
            snap.router_ping_ms.map(|v| format!("{v} ms")).unwrap_or_else(|| "N/A".into()),
            snap.internet_ping_ms.map(|v| format!("{v} ms")).unwrap_or_else(|| "N/A".into()),
            snap.jitter_ms.map(|v| format!("{v} ms")).unwrap_or_else(|| "N/A".into()),
            snap.packet_loss_pct,
            snap.dns_ms.map(|v| format!("{v} ms")).unwrap_or_else(|| "N/A".into()),
        ));
        if let Some(t) = last {
            lines.push(format!(
                "Last Speed Test: {:.1} Mbps down / {:.1} Mbps up ({:.1} ms ping)",
                t.download_mbps, t.upload_mbps, t.ping_ms
            ));
        }
        let summary = lines.join("\n");
        let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
        clipboard.set_text(&summary).map_err(|e| e.to_string())?;
        Ok(summary)
    })
    .await
    .map_err(|e| e.to_string())?
}
