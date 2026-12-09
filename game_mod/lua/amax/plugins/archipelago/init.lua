-- apBlur Phase 0/1 Probe & Core Plugin (amax/plugins/archipelago/init.lua)
-- Captures full SinglePlayer API & catalog via print_api() -> stdout (tools/run_blur_debug.py).

local M = {
    info = {
        name = "Archipelago",
        description = "Blur x Archipelago Randomizer integration & runtime probe",
        version = 0.1,
    },
}

local dumped_globals = false
local dumped_sp_data = false

local function log(msg)
    if type(print_api) == "function" then
        print_api("[apBlur] " .. tostring(msg))
    end
end

local function serialize_value(val, depth, max_depth)
    depth = depth or 0
    max_depth = max_depth or 5
    local t = type(val)
    if t == "string" then
        return string.format("%q", val)
    elseif t == "number" or t == "boolean" or t == "nil" then
        return tostring(val)
    elseif t ~= "table" then
        return "<" .. t .. ">"
    end
    if depth >= max_depth then
        return "{...}"
    end
    local parts = {}
    for k, v in pairs(val) do
        parts[#parts + 1] = "[" .. serialize_value(k, depth + 1, max_depth) .. "]=" .. serialize_value(v, depth + 1, max_depth)
    end
    return "{" .. table.concat(parts, ", ") .. "}"
end

local function dump_table_keys(label, tbl)
    if type(tbl) ~= "table" then
        log(label .. " = " .. type(tbl))
        return
    end
    local keys = {}
    for k, v in pairs(tbl) do
        keys[#keys + 1] = tostring(k) .. "(" .. type(v) .. ")"
    end
    table.sort(keys)
    log(label .. " [" .. tostring(#keys) .. " entries]: " .. table.concat(keys, ", "))
end

local function probe_call(label, fn, ...)
    if type(fn) ~= "function" then
        return nil
    end
    local ok, res = pcall(fn, ...)
    if not ok then
        log("CALL " .. label .. " ERROR -> " .. tostring(res))
        return nil
    end
    if res ~= nil then
        log("CALL " .. label .. " OK -> " .. serialize_value(res, 0, 5))
    end
    return res
end

local function run_initial_probe()
    if dumped_globals then
        return
    end
    dumped_globals = true
    log("=== Phase 0 Runtime Global API Probe ===")
    dump_table_keys("_G", _G)
    dump_table_keys("SinglePlayer", SinglePlayer)
    dump_table_keys("GameData", GameData)
    dump_table_keys("GameProfile", GameProfile)
    dump_table_keys("Profile", Profile)
    dump_table_keys("Amax", Amax)
    dump_table_keys("NetServices", NetServices)
    dump_table_keys("UIButtons", UIButtons)
    dump_table_keys("UISystem", UISystem)
    dump_table_keys("UIGlobals", UIGlobals)
    dump_table_keys("UIEnums", UIEnums)
end

local function run_singleplayer_probe(screen)
    if dumped_sp_data or type(SinglePlayer) ~= "table" then
        return
    end
    local s = string.lower(tostring(screen or ""))
    if not string.find(s, "singleplayer", 1, true)
        and not string.find(s, "sptier", 1, true)
        and not string.find(s, "spmain", 1, true)
        and not string.find(s, "spevent", 1, true)
    then
        return
    end
    dumped_sp_data = true
    log("=== Phase 0 SinglePlayer Full Catalog Probe on " .. tostring(screen) .. " ===")

    probe_call("SinglePlayer.GameInfo()", SinglePlayer.GameInfo)
    local tiers = probe_call("SinglePlayer.TierInfo()", SinglePlayer.TierInfo)
    if type(tiers) == "table" then
        for t_idx, tier_tbl in ipairs(tiers) do
            if type(tier_tbl) == "table" and type(tier_tbl.events) == "table" then
                for e_idx, ev_id in ipairs(tier_tbl.events) do
                    probe_call(
                        string.format("SinglePlayer.EventInfo(T%dE%d=%d)", t_idx, e_idx, ev_id),
                        SinglePlayer.EventInfo,
                        ev_id
                    )
                end
            end
        end
    end

    local vehicles = probe_call("SinglePlayer.VehicleInfo()", SinglePlayer.VehicleInfo)
    if type(vehicles) == "table" and type(Amax) == "table" then
        for vid, _ in pairs(vehicles) do
            probe_call("Amax.GetVehicleByID(" .. tostring(vid) .. ")", Amax.GetVehicleByID, vid)
            if type(GameData) == "table" and type(GameData.GetVehicle) == "function" then
                probe_call("GameData.GetVehicle(" .. tostring(vid) .. ")", GameData.GetVehicle, vid)
            end
        end
    end

    local bosses = probe_call("SinglePlayer.BossInfo()", SinglePlayer.BossInfo)
    if type(bosses) == "table" then
        for _, b in ipairs(bosses) do
            if type(b) == "table" and type(b.vehicle_ability) == "number" and b.vehicle_ability >= 0 then
                probe_call("SinglePlayer.ModInfo(" .. tostring(b.vehicle_ability) .. ")", SinglePlayer.ModInfo, b.vehicle_ability)
            end
        end
    end
    probe_call("SinglePlayer.RankInfo()", SinglePlayer.RankInfo)
    log("=== End of SinglePlayer Full Catalog Probe ===")
end

function M.GoScreen(screen, _opts)
    run_initial_probe()
    log("GoScreen -> " .. tostring(screen))
    run_singleplayer_probe(screen)
end

M.PushScreen = M.GoScreen

function M.init()
    log("apBlur Plugin initialized (v" .. tostring(M.info.version) .. ")")
    return true
end

return M
