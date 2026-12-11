use std::env;

pub struct Config {
    pub database_url: String,
    pub ollama_base_url: String,
    pub ollama_model: String,
    pub backend_port: u16,
    pub frontend_url: String,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let database_url = env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is required")?;
        let ollama_base_url =
            env::var("OLLAMA_BASE_URL").unwrap_or_else(|_| "http://localhost:11434".into());
        let ollama_model = env::var("OLLAMA_MODEL").unwrap_or_else(|_| "qwen3:1.7b".into());
        let backend_port = env::var("BACKEND_PORT")
            .unwrap_or_else(|_| "3000".into())
            .parse()
            .map_err(|_| "BACKEND_PORT must be a valid port")?;
        let frontend_url =
            env::var("FRONTEND_URL").unwrap_or_else(|_| "http://localhost:5173".into());
        if ollama_model.trim().is_empty() {
            return Err("OLLAMA_MODEL cannot be empty".into());
        }
        Ok(Self {
            database_url,
            ollama_base_url,
            ollama_model,
            backend_port,
            frontend_url,
        })
    }
}
