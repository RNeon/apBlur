-- apBlur Core Lua Plugin (amax/plugins/archipelago/init.lua)
-- Full Archipelago Multiworld integration for Blur (PC v1.2).
--
-- IMPORTANT LUA 5.1 & DUAL-VM RULES:
--   1. Lua 5.1 enforces a hard maximum of 60 upvalues per function (`LUAI_MAXUPVALUES = 60`),
--      so all runtime state and cached C bindings live inside ONE lazy state table `S`.
--   2. `S` is `nil` at module load time and allocated lazily inside Blur.exe hooks (never at require time),
--      staying 100% immune to dual-VM (`lua5.1.dll` vs `Blur.exe`) dummynode heap mismatches.

local Banner = require("archipelago.hud_banner")
local build_catalog = require("archipelago.catalog")

local M = {
    info = {
        name = "Archipelago",
        description = "Blur x Archipelago Multiworld Randomizer",
        version = 0.2,
    },
}

-- Minimal scalar upvalues (well under Lua 5.1's 60-upvalue limit!)
local native_ready = false
local fn_rebind = nil
local fn_boot_log = nil
local S = nil

local function log(msg)
    local line = "[apBlur] " .. tostring(msg)
    local logger = (S and S.fn_log) or fn_boot_log
    if logger then
        pcall(logger, line)
    end
    if type(print_api) == "function" then
        local safe_ascii = string.gsub(line, "[\128-\255]", "?")
        pcall(print_api, safe_ascii)
    end
end

local function ensure_state()
    if S then
        return S
    end
    if native_ready and type(BlurAP_Version) ~= "function" and fn_rebind then
        pcall(fn_rebind)
    end
    S = {
        catalog = build_catalog(),
        powerup_keys = { "nitro", "bolt", "shunt", "barge", "shield", "repair", "mine", "shock" },

        -- Cached native C functions (immune to ClearGlobals)
        fn_version = BlurAP_Version,
        fn_log = BlurAP_Log or fn_boot_log,
        fn_connect = BlurAP_Connect,
        fn_disconnect = BlurAP_Disconnect,
        fn_status = BlurAP_Status,
        fn_poll_event = BlurAP_PollEvent,
        fn_send_check = BlurAP_SendCheck,
        fn_send_goal = BlurAP_SendGoal,
        fn_send_deathlink = BlurAP_SendDeathLink,
        fn_is_race_ready = BlurAP_IsRaceReady,
        fn_set_player_vehicle = BlurAP_SetPlayerVehicle,
        fn_set_powerup_enabled = BlurAP_SetPowerupEnabled,
        fn_set_max_item_slots = BlurAP_SetMaxItemSlots,
        fn_wreck_vehicle = BlurAP_WreckVehicle,
        fn_hostile_shock = BlurAP_HostileShockTrap,
        fn_phantom_ram = BlurAP_PhantomRamTrap,
        fn_mine_blast = BlurAP_MineBlastTrap,
        fn_one_hit = BlurAP_OneHitTrap,
        fn_speed_brake = BlurAP_SpeedBrakeTrap or BlurAP_ReverseNitroTrap,
        fn_key_pressed = BlurAP_KeyPressed,
        fn_get_processed_index = BlurAP_GetProcessedIndex,
        fn_set_processed_index = BlurAP_SetProcessedIndex,
        fn_read_config = BlurAP_ReadConfig,
        fn_save_config = BlurAP_SaveConfig,
        fn_is_career_loaded = BlurAP_IsCareerLoaded,
        fn_set_tier_unlocked = BlurAP_SetTierUnlocked,
        fn_set_boss_unlocked = BlurAP_SetBossUnlocked,
        fn_is_boss_defeated_raw = BlurAP_IsBossDefeatedRaw,
        fn_set_event_unlocked = BlurAP_SetEventUnlocked,
        fn_set_vehicle_unlocked = BlurAP_SetVehicleUnlocked,
        fn_set_mod_unlocked = BlurAP_SetModUnlocked,
        fn_load_fan_demands = BlurAP_LoadFanDemands,
        fn_poll_new_fan_demands = BlurAP_PollNewFanDemands,
        fn_set_current_sp_event = BlurAP_SetCurrentSpEvent,
        fn_sync_rank_from_fans = BlurAP_SyncRankFromFans,
        fn_apply_event_order = BlurAP_ApplyEventOrder,

        -- Wrapped game functions
        orig_sp_game_info = nil,
        orig_sp_tier_info = nil,
        orig_sp_event_info = nil,
        orig_sp_boss_info = nil,
        orig_sp_process_unlocks = nil,
        orig_sp_vehicle_unlocks = nil,
        orig_sp_upcoming_unlocks = nil,
        orig_sp_rank_info = nil,
        installed_sp_game_info = nil,
        installed_sp_tier_info = nil,
        installed_sp_process_unlocks = nil,
        installed_sp_vehicle_unlocks = nil,
        installed_sp_upcoming_unlocks = nil,
        installed_sp_rank_info = nil,
        orig_net_store_account = nil,
        installed_net_store_account = nil,
        installed_frame_wrapper = nil,
        installed_msg_wrapper = nil,

        -- Runtime state
        in_race = false,
        race_active_timer = 0.0,
        trap_cooldown_timer = 0.0,
        pending_traps = {},
        trap_q_head = 1,
        trap_q_tail = 0,

        auto_connect_attempted = false,
        debug_hotkeys_enabled = false,
        bolt_debug_toggle = true,

        ap_active = false,
        current_room_key = "default",
        saved_processed_idx = -1,
        cfg_lights_goal = 180,
        cfg_rand_powerups = true,
        cfg_rand_slots = true,
        cfg_inc_demands = true,
        cfg_inc_fan_ranks = true,
        cfg_inc_fan_demands = true,
        cfg_death_link = false,
        cfg_rand_events = false,
        cfg_starter_car = "",
        cfg_event_order_csv = "",
        starter_veh_id = nil,

        ap_lights = 0,
        ap_bonus_slots = 0,
        current_max_slots = 3,
        pending_fans_to_grant = 0,
        completed_fan_demands = 0,
        goal_sent = false,
        career_check_timer = 0.0,
        initial_sync_notified = false,
        suppress_outgoing_deathlink = false,

        unlocked_cars = {},
        unlocked_powerups = {},
        unlocked_boss_passes = {},
        unlocked_mods = {},
        sent_checks = {},
        event_assigned_tier = {},
    }

    if S.fn_read_config then
        local ok_c, _, _, _, _, dbg_keys = pcall(S.fn_read_config)
        if ok_c then
            S.debug_hotkeys_enabled = (dbg_keys == true)
        end
    end
    return S
end

local function required_lights_for_tier(tier)
    if tier <= 1 then
        return 0
    end
    return math.floor((S.cfg_lights_goal * (tier - 1)) / 8)
end

local function get_player_vehicle_idx()
    local idx = 0
    if type(Amax) == "table" and type(Amax.GetPlayerVehicleIndex) == "function" then
        local ok, res = pcall(Amax.GetPlayerVehicleIndex)
        if ok and type(res) == "number" then
            idx = res
        end
    end
    if S.fn_set_player_vehicle then
        pcall(S.fn_set_player_vehicle, idx)
    end
    return idx
end

local function apply_powerup_and_slot_locks()
    if not native_ready or not S then
        return
    end
    local base_slots = S.cfg_rand_slots and 1 or 3
    S.current_max_slots = math.min(3, math.max(1, base_slots + S.ap_bonus_slots))
    if S.fn_set_max_item_slots then
        pcall(S.fn_set_max_item_slots, S.current_max_slots)
    end
    if S.fn_set_powerup_enabled then
        for i = 1, #S.powerup_keys do
            local k = S.powerup_keys[i]
            local allowed = (not S.cfg_rand_powerups) or (S.unlocked_powerups[k] == true)
            pcall(S.fn_set_powerup_enabled, k, allowed)
        end
    end
end

local function apply_career_event_shuffle()
    S.event_assigned_tier = {}
    if not S.fn_apply_event_order then
        return
    end
    if not S.ap_active or not S.cfg_rand_events or S.cfg_event_order_csv == "" then
        pcall(S.fn_apply_event_order, "")
        return
    end

    local idx = 0
    for token in string.gmatch(S.cfg_event_order_csv, "([^,]+)") do
        local sp_id = tonumber(token)
        if sp_id then
            local assigned_tier = math.floor(idx / 6) + 1
            S.event_assigned_tier[sp_id] = assigned_tier
            idx = idx + 1
        end
    end

    local ok_shuf, applied = pcall(S.fn_apply_event_order, S.cfg_event_order_csv)
    log("Applied Career event layout (count=" .. tostring(idx) .. ", native=" .. tostring(ok_shuf and applied) .. ")")
end

local function sync_career_unlocks()
    if not native_ready or not S or not S.ap_active or not S.fn_is_career_loaded then
        return
    end
    local ok_loaded, is_loaded = pcall(S.fn_is_career_loaded)
    if not ok_loaded or not is_loaded then
        return
    end

    if S.pending_fans_to_grant > 0 and type(SinglePlayer) == "table" and type(SinglePlayer.AddToTotalFans) == "function" then
        local grant = S.pending_fans_to_grant
        S.pending_fans_to_grant = 0
        pcall(SinglePlayer.AddToTotalFans, grant)
        log("Granted +" .. tostring(grant) .. " Fans to Career profile.")
    end

    -- Keep native `sp_state[+0x00]` (`rank`) synchronized with `total_fans` so `GameInfo().rankProgress`
    -- stays clamped in `[0.0, 1.0]` and never overflows the Fan Status bar!
    if S.fn_sync_rank_from_fans then
        pcall(S.fn_sync_rank_from_fans)
    end
    if type(UpdateSpStatusBar) == "function" then
        pcall(UpdateSpStatusBar)
    end

    local C = S.catalog
    for tier = 1, 9 do
        local t_meta = C.TIERS[tier]
        if t_meta then
            local req = required_lights_for_tier(tier)
            local t_unlocked = (S.ap_lights >= req)
            pcall(S.fn_set_tier_unlocked, t_meta.tier_id, t_unlocked)

            local boss_unlocked
            if tier == 9 then
                boss_unlocked = (S.ap_lights >= S.cfg_lights_goal)
            else
                boss_unlocked = t_unlocked and (S.unlocked_boss_passes[tier] == true)
            end
            pcall(S.fn_set_boss_unlocked, t_meta.boss_id, boss_unlocked)
        end
    end

    for i = 1, #C.EVENTS do
        local ev = C.EVENTS[i]
        local effective_tier = ev.is_boss and ev.tier or (S.event_assigned_tier[ev.sp_event_id] or ev.tier)
        local t_unlocked = (S.ap_lights >= required_lights_for_tier(effective_tier))
        local ev_unlocked
        if ev.is_boss then
            if ev.tier == 9 then
                ev_unlocked = (S.ap_lights >= S.cfg_lights_goal)
            else
                ev_unlocked = t_unlocked and (S.unlocked_boss_passes[ev.tier] == true)
            end
        else
            ev_unlocked = t_unlocked
        end
        pcall(S.fn_set_event_unlocked, ev.sp_event_id, ev_unlocked)
    end

    for i = 1, #C.ALL_VEHICLE_IDS do
        local vid = C.ALL_VEHICLE_IDS[i]
        pcall(S.fn_set_vehicle_unlocked, vid, S.unlocked_cars[vid] == true)
    end

    for i = 1, #C.ALL_MOD_IDS do
        local mid = C.ALL_MOD_IDS[i]
        pcall(S.fn_set_mod_unlocked, mid, S.unlocked_mods[mid] == true)
    end

    if S.starter_veh_id and S.orig_sp_game_info and type(SinglePlayer) == "table" and type(SinglePlayer.GameSetLastVehicle) == "function" then
        local ok_gi, gi = pcall(S.orig_sp_game_info)
        if ok_gi and type(gi) == "table" then
            local last_v = tonumber(gi.lastVehicle)
            if not last_v or not S.unlocked_cars[last_v] then
                pcall(SinglePlayer.GameSetLastVehicle, S.starter_veh_id)
            end
        end
    end
end

local function scan_and_send_checks()
    if not native_ready or not S or not S.ap_active or not S.fn_is_career_loaded then
        return
    end
    local ok_loaded, is_loaded = pcall(S.fn_is_career_loaded)
    if not ok_loaded or not is_loaded then
        return
    end
    if not S.orig_sp_event_info then
        if type(SinglePlayer) == "table" and type(SinglePlayer.EventInfo) == "function" then
            S.orig_sp_event_info = SinglePlayer.EventInfo
        else
            return
        end
    end
    if not S.orig_sp_boss_info and type(SinglePlayer) == "table" and type(SinglePlayer.BossInfo) == "function" then
        S.orig_sp_boss_info = SinglePlayer.BossInfo
    end

    local C = S.catalog
    local newly_found = nil

    local function queue_check(loc_id)
        if loc_id and not S.sent_checks[loc_id] then
            S.sent_checks[loc_id] = true
            if not newly_found then
                newly_found = {}
            end
            newly_found[#newly_found + 1] = loc_id
        end
    end

    for i = 1, #C.EVENTS do
        local ev = C.EVENTS[i]
        local ok_ev, info = pcall(S.orig_sp_event_info, ev.sp_event_id)
        if ok_ev and type(info) == "table" then
            local total_stars = tonumber(info.totalStars) or 0
            if ev.is_boss then
                local boss_meta = C.TIERS[ev.tier]
                local raw_defeated = false
                if boss_meta and S.fn_is_boss_defeated_raw then
                    local ok_raw, r = pcall(S.fn_is_boss_defeated_raw, boss_meta.boss_id)
                    raw_defeated = ok_raw and r == true
                end
                if total_stars > 0 or raw_defeated then
                    if ev.is_goal then
                        if not S.goal_sent and S.fn_send_goal then
                            S.goal_sent = true
                            pcall(S.fn_send_goal)
                            log("VICTORY! Tier 9 Showdown defeated -> Sent CLIENT_GOAL to Archipelago!")
                            Banner.enqueue(
                                "VICTORIA ARCHIPELAGO!",
                                "Has conquistado The Showdown!",
                                "Meta enviada al multiworld!",
                                "progression",
                                8.0
                            )
                        end
                    elseif ev.loc_boss_defeated then
                        queue_check(ev.loc_boss_defeated)
                    end
                end
            else
                local fp = (info.fanParComplete == true)
                local fr = (info.fanRunComplete == true)
                if fp then
                    queue_check(ev.loc_fan_par)
                end
                if fr then
                    queue_check(ev.loc_fan_run)
                end
                local primary = total_stars - (fp and 1 or 0) - (fr and 1 or 0)
                if primary > 5 then
                    primary = 5
                end
                for k = 1, primary do
                    queue_check(ev.loc_lights[k])
                end
            end
        end
    end

    if S.cfg_inc_demands and S.orig_sp_boss_info then
        local ok_bi, bosses = pcall(S.orig_sp_boss_info)
        if ok_bi and type(bosses) == "table" then
            for tier = 1, 9 do
                local t_meta = C.TIERS[tier]
                local b_entry = bosses[tier]
                if (type(b_entry) ~= "table" or b_entry.id ~= t_meta.boss_id) and t_meta then
                    for _, cand in pairs(bosses) do
                        if type(cand) == "table" and cand.id == t_meta.boss_id then
                            b_entry = cand
                            break
                        end
                    end
                end
                if type(b_entry) == "table" and type(b_entry.demands) == "table" and t_meta then
                    for d_idx = 1, 4 do
                        local dem = b_entry.demands[d_idx]
                        if type(dem) == "table" and dem.complete == true then
                            queue_check(t_meta.demand_locs[d_idx])
                        end
                    end
                end
            end
        end
    end

    if S.cfg_inc_fan_ranks and S.orig_sp_game_info and type(C.FAN_RANK_LOCS) == "table" then
        local ok_gi, gi = pcall(S.orig_sp_game_info)
        if ok_gi and type(gi) == "table" then
            local cur_rank = math.min(25, math.floor(tonumber(gi.rank) or 1))
            for r = 2, cur_rank do
                queue_check(C.FAN_RANK_LOCS[r])
            end
        end
    end

    if S.cfg_inc_fan_demands and type(C.FAN_DEMAND_LOCS) == "table" then
        local cap = math.min(30, math.floor(S.completed_fan_demands or 0))
        for fd = 1, cap do
            queue_check(C.FAN_DEMAND_LOCS[fd])
        end
    end

    if newly_found and #newly_found > 0 and S.fn_send_check then
        local idx = 1
        while idx <= #newly_found do
            local batch = {}
            for b = idx, math.min(#newly_found, idx + 15) do
                batch[#batch + 1] = newly_found[b]
            end
            pcall(S.fn_send_check, unpack(batch))
            idx = idx + 16
        end
        log("Sent " .. tostring(#newly_found) .. " newly completed check(s) to Archipelago! First=" .. tostring(newly_found[1]))
        Banner.enqueue(
            "CHECK ENVIADO!",
            tostring(#newly_found) .. " ubicacion(es) completada(s)",
            "Luces AP: " .. tostring(S.ap_lights) .. " / " .. tostring(S.cfg_lights_goal),
            "info"
        )
    end
end

local function enqueue_trap(trap_key, trap_name, sender)
    S.trap_q_tail = S.trap_q_tail + 1
    S.pending_traps[S.trap_q_tail] = {
        key = trap_key,
        name = trap_name,
        sender = sender or "Multiworld",
    }
end

local function execute_trap_now(trap)
    local p_idx = get_player_vehicle_idx()
    local sender_line = "De: " .. tostring(trap.sender or "Multiworld")
    local k = trap.key
    if k == "shock_field" and S.fn_hostile_shock then
        pcall(S.fn_hostile_shock, p_idx)
        Banner.enqueue("TRAMPA ARCHIPELAGO!", "Campo de Rayo!", sender_line, "trap")
    elseif k == "phantom_ram" and S.fn_phantom_ram then
        pcall(S.fn_phantom_ram, p_idx, 35)
        Banner.enqueue("TRAMPA ARCHIPELAGO!", "Phantom Ram (-35% HP)!", sender_line, "trap")
    elseif k == "mine_blast" and S.fn_mine_blast then
        pcall(S.fn_mine_blast, p_idx, 14)
        Banner.enqueue("TRAMPA ARCHIPELAGO!", "Mina Sorpresa!", sender_line, "trap")
    elseif k == "one_hit" and S.fn_one_hit then
        pcall(S.fn_one_hit, p_idx)
        Banner.enqueue("TRAMPA CRITICA!", "Auto a 1-Hit de Vida!", sender_line, "trap")
    elseif k == "speed_brake" and S.fn_speed_brake then
        pcall(S.fn_speed_brake, p_idx)
        Banner.enqueue("TRAMPA ARCHIPELAGO!", "Speed Brake!", sender_line, "trap")
    end
    log("Executed Multiworld Trap '" .. tostring(k) .. "' from " .. tostring(trap.sender) .. " on veh " .. tostring(p_idx))
end

local function tick_pending_traps(dt)
    if S.trap_cooldown_timer > 0 then
        S.trap_cooldown_timer = S.trap_cooldown_timer - dt
    end
    if not S.in_race or S.race_active_timer < 3.0 or S.trap_cooldown_timer > 0 then
        return
    end
    if S.trap_q_head > S.trap_q_tail then
        return
    end
    if S.fn_is_race_ready then
        local ok_r, ready = pcall(S.fn_is_race_ready)
        if not ok_r or not ready then
            return
        end
    end
    local next_trap = S.pending_traps[S.trap_q_head]
    S.pending_traps[S.trap_q_head] = nil
    S.trap_q_head = S.trap_q_head + 1
    if S.trap_q_head > S.trap_q_tail then
        S.trap_q_head = 1
        S.trap_q_tail = 0
    end
    S.trap_cooldown_timer = 3.5
    if next_trap then
        execute_trap_now(next_trap)
    end
end

local function reset_ap_inventory_for_slot_cfg(
    lights_goal,
    rand_pu,
    rand_slots,
    inc_demands,
    death_link,
    rand_events,
    starter_car_name,
    inc_fan_ranks,
    inc_fan_demands,
    event_order_csv
)
    S.cfg_lights_goal = tonumber(lights_goal) or 180
    S.cfg_rand_powerups = (tonumber(rand_pu) or 1) ~= 0
    S.cfg_rand_slots = (tonumber(rand_slots) or 1) ~= 0
    S.cfg_inc_demands = (tonumber(inc_demands) or 1) ~= 0
    S.cfg_death_link = (tonumber(death_link) or 0) ~= 0
    S.cfg_rand_events = (tonumber(rand_events) or 0) ~= 0
    S.cfg_starter_car = tostring(starter_car_name or "")
    S.cfg_inc_fan_ranks = (tonumber(inc_fan_ranks) or 1) ~= 0
    S.cfg_inc_fan_demands = (tonumber(inc_fan_demands) or 1) ~= 0
    S.cfg_event_order_csv = tostring(event_order_csv or "")

    S.ap_lights = 0
    S.ap_bonus_slots = 0
    S.pending_fans_to_grant = 0
    S.goal_sent = false
    S.initial_sync_notified = false

    S.unlocked_cars = {}
    S.unlocked_powerups = {}
    S.unlocked_boss_passes = {}
    S.unlocked_mods = {}
    S.sent_checks = {}

    if S.fn_load_fan_demands then
        local ok_fd, fd_cnt = pcall(S.fn_load_fan_demands, S.current_room_key)
        S.completed_fan_demands = (ok_fd and type(fd_cnt) == "number") and math.max(0, math.floor(fd_cnt)) or 0
    else
        S.completed_fan_demands = 0
    end

    S.starter_veh_id = S.catalog.CAR_NAME_TO_ID[S.cfg_starter_car] or S.catalog.ALL_VEHICLE_IDS[1]
    if S.starter_veh_id then
        S.unlocked_cars[S.starter_veh_id] = true
    end

    if not S.cfg_rand_powerups then
        for i = 1, #S.powerup_keys do
            S.unlocked_powerups[S.powerup_keys[i]] = true
        end
    end

    S.ap_active = true
    apply_career_event_shuffle()
    apply_powerup_and_slot_locks()
    sync_career_unlocks()

    log(
        string.format(
            "Configured AP slot: goal=%d lights, starter='%s' (id=%s), rand_ev=%s, rand_pu=%s, rand_slots=%s, demands=%s, ranks=%s, track_fd=%s (cur=%d), deathlink=%s",
            S.cfg_lights_goal,
            S.cfg_starter_car,
            tostring(S.starter_veh_id),
            tostring(S.cfg_rand_events),
            tostring(S.cfg_rand_powerups),
            tostring(S.cfg_rand_slots),
            tostring(S.cfg_inc_demands),
            tostring(S.cfg_inc_fan_ranks),
            tostring(S.cfg_inc_fan_demands),
            S.completed_fan_demands,
            tostring(S.cfg_death_link)
        )
    )
end

local function handle_received_item(idx, item_id, sender)
    local entry = S.catalog.ITEMS[item_id]
    if not entry then
        log("Received unknown AP item ID: " .. tostring(item_id))
        return
    end

    local is_new = (idx > S.saved_processed_idx)
    local cat = entry.category
    local banner_kind = "progression"
    local line1 = entry.name
    local line2 = "De: " .. tostring(sender or "Multiworld")

    if cat == "light" then
        S.ap_lights = S.ap_lights + (entry.lights or 1)
        line2 = string.format("Total Luces: %d / %d (%s)", S.ap_lights, S.cfg_lights_goal, tostring(sender))
    elseif cat == "car" and entry.meta_id then
        S.unlocked_cars[entry.meta_id] = true
    elseif cat == "powerup" and entry.powerup_key then
        S.unlocked_powerups[entry.powerup_key] = true
        apply_powerup_and_slot_locks()
    elseif cat == "slot" then
        S.ap_bonus_slots = S.ap_bonus_slots + 1
        apply_powerup_and_slot_locks()
        banner_kind = "useful"
        line2 = string.format("Capacidad: %d / 3 Slots", S.current_max_slots)
    elseif cat == "boss_pass" and entry.meta_id then
        S.unlocked_boss_passes[entry.meta_id] = true
    elseif cat == "boss_mod" and entry.meta_id then
        S.unlocked_mods[entry.meta_id] = true
        banner_kind = "useful"
    elseif cat == "filler" then
        banner_kind = "useful"
        if is_new then
            S.pending_fans_to_grant = S.pending_fans_to_grant + 500
        end
    elseif cat == "trap" then
        if is_new then
            enqueue_trap(entry.trap_key, entry.name, sender)
        end
    end

    if is_new then
        S.saved_processed_idx = idx
        if S.fn_set_processed_index then
            pcall(S.fn_set_processed_index, S.current_room_key, S.saved_processed_idx)
        end
        if cat ~= "trap" then
            Banner.enqueue("OBJETO RECIBIDO!", line1, line2, banner_kind)
        end
    end

    sync_career_unlocks()
end

local function handle_native_event(evt_line)
    local parts = {}
    local pos = 1
    while true do
        local tab = string.find(evt_line, "\t", pos, true)
        if not tab then
            parts[#parts + 1] = string.sub(evt_line, pos)
            break
        end
        parts[#parts + 1] = string.sub(evt_line, pos, tab - 1)
        pos = tab + 1
    end

    local kind = parts[1] or ""
    if kind == "ROOM" then
        S.current_room_key = tostring(parts[2] or "local") .. "_" .. tostring(parts[3] or "Player")
        if S.fn_get_processed_index then
            local ok_p, idx = pcall(S.fn_get_processed_index, S.current_room_key)
            S.saved_processed_idx = (ok_p and type(idx) == "number") and math.floor(idx) or -1
        else
            S.saved_processed_idx = -1
        end
        log("AP Room='" .. S.current_room_key .. "' (saved_processed_idx=" .. tostring(S.saved_processed_idx) .. ")")
    elseif kind == "SLOT_CFG" then
        reset_ap_inventory_for_slot_cfg(
            parts[2],
            parts[3],
            parts[4],
            parts[5],
            parts[6],
            parts[7],
            parts[8],
            parts[9],
            parts[10],
            parts[11]
        )
    elseif kind == "CHECKED" then
        local loc_id = tonumber(parts[2])
        if loc_id then
            S.sent_checks[loc_id] = true
        end
    elseif kind == "STATUS" then
        local st = parts[2] or ""
        local detail = parts[3] or ""
        log("AP Status -> " .. tostring(st))
        if st == "connected" then
            if not S.initial_sync_notified then
                S.initial_sync_notified = true
                Banner.enqueue(
                    "ARCHIPELAGO CONECTADO",
                    "Auto: " .. tostring(S.cfg_starter_car),
                    string.format("Meta Showdown: %d Luces", S.cfg_lights_goal),
                    "info"
                )
            end
            sync_career_unlocks()
            scan_and_send_checks()
        elseif st == "disconnected" then
            if S.ap_active then
                S.ap_active = false
                apply_career_event_shuffle()
            end
        elseif st == "error" or st == "refused" then
            Banner.enqueue("ERROR ARCHIPELAGO", tostring(detail), "Revisa connection.cfg (F4)", "trap")
        end
    elseif kind == "ITEM" then
        handle_received_item(tonumber(parts[2]) or 0, tonumber(parts[3]) or 0, parts[4] or "Multiworld")
    elseif kind == "DEATHLINK" then
        if not S.cfg_death_link and S.ap_active then
            return
        end
        local sender = (parts[2] and parts[2] ~= "") and tostring(parts[2]) or "Multiworld"
        local cause = parts[3] or "DeathLink"
        Banner.enqueue("DEATHLINK!", "Enviado por: " .. sender, tostring(cause), "trap", 8.5)
        if S.in_race and S.fn_wreck_vehicle then
            local p_idx = get_player_vehicle_idx()
            S.suppress_outgoing_deathlink = true
            log("Applying incoming DeathLink wreck on player vehicle " .. tostring(p_idx))
            pcall(S.fn_wreck_vehicle, p_idx)
        end
    elseif kind == "PRINT" then
        local text = parts[2] or ""
        if text ~= "" then
            log("[AP Chat] " .. text)
        end
    end
end

local function connect_from_config(manual_trigger)
    if not native_ready or not S or not S.fn_read_config or not S.fn_connect then
        return
    end
    local ok, server, slot, password, auto_conn, dbg_keys = pcall(S.fn_read_config)
    if not ok then
        return
    end
    S.debug_hotkeys_enabled = (dbg_keys == true)
    if not manual_trigger and not auto_conn then
        log("auto_connect=0 in connection.cfg (press F4 in-game to connect).")
        return
    end
    log("Connecting to Archipelago server '" .. tostring(server) .. "' as slot '" .. tostring(slot) .. "'...")
    Banner.enqueue("CONECTANDO ARCHIPELAGO", tostring(slot) .. " @ " .. tostring(server), nil, "info")
    pcall(S.fn_connect, server, slot, password)
end

local function ensure_singleplayer_wrappers()
    if type(SinglePlayer) == "table" then
        if type(SinglePlayer.EventInfo) == "function" and not S.orig_sp_event_info then
            S.orig_sp_event_info = SinglePlayer.EventInfo
        end
        if type(SinglePlayer.BossInfo) == "function" and not S.orig_sp_boss_info then
            S.orig_sp_boss_info = SinglePlayer.BossInfo
        end

        if type(SinglePlayer.GameInfo) == "function" and SinglePlayer.GameInfo ~= S.installed_sp_game_info then
            S.orig_sp_game_info = S.orig_sp_game_info or SinglePlayer.GameInfo
            local wrapper = function(...)
                if S and S.ap_active and S.fn_sync_rank_from_fans then
                    pcall(S.fn_sync_rank_from_fans)
                end
                local info = S.orig_sp_game_info(...)
                if S and S.ap_active and type(info) == "table" then
                    info.totalStars = S.ap_lights
                    info.maxStars = S.cfg_lights_goal
                    local rp = tonumber(info.rankProgress) or 0.0
                    if rp < 0.0 then
                        info.rankProgress = 0.0
                    elseif rp > 1.0 then
                        info.rankProgress = 1.0
                    end
                end
                return info
            end
            SinglePlayer.GameInfo = wrapper
            S.installed_sp_game_info = wrapper
        end

        if type(SinglePlayer.TierInfo) == "function" and SinglePlayer.TierInfo ~= S.installed_sp_tier_info then
            S.orig_sp_tier_info = S.orig_sp_tier_info or SinglePlayer.TierInfo
            local wrapper = function(...)
                local tiers = S.orig_sp_tier_info(...)
                if S and S.ap_active and type(tiers) == "table" then
                    for t = 1, 9 do
                        local row = tiers[t]
                        if type(row) == "table" then
                            local req = required_lights_for_tier(t)
                            row.starRequirement = req
                            row.unlocked = (S.ap_lights >= req)
                        end
                    end
                end
                return tiers
            end
            SinglePlayer.TierInfo = wrapper
            S.installed_sp_tier_info = wrapper
        end

        -- Silence vanilla rank-up Car/Mod unlock popup spam (`Shared\Unlocks.lua` & `SpRaceAwards.lua`):
        -- `SinglePlayer.ProcessUnlocks()` & `VehicleUnlocks()` natively re-unlock every car <= player rank
        -- and push them into `0x012403B0`, causing an endless unlock parade every race once AP re-locks them.
        if type(SinglePlayer.ProcessUnlocks) == "function" and SinglePlayer.ProcessUnlocks ~= S.installed_sp_process_unlocks then
            S.orig_sp_process_unlocks = S.orig_sp_process_unlocks or SinglePlayer.ProcessUnlocks
            local wrapper = function(...)
                if S and S.ap_active then
                    if type(SinglePlayer.ClearUnlocks) == "function" then
                        pcall(SinglePlayer.ClearUnlocks)
                    end
                    sync_career_unlocks()
                    return {}
                end
                return S.orig_sp_process_unlocks(...)
            end
            SinglePlayer.ProcessUnlocks = wrapper
            S.installed_sp_process_unlocks = wrapper
        end

        if type(SinglePlayer.VehicleUnlocks) == "function" and SinglePlayer.VehicleUnlocks ~= S.installed_sp_vehicle_unlocks then
            S.orig_sp_vehicle_unlocks = S.orig_sp_vehicle_unlocks or SinglePlayer.VehicleUnlocks
            local wrapper = function(...)
                if S and S.ap_active then
                    if type(SinglePlayer.ClearUnlocks) == "function" then
                        pcall(SinglePlayer.ClearUnlocks)
                    end
                    sync_career_unlocks()
                    -- CRITICAL: `Shared\Unlocks.lua` line 86 executes `#SinglePlayer.VehicleUnlocks().cars`
                    -- and `MpUnlocks.lua` expects subtables for each unlock category! Returning `{}` without `.cars`
                    -- threw a Lua error in `Unlocks.PostInit` and froze the rank-up screen.
                    return {
                        cars = {},
                        abilities = {},
                        upgrades = {},
                        packs = {},
                        features = {},
                        playlists = {},
                    }
                end
                return S.orig_sp_vehicle_unlocks(...)
            end
            SinglePlayer.VehicleUnlocks = wrapper
            S.installed_sp_vehicle_unlocks = wrapper
        end

        if type(SinglePlayer.RankInfo) == "function" and SinglePlayer.RankInfo ~= S.installed_sp_rank_info then
            S.orig_sp_rank_info = S.orig_sp_rank_info or SinglePlayer.RankInfo
            local wrapper = function(...)
                local ranks = S.orig_sp_rank_info(...)
                if S and S.ap_active and type(ranks) == "table" then
                    for _, r_entry in pairs(ranks) do
                        if type(r_entry) == "table" then
                            r_entry.vehicles = {}
                            r_entry.mods = {}
                        end
                    end
                end
                return ranks
            end
            SinglePlayer.RankInfo = wrapper
            S.installed_sp_rank_info = wrapper
        end

        if type(SinglePlayer.UpcomingUnlocks) == "function" and SinglePlayer.UpcomingUnlocks ~= S.installed_sp_upcoming_unlocks then
            S.orig_sp_upcoming_unlocks = S.orig_sp_upcoming_unlocks or SinglePlayer.UpcomingUnlocks
            local wrapper = function(...)
                if S and S.ap_active then
                    return {}
                end
                return S.orig_sp_upcoming_unlocks(...)
            end
            SinglePlayer.UpcomingUnlocks = wrapper
            S.installed_sp_upcoming_unlocks = wrapper
        end
    end

    if type(NetServices) == "table"
        and type(NetServices.StoreOnlineAccountDetails) == "function"
        and NetServices.StoreOnlineAccountDetails ~= S.installed_net_store_account
    then
        S.orig_net_store_account = S.orig_net_store_account or NetServices.StoreOnlineAccountDetails
        local wrapper = function(username, password, ...)
            local u = tostring(username or "")
            local slot_part, host_part = string.match(u, "^([^@]+)@(.+)$")
            if slot_part and host_part and string.find(host_part, ":", 1, true) and S.fn_connect then
                local clean_pass = tostring(password or "")
                if clean_pass == "-" or clean_pass == "none" then
                    clean_pass = ""
                end
                log("NetLogin Archipelago intercept -> slot='" .. slot_part .. "' server='" .. host_part .. "'")
                if S.fn_save_config then
                    pcall(S.fn_save_config, host_part, slot_part, clean_pass, true, S.debug_hotkeys_enabled)
                end
                pcall(S.fn_connect, host_part, slot_part, clean_pass)
                if type(GoScreen) == "function" then
                    pcall(GoScreen, "SinglePlayer\\SpMain.lua")
                end
                return true
            end
            return S.orig_net_store_account(username, password, ...)
        end
        NetServices.StoreOnlineAccountDetails = wrapper
        S.installed_net_store_account = wrapper
    end
end

local function poll_hotkeys()
    if not native_ready or not S or not S.fn_key_pressed then
        return
    end

    -- F4 (0x73): Connect / Reconnect using connection.cfg
    if S.fn_key_pressed(0x73) then
        connect_from_config(true)
    end

    if not S.debug_hotkeys_enabled or not S.in_race then
        return
    end

    local p_idx = get_player_vehicle_idx()

    if S.fn_key_pressed(0x74) and S.fn_hostile_shock then
        local ok, res = pcall(S.fn_hostile_shock, p_idx)
        log("Hotkey [F5] -> Hostile AI Shock Trap vs veh " .. tostring(p_idx) .. " (res=" .. tostring(ok and res) .. ")")
        Banner.enqueue("TRAMPA ARCHIPELAGO!", "Campo de Rayo Enemigo", "Cuidado adelante en la pista!", "trap")
    end

    if S.fn_key_pressed(0x75) and S.fn_phantom_ram then
        local ok, res = pcall(S.fn_phantom_ram, p_idx, 35)
        log("Hotkey [F6] -> Phantom Ram + Flip (-35% HP) on veh " .. tostring(p_idx) .. " (res=" .. tostring(ok and res) .. ")")
        Banner.enqueue("TRAMPA ARCHIPELAGO!", "Phantom Ram!", "Impacto fantasma (-35% HP)!", "trap")
    end

    if S.fn_key_pressed(0x76) and S.fn_one_hit then
        local ok, res = pcall(S.fn_one_hit, p_idx)
        log("Hotkey [F7] -> 1-Hit Critical HP Trap on veh " .. tostring(p_idx) .. " (res=" .. tostring(ok and res) .. ")")
        Banner.enqueue("TRAMPA CRITICA!", "Auto a 1-Hit de Vida!", "Cualquier roce te destruye!", "trap")
    end

    if S.fn_key_pressed(0x77) and S.fn_speed_brake then
        local ok, res = pcall(S.fn_speed_brake, p_idx)
        log("Hotkey [F8] -> Speed Brake Trap on veh " .. tostring(p_idx) .. " (res=" .. tostring(ok and res) .. ")")
        Banner.enqueue("TRAMPA ARCHIPELAGO!", "Speed Brake!", "Frenazo de nitro hacia atras!", "trap")
    end

    if S.fn_key_pressed(0x78) and S.fn_set_powerup_enabled then
        S.bolt_debug_toggle = not S.bolt_debug_toggle
        local ok, res = pcall(S.fn_set_powerup_enabled, "bolt", S.bolt_debug_toggle)
        log("Hotkey [F9] -> Bolt Unlocked=" .. tostring(S.bolt_debug_toggle) .. " (res=" .. tostring(ok and res) .. ")")
        if S.bolt_debug_toggle then
            Banner.enqueue("OBJETO RECIBIDO!", "Potenciador: Proyectil", "Ya puedes recogerlo y usarlo!", "progression")
        else
            Banner.enqueue("POTENCIADOR BLOQUEADO", "Potenciador: Proyectil", "Bloqueado y retirado del auto!", "useful")
        end
    end

    if S.fn_key_pressed(0x79) and S.fn_set_max_item_slots then
        S.current_max_slots = (S.current_max_slots % 3) + 1
        local ok, applied = pcall(S.fn_set_max_item_slots, S.current_max_slots)
        log("Hotkey [F10] -> Max Item Slots=" .. tostring(ok and applied) .. "/3")
        Banner.enqueue(
            "SLOTS DE INVENTARIO",
            "Capacidad actual: " .. tostring(S.current_max_slots) .. " / 3 Slots",
            "Progressive Item Slot",
            "progression"
        )
    end

    if S.fn_key_pressed(0x7A) and S.fn_wreck_vehicle then
        S.suppress_outgoing_deathlink = true
        log("Hotkey [F11] -> Incoming DeathLink Wreck test on veh " .. tostring(p_idx))
        Banner.enqueue("DEATHLINK!", "Destruccion Instantanea", "Enviado desde el multiworld", "trap", 8.5)
        pcall(S.fn_wreck_vehicle, p_idx)
    end

    if S.fn_key_pressed(0x7B) and S.fn_mine_blast then
        local ok, res = pcall(S.fn_mine_blast, p_idx, 14)
        log("Hotkey [F12] -> Spawn 3D Enemy Mine (14m ahead) vs veh " .. tostring(p_idx) .. " (res=" .. tostring(ok and res) .. ")")
        Banner.enqueue("TRAMPA ARCHIPELAGO!", "Mina Sorpresa!", "Mina plantada en tu cara!", "trap")
    end
end

local function on_frame_tick()
    ensure_state()
    local dt = 1.0 / 60.0
    if S.in_race then
        S.race_active_timer = S.race_active_timer + dt
    end

    if native_ready and S.fn_poll_event then
        local processed = 0
        while processed < 64 do
            local ok, evt = pcall(S.fn_poll_event)
            if not ok or evt == nil then
                break
            end
            handle_native_event(evt)
            processed = processed + 1
        end
    end

    if S.ap_active and S.fn_poll_new_fan_demands then
        local ok_fd, delta = pcall(S.fn_poll_new_fan_demands, S.current_room_key)
        if ok_fd and type(delta) == "number" and delta > 0 then
            S.completed_fan_demands = (S.completed_fan_demands or 0) + math.floor(delta)
            log("Unique Track Fan Demand completed in race! Total unique for room = " .. tostring(S.completed_fan_demands))
            if S.cfg_inc_fan_demands then
                scan_and_send_checks()
            end
        end
    end

    if S.ap_active and not S.in_race then
        S.career_check_timer = S.career_check_timer + dt
        if S.career_check_timer >= 1.5 then
            S.career_check_timer = 0.0
            sync_career_unlocks()
            scan_and_send_checks()
        end
    end

    tick_pending_traps(dt)
    poll_hotkeys()
    Banner.tick()
end

local function on_ui_message(msg)
    ensure_state()
    if not S.in_race then
        return
    end
    if type(UIEnums) == "table" and type(UIEnums.GameFlowMessage) == "table" then
        local flow = UIEnums.GameFlowMessage
        if msg == flow.OutroStarted or msg == flow.QuitRace or msg == flow.RaceFailed then
            S.in_race = false
            S.race_active_timer = 0.0
            Banner.set_hud_ready(false)
            log("Race ended (flow msg=" .. tostring(msg) .. ")")
            scan_and_send_checks()
        end
    end
end

local function ensure_hooks()
    ensure_state()
    ensure_singleplayer_wrappers()
    if type(FrameUpdate_Wrapper) == "function" and FrameUpdate_Wrapper ~= S.installed_frame_wrapper then
        local orig_frame = FrameUpdate_Wrapper
        local wrapper = function(...)
            local r = orig_frame(...)
            pcall(on_frame_tick)
            return r
        end
        FrameUpdate_Wrapper = wrapper
        S.installed_frame_wrapper = wrapper
    end
    if type(MessageUpdate_Wrapper) == "function" and MessageUpdate_Wrapper ~= S.installed_msg_wrapper then
        local orig_msg = MessageUpdate_Wrapper
        local wrapper = function(msg, ...)
            pcall(on_ui_message, msg)
            return orig_msg(msg, ...)
        end
        MessageUpdate_Wrapper = wrapper
        S.installed_msg_wrapper = wrapper
    end
end

local function update_current_active_sp_event()
    if not S or not S.fn_set_current_sp_event then
        return
    end
    local ev_id = 0
    if type(UIGlobals) == "table" and type(UIGlobals.Sp) == "table" then
        local sp = UIGlobals.Sp
        local ct = tonumber(sp.CurrentTier)
        local ce = tonumber(sp.CurrentEvent)
        if ct and ce and type(sp.TierInfo) == "table" and type(sp.TierInfo[ct]) == "table" then
            local evs = sp.TierInfo[ct].events
            if type(evs) == "table" then
                ev_id = tonumber(evs[ce]) or 0
            end
        end
    end
    if ev_id ~= 0 then
        pcall(S.fn_set_current_sp_event, ev_id)
    end
end

local function maybe_apply_randomized_event()
    if S.ap_active and S.cfg_rand_events then
        apply_career_event_shuffle()
    end
    update_current_active_sp_event()
end

local function is_menu_toast_screen(s)
    if s == "" or s == "endscreen" then
        return false
    end
    if string.sub(s, 1, 8) == "loading\\" or string.sub(s, 1, 6) == "intro\\" then
        return false
    end
    if string.sub(s, 1, 7) == "ingame\\" then
        return false
    end
    return true
end

local function handle_screen_transition(screen, phase)
    ensure_hooks()
    Banner.refresh_strings()
    local s = string.lower(tostring(screen or ""))
    local is_ingame = string.sub(s, 1, 7) == "ingame\\"

    if not S.auto_connect_attempted and phase == "post" then
        if s == "account\\netlogin.lua" or s == "singleplayer\\spmain.lua" or s == "intro\\startscreen.lua" then
            S.auto_connect_attempted = true
            connect_from_config(false)
        end
    end

    if (s == "ingame\\introrace.lua" or s == "ingame\\hud.lua") and not S.in_race then
        S.in_race = true
        S.race_active_timer = 0.0
        S.suppress_outgoing_deathlink = false
        update_current_active_sp_event()
        get_player_vehicle_idx()
        if S.ap_active then
            apply_powerup_and_slot_locks()
        end
        log("Entered active race (" .. tostring(screen) .. ")")
    elseif not is_ingame and s ~= "endscreen" and S.in_race then
        S.in_race = false
        S.race_active_timer = 0.0
        Banner.set_hud_ready(false)
        log("Left active race -> " .. tostring(screen))
    end

    if s == "ingame\\hud.lua" and phase == "post" then
        get_player_vehicle_idx()
        if S.ap_active then
            apply_powerup_and_slot_locks()
        end
        Banner.drop()
        Banner.set_hud_ready(true)
    elseif is_menu_toast_screen(s) then
        if phase == "pre" then
            Banner.set_menu_ready(false)
        elseif phase == "post" then
            Banner.set_menu_ready(true)
        end
    elseif s == "ingame\\spwrecked.lua" and phase == "pre" then
        if S.suppress_outgoing_deathlink then
            S.suppress_outgoing_deathlink = false
            log("Player wrecked by incoming DeathLink (outgoing echo suppressed).")
        else
            log("Player wrecked naturally!")
            if S.ap_active and S.cfg_death_link and native_ready and S.fn_send_deathlink then
                log("Sending outgoing DeathLink to multiworld.")
                pcall(S.fn_send_deathlink, "Wrecked in Blur")
            end
        end
    end

    if string.find(s, "singleplayer\\", 1, true) or s == "shared\\garage.lua" then
        if phase == "pre" and (s == "singleplayer\\spprerace.lua" or s == "loading\\loadingspgame.lua") then
            maybe_apply_randomized_event()
        end
        sync_career_unlocks()
        if phase == "post" then
            scan_and_send_checks()
        end
    elseif s == "loading\\loadingspgame.lua" and phase == "pre" then
        maybe_apply_randomized_event()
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
        fn_rebind = BlurAP_Rebind
        fn_boot_log = BlurAP_Log
        log("Loaded native blur_ap.dll v" .. tostring(BlurAP_Version()) .. " (status=" .. tostring(BlurAP_Status()) .. ")")
    else
        native_ready = false
        log("WARNING: Could not load native blur_ap.dll: " .. tostring(err))
    end
    return true
end

return M
