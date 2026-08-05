-- manor.lua — Location 2: Maxwell Manor
--
-- The first owner space. Displays Maxwell's approved public
-- Portrait information, shows node-hosted ownership.

local MANOR_POS = {x = 20, y = 1, z = 0}

minetest.register_node("macksie_city:manor_marker", {
    description = "Maxwell Manor",
    tiles = {"default_stone.png"},
    drawtype = "nodebox",
    node_box = {
        type = "fixed",
        fixed = {-0.5, -0.5, -0.5, 0.5, 1.5, 0.5},
    },
    groups = {cracky = 2},
    paramtype = "light",
    sunlight_propagates = true,
    on_rightclick = function(pos, node, clicker)
        local name = clicker:get_player_name()
        local status = macksie.get_status()

        if status.session_active then
            -- Try to read Portrait data through Bridge
            local data, err = macksie.bridge_call("portrait/read", {})
            if data then
                minetest.chat_send_player(name,
                    "[Manor] Owner: " .. (data.display_name or "Maxwell"))
                minetest.chat_send_player(name,
                    "[Manor] This is a node-hosted world — not a cloud profile.")
            else
                minetest.chat_send_player(name,
                    "[Manor] Could not read Portrait: " .. (err or "unknown"))
            end
        else
            minetest.chat_send_player(name,
                "[Manor] Maxwell Manor — the owner's space.")
            minetest.chat_send_player(name,
                "[Manor] Bridge session required to display owner identity.")
        end
    end,
})

-- Place the Manor marker
minetest.register_on_generated(function(minp, maxp)
    if minp.y > 5 or maxp.y < -5 then return end
    local pos = MANOR_POS
    local existing = minetest.get_node(pos)
    if existing.name ~= "air" and existing.name ~= "ignore" then return end

    -- Small stone platform
    for x = -3, 3 do
        for z = -3, 3 do
            minetest.set_node({x = MANOR_POS.x + x, y = 0, z = MANOR_POS.z + z},
                {name = "default:stonebrick"})
        end
    end
    minetest.set_node(pos, {name = "macksie_city:manor_marker"})
end)
