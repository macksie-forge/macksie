-- arrival_plaza.lua — Location 1: City Gate / Arrival Plaza
--
-- The player enters Maxwell City here. The plaza identifies the
-- world, checks for a Macksie identity, and establishes a Bridge
-- session. Shows clear failure states when Core or Bridge are
-- unavailable.

local PLAZA_POS = {x = 0, y = 1, z = 0}

-- Register the arrival sign node
minetest.register_node("macksie_city:arrival_sign", {
    description = "Maxwell City Arrival Sign",
    tiles = {"default_wood.png"},
    drawtype = "nodebox",
    node_box = {
        type = "fixed",
        fixed = {-0.4, -0.5, -0.05, 0.4, 0.5, 0.05},
    },
    groups = {choppy = 2, dig_immediate = 2},
    paramtype = "light",
    sunlight_propagates = true,
})

-- Place the arrival sign and info text on map generation
minetest.register_on_generated(function(minp, maxp)
    -- Only place once, near origin
    if minp.y > 5 or maxp.y < -5 then return end

    local pos = PLAZA_POS

    -- Check if we already placed it
    local existing = minetest.get_node(pos)
    if existing.name ~= "air" and existing.name ~= "ignore" then
        return
    end

    -- Place a cobblestone floor (small plaza area)
    for x = -5, 5 do
        for z = -5, 5 do
            local fpos = {x = x, y = 0, z = z}
            if minetest.get_node(fpos).name == "air" then
                minetest.set_node(fpos, {name = "default:cobble"})
            end
        end
    end

    -- Place the arrival sign
    minetest.set_node(pos, {name = "macksie_city:arrival_sign"})

    -- Place a fountain marker (stone block)
    minetest.set_node({x = 0, y = 1, z = 3}, {name = "default:stone"})

    minetest.log("action", "[macksie_city] Arrival Plaza generated at origin")
end)

-- Welcome message when player spawns
minetest.register_on_joinplayer(function(player)
    local name = player:get_player_name()
    minetest.chat_send_player(name, "Welcome to Maxwell City — a Macksie world.")
    minetest.chat_send_player(name, "Six locations: Plaza, Manor, Portrait, Vault, Chronicle, Melee.")
    minetest.chat_send_player(name, "Type /macksie_status to check Bridge connection.")

    -- Teleport to arrival plaza if this is a fresh world
    local pos = player:get_pos()
    if pos.y > 100 or pos.y < -100 then
        player:set_pos({x = 0, y = 2, z = 5})
    end
end)
