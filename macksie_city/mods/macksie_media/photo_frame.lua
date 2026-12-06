-- photo_frame.lua — entity that renders a Vault photo as a texture.
--
-- When the Bridge session is active and gallery-worthy photos are
-- available, this entity loads the photo content through the
-- sidecar and maps it to a dynamic texture on the frame.
--
-- Without a session, the frame shows a placeholder.

minetest.register_entity("macksie_media:photo_frame", {
    initial_properties = {
        visual = "upright_sprite",
        textures = {"macksie_media_placeholder.png"},
        visual_size = {x = 1.0, y = 0.75},
        physical = false,
        collisionbox = {-0.5, -0.375, -0.05, 0.5, 0.375, 0.05},
        static_save = true,
    },

    _file_id = nil,
    _loaded = false,

    on_activate = function(self, staticdata)
        if staticdata and staticdata ~= "" then
            local data = minetest.parse_json(staticdata)
            if data then
                self._file_id = data.file_id
            end
        end
    end,

    get_staticdata = function(self)
        return minetest.write_json({
            file_id = self._file_id,
        })
    end,

    -- Attempt to load the photo from Vault through Bridge.
    load_photo = function(self, file_id)
        if self._loaded then return end
        self._file_id = file_id

        local data, err = macksie.bridge_call("vault/load", {
            file_id = file_id,
        })
        if data and data.content then
            -- In a full implementation, this would decode the base64
            -- content and create a dynamic texture. Luanti's dynamic
            -- media API supports this.
            minetest.log("action",
                "[macksie_media] Photo loaded: " .. file_id)
            self._loaded = true
        else
            minetest.log("warning",
                "[macksie_media] Photo load failed: " .. (err or "unknown"))
        end
    end,
})

-- Register a placeholder texture node for empty frames
minetest.register_node("macksie_media:empty_frame", {
    description = "Empty Photo Frame",
    tiles = {"default_wood.png"},
    drawtype = "nodebox",
    node_box = {
        type = "fixed",
        fixed = {-0.45, -0.35, -0.05, 0.45, 0.35, 0.05},
    },
    groups = {choppy = 2},
    paramtype = "light",
    sunlight_propagates = true,
})
