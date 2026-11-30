use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use sqlx::PgPool;

use crate::{
    application::tenders::queries::{
        TenderOverview, TenderQueries, TenderReadRepository, TenderSearchItem, TenderSearchPage,
        TenderSearchQuery,
    },
    core::errors::{CoreError, CoreResult},
};

pub struct PgTenderReadRepository {
    pool: PgPool,
}

impl PgTenderReadRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl TenderReadRepository for PgTenderReadRepository {
    async fn search(&self, query: &TenderSearchQuery) -> CoreResult<TenderSearchPage> {
        let publication_days = match (
            query.published_from.as_deref(),
            query.published_to.as_deref(),
        ) {
            (Some(from), Some(to)) => {
                let from = chrono::NaiveDate::parse_from_str(from, "%Y-%m-%d").ok();
                let to = chrono::NaiveDate::parse_from_str(to, "%Y-%m-%d").ok();
                from.zip(to).and_then(|(from, to)| {
                    let days = (to - from).num_days();
                    (0..=3660).contains(&days).then(|| {
                        (0..=days)
                            .map(|offset| {
                                (from + chrono::Duration::days(offset))
                                    .format("%Y-%m-%d")
                                    .to_string()
                            })
                            .collect::<Vec<_>>()
                    })
                })
            }
            _ => None,
        };
        let patterns = query
            .q
            .as_deref()
            .map(|value| {
                value
                    .split(|character: char| !character.is_alphanumeric())
                    .filter(|term| term.chars().count() > 2)
                    .map(|term| format!("%{}%", term.to_lowercase()))
                    .collect::<Vec<_>>()
            })
            .filter(|patterns| !patterns.is_empty());
        let filter = r#"
            WHERE ($1::text IS NULL OR published_dates ? $1)
              AND (
                  ($2::text[] IS NOT NULL AND published_dates ?| $2)
                  OR ($2::text[] IS NULL AND (($3::text IS NULL AND $4::text IS NULL) OR EXISTS (
                   SELECT 1 FROM jsonb_array_elements_text(published_dates) AS dates(pub_date)
                   WHERE ($3::text IS NULL OR pub_date >= $3)
                     AND ($4::text IS NULL OR pub_date <= $4)
                  )))
              )
              AND ($5::float8 IS NULL OR amount_ex_vat <= $5)
              AND ($6::text[] IS NULL OR data->>'title' ILIKE ANY($6) OR data->>'summary' ILIKE ANY($6))
        "#;
        let total_expression = if query.include_total {
            "COUNT(*) OVER()"
        } else {
            "0::bigint"
        };
        let items_sql = format!(
            "SELECT data || jsonb_build_object('tender_key', source_key), {total_expression} FROM tenders {filter} ORDER BY synced_at DESC, expediente LIMIT $7 OFFSET $8"
        );
        let rows = sqlx::query_as::<_, (Value, i64)>(&items_sql)
            .bind(query.published_on.as_deref())
            .bind(publication_days.clone())
            .bind(query.published_from.as_deref())
            .bind(query.published_to.as_deref())
            .bind(query.max_amount)
            .bind(patterns.clone())
            .bind(query.limit)
            .bind(query.offset)
            .fetch_all(&self.pool)
            .await
            .map_err(|error| CoreError::Internal(error.into()))?;
        let total = if let Some((_, total)) = rows.first() {
            *total
        } else if query.include_total && query.offset > 0 {
            // A window count has no row to carry its total when the requested
            // offset is beyond the last result. Preserve pagination behavior
            // for stale/out-of-range page requests with this uncommon fallback.
            sqlx::query_scalar::<_, i64>(&format!("SELECT COUNT(*) FROM tenders {filter}"))
                .bind(query.published_on.as_deref())
                .bind(publication_days)
                .bind(query.published_from.as_deref())
                .bind(query.published_to.as_deref())
                .bind(query.max_amount)
                .bind(patterns)
                .fetch_one(&self.pool)
                .await
                .map_err(|error| CoreError::Internal(error.into()))?
        } else {
            0
        };
        let items = rows
            .into_iter()
            .map(|(value, _)| serde_json::from_value::<TenderSearchItem>(value))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| CoreError::Internal(error.into()))?;
        Ok(TenderSearchPage {
            items,
            total,
            limit: query.limit,
            offset: query.offset,
        })
    }

    async fn overview(&self) -> CoreResult<TenderOverview> {
        let today = chrono::Utc::now().date_naive();
        let date_window = |days: i64| {
            (0..days)
                .map(|offset| {
                    (today - chrono::Duration::days(offset))
                        .format("%Y-%m-%d")
                        .to_string()
                })
                .collect::<Vec<_>>()
        };
        let daily_dates = date_window(7);
        let last_7_days = daily_dates.clone();
        let last_30_days = date_window(30);
        let value: Value = sqlx::query_scalar(
            r#"
            SELECT jsonb_build_object(
                'total', (SELECT COUNT(*) FROM tenders),
                'last_7_days', (
                    SELECT COUNT(*) FROM tenders
                    WHERE published_dates ?| $2
                ),
                'last_30_days', (
                    SELECT COUNT(*) FROM tenders
                    WHERE published_dates ?| $3
                ),
                'daily', COALESCE((
                    SELECT jsonb_agg(jsonb_build_object('date', activity.day, 'count', activity.count) ORDER BY activity.day)
                    FROM (
                        SELECT days.day, COUNT(tender.source_key) AS count
                        FROM unnest($1::text[]) AS days(day)
                        LEFT JOIN tenders tender ON tender.published_dates ? days.day
                        GROUP BY days.day
                    ) activity
                ), '[]'::jsonb),
                'sources', COALESCE((
                    SELECT jsonb_agg(jsonb_build_object(
                        'source', source, 'source_name', source_name, 'count', count
                    ) ORDER BY count DESC)
                    FROM (
                        SELECT source,
                            CASE source
                                WHEN 'placsp' THEN 'Plataforma de Contratación del Sector Público (PLACSP)'
                                WHEN 'aggregated' THEN 'Plataformas Agregadas'
                                ELSE source
                            END AS source_name,
                            COUNT(*) AS count
                        FROM tenders
                        GROUP BY source
                    ) grouped
                ), '[]'::jsonb)
            )
            "#,
        )
        .bind(daily_dates)
        .bind(last_7_days)
        .bind(last_30_days)
        .fetch_one(&self.pool)
        .await
        .map_err(|error| CoreError::Internal(error.into()))?;
        serde_json::from_value(value)
            .map_err(|error| CoreError::Internal(anyhow::Error::from(error)))
    }

    async fn find_by_key(&self, tender_key: &str) -> CoreResult<Option<TenderSearchItem>> {
        let row = sqlx::query_scalar::<_, Value>(
            "SELECT data || jsonb_build_object('tender_key', source_key) FROM tenders WHERE source_key = $1",
        )
        .bind(tender_key)
        .fetch_optional(&self.pool)
        .await
        .map_err(|error| CoreError::Internal(error.into()))?;

        row.map(serde_json::from_value::<TenderSearchItem>)
            .transpose()
            .map_err(|error| CoreError::Internal(anyhow::Error::from(error)))
    }

    async fn selected_for_export(
        &self,
        source_ids: &[String],
    ) -> CoreResult<Vec<TenderSearchItem>> {
        let rows = sqlx::query_scalar::<_, Value>(
            "SELECT data || jsonb_build_object('tender_key', source_key) FROM tenders WHERE source_key = ANY($1) OR source_id = ANY($1) ORDER BY synced_at DESC",
        )
        .bind(source_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(|error| CoreError::Internal(error.into()))?;
        rows.into_iter()
            .map(serde_json::from_value::<TenderSearchItem>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| CoreError::Internal(anyhow::Error::from(error)))
    }
}

pub fn service(pool: PgPool) -> Arc<TenderQueries> {
    Arc::new(TenderQueries::new(Arc::new(PgTenderReadRepository::new(
        pool,
    ))))
}
