#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;
use std::process::Command;
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use sysinfo::{ProcessesToUpdate, System};
use rusty_leveldb::{Options, DB, LdbIterator};
use std::env;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::sync::{Mutex, OnceLock};
use tauri_plugin_updater::UpdaterExt;
use tauri::{AppHandle, Emitter};
use serde_json::Value;

// ----------------------------------------------------
// HTTP client ที่ใช้ร่วมกันทั้งแอป (สร้างครั้งเดียว)
// ----------------------------------------------------
static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

fn http_client() -> &'static reqwest::Client {
    HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .connect_timeout(Duration::from_secs(3))
            .user_agent(concat!("SIRU-Multi-Launcher/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

// ----------------------------------------------------
// Cache ของ Steam / Discord (มี TTL + ตรวจบัญชีล่าสุด)
// ----------------------------------------------------
#[derive(Clone)]
struct SteamCacheEntry {
    steam_id: String,
    name: String,
    avatar: Option<String>,
    avatar_checked_at: Option<Instant>,
}

#[derive(Clone)]
struct DiscordCacheEntry {
    name: String,
    avatar: Option<String>,
    checked_at: Instant,
    failed: bool,
}

static STEAM_CACHE: Mutex<Option<SteamCacheEntry>> = Mutex::new(None);
static DISCORD_CACHE: Mutex<Option<DiscordCacheEntry>> = Mutex::new(None);

const DISCORD_TTL: Duration = Duration::from_secs(300);
const DISCORD_FAIL_TTL: Duration = Duration::from_secs(30);
const STEAM_AVATAR_RETRY: Duration = Duration::from_secs(60);
const DISCORD_CLIENT_ID: &str = "1491799174776098962";

#[derive(Serialize)]
struct ServerStatus {
    success: bool,
    players_count: usize,
    max_clients: String,
    game_build: String,
    pure_level: String,
    icon: Option<String>,
    message: Option<String>,
}

impl ServerStatus {
    fn unavailable(message: &str) -> Self {
        Self {
            success: false,
            players_count: 0,
            max_clients: "?".to_string(),
            game_build: "default".to_string(),
            pure_level: "0".to_string(),
            icon: None,
            message: Some(message.to_string()),
        }
    }
}

#[derive(Serialize)]
struct ActionResponse {
    success: bool,
    message: String,
}

// ----------------------------------------------------
// Helpers
// ----------------------------------------------------
fn lock_or_recover<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn json_to_string(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// ตรวจและ normalize ที่อยู่เซิร์ฟเวอร์: อนุญาตเฉพาะ hostname/IP + optional port
fn normalize_target(ip: &str) -> Option<String> {
    let trimmed = ip.trim();
    if trimmed.is_empty() || trimmed.len() > 253 {
        return None;
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
    {
        return None;
    }

    let target = if trimmed.contains(':') {
        trimmed.to_string()
    } else {
        format!("{}:30120", trimmed)
    };

    if let Some((_, port)) = target.rsplit_once(':') {
        if port.is_empty() || port.len() > 5 || !port.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        match port.parse::<u16>() {
            Ok(p) if p > 0 => {}
            _ => return None,
        }
    }

    Some(target)
}

/// FiveM ส่ง icon มาเป็น base64 — ตรวจรูปแบบและจำกัดขนาดก่อนเก็บ
/// รองรับ GIF/APNG/WebP ได้เพราะตรวจ MIME ฝั่ง frontend จาก magic bytes
fn sanitize_icon(raw: Option<&str>) -> Option<String> {
    let value = raw?;
    if value.is_empty() || value.len() > 1_500_000 {
        return None;
    }
    if !value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
    {
        return None;
    }
    Some(value.to_string())
}

fn steam_path_from_registry() -> Option<String> {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let key = hkcu.open_subkey("Software\\Valve\\Steam").ok()?;
    key.get_value::<String, _>("SteamPath")
        .ok()
        .filter(|path| !path.trim().is_empty())
}

fn steam_auto_login_user() -> Option<String> {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let key = hkcu.open_subkey("Software\\Valve\\Steam").ok()?;
    key.get_value::<String, _>("AutoLoginUser")
        .ok()
        .filter(|name| !name.trim().is_empty())
}

// ----------------------------------------------------
// Steam loginusers.vdf parser
// ----------------------------------------------------
#[derive(Default, Clone, Debug)]
struct SteamLoginUser {
    steam_id: String,
    persona_name: Option<String>,
    account_name: Option<String>,
    most_recent: bool,
    timestamp: u64,
}

/// ดึง token ที่อยู่ในเครื่องหมายคำพูดของ VDF (รองรับ escaped quote)
fn parse_quoted_tokens(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut escaped = false;

    for ch in line.chars() {
        if in_quotes {
            if escaped {
                current.push(ch);
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                tokens.push(std::mem::take(&mut current));
                in_quotes = false;
            } else {
                current.push(ch);
            }
        } else if ch == '"' {
            in_quotes = true;
        }
    }

    tokens
}

/// parse loginusers.vdf เป็นรายการบัญชี
/// สำคัญ: ต้องอ่านครบทุก field ของแต่ละ block ก่อนตัดสิน
/// เพราะลำดับของ MostRecent / PersonaName ในไฟล์อาจสลับกันได้
fn parse_steam_login_users(vdf: &str) -> Vec<SteamLoginUser> {
    let mut users: Vec<SteamLoginUser> = Vec::new();
    let mut current: Option<SteamLoginUser> = None;

    for raw_line in vdf.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if !line.starts_with('"') {
            continue;
        }

        let tokens = parse_quoted_tokens(line);
        if tokens.is_empty() {
            continue;
        }

        // ขึ้น block ผู้ใช้ใหม่เมื่อเจอ SteamID64 แบบบรรทัดเดียว
        if tokens.len() == 1 && tokens[0].starts_with("7656") && tokens[0].len() >= 17 {
            if let Some(user) = current.take() {
                users.push(user);
            }
            current = Some(SteamLoginUser {
                steam_id: tokens[0].clone(),
                ..Default::default()
            });
            continue;
        }

        if let Some(user) = current.as_mut() {
            if tokens.len() >= 2 {
                // Steam บางเวอร์ชันใช้คีย์ตัวพิมพ์เล็ก (timestamp) และอาจไม่มี MostRecent
                let key = tokens[0].as_str();
                if key.eq_ignore_ascii_case("PersonaName") {
                    user.persona_name = Some(tokens[1].clone());
                } else if key.eq_ignore_ascii_case("AccountName") {
                    user.account_name = Some(tokens[1].clone());
                } else if key.eq_ignore_ascii_case("MostRecent") {
                    user.most_recent = tokens[1].trim() == "1";
                } else if key.eq_ignore_ascii_case("Timestamp") {
                    user.timestamp = tokens[1].trim().parse().unwrap_or(0);
                }
            }
        }
    }

    if let Some(user) = current.take() {
        users.push(user);
    }

    users
}

/// เลือกบัญชีที่ล็อกอินล่าสุดจริง:
/// 1) MostRecent=1 ที่ Timestamp มากที่สุด
/// 2) Timestamp มากที่สุด (บัญชีที่ล็อกอินล่าสุด)
/// 3) ถ้าไม่มี timestamp ให้ดู AutoLoginUser จาก registry
/// 4) สุดท้ายเลือกบัญชีสุดท้ายในไฟล์
fn pick_steam_user<'a>(
    users: &'a [SteamLoginUser],
    auto_login: Option<&str>,
) -> Option<&'a SteamLoginUser> {
    if let Some(user) = users
        .iter()
        .filter(|user| user.most_recent)
        .max_by_key(|user| user.timestamp)
    {
        return Some(user);
    }

    if let Some(user) = users.iter().max_by_key(|user| user.timestamp) {
        if user.timestamp > 0 {
            return Some(user);
        }
    }

    if let Some(account_name) = auto_login {
        if let Some(user) = users.iter().find(|user| {
            user.account_name
                .as_deref()
                .map(|name| name.eq_ignore_ascii_case(account_name))
                .unwrap_or(false)
        }) {
            return Some(user);
        }
    }

    users.last()
}

async fn fetch_steam_avatar(steam_id: &str) -> Option<String> {
    if steam_id.is_empty() || !steam_id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }

    let url = format!("https://steamcommunity.com/profiles/{}/?xml=1", steam_id);
    let response = http_client().get(&url).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let text = response.text().await.ok()?;

    let start_tag = "<avatarFull><![CDATA[";
    let end_tag = "]]></avatarFull>";
    let start = text.find(start_tag)? + start_tag.len();
    let rest = &text[start..];
    let end = rest.find(end_tag)?;
    let avatar = rest[..end].trim();
    if avatar.is_empty() {
        None
    } else {
        Some(avatar.to_string())
    }
}

// ----------------------------------------------------
// Discord IPC (async + timeout ไม่บล็อก runtime thread)
// ----------------------------------------------------
#[cfg(windows)]
async fn get_discord_user(client_id: &str) -> Option<(String, String)> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::windows::named_pipe::ClientOptions;

    let payload = format!(r#"{{"v": 1, "client_id": "{}"}}"#, client_id);
    let mut buffer = Vec::with_capacity(8 + payload.len());
    buffer.extend_from_slice(&0u32.to_le_bytes()); // Opcode 0 = Handshake
    buffer.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    buffer.extend_from_slice(payload.as_bytes());

    let mut pipe = ClientOptions::new()
        .open(r"\\.\pipe\discord-ipc-0")
        .ok()?;

    let body = tokio::time::timeout(Duration::from_secs(2), async {
        pipe.write_all(&buffer).await.ok()?;

        let mut header = [0u8; 8];
        pipe.read_exact(&mut header).await.ok()?;
        let length = u32::from_le_bytes(header[4..8].try_into().ok()?) as usize;
        if length > 1024 * 1024 {
            return None;
        }

        let mut body = vec![0u8; length];
        pipe.read_exact(&mut body).await.ok()?;
        Some(body)
    })
    .await
    .ok()??;

    let json_str = String::from_utf8_lossy(&body);
    let parsed: Value = serde_json::from_str(&json_str).ok()?;

    if parsed["evt"] == "READY" {
        let user = &parsed["data"]["user"];
        let username = user["username"].as_str().unwrap_or("Unknown").to_string();
        let id = user["id"].as_str().unwrap_or("");
        let avatar = user["avatar"].as_str().unwrap_or("");

        let avatar_url = if !id.is_empty() && !avatar.is_empty() {
            format!(
                "https://cdn.discordapp.com/avatars/{}/{}.png?size=128",
                id, avatar
            )
        } else {
            String::new()
        };

        return Some((username, avatar_url));
    }

    None
}

#[cfg(not(windows))]
async fn get_discord_user(_client_id: &str) -> Option<(String, String)> {
    None
}

// ----------------------------------------------------
// Commands
// ----------------------------------------------------
#[tauri::command]
async fn check_server(ip: String) -> ServerStatus {
    let Some(target_ip) = normalize_target(&ip) else {
        return ServerStatus::unavailable("ที่อยู่เซิร์ฟเวอร์ไม่ถูกต้อง");
    };

    let client = http_client();
    let dynamic_url = format!("http://{}/dynamic.json", target_ip);
    let info_url = format!("http://{}/info.json", target_ip);

    // ยิงพร้อมกัน ลดเวลารอจาก worst case 10s เหลือ 5s
    let (dynamic_res, info_res) = tokio::join!(
        client.get(&dynamic_url).send(),
        client.get(&info_url).send()
    );

    let Ok(info_res) = info_res else {
        return ServerStatus::unavailable("Server unreachable");
    };
    if !info_res.status().is_success() {
        return ServerStatus::unavailable("Server unreachable");
    }
    let Ok(info_data) = info_res.json::<Value>().await else {
        return ServerStatus::unavailable("Invalid server response");
    };

    // dynamic.json เบามากและมีจำนวนผู้เล่นอยู่แล้ว
    // ถ้าเซิร์ฟเวอร์เก่าไม่รองรับ ค่อย fallback ไป players.json
    let mut players_count: Option<usize> = None;
    let mut dynamic_max: Option<String> = None;

    if let Ok(dynamic_res) = dynamic_res {
        if dynamic_res.status().is_success() {
            if let Ok(dynamic_data) = dynamic_res.json::<Value>().await {
                if let Some(clients) = dynamic_data["clients"].as_u64() {
                    players_count = Some(clients as usize);
                }
                dynamic_max = json_to_string(&dynamic_data["sv_maxclients"]);
            }
        }
    }

    if players_count.is_none() {
        let players_url = format!("http://{}/players.json", target_ip);
        if let Ok(response) = client.get(&players_url).send().await {
            if response.status().is_success() {
                if let Ok(Value::Array(players)) = response.json::<Value>().await {
                    players_count = Some(players.len());
                }
            }
        }
    }

    let Some(players_count) = players_count else {
        return ServerStatus::unavailable("Server unreachable");
    };

    let max_clients = json_to_string(&info_data["vars"]["sv_maxClients"])
        .or(dynamic_max)
        .unwrap_or_else(|| "?".to_string());
    let max_clients = if !max_clients.is_empty()
        && max_clients.chars().all(|c| c.is_ascii_digit())
    {
        max_clients
    } else {
        "?".to_string()
    };

    let game_build = json_to_string(&info_data["vars"]["sv_enforceGameBuild"])
        .unwrap_or_else(|| "default".to_string());
    let game_build = if !game_build.is_empty() && game_build.chars().all(|c| c.is_ascii_digit()) {
        game_build
    } else {
        "default".to_string()
    };

    let pure_level = json_to_string(&info_data["vars"]["sv_pureLevel"])
        .unwrap_or_else(|| "0".to_string());
    let pure_level = if matches!(pure_level.as_str(), "0" | "1" | "2") {
        pure_level
    } else {
        "0".to_string()
    };

    let icon = sanitize_icon(info_data["icon"].as_str());

    ServerStatus {
        success: true,
        players_count,
        max_clients,
        game_build,
        pure_level,
        icon,
        message: None,
    }
}

fn is_game_running_now() -> bool {
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);

    sys.processes().values().any(|process| {
        let name = process.name().to_string_lossy().to_lowercase();
        name == "fivem.exe"
            || name == "redm.exe"
            || name == "fivem_gtaprocess.exe"
            || (name.starts_with("fivem_b") && name.ends_with(".exe"))
    })
}

#[tauri::command(async)]
fn is_game_running() -> bool {
    is_game_running_now()
}

#[tauri::command]
async fn check_prerequisites() -> Result<Value, String> {
    let (steam_running, discord_running_process) = tauri::async_runtime::spawn_blocking(|| {
        let mut sys = System::new();
        sys.refresh_processes(ProcessesToUpdate::All, true);

        let mut steam = false;
        let mut discord = false;
        for process in sys.processes().values() {
            let name = process.name().to_string_lossy().to_lowercase();
            if name == "steam.exe" {
                steam = true;
            }
            if name == "discord.exe" {
                discord = true;
            }
        }
        (steam, discord)
    })
    .await
    .unwrap_or((false, false));

    // --- Steam ---
    let mut steam_name = "Not Running".to_string();
    let mut steam_avatar: Option<String> = None;

    if steam_running {
        let vdf_data = steam_path_from_registry().and_then(|steam_path| {
            let vdf_path = PathBuf::from(steam_path).join("config/loginusers.vdf");
            fs::read_to_string(vdf_path).ok()
        });

        let users = vdf_data
            .as_deref()
            .map(parse_steam_login_users)
            .unwrap_or_default();
        let auto_login = steam_auto_login_user();
        let picked = pick_steam_user(&users, auto_login.as_deref()).cloned();

        if let Some(user) = picked {
            let display_name = user
                .persona_name
                .clone()
                .filter(|name| !name.trim().is_empty())
                .or_else(|| {
                    user.account_name
                        .clone()
                        .filter(|name| !name.trim().is_empty())
                })
                .unwrap_or_else(|| "Running".to_string());

            let steam_id = user.steam_id.clone();

            let (cached_avatar, needs_avatar) = {
                let cache = lock_or_recover(&STEAM_CACHE);
                match cache.as_ref() {
                    Some(entry) if entry.steam_id == steam_id => {
                        let needs = entry.avatar.is_none()
                            && entry
                                .avatar_checked_at
                                .is_none_or(|checked| checked.elapsed() >= STEAM_AVATAR_RETRY);
                        (entry.avatar.clone(), needs)
                    }
                    _ => (None, true),
                }
            };

            steam_name = display_name;
            steam_avatar = cached_avatar;

            if needs_avatar {
                if let Some(avatar) = fetch_steam_avatar(&steam_id).await {
                    steam_avatar = Some(avatar);
                }

                let mut cache = lock_or_recover(&STEAM_CACHE);
                *cache = Some(SteamCacheEntry {
                    steam_id,
                    name: steam_name.clone(),
                    avatar: steam_avatar.clone(),
                    avatar_checked_at: Some(Instant::now()),
                });
            } else {
                let mut cache = lock_or_recover(&STEAM_CACHE);
                if let Some(entry) = cache.as_mut() {
                    if entry.steam_id == steam_id {
                        entry.name = steam_name.clone();
                    }
                }
            }
        } else {
            // parse ไม่ได้ -> ใช้ cache เดิม ถ้ามี
            let cache = lock_or_recover(&STEAM_CACHE);
            if let Some(entry) = cache.as_ref() {
                steam_name = entry.name.clone();
                steam_avatar = entry.avatar.clone();
            } else {
                steam_name = "Running".to_string();
            }
        }
    } else {
        *lock_or_recover(&STEAM_CACHE) = None;
    }

    // --- Discord ---
    let mut discord_name = "Not Running".to_string();
    let mut discord_avatar: Option<String> = None;
    let mut discord_running = false;

    if discord_running_process {
        let cached = {
            let cache = lock_or_recover(&DISCORD_CACHE);
            cache
                .as_ref()
                .filter(|entry| {
                    let ttl = if entry.failed {
                        DISCORD_FAIL_TTL
                    } else {
                        DISCORD_TTL
                    };
                    entry.checked_at.elapsed() < ttl
                })
                .cloned()
        };

        if let Some(entry) = cached {
            discord_running = true;
            discord_name = entry.name;
            discord_avatar = entry.avatar;
        } else if let Some((name, avatar)) = get_discord_user(DISCORD_CLIENT_ID).await {
            discord_running = true;
            discord_name = name.clone();
            if !avatar.is_empty() {
                discord_avatar = Some(avatar.clone());
            }

            let mut cache = lock_or_recover(&DISCORD_CACHE);
            *cache = Some(DiscordCacheEntry {
                name,
                avatar: discord_avatar.clone(),
                checked_at: Instant::now(),
                failed: false,
            });
        } else {
            discord_running = true;

            let (name, avatar) = {
                let cache = lock_or_recover(&DISCORD_CACHE);
                match cache.as_ref() {
                    Some(entry) => (entry.name.clone(), entry.avatar.clone()),
                    None => ("Running".to_string(), None),
                }
            };

            discord_name = name.clone();
            discord_avatar = avatar.clone();

            let mut cache = lock_or_recover(&DISCORD_CACHE);
            *cache = Some(DiscordCacheEntry {
                name,
                avatar,
                checked_at: Instant::now(),
                failed: true,
            });
        }
    } else {
        *lock_or_recover(&DISCORD_CACHE) = None;
    }

    Ok(serde_json::json!({
        "success": true,
        "steamRunning": steam_running,
        "steamName": steam_name,
        "steamAvatar": steam_avatar,
        "discordRunning": discord_running,
        "discordName": discord_name,
        "discordAvatar": discord_avatar
    }))
}

fn inject_player_name(mode: &str, player_name: &str) {
    let local_app_data = env::var("LOCALAPPDATA").unwrap_or_default();
    if local_app_data.is_empty() {
        return;
    }

    let folder_name = if mode == "redm" { "RedM" } else { "FiveM" };
    let db_path: PathBuf = [
        local_app_data.as_str(),
        folder_name,
        &format!("{}.app", folder_name),
        "data",
        "nui-storage",
        "Local Storage",
        "leveldb",
    ]
    .iter()
    .collect();

    if !db_path.exists() {
        return;
    }

    let opt = Options {
        create_if_missing: false,
        ..Default::default()
    };

    if let Ok(mut db) = DB::open(&db_path, opt) {
        let mut target_key = b"_https://nui-game-internal\x00\x01nickOverride".to_vec();

        if let Ok(mut iter) = db.new_iter() {
            iter.seek_to_first();
            let mut key = vec![];
            let mut value = vec![];
            while iter.current(&mut key, &mut value) {
                let key_str = String::from_utf8_lossy(&key);
                if key_str.contains("nickOverride") {
                    target_key = key.clone();
                    break;
                }
                if !iter.advance() {
                    break;
                }
            }
        }

        if player_name.trim().is_empty() {
            let _ = db.delete(&target_key);
        } else {
            let mut value = vec![0x01];
            value.extend_from_slice(player_name.trim().as_bytes());
            let _ = db.put(&target_key, &value);
        }

        let _ = db.flush();
    }
}

fn inject_game_build(mode: &str, build: &str) {
    let build = build.trim();
    let is_default = build.is_empty() || build == "default";
    let is_valid_build = build.chars().all(|c| c.is_ascii_digit()) && build.len() <= 5;

    if !is_default && !is_valid_build {
        return;
    }

    let local_app_data = env::var("LOCALAPPDATA").unwrap_or_default();
    if local_app_data.is_empty() {
        return;
    }

    let folder_name = if mode == "redm" { "RedM" } else { "FiveM" };
    let ini_path: PathBuf = [
        local_app_data.as_str(),
        folder_name,
        &format!("{}.app", folder_name),
        "CitizenFX.ini",
    ]
    .iter()
    .collect();

    if !ini_path.exists() {
        return;
    }

    if let Ok(content) = fs::read_to_string(&ini_path) {
        let newline = if content.contains("\r\n") { "\r\n" } else { "\n" };
        let mut new_content = String::with_capacity(content.len() + 32);
        let mut found = false;

        for line in content.lines() {
            if line.trim_start().starts_with("SavedBuildNumber") {
                found = true;
                // ค่า default = ลบบรรทัดเดิมทิ้ง ไม่ให้ค้างจากเซิร์ฟเวอร์เก่า
                if !is_default {
                    new_content.push_str(&format!("SavedBuildNumber={}{}", build, newline));
                }
            } else {
                new_content.push_str(line);
                new_content.push_str(newline);
            }
        }

        if !found && !is_default {
            new_content.push_str(&format!("SavedBuildNumber={}{}", build, newline));
        }

        let _ = fs::write(&ini_path, new_content);
    }
}

#[tauri::command(async)]
fn launch_game(
    ip: String,
    mode: String,
    pure_level: String,
    player_name: String,
    game_build: String,
    cl2_mode: bool,
) -> ActionResponse {
    let Some(target_ip) = normalize_target(&ip) else {
        return ActionResponse {
            success: false,
            message: "ไอพีเซิร์ฟเวอร์ไม่ถูกต้อง".to_string(),
        };
    };

    let mode = match mode.as_str() {
        "fivem" => "fivem",
        "redm" => "redm",
        _ => {
            return ActionResponse {
                success: false,
                message: "ไม่รู้จักประเภทเกม".to_string(),
            }
        }
    };

    let pure_level = match pure_level.trim() {
        "1" => Some("1"),
        "2" => Some("2"),
        _ => None,
    };

    let game_build = game_build.trim();
    let game_build = if game_build.is_empty()
        || game_build == "default"
        || !(game_build.chars().all(|c| c.is_ascii_digit()) && game_build.len() <= 5)
    {
        "default"
    } else {
        game_build
    };

    let player_name: String = player_name
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    let player_name = player_name.trim();

    // เขียนโปรไฟล์เฉพาะตอนเกมปิดอยู่ เพื่อไม่ให้ LevelDB ถูกล็อก/เสียหาย
    let game_running = is_game_running_now();
    if !game_running {
        inject_player_name(mode, player_name);
        inject_game_build(mode, game_build);
        std::thread::sleep(Duration::from_millis(150));
    }

    if cl2_mode && mode == "fivem" {
        let local_app_data = match env::var("LOCALAPPDATA") {
            Ok(value) if !value.is_empty() => value,
            _ => {
                return ActionResponse {
                    success: false,
                    message: "ไม่พบ LOCALAPPDATA".to_string(),
                }
            }
        };

        let fivem_exe = PathBuf::from(&local_app_data)
            .join("FiveM")
            .join("FiveM.exe");

        if !fivem_exe.exists() {
            return ActionResponse {
                success: false,
                message: "ไม่พบ FiveM.exe ใน %localappdata%\\FiveM\\".to_string(),
            };
        }

        let mut command = Command::new(&fivem_exe);
        if let Some(dir) = fivem_exe.parent() {
            command.current_dir(dir);
        }
        command.arg("-cl2");
        if let Some(level) = pure_level {
            command.arg(format!("-pure_{}", level));
        }
        command.arg("+connect").arg(&target_ip);
        command.creation_flags(0x08000000);

        return match command.spawn() {
            Ok(_) => ActionResponse {
                success: true,
                message: "Game launching via CL2...".to_string(),
            },
            Err(e) => ActionResponse {
                success: false,
                message: format!("ไม่สามารถเปิด FiveM CL2: {}", e),
            },
        };
    }

    let protocol = if mode == "redm" { "redm" } else { "fivem" };
    let mut connect_url = format!("{}://connect/{}", protocol, target_ip);

    if let Some(level) = pure_level {
        connect_url.push_str(&format!("?pure_{}", level));
    }

    let temp_dir = env::temp_dir();
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let url_file_path = temp_dir.join(format!("siru_connect_{}.url", timestamp));

    let url_content = format!("[InternetShortcut]\r\nURL={}\r\n", connect_url);

    if let Err(e) = fs::write(&url_file_path, url_content) {
        return ActionResponse {
            success: false,
            message: format!("Failed to create shortcut: {}", e),
        };
    }

    match Command::new("explorer.exe").arg(&url_file_path).spawn() {
        Ok(_) => {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(3));
                let _ = fs::remove_file(url_file_path);
            });
            ActionResponse {
                success: true,
                message: "Game launching...".to_string(),
            }
        }
        Err(e) => {
            let _ = fs::remove_file(url_file_path);
            ActionResponse {
                success: false,
                message: format!("Failed to launch explorer: {}", e),
            }
        }
    }
}

#[tauri::command(async)]
fn clear_game_cache(mode: String) -> ActionResponse {
    if is_game_running_now() {
        return ActionResponse {
            success: false,
            message: "กรุณาปิดเกมก่อนทำการล้างแคชครับ!".to_string(),
        };
    }

    let local_app_data = env::var("LOCALAPPDATA").unwrap_or_default();
    if local_app_data.is_empty() {
        return ActionResponse {
            success: false,
            message: "ไม่พบ LocalAppData".to_string(),
        };
    }

    let folder_name = if mode == "redm" { "RedM" } else { "FiveM" };
    let data_path: PathBuf = [
        local_app_data.as_str(),
        folder_name,
        &format!("{}.app", folder_name),
        "data",
    ]
    .iter()
    .collect();

    if !data_path.exists() {
        return ActionResponse {
            success: false,
            message: format!("ไม่พบโฟลเดอร์เกม {} ในเครื่องครับ", folder_name),
        };
    }

    let folders_to_delete = ["cache", "server-cache", "server-cache-priv"];
    let mut deleted_count = 0;
    let mut failed_count = 0;

    for folder in folders_to_delete.iter() {
        let target_path = data_path.join(folder);
        if target_path.exists() {
            match fs::remove_dir_all(&target_path) {
                Ok(_) => deleted_count += 1,
                Err(_) => failed_count += 1,
            }
        }
    }

    if deleted_count > 0 {
        ActionResponse {
            success: true,
            message: format!(
                "ล้างแคชสำเร็จ! เคลียร์พื้นที่ไปได้ {} ส่วน",
                deleted_count
            ),
        }
    } else if failed_count > 0 {
        ActionResponse {
            success: false,
            message: "ลบแคชไม่สำเร็จ (ไฟล์อาจถูกใช้งานอยู่)".to_string(),
        }
    } else {
        ActionResponse {
            success: true,
            message: "ไม่มีแคชที่ต้องลบ".to_string(),
        }
    }
}

// ล้าง Shader Cache (ต้นเหตุของอาการภาพกระตุก)
#[tauri::command(async)]
fn clear_shaders(mode: String) -> ActionResponse {
    if is_game_running_now() {
        return ActionResponse {
            success: false,
            message: "กรุณาปิดเกมก่อนครับ".to_string(),
        };
    }

    let local_app_data = env::var("LOCALAPPDATA").unwrap_or_default();
    if local_app_data.is_empty() {
        return ActionResponse {
            success: false,
            message: "ไม่พบ LocalAppData".to_string(),
        };
    }

    let folder_name = if mode == "redm" { "RedM" } else { "FiveM" };
    let cache_path: PathBuf = [
        local_app_data.as_str(),
        folder_name,
        &format!("{}.app", folder_name),
        "data",
        "cache",
    ]
    .iter()
    .collect();

    if cache_path.exists() {
        let mut removed_any = false;
        let mut failed_any = false;

        if let Ok(entries) = fs::read_dir(&cache_path) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_lowercase();

                // ป้องกัน: ไม่แตะโฟลเดอร์ subprocess ของเกม
                if name == "subprocess" {
                    continue;
                }

                let path = entry.path();
                let result = if path.is_dir() {
                    fs::remove_dir_all(&path)
                } else {
                    fs::remove_file(&path)
                };

                match result {
                    Ok(_) => removed_any = true,
                    Err(_) => failed_any = true,
                }
            }
        }

        if removed_any {
            return ActionResponse {
                success: true,
                message: if failed_any {
                    "ล้างแคชสำเร็จบางส่วน (บางไฟล์ถูกใช้งานอยู่)".to_string()
                } else {
                    "ล้าง Shader & Temp ไฟล์สำเร็จ! (ยกเว้นไฟล์ระบบสำคัญ)".to_string()
                },
            };
        } else if failed_any {
            return ActionResponse {
                success: false,
                message: "ไม่สามารถลบไฟล์แคชได้ (ไฟล์ถูกใช้งานอยู่)".to_string(),
            };
        }
    }

    ActionResponse {
        success: false,
        message: "ไม่พบไฟล์แคช".to_string(),
    }
}

// ล้างไฟล์ Log และประวัติการเด้ง (คืนพื้นที่ไดรฟ์ C:)
#[tauri::command(async)]
fn clear_logs(mode: String) -> ActionResponse {
    if is_game_running_now() {
        return ActionResponse {
            success: false,
            message: "กรุณาปิดเกมก่อนทำงานนี้ครับ".to_string(),
        };
    }

    let local_app_data = env::var("LOCALAPPDATA").unwrap_or_default();
    if local_app_data.is_empty() {
        return ActionResponse {
            success: false,
            message: "ไม่พบ LocalAppData".to_string(),
        };
    }

    let folder_name = if mode == "redm" { "RedM" } else { "FiveM" };
    let app_path: PathBuf = [
        local_app_data.as_str(),
        folder_name,
        &format!("{}.app", folder_name),
    ]
    .iter()
    .collect();

    let targets = ["logs", "crashes"];
    let mut count = 0;
    let mut failed = 0;

    for target in targets {
        let path = app_path.join(target);
        if path.exists() {
            match fs::remove_dir_all(&path) {
                Ok(_) => {
                    let _ = fs::create_dir_all(&path);
                    count += 1;
                }
                Err(_) => failed += 1,
            }
        }
    }

    if count > 0 {
        ActionResponse {
            success: true,
            message: format!("ลบไฟล์ขยะระบบเรียบร้อย {} ส่วน", count),
        }
    } else if failed > 0 {
        ActionResponse {
            success: false,
            message: "ลบไฟล์ Log ไม่สำเร็จ (ไฟล์อาจถูกใช้งานอยู่)".to_string(),
        }
    } else {
        ActionResponse {
            success: true,
            message: "ไฟล์ Log สะอาดเรียบร้อยดีอยู่แล้วครับ".to_string(),
        }
    }
}

#[tauri::command]
async fn get_changelog() -> Value {
    let url = "https://raw.githubusercontent.com/Shirou-Dev/SIRU-Launcher-Web/refs/heads/main/changelog.json";

    match http_client().get(url).send().await {
        Ok(response) => match response.json::<Value>().await {
            Ok(data) => serde_json::json!({
                "success": true,
                "data": data
            }),
            Err(_) => serde_json::json!({ "success": false }),
        },
        Err(_) => serde_json::json!({ "success": false }),
    }
}

#[tauri::command]
async fn start_update_check(app: AppHandle) -> Result<(), String> {
    let _ = app.emit(
        "update-message",
        serde_json::json!({ "text": "กำลังตรวจสอบอัปเดตจากเซิร์ฟเวอร์...", "progress": 10 }),
    );

    let updater = match app.updater() {
        Ok(updater) => updater,
        Err(_) => {
            let _ = app.emit(
                "update-message",
                serde_json::json!({ "text": "ข้ามการตรวจสอบอัปเดต...", "progress": 100 }),
            );
            let _ = app.emit("update-finished", ());
            return Ok(());
        }
    };

    match updater.check().await {
        Ok(Some(update)) => {
            let _ = app.emit(
                "update-message",
                serde_json::json!({
                    "text": format!("พบเวอร์ชันใหม่ {} กำลังดาวน์โหลด...", update.version),
                    "progress": 20
                }),
            );

            let mut downloaded: u64 = 0;
            let result = update
                .download_and_install(
                    |chunk_length, content_length| {
                        downloaded += chunk_length as u64;
                        if let Some(total) = content_length {
                            if total > 0 {
                                let percent =
                                    20 + ((downloaded as f64 / total as f64) * 79.0) as u32;
                                let _ = app.emit(
                                    "update-message",
                                    serde_json::json!({
                                        "text": "กำลังดาวน์โหลดไฟล์อัปเดต...",
                                        "progress": percent.min(99)
                                    }),
                                );
                            }
                        }
                    },
                    || {
                        let _ = app.emit(
                            "update-message",
                            serde_json::json!({
                                "text": "ดาวน์โหลดเสร็จสิ้น กำลังเตรียมติดตั้ง...",
                                "progress": 100
                            }),
                        );
                    },
                )
                .await;

            match result {
                Ok(_) => {
                    app.restart();
                }
                Err(_) => {
                    let _ = app.emit(
                        "update-message",
                        serde_json::json!({
                            "text": "อัปเดตไม่สำเร็จ ข้ามไปเปิดเกม...",
                            "progress": 100
                        }),
                    );
                }
            }
        }
        Ok(None) => {
            let _ = app.emit(
                "update-message",
                serde_json::json!({ "text": "ระบบพร้อมใช้งาน!", "progress": 100 }),
            );
        }
        Err(_) => {
            let _ = app.emit(
                "update-message",
                serde_json::json!({
                    "text": "ตรวจสอบอัปเดตไม่สำเร็จ ข้ามไปเปิดเกม...",
                    "progress": 100
                }),
            );
        }
    }

    tokio::time::sleep(Duration::from_millis(300)).await;
    let _ = app.emit("update-finished", ());
    Ok(())
}

#[tauri::command]
fn get_app_version(app: tauri::AppHandle) -> String {
    app.package_info().version.to_string()
}

// ระบบซ่อม UI & กระเป๋าค้าง (NUI Resetter)
#[tauri::command(async)]
fn reset_nui_cache(mode: String) -> ActionResponse {
    if is_game_running_now() {
        return ActionResponse {
            success: false,
            message: "กรุณาปิดเกมก่อนซ่อม UI ครับ".to_string(),
        };
    }

    let local_app_data = env::var("LOCALAPPDATA").unwrap_or_default();
    if local_app_data.is_empty() {
        return ActionResponse {
            success: false,
            message: "ไม่พบโฟลเดอร์เกม".to_string(),
        };
    }

    let folder_name = if mode == "redm" { "RedM" } else { "FiveM" };
    let data_path: PathBuf = [
        local_app_data.as_str(),
        folder_name,
        &format!("{}.app", folder_name),
        "data",
    ]
    .iter()
    .collect();

    let mut deleted = 0;
    let mut failed = 0;

    // ลบเฉพาะแคชของหน้าเว็บเบราว์เซอร์เบื้องหลัง (ไม่ลบแมพ)
    let targets = ["nui-storage", "cache/browser"];
    for target in targets {
        let path = data_path.join(target);
        if path.exists() {
            match fs::remove_dir_all(&path) {
                Ok(_) => deleted += 1,
                Err(_) => failed += 1,
            }
        }
    }

    if deleted > 0 {
        ActionResponse {
            success: true,
            message: format!("ซ่อมแซมหน้าต่าง UI สำเร็จ! (ลบแคช {} จุด)", deleted),
        }
    } else if failed > 0 {
        ActionResponse {
            success: false,
            message: "ซ่อม UI ไม่สำเร็จ (ไฟล์อาจถูกใช้งานอยู่)".to_string(),
        }
    } else {
        ActionResponse {
            success: true,
            message: "ไม่พบแคช UI ที่ต้องลบ".to_string(),
        }
    }
}

// ระบบล้างบางเกมค้าง (Force Kill Game Process)
#[tauri::command(async)]
fn force_kill_game() -> ActionResponse {
    const EXACT_TARGETS: &[&str] = &[
        "fivem.exe",
        "redm.exe",
        "gta5.exe",
        "rdr2.exe",
        "fivem_gtaprocess.exe",
        "rockstarservice.exe",
        "subprocess.exe",
    ];

    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);

    let own_pid = std::process::id();
    let mut killed_count = 0;

    for (pid, process) in sys.processes() {
        if pid.as_u32() == own_pid {
            continue;
        }

        let name = process.name().to_string_lossy().to_lowercase();
        let is_beta_fivem = name.starts_with("fivem_b") && name.ends_with(".exe");

        if (EXACT_TARGETS.contains(&name.as_str()) || is_beta_fivem) && process.kill() {
            killed_count += 1;
        }
    }

    if killed_count > 0 {
        ActionResponse {
            success: true,
            message: format!("ปิดโปรแกรมที่ค้างอยู่สำเร็จ {} รายการ!", killed_count),
        }
    } else {
        ActionResponse {
            success: true,
            message: "ระบบสะอาดดี ไม่พบเกมที่ค้างอยู่ครับ".to_string(),
        }
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let window = app.get_webview_window("main").unwrap();

            // 1. ล็อกขนาดหน้าต่าง 800x500 (Logical)
            let _ = window.set_size(tauri::Size::Logical(tauri::LogicalSize {
                width: 800.0,
                height: 500.0,
            }));

            let _ = window.with_webview(|webview| {
                #[cfg(target_os = "windows")]
                unsafe {
                    let _ = webview.controller().SetZoomFactor(1.0);
                }
            });

            Ok(())
        })
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            check_server,
            is_game_running,
            check_prerequisites,
            launch_game,
            clear_game_cache,
            start_update_check,
            get_app_version,
            get_changelog,
            reset_nui_cache,
            force_kill_game,
            clear_shaders,
            clear_logs
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_VDF: &str = r#""users"
{
    "76561198000000001"
    {
        "AccountName"      "old_account"
        "PersonaName"      "Old Name"
        "MostRecent"       "0"
        "Timestamp"        "100"
    }
    "76561198000000002"
    {
        "MostRecent"       "1"
        "AccountName"      "new_account"
        "PersonaName"      "New Name"
        "Timestamp"        "200"
    }
}
"#;

    #[test]
    fn picks_persona_even_when_most_recent_flag_comes_first() {
        let users = parse_steam_login_users(SAMPLE_VDF);
        assert_eq!(users.len(), 2);
        let picked = pick_steam_user(&users, None).expect("user");
        assert_eq!(picked.steam_id, "76561198000000002");
        assert_eq!(picked.persona_name.as_deref(), Some("New Name"));
    }

    #[test]
    fn multiple_most_recent_uses_latest_timestamp() {
        let vdf = r#""users"
{
    "76561198000000001"
    {
        "PersonaName" "A"
        "MostRecent" "1"
        "Timestamp" "100"
    }
    "76561198000000002"
    {
        "PersonaName" "B"
        "MostRecent" "1"
        "Timestamp" "300"
    }
    "76561198000000003"
    {
        "PersonaName" "C"
        "MostRecent" "0"
        "Timestamp" "200"
    }
}
"#;
        let users = parse_steam_login_users(vdf);
        let picked = pick_steam_user(&users, None).expect("user");
        assert_eq!(picked.steam_id, "76561198000000002");
    }

    #[test]
    fn falls_back_to_auto_login_account() {
        let vdf = r#""users"
{
    "76561198000000001"
    {
        "AccountName" "old"
        "PersonaName" "Old"
        "MostRecent" "0"
        "Timestamp" "0"
    }
    "76561198000000002"
    {
        "AccountName" "new"
        "PersonaName" "New"
        "MostRecent" "0"
        "Timestamp" "0"
    }
}
"#;
        let users = parse_steam_login_users(vdf);
        let picked = pick_steam_user(&users, Some("old")).expect("user");
        assert_eq!(picked.steam_id, "76561198000000001");
    }

    #[test]
    fn picks_latest_when_most_recent_is_absent_and_timestamp_is_lowercase() {
        // ตรงกับไฟล์จริงของ Steam บางเวอร์ชัน: ไม่มี MostRecent และใช้ "timestamp" ตัวเล็ก
        let vdf = r#""users"
{
    "76561198000000001"
    {
        "AccountName" "one"
        "PersonaName" "One"
        "timestamp" "500"
    }
    "76561198000000002"
    {
        "AccountName" "two"
        "PersonaName" "Two"
        "timestamp" "100"
    }
}
"#;
        let users = parse_steam_login_users(vdf);
        let picked = pick_steam_user(&users, None).expect("user");
        assert_eq!(picked.steam_id, "76561198000000001");
        assert_eq!(picked.persona_name.as_deref(), Some("One"));
    }

    #[test]
    fn normalize_target_rejects_injection() {
        assert!(normalize_target("1.2.3.4' ; Start-Process calc").is_none());
        assert!(normalize_target("1.2.3.4\n[InternetShortcut]").is_none());
        assert!(normalize_target("1.2.3.4:99999").is_none());
        assert_eq!(normalize_target("1.2.3.4").as_deref(), Some("1.2.3.4:30120"));
        assert_eq!(
            normalize_target("example.com:30120").as_deref(),
            Some("example.com:30120")
        );
    }

    #[test]
    fn sanitize_icon_rejects_html() {
        assert!(sanitize_icon(Some("<img src=x onerror=alert(1)>")).is_none());
        assert_eq!(
            sanitize_icon(Some("iVBORw0KGgo=")),
            Some("iVBORw0KGgo=".to_string())
        );
    }
}

