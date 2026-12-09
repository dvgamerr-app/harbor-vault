//! Non-secret commands offered by the current vault row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Favorite,
    Edit,
    Attachments,
    Clone,
    AssignCollections,
    Archive,
    Unarchive,
    Restore,
    Trash,
    Delete,
}
impl Action {
    pub fn label(self, favorite: bool) -> &'static str {
        match self {
            Self::Favorite if favorite => "Unfavorite",
            Self::Favorite => "Favorite",
            Self::Edit => "Edit",
            Self::Attachments => "Attachments",
            Self::Clone => "Clone",
            Self::AssignCollections => "Assign to Collections",
            Self::Archive => "Archive",
            Self::Unarchive => "Unarchive",
            Self::Restore => "Restore",
            Self::Trash => "Delete",
            Self::Delete => "Permanently delete",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::Favorite => "star",
            Self::Edit => "edit",
            Self::Attachments => "attach",
            Self::Clone => "duplicate",
            Self::AssignCollections => "collection",
            Self::Archive => "archive",
            Self::Unarchive => "unarchive",
            Self::Restore => "undo",
            Self::Trash | Self::Delete => "delete",
        }
    }
}
