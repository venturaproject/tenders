-- Keep the provider's original source_id intact, but use a namespaced key for
-- database identity and notification references.
ALTER TABLE tenders ADD COLUMN IF NOT EXISTS source_key TEXT;
UPDATE tenders SET source_key = source || ':' || source_id WHERE source_key IS NULL;
ALTER TABLE tenders ALTER COLUMN source_key SET NOT NULL;

ALTER TABLE tender_notifications
    DROP CONSTRAINT IF EXISTS tender_notifications_tender_source_id_fkey;
UPDATE tender_notifications notification
SET tender_source_id = tender.source_key
FROM tenders tender
WHERE notification.tender_source_id = tender.source_id;

ALTER TABLE tenders DROP CONSTRAINT IF EXISTS tenders_pkey;
ALTER TABLE tenders ADD CONSTRAINT tenders_pkey PRIMARY KEY (source_key);
ALTER TABLE tenders
    ADD CONSTRAINT tenders_source_source_id_unique UNIQUE (source, source_id);
ALTER TABLE tender_notifications
    ADD CONSTRAINT tender_notifications_tender_source_id_fkey
    FOREIGN KEY (tender_source_id) REFERENCES tenders(source_key) ON DELETE CASCADE;
