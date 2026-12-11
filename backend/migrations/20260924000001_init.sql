CREATE TABLE conversations (
    id UUID PRIMARY KEY,
    title TEXT NOT NULL DEFAULT 'Nova conversa' CHECK (char_length(title) BETWEEN 1 AND 160),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE messages (
    id UUID PRIMARY KEY,
    conversation_id UUID NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('user', 'assistant')),
    content TEXT NOT NULL CHECK (char_length(content) BETWEEN 1 AND 50000),
    provider TEXT,
    model TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((role = 'user' AND provider IS NULL AND model IS NULL) OR
           (role = 'assistant' AND provider IS NOT NULL AND model IS NOT NULL))
);
CREATE INDEX messages_conversation_created_idx ON messages (conversation_id, created_at, id);

CREATE TABLE executions (
    id UUID PRIMARY KEY,
    conversation_id UUID NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    message_id UUID REFERENCES messages(id) ON DELETE SET NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    execution_mode TEXT NOT NULL CHECK (execution_mode IN ('LOCAL', 'CLOUD', 'AUTO')),
    latency_ms BIGINT NOT NULL CHECK (latency_ms >= 0),
    prompt_tokens BIGINT CHECK (prompt_tokens >= 0),
    completion_tokens BIGINT CHECK (completion_tokens >= 0),
    total_tokens BIGINT CHECK (total_tokens >= 0),
    estimated_cost_usd NUMERIC(14, 8) NOT NULL DEFAULT 0 CHECK (estimated_cost_usd >= 0),
    fallback BOOLEAN NOT NULL DEFAULT false,
    success BOOLEAN NOT NULL,
    error_type TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((success AND error_type IS NULL) OR (NOT success AND error_type IS NOT NULL))
);
CREATE INDEX executions_created_idx ON executions (created_at);
CREATE INDEX executions_mode_idx ON executions (execution_mode, success);

