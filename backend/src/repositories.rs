use crate::domain::{Conversation, ConversationDetail, Execution, Message};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub async fn create_conversation(db: &PgPool) -> Result<Conversation, sqlx::Error> {
    sqlx::query_as::<_, Conversation>("INSERT INTO conversations (id) VALUES ($1) RETURNING *")
        .bind(Uuid::new_v4())
        .fetch_one(db)
        .await
}

pub async fn list_conversations(db: &PgPool) -> Result<Vec<Conversation>, sqlx::Error> {
    sqlx::query_as::<_, Conversation>(
        "SELECT * FROM conversations ORDER BY updated_at DESC, id DESC LIMIT 200",
    )
    .fetch_all(db)
    .await
}

pub async fn get_conversation(
    db: &PgPool,
    id: Uuid,
) -> Result<Option<ConversationDetail>, sqlx::Error> {
    let conversation =
        sqlx::query_as::<_, Conversation>("SELECT * FROM conversations WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await?;
    match conversation {
        Some(conversation) => {
            let messages = sqlx::query_as::<_, Message>(
                "SELECT * FROM messages WHERE conversation_id = $1 ORDER BY created_at, id",
            )
            .bind(id)
            .fetch_all(db)
            .await?;
            let executions = sqlx::query_as::<_, Execution>(
                "SELECT message_id, provider, model, latency_ms, prompt_tokens, completion_tokens, estimated_cost_usd::float8 AS api_cost_usd, success, error_type FROM executions WHERE conversation_id = $1 ORDER BY created_at, id")
                .bind(id).fetch_all(db).await?;
            Ok(Some(ConversationDetail {
                conversation,
                messages,
                executions,
            }))
        }
        None => Ok(None),
    }
}

pub async fn delete_conversation(db: &PgPool, id: Uuid) -> Result<bool, sqlx::Error> {
    Ok(sqlx::query("DELETE FROM conversations WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?
        .rows_affected()
        > 0)
}

pub async fn add_user_message(
    db: &PgPool,
    conversation_id: Uuid,
    content: &str,
) -> Result<Message, sqlx::Error> {
    let mut tx = db.begin().await?;
    let message = sqlx::query_as::<_, Message>(
        "INSERT INTO messages (id, conversation_id, role, content) VALUES ($1, $2, 'user', $3) RETURNING *")
        .bind(Uuid::new_v4()).bind(conversation_id).bind(content).fetch_one(&mut *tx).await?;
    sqlx::query("UPDATE conversations SET title = CASE WHEN title = 'Nova conversa' THEN left($2, 80) ELSE title END, updated_at = now() WHERE id = $1")
        .bind(conversation_id).bind(content.trim()).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(message)
}

pub async fn prompt_history(
    db: &PgPool,
    conversation_id: Uuid,
) -> Result<Vec<Message>, sqlx::Error> {
    let mut messages = sqlx::query_as::<_, Message>(
        "SELECT * FROM messages WHERE conversation_id = $1 ORDER BY created_at DESC, id DESC LIMIT 20")
        .bind(conversation_id).fetch_all(db).await?;
    messages.reverse();
    Ok(messages)
}

pub struct ExecutionRecord<'a> {
    pub conversation_id: Uuid,
    pub provider: &'a str,
    pub model: &'a str,
    pub execution_mode: &'a str,
    pub latency_ms: i64,
    pub prompt_tokens: Option<i64>,
    pub completion_tokens: Option<i64>,
    pub success: bool,
    pub error_type: Option<&'a str>,
}

pub async fn finish_execution(
    db: &PgPool,
    record: ExecutionRecord<'_>,
    answer: Option<&str>,
) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    let message_id = if let Some(answer) = answer {
        let id = Uuid::new_v4();
        sqlx::query("INSERT INTO messages (id, conversation_id, role, content, provider, model) VALUES ($1, $2, 'assistant', $3, $4, $5)")
            .bind(id).bind(record.conversation_id).bind(answer).bind(record.provider).bind(record.model)
            .execute(&mut *tx).await?;
        Some(id)
    } else {
        None
    };
    sqlx::query("INSERT INTO executions (id, conversation_id, message_id, provider, model, execution_mode, latency_ms, prompt_tokens, completion_tokens, total_tokens, estimated_cost_usd, fallback, success, error_type) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,0,false,$11,$12)")
        .bind(Uuid::new_v4()).bind(record.conversation_id).bind(message_id).bind(record.provider)
        .bind(record.model).bind(record.execution_mode).bind(record.latency_ms)
        .bind(record.prompt_tokens).bind(record.completion_tokens)
        .bind(match (record.prompt_tokens, record.completion_tokens) { (Some(a), Some(b)) => Some(a + b), _ => None })
        .bind(record.success).bind(record.error_type).execute(&mut *tx).await?;
    sqlx::query("UPDATE conversations SET updated_at = now() WHERE id = $1")
        .bind(record.conversation_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await
}

#[derive(serde::Serialize)]
pub struct MetricsSummary {
    pub total: i64,
    pub local: i64,
    pub cloud: i64,
    pub auto: i64,
    pub successes: i64,
    pub errors: i64,
    pub fallbacks: i64,
    pub avg_latency_ms: Option<f64>,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub api_cost_usd: f64,
    pub estimated_savings_usd: Option<f64>,
}

pub async fn metrics_summary(db: &PgPool) -> Result<MetricsSummary, sqlx::Error> {
    let row = sqlx::query("SELECT count(*) AS total, count(*) FILTER (WHERE execution_mode = 'LOCAL') AS local, count(*) FILTER (WHERE execution_mode = 'CLOUD') AS cloud, count(*) FILTER (WHERE execution_mode = 'AUTO') AS auto, count(*) FILTER (WHERE success) AS successes, count(*) FILTER (WHERE NOT success) AS errors, count(*) FILTER (WHERE fallback) AS fallbacks, (avg(latency_ms) FILTER (WHERE success))::float8 AS avg_latency_ms, coalesce(sum(prompt_tokens),0)::bigint AS prompt_tokens, coalesce(sum(completion_tokens),0)::bigint AS completion_tokens, coalesce(sum(estimated_cost_usd),0)::float8 AS api_cost_usd FROM executions")
        .fetch_one(db).await?;
    Ok(MetricsSummary {
        total: row.try_get("total")?,
        local: row.try_get("local")?,
        cloud: row.try_get("cloud")?,
        auto: row.try_get("auto")?,
        successes: row.try_get("successes")?,
        errors: row.try_get("errors")?,
        fallbacks: row.try_get("fallbacks")?,
        avg_latency_ms: row.try_get("avg_latency_ms")?,
        prompt_tokens: row.try_get("prompt_tokens")?,
        completion_tokens: row.try_get("completion_tokens")?,
        api_cost_usd: row.try_get("api_cost_usd")?,
        estimated_savings_usd: None,
    })
}
