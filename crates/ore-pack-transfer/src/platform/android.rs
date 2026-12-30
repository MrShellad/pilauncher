//! Android sandbox stub: desktop third-party launchers are not discoverable on Android.

use ore_domain::ExternalLauncherKind;

use super::CandidateLauncherRoot;

pub(super) fn candidate_roots(_kind: ExternalLauncherKind) -> Vec<CandidateLauncherRoot> {
    Vec::new()
}
