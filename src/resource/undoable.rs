//! A delete the user can take back for a few seconds.

use super::Resource;

/// How long a delete waits, unless [`Resource::undoable_delete_for`] says otherwise.
const USUAL_SECONDS: u64 = 8;

/// The longest it may wait: a tab left open that long is likely to be closed.
const MOST_SECONDS: u64 = 60;

impl Resource {
    /// Deleting waits for a few seconds, which the panel spends on a message
    /// with an **Undo** button: until it runs out, nothing has been sent to the
    /// server, and Undo puts the rows back as they were. This is for the
    /// deletes in a list, on a record's page and in bulk, also into the trash
    /// ([`soft_delete`](Resource::soft_delete)); deleting forever from the
    /// trash is not.
    ///
    /// ```ignore
    /// products::resource().undoable_delete()
    /// ```
    ///
    /// Closing the tab, or leaving the panel, before the time is up goes ahead
    /// with the delete. The request is the usual one, sent after the wait, so
    /// what the user may delete, hooks and history are as for any delete, and a
    /// refusal reaches them then, not when they asked. The API is unchanged:
    /// it deletes at once. Waits 8 seconds; see
    /// [`undoable_delete_for`](Resource::undoable_delete_for).
    #[must_use]
    pub fn undoable_delete(self) -> Self {
        self.undoable_delete_for(USUAL_SECONDS)
    }

    /// [`undoable_delete`](Resource::undoable_delete) waiting `seconds`, from 1
    /// to 60.
    #[must_use]
    pub fn undoable_delete_for(mut self, seconds: u64) -> Self {
        self.undo_seconds = Some(seconds);
        self
    }

    /// What's wrong with the time to undo, if anything.
    pub(crate) fn bad_undo(&self) -> Option<String> {
        let seconds = self.undo_seconds?;
        (!(1..=MOST_SECONDS).contains(&seconds)).then(|| {
            format!("`undoable_delete_for` waits 1 to {MOST_SECONDS} seconds, not {seconds}")
        })
    }
}
