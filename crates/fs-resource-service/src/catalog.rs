//! The packed catalog of the module: its commands and the forms it offers.
//!
//! Pattern: Registry (data, not code) - the ONE place is `catalog/` of the repository, the folder the module package ships; no copy and no
//! link in the crate. Texts are in `texts/` next to it.

/// The commands of the module, as `catalog/commands.json` declares them.
pub const COMMANDS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../catalog/commands.json"
));
/// The forms of the module, as `catalog/forms.json` declares them.
pub const FORMS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../catalog/forms.json"
));

use fs_kernel_interfaces::module::Declaration;
use fs_kernel_module::{CommandKind, declaration, read_commands};

use crate::forms::COMMAND_HOLD;

/// What `catalog/commands.json` declares: a hold is made on the set (it names its key itself), a release and a look-up are about one hold.
pub(crate) fn declared() -> Declaration {
    let commands = read_commands(COMMANDS, kind_of).expect("the embedded commands.json reads");
    declaration(&commands).expect("the embedded commands.json declares every command completely")
}

/// Which of the commands is about the set and which about one record.
pub(crate) fn kind_of(key: &str) -> CommandKind {
    if key == COMMAND_HOLD {
        CommandKind::Set
    } else {
        CommandKind::Record
    }
}
