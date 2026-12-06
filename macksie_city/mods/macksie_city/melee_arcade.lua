-- melee_arcade.lua — Location 6: Melee Arcade & World Gate
--
-- Contains arcade cabinets for safe application launch requests
-- and a demo portal representing another Macksie world.
-- Building placement is handled by buildings.lua.

-- Arcade cabinet node
minetest.register_node("macksie_city:arcade_cabinet", {
    description = "Melee Arcade Cabinet",
    tiles = {"default_steel_block.png"},
    drawtype = "nodebox",
    node_box = {
        type = "fixed",
        fixed = {-0.4, -0.5, -0.3, 0.4, 1.2, 0.3},
    },
    groups = {cracky = 2},
    paramtype = "light",
    sunlight_propagates = true,
    on_rightclick = function(pos, node, clicker)
        local name = clicker:get_player_name()
        local status = macksie.get_status()

        if status.session_active then
            minetest.chat_send_player(name,
                "[Melee] Arcade Cabinet — application launch request.")
            minetest.chat_send_player(name,
                "[Melee] Sends application_id to the Keep for allowlisted launch.")
            minetest.chat_send_player(name,
                "[Melee] No arbitrary commands. No ROM paths exposed.")
            minetest.chat_send_player(name,
                "[Melee] The Keep validates identity, session, device,")
            minetest.chat_send_player(name,
                "[Melee] and application allowlist before launching.")
        else
            minetest.chat_send_player(name,
                "[Melee] Melee Arcade — games, tournaments, emulators.")
            minetest.chat_send_player(name,
                "[Melee] Bridge session required for application launch.")
        end
    end,
})

-- Portal node
minetest.register_node("macksie_city:world_portal", {
    description = "World Gate",
    tiles = {
        "default_obsidian_glass.png",
        "default_obsidian_glass.png",
        "default_obsidian_glass.png",
        "default_obsidian_glass.png",
        "default_obsidian_glass.png",
        "default_obsidian_glass.png",
    },
    drawtype = "nodebox",
    node_box = {
        type = "fixed",
        fixed = {-0.8, -0.5, -0.1, 0.8, 1.5, 0.1},
    },
    groups = {cracky = 2},
    paramtype = "light",
    light_source = 8,
    sunlight_propagates = true,
    on_rightclick = function(pos, node, clicker)
        local name = clicker:get_player_name()
        local status = macksie.get_status()

        minetest.chat_send_player(name,
            "[World Gate] Portal to another Macksie world.")

        if status.session_active then
            minetest.chat_send_player(name,
                "[World Gate] MRCP resolution: looking up destination...")
            minetest.chat_send_player(name,
                "[World Gate] Destination: scarlett.macksie.com (demo)")
            minetest.chat_send_player(name,
                "[World Gate] Status: SIMULATED — cross-node travel deferred.")
            minetest.chat_send_player(name,
                "[World Gate] In production: handle → identity → signed descriptor")
            minetest.chat_send_player(name,
                "[World Gate] → reachability → path.")
        else
            minetest.chat_send_player(name,
                "[World Gate] Bridge session required for world resolution.")
        end
    end,
})
