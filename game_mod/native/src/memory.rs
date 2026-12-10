//! Direct memory, vtable hooks, & engine subsystem calls for `Blur.exe` (Patch 1.2).
//!
//! All offsets are stored as RVAs relative to `GetModuleHandleA(NULL)` (default `0x00400000`).

use std::collections::HashSet;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleA;
use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_READWRITE};

/// Global `C_GameApp*` pointer; non-null and has race layer (`+0xC90`) when in an active race.
const RVA_GAME_APP_PTR: usize = 0x00DA_A04C;

/// `C_VehicleManager::GetVehicle(int idx_0based) -> C_Vehicle*` (`thiscall`).
const RVA_FN_GET_VEHICLE: usize = 0x0079_15D0;
/// `C_Vehicle::GetPhysicsVehicle(int physics_actor_idx) -> C_PhysicsVehicle*` (`thiscall`).
/// `physics_actor_idx` is read from `*((veh + 0x0314) as *const u8)`.
const RVA_FN_GET_PHYSICS_VEHICLE: usize = 0x0003_5E60;

/// Offsets inside `C_Vehicle`:
const VEH_OFFSET_ACTOR_COMP_IDX: usize = 0x0314; // u8 index passed to `0x00435E60` for world transform component
const VEH_OFFSET_CURRENT_HP: usize = 0x03DC; // i32
const VEH_OFFSET_MAX_HP: usize = 0x03E0; // i32
const VEH_OFFSET_SLOTS_PTR: usize = 0x0EAC; // PerkSlot[3] (24 bytes each; +0x00 = i32 perk_type, -1 = empty)

/// Offsets inside `C_PhysicsVehicle` (returned by `GetPhysicsVehicle(veh, veh_idx)`):
const PHYS_VEH_OFFSET_FAKE_PHYSICS_PENDING: usize = 0x07E8; // i32 FakePhysics effect enum (1..26)

/// Global `C_PerkManager` singleton (`0x01222380`), `C_SpawnPerkParams::Init` (`0x004803C0`),
/// and `C_PerkManager::SpawnPerk` (`0x00BAAD50`) for spawning real 3D Mines & Reverse Nitro Rifts!
const RVA_PERK_MANAGER_SINGLETON: usize = 0x00E2_2380;
const RVA_FN_SPAWN_PERK_PARAMS_INIT: usize = 0x0008_03C0;
const RVA_FN_PERK_MANAGER_SPAWN_PERK: usize = 0x007A_AD50;
const RVA_FN_PERK_MANAGER_GET_PERK_BY_ID: usize = 0x007A_7A60;

/// Global `C_ShockManager` singleton & direct Shock field spawner methods (`thiscall` with 3 `i32` args):
/// `SpawnShocks(&g_ShockManager, firer_veh_idx, target_veh_idx, extra_flag)`
const RVA_SHOCK_MANAGER_SINGLETON: usize = 0x00E2_23CC;
const RVA_FN_SHOCK_MANAGER_SPAWN: usize = 0x007A_A530;
const RVA_FN_SHOCK_MANAGER_NOTIFY: usize = 0x007A_86F0;

/// All 3 `C_PerkInventory` hierarchy vtable slots for `GivePerkToSlot` (all point to `0x00470BC0`):
/// - `0x00A7_7198`: `C_PerkInventory` (base)
/// - `0x00AF_4D58`: `C_SpPerkInventory` (SinglePlayer!)
/// - `0x00AF_4DD0`: `C_MpPerkInventory` (Multiplayer)
const RVAS_VTABLE_GIVE_PERK_TO_SLOT: [usize; 3] = [0x00A7_7198, 0x00AF_4D58, 0x00AF_4DD0];

/// All 3 `C_PerkInventory` hierarchy vtable slots for `OnInit` (`Base`, `SP`, `MP`) — runs at race start for all 20 cars!
const RVAS_VTABLE_PERK_INV_ON_INIT: [usize; 3] = [0x00A7_716C, 0x00AF_4D2C, 0x00AF_4DA4];

/// `C_SpPerkInventory::OnMessage` vtable slot (`0x00AF_4D40`, points to `0x00463FA0`) for diagnostic event logging.
const RVA_VTABLE_SP_PERK_INV_ON_MESSAGE: usize = 0x00AF_4D40;

/// `C_HudFanDemand::OnMessage` vtable slot (`0x00AE_AEA4`, points to `0x00C76AE0`) — detects mid-race Track Fan Demand completions!
const RVA_VTABLE_HUD_FAN_DEMAND_ON_MESSAGE: usize = 0x00AE_AEA4;
const MSG_ID_FAN_DEMAND_END: u32 = 0xA219_3069;

/// Static Career Tier/Event Definition container (`*(0x011C0874)`, `RVA 0x00DC_0874`) for shuffling the 54 non-boss events!
const RVA_SP_TIER_DEFS_CONTAINER_PTR: usize = 0x00DC_0874;

/// `C_PerkInventory::RemoveSlot(int slot_idx, int by_player, int arg3)` (`thiscall`).
const RVA_FN_PERK_INV_REMOVE_SLOT: usize = 0x0007_3F30;

/// Native per-vehicle max slots inside `C_RaceRules` (`*(inv + 0x38)`):
/// `*(rules_ptr + veh_idx * 0x540 + 0x2D8)` = `i32` (`1`, `2`, or `3`).
const RULES_VEHICLE_STRIDE: usize = 0x0540;
const RULES_OFFSET_MAX_PERK_SLOTS: usize = 0x02D8;

/// FakePhysics reaction effects (`*(phys_veh + 0x07E8)`):
const FAKE_PHYSICS_SPIN_MINIMINE_LEFT: i32 = 7;
const FAKE_PHYSICS_FLIP_FORWARD: i32 = 9;

/// `Perks.PickupActor.Disable<Perk>_NonPersist` value bytes (`obj + 0x24`).
const RVA_DISABLE_NITROUS: usize = 0x00DB_F5A0;
const RVA_DISABLE_SHOCK: usize = 0x00DB_F5C8;
const RVA_DISABLE_SHUNT: usize = 0x00DB_F5F0;
const RVA_DISABLE_BOLT: usize = 0x00DB_F618;
const RVA_DISABLE_BARGE: usize = 0x00DB_F640;
const RVA_DISABLE_MINE: usize = 0x00DB_F668;
const RVA_DISABLE_REPAIR: usize = 0x00DB_F690;
const RVA_DISABLE_SHIELD: usize = 0x00DB_F6B8;

/// `Perks.Gift.Any.*` parameters and action callbacks.
const RVA_GIFT_VEHICLE_INDEX: usize = 0x00D2_B14C;
const RVA_GIFT_PERK_TYPE: usize = 0x00D2_B2D8;
const RVA_GIFT_PERK_LEVEL: usize = 0x00D2_B304;
const RVA_FN_FIRE_PERK: usize = 0x0006_A350;
const RVA_FN_GRANT_PERK: usize = 0x0006_A420;

/// `Vehicle.Components.Damage.*` parameters and action callbacks.
const RVA_DAMAGE_VEHICLE_IDX_1BASED: usize = 0x00D2_AD60;
const RVA_DAMAGE_AMOUNT: usize = 0x00D2_AD28;
const RVA_FN_APPLY_DAMAGE: usize = 0x0006_A080;
const RVA_FN_REPAIR_DAMAGE: usize = 0x0006_A0F0;

/// SinglePlayer Career Progression State (`*(0x012403AC)`) & binary-search Find-Or-Insert record helpers (`cdecl`):
const RVA_SP_STATE_PTR: usize = 0x00E4_03AC;
const RVA_FN_SP_COMPUTE_RANK_FROM_FANS: usize = 0x007F_D5C0; // cdecl(sp_state, fans_lo, fans_hi) -> i32 rank (1..25)
const RVA_FN_SP_FIND_TIER_RECORD: usize = 0x007F_E9C0; // rec + 0x04: u8 (0 = locked, 1 = new, 2 = unlocked)
const RVA_FN_SP_FIND_BOSS_RECORD: usize = 0x007F_EA00; // rec + 0x14: u8 unlocked, rec + 0x15: u8 defeated
const RVA_FN_SP_FIND_EVENT_RECORD: usize = 0x007F_EA50; // rec + 0x14: u8 unlocked, rec + 0x15: u8 medal (0..3)
const RVA_FN_SP_FIND_VEHICLE_RECORD: usize = 0x007F_EAA0; // rec + 0x04: u8 (0 = locked, 1 = new, 2 = unlocked)
const RVA_FN_SP_FIND_MOD_RECORD: usize = 0x007F_EAE0; // rec + 0x04: u8 (0 = locked, 1 = new, 2 = unlocked)

type FnGivePerkToSlot = unsafe extern "thiscall" fn(usize, i32, i32, i32, i32, i32) -> u8;
type FnPerkInvOnInit = unsafe extern "thiscall" fn(usize) -> u8;
type FnPerkInvOnMessage = unsafe extern "thiscall" fn(usize, usize) -> u8;

const MAX_TRACKED_VEHICLES: usize = 24;

static ENABLED_PERKS_MASK: AtomicU32 = AtomicU32::new(0xFF);
static MAX_PLAYER_SLOTS: AtomicI32 = AtomicI32::new(3);
static PLAYER_VEHICLE_IDX: AtomicI32 = AtomicI32::new(0);
static PLAYER_PERK_INV_PTR: AtomicUsize = AtomicUsize::new(0);
static VEHICLE_PERK_INV_PTRS: [AtomicUsize; MAX_TRACKED_VEHICLES] = [
    AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0),
    AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0),
    AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0),
    AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0),
    AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0),
    AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0),
];

static ORIG_GIVE_PERK_TO_SLOT: AtomicUsize = AtomicUsize::new(0);
static ORIG_PERK_INV_ON_INIT: [AtomicUsize; 3] = [
    AtomicUsize::new(0),
    AtomicUsize::new(0),
    AtomicUsize::new(0),
];
static ORIG_SP_PERK_INV_ON_MESSAGE: AtomicUsize = AtomicUsize::new(0);
static ORIG_HUD_FAN_DEMAND_ON_MESSAGE: AtomicUsize = AtomicUsize::new(0);
static CURRENT_ACTIVE_SP_EVENT_ID: AtomicI32 = AtomicI32::new(0);
static COMPLETED_UNIQUE_FAN_DEMANDS: OnceLock<Mutex<(HashSet<String>, Vec<String>)>> = OnceLock::new();
static VANILLA_NON_BOSS_EVENT_DEF_PTRS: Mutex<Option<Vec<(i32, usize)>>> = Mutex::new(None);
static PROBE_LOG_COUNT: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, Clone, Copy)]
#[repr(i32)]
pub enum PerkType {
    Nitro = 0,
    Shock = 1,
    Shunt = 2,
    Bolt = 3,
    Barge = 4,
    Mine = 5,
    Repair = 6,
    Shield = 7,
}

impl PerkType {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "nitro" | "nitrous" => Some(Self::Nitro),
            "shock" => Some(Self::Shock),
            "shunt" => Some(Self::Shunt),
            "bolt" | "blindfire" => Some(Self::Bolt),
            "barge" => Some(Self::Barge),
            "mine" | "bomb" => Some(Self::Mine),
            "repair" => Some(Self::Repair),
            "shield" => Some(Self::Shield),
            _ => None,
        }
    }

    fn disable_flag_rva(self) -> usize {
        match self {
            Self::Nitro => RVA_DISABLE_NITROUS,
            Self::Shock => RVA_DISABLE_SHOCK,
            Self::Shunt => RVA_DISABLE_SHUNT,
            Self::Bolt => RVA_DISABLE_BOLT,
            Self::Barge => RVA_DISABLE_BARGE,
            Self::Mine => RVA_DISABLE_MINE,
            Self::Repair => RVA_DISABLE_REPAIR,
            Self::Shield => RVA_DISABLE_SHIELD,
        }
    }
}

fn exe_base() -> usize {
    unsafe { GetModuleHandleA(ptr::null()) as usize }
}

/// Write `max_slots` (`1..=3`) directly into Blur's native `C_RaceRules` slot cap for `player_idx`.
unsafe fn sync_native_rules_slot_cap(inv_ptr: usize, player_idx: i32, max_slots: i32) {
    if inv_ptr == 0 || player_idx < 0 {
        return;
    }
    let rules_ptr = *((inv_ptr + 0x38) as *const usize);
    if rules_ptr != 0 {
        let cap_addr = (rules_ptr
            + (player_idx as usize) * RULES_VEHICLE_STRIDE
            + RULES_OFFSET_MAX_PERK_SLOTS) as *mut i32;
        ptr::write_volatile(cap_addr, max_slots.clamp(1, 3));
    }
}

/// Hook on `C_PerkInventory::GivePerkToSlot` across all 3 inventory subclasses (`Base`, `SP`, `MP`).
/// Called whenever ANY pickup pad on the track (fixed or random) attempts to put an item into a slot.
unsafe extern "thiscall" fn hooked_give_perk_to_slot(
    this_inv: usize,
    perk_type: i32,
    slot_hint: i32,
    charges: i32,
    arg4: i32,
    arg5: i32,
) -> u8 {
    let orig_addr = ORIG_GIVE_PERK_TO_SLOT.load(Ordering::Relaxed);
    if orig_addr == 0 {
        return 0;
    }
    let orig_fn: FnGivePerkToSlot = std::mem::transmute(orig_addr);

    if this_inv != 0 {
        let inv_veh_idx = *((this_inv + 0x2C) as *const i32);
        let player_idx = PLAYER_VEHICLE_IDX.load(Ordering::Relaxed);

        if (0..MAX_TRACKED_VEHICLES as i32).contains(&inv_veh_idx) {
            VEHICLE_PERK_INV_PTRS[inv_veh_idx as usize].store(this_inv, Ordering::Relaxed);
        }

        if inv_veh_idx == player_idx {
            PLAYER_PERK_INV_PTR.store(this_inv, Ordering::Relaxed);
            let max_slots = MAX_PLAYER_SLOTS.load(Ordering::Relaxed).clamp(1, 3);
            sync_native_rules_slot_cap(this_inv, player_idx, max_slots);

            if (0..8).contains(&perk_type) {
                let mask = ENABLED_PERKS_MASK.load(Ordering::Relaxed);
                let unlocked = (mask & (1u32 << (perk_type as u32))) != 0;
                if !unlocked {
                    crate::file_log(&format!(
                        "[Inventory] Blocked pickup of locked perk_type={perk_type} on player veh {player_idx}"
                    ));
                    return 0;
                }
            }

            if PROBE_LOG_COUNT.fetch_add(1, Ordering::Relaxed) < 120 {
                crate::file_log(&format!(
                    "[Probe:GivePerkToSlot] player veh={player_idx} perk_type={perk_type} slot_hint={slot_hint} charges={charges} max_slots={max_slots}"
                ));
            }
        }
    }

    orig_fn(this_inv, perk_type, slot_hint, charges, arg4, arg5)
}

unsafe fn on_perk_inv_init_common(this_inv: usize, slot_idx: usize) -> u8 {
    let orig_addr = ORIG_PERK_INV_ON_INIT[slot_idx].load(Ordering::Relaxed);
    if orig_addr == 0 {
        return 0;
    }
    let orig_fn: FnPerkInvOnInit = std::mem::transmute(orig_addr);
    let res = orig_fn(this_inv);

    if this_inv != 0 {
        let inv_veh_idx = *((this_inv + 0x2C) as *const i32);
        if (0..MAX_TRACKED_VEHICLES as i32).contains(&inv_veh_idx) {
            VEHICLE_PERK_INV_PTRS[inv_veh_idx as usize].store(this_inv, Ordering::Relaxed);
        }
        let player_idx = PLAYER_VEHICLE_IDX.load(Ordering::Relaxed);
        if inv_veh_idx == player_idx {
            PLAYER_PERK_INV_PTR.store(this_inv, Ordering::Relaxed);
            let max_slots = MAX_PLAYER_SLOTS.load(Ordering::Relaxed).clamp(1, 3);
            sync_native_rules_slot_cap(this_inv, player_idx, max_slots);
        }
    }
    res
}

unsafe extern "thiscall" fn hooked_perk_inv_on_init_0(this_inv: usize) -> u8 {
    on_perk_inv_init_common(this_inv, 0)
}
unsafe extern "thiscall" fn hooked_perk_inv_on_init_1(this_inv: usize) -> u8 {
    on_perk_inv_init_common(this_inv, 1)
}
unsafe extern "thiscall" fn hooked_perk_inv_on_init_2(this_inv: usize) -> u8 {
    on_perk_inv_init_common(this_inv, 2)
}

/// Diagnostic logger on `C_SpPerkInventory::OnMessage` to record real engine messages (Mines, Rifts, Shocks, etc.)
/// affecting the human player's car!
unsafe extern "thiscall" fn hooked_sp_perk_inv_on_message(this_inv: usize, msg_ptr: usize) -> u8 {
    let orig_addr = ORIG_SP_PERK_INV_ON_MESSAGE.load(Ordering::Relaxed);
    if orig_addr == 0 {
        return 0;
    }
    let orig_fn: FnPerkInvOnMessage = std::mem::transmute(orig_addr);

    if this_inv != 0 && msg_ptr != 0 {
        let inv_veh_idx = *((this_inv + 0x2C) as *const i32);
        let player_idx = PLAYER_VEHICLE_IDX.load(Ordering::Relaxed);
        if (0..MAX_TRACKED_VEHICLES as i32).contains(&inv_veh_idx) {
            VEHICLE_PERK_INV_PTRS[inv_veh_idx as usize].store(this_inv, Ordering::Relaxed);
        }

        if inv_veh_idx == player_idx {
            PLAYER_PERK_INV_PTR.store(this_inv, Ordering::Relaxed);
            let msg_id = *(msg_ptr as *const u32);
            let msg_size = *((msg_ptr + 4) as *const u32);
            // Ignore high-frequency per-frame tick messages if any; log distinct gameplay events (up to 150 lines)
            if msg_id != 0xA219_3005 && msg_id != 0xA219_3008 {
                if PROBE_LOG_COUNT.fetch_add(1, Ordering::Relaxed) < 180 {
                    let p0 = if msg_size >= 12 { *((msg_ptr + 8) as *const u32) } else { 0 };
                    let p1 = if msg_size >= 16 { *((msg_ptr + 12) as *const u32) } else { 0 };
                    crate::file_log(&format!(
                        "[Probe:SpPerkMsg] veh={player_idx} msg_id=0x{msg_id:08X} size={msg_size} p0=0x{p0:08X} p1=0x{p1:08X}"
                    ));
                }
            }
        }
    }

    orig_fn(this_inv, msg_ptr)
}

unsafe fn patch_vtable_slot(slot_addr: *mut usize, new_fn: usize) -> Option<usize> {
    let mut old_prot: u32 = 0;
    let ok = VirtualProtect(
        slot_addr as *const c_void,
        std::mem::size_of::<usize>(),
        PAGE_READWRITE,
        &mut old_prot,
    );
    if ok == 0 {
        return None;
    }
    let orig = ptr::read_volatile(slot_addr);
    ptr::write_volatile(slot_addr, new_fn);
    let mut dummy: u32 = 0;
    let _ = VirtualProtect(
        slot_addr as *const c_void,
        std::mem::size_of::<usize>(),
        old_prot,
        &mut dummy,
    );
    Some(orig)
}

pub fn install_hooks() -> bool {
    if ORIG_GIVE_PERK_TO_SLOT.load(Ordering::Relaxed) != 0 {
        return true;
    }
    let base = exe_base();
    if base == 0 {
        return false;
    }
    unsafe {
        let new_give = hooked_give_perk_to_slot as *const () as usize;
        for rva in RVAS_VTABLE_GIVE_PERK_TO_SLOT {
            if let Some(orig) = patch_vtable_slot((base + rva) as *mut usize, new_give) {
                if ORIG_GIVE_PERK_TO_SLOT.load(Ordering::Relaxed) == 0 {
                    ORIG_GIVE_PERK_TO_SLOT.store(orig, Ordering::Relaxed);
                }
            } else {
                return false;
            }
        }

        let init_hooks: [usize; 3] = [
            hooked_perk_inv_on_init_0 as *const () as usize,
            hooked_perk_inv_on_init_1 as *const () as usize,
            hooked_perk_inv_on_init_2 as *const () as usize,
        ];
        for (i, rva) in RVAS_VTABLE_PERK_INV_ON_INIT.into_iter().enumerate() {
            if let Some(orig_init) = patch_vtable_slot((base + rva) as *mut usize, init_hooks[i]) {
                ORIG_PERK_INV_ON_INIT[i].store(orig_init, Ordering::Relaxed);
            }
        }

        let new_msg = hooked_sp_perk_inv_on_message as *const () as usize;
        if let Some(orig_msg) =
            patch_vtable_slot((base + RVA_VTABLE_SP_PERK_INV_ON_MESSAGE) as *mut usize, new_msg)
        {
            ORIG_SP_PERK_INV_ON_MESSAGE.store(orig_msg, Ordering::Relaxed);
        }

        let new_fd_msg = hooked_hud_fan_demand_on_message as *const () as usize;
        if let Some(orig_fd_msg) = patch_vtable_slot(
            (base + RVA_VTABLE_HUD_FAN_DEMAND_ON_MESSAGE) as *mut usize,
            new_fd_msg,
        ) {
            ORIG_HUD_FAN_DEMAND_ON_MESSAGE.store(orig_fd_msg, Ordering::Relaxed);
        }
    }
    true
}

fn fan_demand_tracker() -> &'static Mutex<(HashSet<String>, Vec<String>)> {
    COMPLETED_UNIQUE_FAN_DEMANDS.get_or_init(|| Mutex::new((HashSet::new(), Vec::new())))
}

pub fn set_current_sp_event_id(sp_event_id: i32) {
    CURRENT_ACTIVE_SP_EVENT_ID.store(sp_event_id, Ordering::Relaxed);
}

pub fn reset_completed_fan_demands(initial_keys: Vec<String>) -> usize {
    if let Ok(mut guard) = fan_demand_tracker().lock() {
        guard.0.clear();
        guard.1.clear();
        for k in initial_keys {
            let trimmed = k.trim();
            if !trimmed.is_empty() {
                guard.0.insert(trimmed.to_string());
            }
        }
        return guard.0.len();
    }
    0
}

pub fn drain_new_fan_demands() -> Vec<String> {
    if let Ok(mut guard) = fan_demand_tracker().lock() {
        return std::mem::take(&mut guard.1);
    }
    Vec::new()
}

/// FNV-1a 32-bit hash of the localized UTF-16LE Fan Demand title buffer at `msg_ptr + 0x34` (`128` `u16` max).
unsafe fn hash_fan_demand_utf16_title(msg_ptr: usize) -> u32 {
    let mut hash: u32 = 0x811C_9DC5;
    let buf = (msg_ptr + 0x34) as *const u16;
    for i in 0..128usize {
        let ch = ptr::read_volatile(buf.add(i));
        if ch == 0 {
            break;
        }
        hash ^= (ch & 0xFF) as u32;
        hash = hash.wrapping_mul(0x0100_0193);
        hash ^= (ch >> 8) as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// Intercepts `C_HudFanDemand::OnMessage` (`0x00C76AE0`) to detect whenever the player completes
/// a UNIQUE in-race Track Fan Demand (`msg_id == 0xA2193069`, `result == -1` win, `is_fan_run == 0`)!
/// Keyed by `(active_sp_event_id, demand_title_fnv1a, bonus_fans)` so repeating the exact same demand
/// on the same event never awards duplicate checks!
unsafe extern "thiscall" fn hooked_hud_fan_demand_on_message(
    this_hud_fd: usize,
    msg_ptr: usize,
) -> u8 {
    let orig_addr = ORIG_HUD_FAN_DEMAND_ON_MESSAGE.load(Ordering::Relaxed);
    let orig_fn: FnPerkInvOnMessage = std::mem::transmute(orig_addr);

    if this_hud_fd != 0 && msg_ptr != 0 {
        let active_byte = *((this_hud_fd - 0x0C) as *const u8);
        let msg_id = *(msg_ptr as *const u32);
        if active_byte != 0 && msg_id == MSG_ID_FAN_DEMAND_END {
            let hud_base = this_hud_fd - 0x150;
            let expected_slot = *((hud_base + 0x188) as *const i8) as i32;
            let msg_slot = *((msg_ptr + 0x140) as *const u8) as i32;
            let result_state = *((msg_ptr + 0x138) as *const i32);
            let is_fan_run = *((msg_ptr + 0x141) as *const u8);
            if msg_slot == expected_slot && result_state == -1 && is_fan_run == 0 {
                let sp_ev_id = CURRENT_ACTIVE_SP_EVENT_ID.load(Ordering::Relaxed);
                let title_hash = hash_fan_demand_utf16_title(msg_ptr);
                let reward_fans = *((msg_ptr + 0x13C) as *const i32);
                let unique_key = format!("{sp_ev_id}:{title_hash:08X}:{reward_fans}");

                if let Ok(mut guard) = fan_demand_tracker().lock() {
                    if guard.0.insert(unique_key.clone()) {
                        guard.1.push(unique_key.clone());
                        let total = guard.0.len();
                        crate::file_log(&format!(
                            "[FanDemand] NEW unique Track Fan Demand '{unique_key}' completed! (unique total -> {total})"
                        ));
                    } else {
                        crate::file_log(&format!(
                            "[FanDemand] Ignored already-completed Track Fan Demand '{unique_key}'."
                        ));
                    }
                }
            }
        }
    }

    orig_fn(this_hud_fd, msg_ptr)
}

pub fn set_player_vehicle_idx(idx_0based: i32) {
    if idx_0based >= 0 {
        PLAYER_VEHICLE_IDX.store(idx_0based, Ordering::Relaxed);
    }
}

fn get_perk_inv_for_vehicle(vehicle_idx_0based: i32) -> Option<usize> {
    if !(0..MAX_TRACKED_VEHICLES as i32).contains(&vehicle_idx_0based) {
        return None;
    }
    let mut ptr = VEHICLE_PERK_INV_PTRS[vehicle_idx_0based as usize].load(Ordering::Relaxed);
    if ptr == 0 && vehicle_idx_0based == PLAYER_VEHICLE_IDX.load(Ordering::Relaxed) {
        ptr = PLAYER_PERK_INV_PTR.load(Ordering::Relaxed);
    }
    if ptr == 0 {
        return None;
    }
    unsafe {
        if *((ptr + 0x2C) as *const i32) == vehicle_idx_0based {
            Some(ptr)
        } else {
            None
        }
    }
}

/// Inspects all 3 FIXED HUD slots (`0`, `1`, `2` at `slots_ptr + slot_idx * 24`, where `perk_type == -1` is empty),
/// updates the native `C_RaceRules` slot cap in real time, strips any locked power-up, and strips ONLY
/// excess occupied slots when `max_slots` is lowered!
pub fn enforce_player_inventory_constraints() {
    let player_idx = PLAYER_VEHICLE_IDX.load(Ordering::Relaxed);
    let Some(veh) = get_vehicle_ptr(player_idx) else {
        return;
    };
    let Some(inv_ptr) = get_perk_inv_for_vehicle(player_idx) else {
        return;
    };
    unsafe {
        let max_slots = MAX_PLAYER_SLOTS.load(Ordering::Relaxed).clamp(1, 3);
        sync_native_rules_slot_cap(inv_ptr, player_idx, max_slots);

        let slots_ptr = *((veh + VEH_OFFSET_SLOTS_PTR) as *const usize);
        if slots_ptr == 0 {
            return;
        }

        let mask = ENABLED_PERKS_MASK.load(Ordering::Relaxed);
        let remove_slot: unsafe extern "thiscall" fn(usize, i32, i32, i32) =
            std::mem::transmute(exe_base() + RVA_FN_PERK_INV_REMOVE_SLOT);

        // Pass 1: Remove any slot (`0`, `1`, `2`) holding a locked power-up
        for slot_idx in (0..3).rev() {
            let slot_addr = slots_ptr + (slot_idx as usize) * 24;
            let perk_type = *(slot_addr as *const i32);
            if (0..8).contains(&perk_type) && (mask & (1u32 << (perk_type as u32))) == 0 {
                crate::file_log(&format!(
                    "[Inventory] Stripping locked perk_type={perk_type} from fixed slot {slot_idx}"
                ));
                remove_slot(inv_ptr, slot_idx, 1, 0);
            }
        }

        // Pass 2: Count occupied slots (`perk_type != -1`) and remove any beyond `max_slots` (from slot 2 downwards)
        let mut occupied_indices = Vec::with_capacity(3);
        for slot_idx in 0..3 {
            let slot_addr = slots_ptr + (slot_idx as usize) * 24;
            let perk_type = *(slot_addr as *const i32);
            if perk_type != -1 {
                occupied_indices.push(slot_idx);
            }
        }
        while (occupied_indices.len() as i32) > max_slots {
            if let Some(excess_slot) = occupied_indices.pop() {
                crate::file_log(&format!(
                    "[Inventory] Removing excess item in fixed slot {excess_slot} to fit cap {max_slots}/3"
                ));
                remove_slot(inv_ptr, excess_slot, 1, 0);
            }
        }
    }
}

fn get_vehicle_manager() -> Option<usize> {
    let base = exe_base();
    if base == 0 {
        return None;
    }
    unsafe {
        let app_ptr = *((base + RVA_GAME_APP_PTR) as *const usize);
        if app_ptr == 0 {
            return None;
        }
        let race_layer = *((app_ptr + 0xC90) as *const usize);
        if race_layer == 0 {
            return None;
        }
        let veh_mgr = *((race_layer + 0x50) as *const usize);
        if veh_mgr == 0 {
            None
        } else {
            Some(veh_mgr)
        }
    }
}

pub fn is_race_world_ready() -> bool {
    get_vehicle_manager().is_some()
}

pub fn get_active_vehicle_count() -> i32 {
    let Some(veh_mgr) = get_vehicle_manager() else {
        return 0;
    };
    unsafe { *((veh_mgr + 0x648) as *const i32) }
}

fn get_vehicle_ptr(vehicle_idx_0based: i32) -> Option<usize> {
    let veh_mgr = get_vehicle_manager()?;
    if vehicle_idx_0based < 0 {
        return None;
    }
    let base = exe_base();
    unsafe {
        let get_veh: unsafe extern "thiscall" fn(usize, i32) -> usize =
            std::mem::transmute(base + RVA_FN_GET_VEHICLE);
        let ptr = get_veh(veh_mgr, vehicle_idx_0based);
        if ptr == 0 {
            None
        } else {
            Some(ptr)
        }
    }
}

/// Resolve `C_PhysicsVehicle*` from `C_Vehicle*` via `C_Vehicle::GetPhysicsVehicle(vehicle_idx_0based)` (`0x00435E60`).
/// Verified at `0x00476193` & `0x00BEF3BA`: `arg1` is `vehicle_idx_0based` (`0`), NOT `*(veh + 0x314)`!
fn get_physics_vehicle_ptr(vehicle_idx_0based: i32) -> Option<usize> {
    let veh = get_vehicle_ptr(vehicle_idx_0based)?;
    let base = exe_base();
    unsafe {
        let get_phys: unsafe extern "thiscall" fn(usize, i32) -> usize =
            std::mem::transmute(base + RVA_FN_GET_PHYSICS_VEHICLE);
        let phys_ptr = get_phys(veh, vehicle_idx_0based);
        if phys_ptr == 0 {
            None
        } else {
            Some(phys_ptr)
        }
    }
}

pub fn get_vehicle_health(vehicle_idx_0based: i32) -> Option<(i32, i32)> {
    let veh = get_vehicle_ptr(vehicle_idx_0based)?;
    unsafe {
        let cur = *((veh + VEH_OFFSET_CURRENT_HP) as *const i32);
        let max = *((veh + VEH_OFFSET_MAX_HP) as *const i32);
        Some((cur, max))
    }
}

pub fn set_powerup_enabled(perk: PerkType, enabled: bool) {
    let bit = 1u32 << (perk as u32);
    if enabled {
        ENABLED_PERKS_MASK.fetch_or(bit, Ordering::Relaxed);
    } else {
        ENABLED_PERKS_MASK.fetch_and(!bit, Ordering::Relaxed);
    }

    let base = exe_base();
    if base != 0 {
        let dst = (base + perk.disable_flag_rva()) as *mut u8;
        unsafe {
            ptr::write_volatile(dst, if enabled { 0 } else { 1 });
        }
    }

    if !enabled && is_race_world_ready() {
        enforce_player_inventory_constraints();
    }
}

pub fn set_max_item_slots(slots: i32) -> i32 {
    let clamped = slots.clamp(1, 3);
    MAX_PLAYER_SLOTS.store(clamped, Ordering::Relaxed);
    if is_race_world_ready() {
        enforce_player_inventory_constraints();
    }
    clamped
}

pub fn trigger_perk(vehicle_idx_0based: i32, perk: PerkType, count: i32, fire_immediately: bool) -> bool {
    if get_vehicle_ptr(vehicle_idx_0based).is_none() {
        return false;
    }
    let base = exe_base();
    unsafe {
        ptr::write_volatile((base + RVA_GIFT_VEHICLE_INDEX) as *mut i32, vehicle_idx_0based);
        ptr::write_volatile((base + RVA_GIFT_PERK_TYPE) as *mut i32, perk as i32);
        ptr::write_volatile((base + RVA_GIFT_PERK_LEVEL) as *mut i32, count.clamp(1, 3));

        let fn_addr = base + if fire_immediately { RVA_FN_FIRE_PERK } else { RVA_FN_GRANT_PERK };
        let action: unsafe extern "C" fn() = std::mem::transmute(fn_addr);
        action();
    }
    true
}

/// Directly invoke `C_ShockManager::SpawnShocks` + `NotifyShock` targeting `player_idx_0based`!
/// Spawns the Shock lightning domes immediately ahead of the player WITHOUT giving any item to AI!
pub fn fire_hostile_shock_trap(player_idx_0based: i32) -> Option<i32> {
    set_player_vehicle_idx(player_idx_0based);
    let count = get_active_vehicle_count();
    if count <= 0 || get_vehicle_ptr(player_idx_0based).is_none() {
        return None;
    }
    let firer = if count > 1 {
        if player_idx_0based == 0 { 1 } else { 0 }
    } else {
        player_idx_0based
    };
    let base = exe_base();
    let shock_mgr = base + RVA_SHOCK_MANAGER_SINGLETON;
    unsafe {
        let spawn_shocks: unsafe extern "thiscall" fn(usize, i32, i32, i32) =
            std::mem::transmute(base + RVA_FN_SHOCK_MANAGER_SPAWN);
        let notify_shock: unsafe extern "thiscall" fn(usize, i32, i32, i32) =
            std::mem::transmute(base + RVA_FN_SHOCK_MANAGER_NOTIFY);
        spawn_shocks(shock_mgr, firer, player_idx_0based, 0);
        notify_shock(shock_mgr, firer, player_idx_0based, 0);
    }
    Some(firer)
}

/// Queue a native `C_FakePhysics` hit reaction (`1..26`) on `C_PhysicsVehicle + 0x07E8`!
pub fn apply_fake_physics_reaction(vehicle_idx_0based: i32, effect_id: i32) -> bool {
    let Some(phys_veh) = get_physics_vehicle_ptr(vehicle_idx_0based) else {
        return false;
    };
    unsafe {
        ptr::write_volatile(
            (phys_veh + PHYS_VEH_OFFSET_FAKE_PHYSICS_PENDING) as *mut i32,
            effect_id,
        );
    }
    true
}

/// `0x64`-byte (`100`-byte) parameter block passed to `C_PerkManager::SpawnPerk` (`0x00BAAD50`).
/// Verified against `C_SpawnPerkParams::Init` (`0x004803C0`), `0x00BEEFE8` (Rift), and `0x00C230A8` (Mine).
#[repr(C)]
struct SpawnPerkParams {
    perk_type: i32,          // +0x00 (5 = Mine/Rift group)
    subtype: i32,            // +0x04 (0 = Stationary Mine, 2 = Reverse Nitro Rift!)
    owner_veh_idx: i32,      // +0x08 (AI opponent index so spawned hazard is hostile to player!)
    target_veh_idx: i32,     // +0x0C (-1)
    unk_10: f32,             // +0x10
    actor_id: i32,           // +0x14 (0 -> auto-assigned)
    unk_18: i32,             // +0x18
    unk_1c: i32,             // +0x1C
    use_custom_matrix: u8,   // +0x20 (1 = use transform below!)
    flag_21: u8,             // +0x21
    flag_22: u8,             // +0x22 (1)
    flag_23: u8,             // +0x23
    right: [f32; 3],         // +0x24..0x30
    up: [f32; 3],            // +0x30..0x3C
    forward: [f32; 3],       // +0x3C..0x48
    pos: [f32; 3],           // +0x48..0x54
    f54: f32,                // +0x54
    f58: f32,                // +0x58 (-1.0 for Reverse Nitro Rift)
    i5c: i32,                // +0x5C
    i60: i32,                // +0x60
}

/// Read the vehicle's live `4x3` world transform matrix (`12` floats: `Right[3], Up[3], Forward[3], Pos[3]`)
/// using the exact virtual call sequence from `ApplyRiftHit` (`0x00BEB05E..0x00BEB072`).
fn read_vehicle_world_matrix(vehicle_idx_0based: i32) -> Option<[f32; 12]> {
    let veh = get_vehicle_ptr(vehicle_idx_0based)?;
    let base = exe_base();
    unsafe {
        let comp_idx = *((veh + VEH_OFFSET_ACTOR_COMP_IDX) as *const u8) as i32;
        let get_comp: unsafe extern "thiscall" fn(usize, i32) -> usize =
            std::mem::transmute(base + RVA_FN_GET_PHYSICS_VEHICLE);
        let comp = get_comp(veh, comp_idx);
        if comp == 0 {
            return None;
        }
        let vtable = *(comp as *const usize);
        if vtable == 0 {
            return None;
        }
        let get_mat_addr = *((vtable + 0x14) as *const usize);
        if get_mat_addr == 0 {
            return None;
        }
        let get_mat: unsafe extern "thiscall" fn(usize) -> *const f32 =
            std::mem::transmute(get_mat_addr);
        let mat_ptr = get_mat(comp);
        if mat_ptr.is_null() {
            return None;
        }
        let mut out = [0.0f32; 12];
        ptr::copy_nonoverlapping(mat_ptr, out.as_mut_ptr(), 12);
        Some(out)
    }
}

/// Spawn a real 3D hazard (`subtype = 0` -> Enemy Mine, `subtype = 2` -> Purple Reverse Nitro Rift)
/// `distance_ahead_m` meters directly in front of `player_idx_0based`!
fn spawn_hazard_in_front_of_player(
    player_idx_0based: i32,
    subtype: i32,
    distance_ahead_m: f32,
    up_offset_m: f32,
) -> bool {
    set_player_vehicle_idx(player_idx_0based);
    let count = get_active_vehicle_count();
    if count <= 0 {
        return false;
    }
    let Some(mat) = read_vehicle_world_matrix(player_idx_0based) else {
        return false;
    };
    let owner_idx = if count > 1 {
        if player_idx_0based == 0 { 1 } else { 0 }
    } else {
        player_idx_0based
    };

    let base = exe_base();
    unsafe {
        let mut params: SpawnPerkParams = std::mem::zeroed();
        let init_params: unsafe extern "thiscall" fn(*mut SpawnPerkParams, i32, i32, i32) =
            std::mem::transmute(base + RVA_FN_SPAWN_PERK_PARAMS_INIT);
        init_params(&mut params, 5, subtype, owner_idx);

        params.use_custom_matrix = 1;
        params.flag_22 = 1;
        params.right = [mat[0], mat[1], mat[2]];
        params.up = [mat[3], mat[4], mat[5]];
        params.forward = [mat[6], mat[7], mat[8]];
        params.pos = [
            mat[9] + mat[6] * distance_ahead_m + mat[3] * up_offset_m,
            mat[10] + mat[7] * distance_ahead_m + mat[4] * up_offset_m,
            mat[11] + mat[8] * distance_ahead_m + mat[5] * up_offset_m,
        ];
        if subtype == 2 {
            // Verified at `0x00BEF07E` for Reverse Nitro Rift
            params.f54 = 0.0;
            params.f58 = -1.0;
        }

        let spawn_perk: unsafe extern "thiscall" fn(usize, *mut SpawnPerkParams) -> usize =
            std::mem::transmute(base + RVA_FN_PERK_MANAGER_SPAWN_PERK);
        let spawned = spawn_perk(base + RVA_PERK_MANAGER_SINGLETON, &mut params);
        crate::file_log(&format!(
            "[Trap:SpawnPerk] subtype={subtype} owner={owner_idx} dist={distance_ahead_m}m pos=({:.1},{:.1},{:.1}) -> ptr=0x{spawned:X}",
            params.pos[0], params.pos[1], params.pos[2]
        ));
        spawned != 0
    }
}

/// Spawn a real 3D glowing Enemy Mine right in front of the player's car!
pub fn spawn_mine_in_face_trap(player_idx_0based: i32, distance_ahead_m: f32) -> bool {
    spawn_hazard_in_front_of_player(player_idx_0based, 0, distance_ahead_m, 0.3)
}

/// Speed Brake Trap: Directly spawns `(perk_type = 0 [Nitrous], subtype = 2 [Backward Airbrake / Speed Brake])`
/// attached to `player_idx_0based` via `C_PerkManager::SpawnPerk` (`0x00BAAD50` -> `0x00BEF200` -> `0x00BAB870`),
/// and immediately clears `[perk_ptr + 0x28] = 0` so the next-frame tailgater shockwave loop (`0x00BF08D0`)
/// NEVER hits any of the 19 AI opponents — ONLY the player's car gets braked!
pub fn apply_speed_brake_trap(player_idx_0based: i32) -> bool {
    set_player_vehicle_idx(player_idx_0based);
    if get_vehicle_ptr(player_idx_0based).is_none() {
        return false;
    }
    let base = exe_base();
    let perk_mgr = base + RVA_PERK_MANAGER_SINGLETON;
    unsafe {
        let mut params: SpawnPerkParams = std::mem::zeroed();
        let init_params: unsafe extern "thiscall" fn(*mut SpawnPerkParams, i32, i32, i32) =
            std::mem::transmute(base + RVA_FN_SPAWN_PERK_PARAMS_INIT);
        // perk_type = 0 (Nitrous), subtype = 2 (Normal Backward Nitro = Speed Brake!), owner = player_idx_0based
        init_params(&mut params, PerkType::Nitro as i32, 2, player_idx_0based);
        params.f58 = -1.0;

        if let Some(mat) = read_vehicle_world_matrix(player_idx_0based) {
            params.use_custom_matrix = 1;
            params.flag_22 = 1;
            params.right = [mat[0], mat[1], mat[2]];
            params.up = [mat[3], mat[4], mat[5]];
            params.forward = [mat[6], mat[7], mat[8]];
            params.pos = [mat[9], mat[10], mat[11]];
        }

        let spawn_perk: unsafe extern "thiscall" fn(usize, *mut SpawnPerkParams) -> usize =
            std::mem::transmute(base + RVA_FN_PERK_MANAGER_SPAWN_PERK);
        let handle = spawn_perk(perk_mgr, &mut params);

        // Immediately deactivate the lingering AOE tailgater check (`0x00BF08D0` checks `byte [perk + 0x28] == 0`)
        // because `0x00BEF200` already applied the Speed Brake synchronously to `player_idx_0based`!
        let mut perk_ptr = 0usize;
        if handle != 0 {
            let get_perk: unsafe extern "thiscall" fn(usize, usize) -> usize =
                std::mem::transmute(base + RVA_FN_PERK_MANAGER_GET_PERK_BY_ID);
            perk_ptr = get_perk(perk_mgr, handle);
            if perk_ptr != 0 {
                ptr::write_volatile((perk_ptr + 0x28) as *mut u8, 0);
            }
        }

        crate::file_log(&format!(
            "[Trap:SpeedBrake] SpawnPerk(0, 2, owner={player_idx_0based}) -> handle=0x{handle:X} perk_ptr=0x{perk_ptr:X} (AI AOE suppressed)"
        ));
        handle != 0
    }
}

pub fn apply_vehicle_damage(vehicle_idx_0based: i32, damage_points: i32) -> bool {
    if get_vehicle_ptr(vehicle_idx_0based).is_none() || damage_points <= 0 {
        return false;
    }
    let base = exe_base();
    unsafe {
        ptr::write_volatile(
            (base + RVA_DAMAGE_VEHICLE_IDX_1BASED) as *mut i32,
            vehicle_idx_0based + 1,
        );
        ptr::write_volatile((base + RVA_DAMAGE_AMOUNT) as *mut i32, damage_points);
        let action: unsafe extern "C" fn() = std::mem::transmute(base + RVA_FN_APPLY_DAMAGE);
        action();
    }
    true
}

/// Phantom Ram Trap: violent `Flip Forward` launch (`phys_veh + 0x07E8 = 9`) + `pct%` Max HP damage!
pub fn trigger_phantom_ram_trap(vehicle_idx_0based: i32, pct: i32) -> Option<(i32, i32, i32)> {
    set_player_vehicle_idx(vehicle_idx_0based);
    let (cur, max) = get_vehicle_health(vehicle_idx_0based)?;
    if cur <= 0 || max <= 0 {
        return None;
    }
    let flipped = apply_fake_physics_reaction(vehicle_idx_0based, FAKE_PHYSICS_FLIP_FORWARD);
    crate::file_log(&format!(
        "[Trap] Phantom Ram FlipForward applied to C_PhysicsVehicle: {flipped}"
    ));
    let dmg = ((max * pct.clamp(1, 100)) / 100).max(1);
    if apply_vehicle_damage(vehicle_idx_0based, dmg) {
        Some((dmg, cur, max))
    } else {
        None
    }
}

/// 1-Hit Critical HP Trap: `Spin 45 MiniMine` jolt on `C_PhysicsVehicle` + `cur - 1` damage leaving vehicle at `1 HP`.
pub fn leave_vehicle_at_one_hit(vehicle_idx_0based: i32) -> Option<(i32, i32, i32)> {
    set_player_vehicle_idx(vehicle_idx_0based);
    let (cur, max) = get_vehicle_health(vehicle_idx_0based)?;
    if cur <= 1 {
        return Some((0, cur, max));
    }
    let _ = apply_fake_physics_reaction(vehicle_idx_0based, FAKE_PHYSICS_SPIN_MINIMINE_LEFT);
    let dmg = cur - 1;
    if apply_vehicle_damage(vehicle_idx_0based, dmg) {
        Some((dmg, cur, max))
    } else {
        None
    }
}

pub fn repair_vehicle_damage(vehicle_idx_0based: i32, repair_points: i32) -> bool {
    if get_vehicle_ptr(vehicle_idx_0based).is_none() || repair_points <= 0 {
        return false;
    }
    let base = exe_base();
    unsafe {
        ptr::write_volatile(
            (base + RVA_DAMAGE_VEHICLE_IDX_1BASED) as *mut i32,
            vehicle_idx_0based + 1,
        );
        ptr::write_volatile((base + RVA_DAMAGE_AMOUNT) as *mut i32, repair_points);
        let action: unsafe extern "C" fn() = std::mem::transmute(base + RVA_FN_REPAIR_DAMAGE);
        action();
    }
    true
}

fn get_sp_state_ptr() -> Option<usize> {
    let base = exe_base();
    if base == 0 {
        return None;
    }
    unsafe {
        let ptr = *((base + RVA_SP_STATE_PTR) as *const usize);
        if ptr == 0 {
            None
        } else {
            Some(ptr)
        }
    }
}

pub fn is_career_loaded() -> bool {
    get_sp_state_ptr().is_some()
}

/// Recomputes and writes `sp_state[+0x00]` (`player_rank`, `1..25`) from `sp_state[+0x08..+0x0C]` (`i64 total_fans`)
/// using Blur's native `ComputeRankFromFans` (`0x00BFD5C0`). Since `apBlur` intercepts `SinglePlayer.ProcessUnlocks`,
/// `sp_state[+0x00]` would otherwise remain stale at an old rank, causing `GameInfo().rankProgress` (`0x00C074C0`)
/// to exceed `1.0` and overflow the top-right Fan Status bar!
pub fn sync_player_rank_from_fans() -> i32 {
    let Some(sp_state) = get_sp_state_ptr() else {
        return 0;
    };
    unsafe {
        let fans_lo = ptr::read_volatile((sp_state + 0x08) as *const u32);
        let fans_hi = ptr::read_volatile((sp_state + 0x0C) as *const i32);
        let compute_rank: unsafe extern "C" fn(usize, u32, i32) -> i32 =
            std::mem::transmute(exe_base() + RVA_FN_SP_COMPUTE_RANK_FROM_FANS);
        let computed = compute_rank(sp_state, fans_lo, fans_hi);
        if computed >= 1 {
            let cur = ptr::read_volatile(sp_state as *const i32);
            if cur != computed {
                ptr::write_volatile(sp_state as *mut i32, computed);
            }
        }
        computed
    }
}

unsafe fn set_u8_unlock_state_012(finder_rva: usize, record_id: i32, unlocked: bool) -> bool {
    let Some(sp_state) = get_sp_state_ptr() else {
        return false;
    };
    let finder: unsafe extern "C" fn(usize, i32) -> usize =
        std::mem::transmute(exe_base() + finder_rva);
    let rec = finder(sp_state, record_id);
    if rec == 0 {
        return false;
    }
    let field = (rec + 0x04) as *mut u8;
    let cur = ptr::read_volatile(field);
    if unlocked {
        if cur == 0 {
            ptr::write_volatile(field, 2);
        }
    } else if cur != 0 {
        ptr::write_volatile(field, 0);
    }
    true
}

unsafe fn set_u8_unlock_flag_14(finder_rva: usize, record_id: i32, unlocked: bool) -> bool {
    let Some(sp_state) = get_sp_state_ptr() else {
        return false;
    };
    let finder: unsafe extern "C" fn(usize, i32) -> usize =
        std::mem::transmute(exe_base() + finder_rva);
    let rec = finder(sp_state, record_id);
    if rec == 0 {
        return false;
    }
    let field = (rec + 0x14) as *mut u8;
    let target = if unlocked { 1u8 } else { 0u8 };
    if ptr::read_volatile(field) != target {
        ptr::write_volatile(field, target);
    }
    true
}

pub fn set_tier_unlocked(tier_id: i32, unlocked: bool) -> bool {
    unsafe { set_u8_unlock_state_012(RVA_FN_SP_FIND_TIER_RECORD, tier_id, unlocked) }
}

pub fn set_vehicle_unlocked(vehicle_id: i32, unlocked: bool) -> bool {
    unsafe { set_u8_unlock_state_012(RVA_FN_SP_FIND_VEHICLE_RECORD, vehicle_id, unlocked) }
}

pub fn set_mod_unlocked(mod_id: i32, unlocked: bool) -> bool {
    unsafe { set_u8_unlock_state_012(RVA_FN_SP_FIND_MOD_RECORD, mod_id, unlocked) }
}

pub fn set_boss_unlocked(boss_id: i32, unlocked: bool) -> bool {
    unsafe { set_u8_unlock_flag_14(RVA_FN_SP_FIND_BOSS_RECORD, boss_id, unlocked) }
}

pub fn set_event_unlocked(sp_event_id: i32, unlocked: bool) -> bool {
    unsafe { set_u8_unlock_flag_14(RVA_FN_SP_FIND_EVENT_RECORD, sp_event_id, unlocked) }
}

/// Reads `BossRecord[+0x15]` (`defeated`) directly so boss victory detection works even if `BossRecord[+0x14]` was locked!
pub fn is_boss_defeated_raw(boss_id: i32) -> bool {
    let Some(sp_state) = get_sp_state_ptr() else {
        return false;
    };
    unsafe {
        let finder: unsafe extern "C" fn(usize, i32) -> usize =
            std::mem::transmute(exe_base() + RVA_FN_SP_FIND_BOSS_RECORD);
        let rec = finder(sp_state, boss_id);
        if rec == 0 {
            false
        } else {
            ptr::read_volatile((rec + 0x15) as *const u8) != 0
        }
    }
}

/// Permutes (or restores when `ordered_sp_event_ids` is empty) the 54 non-boss `C_SpEventDef*` pointers
/// across the 9 Career Tiers inside `*(0x011C0874)` (`RVA 0x00DC_0874`), updating each `C_SpEventDef`'s
/// `slot_idx` (`+0x04`) and `parent_tier_ptr` (`+0x08`) so UI cards, track previews, restrictions,
/// race launches, and post-race completion all use the shuffled events natively!
pub fn apply_career_event_order(ordered_sp_event_ids: &[i32]) -> bool {
    let base = exe_base();
    if base == 0 {
        return false;
    }
    unsafe {
        let mgr_ptr = *((base + RVA_SP_TIER_DEFS_CONTAINER_PTR) as *const usize);
        if mgr_ptr == 0 {
            return false;
        }
        let tiers_vec_ptr = *(mgr_ptr as *const usize);
        if tiers_vec_ptr == 0 {
            return false;
        }
        let tiers_arr = *(tiers_vec_ptr as *const usize);
        let tier_count = *((tiers_vec_ptr + 0x04) as *const i32);
        if tiers_arr == 0 || tier_count < 9 {
            return false;
        }

        let Ok(mut cache_guard) = VANILLA_NON_BOSS_EVENT_DEF_PTRS.lock() else {
            return false;
        };

        // Snapshot vanilla 54 (sp_event_id, C_SpEventDef*) pairs on first call
        if cache_guard.is_none() {
            let mut snapshot = Vec::with_capacity(54);
            for t_idx in 0..9usize {
                let tier_def = *((tiers_arr + t_idx * 4) as *const usize);
                if tier_def == 0 {
                    return false;
                }
                let ev_arr = *((tier_def + 0x0C) as *const usize);
                let ev_cnt = *((tier_def + 0x10) as *const i32);
                if ev_arr == 0 || ev_cnt <= 0 {
                    return false;
                }
                for s_idx in 0..(ev_cnt as usize) {
                    let ev_def = *((ev_arr + s_idx * 4) as *const usize);
                    if ev_def == 0 {
                        continue;
                    }
                    let kind = *(ev_def as *const i32);
                    if kind != 4 {
                        let sp_id = *((ev_def + 0x0C) as *const i32);
                        snapshot.push((sp_id, ev_def));
                    }
                }
            }
            if snapshot.len() != 54 {
                crate::file_log(&format!(
                    "[EventShuffle] Unexpected non-boss event count in TierDefs: {}",
                    snapshot.len()
                ));
                return false;
            }
            *cache_guard = Some(snapshot);
        }

        let vanilla = cache_guard.as_ref().unwrap();
        let target_ptrs: Vec<usize> = if ordered_sp_event_ids.len() == 54 {
            let mut resolved = Vec::with_capacity(54);
            for &want_id in ordered_sp_event_ids {
                if let Some(&(_, ptr_val)) = vanilla.iter().find(|&&(id, _)| id == want_id) {
                    resolved.push(ptr_val);
                } else {
                    crate::file_log(&format!(
                        "[EventShuffle] Unknown sp_event_id {want_id} in event_order; falling back to vanilla."
                    ));
                    resolved.clear();
                    break;
                }
            }
            if resolved.len() == 54 {
                resolved
            } else {
                vanilla.iter().map(|&(_, p)| p).collect()
            }
        } else {
            vanilla.iter().map(|&(_, p)| p).collect()
        };

        let mut cursor = 0usize;
        for t_idx in 0..9usize {
            let tier_def = *((tiers_arr + t_idx * 4) as *const usize);
            let ev_arr = *((tier_def + 0x0C) as *const usize);
            let ev_cnt = *((tier_def + 0x10) as *const i32);
            for s_idx in 0..(ev_cnt as usize) {
                let slot_ptr = (ev_arr + s_idx * 4) as *mut usize;
                let cur_ev_def = *slot_ptr;
                if cur_ev_def == 0 {
                    continue;
                }
                let kind = *(cur_ev_def as *const i32);
                if kind != 4 && cursor < target_ptrs.len() {
                    let new_ev_def = target_ptrs[cursor];
                    cursor += 1;
                    ptr::write_volatile(slot_ptr, new_ev_def);
                    ptr::write_volatile((new_ev_def + 0x04) as *mut i32, s_idx as i32);
                    ptr::write_volatile((new_ev_def + 0x08) as *mut usize, tier_def);
                }
            }
        }

        crate::file_log(&format!(
            "[EventShuffle] Applied Career event layout ({cursor} non-boss slots, shuffled={})",
            ordered_sp_event_ids.len() == 54
        ));
        cursor == 54
    }
}
