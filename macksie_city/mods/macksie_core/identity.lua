-- identity.lua — player nameplate from Bridge session.
--
-- When the Bridge session is active, the player's Luanti nameplate
-- shows their real Macksie display name. Without a session, the
-- default Luanti name is used.

-- Update the player's nameplate based on Bridge identity.
function macksie.update_nameplate(player)
    local name = player:get_player_name()
    local status = macksie.get_status()

    if status.session_active and status.identity then
        -- Show the Macksie identity as a nametag override
        player:set_nametag_attributes({
            text = status.identity,
            color = {a = 255, r = 255, g = 215, b = 0}, -- gold
        })
    else
        -- Revert to default Luanti name
        player:set_nametag_attributes({
            text = name,
            color = {a = 255, r = 255, g = 255, b = 255},
        })
    end
end

minetest.register_on_joinplayer(function(player)
    local name = player:get_player_name()
    -- Defer to let session establish; look up by name (references go stale)
    minetest.after(2, function()
        local p = minetest.get_player_by_name(name)
        if p then
            macksie.update_nameplate(p)
        end
    end)
end)
