use std::future::Future;
use std::path::PathBuf;

use gpui::{App, PathPromptOptions};

/// The desktop has no dialog for folders. Why is in the log.
pub struct NoFolderDialog;

/// Has the user choose a folder in the dialog of the system; `None` if they changed their
/// mind. `button` says what happens to it.
pub fn ask_for_folder(
    button: &'static str,
    cx: &App,
) -> impl Future<Output = Result<Option<PathBuf>, NoFolderDialog>> + use<> {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(button.into()),
    });
    async move {
        match chosen.await {
            Ok(Ok(paths)) => Ok(paths.and_then(|paths| paths.into_iter().next())),
            Ok(Err(error)) => {
                tracing::error!(code = "no_folder_dialog", "{error:#}");
                Err(NoFolderDialog)
            }
            // The program ends.
            Err(_) => Ok(None),
        }
    }
}
