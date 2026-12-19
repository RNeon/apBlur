local plugins = {
    require("fps.fps"),
    require("archipelago.init"),
}

-- Optional automatic compatibility with Blur Music Pack (`amax/plugins/musicctl/musicctl.lua`)
-- regardless of which mod was installed first:
local ok_mc, mc = pcall(function()
    return require("musicctl.musicctl")
end)
if ok_mc and type(mc) == "table" then
    plugins[#plugins + 1] = mc
end

return plugins
