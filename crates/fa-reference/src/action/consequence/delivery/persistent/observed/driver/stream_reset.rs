//! Advance the original operator reset while retaining supervised job custody.
//! The port queues work; this trusted driver schedules and maintains the owner.

use super::FileSupervisedDriver;
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileStreamResetError, FileStreamResetReceipt,
};

impl FileSupervisedDriver {
    /// Advance one admitted reset quantum or its separate original finalizer.
    /// The caller must poll independent Stop and deadlines before every call,
    /// including after Ready. No call opens an opportunity or renews a grant.
    ///
    /// Native and learned histories retain their distinct reset protocols and
    /// budgets. After return or a caught unwind, helper/key maintenance consults
    /// the current original owner. Invalid local custody can be retired without
    /// cancelling or refunding the original ledger reservation or unknown effect.
    pub fn advance_stream_reset(
        &mut self,
        max_events: usize,
    ) -> Result<Option<FileStreamResetReceipt>, FileStreamResetError> {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            {
                let host = self
                    .supervisor
                    .host()
                    .map_err(|_| FileStreamResetError::Unavailable)?;
                if let Some(job) = &self.job {
                    job.check_owner(&host)
                        .map_err(|_| FileStreamResetError::Unavailable)?;
                }
            }
            self.supervisor.advance_stream_reset(max_events)
        }));
        self.reap_helpers();
        match result {
            Ok(result) => result,
            Err(payload) => std::panic::resume_unwind(payload),
        }
    }
}
