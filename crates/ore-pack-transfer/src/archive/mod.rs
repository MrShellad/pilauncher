//! Bidirectional archive reader and writer adapter implementing
//! [`ore_ports::PackArchiveReader`] and [`ore_ports::PackArchiveWriter`].

mod reader;
mod writer;

use std::path::Path;

use async_trait::async_trait;
use ore_domain::{
    ExportPackFormat, OreError, OreResult, PackExportSummary, PackExtractOutcome, PackExtractSpec,
    PackTransferError, ParsedLocalPack, PortablePackSpec,
};
use ore_ports::{PackArchiveReader, PackArchiveWriter, TransferProgressCallback};
use tokio_util::sync::CancellationToken;

/// Default multi-format modpack archive codec (`.pipack`, `.mrpack`, CurseForge, MultiMC, MCBBS).
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultPackArchiveCodec;

#[async_trait]
impl PackArchiveReader for DefaultPackArchiveCodec {
    async fn inspect(&self, archive_path: &Path) -> OreResult<ParsedLocalPack> {
        let path = archive_path.to_path_buf();
        let err_path = path.clone();
        tokio::task::spawn_blocking(move || reader::inspect_archive_blocking(&path))
            .await
            .map_err(|err| {
                OreError::PackTransfer(PackTransferError::UnsupportedArchiveFormat {
                    path: err_path,
                    reason: format!("archive inspect worker failed: {err}"),
                })
            })?
    }

    async fn extract_payload(
        &self,
        archive_path: &Path,
        spec: &PackExtractSpec,
        instance_dir: &Path,
        cancel: CancellationToken,
        on_progress: Option<TransferProgressCallback>,
    ) -> OreResult<PackExtractOutcome> {
        let archive = archive_path.to_path_buf();
        let spec_owned = spec.clone();
        let dest = instance_dir.to_path_buf();
        let err_path = archive.clone();
        tokio::task::spawn_blocking(move || {
            reader::extract_payload_blocking(
                &archive,
                &spec_owned,
                &dest,
                &cancel,
                on_progress.as_ref(),
            )
        })
        .await
        .map_err(|err| {
            OreError::PackTransfer(PackTransferError::ExportFailed {
                path: err_path,
                reason: format!("archive extract worker failed: {err}"),
            })
        })?
    }
}

#[async_trait]
impl PackArchiveWriter for DefaultPackArchiveCodec {
    async fn write_archive(
        &self,
        format: ExportPackFormat,
        spec: &PortablePackSpec,
        dest_path: &Path,
        cancel: CancellationToken,
        on_progress: Option<TransferProgressCallback>,
    ) -> OreResult<PackExportSummary> {
        let spec_owned = spec.clone();
        let dest = dest_path.to_path_buf();
        let err_path = dest.clone();
        tokio::task::spawn_blocking(move || {
            writer::write_archive_blocking(
                format,
                &spec_owned,
                &dest,
                &cancel,
                on_progress.as_ref(),
            )
        })
        .await
        .map_err(|err| {
            OreError::PackTransfer(PackTransferError::ExportFailed {
                path: err_path,
                reason: format!("archive export worker failed: {err}"),
            })
        })?
    }
}
