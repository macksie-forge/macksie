-- macksie_city — the six locations of Maxwell City.
--
-- Each location is a named building with interactive objects that
-- read real data from the Macksie Keep through the Bridge protocol.

local MODPATH = minetest.get_modpath("macksie_city")

dofile(MODPATH .. "/arrival_plaza.lua")
dofile(MODPATH .. "/manor.lua")
dofile(MODPATH .. "/portrait_studio.lua")
dofile(MODPATH .. "/vault_gallery.lua")
dofile(MODPATH .. "/chronicle_museum.lua")
dofile(MODPATH .. "/melee_arcade.lua")
dofile(MODPATH .. "/buildings.lua")

minetest.log("action", "[macksie_city] Six city locations registered")
