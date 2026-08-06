-- vault_gallery.lua — Location 4: Vault Gallery
--
-- Requests only the approved demo gallery through the Bridge
-- gallery-worthy endpoint. Renders photographs on wall frames.
-- Building placement is handled by buildings.lua.

-- Photo frame entity
minetest.register_entity("macksie_city:photo_frame", {
    initial_properties = {
        visual = "upright_sprite",
        textures = {"default_wood.png"},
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
    tiles = {"default_obsidian_brick.png"},
    groups = {cracky = 2},
    on_rightclick = function(pos, node, clicker)
        local name = clicker:get_player_name()
        local status = macksie.get_status()

        if status.session_active then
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
                        "[Vault] No gallery-worthy photos found.")
                    minetest.chat_send_player(name,
                        "[Vault] Tag photos in the Vault Ward to display them.")
                end
            else
                minetest.chat_send_player(name,
                    "[Vault] Could not load gallery: " .. (err or "unknown"))
            end
        else
            minetest.chat_send_player(name,
                "[Vault] Vault Gallery — approved photos on the walls.")
            minetest.chat_send_player(name,
                "[Vault] Bridge session required.")
        end
    end,
})
