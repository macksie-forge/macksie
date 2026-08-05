-- macksie_portal — World Gate and MRCP integration.
--
-- Represents cross-node portals using signed world descriptors.
-- The first implementation shows resolution state without actual
-- cross-node travel.

local MODPATH = minetest.get_modpath("macksie_portal")

dofile(MODPATH .. "/portal_entity.lua")
dofile(MODPATH .. "/world_descriptor.lua")

minetest.log("action", "[macksie_portal] Portal mod loaded")
