-- status_hud.lua — HUD status panel showing Bridge connection state.
--
-- Displays in the top-right corner:
--   "Macksie City — Connected" (green) or
--   "Macksie City — Bridge Disconnected" (red)

local HUD_POS = {x = 1, y = 0}
local HUD_OFFSET = {x = -180, y = 10}
local HUD_ALIGN = {x = 1, y = 0}

local hud_ids = {}

-- Add or update the HUD element for a player.
function macksie.update_hud(player)
    local name = player:get_player_name()
    local status = macksie.get_status()

    local text, color
    if status.bridge_connected and status.session_active then
        text = "Macksie City — " .. (status.identity or "Connected")
        color = 0x44CC44
    elseif status.bridge_connected then
        text = "Macksie City — Connecting..."
        color = 0xCCCC44
    else
        text = "Macksie City — Bridge Disconnected"
        color = 0xCC4444
    end

    if hud_ids[name] then
        player:hud_change(hud_ids[name], "text", text)
        player:hud_change(hud_ids[name], "number", color)
    else
        hud_ids[name] = player:hud_add({
            hud_elem_type = "text",
            position = HUD_POS,
            offset = HUD_OFFSET,
            alignment = HUD_ALIGN,
            text = text,
            number = color,
            size = {x = 170, y = 20},
            style = 1,
        })
    end
end

-- Update HUD for all connected players.
function macksie.update_hud_all()
    for _, player in ipairs(minetest.get_connected_players()) do
        macksie.update_hud(player)
    end
end

-- Add HUD when player joins.
minetest.register_on_joinplayer(function(player)
    macksie.update_hud(player)
end)

-- Clean up when player leaves.
minetest.register_on_leaveplayer(function(player)
    hud_ids[player:get_player_name()] = nil
end)
