-- buildings.lua — Procedurally build the six Maxwell City locations.
--
-- Each building is placed on first world load using mod storage
-- to ensure it only happens once. The city is compact and walkable.

local storage = minetest.get_mod_storage()

-- ---------------------------------------------------------------------------
-- Building helpers
-- ---------------------------------------------------------------------------

local function set(pos, name)
    minetest.set_node(pos, {name = name})
end

local function fill_box(minp, maxp, name)
    for x = minp.x, maxp.x do
        for y = minp.y, maxp.y do
            for z = minp.z, maxp.z do
                set({x = x, y = y, z = z}, name)
            end
        end
    end
end

local function clear_box(minp, maxp)
    fill_box(minp, maxp, "air")
end

-- Build a room with walls, floor, ceiling, and a door opening.
-- origin: center of the floor
-- w, d: half-widths in x and z (interior)
-- h: interior height
-- wall: wall node name
-- floor: floor node name
-- ceiling: ceiling node name
-- door_face: "north" (z-), "south" (z+), "east" (x+), "west" (x-)
local function build_room(origin, w, d, h, wall, floor_node, ceiling, door_face)
    local cx, cy, cz = origin.x, origin.y, origin.z

    -- Floor
    fill_box(
        {x = cx - w - 1, y = cy - 1, z = cz - d - 1},
        {x = cx + w + 1, y = cy - 1, z = cz + d + 1},
        floor_node
    )

    -- Clear interior
    clear_box(
        {x = cx - w, y = cy, z = cz - d},
        {x = cx + w, y = cy + h - 1, z = cz + d}
    )

    -- North wall (z-)
    fill_box(
        {x = cx - w - 1, y = cy, z = cz - d - 1},
        {x = cx + w + 1, y = cy + h - 1, z = cz - d - 1},
        wall
    )
    -- South wall (z+)
    fill_box(
        {x = cx - w - 1, y = cy, z = cz + d + 1},
        {x = cx + w + 1, y = cy + h - 1, z = cz + d + 1},
        wall
    )
    -- West wall (x-)
    fill_box(
        {x = cx - w - 1, y = cy, z = cz - d},
        {x = cx - w - 1, y = cy + h - 1, z = cz + d},
        wall
    )
    -- East wall (x+)
    fill_box(
        {x = cx + w + 1, y = cy, z = cz - d},
        {x = cx + w + 1, y = cy + h - 1, z = cz + d},
        wall
    )

    -- Ceiling
    fill_box(
        {x = cx - w - 1, y = cy + h, z = cz - d - 1},
        {x = cx + w + 1, y = cy + h, z = cz + d + 1},
        ceiling
    )

    -- Door opening (2 wide, 3 tall)
    local door_pos
    if door_face == "north" then
        door_pos = {x = cx, y = cy, z = cz - d - 1}
    elseif door_face == "south" then
        door_pos = {x = cx, y = cy, z = cz + d + 1}
    elseif door_face == "east" then
        door_pos = {x = cx + w + 1, y = cy, z = cz}
    else -- west
        door_pos = {x = cx - w - 1, y = cy, z = cz}
    end

    -- Carve door opening (2 wide, 3 tall)
    if door_face == "north" or door_face == "south" then
        for dy = 0, 2 do
            set({x = door_pos.x, y = door_pos.y + dy, z = door_pos.z}, "air")
            set({x = door_pos.x + 1, y = door_pos.y + dy, z = door_pos.z}, "air")
        end
    else
        for dy = 0, 2 do
            set({x = door_pos.x, y = door_pos.y + dy, z = door_pos.z}, "air")
            set({x = door_pos.x, y = door_pos.y + dy, z = door_pos.z + 1}, "air")
        end
    end

    return door_pos
end

-- Place a path between two points at y level
local function build_path(from, to, y, width, node_name)
    node_name = node_name or "default:cobble"
    width = width or 2
    local hw = math.floor(width / 2)

    if math.abs(from.x - to.x) > math.abs(from.z - to.z) then
        -- Mostly east-west
        local minx = math.min(from.x, to.x)
        local maxx = math.max(from.x, to.x)
        for x = minx, maxx do
            for w = -hw, hw do
                local z = from.z + w
                local pos = {x = x, y = y, z = z}
                local existing = minetest.get_node(pos)
                if existing.name == "air" or existing.name == "default:dirt_with_grass" then
                    set(pos, node_name)
                end
            end
        end
    else
        -- Mostly north-south
        local minz = math.min(from.z, to.z)
        local maxz = math.max(from.z, to.z)
        for z = minz, maxz do
            for w = -hw, hw do
                local x = from.x + w
                local pos = {x = x, y = y, z = z}
                local existing = minetest.get_node(pos)
                if existing.name == "air" or existing.name == "default:dirt_with_grass" then
                    set(pos, node_name)
                end
            end
        end
    end
end

-- Place a wall sign with text
local function place_sign(pos, text, facedir)
    set(pos, "default:sign_wall_wood")
    local meta = minetest.get_meta(pos)
    meta:set_string("text", text)
    meta:set_string("infotext", text)
    if facedir then
        local node = minetest.get_node(pos)
        node.param2 = facedir
        minetest.set_node(pos, node)
    end
end

-- Place torches at regular intervals along walls
local function place_torches(positions)
    for _, pos in ipairs(positions) do
        set(pos, "default:torch")
    end
end

-- ---------------------------------------------------------------------------
-- City layout
-- ---------------------------------------------------------------------------

local PLAZA_CENTER = {x = 0, y = 1, z = 0}
local MANOR_POS    = {x = 28, y = 1, z = 0}
local PORTRAIT_POS = {x = -28, y = 1, z = 0}
local VAULT_POS    = {x = 0, y = 1, z = -28}
local CHRONICLE_POS = {x = 0, y = 1, z = 28}
local MELEE_POS    = {x = 28, y = 1, z = 28}

-- ---------------------------------------------------------------------------
-- Location 1: Arrival Plaza
-- ---------------------------------------------------------------------------

local function build_plaza()
    local cx, cy, cz = PLAZA_CENTER.x, PLAZA_CENTER.y, PLAZA_CENTER.z

    -- Clear the area and lay a large cobblestone plaza floor
    clear_box({x = cx - 10, y = cy, z = cz - 10}, {x = cx + 10, y = cy + 6, z = cz + 10})

    -- Plaza floor (stone brick center, cobble border)
    for x = cx - 10, cx + 10 do
        for z = cz - 10, cz + 10 do
            local dist = math.abs(x - cx) + math.abs(z - cz)
            if dist <= 12 then
                set({x = x, y = 0, z = z}, "default:stonebrick")
            else
                set({x = x, y = 0, z = z}, "default:cobble")
            end
        end
    end

    -- Central fountain (stone pillar with water)
    fill_box({x = cx - 1, y = 1, z = cz - 1}, {x = cx + 1, y = 1, z = cz + 1}, "default:stone")
    set({x = cx, y = 2, z = cz}, "default:stone")
    set({x = cx, y = 3, z = cz}, "default:stone")

    -- Arrival obelisk
    fill_box({x = cx - 5, y = 1, z = cz}, {x = cx - 5, y = 5, z = cz}, "default:obsidian")
    place_sign({x = cx - 5, y = 3, z = cz - 1},
        "MAXWELL CITY\nA Macksie World\n\nWalk to explore the six Wards.\n" ..
        "This is a node-hosted world —\nnot a cloud profile.\n\n" ..
        "Plaza · Manor · Portrait\nVault · Chronicle · Melee")

    -- Torches around the plaza
    local torch_positions = {
        {x = cx - 8, y = 1, z = cz - 8}, {x = cx + 8, y = 1, z = cz - 8},
        {x = cx - 8, y = 1, z = cz + 8}, {x = cx + 8, y = 1, z = cz + 8},
        {x = cx - 4, y = 1, z = cz - 8}, {x = cx + 4, y = 1, z = cz - 8},
        {x = cx - 4, y = 1, z = cz + 8}, {x = cx + 4, y = 1, z = cz + 8},
    }
    place_torches(torch_positions)

    -- Paths to each building
    build_path({x = cx + 10, y = 0, z = cz}, {x = MANOR_POS.x - 7, y = 0, z = cz}, 0, 3, "default:cobble")
    build_path({x = cx - 10, y = 0, z = cz}, {x = PORTRAIT_POS.x + 7, y = 0, z = cz}, 0, 3, "default:cobble")
    build_path({x = cx, y = 0, z = cz - 10}, {x = VAULT_POS.x, y = 0, z = VAULT_POS.z + 7}, 0, 3, "default:cobble")
    build_path({x = cx, y = 0, z = cz + 10}, {x = CHRONICLE_POS.x, y = 0, z = CHRONICLE_POS.z - 7}, 0, 3, "default:cobble")
    build_path({x = cx + 10, y = 0, z = cz + 10}, {x = MELEE_POS.x - 7, y = 0, z = MELEE_POS.z}, 0, 3, "default:cobble")

    minetest.log("action", "[macksie_city] Arrival Plaza built")
end

-- ---------------------------------------------------------------------------
-- Location 2: Maxwell Manor
-- ---------------------------------------------------------------------------

local function build_manor()
    local origin = {x = MANOR_POS.x, y = MANOR_POS.y, z = MANOR_POS.z}

    -- Exterior: dark stone with gold accents — Macksie black-and-gold identity
    local door = build_room(origin, 5, 6, 5,
        "default:obsidianbrick", "default:wood", "default:obsidianbrick", "west")

    -- Gold trim along all wall bases (Macksie brand)
    for x = origin.x - 5, origin.x + 5 do
        set({x = x, y = 1, z = origin.z - 6}, "default:goldblock")
        set({x = x, y = 1, z = origin.z + 6}, "default:goldblock")
    end
    for z = origin.z - 5, origin.z + 5 do
        set({x = origin.x - 5, y = 1, z = z}, "default:goldblock")
        set({x = origin.x + 5, y = 1, z = z}, "default:goldblock")
    end

    -- Gold crown above the door (east-facing entrance)
    set({x = origin.x + 5, y = 4, z = origin.z}, "default:goldblock")
    set({x = origin.x + 5, y = 4, z = origin.z + 1}, "default:goldblock")

    -- Manor entrance sign
    place_sign({x = origin.x + 5, y = 3, z = origin.z - 2},
        "MAXWELL MANOR\n\nThe Keeper's home.\n\n" ..
        "No overlords.\nSmall Crowns.\nFree people.\nOpen code.\n\n" ..
        "Walk inside to see the\nBridge-backed photo wall.")

    -- Interior: central table
    fill_box(
        {x = origin.x - 1, y = 1, z = origin.z - 1},
        {x = origin.x + 1, y = 1, z = origin.z + 1},
        "default:wood"
    )

    -- Manor marker on the table
    set({x = origin.x, y = 2, z = origin.z}, "macksie_city:manor_marker")

    -- Photo wall frames on the NORTH wall (z-)
    -- Three frames at eye level with gold borders
    -- Frame 1 (left)
    set({x = origin.x - 2, y = 3, z = origin.z - 5}, "macksie_media:photo_frame_1")
    set({x = origin.x - 2, y = 3, z = origin.z - 6}, "default:goldblock")
    -- Frame 2 (center)
    set({x = origin.x, y = 3, z = origin.z - 5}, "macksie_media:photo_frame_2")
    set({x = origin.x, y = 3, z = origin.z - 6}, "default:goldblock")
    -- Frame 3 (right)
    set({x = origin.x + 2, y = 3, z = origin.z - 5}, "macksie_media:photo_frame_3")
    set({x = origin.x + 2, y = 3, z = origin.z - 6}, "default:goldblock")

    -- Gold trim strip below the photo frames
    for x = origin.x - 3, origin.x + 3 do
        set({x = x, y = 2, z = origin.z - 5}, "default:goldblock")
    end

    -- "PHOTO WALL" sign above frames
    place_sign({x = origin.x, y = 4, z = origin.z - 5},
        "MANOR PHOTO WALL\n\nGallery-worthy photos\nfrom your Vault.\n" ..
        "Right-click a frame\nto view + record.")

    -- Bookshelves on back wall
    fill_box(
        {x = origin.x - 4, y = 1, z = origin.z + 5},
        {x = origin.x + 4, y = 3, z = origin.z + 5},
        "default:bookshelf"
    )

    -- Torches (warm interior lighting)
    set({x = origin.x - 4, y = 4, z = origin.z - 4}, "default:torch")
    set({x = origin.x + 4, y = 4, z = origin.z - 4}, "default:torch")
    set({x = origin.x - 4, y = 4, z = origin.z + 4}, "default:torch")
    set({x = origin.x + 4, y = 4, z = origin.z + 4}, "default:torch")
    -- Torch above each photo frame
    set({x = origin.x - 2, y = 4, z = origin.z - 5}, "default:torch")
    set({x = origin.x, y = 4, z = origin.z - 5}, "default:torch")
    set({x = origin.x + 2, y = 4, z = origin.z - 5}, "default:torch")

    minetest.log("action", "[macksie_city] Maxwell Manor built with photo wall")
end

-- ---------------------------------------------------------------------------
-- Location 3: Portrait Studio
-- ---------------------------------------------------------------------------

local function build_portrait_studio()
    local origin = {x = PORTRAIT_POS.x, y = PORTRAIT_POS.y, z = PORTRAIT_POS.z}

    -- Building: wood walls with glass windows
    local door = build_room(origin, 3, 4, 4,
        "default:wood", "default:pine_wood", "default:wood", "east")

    -- Portrait Studio sign
    place_sign({x = origin.x + 4, y = 3, z = origin.z},
        "PORTRAIT STUDIO\n\nYour Macksie identity,\ndisplayed in-world.\n" ..
        "Reads your profile through\nthe Bridge protocol.")

    -- Portrait frames on walls (interactive)
    set({x = origin.x, y = 2, z = origin.z}, "macksie_city:portrait_frame")

    -- Additional decorative frames
    set({x = origin.x - 2, y = 2, z = origin.z - 3}, "macksie_media:empty_frame")
    set({x = origin.x, y = 2, z = origin.z - 3}, "macksie_media:empty_frame")
    set({x = origin.x + 2, y = 2, z = origin.z - 3}, "macksie_media:empty_frame")

    -- Mirror (glass block on wall)
    set({x = origin.x, y = 2, z = origin.z + 3}, "default:glass")

    -- Torches
    set({x = origin.x - 2, y = 3, z = origin.z}, "default:torch")
    set({x = origin.x + 2, y = 3, z = origin.z}, "default:torch")

    -- Raised wooden platform
    for x = origin.x - 2, origin.x + 2 do
        for z = origin.z - 2, origin.z + 2 do
            set({x = x, y = 1, z = z}, "stairs:slab_wood")
        end
    end

    minetest.log("action", "[macksie_city] Portrait Studio built")
end

-- ---------------------------------------------------------------------------
-- Location 4: Vault Gallery
-- ---------------------------------------------------------------------------

local function build_vault_gallery()
    local origin = {x = VAULT_POS.x, y = VAULT_POS.y, z = VAULT_POS.z}

    -- Dark, prestigious building — obsidian brick
    local door = build_room(origin, 5, 4, 5,
        "default:obsidianbrick", "default:obsidian", "default:obsidianbrick", "south")

    -- Vault Gallery sign
    place_sign({x = origin.x, y = 3, z = origin.z + 5},
        "VAULT GALLERY\n\nYour encrypted files,\ndisplayed on the walls.\n" ..
        "Only gallery-worthy photos\nare shown. No arbitrary\nVault paths exposed.")

    -- Gallery walls with photo frames (the interactive gallery_wall nodes)
    -- Back wall
    set({x = origin.x - 3, y = 2, z = origin.z - 3}, "macksie_city:gallery_wall")
    set({x = origin.x - 1, y = 2, z = origin.z - 3}, "macksie_city:gallery_wall")
    set({x = origin.x + 1, y = 2, z = origin.z - 3}, "macksie_city:gallery_wall")
    set({x = origin.x + 3, y = 2, z = origin.z - 3}, "macksie_city:gallery_wall")

    -- Side walls
    set({x = origin.x - 4, y = 2, z = origin.z - 1}, "macksie_city:gallery_wall")
    set({x = origin.x - 4, y = 2, z = origin.z + 1}, "macksie_city:gallery_wall")
    set({x = origin.x + 4, y = 2, z = origin.z - 1}, "macksie_city:gallery_wall")
    set({x = origin.x + 4, y = 2, z = origin.z + 1}, "macksie_city:gallery_wall")

    -- Gold trim (gold block accents along base)
    fill_box(
        {x = origin.x - 4, y = 1, z = origin.z - 3},
        {x = origin.x + 4, y = 1, z = origin.z - 3},
        "default:goldblock"
    )

    -- Dim lighting (torches in corners, high)
    set({x = origin.x - 4, y = 4, z = origin.z - 3}, "default:torch")
    set({x = origin.x + 4, y = 4, z = origin.z - 3}, "default:torch")
    set({x = origin.x - 4, y = 4, z = origin.z + 3}, "default:torch")
    set({x = origin.x + 4, y = 4, z = origin.z + 3}, "default:torch")

    -- Central pedestal
    set({x = origin.x, y = 1, z = origin.z}, "default:obsidian")
    set({x = origin.x, y = 2, z = origin.z}, "default:goldblock")

    minetest.log("action", "[macksie_city] Vault Gallery built")
end

-- ---------------------------------------------------------------------------
-- Location 5: Chronicle Museum
-- ---------------------------------------------------------------------------

local function build_chronicle_museum()
    local origin = {x = CHRONICLE_POS.x, y = CHRONICLE_POS.y, z = CHRONICLE_POS.z}

    -- Sandstone building — warm, scholarly feel
    local door = build_room(origin, 5, 5, 5,
        "default:sandstonebrick", "default:sandstone", "default:sandstonebrick", "north")

    -- Museum sign
    place_sign({x = origin.x, y = 3, z = origin.z - 6},
        "CHRONICLE MUSEUM\n\nYour signed history,\npersisted forever.\n" ..
        "Events survive Core restarts\nvia the continuity ledger.")

    -- Timeline walls — bookshelves representing history
    fill_box(
        {x = origin.x - 4, y = 1, z = origin.z - 4},
        {x = origin.x - 4, y = 4, z = origin.z + 4},
        "default:bookshelf"
    )
    fill_box(
        {x = origin.x + 4, y = 1, z = origin.z - 4},
        {x = origin.x + 4, y = 4, z = origin.z + 4},
        "default:bookshelf"
    )

    -- Central pedestal (interactive chronicle node)
    set({x = origin.x, y = 1, z = origin.z}, "macksie_city:chronicle_pedestal")

    -- Display pedestals along the hall
    set({x = origin.x - 2, y = 1, z = origin.z - 2}, "default:sandstone")
    set({x = origin.x + 2, y = 1, z = origin.z - 2}, "default:sandstone")
    set({x = origin.x - 2, y = 1, z = origin.z + 2}, "default:sandstone")
    set({x = origin.x + 2, y = 1, z = origin.z + 2}, "default:sandstone")

    -- Torches
    set({x = origin.x - 3, y = 4, z = origin.z}, "default:torch")
    set({x = origin.x + 3, y = 4, z = origin.z}, "default:torch")
    set({x = origin.x, y = 4, z = origin.z - 3}, "default:torch")
    set({x = origin.x, y = 4, z = origin.z + 3}, "default:torch")

    minetest.log("action", "[macksie_city] Chronicle Museum built")
end

-- ---------------------------------------------------------------------------
-- Location 6: Melee Arcade & World Gate
-- ---------------------------------------------------------------------------

local function build_melee_arcade()
    local origin = {x = MELEE_POS.x, y = MELEE_POS.y, z = MELEE_POS.z}

    -- Industrial building — steel and stone
    local door = build_room(origin, 5, 5, 5,
        "default:stonebrick", "default:steelblock", "default:steelblock", "west")

    -- Arcade sign
    place_sign({x = origin.x - 6, y = 3, z = origin.z},
        "MELEE ARCADE\n\nGames, tournaments,\nemulators.\n\n" ..
        "WORLD GATE\nPortals to other\nMacksie worlds.")

    -- Arcade cabinet (interactive)
    set({x = origin.x - 3, y = 1, z = origin.z - 3}, "macksie_city:arcade_cabinet")

    -- Second arcade cabinet
    set({x = origin.x - 3, y = 1, z = origin.z}, "macksie_city:arcade_cabinet")

    -- World Gate portal (glowing, interactive)
    set({x = origin.x + 3, y = 1, z = origin.z}, "macksie_city:world_portal")

    -- Portal frame (obsidian arch around the portal)
    fill_box(
        {x = origin.x + 2, y = 1, z = origin.z - 1},
        {x = origin.x + 2, y = 4, z = origin.z - 1},
        "default:obsidian"
    )
    fill_box(
        {x = origin.x + 4, y = 1, z = origin.z - 1},
        {x = origin.x + 4, y = 4, z = origin.z - 1},
        "default:obsidian"
    )
    fill_box(
        {x = origin.x + 2, y = 4, z = origin.z - 1},
        {x = origin.x + 4, y = 4, z = origin.z - 1},
        "default:obsidian"
    )

    -- Steel block pedestals
    set({x = origin.x, y = 1, z = origin.z - 3}, "default:steelblock")
    set({x = origin.x, y = 1, z = origin.z + 3}, "default:steelblock")

    -- Torches
    set({x = origin.x - 4, y = 3, z = origin.z - 4}, "default:torch")
    set({x = origin.x + 4, y = 3, z = origin.z - 4}, "default:torch")
    set({x = origin.x - 4, y = 3, z = origin.z + 4}, "default:torch")
    set({x = origin.x + 4, y = 3, z = origin.z + 4}, "default:torch")
    set({x = origin.x + 3, y = 3, z = origin.z + 1}, "default:torch")

    minetest.log("action", "[macksie_city] Melee Arcade & World Gate built")
end

-- ---------------------------------------------------------------------------
-- Ground plane — flatten the area and add grass
-- ---------------------------------------------------------------------------

local function build_ground()
    for x = -45, 55 do
        for z = -45, 55 do
            -- Top layer: grass
            set({x = x, y = 0, z = z}, "default:dirt_with_grass")
            -- Fill below
            for y = -3, -1 do
                set({x = x, y = y, z = z}, "default:dirt")
            end
            set({x = x, y = -4, z = z}, "default:stone")
            -- Clear above ground
            for y = 1, 10 do
                local n = minetest.get_node({x = x, y = y, z = z})
                if n.name ~= "ignore" and n.name ~= "air" then
                    set({x = x, y = y, z = z}, "air")
                end
            end
        end
    end
    minetest.log("action", "[macksie_city] Ground plane built")
end

-- ---------------------------------------------------------------------------
-- Master build function
-- ---------------------------------------------------------------------------

local function build_city()
    if storage:get_int("city_built") == 1 then
        minetest.log("action", "[macksie_city] City already built, skipping")
        return
    end

    minetest.log("action", "[macksie_city] Building Maxwell City...")

    build_ground()
    build_plaza()
    build_manor()
    build_portrait_studio()
    build_vault_gallery()
    build_chronicle_museum()
    build_melee_arcade()

    storage:set_int("city_built", 1)
    minetest.log("action", "[macksie_city] Maxwell City construction complete!")
end

-- Build on first player join
minetest.register_on_joinplayer(function(player)
    if storage:get_int("city_built") ~= 1 then
        minetest.after(1, build_city)
    end
end)
