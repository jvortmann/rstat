//! The adapter trait and the detection that picks an adapter for a folder.

use std::cell::OnceCell;
use std::path::Path;

use crate::{Detail, Error, Status, git};

/// The git config key that picks the adapter: `auto`, or the name of an adapter.
const VCS_SETTING: &str = "rstat.vcs";

/// The value of `rstat.vcs` that lets detection pick the adapter. It is the default.
const AUTO: &str = "auto";

/// The git config key that turns on the icons of a Nerd Font in the prompt line.
const NERD_FONT_SETTING: &str = "rstat.nerdfont";

/// One kind of repository, such as git or a GitButler workspace.
///
/// Detection calls `status` only after `applies` returned `true` for the same folder.
/// An adapter fills the model and prints nothing.
pub trait Adapter {
    /// The value of the setting `rstat.vcs` that selects this adapter, such as `git`.
    fn name(&self) -> &'static str;

    /// Says whether this adapter reads the repository whose top folder is `folder`.
    fn applies(&self, folder: &Folder) -> Result<bool, Error>;

    /// Fills the status model for that repository, with the parts that `detail` asks for.
    /// It returns `None` when the repository has nothing to show, such as before its first
    /// commit.
    fn status(&self, folder: &Folder, detail: Detail) -> Result<Option<Status>, Error>;
}

/// A folder that detection asks the adapters about.
///
/// It opens each repository handle once, at the first request, so that the adapters share it.
pub struct Folder<'a> {
    path: &'a Path,
    git: OnceCell<Option<git::Repo>>,
}

impl<'a> Folder<'a> {
    pub fn new(path: &'a Path) -> Self {
        Folder {
            path,
            git: OnceCell::new(),
        }
    }

    /// The value of the git config key `rstat.vcs` of the repository in this folder, or
    /// `None` when it is not set.
    pub fn vcs_setting(&self) -> Result<Option<String>, Error> {
        Ok(self.git()?.and_then(|repo| repo.config_value(VCS_SETTING)))
    }

    /// The value of the git config key `rstat.nerdfont` of the repository in this folder,
    /// and a note when the value is not a boolean. The value is `false` when the key is not
    /// set or is not a boolean.
    pub fn nerd_font_setting(&self) -> Result<(bool, Option<String>), Error> {
        let value = self
            .git()?
            .and_then(|repo| repo.config_boolean(NERD_FONT_SETTING));
        Ok(match value {
            None => (false, None),
            Some(Ok(nerd_font)) => (nerd_font, None),
            Some(Err(value)) => (
                false,
                Some(format!(
                    "{NERD_FONT_SETTING} has the value \"{value}\", which is not a boolean. \
                     rstat uses false."
                )),
            ),
        })
    }

    /// The git repository whose top folder is this folder, or `None`.
    pub fn git(&self) -> Result<Option<&git::Repo>, Error> {
        if let Some(repo) = self.git.get() {
            return Ok(repo.as_ref());
        }
        let repo = git::Repo::open(self.path)?;
        Ok(self.git.get_or_init(|| repo).as_ref())
    }
}

/// Walks up from `start`. In each folder, it uses the adapter that the setting
/// `rstat.vcs` names, when that adapter applies. Otherwise it asks the adapters in
/// their order, the most specific first, and uses the first that applies. Then the
/// status gets a note when the setting has an unknown value, or when the named adapter
/// did not apply. The status also gets the setting `rstat.nerdfont` of that folder, with
/// a note when its value is not a boolean.
pub fn detect(
    start: &Path,
    adapters: &[&dyn Adapter],
    detail: Detail,
) -> Result<Option<Status>, Error> {
    for path in start.ancestors() {
        let folder = Folder::new(path);
        let setting = folder.vcs_setting()?;
        let (nerd_font, nerd_font_note) = folder.nerd_font_setting()?;
        // The notes of `rstat.vcs` come first.
        let with_settings = |status: Status, mut notes: Vec<String>| {
            notes.extend(nerd_font_note.clone());
            Status {
                notes,
                nerd_font,
                ..status
            }
        };
        let mut notes = Vec::new();
        let forced = match setting.as_deref() {
            None | Some(AUTO) => None,
            Some(value) => {
                let named = adapters.iter().find(|adapter| adapter.name() == value);
                if named.is_none() {
                    notes.push(unknown_value_note(value, adapters));
                }
                named
            }
        };
        if let Some(adapter) = forced {
            if adapter.applies(&folder)? {
                let status = adapter.status(&folder, detail)?;
                return Ok(status.map(|status| with_settings(status, notes)));
            }
            notes.push(format!(
                "{VCS_SETTING} is {0}, but the {0} adapter does not apply to this repository. \
                 rstat uses {AUTO}.",
                adapter.name()
            ));
        }
        for adapter in adapters {
            if adapter.applies(&folder)? {
                let status = adapter.status(&folder, detail)?;
                return Ok(status.map(|status| with_settings(status, notes)));
            }
        }
    }
    Ok(None)
}

/// The note for a value of `rstat.vcs` that names no adapter. It quotes the value, which
/// can be empty, and lists the values.
fn unknown_value_note(value: &str, adapters: &[&dyn Adapter]) -> String {
    let mut values: Vec<&str> = std::iter::once(AUTO)
        .chain(adapters.iter().map(|adapter| adapter.name()))
        .collect();
    let last = values.pop().unwrap_or(AUTO);
    let values = if values.is_empty() {
        last.to_string()
    } else {
        format!("{} and {last}", values.join(", "))
    };
    format!(
        "{VCS_SETTING} has the unknown value \"{value}\". rstat uses {AUTO}. The values are {values}."
    )
}
