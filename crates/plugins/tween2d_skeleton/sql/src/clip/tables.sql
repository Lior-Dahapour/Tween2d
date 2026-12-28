-- Clips. Comments inside a table are kept in the project file, where the AI reads them;
-- those outside are not.

CREATE TABLE IF NOT EXISTS clips (
    id        BLOB PRIMARY KEY NOT NULL DEFAULT (randomblob(16)),
    skeleton  BLOB NOT NULL REFERENCES skeletons(id) ON DELETE CASCADE,
    name      TEXT NOT NULL,
    layer     BLOB REFERENCES bone_groups(id),  -- the bones it takes over while another clip plays; NULL: a normal clip
    UNIQUE (skeleton, name)
) STRICT;

CREATE TABLE IF NOT EXISTS timelines (
    -- The keys of one bone or slot in a clip, as JSON:
    -- turn [[time, radians, curve], ...], move [[time, [x, y], curve], ...], show [[time, shown], ...].
    -- Times are seconds, each after the one before. Turn (radians) and move are offsets from the
    -- setup pose. A curve leads to the next key; the last key needs one too, though nothing uses it:
    -- {"Ease": "Linear"} (any of Bevy's EaseFunction) or {"Bezier": [[x, y], [x, y]]}.
    id    BLOB PRIMARY KEY NOT NULL DEFAULT (randomblob(16)),
    clip  BLOB NOT NULL REFERENCES clips(id) ON DELETE CASCADE,
    kind  TEXT NOT NULL CHECK (kind IN ('turn', 'move', 'show')),
    bone  BLOB REFERENCES bones(id) ON DELETE CASCADE,  -- turn, move
    slot  BLOB REFERENCES slots(id) ON DELETE CASCADE,  -- show
    keys  TEXT NOT NULL,
    CHECK (CASE kind WHEN 'show' THEN slot IS NOT NULL AND bone IS NULL
                     ELSE bone IS NOT NULL AND slot IS NULL END)
) STRICT;

-- One timeline per bone or slot per kind; also finds a clip's timelines.
CREATE UNIQUE INDEX IF NOT EXISTS timelines_target ON timelines (clip, kind, coalesce(bone, slot));

-- Finds the clips that move a bone.
CREATE INDEX IF NOT EXISTS timelines_bone ON timelines (bone);
