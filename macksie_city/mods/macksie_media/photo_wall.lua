-- photo_wall.lua — Interactive photo-wall frames for the Manor.
--
-- These frames query the sidecar's /photo-wall endpoint to get
-- gallery-worthy photos from the Vault. Each frame is assigned
-- one photo by index. Right-clicking shows metadata and publishes
-- a Chronicle interaction event.
--
-- Architecture:
--   Lua mod → GET /photo-wall → sidecar → Keep vault/gallery
--   Lua mod → POST /photo-wall/interact → sidecar → Keep chronicle/publish
--
-- Lua never touches keys, tokens, or the Keep directly.

local FRAME_POSITIONS = {
    {x = 28, y = 3, z = -4},   -- left frame on north wall
    {x = 30, y = 3, z = -4},   -- center frame on north wall
    {x = 32, y = 3, z = -4},   -- right frame on north wall
}

-- Cache of photo-wall data from the sidecar
local _photo_cache = nil
local _cache_time = 0
local CACHE_TTL = 30  -- seconds

-- Fetch photo-wall records from the sidecar.
local function fetch_photos()
    local now = os.time()
    if _photo_cache and (now - _cache_time) < CACHE_TTL then
        return _photo_cache
    end

    local data, err = macksie.sidecar_request("GET", "/photo-wall")
    if err then
        minetest.log("warning", "[photo_wall] fetch failed: " .. err)
        return nil
    end

    if data.status == "ok" then
        _photo_cache = data.photos or {}
        _cache_time = now
        return _photo_cache
    else
        minetest.log("warning",
            "[photo_wall] photo-wall returned: " .. (data.status or "unknown"))
        return nil
    end
end

-- Format a Unix timestamp into a readable date.
local function format_date(unix)
    if not unix or unix == 0 then return "unknown" end
    return os.date("%Y-%m-%d %H:%M", unix)
end

-- Publish a Chronicle interaction event.
local function publish_interaction(file_id, file_name, action)
    local data, err = macksie.sidecar_request("POST", "/photo-wall/interact", {
        file_id = file_id,
        file_name = file_name,
        action = action,
    })
    if err then
        minetest.log("warning", "[photo_wall] Chronicle publish failed: " .. err)
        return false
    end
    return data and data.status == "ok"
end

-- Register three photo-wall frame nodes (one per slot).
for slot = 1, 3 do
    local node_name = "macksie_media:photo_frame_" .. slot

    minetest.register_node(node_name, {
        description = "Photo Frame #" .. slot,
        tiles = {
            "default_wood.png",
            "default_wood.png",
            "default_wood.png",
            "default_wood.png",
            "default_wood.png^[colorize:#FFD700:80",  -- gold-tinted front
            "default_wood.png",
        },
        drawtype = "nodebox",
        node_box = {
            type = "fixed",
            fixed = {-0.4, -0.3, -0.05, 0.4, 0.3, 0.05},
        },
        groups = {choppy = 2},
        paramtype = "light",
        paramtype2 = "facedir",
        sunlight_propagates = true,

        on_rightclick = function(pos, node, clicker)
            local name = clicker:get_player_name()
            local status = macksie.get_status()

            if not status.bridge_connected then
                minetest.chat_send_player(name,
                    "\n[Photo Wall] Macksie Core is offline.\n" ..
                    "The frame shows an empty placeholder.\n" ..
                    "Connect to the Keep to load photos.\n")
                return
            end

            if not status.session_active then
                minetest.chat_send_player(name,
                    "\n[Photo Wall] No Bridge session active.\n" ..
                    "Join the world to establish identity.\n")
                return
            end

            -- Fetch photos from Bridge
            local photos = fetch_photos()
            if not photos then
                minetest.chat_send_player(name,
                    "\n[Photo Wall] Could not load photos.\n" ..
                    "The Keep may be offline or the session expired.\n")
                return
            end

            local photo = photos[slot]
            if not photo then
                minetest.chat_send_player(name,
                    "\n[Photo Frame #" .. slot .. "]\n" ..
                    "  No photo assigned to this frame.\n" ..
                    "  Upload gallery-worthy photos to Vault\n" ..
                    "  to populate the Manor wall.\n")
                return
            end

            -- Display photo metadata
            local title = photo.file_name or "Untitled"
            local creator = photo.creator or status.identity or "unknown"
            local date = format_date(photo.uploaded_at_unix)

            minetest.chat_send_player(name,
                "\n╔══════════════════════════════════╗\n" ..
                "║  Photo Frame #" .. slot .. "                        ║\n" ..
                "╠══════════════════════════════════╣\n" ..
                "║  " .. title .. "\n" ..
                "║  by " .. creator .. "\n" ..
                "║  " .. date .. "\n" ..
                "╚══════════════════════════════════╝")

            -- Publish Chronicle interaction event
            local ok = publish_interaction(
                photo.file_id, photo.file_name, "viewed")
            if ok then
                minetest.chat_send_player(name,
                    "  [Chronicle] Interaction recorded ✓")
            else
                minetest.chat_send_player(name,
                    "  [Chronicle] Could not record interaction.")
            end
        end,

        -- Show infotext on hover
        on_construct = function(pos)
            local meta = minetest.get_meta(pos)
            meta:set_string("infotext",
                "Photo Frame #" .. slot .. "\nRight-click to view photo")
        end,
    })
end

-- Register a gold-trimmed frame border node for visual identity
minetest.register_node("macksie_media:frame_border", {
    description = "Gold Photo Frame Border",
    tiles = {"default_goldblock.png"},
    drawtype = "nodebox",
    node_box = {
        type = "fixed",
        fixed = {-0.45, -0.35, -0.06, 0.45, 0.35, -0.04},
    },
    groups = {cracky = 2},
    paramtype = "light",
    paramtype2 = "facedir",
    sunlight_propagates = true,
})

-- Place photo frames in the Manor on city build
local function place_manor_frames()
    for slot = 1, 3 do
        local pos = FRAME_POSITIONS[slot]
        local node_name = "macksie_media:photo_frame_" .. slot
        minetest.set_node(pos, {name = node_name, param2 = 0})

        -- Gold border behind the frame
        local border_pos = {x = pos.x, y = pos.y, z = pos.z - 1}
        minetest.set_node(border_pos, {name = "macksie_media:frame_border", param2 = 0})
    end

    -- Gold trim strip along the wall under the frames
    for x = 27, 33 do
        minetest.set_node({x = x, y = 2, z = -4}, {name = "default:goldblock"})
    end

    -- Sign above the frames
    local sign_pos = {x = 30, y = 4, z = -4}
    minetest.set_node(sign_pos, {name = "default:sign_wall_wood"})
    local meta = minetest.get_meta(sign_pos)
    meta:set_string("text",
        "MANOR PHOTO WALL\n\n" ..
        "Gallery-worthy photos from\nyour Vault, displayed here\n" ..
        "through the Bridge protocol.\n\n" ..
        "Right-click a frame to view.\n" ..
        "Private photos are excluded.")
    meta:set_string("infotext",
        "Manor Photo Wall — right-click frames to view photos")

    minetest.log("action", "[photo_wall] Manor photo frames placed")
end

-- Register to run after city build
minetest.register_on_joinplayer(function(player)
    local storage = minetest.get_mod_storage()
    if not storage then
        minetest.log("warning", "[photo_wall] mod storage unavailable, placing frames unconditionally")
        minetest.after(3, place_manor_frames)
        return
    end
    if storage:get_int("frames_placed") ~= 1 then
        minetest.after(3, function()
            place_manor_frames()
            storage:set_int("frames_placed", 1)
        end)
    end
end)

-- Chat command to refresh photo cache
minetest.register_chatcommand("refresh_photos", {
    description = "Refresh the photo-wall cache from the Bridge",
    func = function(name)
        _photo_cache = nil
        _cache_time = 0
        local photos = fetch_photos()
        if photos then
            return true, "Loaded " .. #photos .. " gallery photos from Bridge."
        else
            return false, "Could not load photos. Is the Keep online?"
        end
    end,
})
