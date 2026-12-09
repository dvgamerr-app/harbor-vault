//! Decrypted Send drafts and records; account authorization belongs to the server controller.
use crate::{send_crypto::Key, v2_crypto::Blob};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// Recipient authentication stored on an existing Send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Email OTP authentication.
    Email,
    /// A password proof is configured.
    Password,
    /// No additional recipient authentication.
    None,
}

/// New authentication input; passwords are zeroized and never included in Debug output.
pub enum Authentication {
    /// No additional recipient authentication.
    None,
    /// A plaintext password, hashed under the per-Send secret before transmission.
    Password(Zeroizing<String>),
    /// Recipient addresses, validated by the calling form and account policy.
    Emails(Vec<String>),
}

/// Whether an edit retains existing authentication or explicitly replaces it.
pub enum AuthEdit<'a> {
    /// Omit proof and email fields so the server retains existing authentication.
    Preserve(Access),
    /// Set the supplied authentication.
    Set(&'a Authentication),
}

/// Authentication changes accepted by the account controller.
pub enum EditAuthentication {
    /// Resolve the existing authentication from the current account's record.
    Preserve,
    /// Explicitly replace authentication on form submission.
    Set(Authentication),
}

/// The server accepted the mutation; a notice must not invite a duplicate create.
#[derive(Debug)]
pub struct Mutation {
    /// Canonical server UUID, absent when an accepted create returned an unreadable response.
    pub id: Option<String>,
    /// Read-back or local persistence failed after acceptance; Sync before further changes.
    pub notice: Option<String>,
}

/// File metadata; file contents are immutable when editing an existing Send.
pub struct File {
    /// Server-assigned file identifier, absent before creation.
    pub id: Option<String>,
    /// Plaintext filename.
    pub name: Zeroizing<String>,
    /// Server-provided byte count.
    pub size: Option<String>,
    /// Server-provided formatted byte count.
    pub size_name: Option<String>,
}

/// Item Send metadata; organization name and item identity remain clear on the wire.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Metadata {
    /// UUID of the source vault item.
    pub item_id: String,
    /// Folder name, encrypted separately on the wire.
    pub folder_name: Option<Zeroizing<String>>,
    /// Collection names, encrypted separately on the wire.
    pub collection_names: Option<Vec<Zeroizing<String>>>,
    /// Source organization display name.
    pub organization_name: Option<String>,
    /// Source item creation time.
    pub creation_date: Option<DateTime<Utc>>,
    /// Source item revision time.
    pub revision_date: Option<DateTime<Utc>>,
}

/// A copy of vault content and metadata prepared for sharing.
pub struct Item {
    /// Validated source blob; sharing encryption removes password history and passkeys.
    pub blob: Blob,
    /// Source item display context.
    pub metadata: Metadata,
}

/// Exactly one Send content kind.
pub enum Content {
    /// Text with the source hidden-by-default display preference.
    Text {
        /// Plaintext content; absence differs from an empty string.
        text: Option<Zeroizing<String>>,
        /// Whether the recipient initially sees masked text.
        hidden: bool,
    },
    /// File metadata; encrypted file bytes are transported separately.
    File(File),
    /// Vault item content sealed in a versioned blob.
    Item(Box<Item>),
}

/// Send fields shared by creation and edits, without account-specific permissions.
pub struct Draft {
    /// Plaintext sender-visible label.
    pub name: Zeroizing<String>,
    /// Plaintext sender-only notes.
    pub notes: Option<Zeroizing<String>>,
    /// One text, file or item payload.
    pub content: Content,
    /// Optional access quota; the API uses a signed 32-bit count.
    pub max_access_count: Option<u32>,
    /// Whether recipient access is disabled.
    pub disabled: bool,
    /// Whether recipients see the sender's email.
    pub hide_email: bool,
    /// Required server deletion timestamp.
    pub deletion_date: DateTime<Utc>,
    /// Optional access expiry timestamp.
    pub expiration_date: Option<DateTime<Utc>>,
}

/// A decrypted server record; its secret key is never serialized or printed.
pub struct View {
    /// Server Send UUID, if present in the response.
    pub id: Option<String>,
    /// Opaque recipient access identifier.
    pub access_id: Option<String>,
    /// Decrypted editable fields.
    pub draft: Draft,
    /// Per-Send key used for editing and constructing a recipient link.
    pub key: Key,
    /// Current recipient authentication mode.
    pub access: Access,
    /// Whether a password proof exists, without revealing the proof.
    pub has_password: bool,
    /// Current email-auth recipients.
    pub emails: Vec<String>,
    /// Number of recipient accesses reported by the server.
    pub access_count: u32,
    /// Server revision timestamp.
    pub revision_date: DateTime<Utc>,
}

/// One inventory row; a damaged record does not hide healthy Sends.
pub enum Row {
    /// Successfully decrypted content for the unlocked account.
    Decrypted(Box<View>),
    /// Ciphertext remains stored; no content access is granted.
    Unavailable {
        /// Canonical UUID, absent when the record has no valid identity.
        id: Option<String>,
        /// Reason the record could not be read.
        message: String,
    },
}
