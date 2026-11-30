ALTER TABLE tender_notifications
    ADD COLUMN IF NOT EXISTS notification_data JSONB NOT NULL DEFAULT '{}'::jsonb;

UPDATE tender_notifications AS notification
SET notification_data = jsonb_build_object(
    'kind', 'tender_match',
    'saved_search_name', saved_search.name,
    'contracting_authority', NULLIF(tender.data->>'contracting_authority', '')
)
FROM tender_saved_searches AS saved_search,
     tenders AS tender
WHERE notification.notification_data = '{}'::jsonb
  AND notification.saved_search_id = saved_search.id
  AND notification.tender_source_id = tender.source_key;
