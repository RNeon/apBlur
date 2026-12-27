-- apBlur Unified Dynamic Notification Banner (amax/plugins/archipelago/hud_banner.lua)
-- Unified sleek 2D translucent card (`Panel._2DAA`, `Layer.TOP`) with custom Archipelago icons
-- across BOTH Menus/Post-Race screens AND active Races, enhanced in-race with Blur's native
-- swirl trail (`estela`: `shp_FanSwirlWin` / `shp_FanSwirlFail`) via `PrivateTimeLineActive`.
--
-- DUAL-VM SAFETY: Zero tables are allocated at module load time (apart from the returned `Banner`
-- module function table); all runtime tables live inside `B`, allocated lazily inside `Blur.exe`.

local Banner = {}

-- Scalar layout constants (`640x480` aspect-corrected virtual canvas, `TopLeft` anchored)
-- Menus / Post-Race stay top-left below the status bar; Active Races sit bottom-left matching
-- the original `ViewportId3d` (`POS_X=-4.5, POS_Y=8.0`) & `shp_FanSwirl` (`SW_X=-44, SW_Y=124`) spot!
local MENU_CARD_POS_X, MENU_CARD_POS_Y = 20.0, 52.0
local HUD_CARD_POS_X, HUD_CARD_POS_Y = 12.0, 352.0
local CARD_PAD_Y = 7.0
local CARD_ACCENT_W = 4.0
local ICON_OFFSET_X = 11.0
local ICON_SIZE = 38.0
local TEXT_OFFSET_X = 58.0
local CARD_RIGHT_PAD = 14.0
local CARD_TITLE_H = 15.5
local CARD_SUB_H = 12.5
local CARD_LINE_GAP = 15.5
local CARD_MIN_H = 52.0
local CARD_WIDTH_MIN = 256.0
local CARD_WIDTH_MAX = 490.0
local CARD_SLIDE_DIST = 300.0
local INFO_LINES = 2

-- In-race swirl trail (`estela`) coordinates in `HUD.ViewportId[1]`
local SW_X, SW_Y, SW_SCALE = -44.0, 124.0, 1.22
local SWIRL_LEN = 3.2

-- Timing constants
local HOLD, SLIDE = 5.2, 0.7
local HUD_START_DELAY = 1.4
local MENU_START_DELAY = 0.55

-- 4 rotating banks of 3 dynamic string store slots (`STR_90..101`)
local STR_BASE_SLOT = 90
local STR_BANK_COUNT = 4

-- Lazy runtime state (allocated strictly inside `Blur.exe`'s Lua VM)
local B = nil
local fn_texture_loader_pending = nil

local function ensure_banner()
    if B then
        if fn_texture_loader_pending and not B.fn_ensure_textures then
            B.fn_ensure_textures = fn_texture_loader_pending
        end
        return B
    end
    B = {
        clock = 0.0,
        last_os_clock = nil,
        hud_ready = false,
        menu_ready = false,
        hud_intro_until = 0.0,
        menu_intro_until = 0.0,
        str_bank_idx = 0,
        refresh_frame_counter = 0,
        fn_ensure_textures = fn_texture_loader_pending,
        gadgets = nil,
        queue = {},
        q_head = 1,
        q_tail = 0,
        flicker = {
            0.00, 0.0,
            0.05, 0.75,
            0.10, 0.15,
            0.18, 0.95,
            0.24, 0.35,
            0.34, 1.0,
        },
        colours = {
            progression = "!255 255 195 30",  -- Warm Gold
            useful      = "!255 12 180 255",  -- Neon Blur Cyan
            trap        = "!255 255 45 55",   -- Danger Red
            info        = "!255 170 110 255", -- Archipelago Purple
        },
        sound_by_kind = {
            progression = "BossDemandComplete",
            useful      = "BankFan",
            trap        = "FanDemandFail",
            info        = "Forward",
        },
    }
    return B
end

function Banner.set_texture_loader(fn)
    fn_texture_loader_pending = fn
    if B then
        B.fn_ensure_textures = fn
    end
end

local function deactivate_gadgets(g)
    if not g or type(UIButtons) ~= "table" or type(UIButtons.SetActive) ~= "function" then
        return
    end
    if g.swirls then
        for i = 1, #g.swirls do
            local sw = g.swirls[i]
            if sw and sw.id then
                pcall(UIButtons.SetActive, sw.id, false)
                sw.t0 = nil
            end
        end
    end
    if g.icons then
        for _, ic_id in pairs(g.icons) do
            if ic_id then
                pcall(UIButtons.SetActive, ic_id, false)
            end
        end
    end
    if g.accent then
        pcall(UIButtons.SetActive, g.accent, false)
    end
    if g.bg then
        pcall(UIButtons.SetActive, g.bg, false)
    end
    if g.txt then
        pcall(UIButtons.SetActive, g.txt, false)
    end
    if g.info then
        for i = 1, INFO_LINES do
            if g.info[i] then
                pcall(UIButtons.SetActive, g.info[i], false)
            end
        end
    end
end

local function resolve_dyn_tex_id(slot_name)
    if type(UIEnums) == "table" and type(UIEnums.TextureType) == "table" then
        local tid = UIEnums.TextureType[slot_name]
        if type(tid) == "number" then
            return tid
        end
    end
    return nil
end

local function make_card_rect(layer, panel, justify, x, y, w, h, col, white_tex_id)
    local def = {
        type = UIEnums.ButtonTypes.GRAPHIC,
        layer = layer,
        panel = panel,
        justify = justify,
        parent_attach = justify,
        pos = { x = x, y = y, z = 0.0 },
        size = { x = w, y = h, z = 0.0 },
        colour_style = col,
        textures = {
            {
                name = white_tex_id,
                pos = { u = 0.0, v = 0.0 },
                size = { u = 1.0, v = 1.0 },
            },
        },
    }
    if not white_tex_id and type(UIEnums.EffectIndex) == "table" and UIEnums.EffectIndex.OneColour then
        def.effect_index = UIEnums.EffectIndex.OneColour
    end
    local id = UIButtons.AddButton(def)
    if id then
        pcall(UIButtons.SetActive, id, false)
    end
    return id
end

local function make_card_icon(layer, panel, justify, x, y, sz, tex_id, col)
    if not tex_id then
        return nil
    end
    local id = UIButtons.AddButton({
        type = UIEnums.ButtonTypes.GRAPHIC,
        layer = layer,
        panel = panel,
        justify = justify,
        parent_attach = justify,
        pos = { x = x, y = y, z = 0.0 },
        size = { x = sz, y = sz, z = 0.0 },
        colour_style = col or "!255 255 255 255",
        textures = {
            {
                name = tex_id,
                pos = { u = 0.0, v = 0.0 },
                size = { u = 1.0, v = 1.0 },
            },
        },
    })
    if id then
        pcall(UIButtons.SetActive, id, false)
    end
    return id
end

local function make_card_text(layer, panel, justify, x, y, font_h, col)
    local default_txt = (type(UIText) == "table" and (UIText.CMN_NOWT or UIText.CMN_INTERNAL_USE)) or nil
    local id = UIButtons.AddButton({
        type = UIEnums.ButtonTypes.TEXT,
        layer = layer,
        panel = panel,
        justify = justify,
        parent_attach = justify,
        pos = { x = x, y = y, z = 0.0 },
        size = { x = 0.0, y = font_h, z = 0.0 },
        colour_style = col,
        text = default_txt,
    })
    if id then
        pcall(UIButtons.SetActive, id, false)
    end
    return id
end

local function build_card_gadgets(target_mode)
    local st = ensure_banner()
    if type(UIButtons) ~= "table" or type(UIButtons.AddButton) ~= "function" or type(UIEnums) ~= "table" then
        return nil
    end
    if type(UIEnums.ButtonTypes) ~= "table" or type(UIEnums.Layer) ~= "table" or type(UIEnums.Justify) ~= "table" then
        return nil
    end

    local textures_ready = false
    if st.fn_ensure_textures then
        local ok_t, res_t = pcall(st.fn_ensure_textures)
        textures_ready = (ok_t and res_t == true)
    end

    local white_tex = textures_ready and resolve_dyn_tex_id("REMOTE_GAMERPIC_15") or nil
    local tex_full  = textures_ready and resolve_dyn_tex_id("REMOTE_GAMERPIC_16") or nil
    local tex_cyan  = textures_ready and resolve_dyn_tex_id("REMOTE_GAMERPIC_17") or nil
    local tex_gray  = textures_ready and resolve_dyn_tex_id("REMOTE_GAMERPIC_18") or nil

    local layer = UIEnums.Layer.TOP or UIEnums.Layer.LAYER_4 or UIEnums.Layer.LAYER_1
    local panel = type(UIEnums.Panel) == "table" and UIEnums.Panel._2DAA or nil
    local justify = UIEnums.Justify.TopLeft
    local pos_x = (target_mode == "hud") and HUD_CARD_POS_X or MENU_CARD_POS_X
    local pos_y = (target_mode == "hud") and HUD_CARD_POS_Y or MENU_CARD_POS_Y
    local base_x = (type(SCREEN_LEFT) == "number") and (SCREEN_LEFT + pos_x) or pos_x

    local g = {
        mode = target_mode,
        info = {},
        icons = {},
        active_icon_key = nil,
        has_icons = false,
        swirls = {},
        base_x = base_x,
        base_y = pos_y,
        h = CARD_MIN_H,
        z = 0.0,
        lines = 0,
    }

    g.bg = make_card_rect(layer, panel, justify, base_x, pos_y, CARD_WIDTH_MIN, CARD_MIN_H, "!222 10 14 24", white_tex)
    if not g.bg then
        return nil
    end
    g.accent = make_card_rect(layer, panel, justify, base_x, pos_y, CARD_ACCENT_W, CARD_MIN_H, st.colours.useful, white_tex)

    g.icons.full = make_card_icon(layer, panel, justify, base_x + ICON_OFFSET_X, pos_y + 7.0, ICON_SIZE, tex_full, "!255 255 255 255")
    g.icons.cyan = make_card_icon(layer, panel, justify, base_x + ICON_OFFSET_X, pos_y + 7.0, ICON_SIZE, tex_cyan, "!255 255 255 255")
    g.icons.gray = make_card_icon(layer, panel, justify, base_x + ICON_OFFSET_X, pos_y + 7.0, ICON_SIZE, tex_gray, "!255 255 68 78")
    g.has_icons = (g.icons.full ~= nil or g.icons.cyan ~= nil or g.icons.gray ~= nil)

    local txt_dx = g.has_icons and TEXT_OFFSET_X or 14.0
    g.txt_dx = txt_dx
    g.txt = make_card_text(layer, panel, justify, base_x + txt_dx, pos_y + CARD_PAD_Y, CARD_TITLE_H, st.colours.useful)
    if not g.txt then
        deactivate_gadgets(g)
        return nil
    end
    for i = 1, INFO_LINES do
        g.info[i] = make_card_text(
            layer,
            panel,
            justify,
            base_x + txt_dx,
            pos_y + CARD_PAD_Y + 17.5 + (i - 1) * CARD_LINE_GAP,
            CARD_SUB_H,
            "!255 235 242 255"
        )
    end

    -- In active races (`hud` mode), attach cloned `shp_FanSwirlWin` & `shp_FanSwirlFail` swirl trails (`estela`)!
    if target_mode == "hud" and type(HUD) == "table" and type(HUD.ViewportId) == "table" and type(UIButtons.CloneXtGadgetByName) == "function" then
        local vp = HUD.ViewportId[1] or HUD.ViewportId[0]
        if vp then
            local swirl_defs = {
                { "shp_FanSwirlWin", "fan_demand_win_on", "win" },
                { "shp_FanSwirlFail", "fan_demand_fail_on", "fail" },
            }
            for i = 1, #swirl_defs do
                local def = swirl_defs[i]
                local ok_sw, sw = pcall(UIButtons.CloneXtGadgetByName, "hud_objects", def[1])
                if ok_sw and sw then
                    pcall(UIButtons.SetParent, sw, vp, UIEnums.Justify.MiddleCentre)
                    local sx, sy, sz = UIButtons.GetPosition(sw)
                    pcall(UIButtons.SetActive, sw, false)
                    g.swirls[#g.swirls + 1] = {
                        id = sw,
                        label = def[2],
                        role = def[3],
                        home = { sx or 0.0, sy or 0.0, sz or 0.0 },
                    }
                end
            end
        end
    end

    return g
end

local function select_icon_key_for_kind(g, kind)
    if not g or not g.has_icons then
        return nil
    end
    if kind == "trap" and g.icons.gray then
        return "gray"
    elseif kind == "useful" and g.icons.cyan then
        return "cyan"
    elseif g.icons.full then
        return "full"
    elseif g.icons.cyan then
        return "cyan"
    end
    return "gray"
end

local function place_banner(dx, alpha)
    local st = B
    local g = st and st.gadgets
    if not g then
        return
    end
    local bx = g.base_x + dx
    local by = g.base_y
    local txt_dx = g.txt_dx or TEXT_OFFSET_X

    UIButtons.ChangePosition(g.bg, bx, by, 0.0)
    UIButtons.ChangeAlpha(g.bg, alpha * 0.92)
    if g.accent then
        UIButtons.ChangePosition(g.accent, bx, by, 0.0)
        UIButtons.ChangeAlpha(g.accent, alpha)
    end
    if g.active_icon_key and g.icons and g.icons[g.active_icon_key] then
        local ic_id = g.icons[g.active_icon_key]
        local icon_y = by + math.max(5.0, (g.h - ICON_SIZE) * 0.5)
        UIButtons.ChangePosition(ic_id, bx + ICON_OFFSET_X, icon_y, 0.0)
        UIButtons.ChangeAlpha(ic_id, alpha)
    end

    local text_block_h = 17.5 + g.lines * CARD_LINE_GAP
    local text_top_y = by + math.max(CARD_PAD_Y, (g.h - text_block_h) * 0.5)
    UIButtons.ChangePosition(g.txt, bx + txt_dx, text_top_y, 0.0)
    UIButtons.ChangeAlpha(g.txt, alpha)
    for i = 1, g.lines do
        UIButtons.ChangePosition(
            g.info[i],
            bx + txt_dx,
            text_top_y + 17.5 + (i - 1) * CARD_LINE_GAP,
            0.0
        )
        UIButtons.ChangeAlpha(g.info[i], alpha)
    end
end

local function next_slot_triplet(st)
    st.str_bank_idx = (st.str_bank_idx + 1) % STR_BANK_COUNT
    local base = STR_BASE_SLOT + (st.str_bank_idx * 3)
    return base, base + 1, base + 2
end

local function set_dynamic_text(gadget_id, slot_idx, str_val)
    -- Verified in Blur.exe @ VA 0x73B640: C_StringStore resolves keys starting with "STR_<idx>"
    UIButtons.StoreString(slot_idx, tostring(str_val))
    UIButtons.ChangeText(gadget_id, "STR_" .. tostring(slot_idx))
end

function Banner.refresh_strings()
    local st = B
    local g = st and st.gadgets
    if not (g and g.t0) then
        return
    end
    local s_title, s_line1, s_line2 = next_slot_triplet(st)
    if g.cur_title then
        pcall(set_dynamic_text, g.txt, s_title, g.cur_title)
    end
    if g.cur_line1 and g.lines >= 1 then
        pcall(set_dynamic_text, g.info[1], s_line1, g.cur_line1)
    end
    if g.cur_line2 and g.lines >= 2 then
        pcall(set_dynamic_text, g.info[2], s_line2, g.cur_line2)
    end
end

local function play_sound_for(st, kind)
    if type(UISystem) ~= "table" or type(UIEnums) ~= "table" or type(UIEnums.SoundEffect) ~= "table" then
        return
    end
    local sfx_tbl = UIEnums.SoundEffect
    local sfx_name = st.sound_by_kind[kind] or "Forward"
    local sfx_id = sfx_tbl[sfx_name]
    if not sfx_id and kind == "trap" then
        sfx_id = sfx_tbl.Error or sfx_tbl.Backward or sfx_tbl.Forward
    end
    if sfx_id then
        pcall(UISystem.PlaySound, sfx_id)
    end
end

function Banner.hide()
    local st = B
    local g = st and st.gadgets
    if g and g.t0 then
        deactivate_gadgets(g)
        g.t0 = nil
        g.cur_item = nil
        g.cur_title = nil
        g.cur_line1 = nil
        g.cur_line2 = nil
    end
end

function Banner.drop()
    local st = B
    if not st then
        return
    end
    local g = st.gadgets
    if g then
        local on_end = st.flicker[#st.flicker - 1]
        local min_seen = on_end + ((g.hold or HOLD) * 0.75)
        if g.t0 and g.cur_item and (st.clock - g.t0) < min_seen then
            st.q_head = st.q_head - 1
            st.queue[st.q_head] = g.cur_item
        end
        deactivate_gadgets(g)
    end
    st.gadgets = nil
end

function Banner.set_hud_ready(ready)
    local st = ensure_banner()
    if ready then
        st.menu_ready = false
        Banner.drop()
        st.hud_intro_until = st.clock + HUD_START_DELAY
    elseif st.hud_ready then
        Banner.drop()
    end
    st.hud_ready = (ready == true)
end

function Banner.set_menu_ready(ready)
    local st = ensure_banner()
    if st.hud_ready and ready then
        return
    end
    Banner.drop()
    if ready and not st.menu_ready then
        st.menu_intro_until = st.clock + MENU_START_DELAY
    elseif ready then
        -- Refresh settle delay across consecutive menu screen transitions (e.g. SpMain -> SpEventSelect)
        st.menu_intro_until = st.clock + MENU_START_DELAY
    end
    st.menu_ready = (ready == true)
end

function Banner.enqueue(title, line1, line2, kind, hold_override, allow_duplicate)
    local st = ensure_banner()
    local norm_title = tostring(title or "ARCHIPELAGO")
    local norm_l1 = line1 and tostring(line1) or nil
    local norm_l2 = line2 and tostring(line2) or nil

    if not allow_duplicate and st.q_tail >= st.q_head and st.queue[st.q_tail] then
        local last = st.queue[st.q_tail]
        if last.title == norm_title and last.line1 == norm_l1 and last.line2 == norm_l2 then
            return
        end
    end

    while (st.q_tail - st.q_head + 1) >= 48 do
        st.queue[st.q_head] = nil
        st.q_head = st.q_head + 1
    end

    st.q_tail = st.q_tail + 1
    st.queue[st.q_tail] = {
        title = norm_title,
        line1 = norm_l1,
        line2 = norm_l2,
        kind = kind or "useful",
        hold = (type(hold_override) == "number" and hold_override > 0) and hold_override or HOLD,
    }
end

local function safe_measured_text_width(gadget_id, char_count)
    local est = char_count * 7.0
    if type(UIButtons.GetStaticTextLength) ~= "function" then
        return est
    end
    local ok_w, raw_w = pcall(UIButtons.GetStaticTextLength, gadget_id)
    if not ok_w or type(raw_w) ~= "number" or raw_w <= 0.0 or raw_w > 460.0 then
        return est
    end
    -- Clamp against anomalous uninitialized font metrics so a box can never blow up screen-wide
    local max_reasonable = math.max(120.0, char_count * 9.5 + 24.0)
    return math.min(raw_w, max_reasonable)
end

local function trigger_private_swirl(g, st, kind, colour)
    if not g.swirls or #g.swirls == 0 then
        return
    end
    local preferred_role = (kind == "trap") and "fail" or "win"
    local chosen = nil
    for pass = 1, 2 do
        for i = 1, #g.swirls do
            local sw = g.swirls[i]
            local role_ok = (pass == 2) or (sw.role == preferred_role)
            if role_ok and (not sw.t0 or (st.clock - sw.t0) > SWIRL_LEN) then
                chosen = sw
                break
            end
        end
        if chosen then
            break
        end
    end
    if not chosen then
        return
    end

    chosen.t0 = st.clock
    pcall(UIButtons.ChangeColour, chosen.id, colour)
    pcall(UIButtons.SetActive, chosen.id, true)
    pcall(UIButtons.ChangePosition, chosen.id, chosen.home[1] + SW_X, chosen.home[2] + SW_Y, chosen.home[3])
    pcall(UIButtons.ChangeScale, chosen.id, SW_SCALE, SW_SCALE, 1.0)
    -- CRITICAL: Use `PrivateTimeLineActive` (with `recurse = true`), NEVER global `TimeLineActive`!
    -- Global `TimeLineActive("fan_demand_win_on")` broadcasts to Blur's own `C_HudFanDemand` panel and hides it!
    if type(UIButtons.PrivateTimeLineActive) == "function" then
        pcall(UIButtons.PrivateTimeLineActive, chosen.id, chosen.label, true, 0.0, true)
    end
end

local function show_now(st, item)
    if not st.hud_ready and not st.menu_ready then
        return false
    end
    if st.hud_ready and st.clock < (st.hud_intro_until or 0.0) then
        return false
    end
    if st.menu_ready and not st.hud_ready and st.clock < (st.menu_intro_until or 0.0) then
        return false
    end

    local target_mode = st.hud_ready and "hud" or "menu"
    if st.fn_ensure_textures then
        pcall(st.fn_ensure_textures)
    end
    local created_g = nil
    local ok = pcall(function()
        local g = st.gadgets
        if g and (g.mode ~= target_mode or (g.bg and not UIButtons.GetType(g.bg))) then
            deactivate_gadgets(g)
            st.gadgets = nil
            g = nil
        end
        if not g then
            g = build_card_gadgets(target_mode)
            created_g = g
            st.gadgets = g
        end
        if not g then
            error("Banner gadgets not ready")
        end

        local s_title, s_line1, s_line2 = next_slot_triplet(st)
        local colour = st.colours[item.kind] or st.colours.useful
        g.cur_title = item.title
        g.cur_line1 = nil
        g.cur_line2 = nil
        set_dynamic_text(g.txt, s_title, item.title)
        pcall(UIButtons.ChangeColour, g.txt, colour)
        if g.accent then
            pcall(UIButtons.ChangeColour, g.accent, colour)
        end

        local lines = { item.line1, item.line2 }
        local slots = { s_line1, s_line2 }
        g.lines = 0
        local max_chars = #tostring(item.title)
        for i = 1, INFO_LINES do
            local txt = lines[i]
            if txt and txt ~= "" then
                g.lines = i
                if i == 1 then
                    g.cur_line1 = txt
                else
                    g.cur_line2 = txt
                end
                set_dynamic_text(g.info[i], slots[i], txt)
                if #txt > max_chars then
                    max_chars = #txt
                end
                UIButtons.SetActive(g.info[i], true)
            else
                UIButtons.SetActive(g.info[i], false)
            end
        end

        local measured_w = safe_measured_text_width(g.txt, #tostring(item.title))
        for i = 1, g.lines do
            local txt = lines[i] or ""
            local lw = safe_measured_text_width(g.info[i], #txt)
            if lw > measured_w then
                measured_w = lw
            end
        end

        local txt_dx = g.txt_dx or TEXT_OFFSET_X
        local est_w = txt_dx + math.max(measured_w, max_chars * 6.8) + CARD_RIGHT_PAD
        local box_w = math.min(CARD_WIDTH_MAX, math.max(CARD_WIDTH_MIN, est_w))
        local box_h = math.max(CARD_MIN_H, 26.0 + g.lines * CARD_LINE_GAP)
        g.h = box_h

        UIButtons.ChangeSize(g.bg, box_w, box_h)
        if g.accent then
            UIButtons.ChangeSize(g.accent, CARD_ACCENT_W, box_h)
            UIButtons.SetActive(g.accent, true)
        end

        local icon_key = select_icon_key_for_kind(g, item.kind)
        g.active_icon_key = icon_key
        if g.icons then
            for k, ic_id in pairs(g.icons) do
                if ic_id then
                    UIButtons.SetActive(ic_id, k == icon_key)
                end
            end
        end

        g.t0 = st.clock
        g.hold = item.hold or HOLD
        g.cur_item = item
        place_banner(0.0, 0.0)
        UIButtons.SetActive(g.bg, true)
        UIButtons.SetActive(g.txt, true)

        if g.mode == "hud" then
            trigger_private_swirl(g, st, item.kind, colour)
        end
    end)

    if not ok then
        if created_g then
            deactivate_gadgets(created_g)
        end
        if st.gadgets then
            deactivate_gadgets(st.gadgets)
        end
        st.gadgets = nil
        return false
    end
    return true
end

function Banner.tick()
    local st = ensure_banner()
    local step_dt = st.hud_ready and (1.0 / 60.0) or (1.0 / 120.0)
    if type(os) == "table" and type(os.clock) == "function" then
        local ok_c, now = pcall(os.clock)
        if ok_c and type(now) == "number" then
            if st.last_os_clock then
                local raw_dt = now - st.last_os_clock
                if raw_dt >= 0.0 and raw_dt <= 0.25 then
                    step_dt = raw_dt
                end
            end
            st.last_os_clock = now
        end
    end
    st.clock = st.clock + step_dt
    if not st.hud_ready and not st.menu_ready then
        return
    end

    if not (st.gadgets and st.gadgets.t0) and st.q_head <= st.q_tail then
        local next_item = st.queue[st.q_head]
        if show_now(st, next_item) then
            st.queue[st.q_head] = nil
            st.q_head = st.q_head + 1
            if st.q_head > st.q_tail then
                st.q_head = 1
                st.q_tail = 0
            end
        end
    end

    local g = st.gadgets
    if not (g and g.t0) then
        return
    end

    -- Hide finished swirl trails cleanly after SWIRL_LEN elapses
    if g.swirls then
        for i = 1, #g.swirls do
            local sw = g.swirls[i]
            if sw and sw.t0 and (st.clock - sw.t0) > SWIRL_LEN then
                pcall(UIButtons.SetActive, sw.id, false)
                sw.t0 = nil
            end
        end
    end

    local t = st.clock - g.t0
    local hold_dur = g.hold or HOLD
    local flk = st.flicker
    local on_end = flk[#flk - 1]

    local ok = pcall(function()
        if g.cur_item and not g.cur_item.sfx_played and t >= 0.05 then
            g.cur_item.sfx_played = true
            play_sound_for(st, g.cur_item.kind)
        end
        if t < on_end then
            local a = 0.0
            for i = 1, #flk - 1, 2 do
                if flk[i] <= t then
                    a = flk[i + 1]
                end
            end
            place_banner(0.0, a)
        elseif t < on_end + hold_dur then
            place_banner(0.0, 1.0)
        elseif t < on_end + hold_dur + SLIDE then
            local q = (t - on_end - hold_dur) / SLIDE
            place_banner(-CARD_SLIDE_DIST * q * q, 1.0 - q)
        else
            Banner.hide()
        end
    end)
    if not ok then
        Banner.hide()
    end
end

return Banner
