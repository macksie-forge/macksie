-- portal_entity.lua — a portal to another Macksie world.
--
-- The portal displays the destination world's name and resolution
-- state. In the full implementation, activating the portal would
-- trigger a Bridge session grant for the destination node.

minetest.register_entity("macksie_portal:portal", {
    initial_properties = {
        visual = "upright_sprite",
        textures = {"default_obsidian_glass.png"},
        visual_size = {x = 1.5, y = 2.0},
        physical = false,
        collisionbox = {-0.75, -1.0, -0.1, 0.75, 1.0, 0.1},
        static_save = true,
        glow = 8,
    },

    _world_name = "Unknown World",
    _world_identity = "",
    _resolved = false,

    on_activate = function(self, staticdata)
        if staticdata and staticdata ~= "" then
            local data = minetest.parse_json(staticdata)
            if data then
                self._world_name = data.world_name or "Unknown World"
                self._world_identity = data.world_identity or ""
            end
        end
    end,

    get_staticdata = function(self)
        return minetest.write_json({
            world_name = self._world_name,
            world_identity = self._world_identity,
        })
    end,

    on_rightclick = function(self, clicker)
        local name = clicker:get_player_name()
        local status = macksie.get_status()

        minetest.chat_send_player(name,
            "[Portal] " .. self._world_name)

        if status.session_active then
            minetest.chat_send_player(name,
                "[Portal] Owner: " .. (self._world_identity or "unknown"))
            if self._resolved then
                minetest.chat_send_player(name,
                    "[Portal] Status: ONLINE — travel available")
            else
                minetest.chat_send_player(name,
                    "[Portal] Status: OFFLINE — destination not reachable")
                minetest.chat_send_player(name,
                    "[Portal] Cross-node travel is deferred to a future release.")
            end
        else
            minetest.chat_send_player(name,
                "[Portal] Bridge session required for world resolution.")
        end
    end,
})
