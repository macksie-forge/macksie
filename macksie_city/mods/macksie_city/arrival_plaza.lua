-- arrival_plaza.lua — Location 1: City Gate / Arrival Plaza
--
-- The player enters Maxwell City here. The plaza identifies the
-- world, checks for a Macksie identity, and establishes a Bridge
-- session. Building placement is handled by buildings.lua.

-- Welcome message when player spawns
minetest.register_on_joinplayer(function(player)
    local name = player:get_player_name()
    minetest.chat_send_player(name, "Welcome to Maxwell City — a Macksie world.")
    minetest.chat_send_player(name, "Six locations: Plaza, Manor, Portrait, Vault, Chronicle, Melee.")
    minetest.chat_send_player(name, "Type /macksie_status to check Bridge connection.")

    -- Teleport to arrival plaza if spawn is off
    local pos = player:get_pos()
    if pos.y > 100 or pos.y < -100 then
        player:set_pos({x = 0, y = 2, z = 5})
    end
end)
