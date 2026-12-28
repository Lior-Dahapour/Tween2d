-- Skins. Comments inside a table are kept in the project file, where the AI reads them;
-- those outside are not.

CREATE TABLE IF NOT EXISTS skins (
    id        BLOB PRIMARY KEY NOT NULL DEFAULT (randomblob(16)),
    skeleton  BLOB NOT NULL REFERENCES skeletons(id) ON DELETE CASCADE,
    name      TEXT NOT NULL,
    UNIQUE (skeleton, name)
) STRICT;

CREATE TABLE IF NOT EXISTS images (
    -- Shared by every skin in the project, whatever its skeleton.
    id    BLOB PRIMARY KEY NOT NULL DEFAULT (randomblob(16)),
    name  TEXT NOT NULL UNIQUE,
    png   BLOB NOT NULL  -- the file's own bytes
) STRICT;

CREATE TABLE IF NOT EXISTS drawables (
    -- What a skin shows in a slot: a whole image, or an image on a mesh.
    id        BLOB PRIMARY KEY NOT NULL DEFAULT (randomblob(16)),
    skin      BLOB NOT NULL REFERENCES skins(id) ON DELETE CASCADE,
    slot      BLOB NOT NULL REFERENCES slots(id),
    kind      TEXT NOT NULL CHECK (kind IN ('image', 'mesh')),
    image     BLOB NOT NULL REFERENCES images(id),
    x         REAL NOT NULL DEFAULT 0,  -- the image's center, from the slot's bone; a mesh doesn't use these five
    y         REAL NOT NULL DEFAULT 0,
    rotation  REAL NOT NULL DEFAULT 0,  -- radians, counterclockwise
    scale_x   REAL NOT NULL DEFAULT 1,
    scale_y   REAL NOT NULL DEFAULT 1,
    UNIQUE (skin, slot)
) STRICT;

CREATE TABLE IF NOT EXISTS mesh_vertices (
    -- A mesh's vertices. One without weights follows its slot's bone.
    drawable  BLOB NOT NULL REFERENCES drawables(id) ON DELETE CASCADE,
    number    INTEGER NOT NULL,  -- what triangles and weights call it; each mesh has its own 0
    x         REAL NOT NULL,     -- in the setup pose, relative to the skeleton, not a bone
    y         REAL NOT NULL,
    u         REAL NOT NULL,     -- in the image: (0, 0) top left, (1, 1) bottom right
    v         REAL NOT NULL,
    PRIMARY KEY (drawable, number)
) STRICT, WITHOUT ROWID;  -- small rows, found only by their key: stored once, not twice

CREATE TABLE IF NOT EXISTS mesh_weights (
    -- The bones that pull a vertex: at most 4, their weights summing to 1.
    drawable  BLOB NOT NULL,
    vertex    INTEGER NOT NULL,
    bone      BLOB NOT NULL REFERENCES bones(id),
    weight    REAL NOT NULL,
    PRIMARY KEY (drawable, vertex, bone),
    FOREIGN KEY (drawable, vertex) REFERENCES mesh_vertices (drawable, number) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS mesh_triangles (
    -- A mesh's triangles: the numbers of their three vertices.
    drawable  BLOB NOT NULL REFERENCES drawables(id) ON DELETE CASCADE,
    a         INTEGER NOT NULL,
    b         INTEGER NOT NULL,
    c         INTEGER NOT NULL,
    PRIMARY KEY (drawable, a, b, c),
    FOREIGN KEY (drawable, a) REFERENCES mesh_vertices (drawable, number),
    FOREIGN KEY (drawable, b) REFERENCES mesh_vertices (drawable, number),
    FOREIGN KEY (drawable, c) REFERENCES mesh_vertices (drawable, number)
) STRICT, WITHOUT ROWID;
