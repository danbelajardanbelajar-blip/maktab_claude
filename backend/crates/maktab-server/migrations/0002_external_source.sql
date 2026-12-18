-- Data pengguna dapat merujuk halaman dari sumber koleksi eksternal
-- (SHAMELA_DB, SQLite baca-saja) selain tabel `pages` PostgreSQL.
--   source = 0 : halaman PostgreSQL (pages.id)
--   source = 1 : halaman Syamilah (pages.rowid di SQLite sumber)
-- FK ke pages/editions dilepas; konsistensi untuk source = 0 dijaga trigger.

ALTER TABLE bookmarks       ADD COLUMN source SMALLINT NOT NULL DEFAULT 0;
ALTER TABLE notes           ADD COLUMN source SMALLINT NOT NULL DEFAULT 0;
ALTER TABLE highlights      ADD COLUMN source SMALLINT NOT NULL DEFAULT 0;
ALTER TABLE reading_history ADD COLUMN source SMALLINT NOT NULL DEFAULT 0;

ALTER TABLE bookmarks       DROP CONSTRAINT IF EXISTS bookmarks_page_id_fkey;
ALTER TABLE notes           DROP CONSTRAINT IF EXISTS notes_page_id_fkey;
ALTER TABLE highlights      DROP CONSTRAINT IF EXISTS highlights_page_id_fkey;
ALTER TABLE reading_history DROP CONSTRAINT IF EXISTS reading_history_page_id_fkey;
ALTER TABLE reading_history DROP CONSTRAINT IF EXISTS reading_history_edition_id_fkey;

ALTER TABLE bookmarks DROP CONSTRAINT IF EXISTS bookmarks_user_id_page_id_key;
ALTER TABLE bookmarks ADD CONSTRAINT bookmarks_user_source_page_key UNIQUE (user_id, source, page_id);

ALTER TABLE reading_history DROP CONSTRAINT IF EXISTS reading_history_pkey;
ALTER TABLE reading_history ADD PRIMARY KEY (user_id, source, edition_id);

-- Pengganti ON DELETE CASCADE untuk halaman/edisi PostgreSQL.
CREATE OR REPLACE FUNCTION user_data_page_cleanup() RETURNS trigger AS $$
BEGIN
    DELETE FROM bookmarks       WHERE source = 0 AND page_id = OLD.id;
    DELETE FROM notes           WHERE source = 0 AND page_id = OLD.id;
    DELETE FROM highlights      WHERE source = 0 AND page_id = OLD.id;
    DELETE FROM reading_history WHERE source = 0 AND page_id = OLD.id;
    RETURN OLD;
END $$ LANGUAGE plpgsql;

CREATE TRIGGER pages_user_data_cleanup AFTER DELETE ON pages
    FOR EACH ROW EXECUTE FUNCTION user_data_page_cleanup();

CREATE OR REPLACE FUNCTION user_data_edition_cleanup() RETURNS trigger AS $$
BEGIN
    DELETE FROM reading_history WHERE source = 0 AND edition_id = OLD.id;
    RETURN OLD;
END $$ LANGUAGE plpgsql;

CREATE TRIGGER editions_user_data_cleanup AFTER DELETE ON editions
    FOR EACH ROW EXECUTE FUNCTION user_data_edition_cleanup();
