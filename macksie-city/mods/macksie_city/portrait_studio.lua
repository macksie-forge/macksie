-- portrait_studio.lua — Location 3: Portrait Studio
--
-- Reads public profile information through Bridge.
-- Displays avatar or approved profile media.
-- Proves that Luanti is reading from the Macksie backend.

local STUDIO_POS = {x = -20, y = 1, z = 0}

minetest.register_node("macksie_city:portrait_frame", {
    description = "Portrait Studio Frame",
    tiles = {"default_wood.png"},
    drawtype = "nodebox",
    node_box = {
        type = "fixed",
        fixed = {-0.45, -0.3, -0.05, 0.45, 0.5, 0.05},
    },
    groups = {choppy = 2},
    paramtype = "light",
    sunlight_propagates = true,
    on_rightclick = function(pos, node, clicker)
        local name = clicker:get_player_name()
        local status = macksie.get_status()

        if status.session_active then
            local data, err = macksie.bridge_call("portrait/read", {})
            if data then
                minetest.chat_send_player(name,
                    "[Portrait] Display name: " .. (data.display_name or "(not set)"))
                minetest.chat_send_player(name,
                    "[Portrait] Identity: " .. (data.identity or status.identity))
                minetest.chat_send_player(name,
                    "[Portrait] Verification: " .. (data.verification or "unverified"))
                minetest.chat_send_player(name,
                    "[Portrait] This data comes from the Macksie Keep through Bridge.")
            else
                minetest.chat_send_player(name,
                    "[Portrait] Could not read profile: " .. (err or "unknown"))
            end
        else
            minetest.chat_send_player(name,
                "[Portrait] Portrait Studio — your Macksie identity, displayed.")
            minetest.chat_send_player(name,
                "[Portrait] Bridge session required. Connect the sidecar to see real data.")
        end
    end,
})

-- Place the Portrait Studio marker
minetest.register_on_generated(function(minp, maxp)
    if minp.y > 5 or maxp.y < -5 then return end
    local pos = STUDIO_POS
    local existing = minetest.get_node(pos)
    if existing.name ~= "air" and existing.name ~= "ignore" then return end

    for x = -2, 2 do
        for z = -2, 2 do
            minetest.set_node({x = STUDIO_POS.x + x, y = 0, z = STUDIO_POS.z + z},
                {name = "default:wood"})
        end
    end
    minetest.set_node(pos, {name = "macksie_city:portrait_frame"})
end)
