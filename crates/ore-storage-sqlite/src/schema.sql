-- OreLauncher Alpha SQLite Schema (v1)
-- Alpha stage rule: no legacy migrations; schema changes bump SCHEMA_VERSION and rebuild cleanly.

CREATE TABLE IF NOT EXISTS schema_meta (
    key   TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS accounts (
    id                TEXT PRIMARY KEY NOT NULL,
    provider          TEXT NOT NULL,
    mc_uuid           TEXT NOT NULL,
    username          TEXT NOT NULL,
    avatar_url        TEXT,
    is_active         INTEGER NOT NULL DEFAULT 0 CHECK (is_active IN (0, 1)),
    token_expires_at  TEXT NOT NULL,
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL,
    UNIQUE(provider, mc_uuid)
);
CREATE INDEX IF NOT EXISTS idx_accounts_active ON accounts(is_active);

CREATE TABLE IF NOT EXISTS instances (
    id                TEXT PRIMARY KEY NOT NULL,
    slug              TEXT NOT NULL UNIQUE,
    name              TEXT NOT NULL,
    edition           TEXT NOT NULL,
    game_version      TEXT NOT NULL,
    loader_kind       TEXT NOT NULL DEFAULT 'vanilla',
    loader_version    TEXT,
    icon_ref          TEXT,
    status            TEXT NOT NULL DEFAULT 'draft',
    edition_config    TEXT NOT NULL,
    total_play_secs   INTEGER NOT NULL DEFAULT 0,
    last_played_at    TEXT,
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_instances_edition ON instances(edition);
CREATE INDEX IF NOT EXISTS idx_instances_last_played ON instances(last_played_at DESC);

CREATE TABLE IF NOT EXISTS java_runtimes (
    id                TEXT PRIMARY KEY NOT NULL,
    path              TEXT NOT NULL UNIQUE,
    major_version     INTEGER NOT NULL,
    full_version      TEXT NOT NULL,
    vendor            TEXT NOT NULL,
    arch              TEXT NOT NULL,
    is_managed        INTEGER NOT NULL DEFAULT 0 CHECK (is_managed IN (0, 1)),
    is_valid          INTEGER NOT NULL DEFAULT 1 CHECK (is_valid IN (0, 1)),
    last_verified_at  TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_java_major_arch ON java_runtimes(major_version, arch);

CREATE TABLE IF NOT EXISTS play_sessions (
    id                TEXT PRIMARY KEY NOT NULL,
    instance_id       TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
    account_id        TEXT REFERENCES accounts(id) ON DELETE SET NULL,
    started_at        TEXT NOT NULL,
    ended_at          TEXT,
    duration_secs     INTEGER NOT NULL DEFAULT 0,
    exit_code         INTEGER,
    crash_summary     TEXT
);
CREATE INDEX IF NOT EXISTS idx_sessions_instance ON play_sessions(instance_id, started_at DESC);

CREATE TABLE IF NOT EXISTS app_settings (
    section           TEXT PRIMARY KEY NOT NULL,
    payload_json      TEXT NOT NULL,
    updated_at        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS meta_cache (
    cache_key         TEXT PRIMARY KEY NOT NULL,
    etag              TEXT,
    payload_json      TEXT NOT NULL,
    fetched_at        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS secret_vault_fallback (
    account_id        TEXT PRIMARY KEY NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    nonce_b64         TEXT NOT NULL,
    ciphertext_b64    TEXT NOT NULL,
    updated_at        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS app_secrets (
    secret_key        TEXT PRIMARY KEY NOT NULL,
    nonce_b64         TEXT NOT NULL,
    ciphertext_b64    TEXT NOT NULL,
    updated_at        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS instance_mod_records (
    instance_id       TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
    provider          TEXT NOT NULL DEFAULT 'modrinth',
    project_id        TEXT NOT NULL,
    project_slug      TEXT NOT NULL,
    project_title     TEXT NOT NULL,
    content_kind      TEXT NOT NULL DEFAULT 'mod',
    version_id        TEXT NOT NULL,
    version_number    TEXT NOT NULL,
    file_name         TEXT NOT NULL,
    file_sha1         TEXT,
    file_sha512       TEXT,
    installed_as_dep  INTEGER NOT NULL DEFAULT 0 CHECK (installed_as_dep IN (0, 1)),
    installed_at      TEXT NOT NULL,
    PRIMARY KEY (instance_id, provider, project_id)
);
CREATE INDEX IF NOT EXISTS idx_instance_mods_file
    ON instance_mod_records(instance_id, file_name);

CREATE TABLE IF NOT EXISTS instance_mod_dependencies (
    instance_id         TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
    provider            TEXT NOT NULL DEFAULT 'modrinth',
    project_id          TEXT NOT NULL,
    dep_project_id      TEXT NOT NULL,
    dep_version_id      TEXT,
    dep_project_title   TEXT,
    dep_file_name       TEXT,
    dependency_type     TEXT NOT NULL,
    PRIMARY KEY (instance_id, provider, project_id, dep_project_id),
    FOREIGN KEY (instance_id, provider, project_id)
        REFERENCES instance_mod_records(instance_id, provider, project_id)
        ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_mod_deps_target
    ON instance_mod_dependencies(instance_id, dep_project_id);
