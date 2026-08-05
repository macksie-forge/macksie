-- macksie_city — the six locations of Maxwell City.
--
-- Each location is a named area with a marker sign and placeholder
-- structure. When the Bridge sidecar is connected, locations read
-- real data from the Macksie Keep. Without the sidecar, locations
-- show honest placeholder content.

local MODPATH = minetest.get_modpath("macksie_city")

dofile(MODPATH .. "/arrival_plaza.lua")
dofile(MODPATH .. "/manor.lua")
dofile(MODPATH .. "/portrait_studio.lua")
dofile(MODPATH .. "/vault_gallery.lua")
dofile(MODPATH .. "/chronicle_museum.lua")
dofile(MODPATH .. "/melee_arcade.lua")

minetest.log("action", "[macksie_city] Six city locations registered")

-- Report registered locations on load
minetest.register_on_mods_loaded(function()
    local locations = {
        "Arrival Plaza",
        "Maxwell Manor",
        "Portrait Studio",
        "Vault Gallery",
        "Chronicle Museum",
        "Melee Arcade & World Gate",
    }
    minetest.log("action", "[macksie_city] Locations: " ..
        table.concat(locations, ", "))
end)
