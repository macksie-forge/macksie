-- world_descriptor.lua — signed world metadata for portals.
--
-- A world descriptor identifies a Macksie-hosted world with:
--   - world_owner_identity (Macksie identity)
--   - world_name (human-readable)
--   - world_service_descriptor (signed by owner's Keep)
--
-- MRCP resolves the descriptor to a reachable address.

-- Demo world descriptor for the World Gate portal
macksie_portal = {}

macksie_portal.DEMO_WORLD = {
    world_name = "Scarlett's World",
    world_identity = "scarlett@macksie.com",
    world_type = "personal",
    -- In production, this would be a signed descriptor from
    -- Scarlett's Keep, verified by MRCP resolution.
    signed_descriptor = "(demo — not signed)",
    reachable = false,
}

-- Resolve a world descriptor through MRCP (when sidecar is connected).
function macksie_portal.resolve(descriptor)
    local data, err = macksie.bridge_call("mrcp/resolve", {
        identity = descriptor.world_identity,
    })
    if data then
        return {
            resolved = true,
            address = data.address,
            reachable = data.reachable or false,
            relay = data.relay,
        }
    end
    return {
        resolved = false,
        error = err or "resolution failed",
    }
end
