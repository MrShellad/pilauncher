//! Shared SQLite parsing/mapping helpers converting SQL errors into [`OreError`].

use chrono::{DateTime, Utc};
use ore_domain::{
    AuthProviderKind, CpuArch, GameEdition, InstanceStatus, ModLoaderKind, OreError, OreResult,
    StorageError,
};
use uuid::Uuid;

pub(crate) fn db_err(operation: &'static str, err: sqlx::Error) -> OreError {
    OreError::Storage(StorageError::Database {
        operation,
        message: err.to_string(),
    })
}

pub(crate) fn ser_err(context: &'static str, err: serde_json::Error) -> OreError {
    OreError::Storage(StorageError::Serialization {
        context,
        message: err.to_string(),
    })
}

pub(crate) fn parse_uuid(field: &'static str, raw: &str) -> OreResult<Uuid> {
    Uuid::parse_str(raw).map_err(|err| {
        OreError::Storage(StorageError::Serialization {
            context: field,
            message: format!("invalid uuid `{raw}`: {err}"),
        })
    })
}

pub(crate) fn parse_dt(field: &'static str, raw: &str) -> OreResult<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|err| {
            OreError::Storage(StorageError::Serialization {
                context: field,
                message: format!("invalid RFC3339 timestamp `{raw}`: {err}"),
            })
        })
}

pub(crate) fn parse_edition(raw: &str) -> OreResult<GameEdition> {
    match raw {
        "java" => Ok(GameEdition::Java),
        "bedrock" => Ok(GameEdition::Bedrock),
        other => Err(OreError::Storage(StorageError::Serialization {
            context: "edition",
            message: format!("unknown edition `{other}`"),
        })),
    }
}

pub(crate) fn parse_loader(raw: &str) -> OreResult<ModLoaderKind> {
    match raw {
        "vanilla" => Ok(ModLoaderKind::Vanilla),
        "fabric" => Ok(ModLoaderKind::Fabric),
        "neoforge" => Ok(ModLoaderKind::NeoForge),
        "forge" => Ok(ModLoaderKind::Forge),
        "quilt" => Ok(ModLoaderKind::Quilt),
        other => Err(OreError::Storage(StorageError::Serialization {
            context: "loader_kind",
            message: format!("unknown loader_kind `{other}`"),
        })),
    }
}

pub(crate) fn parse_status(raw: &str) -> OreResult<InstanceStatus> {
    match raw {
        "draft" => Ok(InstanceStatus::Draft),
        "installing" => Ok(InstanceStatus::Installing),
        "ready" => Ok(InstanceStatus::Ready),
        "broken" => Ok(InstanceStatus::Broken),
        "running" => Ok(InstanceStatus::Running),
        other => Err(OreError::Storage(StorageError::Serialization {
            context: "status",
            message: format!("unknown status `{other}`"),
        })),
    }
}

pub(crate) fn parse_provider(raw: &str) -> OreResult<AuthProviderKind> {
    match raw {
        "microsoft" => Ok(AuthProviderKind::Microsoft),
        "offline" => Ok(AuthProviderKind::Offline),
        other => Err(OreError::Storage(StorageError::Serialization {
            context: "provider",
            message: format!("unknown auth provider `{other}`"),
        })),
    }
}

pub(crate) fn parse_arch(raw: &str) -> OreResult<CpuArch> {
    match raw {
        "x86_64" => Ok(CpuArch::X86_64),
        "aarch64" => Ok(CpuArch::Aarch64),
        "x86" => Ok(CpuArch::X86),
        "arm" => Ok(CpuArch::Arm),
        other => Err(OreError::Storage(StorageError::Serialization {
            context: "arch",
            message: format!("unknown arch `{other}`"),
        })),
    }
}
