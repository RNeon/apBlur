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
        version = "0.2.3",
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
        fn_set_player_name = BlurAP_SetPlayerDisplayName,
        fn_get_textbox_text = BlurAP_GetTextBoxText,
        fn_set_textbox_text = BlurAP_SetTextBoxText,
        fn_set_lights_display = BlurAP_SetLightsDisplay,
        fn_detect_lang = BlurAP_DetectLanguage,
        fn_sync_boss_demands = BlurAP_SyncBossDemands,
        fn_instant_boost = BlurAP_InstantBoost,
        fn_instant_shield = BlurAP_InstantShield,
        fn_instant_repair = BlurAP_InstantRepair,
        fn_grant_bonus_perk = BlurAP_GrantBonusPerk,
        fn_grant_race_fans = BlurAP_GrantRaceFans,
        fn_grant_career_fans = BlurAP_GrantCareerFans,
        fn_ensure_ui_textures = BlurAP_EnsureUiTextures,
        fn_set_mystery_pickups = BlurAP_SetMysteryPickups,
        fn_mark_tutorials_played = BlurAP_MarkTutorialsPlayed,

        -- Wrapped game functions
        orig_amax_pob = nil,
        installed_amax_pob = nil,
        orig_amax_can_play_vid = nil,
        installed_amax_can_play_vid = nil,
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
        orig_net_read_account = nil,
        installed_net_read_account = nil,
        orig_net_start_conn = nil,
        installed_net_start_conn = nil,
        installed_netlogin_login = nil,
        init_hook_installed = false,
        postinit_hook_installed = false,
        frame_hook_installed = false,
        msg_hook_installed = false,
        screen_stack = {},

        -- Runtime state
        in_race = false,
        loading_into_race = false,
        race_active_timer = 0.0,
        trap_cooldown_timer = 0.0,
        pending_traps = {},
        trap_q_head = 1,
        trap_q_tail = 0,
        assist_cooldown_timer = 0.0,
        pending_assists = {},
        assist_q_head = 1,
        assist_q_tail = 0,
        rng_counter = 1,
        perk_names_en = {
            nitro = "Power-up: Nitro",
            bolt = "Power-up: Bolt",
            shunt = "Power-up: Shunt",
            barge = "Power-up: Barge",
            shield = "Power-up: Shield",
            repair = "Power-up: Repair",
            mine = "Power-up: Mine",
            shock = "Power-up: Shock",
        },
        perk_names_es = {
            nitro = "Potenciador: Nitro",
            bolt = "Potenciador: Proyectil",
            shunt = "Potenciador: Descarga",
            barge = "Potenciador: Empujon",
            shield = "Potenciador: Escudo",
            repair = "Potenciador: Reparacion",
            mine = "Potenciador: Mina",
            shock = "Potenciador: Rayo",
        },

        auto_connect_attempted = false,
        debug_hotkeys_enabled = false,
        bolt_debug_toggle = true,
        lang = "en",
        current_slot_name = "",
        netlogin_active = false,
        netlogin_user_id = nil,
        netlogin_pass_id = nil,
        suppress_demonware_connect = false,

        ap_active = false,
        current_room_key = "default",
        saved_processed_idx = -1,
        cfg_lights_goal = 180,
        cfg_tier_step_div = 9,
        cfg_bosses_goal = 0,
        cfg_boss_checks = 3,
        cfg_mystery_pickups = 0,
        cfg_skip_tutorials = true,
        defeated_bosses_count = 0,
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

    if S.fn_detect_lang then
        local ok_l, detected = pcall(S.fn_detect_lang)
        if ok_l and (detected == "es" or detected == "en") then
            S.lang = detected
        end
    end
    if S.fn_read_config then
        local ok_c, _, cfg_slot, _, _, dbg_keys = pcall(S.fn_read_config)
        if ok_c then
            S.debug_hotkeys_enabled = (dbg_keys == true)
            if type(cfg_slot) == "string" and cfg_slot ~= "" then
                S.current_slot_name = cfg_slot
                if S.fn_set_player_name then
                    pcall(S.fn_set_player_name, cfg_slot)
                end
            end
        end
    end
    if S.fn_ensure_ui_textures then
        Banner.set_texture_loader(S.fn_ensure_ui_textures)
        pcall(S.fn_ensure_ui_textures)
    end
    return S
end

local function trim_str(s)
    return string.match(tostring(s or ""), "^%s*(.-)%s*$") or ""
end

local function tr(en_text, es_text)
    if S and S.lang == "es" then
        return es_text
    end
    return en_text
end

local function refresh_status_bar_profile_name()
    if not S or S.current_slot_name == "" then
        return
    end
    if type(UIButtons) == "table"
        and type(UIButtons.FindChildByName) == "function"
        and type(UIButtons.ChangeText) == "function"
        and type(GUIBank) == "table"
        and type(GUIBank.SpStatusBar) == "table"
        and GUIBank.SpStatusBar.branch_id
    then
        local ok_id, prof_id = pcall(UIButtons.FindChildByName, GUIBank.SpStatusBar.branch_id, "ProfileName")
        if ok_id and type(prof_id) == "number" and prof_id > 0 then
            if type(UIButtons.StoreString) == "function" then
                pcall(UIButtons.StoreString, 89, S.current_slot_name)
                pcall(UIButtons.ChangeText, prof_id, "STR_89")
            end
            pcall(UIButtons.ChangeText, prof_id, "PROFILE_PAD_NAME")
        end
    end
end

local function apply_player_display_name(slot_name)
    if not S then
        return
    end
    local clean = trim_str(slot_name)
    if clean == "" then
        return
    end
    S.current_slot_name = clean
    if S.fn_set_player_name then
        pcall(S.fn_set_player_name, clean)
    end
    refresh_status_bar_profile_name()
end

local function sync_lights_display()
    if not native_ready or not S or not S.fn_set_lights_display then
        return
    end
    pcall(S.fn_set_lights_display, S.ap_active == true, S.ap_lights or 0, S.cfg_lights_goal or 180)
end

local function required_lights_for_tier(tier)
    if tier <= 1 then
        return 0
    end
    local div = (S and tonumber(S.cfg_tier_step_div)) or 9
    if div < 8 then
        div = 8
    end
    return math.floor((S.cfg_lights_goal * (tier - 1)) / div)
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
    if S.fn_set_mystery_pickups then
        pcall(S.fn_set_mystery_pickups, S.ap_active and (tonumber(S.cfg_mystery_pickups) or 0) or 0)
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

local function count_defeated_rival_bosses()
    if not S or not S.catalog then
        return 0
    end
    local C = S.catalog
    if not S.orig_sp_event_info and type(SinglePlayer) == "table" and type(SinglePlayer.EventInfo) == "function" then
        S.orig_sp_event_info = SinglePlayer.EventInfo
    end
    local cnt = 0
    for tier = 1, 8 do
        local defeated = false
        local t_meta = C.TIERS[tier]
        if t_meta and S.fn_is_boss_defeated_raw then
            local ok_r, r = pcall(S.fn_is_boss_defeated_raw, t_meta.boss_id)
            if ok_r and r == true then
                defeated = true
            end
        end
        if not defeated and S.orig_sp_event_info then
            for i = 1, #C.EVENTS do
                local ev = C.EVENTS[i]
                if ev.is_boss and ev.tier == tier then
                    local ok_ev, info = pcall(S.orig_sp_event_info, ev.sp_event_id)
                    if ok_ev and type(info) == "table" and (tonumber(info.totalStars) or 0) > 0 then
                        defeated = true
                    end
                    break
                end
            end
        end
        if defeated then
            cnt = cnt + 1
        end
    end
    S.defeated_bosses_count = cnt
    return cnt
end

local function sync_career_unlocks()
    if not native_ready or not S or not S.ap_active or not S.fn_is_career_loaded then
        return
    end
    local ok_loaded, is_loaded = pcall(S.fn_is_career_loaded)
    if not ok_loaded or not is_loaded then
        return
    end

    if not S.in_race and not S.loading_into_race and S.pending_fans_to_grant > 0 and S.fn_grant_career_fans then
        local grant = S.pending_fans_to_grant
        local ok_gf, applied = pcall(S.fn_grant_career_fans, grant)
        if ok_gf and applied then
            S.pending_fans_to_grant = 0
            log("Granted +" .. tostring(grant) .. " Fans to Career profile.")
        end
    end

    -- Keep native `sp_state[+0x00]` (`rank`) synchronized with `total_fans` so `GameInfo().rankProgress`
    -- stays clamped in `[0.0, 1.0]` and never overflows the Fan Status bar!
    if S.fn_sync_rank_from_fans then
        pcall(S.fn_sync_rank_from_fans)
    end
    sync_lights_display()
    if type(UpdateSpStatusBar) == "function" then
        pcall(UpdateSpStatusBar)
    end

    local C = S.catalog
    local defeated_bosses = count_defeated_rival_bosses()
    local bosses_goal_met = (defeated_bosses >= (tonumber(S.cfg_bosses_goal) or 0))
    for tier = 1, 9 do
        local t_meta = C.TIERS[tier]
        if t_meta then
            local req = required_lights_for_tier(tier)
            local t_unlocked = (S.ap_lights >= req)
            pcall(S.fn_set_tier_unlocked, t_meta.tier_id, t_unlocked)

            local boss_unlocked
            if tier == 9 then
                boss_unlocked = (S.ap_lights >= S.cfg_lights_goal) and bosses_goal_met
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
                ev_unlocked = (S.ap_lights >= S.cfg_lights_goal) and bosses_goal_met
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

    -- Unequip any SinglePlayer Boss Mod (`[profile + 0x20B0]`) that is not unlocked in Archipelago!
    if type(GameProfile) == "table" and type(GameProfile.SP_EquippedAbility) == "function" then
        local ok_eq, eq_ab = pcall(GameProfile.SP_EquippedAbility)
        if ok_eq and type(eq_ab) == "number" and eq_ab >= 0 and S.unlocked_mods[eq_ab] ~= true then
            pcall(GameProfile.SP_EquippedAbility, -1)
            log("Unequipped locked SinglePlayer Boss Mod (ability_id=" .. tostring(eq_ab) .. ")")
        end
    end

    if S.fn_sync_boss_demands then
        pcall(S.fn_sync_boss_demands)
    end

    if S.cfg_skip_tutorials and S.fn_mark_tutorials_played then
        pcall(S.fn_mark_tutorials_played)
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
                                tr("ARCHIPELAGO VICTORY!", "VICTORIA ARCHIPELAGO!"),
                                tr("You conquered The Showdown!", "Has conquistado The Showdown!"),
                                tr("Victory goal sent to multiworld!", "Meta enviada al multiworld!"),
                                "progression",
                                8.0
                            )
                        end
                    elseif S.cfg_boss_checks == 8 and type(ev.loc_boss_8) == "table" then
                        for k = 1, #ev.loc_boss_8 do
                            queue_check(ev.loc_boss_8[k])
                        end
                    elseif S.cfg_boss_checks == 3 and type(ev.loc_boss_3) == "table" then
                        for k = 1, #ev.loc_boss_3 do
                            queue_check(ev.loc_boss_3[k])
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
        if S.fn_sync_boss_demands then
            pcall(S.fn_sync_boss_demands)
        end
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
        count_defeated_rival_bosses()
        log("Sent " .. tostring(#newly_found) .. " newly completed check(s) to Archipelago! First=" .. tostring(newly_found[1]))
        local progress_line
        if (tonumber(S.cfg_bosses_goal) or 0) > 0 then
            progress_line = string.format(
                tr("%d/%d Lights | %d/%d Bosses", "%d/%d Luces | %d/%d Jefes"),
                S.ap_lights,
                S.cfg_lights_goal,
                S.defeated_bosses_count or 0,
                S.cfg_bosses_goal
            )
        else
            progress_line = string.format(tr("%d / %d Lights", "%d / %d Luces"), S.ap_lights, S.cfg_lights_goal)
        end
        Banner.enqueue(
            tr("CHECK SENT!", "CHECK ENVIADO!"),
            tostring(#newly_found) .. tr(" check(s) completed", " check(s) completado(s)"),
            progress_line,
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
    local sender_line = tr("From: ", "De: ") .. tostring(trap.sender or "Multiworld")
    local trap_hdr = tr("ARCHIPELAGO TRAP!", "TRAMPA ARCHIPELAGO!")
    local k = trap.key
    if k == "shock_field" and S.fn_hostile_shock then
        pcall(S.fn_hostile_shock, p_idx)
        Banner.enqueue(trap_hdr, tr("Shock Field!", "Campo de Rayo!"), sender_line, "trap")
    elseif k == "phantom_ram" and S.fn_phantom_ram then
        pcall(S.fn_phantom_ram, p_idx, 35)
        Banner.enqueue(trap_hdr, "Phantom Ram!", sender_line, "trap")
    elseif k == "mine_blast" and S.fn_mine_blast then
        pcall(S.fn_mine_blast, p_idx, 14)
        Banner.enqueue(trap_hdr, tr("Surprise Mine!", "Mina Sorpresa!"), sender_line, "trap")
    elseif k == "one_hit" and S.fn_one_hit then
        pcall(S.fn_one_hit, p_idx)
        Banner.enqueue(tr("CRITICAL TRAP!", "TRAMPA CRITICA!"), tr("1-Hit Warning!", "Auto a 1 Golpe!"), sender_line, "trap")
    elseif k == "speed_brake" and S.fn_speed_brake then
        pcall(S.fn_speed_brake, p_idx)
        Banner.enqueue(trap_hdr, "Speed Brake!", sender_line, "trap")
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

local function enqueue_assist(assist_key, assist_name, sender)
    S.assist_q_tail = S.assist_q_tail + 1
    S.pending_assists[S.assist_q_tail] = {
        key = assist_key,
        name = assist_name,
        sender = sender or "Multiworld",
        chosen_perk = nil,
    }
end

local function pick_random_powerup_key()
    local keys = S.powerup_keys
    local n = #keys
    S.rng_counter = (S.rng_counter * 16807 + 12345 + math.floor((S.race_active_timer or 0) * 997)) % 2147483647
    local idx = (S.rng_counter % n) + 1
    return keys[idx]
end

local function execute_assist_now(assist)
    local p_idx = get_player_vehicle_idx()
    local sender_line = tr("From: ", "De: ") .. tostring(assist.sender or "Multiworld")
    local hdr = tr("HELPER ACTIVATED!", "AYUDA ACTIVADA!")
    local k = assist.key
    if k == "instant_boost" and S.fn_instant_boost then
        local ok, applied = pcall(S.fn_instant_boost, p_idx)
        if not ok or not applied then
            return false
        end
        Banner.enqueue(hdr, tr("Instant Boost!", "Boost Instantaneo!"), sender_line, "useful")
    elseif k == "instant_shield" and S.fn_instant_shield then
        local ok, applied = pcall(S.fn_instant_shield, p_idx)
        if not ok or not applied then
            return false
        end
        Banner.enqueue(hdr, tr("Instant Shield!", "Escudo Instantaneo!"), sender_line, "useful")
    elseif k == "instant_repair" and S.fn_instant_repair then
        local ok, applied = pcall(S.fn_instant_repair, p_idx)
        if not ok or not applied then
            return false
        end
        Banner.enqueue(hdr, tr("Instant Repair!", "Reparacion Instantanea!"), sender_line, "useful")
    elseif k == "random_powerup" and S.fn_grant_bonus_perk then
        if not assist.chosen_perk then
            assist.chosen_perk = pick_random_powerup_key()
        end
        local ok, granted = pcall(S.fn_grant_bonus_perk, p_idx, assist.chosen_perk)
        if not ok or not granted then
            -- Slots currently full or car not ready yet — keep queued until a slot opens up!
            return false
        end
        local label = (S.lang == "es" and S.perk_names_es[assist.chosen_perk])
            or S.perk_names_en[assist.chosen_perk]
            or assist.chosen_perk
        Banner.enqueue(tr("RANDOM POWER-UP!", "OBJETO ALEATORIO!"), label, sender_line, "useful")
    else
        return true
    end
    log("Executed Multiworld Assist '" .. tostring(k) .. "' from " .. tostring(assist.sender) .. " on veh " .. tostring(p_idx))
    return true
end

local function tick_pending_assists(dt)
    if S.assist_cooldown_timer > 0 then
        S.assist_cooldown_timer = S.assist_cooldown_timer - dt
    end
    if not S.in_race or S.race_active_timer < 2.2 then
        return
    end
    if S.fn_is_race_ready then
        local ok_r, ready = pcall(S.fn_is_race_ready)
        if not ok_r or not ready then
            return
        end
    end

    -- Flush any pending Fan Bonus received during race intro/countdown directly into the live race Fan counter!
    if S.pending_fans_to_grant > 0 and S.fn_grant_race_fans then
        local p_idx = get_player_vehicle_idx()
        local grant = S.pending_fans_to_grant
        local ok_rf, banked = pcall(S.fn_grant_race_fans, p_idx, grant)
        if ok_rf and banked then
            S.pending_fans_to_grant = 0
            log("Banked +" .. tostring(grant) .. " pending Fans directly into active race score!")
        end
    end

    if S.assist_cooldown_timer > 0 or S.assist_q_head > S.assist_q_tail then
        return
    end

    local next_assist = S.pending_assists[S.assist_q_head]
    if not next_assist then
        S.assist_q_head = 1
        S.assist_q_tail = 0
        return
    end
    if execute_assist_now(next_assist) then
        S.pending_assists[S.assist_q_head] = nil
        S.assist_q_head = S.assist_q_head + 1
        if S.assist_q_head > S.assist_q_tail then
            S.assist_q_head = 1
            S.assist_q_tail = 0
        end
        S.assist_cooldown_timer = 1.75
    else
        -- Retry shortly (e.g. when waiting for an inventory slot to free up for Random Power-up)
        S.assist_cooldown_timer = 0.6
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
    event_order_csv,
    tier_step_div,
    bosses_goal,
    boss_checks,
    mystery_pickups,
    skip_tutorials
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
    S.cfg_tier_step_div = math.max(8, math.min(9, tonumber(tier_step_div) or 8))
    S.cfg_bosses_goal = math.max(0, math.min(8, tonumber(bosses_goal) or 0))
    S.cfg_boss_checks = tonumber(boss_checks) or 1
    S.cfg_mystery_pickups = math.max(0, math.min(2, tonumber(mystery_pickups) or 0))
    S.cfg_skip_tutorials = (tonumber(skip_tutorials) or 1) ~= 0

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
    sync_lights_display()
    apply_career_event_shuffle()
    apply_powerup_and_slot_locks()
    sync_career_unlocks()

    log(
        string.format(
            "Configured AP slot: goal=%d lights (step_div=%d, bosses_req=%d, boss_checks=%d, mystery_pads=%d, skip_tut=%s), starter='%s' (id=%s), rand_ev=%s, rand_pu=%s, rand_slots=%s, demands=%s, ranks=%s, track_fd=%s (cur=%d), deathlink=%s",
            S.cfg_lights_goal,
            S.cfg_tier_step_div,
            S.cfg_bosses_goal,
            S.cfg_boss_checks,
            S.cfg_mystery_pickups,
            tostring(S.cfg_skip_tutorials),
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
    local line2 = tr("From: ", "De: ") .. tostring(sender or "Multiworld")

    if cat == "light" then
        S.ap_lights = S.ap_lights + (entry.lights or 1)
        sync_lights_display()
        line2 = string.format(tr("%d / %d Lights (%s)", "%d / %d Luces (%s)"), S.ap_lights, S.cfg_lights_goal, tostring(sender))
    elseif cat == "car" and entry.meta_id then
        S.unlocked_cars[entry.meta_id] = true
    elseif cat == "powerup" and entry.powerup_key then
        S.unlocked_powerups[entry.powerup_key] = true
        apply_powerup_and_slot_locks()
    elseif cat == "slot" then
        S.ap_bonus_slots = S.ap_bonus_slots + 1
        apply_powerup_and_slot_locks()
        banner_kind = "useful"
        line2 = string.format("%d / 3 Slots (%s)", S.current_max_slots, tostring(sender))
    elseif cat == "boss_pass" and entry.meta_id then
        S.unlocked_boss_passes[entry.meta_id] = true
    elseif cat == "boss_mod" and entry.meta_id then
        S.unlocked_mods[entry.meta_id] = true
        banner_kind = "useful"
    elseif cat == "filler" then
        banner_kind = "useful"
        local fan_amt = tonumber(entry.fans) or 500
        line1 = string.format("+%d Fans", fan_amt)
        if is_new then
            local banked_live = false
            if S.in_race and S.race_active_timer >= 1.5 and S.fn_grant_race_fans then
                local p_idx = get_player_vehicle_idx()
                local ok_rf, ok_bank = pcall(S.fn_grant_race_fans, p_idx, fan_amt)
                banked_live = (ok_rf and ok_bank == true)
            end
            if not banked_live then
                S.pending_fans_to_grant = S.pending_fans_to_grant + fan_amt
            end
        end
    elseif cat == "assist" then
        banner_kind = "useful"
        if is_new then
            enqueue_assist(entry.assist_key, entry.name, sender)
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
        if cat == "assist" then
            if not S.in_race then
                Banner.enqueue(
                    tr("HELPER RECEIVED!", "AYUDA RECIBIDA!"),
                    line1,
                    tr("Next race (", "Proxima carrera (") .. tostring(sender or "Multiworld") .. ")",
                    "useful",
                    nil,
                    true
                )
            end
        elseif cat ~= "trap" then
            Banner.enqueue(tr("ITEM RECEIVED!", "OBJETO RECIBIDO!"), line1, line2, banner_kind, nil, true)
        elseif not S.in_race then
            Banner.enqueue(
                tr("TRAP RECEIVED!", "TRAMPA RECIBIDA!"),
                line1,
                tr("Next race (", "Proxima carrera (") .. tostring(sender or "Multiworld") .. ")",
                "trap",
                nil,
                true
            )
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
        local room_slot = trim_str(parts[3] or "")
        if room_slot ~= "" then
            apply_player_display_name(room_slot)
        end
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
            parts[11],
            parts[12],
            parts[13],
            parts[14],
            parts[15],
            parts[16]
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
                local goal_line
                if (tonumber(S.cfg_bosses_goal) or 0) > 0 then
                    goal_line = string.format(
                        tr("Goal: %d Lights + %d Bosses", "Meta: %d Luces + %d Jefes"),
                        S.cfg_lights_goal,
                        S.cfg_bosses_goal
                    )
                else
                    goal_line = string.format(tr("Showdown Goal: %d Lights", "Meta Showdown: %d Luces"), S.cfg_lights_goal)
                end
                Banner.enqueue(
                    tr("ARCHIPELAGO CONNECTED", "ARCHIPELAGO CONECTADO"),
                    tr("Car: ", "Auto: ") .. tostring(S.cfg_starter_car),
                    goal_line,
                    "info"
                )
            end
            sync_career_unlocks()
            scan_and_send_checks()
        elseif st == "disconnected" then
            if S.ap_active then
                S.ap_active = false
                if S.fn_set_mystery_pickups then
                    pcall(S.fn_set_mystery_pickups, 0)
                end
                sync_lights_display()
                apply_career_event_shuffle()
            end
        elseif st == "error" or st == "refused" then
            Banner.enqueue(
                tr("ARCHIPELAGO ERROR", "ERROR ARCHIPELAGO"),
                tostring(detail),
                tr("Check connection.cfg (F4)", "Revisa connection.cfg (F4)"),
                "trap"
            )
        end
    elseif kind == "ITEM" then
        handle_received_item(tonumber(parts[2]) or 0, tonumber(parts[3]) or 0, parts[4] or "Multiworld")
    elseif kind == "DEATHLINK" then
        if not S.cfg_death_link and S.ap_active then
            return
        end
        local sender = (parts[2] and parts[2] ~= "") and tostring(parts[2]) or "Multiworld"
        local cause = parts[3] or "DeathLink"
        Banner.enqueue("DEATHLINK!", tr("Sent by: ", "Enviado por: ") .. sender, tostring(cause), "trap", 8.5)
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
            if S.current_slot_name ~= "" then
                local prefix = S.current_slot_name .. " sent "
                if string.sub(text, 1, #prefix) == prefix then
                    local rest = string.sub(text, #prefix + 1)
                    local item_txt, target_player = string.match(rest, "^(.-) to (.-) %(")
                    if item_txt and target_player and trim_str(target_player) ~= S.current_slot_name then
                        Banner.enqueue(
                            tr("ITEM SENT!", "OBJETO ENVIADO!"),
                            trim_str(item_txt),
                            tr("To: ", "Para: ") .. trim_str(target_player),
                            "info",
                            nil,
                            true
                        )
                    end
                end
            end
        end
    end
end

local function connect_from_config(manual_trigger)
    if not native_ready or not S or not S.fn_read_config or not S.fn_connect then
        return
    end
    if S.fn_detect_lang then
        local ok_l, detected = pcall(S.fn_detect_lang)
        if ok_l and (detected == "es" or detected == "en") then
            S.lang = detected
        end
    end
    local ok, server, slot, password, auto_conn, dbg_keys = pcall(S.fn_read_config)
    if not ok then
        return
    end
    S.debug_hotkeys_enabled = (dbg_keys == true)
    apply_player_display_name(slot)
    if not manual_trigger and not auto_conn then
        log("auto_connect=0 in connection.cfg (press F4 in-game to connect).")
        return
    end
    log("Connecting to Archipelago server '" .. tostring(server) .. "' as slot '" .. tostring(slot) .. "'...")
    Banner.enqueue(tr("CONNECTING TO ARCHIPELAGO", "CONECTANDO ARCHIPELAGO"), tostring(slot) .. " @ " .. tostring(server), nil, "info")
    pcall(S.fn_connect, server, slot, password)
end

local function is_tutorial_or_demo_video_bit(v)
    local b = tonumber(v)
    if not b then
        return false
    end
    -- Exact 12 tutorial & mode/fan demonstration bits (`0x0001..0x0200`, `0x8000`, `0x10000`),
    -- excluding `end_of_game` (`0x2000`, `0x4000`) and `tier/boss` (`0x0400`, `0x0800`, `0x1000`).
    return (b >= 1 and b <= 512) or b == 32768 or b == 65536
end

local function ensure_singleplayer_wrappers()
    if type(Amax) == "table" then
        if type(Amax.CanShowPreviouslyOnBlur) == "function" and Amax.CanShowPreviouslyOnBlur ~= S.installed_amax_pob then
            S.orig_amax_pob = S.orig_amax_pob or Amax.CanShowPreviouslyOnBlur
            local pob_wrapper = function(...)
                return false
            end
            Amax.CanShowPreviouslyOnBlur = pob_wrapper
            S.installed_amax_pob = pob_wrapper
        end

        if type(Amax.CanPlayGameModeVideo) == "function" and Amax.CanPlayGameModeVideo ~= S.installed_amax_can_play_vid then
            S.orig_amax_can_play_vid = S.orig_amax_can_play_vid or Amax.CanPlayGameModeVideo
            local vid_wrapper = function(video_enum, ...)
                if S and S.ap_active and S.cfg_skip_tutorials and is_tutorial_or_demo_video_bit(video_enum) then
                    if type(Amax.SetVideoPlayedBitInProfile) == "function" then
                        pcall(Amax.SetVideoPlayedBitInProfile, video_enum)
                    end
                    return false
                end
                return S.orig_amax_can_play_vid(video_enum, ...)
            end
            Amax.CanPlayGameModeVideo = vid_wrapper
            S.installed_amax_can_play_vid = vid_wrapper
        end
    end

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

    if type(NetServices) == "table" then
        if type(NetServices.ReadOnlineAccountDetails) == "function"
            and NetServices.ReadOnlineAccountDetails ~= S.installed_net_read_account
        then
            S.orig_net_read_account = S.orig_net_read_account or NetServices.ReadOnlineAccountDetails
            local read_wrapper = function(user_id, pass_id, ...)
                local uid = tonumber(user_id)
                local pid = tonumber(pass_id)
                if uid and uid > 0 and S and S.fn_read_config and S.fn_set_textbox_text then
                    local ok_cfg, server, slot, password = pcall(S.fn_read_config)
                    if ok_cfg then
                        if type(UIButtons) == "table" and type(UIButtons.SetTextBoxLimit) == "function" then
                            pcall(UIButtons.SetTextBoxLimit, uid, 255)
                            if pid and pid > 0 then
                                pcall(UIButtons.SetTextBoxLimit, pid, 255)
                            end
                        end
                        local prefill = trim_str(slot) .. "@" .. trim_str(server)
                        pcall(S.fn_set_textbox_text, uid, prefill, 255)
                        if pid and pid > 0 then
                            pcall(S.fn_set_textbox_text, pid, tostring(password or ""), 255)
                        end
                        S.netlogin_user_id = uid
                        S.netlogin_pass_id = pid
                        S.netlogin_active = true
                        return true
                    end
                end
                return S.orig_net_read_account(user_id, pass_id, ...)
            end
            NetServices.ReadOnlineAccountDetails = read_wrapper
            S.installed_net_read_account = read_wrapper
        end

        if type(NetServices.StoreOnlineAccountDetails) == "function"
            and NetServices.StoreOnlineAccountDetails ~= S.installed_net_store_account
        then
            S.orig_net_store_account = S.orig_net_store_account or NetServices.StoreOnlineAccountDetails
            local wrapper = function(user_arg, pass_arg, ...)
                local raw_u = ""
                local raw_p = ""
                local uid = tonumber(user_arg)
                local pid = tonumber(pass_arg)
                if uid and uid > 0 and S and S.fn_get_textbox_text then
                    local ok_u, tu = pcall(S.fn_get_textbox_text, uid)
                    if ok_u and type(tu) == "string" then
                        raw_u = tu
                    end
                    if pid and pid > 0 then
                        local ok_p, tp = pcall(S.fn_get_textbox_text, pid)
                        if ok_p and type(tp) == "string" then
                            raw_p = tp
                        end
                    end
                else
                    raw_u = tostring(user_arg or "")
                    raw_p = tostring(pass_arg or "")
                end

                local u = trim_str(raw_u)
                if u ~= "" and S and S.fn_connect then
                    local cfg_srv, cfg_slot = "localhost:38281", "Player1"
                    if S.fn_detect_lang then
        local ok_l, detected = pcall(S.fn_detect_lang)
        if ok_l and (detected == "es" or detected == "en") then
            S.lang = detected
        end
    end
    if S.fn_read_config then
                        local ok_c, rs, rsl = pcall(S.fn_read_config)
                        if ok_c then
                            cfg_srv = trim_str(rs) ~= "" and trim_str(rs) or cfg_srv
                            cfg_slot = trim_str(rsl) ~= "" and trim_str(rsl) or cfg_slot
                        end
                    end

                    local slot_part, host_part = string.match(u, "^(.-)@(.+)$")
                    if slot_part and host_part then
                        slot_part = trim_str(slot_part)
                        host_part = trim_str(host_part)
                        if slot_part == "" then
                            slot_part = cfg_slot
                        end
                        if host_part == "" then
                            host_part = cfg_srv
                        end
                    elseif string.find(u, ":", 1, true) then
                        slot_part = cfg_slot
                        host_part = u
                    else
                        slot_part = u
                        host_part = cfg_srv
                    end

                    local clean_pass = trim_str(raw_p)
                    if clean_pass == "-" or clean_pass == "none" then
                        clean_pass = ""
                    end

                    log("NetLogin Archipelago connect -> slot='" .. slot_part .. "' server='" .. host_part .. "'")
                    if S.fn_save_config then
                        pcall(S.fn_save_config, host_part, slot_part, clean_pass, true, S.debug_hotkeys_enabled)
                    end
                    S.auto_connect_attempted = true
                    S.suppress_demonware_connect = true
                    apply_player_display_name(slot_part)
                    Banner.enqueue(tr("CONNECTING TO ARCHIPELAGO", "CONECTANDO ARCHIPELAGO"), slot_part .. " @ " .. host_part, nil, "info")
                    pcall(S.fn_connect, host_part, slot_part, clean_pass)
                    return true
                end
                return S.orig_net_store_account(user_arg, pass_arg, ...)
            end
            NetServices.StoreOnlineAccountDetails = wrapper
            S.installed_net_store_account = wrapper
        end
    end
end

local function close_netlogin_overlay(callback_arg)
    if S then
        S.netlogin_active = false
        S.suppress_demonware_connect = false
    end
    local boot_cb = nil
    if type(Boot_CallbackConnection) == "function" then
        if callback_arg == Boot_CallbackConnection then
            boot_cb = Boot_CallbackConnection
        elseif type(UIGlobals) == "table"
            and type(UIGlobals.server_connection) == "table"
            and UIGlobals.server_connection.callback == Boot_CallbackConnection
        then
            boot_cb = Boot_CallbackConnection
        end
    end
    if type(UIGlobals) == "table" then
        UIGlobals.NetAccountActive = false
        if type(UIGlobals.server_connection) == "table" then
            UIGlobals.server_connection.active = false
            UIGlobals.server_connection.callback = nil
        end
    end
    local closed_sub = false
    if type(EndScreen) == "function"
        and type(UIEnums) == "table"
        and type(UIEnums.Context) == "table"
        and UIEnums.Context.Subscreen2
    then
        local is_sub = true
        if type(UIScreen) == "table" and type(UIScreen.IsContextActive) == "function" then
            local ok_act, act = pcall(UIScreen.IsContextActive, UIEnums.Context.Subscreen2)
            if ok_act then
                is_sub = (act == true)
            end
        end
        if is_sub then
            pcall(EndScreen, UIEnums.Context.Subscreen2)
            closed_sub = true
        end
    end
    if boot_cb then
        pcall(boot_cb, false)
    elseif not closed_sub and type(GoScreen) == "function" then
        pcall(GoScreen, "SinglePlayer\\SpMain.lua")
    end
    Banner.set_menu_ready(true)
    refresh_status_bar_profile_name()
end

local function ensure_net_service_wrapper()
    if not S then
        return
    end
    if type(net_StartServiceConnection) == "function" and net_StartServiceConnection ~= S.installed_net_start_conn then
        S.orig_net_start_conn = S.orig_net_start_conn or net_StartServiceConnection
        local start_wrapper = function(online_mode, callback, ...)
            if S and S.suppress_demonware_connect then
                log("Suppressed vanilla Demonware net_StartServiceConnection after Archipelago NetLogin.")
                close_netlogin_overlay(callback)
                return
            end
            return S.orig_net_start_conn(online_mode, callback, ...)
        end
        net_StartServiceConnection = start_wrapper
        S.installed_net_start_conn = start_wrapper
    end
end

local function setup_netlogin_screen_hooks()
    if not S then
        return
    end
    local uid = (type(GUI) == "table" and tonumber(GUI.username_id)) or nil
    local pid = (type(GUI) == "table" and tonumber(GUI.password_id)) or nil
    if (not uid or uid <= 0)
        and type(UIButtons) == "table"
        and type(UIButtons.FindChildByName) == "function"
        and type(SCUI) == "table"
        and type(SCUI.name_to_id) == "table"
    then
        if SCUI.name_to_id.username_node then
            local ok_u, found_u = pcall(UIButtons.FindChildByName, SCUI.name_to_id.username_node, "textbox")
            if ok_u then
                uid = tonumber(found_u)
            end
        end
        if SCUI.name_to_id.password_node then
            local ok_p, found_p = pcall(UIButtons.FindChildByName, SCUI.name_to_id.password_node, "textbox")
            if ok_p then
                pid = tonumber(found_p)
            end
        end
    end

    if uid and uid > 0 then
        S.netlogin_user_id = uid
        S.netlogin_pass_id = pid
        S.netlogin_active = true
        if type(UIButtons) == "table" and type(UIButtons.SetTextBoxLimit) == "function" then
            pcall(UIButtons.SetTextBoxLimit, uid, 255)
            if pid and pid > 0 then
                pcall(UIButtons.SetTextBoxLimit, pid, 255)
            end
        end
        if S.fn_get_textbox_text and S.fn_set_textbox_text and S.fn_read_config then
            local ok_cur, cur_txt = pcall(S.fn_get_textbox_text, uid)
            if (not ok_cur or trim_str(cur_txt) == "" or not string.find(tostring(cur_txt), "@", 1, true)) then
                local ok_cfg, server, slot, password = pcall(S.fn_read_config)
                if ok_cfg then
                    pcall(S.fn_set_textbox_text, uid, trim_str(slot) .. "@" .. trim_str(server), 255)
                    if pid and pid > 0 then
                        pcall(S.fn_set_textbox_text, pid, tostring(password or ""), 255)
                    end
                end
            end
        end
    end

    if type(NetLogin_Login) == "function" and NetLogin_Login ~= S.installed_netlogin_login then
        local orig_login = NetLogin_Login
        local login_wrapper = function(...)
            local cur_uid = (type(GUI) == "table" and tonumber(GUI.username_id)) or S.netlogin_user_id
            local cur_pid = (type(GUI) == "table" and tonumber(GUI.password_id)) or S.netlogin_pass_id
            if cur_uid and cur_uid > 0 and type(NetServices) == "table" and type(NetServices.StoreOnlineAccountDetails) == "function" then
                local ok_store, stored = pcall(NetServices.StoreOnlineAccountDetails, cur_uid, cur_pid)
                if ok_store and stored == true then
                    close_netlogin_overlay()
                    return
                end
            end
            return orig_login(...)
        end
        NetLogin_Login = login_wrapper
        S.installed_netlogin_login = login_wrapper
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
        Banner.enqueue(
            tr("ARCHIPELAGO TRAP!", "TRAMPA ARCHIPELAGO!"),
            tr("Enemy Shock Field", "Campo de Rayo Enemigo"),
            tr("Watch the road ahead!", "Cuidado adelante en la pista!"),
            "trap"
        )
    end

    if S.fn_key_pressed(0x75) and S.fn_phantom_ram then
        local ok, res = pcall(S.fn_phantom_ram, p_idx, 35)
        log("Hotkey [F6] -> Phantom Ram + Flip (-35% HP) on veh " .. tostring(p_idx) .. " (res=" .. tostring(ok and res) .. ")")
        Banner.enqueue(
            tr("ARCHIPELAGO TRAP!", "TRAMPA ARCHIPELAGO!"),
            "Phantom Ram!",
            tr("Ghost impact (-35% HP)!", "Impacto fantasma (-35% HP)!"),
            "trap"
        )
    end

    if S.fn_key_pressed(0x76) and S.fn_one_hit then
        local ok, res = pcall(S.fn_one_hit, p_idx)
        log("Hotkey [F7] -> 1-Hit Critical HP Trap on veh " .. tostring(p_idx) .. " (res=" .. tostring(ok and res) .. ")")
        Banner.enqueue(
            tr("CRITICAL TRAP!", "TRAMPA CRITICA!"),
            tr("Car at 1-Hit HP!", "Auto a 1-Hit de Vida!"),
            tr("Any scratch will wreck you!", "Cualquier roce te destruye!"),
            "trap"
        )
    end

    if S.fn_key_pressed(0x77) and S.fn_speed_brake then
        local ok, res = pcall(S.fn_speed_brake, p_idx)
        log("Hotkey [F8] -> Speed Brake Trap on veh " .. tostring(p_idx) .. " (res=" .. tostring(ok and res) .. ")")
        Banner.enqueue(
            tr("ARCHIPELAGO TRAP!", "TRAMPA ARCHIPELAGO!"),
            "Speed Brake!",
            tr("Reverse nitro airbrake!", "Frenazo de nitro hacia atras!"),
            "trap"
        )
    end

    if S.fn_key_pressed(0x78) and S.fn_set_powerup_enabled then
        S.bolt_debug_toggle = not S.bolt_debug_toggle
        local ok, res = pcall(S.fn_set_powerup_enabled, "bolt", S.bolt_debug_toggle)
        log("Hotkey [F9] -> Bolt Unlocked=" .. tostring(S.bolt_debug_toggle) .. " (res=" .. tostring(ok and res) .. ")")
        if S.bolt_debug_toggle then
            Banner.enqueue(
                tr("ITEM RECEIVED!", "OBJETO RECIBIDO!"),
                tr("Power-up: Bolt", "Potenciador: Proyectil"),
                tr("Now available to pick up and fire!", "Ya puedes recogerlo y usarlo!"),
                "progression"
            )
        else
            Banner.enqueue(
                tr("POWER-UP LOCKED", "POTENCIADOR BLOQUEADO"),
                tr("Power-up: Bolt", "Potenciador: Proyectil"),
                tr("Locked and cleared from car!", "Bloqueado y retirado del auto!"),
                "useful"
            )
        end
    end

    if S.fn_key_pressed(0x79) and S.fn_set_max_item_slots then
        S.current_max_slots = (S.current_max_slots % 3) + 1
        local ok, applied = pcall(S.fn_set_max_item_slots, S.current_max_slots)
        log("Hotkey [F10] -> Max Item Slots=" .. tostring(ok and applied) .. "/3")
        Banner.enqueue(
            tr("INVENTORY SLOTS", "SLOTS DE INVENTARIO"),
            tr("Current capacity: ", "Capacidad actual: ") .. tostring(S.current_max_slots) .. " / 3 Slots",
            "Progressive Item Slot",
            "progression"
        )
    end

    if S.fn_key_pressed(0x7A) and S.fn_wreck_vehicle then
        S.suppress_outgoing_deathlink = true
        log("Hotkey [F11] -> Incoming DeathLink Wreck test on veh " .. tostring(p_idx))
        Banner.enqueue(
            "DEATHLINK!",
            tr("Instant Wreck", "Destruccion Instantanea"),
            tr("Sent from the multiworld", "Enviado desde el multiworld"),
            "trap",
            8.5
        )
        pcall(S.fn_wreck_vehicle, p_idx)
    end

    if S.fn_key_pressed(0x7B) and S.fn_mine_blast then
        local ok, res = pcall(S.fn_mine_blast, p_idx, 14)
        log("Hotkey [F12] -> Spawn 3D Enemy Mine (14m ahead) vs veh " .. tostring(p_idx) .. " (res=" .. tostring(ok and res) .. ")")
        Banner.enqueue(
            tr("ARCHIPELAGO TRAP!", "TRAMPA ARCHIPELAGO!"),
            tr("Surprise Mine!", "Mina Sorpresa!"),
            tr("Mine planted right ahead!", "Mina plantada en tu cara!"),
            "trap"
        )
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

    if S.netlogin_active and S.fn_get_textbox_text and S.netlogin_user_id then
        ensure_net_service_wrapper()
        if type(NetLogin_Login) == "function" and NetLogin_Login ~= S.installed_netlogin_login then
            setup_netlogin_screen_hooks()
        end
        local ok_fit, txt = pcall(S.fn_get_textbox_text, S.netlogin_user_id)
        if not ok_fit or txt == nil then
            S.netlogin_active = false
        elseif S.netlogin_pass_id and S.netlogin_pass_id > 0 then
            pcall(S.fn_get_textbox_text, S.netlogin_pass_id)
        end
    end

    tick_pending_traps(dt)
    tick_pending_assists(dt)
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
            S.loading_into_race = false
            S.race_active_timer = 0.0
            Banner.set_hud_ready(false)
            log("Race ended (flow msg=" .. tostring(msg) .. ")")
            scan_and_send_checks()
        end
    end
end

local function resolve_garage_context_tables()
    if type(GUI) == "table" and GUI.carousel_branch == "Garage" then
        return GUI, SCUI, nil
    end
    local ctx = nil
    if type(UIScreen) == "table" and type(UIScreen.Context) == "function" then
        local ok_c, c = pcall(UIScreen.Context)
        if ok_c then
            ctx = c
        end
    end
    if type(ContextTable) == "table" then
        if ctx ~= nil and type(ContextTable[ctx]) == "table" then
            local g = ContextTable[ctx].GUI
            if type(g) == "table" and g.carousel_branch == "Garage" then
                return g, ContextTable[ctx].SCUI, ctx
            end
        end
        for k, entry in pairs(ContextTable) do
            if type(entry) == "table" and type(entry.GUI) == "table" and entry.GUI.carousel_branch == "Garage" then
                return entry.GUI, entry.SCUI, k
            end
        end
    end
    if type(GetActiveGUI) == "function" then
        local ok_g, g = pcall(GetActiveGUI)
        if ok_g and type(g) == "table" and g.carousel_branch == "Garage" then
            local sc = nil
            if type(GetActiveSCUI) == "function" then
                local ok_s, s = pcall(GetActiveSCUI)
                if ok_s then
                    sc = s
                end
            end
            return g, sc, ctx
        end
    end
    return nil, nil, nil
end

local function patch_garage_boss_mods()
    ensure_state()
    if not S or not S.ap_active then
        return
    end
    local gui_tbl, scui_tbl, ctx = resolve_garage_context_tables()
    if type(gui_tbl) ~= "table" or gui_tbl.is_multiplayer == true or gui_tbl._ap_mods_patched == true then
        return
    end
    if type(gui_tbl.garage) ~= "table" or type(gui_tbl.garage.boss_mods) ~= "table" then
        return
    end
    gui_tbl._ap_mods_patched = true

    -- Sanitize equipped mod in profile before Garage.PostInit reads `SP_EquippedAbility()`
    if type(GameProfile) == "table" and type(GameProfile.SP_EquippedAbility) == "function" then
        local ok_eq, eq_ab = pcall(GameProfile.SP_EquippedAbility)
        if ok_eq and type(eq_ab) == "number" and eq_ab >= 0 and S.unlocked_mods[eq_ab] ~= true then
            pcall(GameProfile.SP_EquippedAbility, -1)
        end
    end

    -- Vanilla `Shared\Garage.lua` (`Init` PC 472..510) ties `GUI.garage.boss_mods[i].unlocked` to `v.unlocked`
    -- of the Boss Car (`GameData.GetVehicle(k).ability`), granting a Boss's Mod whenever you own their Boss Car
    -- and ignoring standalone Boss Mod unlocks! Rebuild `boss_mods*` strictly from `S.unlocked_mods`!
    local bm = gui_tbl.garage.boss_mods

    local bm_unl = {}
    local bm_unl_inv = {}
    for idx = 1, #bm do
        local entry = bm[idx]
        if type(entry) == "table" and type(entry.type) == "number" then
            local is_unl = (S.unlocked_mods[entry.type] == true)
            entry.unlocked = is_unl
            if is_unl then
                bm_unl[#bm_unl + 1] = idx
                bm_unl_inv[idx] = #bm_unl
            end
        end
    end
    gui_tbl.garage.boss_mods_unlocked = bm_unl
    gui_tbl.garage.boss_mods_unlocked_inv = bm_unl_inv

    local mode_allows_mods = (not gui_tbl.is_sp_event)
        or (type(gui_tbl.sp_event_info) == "table"
            and (gui_tbl.sp_event_info.kind == "race" or gui_tbl.sp_event_info.kind == "boss"))

    local restored_ctx = false
    if GUI == nil and ctx ~= nil and type(SetContextTable) == "function" then
        pcall(SetContextTable, ctx)
        restored_ctx = true
    end

    if #bm_unl > 0 and mode_allows_mods then
        gui_tbl.enable_boss_mods = true
        -- If the player owned 0 Boss Cars, vanilla `Garage.Init` (PC 606..668) skipped creating the RB button & icon;
        -- create them identically here so `Garage.PostInit` has `GUI.boss_mod_icon_id` ready!
        if (tonumber(gui_tbl.boss_mod_icon_id) or -1) == -1
            and type(SetupScreenTitle) == "function"
            and type(UIText) == "table"
            and type(scui_tbl) == "table"
            and type(scui_tbl.name_to_id) == "table"
            and type(scui_tbl.elements) == "table"
            and type(scui_tbl.name_to_index) == "table"
            and type(UIButtons) == "table"
            and type(UIEnums) == "table"
            and type(UIEnums.Justify) == "table"
        then
            local rb_id = scui_tbl.name_to_id.boss_mod_loadout_rb
            pcall(
                SetupScreenTitle,
                UIText.SP_GARAGE_MOD_LOADOUT,
                scui_tbl.name_to_id.mod_title_dummy,
                nil,
                nil,
                5,
                nil,
                true,
                0.75
            )
            if rb_id then
                pcall(UIButtons.SetActive, rb_id, true)
                local ok_t, title_id = pcall(
                    SetupScreenTitle,
                    UIText.SP_GARAGE_MOD_LOADOUT,
                    rb_id,
                    nil,
                    nil,
                    0,
                    UIEnums.Justify.BottomRight,
                    true
                )
                local elem_idx = scui_tbl.name_to_index._boss_mod_loadout_icon
                if ok_t and title_id and elem_idx and scui_tbl.elements[elem_idx] then
                    local ok_b, icon_id = pcall(UIButtons.AddButton, scui_tbl.elements[elem_idx])
                    if ok_b and icon_id then
                        gui_tbl.boss_mod_icon_id = icon_id
                        pcall(UIButtons.SetParent, icon_id, title_id, UIEnums.Justify.BottomCentre)
                    end
                end
            end
        end
    else
        gui_tbl.enable_boss_mods = false
        if type(UIButtons) == "table" and type(UIButtons.SetActive) == "function" then
            if type(scui_tbl) == "table" and type(scui_tbl.name_to_id) == "table" then
                if scui_tbl.name_to_id.boss_mod_loadout_rb then
                    pcall(UIButtons.SetActive, scui_tbl.name_to_id.boss_mod_loadout_rb, false)
                end
                if scui_tbl.name_to_id.mod_title_dummy then
                    pcall(UIButtons.SetActive, scui_tbl.name_to_id.mod_title_dummy, false)
                end
            end
            if (tonumber(gui_tbl.boss_mod_icon_id) or -1) ~= -1 then
                pcall(UIButtons.SetActive, gui_tbl.boss_mod_icon_id, false)
            end
        end
    end

    if restored_ctx and type(ResetContextTable) == "function" then
        pcall(ResetContextTable)
    end
    log("Patched SinglePlayer Garage Boss Mods from Archipelago inventory (unlocked=" .. tostring(#bm_unl) .. ").")
end

local function ensure_hooks()
    ensure_state()
    ensure_singleplayer_wrappers()
    ensure_net_service_wrapper()
    if not S.init_hook_installed and type(Init_Wrapper) == "function" then
        S.init_hook_installed = true
        local orig_init = Init_Wrapper
        Init_Wrapper = function(...)
            local ok, r = pcall(orig_init, ...)
            pcall(patch_garage_boss_mods)
            if not ok then
                error(r, 0)
            end
            return r
        end
    end
    if not S.postinit_hook_installed and type(PostInit_Wrapper) == "function" then
        S.postinit_hook_installed = true
        local orig_postinit = PostInit_Wrapper
        PostInit_Wrapper = function(...)
            pcall(patch_garage_boss_mods)
            return orig_postinit(...)
        end
    end
    if not S.frame_hook_installed and type(FrameUpdate_Wrapper) == "function" then
        S.frame_hook_installed = true
        local orig_frame = FrameUpdate_Wrapper
        FrameUpdate_Wrapper = function(...)
            local ok, r = pcall(orig_frame, ...)
            pcall(on_frame_tick)
            if not ok then
                error(r, 0)
            end
            return r
        end
    end
    if not S.msg_hook_installed and type(MessageUpdate_Wrapper) == "function" then
        S.msg_hook_installed = true
        local orig_msg = MessageUpdate_Wrapper
        MessageUpdate_Wrapper = function(msg, ...)
            pcall(on_ui_message, msg)
            return orig_msg(msg, ...)
        end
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
    if s == "" or s == "endscreen" or string.find(s, "popup", 1, true) then
        return false
    end
    if string.sub(s, 1, 8) == "loading\\" or string.sub(s, 1, 6) == "intro\\" or string.sub(s, 1, 8) == "profile\\" then
        return false
    end
    if string.sub(s, 1, 7) == "ingame\\" then
        return false
    end
    -- Skip post-race in-game overlays (`SinglePlayer\Ingame\...`, e.g. `SpFinished.lua` & `SpRaceAwards.lua`),
    -- movie screens, and transient unlock pass-throughs so notifications never collide with overlay UI gadget pools
    -- and instead display cleanly once back on real menu screens (`SpEventSelect.lua` / `SpMain.lua`)!
    if string.sub(s, 1, 20) == "singleplayer\\ingame\\"
        or s == "singleplayer\\spmoviescreen.lua"
        or s == "shared\\unlocks.lua"
        or s == "multiplayer\\ingame\\mpunlocks.lua"
    then
        return false
    end
    return true
end

local function handle_screen_transition(screen, phase, nav_kind)
    ensure_hooks()
    local s = string.lower(tostring(screen or ""))
    if phase == "pre" then
        if s == "endscreen" then
            if #S.screen_stack > 1 then
                S.screen_stack[#S.screen_stack] = nil
            end
        elseif s ~= "" then
            if nav_kind == "push" then
                S.screen_stack[#S.screen_stack + 1] = s
            else
                S.screen_stack = { s }
            end
        end
    end
    local is_ingame = string.sub(s, 1, 7) == "ingame\\"

    if s == "account\\netlogin.lua" and phase == "post" then
        setup_netlogin_screen_hooks()
    elseif s ~= "account\\netlogin.lua" and phase == "pre" and not string.find(s, "popup", 1, true) then
        S.netlogin_active = false
    end

    if phase == "post" and not is_ingame then
        refresh_status_bar_profile_name()
    end

    if not S.auto_connect_attempted and phase == "post" then
        if s == "singleplayer\\spmain.lua" or s == "intro\\startscreen.lua" then
            S.auto_connect_attempted = true
            connect_from_config(false)
        end
    end

    if s == "loading\\loadingspgame.lua" or s == "ingame\\introvista.lua" then
        S.loading_into_race = true
    end

    if (s == "ingame\\introrace.lua" or s == "ingame\\hud.lua") and not S.in_race then
        S.in_race = true
        S.loading_into_race = false
        S.race_active_timer = 0.0
        S.suppress_outgoing_deathlink = false
        update_current_active_sp_event()
        get_player_vehicle_idx()
        if S.ap_active then
            apply_powerup_and_slot_locks()
        end
        log("Entered active race (" .. tostring(screen) .. ")")
    elseif not is_ingame and s ~= "endscreen" and s ~= "loading\\loadingspgame.lua" then
        S.loading_into_race = false
        if S.in_race then
            S.in_race = false
            S.race_active_timer = 0.0
            Banner.set_hud_ready(false)
            log("Left active race -> " .. tostring(screen))
        end
    end

    if s == "ingame\\hud.lua" and phase == "post" then
        get_player_vehicle_idx()
        if S.ap_active then
            apply_powerup_and_slot_locks()
        end
        Banner.drop()
        Banner.set_hud_ready(true)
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

    -- Drop active banner gadgets on ANY screen push/pop (including `EndScreen` & popups!)
    -- so `Blur.exe` never recycles our `UIButtons` integer IDs into underlying screen widgets,
    -- and restore `menu_ready` for the underlying screen when a pushed overlay pops via `EndScreen`!
    if s == "endscreen" then
        if S.in_race then
            if phase == "post" then
                Banner.refresh_strings()
            end
        else
            Banner.drop()
            if phase == "post" then
                local top_s = S.screen_stack[#S.screen_stack] or ""
                Banner.set_menu_ready(is_menu_toast_screen(top_s))
            end
        end
    elseif not is_ingame then
        if phase == "pre" then
            Banner.set_menu_ready(false)
        elseif phase == "post" then
            Banner.set_menu_ready(is_menu_toast_screen(s))
        end
    elseif s == "ingame\\paused.lua" and phase == "pre" then
        Banner.set_hud_ready(false)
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
    handle_screen_transition(screen, "pre", "go")
end

function M.PushScreen(screen, _opts)
    handle_screen_transition(screen, "pre", "push")
end

function M.Post_GoScreen(screen, _opts)
    handle_screen_transition(screen, "post", "go")
end

function M.Post_PushScreen(screen, _opts)
    handle_screen_transition(screen, "post", "push")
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
