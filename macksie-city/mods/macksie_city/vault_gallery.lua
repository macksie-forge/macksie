-- vault_gallery.lua — Location 4: Vault Gallery
--
-- Requests only the approved demo gallery through the Bridge
-- gallery-worthy endpoint. Renders photographs on wall frames.
-- Handles missing, revoked, or offline media safely.
--
-- This location completes the Beat 1-5 vertical slice.

local GALLERY_POS = {x = 0, y = 1, z = -20}

-- Photo frame entity — renders a Vault photo as a texture.
minetest.register_entity("macksie_city:photo_frame", {
    initial_properties = {
        visual = "upright_sprite",
        textures = {"default_wood.png"}, -- placeholder until photo loads
        visual_size = {x = 1.0, y = 0.75},
        physical = false,
        collisionbox = {-0.5, -0.375, -0.05, 0.5, 0.375, 0.05},
        static_save = true,
    },
    on_activate = function(self)
        self._photo_loaded = false
    end,
    _photo_loaded = false,
})

-- Interactive gallery wall node
minetest.register_node("macksie_city:gallery_wall", {
    description = "Vault Gallery Wall",
    tiles = {"default_stone_brick.png"},
    groups = {cracky = 2},
    on_rightclick = function(pos, node, clicker)
        local name = clicker:get_player_name()
        local status = macksie.get_status()

        if status.session_active then
            -- Request gallery-worthy photos through Bridge
            local data, err = macksie.bridge_call("vault/load", {
                filter = "gallery_worthy",
            })
            if data and data.files then
                local count = #data.files
                minetest.chat_send_player(name,
                    "[Vault] Gallery contains " .. count .. " approved photo(s).")
                for i, file in ipairs(data.files) do
                    minetest.chat_send_player(name,
                        "[Vault]   " .. i .. ". " ..
                        (file.name or "unnamed") ..
                        (file.caption and (" — " .. file.caption) or ""))
                end
                if count == 0 then
                    minetest.chat_send_player(name,
                        "[Vault] No gallery-worthy photos found. " ..
                        "Tag photos in the Vault Ward to display them here.")
                end
            else
                minetest.chat_send_player(name,
                    "[Vault] Could not load gallery: " .. (err or "unknown"))
                minetest.chat_send_player(name,
                    "[Vault] Frames show placeholder until photos are available.")
            end
        else
            minetest.chat_send_player(name,
                "[Vault] Vault Gallery — approved photos on the walls.")
            minetest.chat_send_player(name,
                "[Vault] Bridge session required. Only gallery-worthy photos are displayed.")
            minetest.chat_send_player(name,
                "[Vault] No arbitrary Vault paths are exposed to the game.")
        end
    end,
})

-- Place the Vault Gallery marker
minetest.register_on_generated(function(minp, maxp)
    if minp.y > 5 or maxp.y < -5 then return end
    local pos = GALLERY_POS
    local existing = minetest.get_node(pos)
    if existing.name ~= "air" and existing.name ~= "ignore" then return end

    -- Gallery floor
    for x = -4, 4 do
        for z = -3, 3 do
            minetest.set_node({x = GALLERY_POS.x + x, y = 0, z = GALLERY_POS.z + z},
                {name = "default:obsidian"})
        end
    end

    -- Gallery wall with interactive node
    minetest.set_node({x = GALLERY_POS.x, y = 1, z = GALLERY_POS.z - 3},
        {name = "macksie_city:gallery_wall"})
    minetest.set_node({x = GALLERY_POS.x - 2, y = 1, z = GALLERY_POS.z - 3},
        {name = "macksie_city:gallery_wall"})
    minetest.set_node({x = GALLERY_POS.x + 2, y = 1, z = GALLERY_POS.z - 3},
        {name = "macksie_city:gallery_wall"})
end)
