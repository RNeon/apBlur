//! Direct memory, vtable hooks, & engine subsystem calls for `Blur.exe` (Patch 1.2).
//!
//! All offsets are stored as RVAs relative to `GetModuleHandleA(NULL)` (default `0x00400000`).

use std::collections::HashSet;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleA;
use windows_sys::Win32::System::Memory::{
    VirtualAlloc, VirtualProtect, MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, PAGE_READWRITE,
};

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
const VEH_OFFSET_SLOTS_PTR: usize = 0x0EAC; // C_Vector<PerkSlot>::m_data (24 bytes each; NULL until first pickup!)
const VEH_OFFSET_SLOTS_LEN: usize = 0x0EB4; // C_Vector<PerkSlot>::m_size (i32 occupied slot count 0..=3)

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

/// Static Career Tier/Event Definition container (`*(0x011C0874)`, `RVA 0x00DC_0874`) for shuffling the 54 non-boss events,
/// and Career Vehicle/Mod unlock definition container (`*(0x011C0870)`, `RVA 0x00DC_0870`) for 32-bit Boss Mod hashes!
const RVA_SP_MOD_DEFS_CONTAINER_PTR: usize = 0x00DC_0870;
const RVA_SP_TIER_DEFS_CONTAINER_PTR: usize = 0x00DC_0874;

/// `C_ProfileStringHandler::Resolve` vtable slot (`0x00AA_A874`, points to `0x0079D0F0`) & primary pad index (`0x00CE_6B04`):
/// Resolves `"PROFILE_PAD_NAME"` and `"PROFILE_PAD0_NAME"` across all menus, status bars, race rules, and HUD!
const RVA_VTABLE_PROFILE_STRING_RESOLVE: usize = 0x00AA_A874;
const RVA_PRIMARY_PAD_INDEX: usize = 0x00CE_6B04;

/// `C_SpStringHandler::Resolve` vtable slot (`0x00AE_BBB0`, points to `0x00C41EA0`):
/// Resolves `"SPL_SP_STARS_AND_MAX"` (`36/450` in the top-right status bar), `"SPL_SP_STARS"`, and `"SPL_SP_MAX_STARS"`!
const RVA_VTABLE_SP_STRING_RESOLVE: usize = 0x00AE_BBB0;

/// Native UI Gadget lookup & `C_UiTextBox` (`GetType() == 0x24`) full 255-char UTF-16LE helpers:
const RVA_UI_GADGET_MGR_SINGLETON: usize = 0x00D6_0B58;
const RVA_FN_FIND_UI_GADGET_BY_ID: usize = 0x0034_8B90; // thiscall(mgr, gadget_id) -> gadget_ptr
const RVA_FN_UITEXTBOX_SET_LIMIT: usize = 0x0038_5B10; // thiscall(textbox_ptr, max_chars_up_to_255)
const RVA_FN_UITEXTBOX_SET_TEXT: usize = 0x0038_45F0; // thiscall(textbox_ptr, utf16_ptr)
const UITEXTBOX_TYPE_ID: i32 = 0x24;
const UITEXTBOX_OFFSET_FONT_SCALE: usize = 0x01F4; // f32 rendered font scale
const UITEXTBOX_OFFSET_TEXT_BUF: usize = 0x04B8; // u16[256] raw typed UTF-16LE text buffer
const UITEXTBOX_OFFSET_TEXT_LEN: usize = 0x06B8; // u16 current text length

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

/// `C_PickupActor` (`0x00ECA020`) & `C_SpPickupActor` (`0x00ECA080`) vtable hooks for native Shuffling / Mystery Pickups:
/// - `OnInit` (`vtable + 0x30`: `0x00AC_A050` -> `0x00B5A800`, `0x00AC_A0B0` -> `0x00B5C1C0`)
/// - `SelectRandomPerkType` (`vtable + 0x4C`: `0x00AC_A06C` & `0x00AC_A0CC` -> `0x00B5B2A0`)
const RVAS_VTABLE_PICKUP_ON_INIT: [usize; 2] = [0x00AC_A050, 0x00AC_A0B0];
const RVAS_VTABLE_PICKUP_SELECT_RANDOM: [usize; 2] = [0x00AC_A06C, 0x00AC_A0CC];
const RVA_ENFORCE_RANDOM_PICKUPS: usize = 0x00DB_F298;
const RVA_FORCE_EQUAL_PROB_PICKUPS: usize = 0x00DB_F6E0;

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

/// Live In-Race `C_VehicleScoringLogicComponent` (`0x00EF48B0`) & `C_SpVehicleScoringLogicComponent` (`0x00EF4940`)
/// `OnInit` (`vtable + 0x0C`: `0x00AF_48BC`, `0x00AF_494C`) for mid-race Fan Packages:
const RVAS_VTABLE_SCORING_ON_INIT: [usize; 2] = [0x00AF_48BC, 0x00AF_494C];
const RVA_FN_SCORING_INIT_COMBO: usize = 0x0006_E0E0; // thiscall(scoring_comp, event_kind, veh_idx)
const RVA_FN_SCORING_BANK_PENDING_FANS: usize = 0x0007_6E80; // thiscall(scoring_comp)

/// Native D3D9 Renderer (`*(0x01143798)`) & UI Dynamic Texture Registry (`0x01160F38 + 0x58C..0x68C`)
/// for uploading custom Archipelago notification icons (`REMOTE_GAMERPIC_15..18`, `D3DFMT_A8R8G8B8` `D3DPOOL_MANAGED`):
const RVA_RENDERER_PTR: usize = 0x00D4_3798;
const RVA_FN_RENDERER_CREATE_TEXTURE: usize = 0x001A_6760; // thiscall(renderer, w, h, mips, flags, fmt, out_tex, a7, a8) -> u8
const RVA_UI_DYN_TEX_ARRAY: usize = 0x00D6_14C4; // *mut C_DynamicTexture[64] (`0x01160F38 + 0x58C`)
const RVA_UI_DYN_TEX_COUNT: usize = 0x00D6_15C4; // i32 (`0x01160F38 + 0x68C`)
const RVA_VTABLE_GAMERPIC_TEX: usize = 0x00AA_A84C; // `C_GamerPictureTexture` (`+0x18`=u8 active, `+0x1A`=char[32], `+0x3C`=C_RendererTexture)

/// SinglePlayer Career Progression State (`*(0x012403AC)`) & binary-search Find-Or-Insert record helpers (`cdecl`):
const RVA_SP_STATE_PTR: usize = 0x00E4_03AC;
const RVA_RACE_CFG_SINGLETON_PTR: usize = 0x00D1_EDBC; // *(race_cfg + 0x88) = active gamedata_event_id (i32)
const RVA_FN_FIND_SP_EVENT_DEF: usize = 0x007F_D980; // cdecl(sp_state, gd_event_id) -> C_SpEventDef*
const RVA_FN_RECORD_DEMAND_PROGRESS: usize = 0x007C_E850; // thiscall(tracker, demand_type, val_bits, is_max_mode)
const RVA_FN_ON_DEMAND_TRIGGER: usize = 0x007C_F2E0; // thiscall(tracker, arg1, arg2)
const DEMAND_TYPE_FINISH_IN_DIFFERENT_CAR: i32 = 0x02;
const DEMAND_TYPE_FINISH_EVENTS: i32 = 0x03;
const DEMAND_TYPE_COMPLETE_FAN_RUNS: i32 = 0x0B;
const DEMAND_TYPE_COMPLETE_FAN_PARS: i32 = 0x0C;
const DEMAND_TYPE_GET_EVENT_LIGHTS: i32 = 0x11;
const DEMAND_TYPE_COMPLETE_SINGLE_FAN_RUN: i32 = 0x15;
const DEMAND_TYPE_GET_TOTAL_LIGHTS: i32 = 0x1B;
const DEMAND_TYPE_FINISH_IN_NATS_BMW: i32 = 0x1F;
const DEMAND_TYPE_WIN_ALL_EVENTS: i32 = 0x29;
const VANILLA_TIER_IDS: [i32; 9] = [
    -931_691_067,
    1_058_515_315,
    1_216_665_573,
    -5_566_768,
    -5_033_540,
    -1_118_498_679,
    1_460_070_473,
    -1_571_134_513,
    -260_079_263,
];
const RVA_FN_SP_COMPUTE_RANK_FROM_FANS: usize = 0x007F_D5C0; // cdecl(sp_state, fans_lo, fans_hi) -> i32 rank (1..25)
const RVA_FN_SP_FIND_TIER_RECORD: usize = 0x007F_E9C0; // rec + 0x04: u8 (0 = locked, 1 = new, 2 = unlocked)
const RVA_FN_SP_FIND_BOSS_RECORD: usize = 0x007F_EA00; // rec + 0x14: u8 unlocked, rec + 0x15: u8 defeated
const RVA_FN_SP_FIND_EVENT_RECORD: usize = 0x007F_EA50; // rec + 0x14: u8 unlocked, rec + 0x15: u8 medal (0..3)
const RVA_FN_SP_FIND_VEHICLE_RECORD: usize = 0x007F_EAA0; // rec + 0x04: u8 (0 = locked, 1 = new, 2 = unlocked)
const RVA_FN_SP_FIND_MOD_RECORD: usize = 0x007F_EAE0; // rec + 0x04: u8 (0 = locked, 1 = new, 2 = unlocked)
const RVA_FN_SP_GET_EVENT_LIGHTS: usize = 0x007F_FCB0; // cdecl(sp_state, ev_def) -> i32 total lights on event (0..7)
const RVA_FN_SP_IS_FAN_PAR_COMPLETE: usize = 0x007F_FDE0; // cdecl(sp_state, ev_def) -> u8
const RVA_FN_SP_IS_FAN_RUN_COMPLETE: usize = 0x007F_FE20; // cdecl(sp_state, ev_def) -> u8
const RVA_FN_SP_SET_DEMAND_PROGRESS_INT: usize = 0x0080_80E0; // cdecl(sp_state, demand_ptr, val)

type FnGivePerkToSlot = unsafe extern "thiscall" fn(usize, i32, i32, i32, i32, i32) -> u8;
type FnPerkInvOnInit = unsafe extern "thiscall" fn(usize) -> u8;
type FnPickupSelectRandom = unsafe extern "thiscall" fn(usize, i32, i32) -> u8;
type FnPerkInvOnMessage = unsafe extern "thiscall" fn(usize, usize) -> u8;
type FnProfileStringResolve = unsafe extern "thiscall" fn(usize, *const u8) -> *const u16;
type FnRecordDemandProgress = unsafe extern "thiscall" fn(usize, i32, u32, i32) -> usize;
type FnOnDemandTrigger = unsafe extern "thiscall" fn(usize, usize, usize);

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
static VEHICLE_SCORING_COMP_PTRS: [AtomicUsize; MAX_TRACKED_VEHICLES] = [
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
static ORIG_SCORING_ON_INIT: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static ORIG_PICKUP_ON_INIT: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static ORIG_PICKUP_SELECT_RANDOM: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static MYSTERY_PICKUPS_CONFIG: AtomicI32 = AtomicI32::new(0);
static MYSTERY_RNG_STATE: AtomicU32 = AtomicU32::new(0x9E37_79B9);
static LAST_LOGGED_MYSTERY_EVENT_PTR: AtomicUsize = AtomicUsize::new(0);
static ORIG_SP_PERK_INV_ON_MESSAGE: AtomicUsize = AtomicUsize::new(0);
static ORIG_HUD_FAN_DEMAND_ON_MESSAGE: AtomicUsize = AtomicUsize::new(0);
static ORIG_PROFILE_STRING_RESOLVE: AtomicUsize = AtomicUsize::new(0);
static ORIG_SP_STRING_RESOLVE: AtomicUsize = AtomicUsize::new(0);
static ORIG_RECORD_DEMAND_PROGRESS: AtomicUsize = AtomicUsize::new(0);
static ORIG_ON_DEMAND_TRIGGER: AtomicUsize = AtomicUsize::new(0);
static EVENTS_ARE_SHUFFLED: AtomicI32 = AtomicI32::new(0);
static IS_SPANISH_LANG: AtomicI32 = AtomicI32::new(0);
static IN_CROSS_TIER_DISPATCH: AtomicI32 = AtomicI32::new(0);
static CROSS_TIER_FILTER_TYPE: AtomicI32 = AtomicI32::new(-1);
static AP_LIGHTS_DISPLAY_ACTIVE: AtomicI32 = AtomicI32::new(0);
static AP_LIGHTS_CURRENT: AtomicI32 = AtomicI32::new(0);
static AP_LIGHTS_GOAL: AtomicI32 = AtomicI32::new(180);
static CURRENT_ACTIVE_SP_EVENT_ID: AtomicI32 = AtomicI32::new(0);
static COMPLETED_UNIQUE_FAN_DEMANDS: OnceLock<Mutex<(HashSet<String>, Vec<String>)>> = OnceLock::new();
static OVERRIDE_PLAYER_NAME: OnceLock<Mutex<Vec<u16>>> = OnceLock::new();
static TEXTBOX_BASE_SCALES: OnceLock<Mutex<Vec<(usize, f32)>>> = OnceLock::new();
static VANILLA_NON_BOSS_EVENT_DEF_PTRS: Mutex<Option<Vec<(i32, usize)>>> = Mutex::new(None);
static PROBE_LOG_COUNT: AtomicU32 = AtomicU32::new(0);
static ALLOW_BONUS_PERK_BYPASS: AtomicI32 = AtomicI32::new(0);
static BONUS_GIFTED_PERK_MASK: AtomicU32 = AtomicU32::new(0);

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

/// Resolves the active Career event's Mystery Pickups behavior directly in C++ from `*(race_cfg + 0x88)`:
/// - `0`: Off / Vanilla static pads (always `0` for Checkpoint `kind == 2`, or Destruction `kind == 3` when `races_only`)
/// - `1`: Shuffling / Random pads in Race (`0`), Fan (`1`), and Boss One-on-One (`4`)
/// - `2`: Shuffling / Random pads + Mixed Perk Slots in Destruction (`3`) when `races_and_destruction`
unsafe fn get_active_race_mystery_mode() -> i32 {
    let cfg = MYSTERY_PICKUPS_CONFIG.load(Ordering::Relaxed);
    if cfg <= 0 {
        return 0;
    }
    let base = exe_base();
    let Some(sp_state) = get_sp_state_ptr() else {
        return 0;
    };
    let Some(ev_def) = resolve_active_race_sp_event_def(base, sp_state) else {
        return 0;
    };
    let ev_kind = *(ev_def as *const i32);
    match ev_kind {
        0 | 1 | 4 => 1,
        3 if cfg >= 2 => 2,
        _ => 0,
    }
}

fn next_mystery_rng_u32(salt: usize) -> u32 {
    #[cfg(target_arch = "x86")]
    let tsc = unsafe { core::arch::x86::_rdtsc() as u32 };
    #[cfg(not(target_arch = "x86"))]
    let tsc = 0xA5A5_5A5Au32;

    let prev = MYSTERY_RNG_STATE.fetch_add(0x9E37_79B9, Ordering::Relaxed);
    let mut x = prev
        .wrapping_add(tsc)
        .wrapping_add((salt as u32).rotate_left(7))
        | 1;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    x
}

fn pick_unlocked_perk_from_mask(mask: u8, avoid: i32, salt: usize) -> i32 {
    let mut all = [0i32; 8];
    let mut all_len = 0usize;
    let mut diff = [0i32; 8];
    let mut diff_len = 0usize;
    for p in 0..8i32 {
        if (mask & (1u8 << (p as u32))) != 0 {
            all[all_len] = p;
            all_len += 1;
            if p != avoid {
                diff[diff_len] = p;
                diff_len += 1;
            }
        }
    }
    let r = next_mystery_rng_u32(salt);
    if diff_len > 0 {
        diff[(r as usize) % diff_len]
    } else if all_len > 0 {
        all[(r as usize) % all_len]
    } else {
        (r & 7) as i32
    }
}

unsafe fn zero_pickup_quota_counts(this_pickup: usize) {
    if this_pickup == 0 {
        return;
    }
    let veh_mgr = *((this_pickup + 0x1AC) as *const usize);
    if veh_mgr == 0 {
        return;
    }
    let counts_ptr = *((veh_mgr + 0x614) as *const usize);
    if counts_ptr != 0 {
        for p in 0..8usize {
            ptr::write_volatile((counts_ptr + p * 4) as *mut i32, 0);
        }
    }
}

/// Write `max_slots` (`1..=3`) directly into Blur's native `C_RaceRules` slot cap for `player_idx`
/// (and allow mixed perk types across slots in Destruction when Mystery Pickups Chaos mode is active).
unsafe fn sync_native_rules_slot_cap(inv_ptr: usize, player_idx: i32, max_slots: i32) {
    if inv_ptr == 0 || player_idx < 0 {
        return;
    }
    let rules_ptr = *((inv_ptr + 0x38) as *const usize);
    if rules_ptr != 0 {
        let veh_rules = rules_ptr + (player_idx as usize) * RULES_VEHICLE_STRIDE;
        let cap_addr = (veh_rules + RULES_OFFSET_MAX_PERK_SLOTS) as *mut i32;
        ptr::write_volatile(cap_addr, max_slots.clamp(1, 3));
        if get_active_race_mystery_mode() == 2 {
            ptr::write_volatile((veh_rules + 0x02DC) as *mut u8, 1);
        }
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
            if (0..20).contains(&inv_veh_idx) && get_active_race_mystery_mode() == 2 {
                let rules_ptr = *((this_inv + 0x38) as *const usize);
                if rules_ptr != 0 {
                    let veh_rules = rules_ptr + (inv_veh_idx as usize) * RULES_VEHICLE_STRIDE;
                    ptr::write_volatile((veh_rules + 0x02DC) as *mut u8, 1);
                }
            }
        }

        if inv_veh_idx == player_idx {
            PLAYER_PERK_INV_PTR.store(this_inv, Ordering::Relaxed);
            let max_slots = MAX_PLAYER_SLOTS.load(Ordering::Relaxed).clamp(1, 3);
            sync_native_rules_slot_cap(this_inv, player_idx, max_slots);

            if (0..8).contains(&perk_type) && ALLOW_BONUS_PERK_BYPASS.load(Ordering::Relaxed) == 0 {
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
            if (0..20).contains(&inv_veh_idx) && get_active_race_mystery_mode() == 2 {
                let rules_ptr = *((this_inv + 0x38) as *const usize);
                if rules_ptr != 0 {
                    let veh_rules = rules_ptr + (inv_veh_idx as usize) * RULES_VEHICLE_STRIDE;
                    ptr::write_volatile((veh_rules + 0x02DC) as *mut u8, 1);
                }
            }
        }
        let player_idx = PLAYER_VEHICLE_IDX.load(Ordering::Relaxed);
        if inv_veh_idx == player_idx {
            PLAYER_PERK_INV_PTR.store(this_inv, Ordering::Relaxed);
            BONUS_GIFTED_PERK_MASK.store(0, Ordering::Relaxed);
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

unsafe fn on_scoring_comp_init_common(this_comp: usize, slot_idx: usize) -> u8 {
    let orig_addr = ORIG_SCORING_ON_INIT[slot_idx].load(Ordering::Relaxed);
    if orig_addr == 0 {
        return 0;
    }
    let orig_fn: FnPerkInvOnInit = std::mem::transmute(orig_addr);
    let res = orig_fn(this_comp);
    if res != 0 && this_comp != 0 {
        let veh_idx = *((this_comp + 0x28) as *const u8) as usize;
        if veh_idx < MAX_TRACKED_VEHICLES {
            VEHICLE_SCORING_COMP_PTRS[veh_idx].store(this_comp, Ordering::Relaxed);
        }
    }
    res
}

unsafe extern "thiscall" fn hooked_scoring_on_init_0(this_comp: usize) -> u8 {
    on_scoring_comp_init_common(this_comp, 0)
}
unsafe extern "thiscall" fn hooked_scoring_on_init_1(this_comp: usize) -> u8 {
    on_scoring_comp_init_common(this_comp, 1)
}

/// Converts static Career power-up pads (`perk_type` `0..=7`) into native Multiplayer Shuffling Pads (`+0xE3 = 1`)
/// whenever `mystery_pickups` is active for the current Career event (`Race`, `One-on-One`, or `Destruction` Chaos),
/// leaving Fan Demand/Fan Run tokens (`8`), Fan Run gates (`9`), and Checkpoint Stopwatches (`10`) 100% untouched!
unsafe fn on_pickup_init_common(this_pickup: usize, slot_idx: usize) -> u8 {
    let orig_addr = ORIG_PICKUP_ON_INIT[slot_idx].load(Ordering::Relaxed);
    if orig_addr == 0 {
        return 0;
    }
    let orig_fn: FnPerkInvOnInit = std::mem::transmute(orig_addr);
    let res = orig_fn(this_pickup);
    if res != 0 && this_pickup != 0 {
        let cur_perk = *((this_pickup + 0x1C0) as *const i32);
        if (0..8).contains(&cur_perk) {
            let mode = get_active_race_mystery_mode();
            if mode > 0 {
                zero_pickup_quota_counts(this_pickup);
                let veh_mgr = *((this_pickup + 0x1AC) as *const usize);
                if veh_mgr != 0 {
                    // Match Blur Multiplayer's calm native `ShuffleTime = 5.0s` hold interval between spins
                    ptr::write_volatile((veh_mgr + 0x628) as *mut f32, 5.0f32);
                }

                // Always cycle across all 8 power-ups (`0xFF`) so AI racers are never nerfed to the player's
                // unlocked subset and 0-item starts have zero edge cases (`GivePerkToSlot` still gates the player!).
                let mask: u8 = 0xFF;
                let p_now = pick_unlocked_perk_from_mask(mask, -1, this_pickup);
                let p_next =
                    pick_unlocked_perk_from_mask(mask, p_now, this_pickup.wrapping_add(0x9E37));

                ptr::write_volatile((this_pickup + 0xE3) as *mut u8, 1);
                ptr::write_volatile((this_pickup + 0x108) as *mut u8, mask);
                ptr::write_volatile((this_pickup + 0x1C0) as *mut i32, p_now);
                ptr::write_volatile((this_pickup + 0x1C4) as *mut i32, p_next);

                // Stagger initial shuffle timers across `1.20s .. 5.80s` so pads don't all spin in lockstep
                let phase = 1.20f32
                    + ((next_mystery_rng_u32(this_pickup ^ 0x55AA) % 4600) as f32) * 0.001f32;
                ptr::write_volatile((this_pickup + 0xF0) as *mut f32, phase);

                // Immediately swap the 3D hologram to `p_now` so pads are randomized from frame 0 at the starting grid!
                let vt = *(this_pickup as *const usize);
                if vt != 0 {
                    let spawn_fx_addr = *((vt + 0x48) as *const usize);
                    if spawn_fx_addr != 0 {
                        let spawn_fx: unsafe extern "thiscall" fn(usize) =
                            std::mem::transmute(spawn_fx_addr);
                        spawn_fx(this_pickup);
                    }
                }

                let base = exe_base();
                if let Some(sp_state) = get_sp_state_ptr() {
                    if let Some(ev_def) = resolve_active_race_sp_event_def(base, sp_state) {
                        if LAST_LOGGED_MYSTERY_EVENT_PTR.swap(ev_def, Ordering::Relaxed) != ev_def {
                            let ev_kind = *(ev_def as *const i32);
                            let sp_ev_id = *((ev_def + 0x0C) as *const i32);
                            crate::file_log(&format!(
                                "[MysteryPickups] Activated Shuffling Random Pads on sp_event_id={sp_ev_id} (kind={ev_kind}, mode={mode}, mask=0x{mask:02X})"
                            ));
                        }
                    }
                }
            }
        }
    }
    res
}

unsafe extern "thiscall" fn hooked_pickup_on_init_0(this_pickup: usize) -> u8 {
    on_pickup_init_common(this_pickup, 0)
}
unsafe extern "thiscall" fn hooked_pickup_on_init_1(this_pickup: usize) -> u8 {
    on_pickup_init_common(this_pickup, 1)
}

/// Replaces vanilla `0x00B5B2A0`'s `[veh_mgr + 0x614]` pad-quota subtraction (which exhausted on Retry and forced
/// every pad on the track to `0 = Nitrous`) with an exact uniform PRNG roll over unlocked Archipelago power-ups!
unsafe fn on_pickup_select_random_common(
    this_pickup: usize,
    a1: i32,
    a2: i32,
    slot_idx: usize,
) -> u8 {
    let orig_addr = ORIG_PICKUP_SELECT_RANDOM[slot_idx].load(Ordering::Relaxed);
    if orig_addr == 0 {
        return 0;
    }
    if this_pickup != 0 {
        let cur_perk = *((this_pickup + 0x1C0) as *const i32);
        if (0..8).contains(&cur_perk) && get_active_race_mystery_mode() > 0 {
            zero_pickup_quota_counts(this_pickup);
            let mask: u8 = 0xFF;
            ptr::write_volatile((this_pickup + 0x108) as *mut u8, mask);

            let mut queued = *((this_pickup + 0x1C4) as *const i32);
            if !(0..8).contains(&queued) {
                queued = pick_unlocked_perk_from_mask(mask, cur_perk, this_pickup);
                ptr::write_volatile((this_pickup + 0x1C4) as *mut i32, queued);
            }
            let next_rolled =
                pick_unlocked_perk_from_mask(mask, queued, this_pickup.wrapping_add(0x1337));
            ptr::write_volatile((this_pickup + 0x1C0) as *mut i32, next_rolled);
            return 1;
        }
    }
    let orig_fn: FnPickupSelectRandom = std::mem::transmute(orig_addr);
    orig_fn(this_pickup, a1, a2)
}

unsafe extern "thiscall" fn hooked_pickup_select_random_0(
    this_pickup: usize,
    a1: i32,
    a2: i32,
) -> u8 {
    on_pickup_select_random_common(this_pickup, a1, a2, 0)
}
unsafe extern "thiscall" fn hooked_pickup_select_random_1(
    this_pickup: usize,
    a1: i32,
    a2: i32,
) -> u8 {
    on_pickup_select_random_common(this_pickup, a1, a2, 1)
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
            if (0..20).contains(&inv_veh_idx) && get_active_race_mystery_mode() == 2 {
                let rules_ptr = *((this_inv + 0x38) as *const usize);
                if rules_ptr != 0 {
                    let veh_rules = rules_ptr + (inv_veh_idx as usize) * RULES_VEHICLE_STRIDE;
                    ptr::write_volatile((veh_rules + 0x02DC) as *mut u8, 1);
                }
            }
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

unsafe fn patch_inline_prologue(
    fn_addr: usize,
    stolen_len: usize,
    expected_prefix: &[u8],
    new_fn: usize,
) -> Option<usize> {
    if stolen_len < 5 || stolen_len > 16 || expected_prefix.len() > stolen_len {
        return None;
    }
    let live_prefix = std::slice::from_raw_parts(fn_addr as *const u8, expected_prefix.len());
    if live_prefix != expected_prefix {
        crate::file_log(&format!(
            "[Hook] Prologue mismatch at 0x{fn_addr:08X} (got {live_prefix:02X?}, expected {expected_prefix:02X?})"
        ));
        return None;
    }

    let tramp = VirtualAlloc(
        ptr::null(),
        32,
        MEM_COMMIT | MEM_RESERVE,
        PAGE_EXECUTE_READWRITE,
    ) as *mut u8;
    if tramp.is_null() {
        return None;
    }

    ptr::copy_nonoverlapping(fn_addr as *const u8, tramp, stolen_len);
    *tramp.add(stolen_len) = 0xE9;
    let back_rel = fn_addr
        .wrapping_add(stolen_len)
        .wrapping_sub((tramp as usize).wrapping_add(stolen_len + 5)) as i32;
    ptr::write_unaligned(tramp.add(stolen_len + 1) as *mut i32, back_rel);

    let mut old_prot: u32 = 0;
    if VirtualProtect(
        fn_addr as *const c_void,
        stolen_len,
        PAGE_EXECUTE_READWRITE,
        &mut old_prot,
    ) == 0
    {
        return None;
    }

    let dst = fn_addr as *mut u8;
    *dst = 0xE9;
    let hook_rel = new_fn.wrapping_sub(fn_addr.wrapping_add(5)) as i32;
    ptr::write_unaligned(dst.add(1) as *mut i32, hook_rel);
    for pad in 5..stolen_len {
        *dst.add(pad) = 0x90;
    }

    let mut dummy: u32 = 0;
    let _ = VirtualProtect(fn_addr as *const c_void, stolen_len, old_prot, &mut dummy);
    Some(tramp as usize)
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
        // Permanently disable `Game.PreviouslyOnBlurEnabled` (`VA 0x01212EC0`, checked by `Amax.CanShowPreviouslyOnBlur` @ `0x00B860D0`)
        // because randomized Multiworld progression makes vanilla "Previously on Blur" recaps inaccurate/broken.
        ptr::write_volatile((base + 0x00E1_2EC0) as *mut u8, 0);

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

        let scoring_init_hooks: [usize; 2] = [
            hooked_scoring_on_init_0 as *const () as usize,
            hooked_scoring_on_init_1 as *const () as usize,
        ];
        for (i, rva) in RVAS_VTABLE_SCORING_ON_INIT.into_iter().enumerate() {
            if let Some(orig_sc) =
                patch_vtable_slot((base + rva) as *mut usize, scoring_init_hooks[i])
            {
                ORIG_SCORING_ON_INIT[i].store(orig_sc, Ordering::Relaxed);
            }
        }

        let pickup_init_hooks: [usize; 2] = [
            hooked_pickup_on_init_0 as *const () as usize,
            hooked_pickup_on_init_1 as *const () as usize,
        ];
        for (i, rva) in RVAS_VTABLE_PICKUP_ON_INIT.into_iter().enumerate() {
            if let Some(orig_pk) =
                patch_vtable_slot((base + rva) as *mut usize, pickup_init_hooks[i])
            {
                ORIG_PICKUP_ON_INIT[i].store(orig_pk, Ordering::Relaxed);
            }
        }

        let pickup_sel_hooks: [usize; 2] = [
            hooked_pickup_select_random_0 as *const () as usize,
            hooked_pickup_select_random_1 as *const () as usize,
        ];
        for (i, rva) in RVAS_VTABLE_PICKUP_SELECT_RANDOM.into_iter().enumerate() {
            if let Some(orig_sel) =
                patch_vtable_slot((base + rva) as *mut usize, pickup_sel_hooks[i])
            {
                ORIG_PICKUP_SELECT_RANDOM[i].store(orig_sel, Ordering::Relaxed);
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

        let new_prof_str = hooked_profile_string_resolve as *const () as usize;
        if let Some(orig_prof_str) = patch_vtable_slot(
            (base + RVA_VTABLE_PROFILE_STRING_RESOLVE) as *mut usize,
            new_prof_str,
        ) {
            ORIG_PROFILE_STRING_RESOLVE.store(orig_prof_str, Ordering::Relaxed);
        }

        let new_sp_str = hooked_sp_string_resolve as *const () as usize;
        if let Some(orig_sp_str) = patch_vtable_slot(
            (base + RVA_VTABLE_SP_STRING_RESOLVE) as *mut usize,
            new_sp_str,
        ) {
            ORIG_SP_STRING_RESOLVE.store(orig_sp_str, Ordering::Relaxed);
        }

        // Cross-Tier Boss Demand tracking hooks for `randomize_events: true`:
        // 1) `0x00BCE850` (`push ebp; mov ebp, esp; and esp, -8` = 6 bytes)
        if let Some(orig_rec_bd) = patch_inline_prologue(
            base + RVA_FN_RECORD_DEMAND_PROGRESS,
            6,
            &[0x55, 0x8B, 0xEC, 0x83, 0xE4, 0xF8],
            hooked_record_demand_progress as *const () as usize,
        ) {
            ORIG_RECORD_DEMAND_PROGRESS.store(orig_rec_bd, Ordering::Relaxed);
        }
        // 2) `0x00BCF2E0` (`sub esp, 14h; cmp dword ptr [addr], -1` = 10 bytes)
        if let Some(orig_trig_bd) = patch_inline_prologue(
            base + RVA_FN_ON_DEMAND_TRIGGER,
            10,
            &[0x83, 0xEC, 0x14, 0x83, 0x3D],
            hooked_on_demand_trigger as *const () as usize,
        ) {
            ORIG_ON_DEMAND_TRIGGER.store(orig_trig_bd, Ordering::Relaxed);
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

fn normalize_fan_demand_key(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    // Strip legacy 3rd `:reward_fans` segment (e.g. `1231622672:4D3B1E51:175` -> `1231622672:4D3B1E51`)
    // because Blur adds a variable time-remaining bonus to `reward_fans` on every completion!
    let mut parts = trimmed.split(':');
    if let (Some(ev_id), Some(title_hash)) = (parts.next(), parts.next()) {
        format!("{ev_id}:{title_hash}")
    } else {
        trimmed.to_string()
    }
}

pub fn reset_completed_fan_demands(initial_keys: Vec<String>) -> usize {
    if let Ok(mut guard) = fan_demand_tracker().lock() {
        guard.0.clear();
        guard.1.clear();
        for k in initial_keys {
            let norm = normalize_fan_demand_key(&k);
            if !norm.is_empty() {
                guard.0.insert(norm);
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
                let mut sp_ev_id = 0i32;
                let base = exe_base();
                if let Some(sp_state) = get_sp_state_ptr() {
                    if let Some(ev_def) = resolve_active_race_sp_event_def(base, sp_state) {
                        sp_ev_id = *((ev_def + 0x0C) as *const i32);
                    }
                }
                if sp_ev_id == 0 {
                    sp_ev_id = CURRENT_ACTIVE_SP_EVENT_ID.load(Ordering::Relaxed);
                }
                let title_hash = hash_fan_demand_utf16_title(msg_ptr);
                // IMPORTANT: Do NOT include `msg_ptr + 0x13C` (`reward_fans`) in the deduplication key!
                // Blur adds a dynamic speed/time-remaining bonus to `reward_fans` (e.g. 175 vs 183 vs 179),
                // whereas `(sp_ev_id, title_hash)` uniquely identifies the Track Fan Demand regardless of completion speed.
                let unique_key = format!("{sp_ev_id}:{title_hash:08X}");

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
        let slot_len = (*((veh + VEH_OFFSET_SLOTS_LEN) as *const i32)).clamp(0, 3) as usize;
        if slots_ptr == 0 || slot_len == 0 {
            return;
        }

        let mask = ENABLED_PERKS_MASK.load(Ordering::Relaxed)
            | BONUS_GIFTED_PERK_MASK.load(Ordering::Relaxed);
        let remove_slot: unsafe extern "thiscall" fn(usize, i32, i32, i32) =
            std::mem::transmute(exe_base() + RVA_FN_PERK_INV_REMOVE_SLOT);

        // Pass 1: Remove any active slot (`0..slot_len`) holding a locked power-up (unless gifted by `Helper: Random Power-up`)
        for slot_idx in (0..slot_len).rev() {
            let cur_ptr = *((veh + VEH_OFFSET_SLOTS_PTR) as *const usize);
            let cur_len = (*((veh + VEH_OFFSET_SLOTS_LEN) as *const i32)).clamp(0, 3) as usize;
            if cur_ptr == 0 || slot_idx >= cur_len {
                continue;
            }
            let slot_addr = cur_ptr + slot_idx * 24;
            let perk_type = *(slot_addr as *const i32);
            if (0..8).contains(&perk_type) && (mask & (1u32 << (perk_type as u32))) == 0 {
                crate::file_log(&format!(
                    "[Inventory] Stripping locked perk_type={perk_type} from slot {slot_idx}"
                ));
                remove_slot(inv_ptr, slot_idx as i32, 1, 0);
            }
        }

        // Pass 2: Remove any occupied slots beyond `max_slots` (from top slot downwards)
        let mut cur_len = (*((veh + VEH_OFFSET_SLOTS_LEN) as *const i32)).clamp(0, 3);
        while cur_len > max_slots {
            let excess_slot = cur_len - 1;
            crate::file_log(&format!(
                "[Inventory] Removing excess item in slot {excess_slot} to fit cap {max_slots}/3"
            ));
            remove_slot(inv_ptr, excess_slot, 1, 0);
            let next_len = (*((veh + VEH_OFFSET_SLOTS_LEN) as *const i32)).clamp(0, 3);
            if next_len >= cur_len {
                break;
            }
            cur_len = next_len;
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
    let prev = if enabled {
        ENABLED_PERKS_MASK.fetch_or(bit, Ordering::Relaxed)
    } else {
        ENABLED_PERKS_MASK.fetch_and(!bit, Ordering::Relaxed)
    };
    let was_enabled = (prev & bit) != 0;
    if was_enabled && !enabled {
        BONUS_GIFTED_PERK_MASK.fetch_and(!bit, Ordering::Relaxed);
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

/// Stores the Archipelago slot's global `mystery_pickups` setting (`0 = Off`, `1 = Races & 1-on-1`,
/// `2 = Races, 1-on-1 & Destruction`) so C++ `C_PickupActor` hooks automatically activate Shuffling Random Pads
/// on matching Career events (Race 1, subsequent races, and every Retry) without touching `0x011BF298`!
pub fn set_mystery_pickups_config(config_mode: i32) -> bool {
    let clamped = config_mode.clamp(0, 2);
    let prev = MYSTERY_PICKUPS_CONFIG.swap(clamped, Ordering::Relaxed);
    LAST_LOGGED_MYSTERY_EVENT_PTR.store(0, Ordering::Relaxed);
    let base = exe_base();
    if base != 0 {
        unsafe {
            // Keep vanilla `EnforceRandomPickups_NonPersist` (`0x011BF298`) & `ForceEqualProbability` (`0x011BF6E0`)
            // cleared to `0` so Retry never hits vanilla `0x00B5B6FC`'s all-Nitro quota exhaustion bug!
            ptr::write_volatile((base + RVA_ENFORCE_RANDOM_PICKUPS) as *mut u8, 0);
            ptr::write_volatile((base + RVA_FORCE_EQUAL_PROB_PICKUPS) as *mut u8, 0);
        }
    }
    if prev != clamped {
        crate::file_log(&format!(
            "[MysteryPickups] Slot config updated -> mode={clamped} (0=Off, 1=Races/Boss, 2=Races/Boss/Destruction)"
        ));
    }
    true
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

/// Helper: Instant Boost (`C_PerkManager::SpawnPerk` `perk_type = 0 [Nitrous], subtype = 1 [Forward Boost]`)
/// Fires a native forward Nitro Boost directly on `player_idx_0based` without touching held inventory slots!
pub fn apply_instant_boost_assist(player_idx_0based: i32) -> bool {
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
        init_params(&mut params, PerkType::Nitro as i32, 1, player_idx_0based);
        let spawn_perk: unsafe extern "thiscall" fn(usize, *mut SpawnPerkParams) -> usize =
            std::mem::transmute(base + RVA_FN_PERK_MANAGER_SPAWN_PERK);
        let handle = spawn_perk(perk_mgr, &mut params);
        crate::file_log(&format!(
            "[Assist:InstantBoost] SpawnPerk(0, 1, owner={player_idx_0based}) -> handle=0x{handle:X}"
        ));
        handle != 0
    }
}

/// Helper: Instant Shield (`C_PerkManager::SpawnPerk` `perk_type = 7 [Shield], subtype = 0`)
/// Spawns a native protective Shield dome directly around `player_idx_0based` without touching held inventory slots!
pub fn apply_instant_shield_assist(player_idx_0based: i32) -> bool {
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
        init_params(&mut params, PerkType::Shield as i32, 0, player_idx_0based);
        let spawn_perk: unsafe extern "thiscall" fn(usize, *mut SpawnPerkParams) -> usize =
            std::mem::transmute(base + RVA_FN_PERK_MANAGER_SPAWN_PERK);
        let handle = spawn_perk(perk_mgr, &mut params);
        crate::file_log(&format!(
            "[Assist:InstantShield] SpawnPerk(7, 0, owner={player_idx_0based}) -> handle=0x{handle:X}"
        ));
        handle != 0
    }
}

/// Helper: Instant Repair — heals `player_idx_0based` back to 100% Max HP without touching held inventory slots!
pub fn apply_instant_repair_assist(player_idx_0based: i32) -> bool {
    set_player_vehicle_idx(player_idx_0based);
    let Some((cur, max)) = get_vehicle_health(player_idx_0based) else {
        return false;
    };
    if cur <= 0 || max <= 0 {
        return false;
    }
    let ok = repair_vehicle_damage(player_idx_0based, max.max(100));
    crate::file_log(&format!(
        "[Assist:InstantRepair] Healed player veh {player_idx_0based} ({cur}/{max}) -> ok={ok}"
    ));
    ok
}

/// Helper: Random Power-up — grants `perk` into a free inventory slot on `player_idx_0based`.
/// Returns `false` if the vehicle isn't ready or all `max_slots` (`1..=3`) are currently occupied
/// (so Lua can hold the assist in queue until the player frees a slot!).
pub fn grant_bonus_powerup_to_slot(player_idx_0based: i32, perk: PerkType) -> bool {
    set_player_vehicle_idx(player_idx_0based);
    let Some(veh) = get_vehicle_ptr(player_idx_0based) else {
        return false;
    };
    let Some(inv_ptr) = get_perk_inv_for_vehicle(player_idx_0based) else {
        return false;
    };
    unsafe {
        let max_slots = MAX_PLAYER_SLOTS.load(Ordering::Relaxed).clamp(1, 3);
        sync_native_rules_slot_cap(inv_ptr, player_idx_0based, max_slots);
        // `veh + 0x0EB4` is `C_Vector<PerkSlot>::m_size` (`0..=3`), valid even before the first pickup allocates `+0x0EAC`!
        let occupied = (*((veh + VEH_OFFSET_SLOTS_LEN) as *const i32)).clamp(0, 3);
        if occupied >= max_slots {
            return false;
        }

        let orig_addr = ORIG_GIVE_PERK_TO_SLOT.load(Ordering::Relaxed);
        if orig_addr == 0 {
            return false;
        }
        let orig_fn: FnGivePerkToSlot = std::mem::transmute(orig_addr);

        let bit = 1u32 << (perk as u32);
        BONUS_GIFTED_PERK_MASK.fetch_or(bit, Ordering::Relaxed);
        ALLOW_BONUS_PERK_BYPASS.store(1, Ordering::Relaxed);

        let base = exe_base();
        let disable_ptr = (base + perk.disable_flag_rva()) as *mut u8;
        let saved_disable = ptr::read_volatile(disable_ptr);
        if saved_disable != 0 {
            ptr::write_volatile(disable_ptr, 0);
        }

        // Temporarily allow mixed perk types across slots (`rules + veh_idx * 0x540 + 0x2DC = 1`)
        // so `GivePerkToSlot` (`0x00470C50`) also succeeds in single-perk modes like Destruction!
        let rules_ptr = *((inv_ptr + 0x38) as *const usize);
        let mut mixed_flag_ptr: *mut u8 = ptr::null_mut();
        let mut saved_mixed_flag: u8 = 1;
        if rules_ptr != 0 && (0..20).contains(&player_idx_0based) {
            mixed_flag_ptr = (rules_ptr
                + (player_idx_0based as usize) * RULES_VEHICLE_STRIDE
                + 0x02DC) as *mut u8;
            saved_mixed_flag = ptr::read_volatile(mixed_flag_ptr);
            if saved_mixed_flag == 0 {
                ptr::write_volatile(mixed_flag_ptr, 1);
            }
        }

        let charges = if matches!(perk, PerkType::Bolt) { 3 } else { 1 };
        let ret = orig_fn(inv_ptr, perk as i32, 255, charges, 0, 0);

        ALLOW_BONUS_PERK_BYPASS.store(0, Ordering::Relaxed);
        if !mixed_flag_ptr.is_null() && saved_mixed_flag == 0 {
            ptr::write_volatile(mixed_flag_ptr, 0);
        }
        if saved_disable != 0 {
            ptr::write_volatile(disable_ptr, saved_disable);
        }

        let occupied_after = (*((veh + VEH_OFFSET_SLOTS_LEN) as *const i32)).clamp(0, 3);
        let ok = ret != 0 && occupied_after > occupied;
        crate::file_log(&format!(
            "[Assist:RandomPerk] Gifted {perk:?} (charges={charges}) into free slot on veh {player_idx_0based} ({occupied} -> {occupied_after}/{max_slots}, ret={ret}) -> ok={ok}"
        ));
        ok
    }
}

/// Uses the `C_SpVehicleScoringLogicComponent` pointer captured directly by `hooked_scoring_on_init`
/// (`RVA 0x00AF_494C` / `0x00AF_48BC`) on `player_idx_0based` and banks `+fan_amount` live in-race Fans
/// so the HUD Fan counter, `Fan Par`, `Fan Nitro`, `earn-fans` Boss Demands, and end-of-race Career
/// `AddToTotalFans` all receive the bonus seamlessly!
pub fn grant_in_race_fans(player_idx_0based: i32, fan_amount: i32) -> bool {
    if fan_amount <= 0 || !(0..MAX_TRACKED_VEHICLES as i32).contains(&player_idx_0based) {
        return false;
    }
    set_player_vehicle_idx(player_idx_0based);
    let Some(veh) = get_vehicle_ptr(player_idx_0based) else {
        return false;
    };
    let scoring_comp =
        VEHICLE_SCORING_COMP_PTRS[player_idx_0based as usize].load(Ordering::Relaxed);
    if scoring_comp == 0 {
        return false;
    }
    let base = exe_base();
    unsafe {
        // `+0x28` is `u8 veh_idx`, `+0x2C` is `C_VehicleManager*`, and `+0x30` is `C_VehicleStats*` (`veh + 0x0C8C`)!
        if *((scoring_comp + 0x28) as *const u8) as i32 != player_idx_0based {
            return false;
        }
        if *((scoring_comp + 0x30) as *const usize) != veh + 0x0C8C {
            return false;
        }
        if *((scoring_comp + 0x34) as *const u8) == 0 {
            return false;
        }

        // Compensate for difficulty fan multiplier (`*( (*(comp + 0x1238) + 0x88) as *const f32 )`)
        // so `BankPendingFans` (`0x00476E80`) grants the exact `fan_amount`!
        let mut mult = 1.0f32;
        let rules_cfg = *((scoring_comp + 0x1238) as *const usize);
        if rules_cfg != 0 {
            let m = *((rules_cfg + 0x88) as *const f32);
            if m.is_finite() && m > 0.05 {
                mult = m;
            }
        }
        let scaled = (((fan_amount as f32) / mult).round() as i32).max(1);

        let cur_pending = *((scoring_comp + 0x40) as *const i32);
        if cur_pending > 0 {
            // Player is mid-combo right now — add into active pending combo so we don't break a 5x combo!
            ptr::write_volatile((scoring_comp + 0x40) as *mut i32, cur_pending + scaled);
            crate::file_log(&format!(
                "[Assist:RaceFans] Added +{fan_amount} Fans (scaled={scaled}) to active combo on veh {player_idx_0based}"
            ));
        } else {
            let init_combo: unsafe extern "thiscall" fn(usize, i32, i32) =
                std::mem::transmute(base + RVA_FN_SCORING_INIT_COMBO);
            let bank_fans: unsafe extern "thiscall" fn(usize) =
                std::mem::transmute(base + RVA_FN_SCORING_BANK_PENDING_FANS);
            init_combo(scoring_comp, 0x1A, player_idx_0based);
            ptr::write_volatile((scoring_comp + 0x40) as *mut i32, scaled);
            // Force `+0x48 = 1` so `BankPendingFans` (`0x004787EB..0x00478944`) broadcasts UI message `0xA2193060`
            // and updates the top-right live HUD Fan counter & floating `+X` popup immediately!
            ptr::write_volatile((scoring_comp + 0x48) as *mut i32, 1);
            bank_fans(scoring_comp);
            ptr::write_volatile((scoring_comp + 0x40) as *mut i32, 0);
            let new_total = *((scoring_comp + 0x38) as *const i32);
            crate::file_log(&format!(
                "[Assist:RaceFans] Banked +{fan_amount} live in-race Fans on veh {player_idx_0based} (race total -> {new_total})"
            ));
        }
        true
    }
}

/// Directly adds `fan_amount` to Career `sp_state[+0x08..+0x0C]` (`i64 total_fans`) when received outside a race
/// (note: vanilla `SinglePlayer.AddToTotalFans()` takes 0 Lua args and only reads a race vehicle's score!).
pub fn grant_career_total_fans(fan_amount: i32) -> bool {
    if fan_amount <= 0 {
        return false;
    }
    let Some(sp_state) = get_sp_state_ptr() else {
        return false;
    };
    unsafe {
        let cur_fans = ptr::read_volatile((sp_state + 0x08) as *const i64);
        let new_fans = cur_fans.saturating_add(fan_amount as i64);
        ptr::write_volatile((sp_state + 0x08) as *mut i64, new_fans);
    }
    let new_rank = sync_player_rank_from_fans();
    crate::file_log(&format!(
        "[Assist:CareerFans] Granted +{fan_amount} Fans to Career profile (rank -> {new_rank})"
    ));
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

/// Marks Career tutorial and mode/fan demonstration videos (`0x0001_83FF` in `[profile + 0x20AC]`:
/// `glossy_intro`, `tutorial_1..2`, `race/destruction/checkpoint/fan/one_on_one/power_ups`, `fan_par/run/demand`)
/// as already seen in the active player profile, leaving `end_of_game` (`0x6000`) and `tier/boss` (`0x1C00`) intact.
pub fn mark_tutorial_videos_played() -> bool {
    const RVA_ACTIVE_PROFILE_IDX: usize = 0x00CE_6B04; // VA 0x010E6B04 (`0..6`, `-1` if none)
    const RVA_PROFILE_MANAGER: usize = 0x00E1_34D8; // VA 0x012134D8 (`+0x10 + idx * 0x2100`)
    const TUTORIAL_DEMO_VIDEO_MASK: u32 = 0x0001_83FF;

    let base = exe_base();
    if base == 0 {
        return false;
    }
    unsafe {
        let idx = ptr::read_volatile((base + RVA_ACTIVE_PROFILE_IDX) as *const i32);
        if !(0..7).contains(&idx) {
            return false;
        }
        let profile_ptr = base + RVA_PROFILE_MANAGER + 0x10 + (idx as usize) * 0x2100;
        let mask_ptr = (profile_ptr + 0x20AC) as *mut u32;
        let cur = ptr::read_volatile(mask_ptr);
        if (cur & TUTORIAL_DEMO_VIDEO_MASK) != TUTORIAL_DEMO_VIDEO_MASK {
            ptr::write_volatile(mask_ptr, cur | TUTORIAL_DEMO_VIDEO_MASK);
        }
        true
    }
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

fn boss_id_for_ability_index(ability_id: i32) -> Option<i32> {
    match ability_id {
        24 => Some(-362_904_133),   // Natalya — Quadshock
        25 => Some(-1_784_842_337), // Shannon — Overbolt
        26 => Some(972_907_186),    // Khan — Titanium Shield
        27 => Some(360_007_595),    // Rhymer — Fan Nitro
        28 => Some(1_040_817_986),  // Carver — Armor Plating
        29 => Some(693_863_365),    // Talon — Nitro Rift
        30 => Some(-2_144_579_651), // Ayumi & Harumi — Super Shunt
        31 => Some(-152_647_840),   // Drayke — Scatter Shot
        _ => None,
    }
}

unsafe fn resolve_sp_mod_hash_id(ability_or_mod_id: i32) -> Option<i32> {
    let want_boss_id = boss_id_for_ability_index(ability_or_mod_id)?;
    let base = exe_base();
    if base == 0 {
        return None;
    }
    let mgr_ptr = *((base + RVA_SP_MOD_DEFS_CONTAINER_PTR) as *const usize);
    if mgr_ptr == 0 {
        return None;
    }
    let mods_arr = *((mgr_ptr + 0x10) as *const usize);
    let mods_cnt = *((mgr_ptr + 0x14) as *const i32);
    if mods_arr == 0 || mods_cnt <= 0 {
        return None;
    }
    for i in 0..(mods_cnt.min(64) as usize) {
        let entry = mods_arr + i * 0x0C;
        let entry_boss_id = *((entry + 0x08) as *const i32);
        if entry_boss_id == want_boss_id {
            return Some(*(entry as *const i32));
        }
    }
    None
}

pub fn set_mod_unlocked(mod_id: i32, unlocked: bool) -> bool {
    unsafe {
        if let Some(real_hash_id) = resolve_sp_mod_hash_id(mod_id) {
            // Clean up any legacy dummy record keyed by small ability index (24..31)
            let _ = set_u8_unlock_state_012(RVA_FN_SP_FIND_MOD_RECORD, mod_id, false);
            return set_u8_unlock_state_012(RVA_FN_SP_FIND_MOD_RECORD, real_hash_id, unlocked);
        }
        set_u8_unlock_state_012(RVA_FN_SP_FIND_MOD_RECORD, mod_id, unlocked)
    }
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
        let mut is_shuffled_active = false;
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
                is_shuffled_active = true;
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

        EVENTS_ARE_SHUFFLED.store(if is_shuffled_active && cursor == 54 { 1 } else { 0 }, Ordering::Relaxed);
        crate::file_log(&format!(
            "[EventShuffle] Applied Career event layout ({cursor} non-boss slots, shuffled={is_shuffled_active})"
        ));
        cursor == 54
    }
}

pub fn set_game_language_spanish(is_spanish: bool) {
    IS_SPANISH_LANG.store(if is_spanish { 1 } else { 0 }, Ordering::Relaxed);
}

unsafe fn get_tier_defs_array(base: usize) -> Option<usize> {
    if base == 0 {
        return None;
    }
    let mgr_ptr = *((base + RVA_SP_TIER_DEFS_CONTAINER_PTR) as *const usize);
    if mgr_ptr == 0 {
        return None;
    }
    let tiers_vec_ptr = *(mgr_ptr as *const usize);
    if tiers_vec_ptr == 0 {
        return None;
    }
    let tiers_arr = *(tiers_vec_ptr as *const usize);
    let tier_count = *((tiers_vec_ptr + 0x04) as *const i32);
    if tiers_arr == 0 || tier_count < 9 {
        return None;
    }
    Some(tiers_arr)
}

unsafe fn resolve_active_race_sp_event_def(base: usize, sp_state: usize) -> Option<usize> {
    if base == 0 || sp_state == 0 {
        return None;
    }
    let race_cfg = *((base + RVA_RACE_CFG_SINGLETON_PTR) as *const usize);
    if race_cfg == 0 {
        return None;
    }
    let gd_ev_id = *((race_cfg + 0x88) as *const i32);
    let find_ev: unsafe extern "C" fn(usize, i32) -> usize =
        std::mem::transmute(base + RVA_FN_FIND_SP_EVENT_DEF);
    let ev_def = find_ev(sp_state, gd_ev_id);
    if ev_def == 0 {
        None
    } else {
        Some(ev_def)
    }
}

unsafe fn is_tier_unlocked_raw(base: usize, sp_state: usize, tier_idx: usize) -> bool {
    if tier_idx >= VANILLA_TIER_IDS.len() {
        return false;
    }
    let finder: unsafe extern "C" fn(usize, i32) -> usize =
        std::mem::transmute(base + RVA_FN_SP_FIND_TIER_RECORD);
    let rec = finder(sp_state, VANILLA_TIER_IDS[tier_idx]);
    rec != 0 && ptr::read_volatile((rec + 0x04) as *const u8) != 0
}

/// Cross-Tier Boss Demand progress dispatcher (`0x00BCE850`):
/// Vanilla `Blur.exe` only evaluates Boss Demands belonging to `cur_ev_def->parent_tier_ptr` (`+0x08`).
/// In `apBlur`, ALL generic Boss Demands (`target_ev_def == 0`) can be progressed in ANY Series once
/// that Boss's Series is unlocked, and shuffled event-specific Boss Demands (`target_ev_def == cur_ev_def`)
/// are credited across Series as well!
unsafe extern "thiscall" fn hooked_record_demand_progress(
    this_tracker: usize,
    demand_type: i32,
    val_bits: u32,
    is_max_mode: i32,
) -> usize {
    let orig_addr = ORIG_RECORD_DEMAND_PROGRESS.load(Ordering::Relaxed);
    if orig_addr == 0 {
        return 0;
    }
    let orig_fn: FnRecordDemandProgress = std::mem::transmute(orig_addr);

    let filter = CROSS_TIER_FILTER_TYPE.load(Ordering::Relaxed);
    if filter >= 0 {
        if demand_type != filter {
            return 0;
        }
        return orig_fn(this_tracker, demand_type, val_bits, is_max_mode);
    }

    let primary_ret = orig_fn(this_tracker, demand_type, val_bits, is_max_mode);

    if IN_CROSS_TIER_DISPATCH
        .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return primary_ret;
    }

    let base = exe_base();
    if let (Some(sp_state), Some(tiers_arr)) = (get_sp_state_ptr(), get_tier_defs_array(base)) {
        if let Some(cur_ev_def) = resolve_active_race_sp_event_def(base, sp_state) {
            let saved_parent_tier = ptr::read_volatile((cur_ev_def + 0x08) as *const usize);

            for t_idx in 0..9usize {
                let cand_tier = *((tiers_arr + t_idx * 4) as *const usize);
                if cand_tier == 0 || cand_tier == saved_parent_tier {
                    continue;
                }
                if !is_tier_unlocked_raw(base, sp_state, t_idx) {
                    continue;
                }
                let boss_def = *((cand_tier + 0x14) as *const usize);
                if boss_def == 0 {
                    continue;
                }
                let demands_arr = *((boss_def + 0x1C) as *const usize);
                let demands_cnt = *((boss_def + 0x20) as *const i32);
                if demands_arr == 0 || demands_cnt <= 0 {
                    continue;
                }

                let mut should_credit_tier = false;
                for d_idx in 0..(demands_cnt.min(8) as usize) {
                    let dem = *((demands_arr + d_idx * 4) as *const usize);
                    if dem == 0 || *((dem + 0x04) as *const i32) != demand_type {
                        continue;
                    }
                    let target_ev = *(dem as *const usize);
                    if target_ev == 0 || target_ev == cur_ev_def {
                        should_credit_tier = true;
                        break;
                    }
                }

                if should_credit_tier {
                    ptr::write_volatile((cur_ev_def + 0x08) as *mut usize, cand_tier);
                    let _ = orig_fn(this_tracker, demand_type, val_bits, is_max_mode);
                    ptr::write_volatile((cur_ev_def + 0x08) as *mut usize, saved_parent_tier);
                }
            }
        }
    }

    IN_CROSS_TIER_DISPATCH.store(0, Ordering::Release);
    primary_ret
}

/// Finish-line Boss Demand trigger hook (`0x00BCF2E0`):
/// Dispatches finish-line demands that `0x00BCF3B5..0x00BCF495` pre-filters by `cur_ev_def->parent_tier_ptr`:
/// 1) Shannon's generic `finish-in-different-car` (`0x02`) across ANY Series.
/// 2) Carver's event-specific `finish-in-nats-bmw` (`0x1F`) when its target event was shuffled into another Series.
unsafe extern "thiscall" fn hooked_on_demand_trigger(
    this_tracker: usize,
    arg1: usize,
    arg2: usize,
) {
    let orig_addr = ORIG_ON_DEMAND_TRIGGER.load(Ordering::Relaxed);
    if orig_addr == 0 {
        return;
    }
    let orig_fn: FnOnDemandTrigger = std::mem::transmute(orig_addr);
    orig_fn(this_tracker, arg1, arg2);

    let base = exe_base();
    if let (Some(sp_state), Some(tiers_arr)) = (get_sp_state_ptr(), get_tier_defs_array(base)) {
        if let Some(cur_ev_def) = resolve_active_race_sp_event_def(base, sp_state) {
            let saved_parent_tier = ptr::read_volatile((cur_ev_def + 0x08) as *const usize);

            // 1) Shannon (`t_idx = 0`): `finish-in-different-car` (`0x02`) from ANY Series
            let shannon_tier = *(tiers_arr as *const usize);
            if shannon_tier != 0
                && shannon_tier != saved_parent_tier
                && is_tier_unlocked_raw(base, sp_state, 0)
            {
                CROSS_TIER_FILTER_TYPE.store(DEMAND_TYPE_FINISH_IN_DIFFERENT_CAR, Ordering::SeqCst);
                ptr::write_volatile((cur_ev_def + 0x08) as *mut usize, shannon_tier);
                orig_fn(this_tracker, arg1, arg2);
                ptr::write_volatile((cur_ev_def + 0x08) as *mut usize, saved_parent_tier);
                CROSS_TIER_FILTER_TYPE.store(-1, Ordering::SeqCst);
            }

            // 2) Carver (`t_idx = 7`): `finish-in-nats-bmw` (`0x1F`) when shuffled into another Series
            let carver_tier = *((tiers_arr + 7 * 4) as *const usize);
            if EVENTS_ARE_SHUFFLED.load(Ordering::Relaxed) != 0
                && carver_tier != 0
                && carver_tier != saved_parent_tier
                && is_tier_unlocked_raw(base, sp_state, 7)
            {
                let boss_def = *((carver_tier + 0x14) as *const usize);
                if boss_def != 0 {
                    let demands_arr = *((boss_def + 0x1C) as *const usize);
                    let demands_cnt = *((boss_def + 0x20) as *const i32);
                    let mut matches_carver_event = false;
                    if demands_arr != 0 && demands_cnt > 0 {
                        for d_idx in 0..(demands_cnt.min(8) as usize) {
                            let dem = *((demands_arr + d_idx * 4) as *const usize);
                            if dem != 0
                                && *((dem + 0x04) as *const i32) == DEMAND_TYPE_FINISH_IN_NATS_BMW
                                && *(dem as *const usize) == cur_ev_def
                            {
                                matches_carver_event = true;
                                break;
                            }
                        }
                    }
                    if matches_carver_event {
                        CROSS_TIER_FILTER_TYPE.store(DEMAND_TYPE_FINISH_IN_NATS_BMW, Ordering::SeqCst);
                        ptr::write_volatile((cur_ev_def + 0x08) as *mut usize, carver_tier);
                        orig_fn(this_tracker, arg1, arg2);
                        ptr::write_volatile((cur_ev_def + 0x08) as *mut usize, saved_parent_tier);
                        CROSS_TIER_FILTER_TYPE.store(-1, Ordering::SeqCst);
                    }
                }
            }
        }
    }
}

/// Replaces vanilla `0x00BCE610` (normally only called inside `SinglePlayer.ProcessUnlocks`, which `apBlur`
/// suppresses) and computes all aggregate save-record Boss Demands (`finish-events`, `complete-fan-runs`,
/// `complete-fan-pars`, `get-lights`, `win-all-events`) across ALL 54 non-boss Career events in any Series,
/// plus event-specific save-record demands (`get-all-lights`, `complete-fan-run`)!
pub fn sync_aggregate_boss_demands() -> bool {
    let base = exe_base();
    let Some(sp_state) = get_sp_state_ptr() else {
        return false;
    };
    unsafe {
        let Some(tiers_arr) = get_tier_defs_array(base) else {
            return false;
        };

        let find_ev_rec: unsafe extern "C" fn(usize, i32) -> usize =
            std::mem::transmute(base + RVA_FN_SP_FIND_EVENT_RECORD);
        let get_ev_lights: unsafe extern "C" fn(usize, usize) -> i32 =
            std::mem::transmute(base + RVA_FN_SP_GET_EVENT_LIGHTS);
        let is_fp_done: unsafe extern "C" fn(usize, usize) -> u8 =
            std::mem::transmute(base + RVA_FN_SP_IS_FAN_PAR_COMPLETE);
        let is_fr_done: unsafe extern "C" fn(usize, usize) -> u8 =
            std::mem::transmute(base + RVA_FN_SP_IS_FAN_RUN_COMPLETE);
        let set_dem_int: unsafe extern "C" fn(usize, usize, i32) =
            std::mem::transmute(base + RVA_FN_SP_SET_DEMAND_PROGRESS_INT);

        let mut global_passed_events: i32 = 0;
        let mut global_won_events: i32 = 0;
        let mut global_fan_runs: i32 = 0;
        let mut global_fan_pars: i32 = 0;
        let mut global_lights: i32 = 0;

        for t_idx in 0..9usize {
            let tier_def = *((tiers_arr + t_idx * 4) as *const usize);
            if tier_def == 0 {
                continue;
            }
            let ev_arr = *((tier_def + 0x0C) as *const usize);
            let ev_cnt = *((tier_def + 0x10) as *const i32);
            if ev_arr == 0 || ev_cnt <= 0 {
                continue;
            }
            for s_idx in 0..(ev_cnt as usize) {
                let ev_def = *((ev_arr + s_idx * 4) as *const usize);
                if ev_def == 0 {
                    continue;
                }
                let kind = *(ev_def as *const i32);
                if kind == 4 {
                    continue;
                }
                let sp_ev_id = *((ev_def + 0x0C) as *const i32);
                let rec = find_ev_rec(sp_state, sp_ev_id);
                if rec != 0 {
                    let medal = ptr::read_volatile((rec + 0x15) as *const u8);
                    if (1..=3).contains(&medal) {
                        global_passed_events += 1;
                    }
                    if medal == 3 {
                        global_won_events += 1;
                    }
                }
                if is_fr_done(sp_state, ev_def) != 0 {
                    global_fan_runs += 1;
                }
                if is_fp_done(sp_state, ev_def) != 0 {
                    global_fan_pars += 1;
                }
                global_lights += get_ev_lights(sp_state, ev_def).max(0);
            }
        }

        for t_idx in 0..9usize {
            if !is_tier_unlocked_raw(base, sp_state, t_idx) {
                continue;
            }
            let tier_def = *((tiers_arr + t_idx * 4) as *const usize);
            if tier_def == 0 {
                continue;
            }
            let boss_def = *((tier_def + 0x14) as *const usize);
            if boss_def == 0 {
                continue;
            }
            let demands_arr = *((boss_def + 0x1C) as *const usize);
            let demands_cnt = *((boss_def + 0x20) as *const i32);
            if demands_arr == 0 || demands_cnt <= 0 {
                continue;
            }

            for d_idx in 0..(demands_cnt.min(8) as usize) {
                let dem = *((demands_arr + d_idx * 4) as *const usize);
                if dem == 0 {
                    continue;
                }
                let target_ev = *(dem as *const usize);
                let dtype = *((dem + 0x04) as *const i32);
                match dtype {
                    DEMAND_TYPE_FINISH_EVENTS => {
                        set_dem_int(sp_state, dem, global_passed_events);
                    }
                    DEMAND_TYPE_COMPLETE_FAN_RUNS => {
                        set_dem_int(sp_state, dem, global_fan_runs);
                    }
                    DEMAND_TYPE_COMPLETE_FAN_PARS => {
                        set_dem_int(sp_state, dem, global_fan_pars);
                    }
                    DEMAND_TYPE_GET_TOTAL_LIGHTS => {
                        set_dem_int(sp_state, dem, global_lights);
                    }
                    DEMAND_TYPE_WIN_ALL_EVENTS => {
                        set_dem_int(sp_state, dem, global_won_events);
                    }
                    DEMAND_TYPE_GET_EVENT_LIGHTS if target_ev != 0 => {
                        let ev_lights = get_ev_lights(sp_state, target_ev).max(0);
                        set_dem_int(sp_state, dem, ev_lights);
                    }
                    DEMAND_TYPE_COMPLETE_SINGLE_FAN_RUN if target_ev != 0 => {
                        if is_fr_done(sp_state, target_ev) != 0 {
                            set_dem_int(sp_state, dem, 1);
                        }
                    }
                    _ => {}
                }
            }
        }
        true
    }
}

fn player_name_store() -> &'static Mutex<Vec<u16>> {
    OVERRIDE_PLAYER_NAME.get_or_init(|| Mutex::new(Vec::new()))
}

fn textbox_scale_store() -> &'static Mutex<Vec<(usize, f32)>> {
    TEXTBOX_BASE_SCALES.get_or_init(|| Mutex::new(Vec::new()))
}

/// Non-destructively overrides Blur's displayed player profile name (`PROFILE_PAD_NAME` / `PROFILE_PAD0_NAME`)
/// across all UI screens, status bars, race standings, and HUD without modifying Windows savegame filenames!
unsafe extern "thiscall" fn hooked_profile_string_resolve(
    this_ptr: usize,
    suffix_ptr: *const u8,
) -> *const u16 {
    let orig_addr = ORIG_PROFILE_STRING_RESOLVE.load(Ordering::Relaxed);
    if orig_addr == 0 {
        return ptr::null();
    }
    let orig_fn: FnProfileStringResolve = std::mem::transmute(orig_addr);
    let orig_ret = orig_fn(this_ptr, suffix_ptr);

    if this_ptr == 0 || suffix_ptr.is_null() {
        return orig_ret;
    }

    let mut len = 0usize;
    while len < 24 {
        if *suffix_ptr.add(len) == 0 {
            break;
        }
        len += 1;
    }
    let suffix = std::slice::from_raw_parts(suffix_ptr, len);

    let base = exe_base();
    let primary_pad = if base != 0 {
        *((base + RVA_PRIMARY_PAD_INDEX) as *const i32)
    } else {
        0
    };
    let is_primary_pad_name = if suffix == b"PAD_NAME" {
        true
    } else if (0..=3).contains(&primary_pad) {
        let expected = [
            b'P',
            b'A',
            b'D',
            b'0' + (primary_pad as u8),
            b'_',
            b'N',
            b'A',
            b'M',
            b'E',
        ];
        suffix == expected
    } else {
        false
    };

    if is_primary_pad_name {
        if let Ok(guard) = player_name_store().lock() {
            if guard.len() > 1 {
                // `C_ProfileStringHandler` embeds a 512-wchar (`0x400`-byte) UTF-16LE buffer at `this_ptr + 0x28`.
                let out_buf = (this_ptr + 0x28) as *mut u16;
                let copy_cnt = guard.len().min(256);
                ptr::copy_nonoverlapping(guard.as_ptr(), out_buf, copy_cnt);
                *out_buf.add(copy_cnt - 1) = 0;
                return out_buf as *const u16;
            }
        }
    }

    orig_ret
}

pub fn set_player_display_name(name: &str) -> bool {
    let trimmed = name.trim();
    if let Ok(mut guard) = player_name_store().lock() {
        if trimmed.is_empty() {
            guard.clear();
            return true;
        }
        let mut encoded: Vec<u16> = trimmed.encode_utf16().take(96).collect();
        encoded.push(0);
        if *guard != encoded {
            *guard = encoded;
            crate::file_log(&format!(
                "[Profile] Overriding in-game player display name -> '{trimmed}'"
            ));
        }
        return true;
    }
    false
}

fn parse_tier_bd_title_indices(raw: &[u8]) -> Option<(usize, usize)> {
    let rest = raw.strip_prefix(b"TIER_")?;
    let mut i = 0usize;
    let mut t_idx = 0usize;
    let mut t_digits = 0usize;
    while i < rest.len() && rest[i].is_ascii_digit() {
        t_idx = t_idx.saturating_mul(10) + (rest[i] - b'0') as usize;
        i += 1;
        t_digits += 1;
    }
    if t_digits == 0 || t_idx >= 9 {
        return None;
    }
    let after_t = &rest[i..];
    let after_bd = after_t.strip_prefix(b"BD")?;
    let mut j = 0usize;
    let mut d_idx = 0usize;
    let mut d_digits = 0usize;
    while j < after_bd.len() && after_bd[j].is_ascii_digit() {
        d_idx = d_idx.saturating_mul(10) + (after_bd[j] - b'0') as usize;
        j += 1;
        d_digits += 1;
    }
    if d_digits == 0 || d_idx >= 8 || &after_bd[j..] != b"_TITLE" {
        return None;
    }
    Some((t_idx, d_idx))
}

unsafe fn compute_shuffled_boss_demand_tag(t_idx: usize, d_idx: usize) -> Option<String> {
    let base = exe_base();
    let tiers_arr = get_tier_defs_array(base)?;
    let cur_tier = *((tiers_arr + t_idx * 4) as *const usize);
    if cur_tier == 0 {
        return None;
    }
    let boss_def = *((cur_tier + 0x14) as *const usize);
    if boss_def == 0 {
        return None;
    }
    let demands_arr = *((boss_def + 0x1C) as *const usize);
    let demands_cnt = *((boss_def + 0x20) as *const i32);
    if demands_arr == 0 || (d_idx as i32) >= demands_cnt {
        return None;
    }
    let dem = *((demands_arr + d_idx * 4) as *const usize);
    if dem == 0 {
        return None;
    }

    let es = IS_SPANISH_LANG.load(Ordering::Relaxed) != 0;
    let target_ev = *(dem as *const usize);
    if target_ev != 0 {
        let dest_tier_ptr = *((target_ev + 0x08) as *const usize);
        for cand_idx in 0..9usize {
            if *((tiers_arr + cand_idx * 4) as *const usize) == dest_tier_ptr {
                let s_num = cand_idx + 1;
                return Some(if es {
                    format!(" [Serie {s_num}]")
                } else {
                    format!(" [Series {s_num}]")
                });
            }
        }
    }
    None
}

/// Overrides Blur's top-right SinglePlayer status bar Lights indicator (`SPL_SG_STARS_AND_MAX`,
/// `SPL_SG_STARS`, `SPL_SG_MAX_STARS`) to display `<AP_Lights>/<lights_for_showdown>` in real time,
/// and appends `[Serie X]` / `[Series X]` to shuffled event-specific Boss Demand descriptions!
unsafe extern "thiscall" fn hooked_sp_string_resolve(
    this_ptr: usize,
    suffix_ptr: *const u8,
) -> *const u16 {
    let orig_addr = ORIG_SP_STRING_RESOLVE.load(Ordering::Relaxed);
    if orig_addr == 0 {
        return ptr::null();
    }
    let orig_fn: FnProfileStringResolve = std::mem::transmute(orig_addr);
    let orig_ret = orig_fn(this_ptr, suffix_ptr);

    if this_ptr == 0 || suffix_ptr.is_null() {
        return orig_ret;
    }

    let mut len = 0usize;
    while len < 48 {
        if *suffix_ptr.add(len) == 0 {
            break;
        }
        len += 1;
    }
    let suffix = std::slice::from_raw_parts(suffix_ptr, len);
    // `C_SpStringHandler::Resolve` (`0x00C41EF6`) strips `"SG_"` (`0x00EEC67C`, e.g. `"SPL_SG_STARS_AND_MAX"`)!
    let key = suffix
        .strip_prefix(b"SG_")
        .or_else(|| suffix.strip_prefix(b"SP_"))
        .unwrap_or(suffix);

    if AP_LIGHTS_DISPLAY_ACTIVE.load(Ordering::Relaxed) != 0 {
        let cur = AP_LIGHTS_CURRENT.load(Ordering::Relaxed).max(0);
        let goal = AP_LIGHTS_GOAL.load(Ordering::Relaxed).max(1);

        let replacement = if key == b"STARS_AND_MAX" {
            Some(format!("{cur}/{goal}"))
        } else if key == b"STARS" {
            Some(format!("{cur}"))
        } else if key == b"MAX_STARS" {
            Some(format!("{goal}"))
        } else {
            None
        };

        if let Some(txt) = replacement {
            let out_buf = (this_ptr + 0x28) as *mut u16;
            let mut idx = 0usize;
            for ch in txt.encode_utf16().take(64) {
                *out_buf.add(idx) = ch;
                idx += 1;
            }
            *out_buf.add(idx) = 0;
            return out_buf as *const u16;
        }
    }

    if EVENTS_ARE_SHUFFLED.load(Ordering::Relaxed) != 0 && !orig_ret.is_null() {
        if let Some((t_idx, d_idx)) =
            parse_tier_bd_title_indices(suffix).or_else(|| parse_tier_bd_title_indices(key))
        {
            if let Some(tag) = compute_shuffled_boss_demand_tag(t_idx, d_idx) {
                let mut tmp = [0u16; 256];
                let mut orig_len = 0usize;
                while orig_len < 220 {
                    let ch = ptr::read_volatile(orig_ret.add(orig_len));
                    if ch == 0 {
                        break;
                    }
                    tmp[orig_len] = ch;
                    orig_len += 1;
                }
                if orig_len > 0 {
                    let mut total = orig_len;
                    for ch in tag.encode_utf16() {
                        if total >= 255 {
                            break;
                        }
                        tmp[total] = ch;
                        total += 1;
                    }
                    tmp[total] = 0;
                    let out_buf = (this_ptr + 0x28) as *mut u16;
                    ptr::copy_nonoverlapping(tmp.as_ptr(), out_buf, total + 1);
                    return out_buf as *const u16;
                }
            }
        }
    }

    orig_ret
}

pub fn set_ap_lights_display(active: bool, current_lights: i32, goal_lights: i32) {
    AP_LIGHTS_CURRENT.store(current_lights.max(0), Ordering::Relaxed);
    AP_LIGHTS_GOAL.store(goal_lights.max(1), Ordering::Relaxed);
    AP_LIGHTS_DISPLAY_ACTIVE.store(if active { 1 } else { 0 }, Ordering::Relaxed);
}

unsafe fn resolve_textbox_ptr(gadget_id: i32) -> Option<usize> {
    if gadget_id <= 0 {
        return None;
    }
    let base = exe_base();
    if base == 0 {
        return None;
    }
    let find_fn: unsafe extern "thiscall" fn(usize, i32) -> usize =
        std::mem::transmute(base + RVA_FN_FIND_UI_GADGET_BY_ID);
    let ptr = find_fn(base + RVA_UI_GADGET_MGR_SINGLETON, gadget_id);
    if ptr == 0 {
        return None;
    }
    let vtable = *(ptr as *const usize);
    if vtable == 0 {
        return None;
    }
    let get_type: unsafe extern "thiscall" fn(usize) -> i32 =
        std::mem::transmute(*((vtable + 0x0C) as *const usize));
    if get_type(ptr) != UITEXTBOX_TYPE_ID {
        return None;
    }
    Some(ptr)
}

unsafe fn auto_fit_textbox_font_scale(textbox_ptr: usize, reset_base: bool) {
    let scale_ptr = (textbox_ptr + UITEXTBOX_OFFSET_FONT_SCALE) as *mut f32;
    let cur_scale = ptr::read_volatile(scale_ptr);
    if !cur_scale.is_finite() || cur_scale <= 0.01 {
        return;
    }

    let mut base_scale = cur_scale;
    if let Ok(mut guard) = textbox_scale_store().lock() {
        if let Some(entry) = guard.iter_mut().find(|(p, _)| *p == textbox_ptr) {
            if reset_base && cur_scale > entry.1 {
                entry.1 = cur_scale;
            }
            base_scale = entry.1;
        } else {
            if guard.len() >= 16 {
                guard.remove(0);
            }
            guard.push((textbox_ptr, cur_scale));
        }
    }

    // Vanilla `NetLogin` username box comfortably fits ~18 characters at full scale.
    // Smoothly shrink horizontal/overall font scale when typing longer `Slot@host:port` strings!
    let len = ptr::read_volatile((textbox_ptr + UITEXTBOX_OFFSET_TEXT_LEN) as *const u16) as usize;
    let factor = if len <= 18 {
        1.0f32
    } else {
        (18.0f32 / (len as f32)).clamp(0.38, 1.0)
    };
    ptr::write_volatile(scale_ptr, base_scale * factor);
}

/// Reads the full UTF-16LE string (up to 255 chars, bypassing Demonware's 32-char truncation)
/// directly from `C_UiTextBox` (`+0x4B8`), while raising its limit to 255 and auto-fitting font scale!
pub fn get_textbox_text(gadget_id: i32) -> Option<String> {
    unsafe {
        let ptr = resolve_textbox_ptr(gadget_id)?;
        let base = exe_base();
        let set_limit: unsafe extern "thiscall" fn(usize, i32) =
            std::mem::transmute(base + RVA_FN_UITEXTBOX_SET_LIMIT);
        set_limit(ptr, 255);
        auto_fit_textbox_font_scale(ptr, false);

        let buf_ptr = (ptr + UITEXTBOX_OFFSET_TEXT_BUF) as *const u16;
        let mut len = 0usize;
        while len < 255 {
            if ptr::read_volatile(buf_ptr.add(len)) == 0 {
                break;
            }
            len += 1;
        }
        let slice = std::slice::from_raw_parts(buf_ptr, len);
        Some(String::from_utf16_lossy(slice))
    }
}

/// Raises a `C_UiTextBox`'s max character limit (up to 255), writes `text` as UTF-16LE via
/// `C_UiTextBox::SetText` (`0x007845F0`), and auto-fits the font scale so long `Slot@host:port` strings fit!
pub fn set_textbox_text(gadget_id: i32, text: &str, max_limit: i32) -> bool {
    unsafe {
        let Some(ptr) = resolve_textbox_ptr(gadget_id) else {
            return false;
        };
        let base = exe_base();
        let limit = max_limit.clamp(1, 255);
        let set_limit: unsafe extern "thiscall" fn(usize, i32) =
            std::mem::transmute(base + RVA_FN_UITEXTBOX_SET_LIMIT);
        set_limit(ptr, limit);

        // Capture original base scale before setting long text
        auto_fit_textbox_font_scale(ptr, true);

        let mut utf16: Vec<u16> = text.encode_utf16().take(limit as usize).collect();
        utf16.push(0);
        let set_text: unsafe extern "thiscall" fn(usize, *const u16) =
            std::mem::transmute(base + RVA_FN_UITEXTBOX_SET_TEXT);
        set_text(ptr, utf16.as_ptr());

        auto_fit_textbox_font_scale(ptr, false);
        true
    }
}

static AP_UI_TEXTURES_READY: AtomicU32 = AtomicU32::new(0);

const EMBEDDED_AP_ICON_FULLCOLOR: &[u8] = include_bytes!("../../../graphics/apIcon_fullcolor.png");
const EMBEDDED_AP_ICON_CYAN: &[u8] = include_bytes!("../../../graphics/apIcon_cyan.png");
const EMBEDDED_AP_ICON_GRAY: &[u8] = include_bytes!("../../../graphics/apIcon_gray.png");

#[repr(C)]
struct D3dLockedRect {
    pitch: i32,
    p_bits: *mut u8,
}

fn paeth_predictor(a: u8, b: u8, c: u8) -> u8 {
    let a = a as i32;
    let b = b as i32;
    let c = c as i32;
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

/// Minimal pure-Rust 8-bit RGB/RGBA non-interlaced PNG decoder backed by `flate2`.
/// Returns `(width, height, rgba_bytes)` with `width * height * 4` RGBA pixels.
fn decode_png_rgba(png_bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    use flate2::read::ZlibDecoder;
    use std::io::Read;

    const PNG_SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
    if png_bytes.len() < 33 || png_bytes[..8] != PNG_SIG {
        return None;
    }

    let mut pos = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut channels = 0usize;
    let mut idat = Vec::new();

    while pos + 12 <= png_bytes.len() {
        let len = u32::from_be_bytes(png_bytes[pos..pos + 4].try_into().ok()?) as usize;
        let ctype = &png_bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        let data_end = data_start.checked_add(len)?;
        if data_end + 4 > png_bytes.len() {
            return None;
        }
        let chunk = &png_bytes[data_start..data_end];
        match ctype {
            b"IHDR" => {
                if chunk.len() < 13 {
                    return None;
                }
                width = u32::from_be_bytes(chunk[0..4].try_into().ok()?);
                height = u32::from_be_bytes(chunk[4..8].try_into().ok()?);
                let bit_depth = chunk[8];
                let color_type = chunk[9];
                let interlace = chunk[12];
                if bit_depth != 8 || interlace != 0 || width == 0 || height == 0 || width > 2048 || height > 2048 {
                    return None;
                }
                channels = match color_type {
                    6 => 4,
                    2 => 3,
                    _ => return None,
                };
            }
            b"IDAT" => idat.extend_from_slice(chunk),
            b"IEND" => break,
            _ => {}
        }
        pos = data_end + 4;
    }

    if width == 0 || height == 0 || channels == 0 || idat.is_empty() {
        return None;
    }

    let stride = (width as usize) * channels;
    let expected_raw = (height as usize) * (1 + stride);
    let mut raw = Vec::with_capacity(expected_raw);
    ZlibDecoder::new(&idat[..]).read_to_end(&mut raw).ok()?;
    if raw.len() < expected_raw {
        return None;
    }

    let mut unfilt = vec![0u8; (height as usize) * stride];
    for y in 0..(height as usize) {
        let ftype = raw[y * (1 + stride)];
        let src = &raw[y * (1 + stride) + 1..(y + 1) * (1 + stride)];
        let (prev_rows, cur_rows) = unfilt.split_at_mut(y * stride);
        let cur = &mut cur_rows[..stride];
        let prev = if y > 0 {
            Some(&prev_rows[(y - 1) * stride..y * stride])
        } else {
            None
        };

        for i in 0..stride {
            let left = if i >= channels { cur[i - channels] } else { 0 };
            let up = prev.map_or(0, |p| p[i]);
            let up_left = if i >= channels {
                prev.map_or(0, |p| p[i - channels])
            } else {
                0
            };
            cur[i] = match ftype {
                0 => src[i],
                1 => src[i].wrapping_add(left),
                2 => src[i].wrapping_add(up),
                3 => src[i].wrapping_add((((left as u16) + (up as u16)) / 2) as u8),
                4 => src[i].wrapping_add(paeth_predictor(left, up, up_left)),
                _ => return None,
            };
        }
    }

    if channels == 4 {
        Some((width, height, unfilt))
    } else {
        let mut rgba = Vec::with_capacity((width as usize) * (height as usize) * 4);
        for px in unfilt.chunks_exact(3) {
            rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
        }
        Some((width, height, rgba))
    }
}

/// Premultiplies RGB during 2x2 box-filter downsampling so transparent / gradient edges stay crisp across mip levels.
fn downsample_rgba_2x(w: u32, h: u32, src: &[u8]) -> (u32, u32, Vec<u8>) {
    let nw = (w / 2).max(1);
    let nh = (h / 2).max(1);
    let mut dst = vec![0u8; (nw as usize) * (nh as usize) * 4];
    for y in 0..nh {
        for x in 0..nw {
            let mut r_sum = 0u32;
            let mut g_sum = 0u32;
            let mut b_sum = 0u32;
            let mut a_sum = 0u32;
            for dy in 0..2u32 {
                for dx in 0..2u32 {
                    let sx = (x * 2 + dx).min(w - 1) as usize;
                    let sy = (y * 2 + dy).min(h - 1) as usize;
                    let idx = (sy * (w as usize) + sx) * 4;
                    let a = src[idx + 3] as u32;
                    r_sum += (src[idx] as u32) * a;
                    g_sum += (src[idx + 1] as u32) * a;
                    b_sum += (src[idx + 2] as u32) * a;
                    a_sum += a;
                }
            }
            let out_idx = ((y as usize) * (nw as usize) + (x as usize)) * 4;
            if a_sum > 0 {
                dst[out_idx] = ((r_sum + a_sum / 2) / a_sum).min(255) as u8;
                dst[out_idx + 1] = ((g_sum + a_sum / 2) / a_sum).min(255) as u8;
                dst[out_idx + 2] = ((b_sum + a_sum / 2) / a_sum).min(255) as u8;
                dst[out_idx + 3] = ((a_sum + 2) / 4).min(255) as u8;
            }
        }
    }
    (nw, nh, dst)
}

unsafe fn find_gamerpic_dynamic_slot(base: usize, target_name: &[u8]) -> Option<usize> {
    let count = *((base + RVA_UI_DYN_TEX_COUNT) as *const i32);
    if count <= 0 || count > 64 {
        return None;
    }
    let expected_vtable = base + RVA_VTABLE_GAMERPIC_TEX;
    let arr_base = base + RVA_UI_DYN_TEX_ARRAY;
    for idx in 0..(count as usize) {
        let entry = *((arr_base + idx * 4) as *const usize);
        if entry == 0 || *(entry as *const usize) != expected_vtable {
            continue;
        }
        let name_ptr = (entry + 0x1A) as *const u8;
        let mut matched = true;
        for (k, &ch) in target_name.iter().enumerate() {
            if ptr::read_volatile(name_ptr.add(k)) != ch {
                matched = false;
                break;
            }
        }
        if matched && ptr::read_volatile(name_ptr.add(target_name.len())) == 0 {
            return Some(entry);
        }
    }
    None
}

unsafe fn upload_rgba_to_gamerpic_slot(
    base: usize,
    renderer: usize,
    slot_name: &[u8],
    width: u32,
    height: u32,
    mip_levels: u32,
    rgba_level0: &[u8],
) -> bool {
    let Some(gp_ptr) = find_gamerpic_dynamic_slot(base, slot_name) else {
        return false;
    };

    let tex_struct = gp_ptr + 0x3C;
    let old_d3d_tex = *((tex_struct + 0x08) as *const usize);
    if old_d3d_tex != 0 {
        // COM IUnknown::Release (`vtable[2]` = `+0x08`)
        let vt = *(old_d3d_tex as *const usize);
        if vt != 0 {
            let release_fn: unsafe extern "stdcall" fn(usize) -> u32 =
                std::mem::transmute(*((vt + 0x08) as *const usize));
            release_fn(old_d3d_tex);
        }
    }
    ptr::write_volatile(tex_struct as *mut u32, 0);
    ptr::write_volatile((tex_struct + 0x04) as *mut u32, 0);
    ptr::write_volatile((tex_struct + 0x08) as *mut usize, 0);

    let create_tex: unsafe extern "thiscall" fn(
        usize,
        u32,
        u32,
        u32,
        u32,
        u32,
        usize,
        u32,
        u32,
    ) -> u8 = std::mem::transmute(base + RVA_FN_RENDERER_CREATE_TEXTURE);

    // `flags = 0x0004_0000` -> `D3DPOOL_MANAGED`, `format = 0x15` (`21 = D3DFMT_A8R8G8B8`)
    let created = create_tex(
        renderer,
        width,
        height,
        mip_levels,
        0x0004_0000,
        0x15,
        tex_struct,
        0,
        0,
    );
    let d3d_tex = *((tex_struct + 0x08) as *const usize);
    if created == 0 || d3d_tex == 0 {
        return false;
    }

    let d3d_vt = *(d3d_tex as *const usize);
    if d3d_vt == 0 {
        return false;
    }
    // `IDirect3DTexture9::LockRect` = slot 19 (`+0x4C`), `UnlockRect` = slot 20 (`+0x50`)
    let lock_rect: unsafe extern "stdcall" fn(
        usize,
        u32,
        *mut D3dLockedRect,
        *const c_void,
        u32,
    ) -> i32 = std::mem::transmute(*((d3d_vt + 0x4C) as *const usize));
    let unlock_rect: unsafe extern "stdcall" fn(usize, u32) -> i32 =
        std::mem::transmute(*((d3d_vt + 0x50) as *const usize));

    let mut cur_w = width;
    let mut cur_h = height;
    let mut cur_rgba: Vec<u8> = rgba_level0.to_vec();

    for level in 0..mip_levels {
        let mut locked = D3dLockedRect {
            pitch: 0,
            p_bits: ptr::null_mut(),
        };
        let hr = lock_rect(d3d_tex, level, &mut locked, ptr::null(), 0);
        if hr < 0 || locked.p_bits.is_null() || locked.pitch <= 0 {
            return false;
        }
        for y in 0..(cur_h as usize) {
            let row_dst = locked.p_bits.add(y * (locked.pitch as usize));
            let row_src = &cur_rgba[y * (cur_w as usize) * 4..(y + 1) * (cur_w as usize) * 4];
            for x in 0..(cur_w as usize) {
                let s = x * 4;
                let d = x * 4;
                // Convert RGBA -> little-endian D3DFMT_A8R8G8B8 (`[B, G, R, A]`)
                ptr::write(row_dst.add(d), row_src[s + 2]);
                ptr::write(row_dst.add(d + 1), row_src[s + 1]);
                ptr::write(row_dst.add(d + 2), row_src[s]);
                ptr::write(row_dst.add(d + 3), row_src[s + 3]);
            }
        }
        let _ = unlock_rect(d3d_tex, level);

        if level + 1 < mip_levels {
            let (nw, nh, next_rgba) = downsample_rgba_2x(cur_w, cur_h, &cur_rgba);
            cur_w = nw;
            cur_h = nh;
            cur_rgba = next_rgba;
        }
    }

    // Mark `C_GamerPictureTexture` custom-texture flag (`+0x18 = 1`) AND point its non-owning fallback
    // texture pointer (`+0x48`, normally `&default_gamerpic`, never freed by `~C_GamerPictureTexture` at `0x0079E8D0`)
    // directly to `tex_struct` (`gp_ptr + 0x3C`) so even when `C_GamerPictureManager::ClearRemotePlayers` (`0x0079DB2A`)
    // zeroes `+0x18` on race entry/exit, `vtable[+0x04]` (`0x0079E8C0`) STILL returns our Archipelago icon texture!
    ptr::write_volatile((gp_ptr + 0x48) as *mut usize, tex_struct);
    ptr::write_volatile((gp_ptr + 0x18) as *mut u8, 1);
    true
}

fn load_icon_rgba_with_fallback(rel_path: &str, embedded_png: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if let Ok(disk_bytes) = std::fs::read(rel_path) {
        if let Some(decoded) = decode_png_rgba(&disk_bytes) {
            return Some(decoded);
        }
    }
    decode_png_rgba(embedded_png)
}

/// Uploads our 4 Archipelago UI textures into unused Xbox Live remote gamerpic dynamic texture slots (`REMOTE_GAMERPIC_15..18`)
/// once D3D9 & `C_GamerPictureManager` are initialized on the main thread:
/// - `REMOTE_GAMERPIC_15`: `32x32` pure solid white RGBA (`[255,255,255,255]`) for 100% glitch-free tinted card rectangles
/// - `REMOTE_GAMERPIC_16`: `apIcon_fullcolor.png` (`256x256`, 5 mip levels)
/// - `REMOTE_GAMERPIC_17`: `apIcon_cyan.png` (`256x256`, 5 mip levels)
/// - `REMOTE_GAMERPIC_18`: `apIcon_gray.png` (`256x256`, 5 mip levels, tintable to any category colour)
pub fn ensure_ap_ui_textures_loaded() -> bool {
    let base = exe_base();
    if base == 0 {
        return false;
    }
    if AP_UI_TEXTURES_READY.load(Ordering::Acquire) != 0 {
        unsafe {
            let mut still_valid = true;
            for slot_name in [
                &b"REMOTE_GAMERPIC_15"[..],
                &b"REMOTE_GAMERPIC_16"[..],
                &b"REMOTE_GAMERPIC_17"[..],
                &b"REMOTE_GAMERPIC_18"[..],
            ] {
                if let Some(gp_ptr) = find_gamerpic_dynamic_slot(base, slot_name) {
                    let tex_struct = gp_ptr + 0x3C;
                    if *((tex_struct + 0x08) as *const usize) == 0 {
                        still_valid = false;
                        break;
                    }
                    ptr::write_volatile((gp_ptr + 0x48) as *mut usize, tex_struct);
                    ptr::write_volatile((gp_ptr + 0x18) as *mut u8, 1);
                } else {
                    still_valid = false;
                    break;
                }
            }
            if still_valid {
                return true;
            }
            AP_UI_TEXTURES_READY.store(0, Ordering::Release);
        }
    }
    unsafe {
        let renderer = *((base + RVA_RENDERER_PTR) as *const usize);
        if renderer == 0 || *((renderer + 0x190) as *const usize) == 0 {
            return false;
        }
        if find_gamerpic_dynamic_slot(base, b"REMOTE_GAMERPIC_18").is_none() {
            return false;
        }

        let white_rgba = vec![255u8; 32 * 32 * 4];
        let ok_white = upload_rgba_to_gamerpic_slot(
            base,
            renderer,
            b"REMOTE_GAMERPIC_15",
            32,
            32,
            1,
            &white_rgba,
        );

        let icons: [(&[u8], &str, &[u8]); 3] = [
            (
                b"REMOTE_GAMERPIC_16",
                "amax/plugins/archipelago/icons/apIcon_fullcolor.png",
                EMBEDDED_AP_ICON_FULLCOLOR,
            ),
            (
                b"REMOTE_GAMERPIC_17",
                "amax/plugins/archipelago/icons/apIcon_cyan.png",
                EMBEDDED_AP_ICON_CYAN,
            ),
            (
                b"REMOTE_GAMERPIC_18",
                "amax/plugins/archipelago/icons/apIcon_gray.png",
                EMBEDDED_AP_ICON_GRAY,
            ),
        ];

        let mut all_ok = ok_white;
        for (slot_name, disk_path, embedded) in icons {
            if let Some((w, h, rgba)) = load_icon_rgba_with_fallback(disk_path, embedded) {
                let mips = if w >= 256 && h >= 256 && w.is_power_of_two() && h.is_power_of_two() {
                    5
                } else {
                    1
                };
                if !upload_rgba_to_gamerpic_slot(base, renderer, slot_name, w, h, mips, &rgba) {
                    all_ok = false;
                }
            } else {
                all_ok = false;
            }
        }

        if all_ok {
            AP_UI_TEXTURES_READY.store(1, Ordering::Release);
            crate::file_log(
                "[UI:Textures] Uploaded Archipelago icons & card white texture into REMOTE_GAMERPIC_15..18 (D3DPOOL_MANAGED, 5-mip A8R8G8B8).",
            );
        }
        all_ok
    }
}

#[cfg(test)]
mod tests {
    use super::{
        decode_png_rgba, downsample_rgba_2x, normalize_fan_demand_key, parse_tier_bd_title_indices,
        pick_unlocked_perk_from_mask, EMBEDDED_AP_ICON_CYAN, EMBEDDED_AP_ICON_FULLCOLOR,
        EMBEDDED_AP_ICON_GRAY,
    };

    #[test]
    fn mystery_picker_respects_mask_and_avoids_repeat() {
        let mut seen_mask = 0u8;
        let mut prev = -1;
        for i in 0..256usize {
            let p = pick_unlocked_perk_from_mask(0xFF, prev, i * 31);
            assert!((0..8).contains(&p));
            if prev >= 0 {
                assert_ne!(p, prev);
            }
            seen_mask |= 1u8 << (p as u32);
            prev = p;
        }
        assert_eq!(seen_mask, 0xFF);

        // Restricted to Bolt (3) and Shield (7) -> alternates 3 <-> 7 cleanly
        let p0 = pick_unlocked_perk_from_mask((1 << 3) | (1 << 7), 3, 1);
        assert_eq!(p0, 7);
        let p1 = pick_unlocked_perk_from_mask((1 << 3) | (1 << 7), 7, 2);
        assert_eq!(p1, 3);

        // Single unlocked perk (Shunt = 2) -> always returns 2 even when avoid == 2
        assert_eq!(pick_unlocked_perk_from_mask(1 << 2, 2, 3), 2);
    }

    #[test]
    fn decodes_all_embedded_archipelago_icons() {
        for (label, bytes) in [
            ("fullcolor", EMBEDDED_AP_ICON_FULLCOLOR),
            ("cyan", EMBEDDED_AP_ICON_CYAN),
            ("gray", EMBEDDED_AP_ICON_GRAY),
        ] {
            let (w, h, rgba) =
                decode_png_rgba(bytes).unwrap_or_else(|| panic!("Failed to decode {label} PNG"));
            assert_eq!((w, h), (256, 256));
            assert_eq!(rgba.len(), 256 * 256 * 4);
            let (mw, mh, mip1) = downsample_rgba_2x(w, h, &rgba);
            assert_eq!((mw, mh), (128, 128));
            assert_eq!(mip1.len(), 128 * 128 * 4);
        }
    }

    #[test]
    fn parses_tier_bd_title_keys() {
        assert_eq!(parse_tier_bd_title_indices(b"TIER_1BD3_TITLE"), Some((1, 3)));
        assert_eq!(parse_tier_bd_title_indices(b"TIER_0BD0_TITLE"), Some((0, 0)));
        assert_eq!(parse_tier_bd_title_indices(b"TIER_8BD2_TITLE"), Some((8, 2)));
        assert_eq!(parse_tier_bd_title_indices(b"TIER_9BD0_TITLE"), None);
        assert_eq!(parse_tier_bd_title_indices(b"TIER_1BD3_PROGRESS"), None);
        assert_eq!(parse_tier_bd_title_indices(b"STARS_AND_MAX"), None);
    }

    #[test]
    fn normalizes_legacy_fan_demand_keys() {
        assert_eq!(
            normalize_fan_demand_key("1231622672:4D3B1E51:175"),
            "1231622672:4D3B1E51"
        );
        assert_eq!(
            normalize_fan_demand_key("-281722510:ABCDEF01"),
            "-281722510:ABCDEF01"
        );
    }
}
