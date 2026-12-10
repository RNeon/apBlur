-- apBlur Core Lua Plugin (amax/plugins/archipelago/init.lua)
-- Caches all native C closures as local scalar upvalues (no load-time mutable tables!)
-- so Blur's `ClearGlobals()` never wipes them and dual-VM dummynode crashes cannot occur.

local Banner = require("archipelago.hud_banner")

local M = {
    info = {
        name = "Archipelago",
        description = "Blur x Archipelago Randomizer integration",
        version = 0.1,
    },
}

-- Scalar function upvalues (safe across ClearGlobals and dual Lua 5.1 VMs)
local native_ready = false
local fn_version = nil
local fn_log = nil
local fn_connect = nil
local fn_disconnect = nil
local fn_status = nil
local fn_poll_event = nil
local fn_send_check = nil
local fn_send_goal = nil
local fn_send_deathlink = nil
local fn_is_race_ready = nil
local fn_set_player_vehicle = nil
local fn_set_powerup_enabled = nil
local fn_set_max_item_slots = nil
local fn_trigger_perk = nil
local fn_apply_damage = nil
local fn_repair_damage = nil
local fn_wreck_vehicle = nil
local fn_hostile_shock = nil
local fn_phantom_ram = nil
local fn_mine_blast = nil
local fn_one_hit = nil
local fn_speed_brake = nil
local fn_key_pressed = nil

local installed_frame_wrapper = nil
local installed_msg_wrapper = nil
local in_race = false
local bolt_enabled = true
local current_max_slots = 3
local suppress_outgoing_deathlink = false
local last_deathlink_label = nil

-- StringStore slot reserved for overriding SpWrecked "Autodestruccion" text
local STR_SLOT_DEATHLINK_WRECK = 95

-- Win32 Virtual-Key codes for live in-race testing
local VK_F5  = 0x74 -- Hostile AI Shock Field Trap
local VK_F6  = 0x75 -- Phantom Ram Trap (Flip Forward launch + -35% Max HP)
local VK_F7  = 0x76 -- 1-Hit Critical HP Trap (Leaves car at 1 HP)
local VK_F8  = 0x77 -- Speed Brake Trap (Fires native backward Nitro airbrake on player!)
local VK_F9  = 0x78 -- Toggle Bolt Lock (blocks pickups & strips from slot!)
local VK_F10 = 0x79 -- Cycle Max Item Slots (1 -> 2 -> 3)
local VK_F11 = 0x7A -- Incoming DeathLink Instant Wreck test
local VK_F12 = 0x7B -- Mine Blast Trap (Spawns 3D Enemy Mine 14m in front of car!)

local function log(msg)
    local line = "[apBlur] " .. tostring(msg)
    if fn_log then
        pcall(fn_log, line)
    end
    if type(print_api) == "function" then
        local safe_ascii = string.gsub(line, "[\128-\255]", "?")
        pcall(print_api, safe_ascii)
    end
end

local function get_player_vehicle_idx()
    local idx = 0
    if type(Amax) == "table" and type(Amax.GetPlayerVehicleIndex) == "function" then
        local ok, res = pcall(Amax.GetPlayerVehicleIndex)
        if ok and type(res) == "number" then
            idx = res
        end
    end
    if fn_set_player_vehicle then
        pcall(fn_set_player_vehicle, idx)
    end
    return idx
end

local function apply_deathlink_wreck_text(label)
    -- Diagnostic dump only (no blind ChangeText on large OLTX .loc hashes like 1947828148!)
    log("DeathLink SpWrecked active: " .. tostring(label))
    if type(GUI) == "table" then
        for k, v in pairs(GUI) do
            if type(v) == "number" and v > 0 and v < 65536 then
                log("  SpWrecked GUI[" .. tostring(k) .. "] = " .. tostring(v))
            end
        end
    end
end

local function handle_native_event(evt_line)
    log("AP Event -> " .. tostring(evt_line))
    local kind, a, b = string.match(evt_line, "^([^\t]+)\t?([^\t]*)\t?(.*)")
    if kind == "STATUS" then
        if a == "connected" then
            Banner.enqueue("ARCHIPELAGO CONECTADO", "Sesion multiworld activa", nil, "info")
        elseif a == "error" or a == "refused" then
            Banner.enqueue("ERROR ARCHIPELAGO", tostring(b), nil, "trap")
        end
    elseif kind == "DEATHLINK" then
        local sender = (a and a ~= "") and tostring(a) or "Multiworld"
        last_deathlink_label = "DEATHLINK (" .. sender .. ")"
        Banner.enqueue("DEATHLINK!", "Enviado por: " .. sender, tostring(b), "trap", 8.5)
        if in_race and fn_wreck_vehicle then
            local p_idx = get_player_vehicle_idx()
            suppress_outgoing_deathlink = true
            log("Applying incoming DeathLink wreck on player vehicle " .. tostring(p_idx))
            pcall(fn_wreck_vehicle, p_idx)
        end
    elseif kind == "PRINT" and a ~= "" then
        Banner.enqueue("ARCHIPELAGO", tostring(a), nil, "info")
    end
end

local function poll_debug_hotkeys()
    if not in_race or not native_ready or not fn_key_pressed then
        return
    end
    local p_idx = get_player_vehicle_idx()

    if fn_key_pressed(VK_F5) and fn_hostile_shock then
        local ok, res = pcall(fn_hostile_shock, p_idx)
        log("Hotkey [F5] -> Hostile AI Shock Trap vs veh " .. tostring(p_idx) .. " (res=" .. tostring(ok and res) .. ")")
        Banner.enqueue("TRAMPA ARCHIPELAGO!", "Campo de Rayo Enemigo", "Cuidado adelante en la pista!", "trap")
    end

    if fn_key_pressed(VK_F6) and fn_phantom_ram then
        local ok, res = pcall(fn_phantom_ram, p_idx, 35)
        log("Hotkey [F6] -> Phantom Ram + Flip (-35% HP) on veh " .. tostring(p_idx) .. " (res=" .. tostring(ok and res) .. ")")
        Banner.enqueue("TRAMPA ARCHIPELAGO!", "Phantom Ram!", "Impacto fantasma (-35% HP)!", "trap")
    end

    if fn_key_pressed(VK_F7) and fn_one_hit then
        local ok, res = pcall(fn_one_hit, p_idx)
        log("Hotkey [F7] -> 1-Hit Critical HP Trap on veh " .. tostring(p_idx) .. " (res=" .. tostring(ok and res) .. ")")
        Banner.enqueue("TRAMPA CRITICA!", "Auto a 1-Hit de Vida!", "Cualquier roce te destruye!", "trap")
    end

    if fn_key_pressed(VK_F8) and fn_speed_brake then
        local ok, res = pcall(fn_speed_brake, p_idx)
        log("Hotkey [F8] -> Speed Brake Trap on veh " .. tostring(p_idx) .. " (res=" .. tostring(ok and res) .. ")")
        Banner.enqueue("TRAMPA ARCHIPELAGO!", "Speed Brake!", "Frenazo de nitro hacia atras!", "trap")
    end

    if fn_key_pressed(VK_F9) and fn_set_powerup_enabled then
        bolt_enabled = not bolt_enabled
        local ok, res = pcall(fn_set_powerup_enabled, "bolt", bolt_enabled)
        log("Hotkey [F9] -> Bolt Unlocked=" .. tostring(bolt_enabled) .. " (res=" .. tostring(ok and res) .. ")")
        if bolt_enabled then
            Banner.enqueue("OBJETO RECIBIDO!", "Potenciador: Proyectil", "Ya puedes recogerlo y usarlo!", "progression")
        else
            Banner.enqueue("POTENCIADOR BLOQUEADO", "Potenciador: Proyectil", "Bloqueado y retirado del auto!", "useful")
        end
    end

    if fn_key_pressed(VK_F10) and fn_set_max_item_slots then
        current_max_slots = (current_max_slots % 3) + 1
        local ok, applied = pcall(fn_set_max_item_slots, current_max_slots)
        log("Hotkey [F10] -> Max Item Slots=" .. tostring(ok and applied) .. "/3")
        Banner.enqueue(
            "SLOTS DE INVENTARIO",
            "Capacidad actual: " .. tostring(current_max_slots) .. " / 3 Slots",
            "Progressive Item Slot",
            "progression"
        )
    end

    if fn_key_pressed(VK_F11) and fn_wreck_vehicle then
        suppress_outgoing_deathlink = true
        last_deathlink_label = "DEATHLINK (Multiworld)"
        log("Hotkey [F11] -> Incoming DeathLink Wreck test on veh " .. tostring(p_idx))
        Banner.enqueue("DEATHLINK!", "Destruccion Instantanea", "Enviado desde el multiworld", "trap", 8.5)
        pcall(fn_wreck_vehicle, p_idx)
    end

    if fn_key_pressed(VK_F12) and fn_mine_blast then
        local ok, res = pcall(fn_mine_blast, p_idx, 14)
        log("Hotkey [F12] -> Spawn 3D Enemy Mine (14m ahead) vs veh " .. tostring(p_idx) .. " (res=" .. tostring(ok and res) .. ")")
        Banner.enqueue("TRAMPA ARCHIPELAGO!", "Mina Sorpresa!", "Mina plantada en tu cara!", "trap")
    end
end

local function on_frame_tick()
    if native_ready and fn_poll_event then
        while true do
            local ok, evt = pcall(fn_poll_event)
            if not ok or evt == nil then
                break
            end
            handle_native_event(evt)
        end
    end
    poll_debug_hotkeys()
    Banner.tick()
end

local function on_ui_message(msg)
    if not in_race then
        return
    end
    if type(UIEnums) == "table" and type(UIEnums.GameFlowMessage) == "table" then
        local flow = UIEnums.GameFlowMessage
        if msg == flow.OutroStarted or msg == flow.QuitRace or msg == flow.RaceFailed then
            in_race = false
            Banner.set_hud_ready(false)
            log("Race ended (flow msg=" .. tostring(msg) .. ")")
        end
    end
end

local function ensure_hooks()
    if type(FrameUpdate_Wrapper) == "function" and FrameUpdate_Wrapper ~= installed_frame_wrapper then
        local orig_frame = FrameUpdate_Wrapper
        local wrapper
        wrapper = function(...)
            local r = orig_frame(...)
            pcall(on_frame_tick)
            return r
        end
        FrameUpdate_Wrapper = wrapper
        installed_frame_wrapper = wrapper
    end
    if type(MessageUpdate_Wrapper) == "function" and MessageUpdate_Wrapper ~= installed_msg_wrapper then
        local orig_msg = MessageUpdate_Wrapper
        local wrapper
        wrapper = function(msg, ...)
            pcall(on_ui_message, msg)
            return orig_msg(msg, ...)
        end
        MessageUpdate_Wrapper = wrapper
        installed_msg_wrapper = wrapper
    end
end

local function handle_screen_transition(screen, phase)
    ensure_hooks()
    Banner.refresh_strings()
    local s = string.lower(tostring(screen or ""))
    local is_ingame = string.sub(s, 1, 7) == "ingame\\"

    if (s == "ingame\\introrace.lua" or s == "ingame\\hud.lua") and not in_race then
        in_race = true
        suppress_outgoing_deathlink = false
        last_deathlink_label = nil
        get_player_vehicle_idx()
        log("Entered active race (" .. tostring(screen) .. ")")
    elseif not is_ingame and s ~= "endscreen" and in_race then
        in_race = false
        Banner.set_hud_ready(false)
        log("Left active race -> " .. tostring(screen))
    end

    if s == "ingame\\hud.lua" and phase == "post" then
        get_player_vehicle_idx()
        Banner.drop()
        Banner.set_hud_ready(true)
    elseif s == "ingame\\spwrecked.lua" then
        if phase == "pre" then
            if suppress_outgoing_deathlink then
                suppress_outgoing_deathlink = false
                log("Player wrecked by incoming DeathLink (outgoing echo suppressed).")
            else
                last_deathlink_label = nil
                log("Player wrecked naturally! Sending outgoing DeathLink.")
                if native_ready and fn_send_deathlink then
                    pcall(fn_send_deathlink, "Wrecked in Blur")
                end
            end
        elseif phase == "post" and last_deathlink_label then
            apply_deathlink_wreck_text(last_deathlink_label)
            last_deathlink_label = nil
        end
    end

    if phase == "pre" then
        log("Screen -> " .. tostring(screen))
    end
end

function M.GoScreen(screen, _opts)
    handle_screen_transition(screen, "pre")
end

function M.PushScreen(screen, _opts)
    handle_screen_transition(screen, "pre")
end

function M.Post_GoScreen(screen, _opts)
    handle_screen_transition(screen, "post")
end

function M.Post_PushScreen(screen, _opts)
    handle_screen_transition(screen, "post")
end

function M.init()
    local ok, err = pcall(require, "archipelago.blur_ap")
    if ok and type(BlurAP_Version) == "function" then
        native_ready = true
        fn_version = BlurAP_Version
        fn_log = BlurAP_Log
        fn_connect = BlurAP_Connect
        fn_disconnect = BlurAP_Disconnect
        fn_status = BlurAP_Status
        fn_poll_event = BlurAP_PollEvent
        fn_send_check = BlurAP_SendCheck
        fn_send_goal = BlurAP_SendGoal
        fn_send_deathlink = BlurAP_SendDeathLink
        fn_is_race_ready = BlurAP_IsRaceReady
        fn_set_player_vehicle = BlurAP_SetPlayerVehicle
        fn_set_powerup_enabled = BlurAP_SetPowerupEnabled
        fn_set_max_item_slots = BlurAP_SetMaxItemSlots
        fn_trigger_perk = BlurAP_TriggerPerk
        fn_apply_damage = BlurAP_ApplyDamage
        fn_repair_damage = BlurAP_RepairDamage
        fn_wreck_vehicle = BlurAP_WreckVehicle
        fn_hostile_shock = BlurAP_HostileShockTrap
        fn_phantom_ram = BlurAP_PhantomRamTrap
        fn_mine_blast = BlurAP_MineBlastTrap
        fn_one_hit = BlurAP_OneHitTrap
        fn_speed_brake = BlurAP_SpeedBrakeTrap or BlurAP_ReverseNitroTrap
        fn_key_pressed = BlurAP_KeyPressed

        log("Loaded native blur_ap.dll v" .. tostring(fn_version()) .. " (status=" .. tostring(fn_status()) .. ")")
    else
        native_ready = false
        log("WARNING: Could not load native blur_ap.dll: " .. tostring(err))
    end
    return true
end

return M
