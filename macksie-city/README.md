# Macksie City

A handcrafted Luanti city that serves as the first playable Macksie
world. Connected to Macksie Core through the Bridge protocol.

**This is not a standalone game.** It requires a running Macksie
Core (the Keep) and the Macksie City Bridge sidecar to function
fully. Without them, the city loads with placeholder content and a
clear "Bridge disconnected" status.

## Six locations

1. **City Gate / Arrival Plaza** — Enter the world, authenticate
2. **Maxwell Manor** — Owner's space, node identity
3. **Portrait Studio** — Public profile display
4. **Vault Gallery** — Approved photos on the walls
5. **Chronicle Museum** — Persistent signed history
6. **Melee Arcade & World Gate** — Game launching, cross-node portals

## Requirements

- **Luanti 5.9+** (the renamed Minetest engine)
- **Macksie Core** running on localhost:7331 (or configured address)
- **Macksie City Bridge sidecar** on localhost:7340

## Installation

```bash
# 1. Install Luanti
# Fedora: dnf install luanti (or build from source)
# https://www.luanti.org/downloads/

# 2. Copy the game to your Luanti games directory
cp -r macksie-city/ ~/.minetest/games/macksie-city/
# or: cp -r macksie-city/ ~/.luanti/games/macksie-city/

# 3. Create a world using the Macksie City game
luanti --gameid macksie_city --worldname maxwell-city
```

## Launch

```bash
# Start Macksie Core (if not already running)
systemctl --user start macksie-core
# or: cd ~/macksie/core && cargo run --release

# Start the Bridge sidecar (when available)
# cd ~/macksie/city-bridge && cargo run --release

# Start the Luanti server (for multiplayer)
luanti --server --gameid macksie_city --worldname maxwell-city --port 30000

# Connect the Luanti client
luanti --go --address localhost --port 30000
```

## Without the Bridge sidecar

The city loads normally but shows "Bridge disconnected" in the HUD.
All six locations are present as walkable placeholders. No Macksie
data is displayed. No fake data is shown — the city is honest about
its connection state.

## License

See `LICENSE.md` for asset and code licensing details.

The Lua mods are licensed under the same terms as the Macksie
project. Placeholder textures use Luanti's built-in default
textures (LGPL 2.1+ / CC-BY-SA 3.0).

## Related

- `MACKSIE_CITY_ENGINEERING_PLAN.md` — full integration plan
- `KILLER_DEMO_EXECUTION_PLAN.md` — killer demo execution plan
- `macksie-games/bridge/spec/` — Bridge protocol specification
- `core/src/bridge.rs` — Bridge session store implementation
