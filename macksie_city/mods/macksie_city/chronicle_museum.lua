-- chronicle_museum.lua — Location 5: Chronicle Museum
--
-- Records approved world visits and achievements through Bridge.
-- Persists through the canonical Chronicle path.
-- Building placement is handled by buildings.lua.

-- Chronicle inscription node
minetest.register_node("macksie_city:chronicle_pedestal", {
    description = "Chronicle Pedestal",
    tiles = {"default_sandstone_brick.png"},
    drawtype = "nodebox",
    node_box = {
        type = "fixed",
        fixed = {-0.3, -0.5, -0.3, 0.3, 0.3, 0.3},
    },
    groups = {cracky = 2},
    paramtype = "light",
    sunlight_propagates = true,
    on_rightclick = function(pos, node, clicker)
        local name = clicker:get_player_name()
        local status = macksie.get_status()

        if status.session_active then
            -- Publish a visit event
            local pub_data, pub_err = macksie.bridge_call("chronicle/publish", {
                event_type = "world_visit",
                title = "Visited Chronicle Museum",
                description = "Player entered the Chronicle Museum in Maxwell City",
                tags = {"maxwell-city", "museum", "visit"},
                visibility = "public",
            })
            if pub_data then
                minetest.chat_send_player(name,
                    "[Chronicle] Visit recorded. Event signed and persisted.")
            else
                minetest.chat_send_player(name,
                    "[Chronicle] Could not record visit: " .. (pub_err or "unknown"))
            end

            -- Read recent events
            local data, err = macksie.bridge_call("chronicle/read", {
                limit = 10,
            })
            if data and data.events then
                minetest.chat_send_player(name,
                    "[Chronicle] Recent events (" .. #data.events .. "):")
                for i, event in ipairs(data.events) do
                    minetest.chat_send_player(name,
                        "[Chronicle]   " .. i .. ". " ..
                        (event.title or "untitled") ..
                        " — " .. (event.event_type or "unknown"))
                end
            else
                minetest.chat_send_player(name,
                    "[Chronicle] Could not read events: " .. (err or "unknown"))
            end
        else
            minetest.chat_send_player(name,
                "[Chronicle] Chronicle Museum — your signed history, persisted.")
            minetest.chat_send_player(name,
                "[Chronicle] Bridge session required to record and read events.")
        end
    end,
})

-- Proximity visit recording
local MUSEUM_POS = {x = 0, y = 1, z = 28}
local visit_cooldown = {}

minetest.register_globalstep(function(dtime)
    for _, player in ipairs(minetest.get_connected_players()) do
        local pos = player:get_pos()
        local dist = vector.distance(pos, MUSEUM_POS)
        local name = player:get_player_name()

        if dist < 8 and macksie._session and not visit_cooldown[name] then
            visit_cooldown[name] = true
            macksie.bridge_call("chronicle/publish", {
                event_type = "world_visit",
                title = "Entered Chronicle Museum area",
                tags = {"maxwell-city", "museum"},
                visibility = "public",
            })
            minetest.after(60, function()
                visit_cooldown[name] = nil
            end)
        end
    end
end)
