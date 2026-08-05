-- session.lua — Bridge session lifecycle.
--
-- The session is established when a player joins the world.
-- The sidecar handles the actual Ed25519 signing — Lua only
-- receives the session result (identity name, session status).

-- Attempt to open a Bridge session for a player.
function macksie.open_session(player_name)
    local data, err = macksie.sidecar_request("POST", "/session/open", {
        player_name = player_name,
    })
    if err then
        minetest.log("warning", "[macksie_core] Session open failed: " .. err)
        return false, err
    end

    if data.status == "granted" then
        macksie._session = {
            session_id = data.session_id,
            identity = data.identity,
            capabilities = data.capabilities or {},
            expires_at = data.expires_at_unix,
        }
        macksie._identity = data.identity
        minetest.log("action",
            "[macksie_core] Session granted for " .. data.identity)
        return true, nil
    else
        minetest.log("warning",
            "[macksie_core] Session denied: " .. (data.reason or "unknown"))
        return false, data.reason or "session denied"
    end
end

-- Close the Bridge session.
function macksie.close_session()
    if not macksie._session then
        return
    end
    macksie.sidecar_request("POST", "/session/close", {
        session_id = macksie._session.session_id,
    })
    macksie._session = nil
    macksie._identity = nil
    minetest.log("action", "[macksie_core] Session closed")
end

-- Request data from the Keep through the sidecar.
-- The sidecar enforces capability checks.
function macksie.bridge_call(endpoint, payload)
    if not macksie._session then
        return nil, "no active session"
    end
    if not macksie._connected then
        return nil, "bridge disconnected"
    end

    local data, err = macksie.sidecar_request("POST", "/bridge/" .. endpoint, {
        session_id = macksie._session.session_id,
        payload = payload or {},
    })
    if err then
        return nil, err
    end
    return data, nil
end

-- Open session when a player joins.
minetest.register_on_joinplayer(function(player)
    local name = player:get_player_name()

    if not macksie._connected then
        minetest.chat_send_player(name,
            "[Macksie City] Bridge sidecar is not connected. " ..
            "The city is in offline mode.")
        return
    end

    local ok, err = macksie.open_session(name)
    if ok then
        minetest.chat_send_player(name,
            "[Macksie City] Welcome, " .. macksie._identity ..
            ". Bridge session active.")
    else
        minetest.chat_send_player(name,
            "[Macksie City] Could not establish Bridge session: " ..
            (err or "unknown error") ..
            ". The city is in offline mode.")
    end
end)

-- Close session when a player leaves.
minetest.register_on_leaveplayer(function()
    macksie.close_session()
end)

-- Close session on shutdown.
minetest.register_on_shutdown(function()
    macksie.close_session()
end)
