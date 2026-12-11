//! Configuración por variables de entorno. Railway inyecta `PORT`; todo lo demás llega después
//! (paso 2 y 3a del plan). Un valor inválido es un error de arranque, no un default silencioso.

use std::net::{Ipv4Addr, SocketAddr};

use crate::auth::JwtConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub addr: SocketAddr,
    /// Obligatoria: sin base no hay servicio. Un `/health` verde sin base mentiría.
    pub database_url: String,
    /// Obligatorias las tres: sin ellas no hay forma de saber quién llama a `/api`.
    pub jwt: JwtConfig,
    /// `MCP_ALLOWED_HOSTS` (coma) o, en Railway, `RAILWAY_PUBLIC_DOMAIN`; loopback siempre entra.
    pub mcp_allowed_hosts: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    InvalidPort(String),
    MissingDatabaseUrl,
    Missing(&'static str),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::InvalidPort(v) => write!(f, "PORT inválido: {v:?} (se espera 1..=65535)"),
            ConfigError::MissingDatabaseUrl => write!(f, "falta DATABASE_URL (obligatoria)"),
            ConfigError::Missing(k) => write!(f, "falta {k} (obligatoria)"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// `PORT` ausente → 8080 (default fuera de Railway). Presente pero inválido → error, no default.
    pub fn from_env<F>(get: F) -> Result<Self, ConfigError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let port = match get("PORT") {
            None => 8080,
            Some(raw) => match raw.trim().parse::<u16>() {
                Ok(p) if p > 0 => p,
                _ => return Err(ConfigError::InvalidPort(raw)),
            },
        };
        let database_url = match get("DATABASE_URL") {
            Some(u) if !u.trim().is_empty() => u,
            _ => return Err(ConfigError::MissingDatabaseUrl),
        };
        let required = |k: &'static str| match get(k) {
            Some(v) if !v.trim().is_empty() => Ok(v.trim().to_string()),
            _ => Err(ConfigError::Missing(k)),
        };
        // Lista separada por coma: durante un cambio de issuer en syntroAuth entran el nuevo y el
        // viejo. Una lista que queda vacía tras limpiar (",", " , ") es lo mismo que no tenerla.
        let issuers: Vec<String> = required("SYNTROAUTH_ISSUER")?
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if issuers.is_empty() {
            return Err(ConfigError::Missing("SYNTROAUTH_ISSUER"));
        }
        let jwt = JwtConfig {
            issuers,
            audience: required("SYNTROAUTH_AUDIENCE")?,
            jwks_url: required("SYNTROAUTH_JWKS_URL")?,
        };
        let mut mcp_allowed_hosts: Vec<String> = ["localhost", "127.0.0.1", "[::1]"]
            .iter()
            .map(|h| h.to_string())
            .collect();
        for h in get("MCP_ALLOWED_HOSTS")
            .into_iter()
            .chain(get("RAILWAY_PUBLIC_DOMAIN"))
            .flat_map(|v| {
                v.split(',')
                    .map(|s| s.trim().to_string())
                    .collect::<Vec<_>>()
            })
            .filter(|h| !h.is_empty())
        {
            if !mcp_allowed_hosts.contains(&h) {
                mcp_allowed_hosts.push(h);
            }
        }
        Ok(Config {
            addr: SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)),
            database_url,
            jwt,
            mcp_allowed_hosts,
        })
    }
}
