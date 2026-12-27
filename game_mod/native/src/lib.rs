//! `blur_ap.dll` — Native 32-bit Lua 5.1 & Archipelago bridge for Blur (PC v1.2).
//!
//! Loaded from Lua via `require("archipelago.blur_ap")`, which invokes
//! `luaopen_archipelago_blur_ap`, installs the `C_PerkInventory` vtable hook,
//! and registers crash-safe `BlurAP_*` global functions.

mod ap_client;
mod lua_ffi;
mod memory;

use ap_client::ClientCommand;
use lua_ffi::LuaState;
use memory::PerkType;
use std::ffi::c_int;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

static LOG_LOCK: Mutex<()> = Mutex::new(());
static KEY_STATE: Mutex<[bool; 256]> = Mutex::new([false; 256]);

pub fn file_log(msg: &str) {
    let _guard = LOG_LOCK.lock();
    let _ = fs::create_dir_all("amax/log");
    if let Ok(mut fp) = OpenOptions::new()
        .create(true)
        .append(true)
        .open("amax/log/apblur.log")
    {
        let _ = writeln!(fp, "{msg}");
    }
}

unsafe extern "C" fn lua_ap_version(l: *mut LuaState) -> c_int {
    lua_ffi::push_str(l, env!("CARGO_PKG_VERSION"));
    1
}

unsafe extern "C" fn lua_ap_log(l: *mut LuaState) -> c_int {
    if let Some(msg) = lua_ffi::arg_string(l, 1) {
        file_log(&msg);
    }
    0
}

unsafe extern "C" fn lua_ap_connect(l: *mut LuaState) -> c_int {
    let Some(server) = lua_ffi::arg_string(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let Some(slot) = lua_ffi::arg_string(l, 2) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let password = lua_ffi::arg_string(l, 3).unwrap_or_default();
    memory::set_player_display_name(&slot);
    ap_client::send_command(ClientCommand::Connect {
        server,
        slot,
        password,
    });
    lua_ffi::lua_pushboolean(l, 1);
    1
}

unsafe extern "C" fn lua_ap_disconnect(l: *mut LuaState) -> c_int {
    ap_client::send_command(ClientCommand::Disconnect);
    lua_ffi::lua_pushboolean(l, 1);
    1
}

unsafe extern "C" fn lua_ap_status(l: *mut LuaState) -> c_int {
    let st = ap_client::current_status();
    lua_ffi::push_str(l, &st);
    1
}

unsafe extern "C" fn lua_ap_poll_event(l: *mut LuaState) -> c_int {
    match ap_client::poll_event() {
        Some(line) => lua_ffi::push_str(l, &line),
        None => lua_ffi::lua_pushnil(l),
    }
    1
}

unsafe extern "C" fn lua_ap_send_check(l: *mut LuaState) -> c_int {
    let argc = lua_ffi::lua_gettop(l);
    let mut ids = Vec::new();
    for idx in 1..=argc {
        if let Some(id) = lua_ffi::arg_i32(l, idx) {
            ids.push(id as i64);
        }
    }
    if !ids.is_empty() {
        ap_client::send_command(ClientCommand::SendChecks(ids));
    }
    0
}

unsafe extern "C" fn lua_ap_send_goal(l: *mut LuaState) -> c_int {
    ap_client::send_command(ClientCommand::SendGoal);
    lua_ffi::lua_pushboolean(l, 1);
    1
}

unsafe extern "C" fn lua_ap_send_deathlink(l: *mut LuaState) -> c_int {
    let cause = lua_ffi::arg_string(l, 1).unwrap_or_else(|| "Wrecked in Blur".to_string());
    ap_client::send_command(ClientCommand::SendDeathLink { cause });
    lua_ffi::lua_pushboolean(l, 1);
    1
}

unsafe extern "C" fn lua_ap_is_race_ready(l: *mut LuaState) -> c_int {
    lua_ffi::lua_pushboolean(l, if memory::is_race_world_ready() { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_set_player_vehicle(l: *mut LuaState) -> c_int {
    if let Some(idx) = lua_ffi::arg_i32(l, 1) {
        memory::set_player_vehicle_idx(idx);
    }
    0
}

unsafe extern "C" fn lua_ap_set_powerup_enabled(l: *mut LuaState) -> c_int {
    let Some(name) = lua_ffi::arg_string(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let Some(enabled) = lua_ffi::arg_bool(l, 2) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let Some(perk) = PerkType::from_name(&name) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    memory::set_powerup_enabled(perk, enabled);
    lua_ffi::lua_pushboolean(l, 1);
    1
}

unsafe extern "C" fn lua_ap_set_max_item_slots(l: *mut LuaState) -> c_int {
    let slots = lua_ffi::arg_i32(l, 1).unwrap_or(3);
    let applied = memory::set_max_item_slots(slots);
    lua_ffi::lua_pushnumber(l, applied as f64);
    1
}

unsafe extern "C" fn lua_ap_trigger_perk(l: *mut LuaState) -> c_int {
    let Some(veh_idx) = lua_ffi::arg_i32(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let Some(name) = lua_ffi::arg_string(l, 2) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let count = lua_ffi::arg_i32(l, 3).unwrap_or(1);
    let fire_now = lua_ffi::arg_bool(l, 4).unwrap_or(true);
    let Some(perk) = PerkType::from_name(&name) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let ok = memory::trigger_perk(veh_idx, perk, count, fire_now);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_apply_damage(l: *mut LuaState) -> c_int {
    let Some(veh_idx) = lua_ffi::arg_i32(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let Some(dmg) = lua_ffi::arg_i32(l, 2) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let ok = memory::apply_vehicle_damage(veh_idx, dmg);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_repair_damage(l: *mut LuaState) -> c_int {
    let Some(veh_idx) = lua_ffi::arg_i32(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let Some(pts) = lua_ffi::arg_i32(l, 2) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let ok = memory::repair_vehicle_damage(veh_idx, pts);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_wreck_vehicle(l: *mut LuaState) -> c_int {
    let Some(veh_idx) = lua_ffi::arg_i32(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let ok = memory::apply_vehicle_damage(veh_idx, 10000);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_hostile_shock_trap(l: *mut LuaState) -> c_int {
    let player_idx = lua_ffi::arg_i32(l, 1).unwrap_or(0);
    match memory::fire_hostile_shock_trap(player_idx) {
        Some(caster) => {
            file_log(&format!(
                "[Trap] Fired hostile Shock from AI vehicle {caster} against player {player_idx}"
            ));
            lua_ffi::lua_pushboolean(l, 1);
        }
        None => lua_ffi::lua_pushboolean(l, 0),
    }
    1
}

unsafe extern "C" fn lua_ap_phantom_ram_trap(l: *mut LuaState) -> c_int {
    let player_idx = lua_ffi::arg_i32(l, 1).unwrap_or(0);
    let pct = lua_ffi::arg_i32(l, 2).unwrap_or(35);
    match memory::trigger_phantom_ram_trap(player_idx, pct) {
        Some((dmg, cur, max)) => {
            file_log(&format!(
                "[Trap] Phantom Ram ({pct}% + FlipForward): dealt {dmg} dmg to veh {player_idx} (HP was {cur}/{max})"
            ));
            lua_ffi::lua_pushboolean(l, 1);
        }
        None => lua_ffi::lua_pushboolean(l, 0),
    }
    1
}

unsafe extern "C" fn lua_ap_mine_blast_trap(l: *mut LuaState) -> c_int {
    let player_idx = lua_ffi::arg_i32(l, 1).unwrap_or(0);
    let dist_m = lua_ffi::arg_i32(l, 2).map(|v| v as f32).unwrap_or(14.0);
    let ok = memory::spawn_mine_in_face_trap(player_idx, dist_m);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_one_hit_trap(l: *mut LuaState) -> c_int {
    let player_idx = lua_ffi::arg_i32(l, 1).unwrap_or(0);
    match memory::leave_vehicle_at_one_hit(player_idx) {
        Some((dmg, cur, max)) => {
            file_log(&format!(
                "[Trap] 1-Hit Critical HP: dealt {dmg} dmg to veh {player_idx} (HP {cur}/{max} -> 1/{max})"
            ));
            lua_ffi::lua_pushboolean(l, 1);
        }
        None => lua_ffi::lua_pushboolean(l, 0),
    }
    1
}

unsafe extern "C" fn lua_ap_speed_brake_trap(l: *mut LuaState) -> c_int {
    let player_idx = lua_ffi::arg_i32(l, 1).unwrap_or(0);
    let ok = memory::apply_speed_brake_trap(player_idx);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_instant_boost(l: *mut LuaState) -> c_int {
    let player_idx = lua_ffi::arg_i32(l, 1).unwrap_or(0);
    let ok = memory::apply_instant_boost_assist(player_idx);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_instant_shield(l: *mut LuaState) -> c_int {
    let player_idx = lua_ffi::arg_i32(l, 1).unwrap_or(0);
    let ok = memory::apply_instant_shield_assist(player_idx);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_instant_repair(l: *mut LuaState) -> c_int {
    let player_idx = lua_ffi::arg_i32(l, 1).unwrap_or(0);
    let ok = memory::apply_instant_repair_assist(player_idx);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_grant_bonus_perk(l: *mut LuaState) -> c_int {
    let player_idx = lua_ffi::arg_i32(l, 1).unwrap_or(0);
    let Some(perk_name) = lua_ffi::arg_string(l, 2) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let Some(perk) = PerkType::from_name(&perk_name) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let ok = memory::grant_bonus_powerup_to_slot(player_idx, perk);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_grant_race_fans(l: *mut LuaState) -> c_int {
    let player_idx = lua_ffi::arg_i32(l, 1).unwrap_or(0);
    let fans = lua_ffi::arg_i32(l, 2).unwrap_or(0);
    let ok = memory::grant_in_race_fans(player_idx, fans);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_grant_career_fans(l: *mut LuaState) -> c_int {
    let fans = lua_ffi::arg_i32(l, 1).unwrap_or(0);
    let ok = memory::grant_career_total_fans(fans);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_key_pressed(l: *mut LuaState) -> c_int {
    let Some(vk) = lua_ffi::arg_i32(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    if !(0..256).contains(&vk) {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    }
    let down = (GetAsyncKeyState(vk) as u16 & 0x8000) != 0;
    let mut edge = false;
    if let Ok(mut guard) = KEY_STATE.lock() {
        let was_down = guard[vk as usize];
        guard[vk as usize] = down;
        edge = down && !was_down;
    }
    lua_ffi::lua_pushboolean(l, if edge { 1 } else { 0 });
    1
}

fn sanitize_filename(raw: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() {
        "default".to_string()
    } else {
        s
    }
}

fn session_file_path(room_key: &str) -> PathBuf {
    let dir = PathBuf::from("amax/plugins/archipelago/sessions");
    let _ = fs::create_dir_all(&dir);
    dir.join(format!("{}.txt", sanitize_filename(room_key)))
}

unsafe extern "C" fn lua_ap_get_processed_index(l: *mut LuaState) -> c_int {
    let key = lua_ffi::arg_string(l, 1).unwrap_or_else(|| "default".to_string());
    let idx = fs::read_to_string(session_file_path(&key))
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(-1);
    lua_ffi::lua_pushnumber(l, idx as f64);
    1
}

unsafe extern "C" fn lua_ap_set_processed_index(l: *mut LuaState) -> c_int {
    let Some(key) = lua_ffi::arg_string(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let Some(idx) = lua_ffi::arg_i32(l, 2) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let ok = fs::write(session_file_path(&key), format!("{idx}\n")).is_ok();
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

const DEFAULT_CFG_TEMPLATE: &str = "\
# apBlur — Archipelago Connection Config
# Edit server/slot/password below (or press F4 in-game to reconnect after saving).
server=localhost:38281
slot=Player1
password=
auto_connect=1
debug_hotkeys=0
";

fn ensure_config_file() -> PathBuf {
    let dir = PathBuf::from("amax/plugins/archipelago");
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("connection.cfg");
    if !path.exists() {
        let _ = fs::write(&path, DEFAULT_CFG_TEMPLATE);
    }
    path
}

fn load_parsed_config() -> (String, String, String, bool, bool) {
    let path = ensure_config_file();
    let mut server = "localhost:38281".to_string();
    let mut slot = "Player1".to_string();
    let mut password = String::new();
    let mut auto_connect = true;
    let mut debug_hotkeys = false;

    if let Ok(contents) = fs::read_to_string(path) {
        for raw_line in contents.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim();
                match key.as_str() {
                    "server" | "host" => server = val.to_string(),
                    "slot" | "name" | "player" => slot = val.to_string(),
                    "password" | "pass" => password = val.to_string(),
                    "auto_connect" => {
                        auto_connect = matches!(val.to_ascii_lowercase().as_str(), "1" | "true" | "yes")
                    }
                    "debug_hotkeys" => {
                        debug_hotkeys = matches!(val.to_ascii_lowercase().as_str(), "1" | "true" | "yes")
                    }
                    _ => {}
                }
            }
        }
    }
    (server, slot, password, auto_connect, debug_hotkeys)
}

unsafe extern "C" fn lua_ap_read_config(l: *mut LuaState) -> c_int {
    let (server, slot, password, auto_connect, debug_hotkeys) = load_parsed_config();
    if !slot.trim().is_empty() {
        memory::set_player_display_name(&slot);
    }

    lua_ffi::push_str(l, &server);
    lua_ffi::push_str(l, &slot);
    lua_ffi::push_str(l, &password);
    lua_ffi::lua_pushboolean(l, if auto_connect { 1 } else { 0 });
    lua_ffi::lua_pushboolean(l, if debug_hotkeys { 1 } else { 0 });
    5
}

unsafe extern "C" fn lua_ap_save_config(l: *mut LuaState) -> c_int {
    let Some(server) = lua_ffi::arg_string(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let Some(slot) = lua_ffi::arg_string(l, 2) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let password = lua_ffi::arg_string(l, 3).unwrap_or_default();
    let auto_connect = lua_ffi::arg_bool(l, 4).unwrap_or(true);
    let debug_hotkeys = lua_ffi::arg_bool(l, 5).unwrap_or(false);

    let path = ensure_config_file();
    let body = format!(
        "# apBlur — Archipelago Connection Config\nserver={server}\nslot={slot}\npassword={password}\nauto_connect={}\ndebug_hotkeys={}\n",
        if auto_connect { 1 } else { 0 },
        if debug_hotkeys { 1 } else { 0 },
    );
    let ok = fs::write(path, body).is_ok();
    if !slot.trim().is_empty() {
        memory::set_player_display_name(&slot);
    }
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_is_career_loaded(l: *mut LuaState) -> c_int {
    lua_ffi::lua_pushboolean(l, if memory::is_career_loaded() { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_set_tier_unlocked(l: *mut LuaState) -> c_int {
    let Some(id) = lua_ffi::arg_i32(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let unlocked = lua_ffi::arg_bool(l, 2).unwrap_or(false);
    lua_ffi::lua_pushboolean(l, if memory::set_tier_unlocked(id, unlocked) { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_set_boss_unlocked(l: *mut LuaState) -> c_int {
    let Some(id) = lua_ffi::arg_i32(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let unlocked = lua_ffi::arg_bool(l, 2).unwrap_or(false);
    lua_ffi::lua_pushboolean(l, if memory::set_boss_unlocked(id, unlocked) { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_is_boss_defeated_raw(l: *mut LuaState) -> c_int {
    let Some(id) = lua_ffi::arg_i32(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    lua_ffi::lua_pushboolean(l, if memory::is_boss_defeated_raw(id) { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_set_event_unlocked(l: *mut LuaState) -> c_int {
    let Some(id) = lua_ffi::arg_i32(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let unlocked = lua_ffi::arg_bool(l, 2).unwrap_or(false);
    lua_ffi::lua_pushboolean(l, if memory::set_event_unlocked(id, unlocked) { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_set_vehicle_unlocked(l: *mut LuaState) -> c_int {
    let Some(id) = lua_ffi::arg_i32(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let unlocked = lua_ffi::arg_bool(l, 2).unwrap_or(false);
    lua_ffi::lua_pushboolean(l, if memory::set_vehicle_unlocked(id, unlocked) { 1 } else { 0 });
    1
}

fn custom_session_file_path(prefix: &str, room_key: &str) -> PathBuf {
    let dir = PathBuf::from("amax/plugins/archipelago/sessions");
    let _ = fs::create_dir_all(&dir);
    dir.join(format!("{prefix}_{}.txt", sanitize_filename(room_key)))
}

unsafe extern "C" fn lua_ap_load_fan_demands(l: *mut LuaState) -> c_int {
    let key = lua_ffi::arg_string(l, 1).unwrap_or_else(|| "default".to_string());
    let path = custom_session_file_path("fandemands_set", &key);
    let keys: Vec<String> = fs::read_to_string(path)
        .ok()
        .map(|s| {
            s.lines()
                .map(str::trim)
                .filter(|ln| !ln.is_empty())
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default();
    let count = memory::reset_completed_fan_demands(keys);
    lua_ffi::lua_pushnumber(l, count as f64);
    1
}

unsafe extern "C" fn lua_ap_poll_new_fan_demands(l: *mut LuaState) -> c_int {
    let key = lua_ffi::arg_string(l, 1).unwrap_or_else(|| "default".to_string());
    let newly = memory::drain_new_fan_demands();
    if !newly.is_empty() {
        let path = custom_session_file_path("fandemands_set", &key);
        if let Ok(mut fp) = OpenOptions::new().create(true).append(true).open(path) {
            for k in &newly {
                let _ = writeln!(fp, "{k}");
            }
        }
    }
    lua_ffi::lua_pushnumber(l, newly.len() as f64);
    1
}

unsafe extern "C" fn lua_ap_set_current_sp_event(l: *mut LuaState) -> c_int {
    let ev_id = lua_ffi::arg_i32(l, 1).unwrap_or(0);
    memory::set_current_sp_event_id(ev_id);
    0
}

unsafe extern "C" fn lua_ap_sync_rank_from_fans(l: *mut LuaState) -> c_int {
    let rank = memory::sync_player_rank_from_fans();
    lua_ffi::lua_pushnumber(l, rank as f64);
    1
}

unsafe extern "C" fn lua_ap_sync_boss_demands(l: *mut LuaState) -> c_int {
    let ok = memory::sync_aggregate_boss_demands();
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_apply_event_order(l: *mut LuaState) -> c_int {
    let csv = lua_ffi::arg_string(l, 1).unwrap_or_default();
    let ids: Vec<i32> = csv
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<i32>().ok())
        .collect();
    let ok = memory::apply_career_event_order(&ids);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_set_mod_unlocked(l: *mut LuaState) -> c_int {
    let Some(id) = lua_ffi::arg_i32(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let unlocked = lua_ffi::arg_bool(l, 2).unwrap_or(false);
    lua_ffi::lua_pushboolean(l, if memory::set_mod_unlocked(id, unlocked) { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_set_player_display_name(l: *mut LuaState) -> c_int {
    let name = lua_ffi::arg_string(l, 1).unwrap_or_default();
    let ok = memory::set_player_display_name(&name);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_get_textbox_text(l: *mut LuaState) -> c_int {
    let Some(gadget_id) = lua_ffi::arg_i32(l, 1) else {
        lua_ffi::lua_pushnil(l);
        return 1;
    };
    match memory::get_textbox_text(gadget_id) {
        Some(text) => lua_ffi::push_str(l, &text),
        None => lua_ffi::lua_pushnil(l),
    }
    1
}

unsafe extern "C" fn lua_ap_set_textbox_text(l: *mut LuaState) -> c_int {
    let Some(gadget_id) = lua_ffi::arg_i32(l, 1) else {
        lua_ffi::lua_pushboolean(l, 0);
        return 1;
    };
    let text = lua_ffi::arg_string(l, 2).unwrap_or_default();
    let max_limit = lua_ffi::arg_i32(l, 3).unwrap_or(255);
    let ok = memory::set_textbox_text(gadget_id, &text, max_limit);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_set_lights_display(l: *mut LuaState) -> c_int {
    let active = lua_ffi::arg_bool(l, 1).unwrap_or(false);
    let cur = lua_ffi::arg_i32(l, 2).unwrap_or(0);
    let goal = lua_ffi::arg_i32(l, 3).unwrap_or(180);
    memory::set_ap_lights_display(active, cur, goal);
    lua_ffi::lua_pushboolean(l, 1);
    1
}

/// Detects the active game language by scanning the Blur root folder case-insensitively
/// for `english.txt` or `spanish.txt` (defaulting to `"en"` if neither is found).
fn detect_game_language() -> &'static str {
    let mut has_english = false;
    let mut has_spanish = false;
    if let Ok(entries) = fs::read_dir(".") {
        for entry in entries.flatten() {
            if let Ok(ft) = entry.file_type() {
                if !ft.is_file() {
                    continue;
                }
            }
            let fname = entry.file_name();
            let name = fname.to_string_lossy();
            if name.eq_ignore_ascii_case("english.txt") {
                has_english = true;
            } else if name.eq_ignore_ascii_case("spanish.txt") {
                has_spanish = true;
            }
        }
    }
    if has_english {
        "en"
    } else if has_spanish {
        "es"
    } else {
        "en"
    }
}

unsafe extern "C" fn lua_ap_detect_language(l: *mut LuaState) -> c_int {
    let lang = detect_game_language();
    memory::set_game_language_spanish(lang == "es");
    lua_ffi::push_str(l, lang);
    1
}

unsafe extern "C" fn lua_ap_ensure_ui_textures(l: *mut LuaState) -> c_int {
    let ok = memory::ensure_ap_ui_textures_loaded();
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_set_mystery_pickups(l: *mut LuaState) -> c_int {
    let mode = if let Some(m) = lua_ffi::arg_i32(l, 1) {
        m
    } else {
        let enforce_random = lua_ffi::arg_bool(l, 1).unwrap_or(false);
        let destruction_chaos = lua_ffi::arg_bool(l, 2).unwrap_or(false);
        if !enforce_random {
            0
        } else if destruction_chaos {
            2
        } else {
            1
        }
    };
    let ok = memory::set_mystery_pickups_config(mode);
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe extern "C" fn lua_ap_mark_tutorials_played(l: *mut LuaState) -> c_int {
    let ok = memory::mark_tutorial_videos_played();
    lua_ffi::lua_pushboolean(l, if ok { 1 } else { 0 });
    1
}

unsafe fn register_all_globals(l: *mut LuaState) {
    lua_ffi::register_global_fn(l, "BlurAP_Rebind", lua_ap_rebind);
    lua_ffi::register_global_fn(l, "BlurAP_Version", lua_ap_version);
    lua_ffi::register_global_fn(l, "BlurAP_Log", lua_ap_log);
    lua_ffi::register_global_fn(l, "BlurAP_Connect", lua_ap_connect);
    lua_ffi::register_global_fn(l, "BlurAP_Disconnect", lua_ap_disconnect);
    lua_ffi::register_global_fn(l, "BlurAP_Status", lua_ap_status);
    lua_ffi::register_global_fn(l, "BlurAP_PollEvent", lua_ap_poll_event);
    lua_ffi::register_global_fn(l, "BlurAP_SendCheck", lua_ap_send_check);
    lua_ffi::register_global_fn(l, "BlurAP_SendGoal", lua_ap_send_goal);
    lua_ffi::register_global_fn(l, "BlurAP_SendDeathLink", lua_ap_send_deathlink);
    lua_ffi::register_global_fn(l, "BlurAP_IsRaceReady", lua_ap_is_race_ready);
    lua_ffi::register_global_fn(l, "BlurAP_SetPlayerVehicle", lua_ap_set_player_vehicle);
    lua_ffi::register_global_fn(l, "BlurAP_SetPowerupEnabled", lua_ap_set_powerup_enabled);
    lua_ffi::register_global_fn(l, "BlurAP_SetMaxItemSlots", lua_ap_set_max_item_slots);
    lua_ffi::register_global_fn(l, "BlurAP_TriggerPerk", lua_ap_trigger_perk);
    lua_ffi::register_global_fn(l, "BlurAP_ApplyDamage", lua_ap_apply_damage);
    lua_ffi::register_global_fn(l, "BlurAP_RepairDamage", lua_ap_repair_damage);
    lua_ffi::register_global_fn(l, "BlurAP_WreckVehicle", lua_ap_wreck_vehicle);
    lua_ffi::register_global_fn(l, "BlurAP_HostileShockTrap", lua_ap_hostile_shock_trap);
    lua_ffi::register_global_fn(l, "BlurAP_PhantomRamTrap", lua_ap_phantom_ram_trap);
    lua_ffi::register_global_fn(l, "BlurAP_MineBlastTrap", lua_ap_mine_blast_trap);
    lua_ffi::register_global_fn(l, "BlurAP_OneHitTrap", lua_ap_one_hit_trap);
    lua_ffi::register_global_fn(l, "BlurAP_SpeedBrakeTrap", lua_ap_speed_brake_trap);
    lua_ffi::register_global_fn(l, "BlurAP_ReverseNitroTrap", lua_ap_speed_brake_trap);
    lua_ffi::register_global_fn(l, "BlurAP_KeyPressed", lua_ap_key_pressed);
    lua_ffi::register_global_fn(l, "BlurAP_GetProcessedIndex", lua_ap_get_processed_index);
    lua_ffi::register_global_fn(l, "BlurAP_SetProcessedIndex", lua_ap_set_processed_index);
    lua_ffi::register_global_fn(l, "BlurAP_ReadConfig", lua_ap_read_config);
    lua_ffi::register_global_fn(l, "BlurAP_SaveConfig", lua_ap_save_config);
    lua_ffi::register_global_fn(l, "BlurAP_IsCareerLoaded", lua_ap_is_career_loaded);
    lua_ffi::register_global_fn(l, "BlurAP_SetTierUnlocked", lua_ap_set_tier_unlocked);
    lua_ffi::register_global_fn(l, "BlurAP_SetBossUnlocked", lua_ap_set_boss_unlocked);
    lua_ffi::register_global_fn(l, "BlurAP_IsBossDefeatedRaw", lua_ap_is_boss_defeated_raw);
    lua_ffi::register_global_fn(l, "BlurAP_SetEventUnlocked", lua_ap_set_event_unlocked);
    lua_ffi::register_global_fn(l, "BlurAP_SetVehicleUnlocked", lua_ap_set_vehicle_unlocked);
    lua_ffi::register_global_fn(l, "BlurAP_SetModUnlocked", lua_ap_set_mod_unlocked);
    lua_ffi::register_global_fn(l, "BlurAP_LoadFanDemands", lua_ap_load_fan_demands);
    lua_ffi::register_global_fn(l, "BlurAP_PollNewFanDemands", lua_ap_poll_new_fan_demands);
    lua_ffi::register_global_fn(l, "BlurAP_SetCurrentSpEvent", lua_ap_set_current_sp_event);
    lua_ffi::register_global_fn(l, "BlurAP_SyncRankFromFans", lua_ap_sync_rank_from_fans);
    lua_ffi::register_global_fn(l, "BlurAP_ApplyEventOrder", lua_ap_apply_event_order);
    lua_ffi::register_global_fn(l, "BlurAP_SetPlayerDisplayName", lua_ap_set_player_display_name);
    lua_ffi::register_global_fn(l, "BlurAP_GetTextBoxText", lua_ap_get_textbox_text);
    lua_ffi::register_global_fn(l, "BlurAP_SetTextBoxText", lua_ap_set_textbox_text);
    lua_ffi::register_global_fn(l, "BlurAP_SetLightsDisplay", lua_ap_set_lights_display);
    lua_ffi::register_global_fn(l, "BlurAP_DetectLanguage", lua_ap_detect_language);
    lua_ffi::register_global_fn(l, "BlurAP_SyncBossDemands", lua_ap_sync_boss_demands);
    lua_ffi::register_global_fn(l, "BlurAP_InstantBoost", lua_ap_instant_boost);
    lua_ffi::register_global_fn(l, "BlurAP_InstantShield", lua_ap_instant_shield);
    lua_ffi::register_global_fn(l, "BlurAP_InstantRepair", lua_ap_instant_repair);
    lua_ffi::register_global_fn(l, "BlurAP_GrantBonusPerk", lua_ap_grant_bonus_perk);
    lua_ffi::register_global_fn(l, "BlurAP_GrantRaceFans", lua_ap_grant_race_fans);
    lua_ffi::register_global_fn(l, "BlurAP_GrantCareerFans", lua_ap_grant_career_fans);
    lua_ffi::register_global_fn(l, "BlurAP_EnsureUiTextures", lua_ap_ensure_ui_textures);
    lua_ffi::register_global_fn(l, "BlurAP_SetMysteryPickups", lua_ap_set_mystery_pickups);
    lua_ffi::register_global_fn(l, "BlurAP_MarkTutorialsPlayed", lua_ap_mark_tutorials_played);
}

unsafe extern "C" fn lua_ap_rebind(l: *mut LuaState) -> c_int {
    register_all_globals(l);
    lua_ffi::lua_pushboolean(l, 1);
    1
}

#[no_mangle]
pub unsafe extern "C" fn luaopen_archipelago_blur_ap(l: *mut LuaState) -> c_int {
    let _ = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open("amax/log/apblur.log");
    file_log(&format!(
        "[blur_ap.dll] Initializing native module v{}...",
        env!("CARGO_PKG_VERSION")
    ));

    let hooked = memory::install_hooks();
    file_log(&format!(
        "[blur_ap.dll] GivePerkToSlot & SpPerkMsg vtable hooks installed: {hooked}"
    ));

    register_all_globals(l);

    let (_, boot_slot, _, _, _) = load_parsed_config();
    if !boot_slot.trim().is_empty() && boot_slot.trim() != "Player1" {
        memory::set_player_display_name(&boot_slot);
    }
    let detected_lang = detect_game_language();
    memory::set_game_language_spanish(detected_lang == "es");
    file_log(&format!(
        "[blur_ap.dll] Registered all 55 BlurAP_* Lua bindings successfully (lang={detected_lang})."
    ));
    lua_ffi::lua_pushboolean(l, 1);
    1
}
