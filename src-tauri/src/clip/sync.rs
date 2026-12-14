use crate::clip::clipboard::classifier::classify_text;
use crate::clip::clipboard::paste;
use crate::clip::db::{Clip, ClipQuery, Db, NewClip};
use crate::core::ocr;
use base64::Engine as _;
use futures_util::{SinkExt, StreamExt};
use image::ImageFormat;
use once_cell::sync::OnceCell;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::net::{IpAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;

pub const DEFAULT_SYNC_PORT: u16 = 47821;

static SYNC_ENABLED: AtomicBool = AtomicBool::new(true);
static CONNECTED_CLIENTS: AtomicUsize = AtomicUsize::new(0);
static ACTIVE_PORT: AtomicUsize = AtomicUsize::new(DEFAULT_SYNC_PORT as usize);
static BROADCAST_TX: OnceCell<broadcast::Sender<String>> = OnceCell::new();
static LAST_REMOTE_HASH: OnceCell<Mutex<String>> = OnceCell::new();

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipSyncStatus {
    pub enabled: bool,
    pub connected_clients: usize,
    pub lan_ip: Option<String>,
    pub port: u16,
    pub pc_name: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum IncomingMsg {
    Auth {
        token: String,
        #[serde(rename = "deviceName")]
        device_name: Option<String>,
    },
    Clip {
        #[serde(rename = "clipType")]
        clip_type: String,
        text: Option<String>,
        #[serde(rename = "imageBase64")]
        image_base64: Option<String>,
    },
    Ping,
}

fn last_remote_hash_lock() -> &'static Mutex<String> {
    LAST_REMOTE_HASH.get_or_init(|| Mutex::new(String::new()))
}

fn token_path() -> PathBuf {
    crate::core::paths::clip_dir().join("sync_token.txt")
}

fn enabled_path() -> PathBuf {
    crate::core::paths::clip_dir().join("sync_enabled.txt")
}

pub fn get_or_create_token() -> String {
    let path = token_path();
    if let Ok(existing) = fs::read_to_string(&path) {
        let trimmed = existing.trim();
        if trimmed.len() >= 16 {
            return trimmed.to_string();
        }
    }
    let mut bytes = [0u8; 24];
    let _ = getrandom::getrandom(&mut bytes);
    let token = hex::encode(bytes);
    let _ = fs::write(&path, &token);
    token
}

pub fn load_sync_enabled() -> bool {
    let path = enabled_path();
    match fs::read_to_string(&path) {
        Ok(val) => val.trim() != "0",
        Err(_) => true,
    }
}

pub fn is_sync_enabled() -> bool {
    SYNC_ENABLED.load(Ordering::SeqCst)
}

pub fn set_sync_enabled(app: &AppHandle, enabled: bool) -> ClipSyncStatus {
    SYNC_ENABLED.store(enabled, Ordering::SeqCst);
    let _ = fs::write(enabled_path(), if enabled { "1" } else { "0" });
    let status = get_sync_status();
    let _ = app.emit("clip-sync-status", &status);
    status
}

pub fn detect_lan_ip() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    match sock.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_loopback() => Some(ip.to_string()),
        _ => None,
    }
}

pub fn pc_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Chaos Suite PC".to_string())
}

pub fn get_sync_status() -> ClipSyncStatus {
    ClipSyncStatus {
        enabled: is_sync_enabled(),
        connected_clients: CONNECTED_CLIENTS.load(Ordering::SeqCst),
        lan_ip: detect_lan_ip(),
        port: ACTIVE_PORT.load(Ordering::SeqCst) as u16,
        pc_name: pc_name(),
    }
}

pub fn start_sync_server(app: AppHandle, db: Arc<Db>) {
    let enabled = load_sync_enabled();
    SYNC_ENABLED.store(enabled, Ordering::SeqCst);
    let token = get_or_create_token();
    let (tx, _) = broadcast::channel::<String>(32);
    let _ = BROADCAST_TX.set(tx.clone());

    std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
        else {
            crate::logln!("[clip/sync] failed to create tokio runtime");
            return;
        };

        rt.block_on(async move {
            let mut listener = None;
            for offset in 0..5u16 {
                let port = DEFAULT_SYNC_PORT + offset;
                if let Ok(l) = TcpListener::bind(("0.0.0.0", port)).await {
                    ACTIVE_PORT.store(port as usize, Ordering::SeqCst);
                    crate::logln!("[clip/sync] listening on 0.0.0.0:{port}");
                    listener = Some(l);
                    break;
                }
            }
            let Some(listener) = listener else {
                crate::logln!("[clip/sync] failed to bind sync server port");
                return;
            };

            loop {
                match listener.accept().await {
                    Ok((stream, addr)) => {
                        let app_c = app.clone();
                        let db_c = Arc::clone(&db);
                        let token_c = token.clone();
                        let tx_c = tx.clone();
                        tokio::spawn(async move {
                            handle_connection(stream, addr.to_string(), app_c, db_c, token_c, tx_c)
                                .await;
                        });
                    }
                    Err(e) => {
                        crate::logln!("[clip/sync] accept error: {e}");
                        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                    }
                }
            }
        });
    });
}

async fn handle_connection(
    stream: TcpStream,
    peer: String,
    app: AppHandle,
    db: Arc<Db>,
    expected_token: String,
    tx: broadcast::Sender<String>,
) {
    let mut cfg = WebSocketConfig::default();
    cfg.max_message_size = Some(32 * 1024 * 1024);
    cfg.max_frame_size = Some(16 * 1024 * 1024);

    let ws_stream = match tokio_tungstenite::accept_async_with_config(stream, Some(cfg)).await {
        Ok(ws) => ws,
        Err(_) => return,
    };

    let (mut ws_tx, mut ws_rx) = ws_stream.split();

    // First message must be auth within 8 seconds
    let auth_ok = tokio::time::timeout(std::time::Duration::from_secs(8), async {
        while let Some(Ok(msg)) = ws_rx.next().await {
            if let Message::Text(txt) = msg {
                if let Ok(IncomingMsg::Auth { token, device_name }) =
                    serde_json::from_str::<IncomingMsg>(&txt)
                {
                    if token == expected_token {
                        crate::logln!(
                            "[clip/sync] authenticated {} ({peer})",
                            device_name.unwrap_or_else(|| "Android".to_string())
                        );
                        return true;
                    }
                    return false;
                }
            }
        }
        false
    })
    .await
    .unwrap_or(false);

    if !auth_ok {
        let _ = ws_tx.close().await;
        return;
    }

    CONNECTED_CLIENTS.fetch_add(1, Ordering::SeqCst);
    let _ = app.emit("clip-sync-status", get_sync_status());

    // Send hello + recent clips snapshot
    let hello = serde_json::json!({
        "type": "hello",
        "pcName": pc_name(),
    })
    .to_string();
    if ws_tx.send(Message::Text(hello)).await.is_err() {
        CONNECTED_CLIENTS.fetch_sub(1, Ordering::SeqCst);
        let _ = app.emit("clip-sync-status", get_sync_status());
        return;
    }

    // Push recent 12 clips so the phone sees recent PC history immediately
    if is_sync_enabled() {
        let db_snap = Arc::clone(&db);
        if let Ok(recent) = tokio::task::spawn_blocking(move || {
            db_snap.query_clips(ClipQuery {
                limit: Some(12),
                ..Default::default()
            })
        })
        .await
        {
            if let Ok(clips) = recent {
                for clip in clips.into_iter().rev() {
                    if let Some(payload) = serialize_clip_for_wire(&clip, true) {
                        if ws_tx.send(Message::Text(payload)).await.is_err() {
                            break;
                        }
                    }
                }
            }
        }
    }

    let mut rx = tx.subscribe();

    loop {
        tokio::select! {
            bcast = rx.recv() => {
                match bcast {
                    Ok(payload) => {
                        if is_sync_enabled() {
                            if ws_tx.send(Message::Text(payload)).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
            incoming = ws_rx.next() => {
                match incoming {
                    Some(Ok(Message::Text(txt))) => {
                        if let Ok(msg) = serde_json::from_str::<IncomingMsg>(&txt) {
                            match msg {
                                IncomingMsg::Ping => {
                                    let _ = ws_tx.send(Message::Text(r#"{"type":"pong"}"#.to_string())).await;
                                }
                                IncomingMsg::Clip { clip_type, text, image_base64 } => {
                                    if !is_sync_enabled() {
                                        continue;
                                    }
                                    let app_c = app.clone();
                                    let db_c = Arc::clone(&db);
                                    let res = tokio::task::spawn_blocking(move || {
                                        apply_incoming_clip(&app_c, &db_c, &clip_type, text, image_base64)
                                    }).await;
                                    if let Ok(Ok(hash)) = res {
                                        let ack = serde_json::json!({
                                            "type": "ack",
                                            "hash": hash,
                                        }).to_string();
                                        let _ = ws_tx.send(Message::Text(ack)).await;
                                    }
                                }
                                IncomingMsg::Auth { .. } => {}
                            }
                        }
                    }
                    Some(Ok(Message::Ping(data))) => {
                        let _ = ws_tx.send(Message::Pong(data)).await;
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }

    CONNECTED_CLIENTS.fetch_sub(1, Ordering::SeqCst);
    let _ = app.emit("clip-sync-status", get_sync_status());
    crate::logln!("[clip/sync] client disconnected ({peer})");
}

fn apply_incoming_clip(
    app: &AppHandle,
    db: &Arc<Db>,
    clip_type: &str,
    text: Option<String>,
    image_base64: Option<String>,
) -> Result<String, String> {
    let settings = db.get_settings().unwrap_or_default();

    let new_clip = if clip_type == "image" {
        let b64 = image_base64.ok_or_else(|| "Missing imageBase64".to_string())?;
        let raw_bytes = base64::engine::general_purpose::STANDARD
            .decode(b64.trim())
            .map_err(|e| format!("Invalid base64 image: {e}"))?;

        let img = image::load_from_memory(&raw_bytes)
            .map_err(|e| format!("Invalid image data: {e}"))?;
        let width = img.width() as i64;
        let height = img.height() as i64;

        let mut png_bytes = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png_bytes), ImageFormat::Png)
            .map_err(|e| format!("PNG encode failed: {e}"))?;

        let mut hasher = Sha256::new();
        hasher.update(b"image:");
        hasher.update(&png_bytes);
        let hash = hex::encode(hasher.finalize());

        let img_path = db.data_dir.join("images").join(format!("{hash}.png"));
        let thumb_path = db.data_dir.join("thumbs").join(format!("{hash}.png"));
        let _ = fs::write(&img_path, &png_bytes);

        let thumb = img.thumbnail(256, 256);
        let mut thumb_bytes = Vec::new();
        if thumb
            .write_to(&mut std::io::Cursor::new(&mut thumb_bytes), ImageFormat::Png)
            .is_ok()
        {
            let _ = fs::write(&thumb_path, &thumb_bytes);
        }

        NewClip {
            clip_type: "image".to_string(),
            content_text: None,
            content_html: None,
            image_path: Some(img_path.to_string_lossy().to_string()),
            thumb_path: Some(thumb_path.to_string_lossy().to_string()),
            image_width: Some(width),
            image_height: Some(height),
            image_size_bytes: Some(png_bytes.len() as i64),
            file_paths_json: None,
            content_hash: hash,
            source_app: Some("Android Phone".to_string()),
            source_app_path: None,
        }
    } else {
        let content = text.unwrap_or_default();
        if content.trim().is_empty() {
            return Err("Empty text clip".to_string());
        }
        let mut hasher = Sha256::new();
        hasher.update(b"text:");
        hasher.update(content.as_bytes());
        let hash = hex::encode(hasher.finalize());
        let classified = classify_text(&content);

        NewClip {
            clip_type: classified.to_string(),
            content_text: Some(content),
            content_html: None,
            image_path: None,
            thumb_path: None,
            image_width: None,
            image_height: None,
            image_size_bytes: None,
            file_paths_json: None,
            content_hash: hash,
            source_app: Some("Android Phone".to_string()),
            source_app_path: None,
        }
    };

    let hash_out = new_clip.content_hash.clone();
    *last_remote_hash_lock().lock() = hash_out.clone();

    let (saved, is_new) = db.upsert_clip(new_clip, settings.max_history)?;
    let _ = app.emit("clip-added", &saved);

    // Put immediately onto Windows clipboard (write_clip_to_clipboard suppresses monitor echo)
    let _ = paste::write_clip_to_clipboard(&saved, false, None);

    // Trigger OCR for incoming phone screenshots
    if is_new && saved.clip_type == "image" && settings.ocr_enabled {
        if let Some(ref img_path) = saved.image_path {
            let db_clone = Arc::clone(db);
            let app_clone = app.clone();
            let clip_id = saved.id;
            let path_buf = PathBuf::from(img_path);
            std::thread::spawn(move || {
                if let Ok(text) = ocr::extract_text_from_image(&path_buf) {
                    if !text.trim().is_empty() {
                        if let Ok(Some(updated)) = db_clone.update_ocr_text(clip_id, text) {
                            let _ = app_clone.emit("clip-updated", &updated);
                        }
                    }
                }
            });
        }
    }

    Ok(hash_out)
}

pub fn broadcast_clip(clip: &Clip) {
    if !is_sync_enabled() || CONNECTED_CLIENTS.load(Ordering::SeqCst) == 0 {
        return;
    }
    if clip.source_app.as_deref() == Some("Android Phone") {
        return;
    }
    {
        let last = last_remote_hash_lock().lock();
        if *last == clip.content_hash {
            return;
        }
    }
    let Some(tx) = BROADCAST_TX.get().cloned() else {
        return;
    };
    let clip_clone = clip.clone();
    std::thread::spawn(move || {
        if let Some(payload) = serialize_clip_for_wire(&clip_clone, false) {
            let _ = tx.send(payload);
        }
    });
}

fn serialize_clip_for_wire(clip: &Clip, is_history_snapshot: bool) -> Option<String> {
    if clip.clip_type == "image" {
        let path = clip.image_path.as_deref()?;
        let raw = fs::read(path).ok()?;
        // For initial history backlog, skip huge images > 4MB; for live sync, downscale if needed
        let png_bytes = if raw.len() > 2_500_000 {
            if is_history_snapshot && raw.len() > 5_000_000 {
                return None;
            }
            let img = image::load_from_memory(&raw).ok()?;
            let scaled = img.thumbnail(1600, 1600);
            let mut out = Vec::new();
            scaled
                .write_to(&mut std::io::Cursor::new(&mut out), ImageFormat::Png)
                .ok()?;
            out
        } else {
            raw
        };
        let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
        Some(
            serde_json::json!({
                "type": "clip",
                "clipType": "image",
                "imageBase64": b64,
                "width": clip.image_width,
                "height": clip.image_height,
                "hash": clip.content_hash,
                "timestamp": clip.updated_at,
                "sourceApp": clip.source_app,
                "isSnapshot": is_history_snapshot,
            })
            .to_string(),
        )
    } else if let Some(ref text) = clip.content_text {
        if text.trim().is_empty() {
            return None;
        }
        Some(
            serde_json::json!({
                "type": "clip",
                "clipType": clip.clip_type,
                "text": text,
                "hash": clip.content_hash,
                "timestamp": clip.updated_at,
                "sourceApp": clip.source_app,
                "isSnapshot": is_history_snapshot,
            })
            .to_string(),
        )
    } else {
        None
    }
}
