-- bridge_client.lua — HTTP client for the Macksie City Bridge sidecar.
--
-- All communication with the Keep goes through the sidecar.
-- Lua never touches private keys, bearer tokens, or the Keep directly.

local SIDECAR_URL = minetest.settings:get("macksie.sidecar_url") or "http://127.0.0.1:7340"
local TIMEOUT_SECONDS = 5

macksie = {}
macksie._sidecar_url = SIDECAR_URL
macksie._connected = false
macksie._session = nil
macksie._identity = nil

-- Make an HTTP request to the sidecar.
-- The sidecar returns simplified JSON responses.
function macksie.sidecar_request(method, path, body)
    local url = SIDECAR_URL .. path
    local http = minetest.request_http_api()
    if not http then
        return nil, "HTTP API not available"
    end

    local request = {
        url = url,
        timeout = TIMEOUT_SECONDS * 1000,
        extra_headers = {"Content-Type: application/json"},
    }

    if method == "POST" and body then
        request.post_data = minetest.write_json(body)
    end

    local response = http.fetch_sync(request)
    if not response or not response.succeeded then
        return nil, "Request failed"
    end

    if response.status == 0 then
        return nil, "No response from sidecar"
    end

    local data = minetest.parse_json(response.data)
    if not data then
        return nil, "Invalid JSON response"
    end

    return data, nil
end

-- Check if the sidecar is reachable.
function macksie.check_connection()
    local data, err = macksie.sidecar_request("GET", "/status")
    if err then
        macksie._connected = false
        minetest.log("warning", "[macksie_core] Bridge sidecar check failed: " .. (err or "unknown"))
        return false, err
    end
    macksie._connected = true
    return true, nil
end

-- Get the current status (for HUD and chat commands).
function macksie.get_status()
    return {
        bridge_connected = macksie._connected,
        session_active = macksie._session ~= nil,
        identity = macksie._identity,
        sidecar_url = SIDECAR_URL,
    }
end

-- Periodic connection check (every 10 seconds).
local CHECK_INTERVAL = 10
local elapsed = 0

minetest.register_globalstep(function(dtime)
    elapsed = elapsed + dtime
    if elapsed >= CHECK_INTERVAL then
        elapsed = 0
        macksie.check_connection()
        macksie.update_hud_all()
    end
end)
