//! Microsoft Official Account authentication provider (**L2**).
//!
//! Implements the standard public-client Azure AD v2.0 Device Code flow followed by
//! Xbox Live (`XBL`) → `XSTS` → Minecraft Services token exchange and ownership/profile
//! verification. Reads Azure App Client ID strictly from runtime configuration /
//! root `.env` (`ORE_MSA_CLIENT_ID` or `MICROSOFT_CLIENT_ID`) without ever hardcoding
//! third-party credentials or logging secrets.

mod env_config;
mod microsoft;

pub use env_config::{parse_dotenv_key, resolve_msa_client_id};
pub use microsoft::MicrosoftAuthProvider;
