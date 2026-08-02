-- Macksie Melee — Luanti mod
--
-- Announces game sessions to the local Macksie Keep, records match
-- results, and manages replays. Requires a running Macksie Core on
-- 127.0.0.1:7331 (the default local API port).

local MOD_NAME = "macksie_melee"
local KEEP_URL = minetest.settings:get("macksie_keep_url") or "http://127.0.0.1:7331"
local ANNOUNCE_INTERVAL = 120 -- seconds between re-announcements
local GAME_ID = "luanti"

-- HTTP client (available in 5.4+ via core.request_http_fetch or Minetest's
-- built-in HTTP API if the HTTPRequest mod is loaded).
local http = nil
if core.request_http_fetch then
    http = core.request_http_fetch
elseif minetest.request_http_fetch then
    http = minetest.request_http_fetch
end

-- Session state
local session_id = nil
local host_device_id = nil
local announce_timer = 0

-- Per-player match tracking
local match_players = {} -- [player_name] = { score, outcome }

---------------------------------------------------------------------------
-- HTTP helpers
---------------------------------------------------------------------------

local function keep_post(path, body, callback)
    if not http then
        minetest.log("warning", "[" .. MOD_NAME .. "] No HTTP client available")
        return
    end

    local url = KEEP_URL .. path
    local json_body = minetest.write_json(body)

    http(url, {
        method = "POST",
        headers = { ["Content-Type"] = "application/json" },
        data = json_body,
    }, function(result)
        if result.code ~= 200 then
            minetest.log("warning", "[" .. MOD_NAME .. "] Keep returned " .. result.code .. ": " .. (result.body or ""))
        elseif callback then
            local ok, response = pcall(minetest.parse_json, result.body)
            if ok and response then
                callback(response)
            end
        end
    end)
end

local function keep_get(path, callback)
    if not http then return end

    local url = KEEP_URL .. path
    http(url, { method = "GET" }, function(result)
        if result.code == 200 and callback then
            local ok, response = pcall(minetest.parse_json, result.body)
            if ok and response then
                callback(response)
            end
        end
    end)
end

---------------------------------------------------------------------------
-- Session announcement
---------------------------------------------------------------------------

local function get_server_address()
    -- Try to get the server's external address from settings
    local address = minetest.settings:get("macksie_server_address")
    if address and address ~= "" then
        return address
    end

    -- Fall back to the server host
    local host = minetest.settings:get("server_address") or "127.0.0.1"
    local port = minetest.settings:get("port") or "30000"
    return host .. ":" .. port
end

local function announce_session()
    local address = get_server_address()
    local server_name = minetest.settings:get("server_name") or minetest.get_server_name()

    keep_post("/api/v1/melee/sessions", {
        game_title = server_name,
        netplay_address = address,
    }, function(response)
        if response and response.session_id then
            session_id = response.session_id
            minetest.log("action", "[" .. MOD_NAME .. "] Session announced: " .. session_id)
        end
    end)
end

---------------------------------------------------------------------------
-- Match result recording
---------------------------------------------------------------------------

local function record_match_result()
    if not session_id then return end

    local players = {}
    for name, data in pairs(match_players) do
        table.insert(players, {
            identity = name,
            score = data.score or 0,
            outcome = data.outcome or "Draw",
        })
    end

    if #players == 0 then return end

    keep_post("/api/v1/melee/matches", {
        session_id = session_id,
        game = GAME_ID,
        players = players,
    }, function(response)
        if response and response.result_id then
            minetest.log("action", "[" .. MOD_NAME .. "] Match result recorded: " .. response.result_id)
        end
    end)

    -- Reset for next match
    match_players = {}
end

---------------------------------------------------------------------------
-- Player tracking
---------------------------------------------------------------------------

minetest.register_on_joinplayer(function(player)
    local name = player:get_player_name()
    match_players[name] = { score = 0, outcome = "Draw" }
end)

minetest.register_on_leaveplayer(function(player)
    local name = player:get_player_name()
    match_players[name] = nil
end)

---------------------------------------------------------------------------
-- Score tracking (hook into kill/death events)
---------------------------------------------------------------------------

-- Track player vs player combat results
minetest.register_on_player_hpchange(function(player, hp_change, source)
    if hp_change >= 0 then return hp_change end

    local victim_name = player:get_player_name()

    -- Check if the source is another player
    if source and source:is_player() then
        local attacker_name = source:get_player_name()

        -- Update scores
        if match_players[attacker_name] then
            match_players[attacker_name].score = (match_players[attacker_name].score or 0) + 10
        end
        if match_players[victim_name] then
            match_players[victim_name].score = math.max(0, (match_players[victim_name].score or 0) - 5)
        end
    end

    return hp_change
end, true) -- true = run for every player

---------------------------------------------------------------------------
-- Chat commands
---------------------------------------------------------------------------

minetest.register_chatcommand("melee_start", {
    description = "Start a Macksie Melee session announcement",
    func = function(name)
        announce_session()
        return true, "Session announcement sent to Macksie Keep"
    end,
})

minetest.register_chatcommand("melee_result", {
    description = "Record match result to Macksie Keep",
    func = function(name)
        record_match_result()
        return true, "Match result recorded"
    end,
})

minetest.register_chatcommand("melee_status", {
    description = "Show current Melee session status",
    func = function(name)
        if session_id then
            return true, "Session active: " .. session_id
        else
            return false, "No active session. Use /melee_start to begin."
        end
    end,
})

---------------------------------------------------------------------------
-- Periodic re-announcement
---------------------------------------------------------------------------

minetest.register_globalstep(function(dtime)
    announce_timer = announce_timer + dtime
    if announce_timer >= ANNOUNCE_INTERVAL then
        announce_timer = 0
        if session_id then
            announce_session()
        end
    end
end)

---------------------------------------------------------------------------
-- Startup
---------------------------------------------------------------------------

minetest.register_on_shutdown(function()
    -- Could send a session-end event here in the future
    minetest.log("action", "[" .. MOD_NAME .. "] Shutting down Melee session")
end)

minetest.log("action", "[" .. MOD_NAME .. "] Macksie Melee mod loaded")
