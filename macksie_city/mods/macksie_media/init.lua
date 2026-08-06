-- macksie_media — photo wall rendering for the Vault Gallery.
--
-- Maps Vault content bytes to Luanti entity textures.
-- Only renders gallery-worthy photos approved through Bridge.

local MODPATH = minetest.get_modpath("macksie_media")

dofile(MODPATH .. "/photo_frame.lua")
dofile(MODPATH .. "/photo_wall.lua")

minetest.log("action", "[macksie_media] Media rendering mod loaded")
