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

    file_log("[blur_ap.dll] Registered all 24 BlurAP_* Lua bindings successfully.");
    lua_ffi::lua_pushboolean(l, 1);
    1
}
