//! NSH `#[module]` surface for `tasks`.

use nsh_core::prelude::*;
use uuid::Uuid;

use super::host_data_root;
use crate::dto::TaskDto;
use crate::runtime::{block_on_core, get_or_init_context};

/// Global multi-stage background Task Manager bridge module.
#[module]
pub struct LauncherTasks;

#[module]
impl LauncherTasks {
    /// Lists all active, queued, and recent multi-stage tasks from the unified Task Manager.
    pub fn list() -> Result<Vec<TaskDto>, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx.tasks.list_tasks();
            Ok(list.iter().map(TaskDto::from).collect())
        })
    }

    /// Requests cancellation of an active or queued task.
    pub fn cancel(task_id: String) -> Result<bool, String> {
        let uuid = Uuid::parse_str(&task_id).map_err(|err| format!("invalid task UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.tasks.cancel_task(uuid))
        })
    }

    /// Retries only the failed download items of a previously failed task, returning the new task UUID.
    pub fn retry(task_id: String) -> Result<String, String> {
        let uuid = Uuid::parse_str(&task_id).map_err(|err| format!("invalid task UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let next_id = ctx
                .downloads
                .retry_failed_task(uuid)
                .map_err(|err| err.to_string())?;
            Ok(next_id.to_string())
        })
    }

    /// Clears completed, cancelled, and failed tasks from the Task Manager list.
    pub fn clear_finished() -> Result<u32, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.tasks.clear_finished())
        })
    }
}
