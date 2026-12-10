-- apBlur Dynamic Notification Banner (amax/plugins/archipelago/hud_banner.lua)
-- Supports BOTH active races (`hud_objects` 3D HUD banner with fan swirls) AND
-- all Frontend / Menu / Post-Race screens (`UIButtons.AddButton` neon toast overlay on `Layer.TOP`)!
-- Uses 4 rotating banks of `STR_90..101` via `UIButtons.StoreString` (zero .pak or .loc edits).

local Banner = {}

-- In-race 3D HUD coordinates
local POS_X, POS_Y = -4.5, 8.0
local TEXT_DX, TEXT_DY = 1.0, -0.5
local TITLE_SCALE = 1.20
local SUB_SCALE, INFO_LINES, LINE_DY = 0.85, 2, 1.6
local SW_X, SW_Y, SW_SCALE = -44.0, 124.0, 1.2
local SWIRL_LEN = 3.2
local MID_MIN = 0.2
local WIDTH_K, WIDTH_PAD, WIDTH_MIN = 1.0, 2.5, 8.0
local HOLD, SLIDE, SLIDE_DIST = 5.2, 0.7, 14.0

-- Menu / Post-Race 2D screen-space coordinates (`640x480` virtual canvas, TopLeft anchored)
local MENU_POS_X, MENU_POS_Y = 20.0, 52.0
local MENU_PAD_X, MENU_PAD_Y = 12.0, 7.0
local MENU_ACCENT_W = 4.0
local MENU_TITLE_H = 16.0
local MENU_SUB_H = 13.0
local MENU_LINE_GAP = 16.0
local MENU_WIDTH_MIN = 230.0
local MENU_SLIDE_DIST = 260.0

local FLICKER = {
    0.00, 0.0,
    0.05, 0.7,
    0.10, 0.1,
    0.18, 0.95,
    0.24, 0.2,
    0.34, 1.0,
}

-- 4 rotating banks of 3 dynamic string store slots (90..101) so UIButtons.ChangeText("STR_<n>")
-- ALWAYS receives a new key string and never hits C_XtGadget's same-key early-out cache!
local STR_BASE_SLOT = 90
local STR_BANK_COUNT = 4
local str_bank_idx = 0
local refresh_frame_counter = 0

local COLOURS = {
    progression = "!255 255 195 30",  -- Warm Gold
    useful      = "!255 12 180 255",  -- Neon Blur Cyan
    trap        = "!255 255 45 55",   -- Danger Red
    info        = "!255 170 110 255", -- Archipelago Purple
}

local SOUND_BY_KIND = {
    progression = "BossDemandComplete",
    useful      = "BankFan",
    trap        = "BossRaceLose",
    info        = "Forward",
}

local clock = 0.0
local hud_ready = false
local menu_ready = false
local gadgets = nil
-- IMPORTANT: Must be nil at load time (allocated lazily inside Blur.exe hooks, NEVER in lua5.1.dll load)
local queue = nil
local q_head = 1
local q_tail = 0

local function clone_label(parent, scale)
    local id = UIButtons.CloneXtGadgetByName("hud_objects", "Position_Title")
    for _, child in ipairs({ "Position_Amount", "Position_AmountOf" }) do
        local c = UIButtons.FindChildByName(id, child)
        if c then
            UIButtons.SetActive(c, false)
        end
    end
    UIButtons.SetParent(id, parent, UIEnums.Justify.BottomLeft)
    UIButtons.ChangeScale(id, scale, scale, 1.0)
    return id
end

local function build_hud_gadgets()
    if type(HUD) ~= "table" or type(HUD.ViewportId3d) ~= "table" then
        return nil
    end
    local parent = HUD.ViewportId3d[1] or HUD.ViewportId3d[0]
    if not parent then
        return nil
    end

    local g = { mode = "hud", info = {}, swirls = {} }
    g.bg = UIButtons.CloneXtGadgetByName("hud_objects", "Pos_Backing")
    g.mid = UIButtons.FindChildByName(g.bg, "Pos_BackingMiddle")
    g.bottom = g.mid and UIButtons.FindChildByName(g.mid, "Pos_BackingBottom")
    UIButtons.SetParent(g.bg, parent, UIEnums.Justify.BottomLeft)

    g.txt = clone_label(parent, TITLE_SCALE)
    for i = 1, INFO_LINES do
        g.info[i] = clone_label(parent, SUB_SCALE)
    end

    local _, h = UIButtons.GetSize(g.bg)
    local _, _, z = UIButtons.GetPosition(g.bg)
    g.h, g.z, g.lines = h, z or 0.0, 0

    local vp = type(HUD.ViewportId) == "table" and (HUD.ViewportId[1] or HUD.ViewportId[0])
    if vp then
        local swirl_defs = {
            { "shp_FanSwirlWin", "fan_demand_win_on" },
            { "shp_FanSwirlFail", "fan_demand_fail_on" },
        }
        for _, def in ipairs(swirl_defs) do
            local ok, sw = pcall(UIButtons.CloneXtGadgetByName, "hud_objects", def[1])
            if ok and sw then
                UIButtons.SetParent(sw, vp, UIEnums.Justify.MiddleCentre)
                local sx, sy, sz = UIButtons.GetPosition(sw)
                g.swirls[#g.swirls + 1] = {
                    id = sw,
                    label = def[2],
                    home = { sx or 0.0, sy or 0.0, sz or 0.0 },
                }
            end
        end
    end
    return g
end

local function make_menu_rect(layer, panel, justify, x, y, w, h, col)
    local tex_name = (type(UITexture) == "table" and type(UITexture.Textures) == "table" and UITexture.Textures.null) or nil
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
                name = tex_name,
                pos = { u = 0.0, v = 0.0 },
                size = { u = 1.0, v = 1.0 },
            },
        },
    }
    if type(UIEnums.EffectIndex) == "table" and UIEnums.EffectIndex.OneColour then
        def.effect_index = UIEnums.EffectIndex.OneColour
    end
    return UIButtons.AddButton(def)
end

local function make_menu_text(layer, panel, justify, x, y, font_h, col)
    local default_txt = (type(UIText) == "table" and (UIText.CMN_NOWT or UIText.CMN_INTERNAL_USE)) or nil
    return UIButtons.AddButton({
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
end

local function build_menu_gadgets()
    if type(UIButtons) ~= "table" or type(UIButtons.AddButton) ~= "function" or type(UIEnums) ~= "table" then
        return nil
    end
    if type(UIEnums.ButtonTypes) ~= "table" or type(UIEnums.Layer) ~= "table" or type(UIEnums.Justify) ~= "table" then
        return nil
    end
    local layer = UIEnums.Layer.TOP or UIEnums.Layer.LAYER_4 or UIEnums.Layer.LAYER_1
    local panel = type(UIEnums.Panel) == "table" and UIEnums.Panel._2DAA or nil
    local justify = UIEnums.Justify.TopLeft
    local base_x = (type(SCREEN_LEFT) == "number") and (SCREEN_LEFT + MENU_POS_X) or MENU_POS_X

    local g = {
        mode = "menu",
        info = {},
        swirls = {},
        base_x = base_x,
        base_y = MENU_POS_Y,
        h = 54.0,
        z = 0.0,
        lines = 0,
    }

    g.bg = make_menu_rect(layer, panel, justify, base_x, MENU_POS_Y, MENU_WIDTH_MIN, 54.0, "!215 10 14 24")
    if not g.bg then
        return nil
    end
    g.accent = make_menu_rect(layer, panel, justify, base_x, MENU_POS_Y, MENU_ACCENT_W, 54.0, COLOURS.useful)
    g.txt = make_menu_text(layer, panel, justify, base_x + MENU_PAD_X, MENU_POS_Y + MENU_PAD_Y, MENU_TITLE_H, COLOURS.useful)
    for i = 1, INFO_LINES do
        g.info[i] = make_menu_text(
            layer,
            panel,
            justify,
            base_x + MENU_PAD_X,
            MENU_POS_Y + MENU_PAD_Y + 18.0 + (i - 1) * MENU_LINE_GAP,
            MENU_SUB_H,
            "!255 235 242 255"
        )
    end
    return g
end

local function place_banner(dx, alpha)
    if not gadgets then
        return
    end
    if gadgets.mode == "menu" then
        local bx = gadgets.base_x + dx
        local by = gadgets.base_y
        UIButtons.ChangePosition(gadgets.bg, bx, by, 0.0)
        UIButtons.ChangeAlpha(gadgets.bg, alpha * 0.90)
        if gadgets.accent then
            UIButtons.ChangePosition(gadgets.accent, bx, by, 0.0)
            UIButtons.ChangeAlpha(gadgets.accent, alpha)
        end
        UIButtons.ChangePosition(gadgets.txt, bx + MENU_PAD_X, by + MENU_PAD_Y, 0.0)
        UIButtons.ChangeAlpha(gadgets.txt, alpha)
        for i = 1, gadgets.lines do
            UIButtons.ChangePosition(
                gadgets.info[i],
                bx + MENU_PAD_X,
                by + MENU_PAD_Y + 18.0 + (i - 1) * MENU_LINE_GAP,
                0.0
            )
            UIButtons.ChangeAlpha(gadgets.info[i], alpha)
        end
        return
    end

    UIButtons.ChangePosition(gadgets.bg, POS_X + dx, POS_Y, gadgets.z)
    UIButtons.ChangePosition(gadgets.txt, POS_X + dx + TEXT_DX, POS_Y + TEXT_DY, gadgets.z)
    UIButtons.ChangeAlpha(gadgets.txt, alpha)
    for i = 1, gadgets.lines do
        UIButtons.ChangePosition(
            gadgets.info[i],
            POS_X + dx + TEXT_DX,
            POS_Y + TEXT_DY - LINE_DY * i,
            gadgets.z
        )
        UIButtons.ChangeAlpha(gadgets.info[i], alpha)
    end
    UIButtons.ChangeAlpha(gadgets.bg, alpha)
    for _, piece in ipairs({ gadgets.bg, gadgets.mid, gadgets.bottom }) do
        if piece then
            pcall(UIButtons.SetAlphaIntensity, piece, alpha, alpha)
        end
    end
end

local function next_slot_triplet()
    str_bank_idx = (str_bank_idx + 1) % STR_BANK_COUNT
    local base = STR_BASE_SLOT + (str_bank_idx * 3)
    return base, base + 1, base + 2
end

local function set_dynamic_text(gadget_id, slot_idx, str_val)
    -- Verified in Blur.exe @ VA 0x73B640: C_StringStore resolves keys starting with "STR_<idx>"
    UIButtons.StoreString(slot_idx, tostring(str_val))
    UIButtons.ChangeText(gadget_id, "STR_" .. tostring(slot_idx))
end

function Banner.refresh_strings()
    -- Subscreens like SpWrecked.lua and Paused.lua call UISystem.ClearStringStore() on exit,
    -- wiping C_StringStore slots to "<<Not set>>". Rotating to the next STR_ bank forces
    -- both C_StringStore and C_XtGadget::ChangeText to re-resolve immediately.
    if not (gadgets and gadgets.t0) then
        return
    end
    local s_title, s_line1, s_line2 = next_slot_triplet()
    if gadgets.cur_title then
        pcall(set_dynamic_text, gadgets.txt, s_title, gadgets.cur_title)
    end
    if gadgets.cur_line1 and gadgets.lines >= 1 then
        pcall(set_dynamic_text, gadgets.info[1], s_line1, gadgets.cur_line1)
    end
    if gadgets.cur_line2 and gadgets.lines >= 2 then
        pcall(set_dynamic_text, gadgets.info[2], s_line2, gadgets.cur_line2)
    end
end

local function play_sound_for(kind)
    if type(UISystem) ~= "table" or type(UIEnums) ~= "table" or type(UIEnums.SoundEffect) ~= "table" then
        return
    end
    local sfx_name = SOUND_BY_KIND[kind] or "Forward"
    local sfx_id = UIEnums.SoundEffect[sfx_name]
    if sfx_id then
        pcall(UISystem.PlaySound, sfx_id)
    end
end

function Banner.hide()
    if gadgets and gadgets.t0 then
        pcall(UIButtons.SetActive, gadgets.bg, false)
        if gadgets.accent then
            pcall(UIButtons.SetActive, gadgets.accent, false)
        end
        for _, sw in ipairs(gadgets.swirls or {}) do
            pcall(UIButtons.SetActive, sw.id, false)
            sw.t0 = nil
        end
        pcall(UIButtons.SetActive, gadgets.txt, false)
        for i = 1, INFO_LINES do
            pcall(UIButtons.SetActive, gadgets.info[i], false)
        end
        gadgets.t0 = nil
        gadgets.cur_title = nil
        gadgets.cur_line1 = nil
        gadgets.cur_line2 = nil
    end
end

function Banner.drop()
    if gadgets then
        for _, sw in ipairs(gadgets.swirls or {}) do
            pcall(UIButtons.SetActive, sw.id, false)
        end
        if gadgets.accent then
            pcall(UIButtons.SetActive, gadgets.accent, false)
        end
        if gadgets.bg then
            pcall(UIButtons.SetActive, gadgets.bg, false)
        end
        if gadgets.txt then
            pcall(UIButtons.SetActive, gadgets.txt, false)
        end
        for i = 1, INFO_LINES do
            if gadgets.info[i] then
                pcall(UIButtons.SetActive, gadgets.info[i], false)
            end
        end
    end
    gadgets = nil
end

function Banner.set_hud_ready(ready)
    if ready then
        menu_ready = false
        Banner.drop()
    elseif hud_ready then
        Banner.drop()
    end
    hud_ready = ready
end

function Banner.set_menu_ready(ready)
    if hud_ready and ready then
        return
    end
    Banner.drop()
    menu_ready = (ready == true)
end

function Banner.enqueue(title, line1, line2, kind, hold_override)
    if not queue then
        queue = {}
        q_head = 1
        q_tail = 0
    end
    local norm_title = tostring(title or "ARCHIPELAGO")
    local norm_l1 = line1 and tostring(line1) or nil
    local norm_l2 = line2 and tostring(line2) or nil

    -- Coalesce consecutive duplicate notifications so spam-pressing hotkeys never clogs the queue
    if q_tail >= q_head and queue[q_tail] then
        local last = queue[q_tail]
        if last.title == norm_title and last.line1 == norm_l1 and last.line2 == norm_l2 then
            return
        end
    end

    -- Keep up to 10 notifications queued so bursts of items received in menus/post-race all display cleanly!
    while (q_tail - q_head + 1) >= 10 do
        queue[q_head] = nil
        q_head = q_head + 1
    end

    q_tail = q_tail + 1
    queue[q_tail] = {
        title = norm_title,
        line1 = norm_l1,
        line2 = norm_l2,
        kind = kind or "useful",
        hold = (type(hold_override) == "number" and hold_override > 0) and hold_override or HOLD,
    }
end

local function show_now(item)
    if not hud_ready and not menu_ready then
        return false
    end
    local target_mode = hud_ready and "hud" or "menu"
    local ok = pcall(function()
        if gadgets and (gadgets.mode ~= target_mode or (gadgets.bg and not UIButtons.GetType(gadgets.bg))) then
            gadgets = nil
        end
        if not gadgets then
            gadgets = (target_mode == "hud") and build_hud_gadgets() or build_menu_gadgets()
        end
        if not gadgets then
            error("Banner gadgets not ready")
        end

        local s_title, s_line1, s_line2 = next_slot_triplet()
        local colour = COLOURS[item.kind] or COLOURS.useful
        gadgets.cur_title = item.title
        gadgets.cur_line1 = nil
        gadgets.cur_line2 = nil
        set_dynamic_text(gadgets.txt, s_title, item.title)
        pcall(UIButtons.ChangeColour, gadgets.txt, colour)
        if gadgets.accent then
            pcall(UIButtons.ChangeColour, gadgets.accent, colour)
        end

        gadgets.lines = 0
        local lines = { item.line1, item.line2 }
        local slots = { s_line1, s_line2 }

        if gadgets.mode == "menu" then
            local max_chars = #tostring(item.title)
            for i = 1, INFO_LINES do
                local txt = lines[i]
                if txt and txt ~= "" then
                    gadgets.lines = i
                    if i == 1 then
                        gadgets.cur_line1 = txt
                    else
                        gadgets.cur_line2 = txt
                    end
                    set_dynamic_text(gadgets.info[i], slots[i], txt)
                    if #txt > max_chars then
                        max_chars = #txt
                    end
                    UIButtons.SetActive(gadgets.info[i], true)
                else
                    UIButtons.SetActive(gadgets.info[i], false)
                end
            end
            local measured_w = (UIButtons.GetStaticTextLength(gadgets.txt) or 0)
            for i = 1, gadgets.lines do
                local lw = UIButtons.GetStaticTextLength(gadgets.info[i]) or 0
                if lw > measured_w then
                    measured_w = lw
                end
            end
            local est_w = math.max(measured_w + 28.0, max_chars * 7.2 + 28.0)
            local box_w = math.min(560.0, math.max(MENU_WIDTH_MIN, est_w))
            local box_h = 28.0 + gadgets.lines * MENU_LINE_GAP
            gadgets.h = box_h
            UIButtons.ChangeSize(gadgets.bg, box_w, box_h)
            if gadgets.accent then
                UIButtons.ChangeSize(gadgets.accent, MENU_ACCENT_W, box_h)
                UIButtons.SetActive(gadgets.accent, true)
            end
        else
            local w = (UIButtons.GetStaticTextLength(gadgets.txt) or 0) * TITLE_SCALE
            for i = 1, INFO_LINES do
                local txt = lines[i]
                if txt and txt ~= "" then
                    gadgets.lines = i
                    if i == 1 then
                        gadgets.cur_line1 = txt
                    else
                        gadgets.cur_line2 = txt
                    end
                    set_dynamic_text(gadgets.info[i], slots[i], txt)
                    w = math.max(w, (UIButtons.GetStaticTextLength(gadgets.info[i]) or 0) * SUB_SCALE)
                    UIButtons.SetActive(gadgets.info[i], true)
                else
                    UIButtons.SetActive(gadgets.info[i], false)
                end
            end

            w = math.max(WIDTH_MIN, w * WIDTH_K + WIDTH_PAD)
            UIButtons.ChangeSize(gadgets.bg, w, gadgets.h)
            if gadgets.mid then
                UIButtons.ChangeSize(gadgets.mid, w, MID_MIN + LINE_DY * gadgets.lines)
            end
            if gadgets.bottom then
                UIButtons.ChangeSize(gadgets.bottom, w, gadgets.h)
            end
        end

        gadgets.t0 = clock
        gadgets.hold = item.hold or HOLD
        place_banner(0.0, 0.0)
        UIButtons.SetActive(gadgets.bg, true)
        UIButtons.SetActive(gadgets.txt, true)

        for _, sw in ipairs(gadgets.swirls) do
            if not sw.t0 or (clock - sw.t0) > SWIRL_LEN then
                sw.t0 = clock
                pcall(UIButtons.ChangeColour, sw.id, colour)
                UIButtons.SetActive(sw.id, true)
                pcall(UIButtons.ChangePosition, sw.id, sw.home[1] + SW_X, sw.home[2] + SW_Y, sw.home[3])
                pcall(UIButtons.ChangeScale, sw.id, SW_SCALE, SW_SCALE, 1.0)
                pcall(UIButtons.TimeLineActive, sw.label, true, 0.0)
                break
            end
        end
    end)

    if not ok then
        gadgets = nil
        return false
    end
    play_sound_for(item.kind)
    return true
end

function Banner.tick()
    clock = clock + (1.0 / 60.0)
    if not hud_ready and not menu_ready then
        return
    end

    if not (gadgets and gadgets.t0) and queue and q_head <= q_tail then
        local next_item = queue[q_head]
        if show_now(next_item) then
            queue[q_head] = nil
            q_head = q_head + 1
            if q_head > q_tail then
                q_head = 1
                q_tail = 0
            end
        end
    end

    if not (gadgets and gadgets.t0) then
        return
    end

    -- Periodically re-bind active strings on a fresh STR_ bank (~3x/sec) so C++ subscreens
    -- like SpWrecked/Paused calling ClearStringStore() on EndScreen recover almost instantly.
    refresh_frame_counter = refresh_frame_counter + 1
    if refresh_frame_counter >= 20 then
        refresh_frame_counter = 0
        Banner.refresh_strings()
    end

    local t = clock - gadgets.t0
    local hold_dur = gadgets.hold or HOLD
    local on_end = FLICKER[#FLICKER - 1]
    local slide_dist = (gadgets.mode == "menu") and MENU_SLIDE_DIST or SLIDE_DIST

    -- Fast-forward current banner into smooth slide-out whenever newer notifications are waiting,
    -- while keeping each notification comfortably readable on screen (~2.8s minimum)!
    if queue and q_head <= q_tail and hold_dur > 2.80 then
        local elapsed_hold = math.max(0.0, t - on_end)
        hold_dur = math.min(hold_dur, math.max(2.80, elapsed_hold))
        gadgets.hold = hold_dur
    end
    local ok = pcall(function()
        if t < on_end then
            local a = 0.0
            for i = 1, #FLICKER - 1, 2 do
                if FLICKER[i] <= t then
                    a = FLICKER[i + 1]
                end
            end
            place_banner(0.0, a)
        elseif t < on_end + hold_dur then
            place_banner(0.0, 1.0)
        elseif t < on_end + hold_dur + SLIDE then
            local q = (t - on_end - hold_dur) / SLIDE
            place_banner(-slide_dist * q * q, 1.0 - q)
        else
            Banner.hide()
        end
    end)
    if not ok then
        Banner.hide()
    end
end

return Banner
