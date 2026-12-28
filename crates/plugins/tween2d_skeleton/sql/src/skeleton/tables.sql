-- Skeletons. Comments inside a table are kept in the project file, where the AI reads them;
-- those outside are not.

CREATE TABLE IF NOT EXISTS skeletons (
    -- Run PRAGMA foreign_keys = ON first, each time you connect: without it, deleting a row
    -- leaves others that point to it, and the export fails.
    -- Every id is a 16-byte UUID; leave it out and SQLite makes one.
    id    BLOB PRIMARY KEY NOT NULL DEFAULT (randomblob(16)),
    name  TEXT NOT NULL UNIQUE
) STRICT;

CREATE TABLE IF NOT EXISTS bones (
    -- The setup pose, relative to the parent.
    id        BLOB PRIMARY KEY NOT NULL DEFAULT (randomblob(16)),
    skeleton  BLOB NOT NULL REFERENCES skeletons(id) ON DELETE CASCADE,
    parent    BLOB REFERENCES bones(id),  -- NULL: a root
    name      TEXT NOT NULL,
    x         REAL NOT NULL DEFAULT 0,
    y         REAL NOT NULL DEFAULT 0,
    rotation  REAL NOT NULL DEFAULT 0,    -- radians, counterclockwise
    scale_x   REAL NOT NULL DEFAULT 1,
    scale_y   REAL NOT NULL DEFAULT 1,
    UNIQUE (skeleton, name)
) STRICT;

CREATE TABLE IF NOT EXISTS slots (
    -- Places on bones that skins fill.
    id          BLOB PRIMARY KEY NOT NULL DEFAULT (randomblob(16)),
    skeleton    BLOB NOT NULL REFERENCES skeletons(id) ON DELETE CASCADE,
    bone        BLOB NOT NULL REFERENCES bones(id),
    name        TEXT NOT NULL,
    draw_order  INTEGER NOT NULL,            -- the lowest is at the back; the same: by name
    r           REAL NOT NULL DEFAULT 1,     -- the tint, in linear color
    g           REAL NOT NULL DEFAULT 1,
    b           REAL NOT NULL DEFAULT 1,
    a           REAL NOT NULL DEFAULT 1,
    hidden      INTEGER NOT NULL DEFAULT 0,  -- 1: until a clip shows it
    UNIQUE (skeleton, name)
) STRICT;

CREATE TABLE IF NOT EXISTS bone_groups (
    -- Bones that a layer clip takes over.
    id        BLOB PRIMARY KEY NOT NULL DEFAULT (randomblob(16)),
    skeleton  BLOB NOT NULL REFERENCES skeletons(id) ON DELETE CASCADE,
    name      TEXT NOT NULL,
    UNIQUE (skeleton, name)
) STRICT;

CREATE TABLE IF NOT EXISTS bone_group_bones (
    bone_group  BLOB NOT NULL REFERENCES bone_groups(id) ON DELETE CASCADE,
    bone        BLOB NOT NULL REFERENCES bones(id) ON DELETE CASCADE,
    PRIMARY KEY (bone_group, bone)
) STRICT;
