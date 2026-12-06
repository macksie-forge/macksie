-- manor.lua — Location 2: Maxwell Manor
--
-- The first owner space. Displays Maxwell's approved public
-- Portrait information, shows node-hosted ownership.
-- Building placement is handled by buildings.lua.

minetest.register_node("macksie_city:manor_marker", {
    description = "Maxwell Manor Desk",
    tiles = {"default_wood.png"},
    drawtype = "nodebox",
    node_box = {
        type = "fixed",
        fixed = {-0.5, -0.5, -0.5, 0.5, 0.5, 0.5},
    },
    groups = {cracky = 2},
    paramtype = "light",
    sunlight_propagates = true,
    on_rightclick = function(pos, node, clicker)
        local name = clicker:get_player_name()
        local status = macksie.get_status()

        if status.session_active then
            local data, err = macksie.bridge_call("portrait/read", {})
            if data then
                minetest.chat_send_player(name,
                    "[Manor] Owner: " .. (data.display_name or "Maxwell"))
                minetest.chat_send_player(name,
                    "[Manor] Identity: " .. (data.identity or status.identity))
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
