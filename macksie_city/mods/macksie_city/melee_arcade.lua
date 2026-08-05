-- melee_arcade.lua — Location 6: Melee Arcade & World Gate
--
-- Contains one safe external application launch request or one
-- native Luanti minigame, plus one demo portal representing
-- another Macksie world.
--
-- The portal uses real identity and resolution concepts even if
-- cross-node travel is initially simulated.

local ARCADE_POS = {x = 20, y = 1, z = 20}

-- Arcade cabinet node — requests application launch through Bridge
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
                "[Melee] In the full implementation, this sends an")
            minetest.chat_send_player(name,
                "[Melee] application_id to the Keep for allowlisted launch.")
            minetest.chat_send_player(name,
                "[Melee] No arbitrary commands. No ROM paths exposed.")
            minetest.chat_send_player(name,
                "[Melee] The Keep validates identity, session, capability,")
            minetest.chat_send_player(name,
                "[Melee] device, and application allowlist before launching.")
        else
            minetest.chat_send_player(name,
                "[Melee] Melee Arcade — games, tournaments, emulators.")
            minetest.chat_send_player(name,
                "[Melee] Bridge session required for application launch.")
        end
    end,
})

-- Portal node — represents another Macksie world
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
                "[World Gate] In production, MRCP resolves: handle → identity")
            minetest.chat_send_player(name,
                "[World Gate] → signed descriptor → reachability → path.")
        else
            minetest.chat_send_player(name,
                "[World Gate] Bridge session required for world resolution.")
            minetest.chat_send_player(name,
                "[World Gate] Portal identity: not authenticated.")
        end
    end,
})

-- Place the Melee Arcade & World Gate marker
minetest.register_on_generated(function(minp, maxp)
    if minp.y > 5 or maxp.y < -5 then return end
    local pos = ARCADE_POS
    local existing = minetest.get_node(pos)
    if existing.name ~= "air" and existing.name ~= "ignore" then return end

    -- Arcade floor
    for x = -4, 4 do
        for z = -4, 4 do
            minetest.set_node({x = ARCADE_POS.x + x, y = 0, z = ARCADE_POS.z + z},
                {name = "default:steel_block"})
        end
    end

    -- Arcade cabinet
    minetest.set_node({x = ARCADE_POS.x - 2, y = 1, z = ARCADE_POS.z},
        {name = "macksie_city:arcade_cabinet"})

    -- World Gate portal
    minetest.set_node({x = ARCADE_POS.x + 2, y = 1, z = ARCADE_POS.z},
        {name = "macksie_city:world_portal"})
end)
