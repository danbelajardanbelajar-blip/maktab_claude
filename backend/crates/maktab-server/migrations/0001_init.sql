-- MAKTAB: skema awal.
-- Prinsip: PostgreSQL adalah sumber kebenaran. Teks asli disimpan apa adanya
-- (kolom `text`), tidak pernah dinormalisasi. Indeks pencarian dapat dibangun
-- ulang sepenuhnya dari tabel-tabel ini.

CREATE EXTENSION IF NOT EXISTS pg_trgm;

-- ---------------------------------------------------------------------------
-- Referensi
-- ---------------------------------------------------------------------------
CREATE TABLE languages (
    id          SMALLSERIAL PRIMARY KEY,
    code        TEXT NOT NULL UNIQUE,          -- ISO 639-1 / 639-3
    name        TEXT NOT NULL,
    direction   TEXT NOT NULL DEFAULT 'ltr' CHECK (direction IN ('ltr', 'rtl'))
);

CREATE TABLE madhhabs (
    id      SMALLSERIAL PRIMARY KEY,
    slug    TEXT NOT NULL UNIQUE,
    name    TEXT NOT NULL,
    name_ar TEXT
);

CREATE TABLE categories (
    id          BIGSERIAL PRIMARY KEY,
    parent_id   BIGINT REFERENCES categories(id) ON DELETE SET NULL,
    slug        TEXT NOT NULL UNIQUE,
    name        TEXT NOT NULL,
    name_ar     TEXT,
    description TEXT,
    sort_order  INT NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX categories_parent_idx ON categories(parent_id);

CREATE TABLE tags (
    id   BIGSERIAL PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL
);

-- Orang: pengarang, muhaqqiq, editor, penerjemah (peran ditentukan relasi).
CREATE TABLE persons (
    id              BIGSERIAL PRIMARY KEY,
    slug            TEXT NOT NULL UNIQUE,
    name            TEXT NOT NULL,            -- nama populer
    full_name       TEXT,
    name_ar         TEXT,
    transliteration TEXT,
    birth_h         INT,
    death_h         INT,
    birth_ce        INT,
    death_ce        INT,
    madhhab_id      SMALLINT REFERENCES madhhabs(id),
    bio             TEXT,
    search_label    TEXT NOT NULL DEFAULT '', -- turunan ternormalisasi untuk autocomplete
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX persons_label_trgm ON persons USING gin (search_label gin_trgm_ops);
CREATE INDEX persons_death_idx ON persons(death_h);

CREATE TABLE publishers (
    id         BIGSERIAL PRIMARY KEY,
    slug       TEXT NOT NULL UNIQUE,
    name       TEXT NOT NULL,
    city       TEXT,
    country    TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ---------------------------------------------------------------------------
-- Berkas sumber
-- ---------------------------------------------------------------------------
CREATE TABLE source_files (
    id           BIGSERIAL PRIMARY KEY,
    kind         TEXT NOT NULL CHECK (kind IN ('import', 'pdf', 'cover', 'export', 'backup')),
    filename     TEXT NOT NULL,
    mime         TEXT NOT NULL,
    size_bytes   BIGINT NOT NULL,
    sha256       TEXT NOT NULL,
    storage_path TEXT NOT NULL,              -- relatif terhadap STORAGE_DIR
    created_by   BIGINT,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX source_files_sha_idx ON source_files(sha256);

-- ---------------------------------------------------------------------------
-- Buku, edisi, jilid, bab, halaman
-- ---------------------------------------------------------------------------
CREATE TABLE books (
    id              BIGSERIAL PRIMARY KEY,
    slug            TEXT NOT NULL UNIQUE,
    title           TEXT NOT NULL,             -- judul asli
    alt_titles      TEXT[] NOT NULL DEFAULT '{}',
    short_title     TEXT,
    transliteration TEXT,
    popular_name    TEXT,
    description     TEXT,
    field           TEXT,                      -- bidang keilmuan
    language_id     SMALLINT REFERENCES languages(id),
    madhhab_id      SMALLINT REFERENCES madhhabs(id),
    status          TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published', 'archived')),
    verification    TEXT NOT NULL DEFAULT 'unverified' CHECK (verification IN ('unverified', 'in_review', 'verified', 'ocr_unverified')),
    access_level    SMALLINT NOT NULL DEFAULT 0, -- 0 publik, 1 pengguna terdaftar, 2 terbatas (editor+)
    rights          TEXT,                      -- informasi hak penggunaan
    digital_source  TEXT,
    cover_file_id   BIGINT REFERENCES source_files(id) ON DELETE SET NULL,
    search_label    TEXT NOT NULL DEFAULT '',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX books_label_trgm ON books USING gin (search_label gin_trgm_ops);
CREATE INDEX books_status_idx ON books(status, access_level);
CREATE INDEX books_created_idx ON books(created_at DESC);

CREATE TABLE book_authors (
    book_id   BIGINT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    person_id BIGINT NOT NULL REFERENCES persons(id) ON DELETE RESTRICT,
    ord       SMALLINT NOT NULL DEFAULT 0,
    PRIMARY KEY (book_id, person_id)
);
CREATE INDEX book_authors_person_idx ON book_authors(person_id);

CREATE TABLE book_categories (
    book_id     BIGINT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    category_id BIGINT NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    PRIMARY KEY (book_id, category_id)
);
CREATE INDEX book_categories_cat_idx ON book_categories(category_id);

CREATE TABLE book_tags (
    book_id BIGINT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    tag_id  BIGINT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (book_id, tag_id)
);

CREATE TABLE editions (
    id            BIGSERIAL PRIMARY KEY,
    book_id       BIGINT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    slug          TEXT NOT NULL,
    label         TEXT NOT NULL,             -- mis. "Dar al-Fikr, 1997"
    publisher_id  BIGINT REFERENCES publishers(id),
    place         TEXT,                      -- tempat terbit
    year_h        INT,
    year_ce       INT,
    printing      TEXT,                      -- cetakan
    edition_no    TEXT,
    isbn          TEXT,
    volume_count  INT NOT NULL DEFAULT 0,
    page_count    INT NOT NULL DEFAULT 0,
    is_default    BOOLEAN NOT NULL DEFAULT false,
    has_layers    BOOLEAN NOT NULL DEFAULT false, -- memiliki pemisahan matn/syarah/hasyiah
    verification  TEXT NOT NULL DEFAULT 'unverified' CHECK (verification IN ('unverified', 'in_review', 'verified', 'ocr_unverified')),
    notes         TEXT,
    source_file_id BIGINT REFERENCES source_files(id) ON DELETE SET NULL,
    pdf_file_id   BIGINT REFERENCES source_files(id) ON DELETE SET NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (book_id, slug)
);
CREATE UNIQUE INDEX editions_one_default ON editions(book_id) WHERE is_default;

CREATE TABLE edition_contributors (
    edition_id BIGINT NOT NULL REFERENCES editions(id) ON DELETE CASCADE,
    person_id  BIGINT NOT NULL REFERENCES persons(id) ON DELETE RESTRICT,
    role       TEXT NOT NULL CHECK (role IN ('muhaqqiq', 'editor', 'translator')),
    ord        SMALLINT NOT NULL DEFAULT 0,
    PRIMARY KEY (edition_id, person_id, role)
);
CREATE INDEX edition_contributors_person_idx ON edition_contributors(person_id);

CREATE TABLE volumes (
    id          BIGSERIAL PRIMARY KEY,
    edition_id  BIGINT NOT NULL REFERENCES editions(id) ON DELETE CASCADE,
    number      INT NOT NULL,                -- nomor jilid (1..n)
    label       TEXT,                        -- label asli, mis. "الجزء الأول"
    title       TEXT,
    page_count  INT NOT NULL DEFAULT 0,
    pdf_file_id BIGINT REFERENCES source_files(id) ON DELETE SET NULL,
    UNIQUE (edition_id, number)
);

CREATE TABLE chapters (
    id            BIGSERIAL PRIMARY KEY,
    edition_id    BIGINT NOT NULL REFERENCES editions(id) ON DELETE CASCADE,
    parent_id     BIGINT REFERENCES chapters(id) ON DELETE CASCADE,
    title         TEXT NOT NULL,
    level         SMALLINT NOT NULL DEFAULT 1,
    ord           INT NOT NULL,              -- urutan global dalam edisi
    start_page_id BIGINT,                    -- FK ditambahkan setelah tabel pages
    path          BIGINT[] NOT NULL DEFAULT '{}' -- id leluhur (akar → induk)
);
CREATE INDEX chapters_edition_idx ON chapters(edition_id, ord);

-- Halaman: pemisahan tegas antara ID internal, urutan digital, nomor cetak,
-- label asli, jilid, dan nomor halaman PDF.
CREATE TABLE pages (
    id           BIGSERIAL PRIMARY KEY,
    edition_id   BIGINT NOT NULL REFERENCES editions(id) ON DELETE CASCADE,
    volume_id    BIGINT NOT NULL REFERENCES volumes(id) ON DELETE CASCADE,
    seq          INT NOT NULL,               -- urutan digital dalam edisi (1..n)
    printed_no   INT,                        -- nomor halaman cetak (null bila nonnumerik/tanpa nomor)
    label        TEXT,                       -- label asli: "١٢", "ح", "xii"
    pdf_page     INT,
    kind         TEXT NOT NULL DEFAULT 'body' CHECK (kind IN ('front', 'body', 'back', 'unnumbered')),
    chapter_id   BIGINT REFERENCES chapters(id) ON DELETE SET NULL,
    text         TEXT NOT NULL,              -- TEKS ASLI, tidak pernah dinormalisasi
    char_count   INT NOT NULL DEFAULT 0,
    checksum     TEXT NOT NULL,              -- sha256 teks + catatan kaki
    revision     INT NOT NULL DEFAULT 1,
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (edition_id, seq)
);
CREATE INDEX pages_volume_idx ON pages(volume_id, seq);
CREATE INDEX pages_label_idx ON pages(edition_id, volume_id, label);

ALTER TABLE chapters ADD CONSTRAINT chapters_start_page_fk
    FOREIGN KEY (start_page_id) REFERENCES pages(id) ON DELETE SET NULL;

CREATE TABLE footnotes (
    id      BIGSERIAL PRIMARY KEY,
    page_id BIGINT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
    ord     INT NOT NULL,
    marker  TEXT,                            -- penanda asli, mis. "(١)"
    text    TEXT NOT NULL
);
CREATE INDEX footnotes_page_idx ON footnotes(page_id, ord);

-- Segmen berlapis (matn/syarah/hasyiah). Hanya diisi jika edisi has_layers.
CREATE TABLE text_segments (
    id      BIGSERIAL PRIMARY KEY,
    page_id BIGINT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
    layer   SMALLINT NOT NULL CHECK (layer IN (1, 2, 3)), -- 1 matn, 2 syarah, 3 hasyiah
    ord     INT NOT NULL,
    text    TEXT NOT NULL
);
CREATE INDEX text_segments_page_idx ON text_segments(page_id, ord);

CREATE TABLE page_revisions (
    id         BIGSERIAL PRIMARY KEY,
    page_id    BIGINT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
    revision   INT NOT NULL,
    text       TEXT NOT NULL,
    footnotes  JSONB NOT NULL DEFAULT '[]',
    editor_id  BIGINT,
    note       TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (page_id, revision)
);

-- ---------------------------------------------------------------------------
-- Pengguna, peran, izin, sesi
-- ---------------------------------------------------------------------------
CREATE TABLE roles (
    id   SMALLINT PRIMARY KEY,
    key  TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    rank SMALLINT NOT NULL                   -- semakin besar semakin tinggi
);

CREATE TABLE permissions (
    key         TEXT PRIMARY KEY,
    description TEXT NOT NULL
);

CREATE TABLE role_permissions (
    role_id        SMALLINT NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_key TEXT NOT NULL REFERENCES permissions(key) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_key)
);

CREATE TABLE users (
    id            BIGSERIAL PRIMARY KEY,
    email         TEXT NOT NULL UNIQUE,      -- disimpan huruf kecil
    password_hash TEXT,                      -- Argon2id; null untuk akun OAuth saja
    display_name  TEXT NOT NULL,
    role_id       SMALLINT NOT NULL REFERENCES roles(id),
    status        TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled')),
    google_sub    TEXT UNIQUE,
    settings      JSONB NOT NULL DEFAULT '{}',
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_login_at TIMESTAMPTZ
);

CREATE TABLE sessions (
    id_hash    TEXT PRIMARY KEY,             -- sha256(token); token hanya ada di cookie
    user_id    BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    csrf_token TEXT NOT NULL,
    ip         TEXT,
    user_agent TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX sessions_user_idx ON sessions(user_id);
CREATE INDEX sessions_exp_idx ON sessions(expires_at);

-- ---------------------------------------------------------------------------
-- Koleksi & fitur pengguna
-- ---------------------------------------------------------------------------
CREATE TABLE collections (
    id          BIGSERIAL PRIMARY KEY,
    owner_id    BIGINT REFERENCES users(id) ON DELETE CASCADE, -- null = koleksi kurasi publik
    slug        TEXT NOT NULL,
    name        TEXT NOT NULL,
    description TEXT,
    is_public   BOOLEAN NOT NULL DEFAULT false,
    sort_order  INT NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (owner_id, slug)
);

CREATE TABLE collection_books (
    collection_id BIGINT NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    book_id       BIGINT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    ord           INT NOT NULL DEFAULT 0,
    PRIMARY KEY (collection_id, book_id)
);

CREATE TABLE bookmarks (
    id         BIGSERIAL PRIMARY KEY,
    user_id    BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    page_id    BIGINT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
    label      TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, page_id)
);

CREATE TABLE notes (
    id         BIGSERIAL PRIMARY KEY,
    user_id    BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    page_id    BIGINT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
    quote      TEXT,                         -- kutipan teks asli (opsional)
    body       TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX notes_user_idx ON notes(user_id, updated_at DESC);

CREATE TABLE highlights (
    id         BIGSERIAL PRIMARY KEY,
    user_id    BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    page_id    BIGINT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
    quote      TEXT NOT NULL,
    start_cp   INT NOT NULL,                 -- offset code point dalam pages.text
    end_cp     INT NOT NULL,
    color      TEXT NOT NULL DEFAULT 'yellow',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (end_cp > start_cp)
);
CREATE INDEX highlights_page_idx ON highlights(user_id, page_id);

CREATE TABLE reading_history (
    user_id    BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    edition_id BIGINT NOT NULL REFERENCES editions(id) ON DELETE CASCADE,
    page_id    BIGINT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, edition_id)
);
CREATE INDEX reading_history_recent_idx ON reading_history(user_id, updated_at DESC);

-- Log pencarian (analitik + riwayat pengguna bila user_id terisi).
CREATE TABLE search_log (
    id          BIGSERIAL PRIMARY KEY,
    user_id     BIGINT REFERENCES users(id) ON DELETE SET NULL,
    query       TEXT NOT NULL,
    query_norm  TEXT NOT NULL,
    params      JSONB NOT NULL DEFAULT '{}',
    results     INT NOT NULL,
    took_ms     REAL NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX search_log_created_idx ON search_log(created_at DESC);
CREATE INDEX search_log_user_idx ON search_log(user_id, created_at DESC) WHERE user_id IS NOT NULL;
CREATE INDEX search_log_norm_idx ON search_log(query_norm);

CREATE TABLE saved_searches (
    id         BIGSERIAL PRIMARY KEY,
    user_id    BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name       TEXT NOT NULL,
    query      TEXT NOT NULL,
    params     JSONB NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ---------------------------------------------------------------------------
-- Import, antrean pekerjaan, outbox indeks
-- ---------------------------------------------------------------------------
CREATE TABLE import_jobs (
    id             BIGSERIAL PRIMARY KEY,
    created_by     BIGINT REFERENCES users(id) ON DELETE SET NULL,
    status         TEXT NOT NULL DEFAULT 'uploaded'
                   CHECK (status IN ('uploaded', 'previewed', 'queued', 'importing', 'imported', 'failed', 'rolled_back')),
    format         TEXT NOT NULL,
    encoding       TEXT,
    source_file_id BIGINT REFERENCES source_files(id) ON DELETE SET NULL,
    options        JSONB NOT NULL DEFAULT '{}',
    metadata       JSONB NOT NULL DEFAULT '{}',
    preview        JSONB,
    warnings       JSONB NOT NULL DEFAULT '[]',
    book_id        BIGINT REFERENCES books(id) ON DELETE SET NULL,
    edition_id     BIGINT REFERENCES editions(id) ON DELETE SET NULL,
    stats          JSONB NOT NULL DEFAULT '{}',
    error          TEXT,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Antrean pekerjaan latar umum (indexing, import, backup).
-- Status 'dead' = dead letter queue (gagal melebihi max_attempts).
CREATE TABLE jobs (
    id            BIGSERIAL PRIMARY KEY,
    kind          TEXT NOT NULL,
    payload       JSONB NOT NULL DEFAULT '{}',
    dedupe_key    TEXT,
    status        TEXT NOT NULL DEFAULT 'queued'
                  CHECK (status IN ('queued', 'running', 'paused', 'done', 'failed', 'dead', 'cancelled')),
    priority      SMALLINT NOT NULL DEFAULT 0,
    attempts      INT NOT NULL DEFAULT 0,
    max_attempts  INT NOT NULL DEFAULT 5,
    run_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    locked_at     TIMESTAMPTZ,
    locked_by     TEXT,
    progress      REAL NOT NULL DEFAULT 0,
    progress_text TEXT,
    result        JSONB,
    last_error    TEXT,
    created_by    BIGINT REFERENCES users(id) ON DELETE SET NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX jobs_ready_idx ON jobs(priority DESC, run_at) WHERE status = 'queued';
CREATE UNIQUE INDEX jobs_dedupe_idx ON jobs(dedupe_key) WHERE dedupe_key IS NOT NULL AND status IN ('queued', 'running', 'paused');

-- Transactional outbox: ditulis dalam transaksi yang sama dengan perubahan
-- teks/metadata; dikonsumsi worker indexing secara idempoten.
CREATE TABLE index_outbox (
    id         BIGSERIAL PRIMARY KEY,
    edition_id BIGINT NOT NULL,
    op         TEXT NOT NULL CHECK (op IN ('upsert', 'delete')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE index_versions (
    version        INT PRIMARY KEY,
    schema_version INT NOT NULL,
    status         TEXT NOT NULL CHECK (status IN ('building', 'active', 'retired', 'failed')),
    doc_count      BIGINT NOT NULL DEFAULT 0,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    activated_at   TIMESTAMPTZ
);

-- Status indeks per edisi (untuk pemeriksaan integritas).
CREATE TABLE edition_index_state (
    edition_id    BIGINT PRIMARY KEY REFERENCES editions(id) ON DELETE CASCADE,
    index_version INT NOT NULL,
    segment_count INT NOT NULL,
    content_hash  TEXT NOT NULL,
    indexed_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ---------------------------------------------------------------------------
-- Audit & pengaturan
-- ---------------------------------------------------------------------------
CREATE TABLE audit_logs (
    id         BIGSERIAL PRIMARY KEY,
    actor_id   BIGINT REFERENCES users(id) ON DELETE SET NULL,
    action     TEXT NOT NULL,
    entity     TEXT NOT NULL,
    entity_id  TEXT,
    data       JSONB NOT NULL DEFAULT '{}',
    ip         TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX audit_logs_created_idx ON audit_logs(created_at DESC);
CREATE INDEX audit_logs_entity_idx ON audit_logs(entity, entity_id);

CREATE TABLE app_settings (
    key        TEXT PRIMARY KEY,
    value      JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ---------------------------------------------------------------------------
-- Data awal: peran, izin, bahasa, mazhab, pengaturan
-- ---------------------------------------------------------------------------
INSERT INTO roles (id, key, name, rank) VALUES
    (1, 'guest',       'Tamu',               0),
    (2, 'user',        'Pengguna',           10),
    (3, 'contributor', 'Kontributor',        20),
    (4, 'verifier',    'Verifikator',        30),
    (5, 'editor',      'Editor',             40),
    (6, 'admin',       'Administrator',      50),
    (7, 'superadmin',  'Super Administrator', 60);

INSERT INTO permissions (key, description) VALUES
    ('library.read_registered', 'Membaca koleksi khusus pengguna terdaftar'),
    ('library.read_restricted', 'Membaca koleksi terbatas/draf'),
    ('library.contribute',      'Mengunggah import dan mengusulkan koreksi'),
    ('library.verify',          'Mengubah status verifikasi'),
    ('library.edit',            'Mengelola buku, edisi, halaman, dan metadata'),
    ('library.publish',         'Menerbitkan dan menghapus buku'),
    ('index.manage',            'Mengelola indeks pencarian dan pekerjaan latar'),
    ('users.manage',            'Mengelola pengguna dan peran'),
    ('settings.manage',         'Mengubah pengaturan aplikasi'),
    ('audit.read',              'Membaca audit log dan analitik'),
    ('system.backup',           'Menjalankan backup dan restore');

INSERT INTO role_permissions (role_id, permission_key)
SELECT r.id, p.key FROM roles r, permissions p
WHERE (r.key = 'user'        AND p.key IN ('library.read_registered'))
   OR (r.key = 'contributor' AND p.key IN ('library.read_registered', 'library.contribute'))
   OR (r.key = 'verifier'    AND p.key IN ('library.read_registered', 'library.read_restricted', 'library.verify'))
   OR (r.key = 'editor'      AND p.key IN ('library.read_registered', 'library.read_restricted', 'library.contribute', 'library.verify', 'library.edit'))
   OR (r.key = 'admin'       AND p.key NOT IN ('system.backup'))
   OR (r.key = 'superadmin');

INSERT INTO languages (code, name, direction) VALUES
    ('ar', 'Arab', 'rtl'), ('id', 'Indonesia', 'ltr'), ('en', 'Inggris', 'ltr'),
    ('fa', 'Persia', 'rtl'), ('ur', 'Urdu', 'rtl'), ('ms', 'Melayu', 'ltr'), ('jv', 'Jawa', 'ltr');

INSERT INTO madhhabs (slug, name, name_ar) VALUES
    ('hanafi', 'Hanafi', 'الحنفي'), ('maliki', 'Maliki', 'المالكي'),
    ('shafii', 'Syafi''i', 'الشافعي'), ('hanbali', 'Hanbali', 'الحنبلي'),
    ('zahiri', 'Zhahiri', 'الظاهري'), ('umum', 'Lintas mazhab', 'عام');

INSERT INTO app_settings (key, value) VALUES
    ('site', '{"name": "MAKTAB", "tagline": "Perpustakaan digital teks klasik dan kontemporer", "logo_url": null, "domain": null, "footer": null, "default_locale": "id"}'),
    ('search', '{"default_mode": "normalized", "fuzzy_default": false, "page_size": 20, "log_searches": true}'),
    ('registration', '{"open": true}');
