-- macksie_core — identity, session, and Bridge client for Maxwell City.
--
-- This mod mediates between Luanti and the Macksie Keep through
-- the Bridge sidecar. It never holds private keys or bearer tokens.
-- All cryptographic operations happen in the sidecar process.
--
-- Architecture:
--   Lua mods → HTTP → sidecar (localhost:7340) → Keep (localhost:7331)

local MODNAME = "macksie_core"
local MODPATH = minetest.get_modpath(MODNAME)

dofile(MODPATH .. "/bridge_client.lua")
dofile(MODPATH .. "/session.lua")
dofile(MODPATH .. "/status_hud.lua")
dofile(MODPATH .. "/identity.lua")

minetest.log("action", "[macksie_core] Macksie City core mod loaded")

-- Register a chat command for debugging connection state
minetest.register_chatcommand("macksie_status", {
    description = "Show Macksie Bridge connection status",
    func = function(name)
        local status = macksie.get_status()
        local lines = {
            "=== Macksie City Status ===",
            "Bridge: " .. (status.bridge_connected and "CONNECTED" or "DISCONNECTED"),
            "Session: " .. (status.session_active and "ACTIVE" or "INACTIVE"),
            "Identity: " .. (status.identity or "(none)"),
            "Sidecar: " .. status.sidecar_url,
            "==========================",
        }
        return true, table.concat(lines, "\n")
    end,
})
