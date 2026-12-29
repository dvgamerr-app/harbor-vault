//! XML exports.
use super::*;
use roxmltree::{Document, Node, NodeId, ParsingOptions};
use std::collections::{HashMap, HashSet};

pub(super) fn parse(text: &str) -> Result<Document<'_>> {
    // An export never needs entities or an external definition.
    static UNSAFE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)<!ENTITY|<!DOCTYPE[^>\[]*\b(SYSTEM|PUBLIC)\b").unwrap());
    ensure!(
        !UNSAFE.is_match(text),
        "The import file refers to external data"
    );
    Document::parse_with_options(
        text,
        ParsingOptions {
            allow_dtd: true,
            ..ParsingOptions::default()
        },
    )
    .map_err(|_| anyhow::anyhow!("Unable to parse the XML file"))
}

fn children<'a, 'i>(node: Node<'a, 'i>, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(move |node| node.has_tag_name(name))
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &'static str) -> Option<Node<'a, 'i>> {
    children(node, name).next()
}

fn content(node: Node) -> String {
    node.descendants()
        .filter(Node::is_text)
        .filter_map(|node| node.text())
        .collect()
}

fn text(node: Node, name: &'static str) -> String {
    child(node, name).map(content).unwrap_or_default()
}

fn find<'a, 'i>(document: &'a Document<'i>, name: &'static str) -> Result<Node<'a, 'i>> {
    document
        .descendants()
        .find(|node| node.has_tag_name(name))
        .with_context(|| format!("The file has no {name} element"))
}

pub(super) fn delinea(source: &Source) -> Result<Import> {
    let document = parse(source.text()?)?;
    let root = find(&document, "ImportFile")?;
    let mut import = Import::new();
    for folder in children(root, "Folders").flat_map(|node| children(node, "Folder")) {
        import.folder(&text(folder, "FolderPath"));
    }
    for secret in children(root, "Secrets").flat_map(|node| children(node, "Secret")) {
        let values: Vec<_> = children(secret, "SecretItems")
            .flat_map(|node| children(node, "SecretItem"))
            .map(|node| (text(node, "Slug"), text(node, "Value")))
            .filter(|(slug, value)| !blank(slug) && !blank(value))
            .collect();
        let login = values.iter().any(|(slug, _)| slug == "url");
        let mut item = Draft::of(
            if login { LOGIN } else { SECURE_NOTE },
            &text(secret, "SecretName"),
        );
        for (slug, value) in values {
            match slug.as_str() {
                "password" if login => item.password = value,
                "url" if login => item.uri(&value),
                "username" if login => item.username = value,
                "notes" => item.note(&value),
                slug => item.field(slug, &value, if slug == "password" { HIDDEN } else { TEXT }),
            }
        }
        item.folder = import.folder(&text(secret, "FolderPath"));
        import.add(item);
    }
    Ok(import)
}

pub(super) fn keepass2(source: &Source) -> Result<Import> {
    keepass(&parse(source.text()?)?, &HashMap::new())
}

/// `protected` gives the values that a KeePass database encrypts once more.
pub(super) fn keepass(
    document: &Document,
    protected: &HashMap<NodeId, Zeroizing<String>>,
) -> Result<Import> {
    let root =
        child(find(document, "KeePassFile")?, "Root").context("The file has no Root element")?;
    let group = child(root, "Group").context("The file has no Group element")?;
    let mut import = Import::new();
    let mut groups = vec![(group, String::new())];
    while let Some((group, path)) = groups.pop() {
        for entry in children(group, "Entry") {
            let mut item = Draft::new("");
            item.folder.clone_from(&path);
            for node in children(entry, "String") {
                let Some(value_node) = child(node, "Value") else {
                    continue;
                };
                let value = protected
                    .get(&value_node.id())
                    .map_or_else(|| content(value_node), |value| value.to_string());
                if blank(&value) {
                    continue;
                }
                match text(node, "Key").as_str() {
                    "URL" => item.uri(&value),
                    // A repeated field keeps its earlier value as a custom field.
                    "UserName" => {
                        let old = std::mem::replace(&mut item.username, value);
                        item.text("UserName", &old);
                    }
                    "Password" => {
                        let old = std::mem::replace(&mut item.password, value);
                        item.field("Password", &old, HIDDEN);
                    }
                    "otp" => {
                        let old = std::mem::replace(&mut item.totp, value.replace("key=", ""));
                        item.field("otp", &old, HIDDEN);
                    }
                    "Title" => {
                        let old = std::mem::replace(&mut item.name, value);
                        item.text("Title", &old);
                    }
                    "Notes" => item.notes.insert_str(0, &format!("{}\n", lines(&value))),
                    key => {
                        let hidden = protected.contains_key(&value_node.id())
                            || value_node.attribute("ProtectInMemory") == Some("True");
                        if hidden {
                            item.whole_field(key, &value, HIDDEN);
                        } else {
                            item.text(key, &value);
                        }
                    }
                }
            }
            import.add(item);
        }
        let mut inner: Vec<_> = children(group, "Group")
            .map(|group| {
                let name = text(group, "Name").replace(['/', '\\'], "-");
                let name = if blank(&name) { "-" } else { name.as_str() };
                (group, import.folder(&format!("{path}/{name}")))
            })
            .collect();
        inner.reverse();
        groups.extend(inner);
    }
    Ok(import)
}

pub(super) fn passworddepot(source: &Source) -> Result<Import> {
    use base64::Engine;
    let document = parse(source.text()?)?;
    let root = find(&document, "passwordfile")?;
    let header = child(root, "header").context("The file has no header element")?;
    let version = [text(header, "version"), text(header, "dataformat")].concat();
    ensure!(
        version.starts_with("17"),
        "Only exports of Password Depot 17 are supported"
    );
    ensure!(
        text(header, "encrypted") != "True",
        "Encrypted Password Depot files are not supported"
    );
    let passwords = child(root, "passwords").context("The file has no passwords element")?;
    let favorites: HashSet<String> = match child(root, "favorites").map(content) {
        Some(encoded) if !blank(&encoded) => {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(encoded.trim())
                .context("Invalid list of favorites")?;
            String::from_utf8_lossy(&bytes)
                .lines()
                .map(str::to_owned)
                .collect()
        }
        _ => HashSet::new(),
    };
    let mut import = Import::new();
    let mut groups: Vec<_> = children(passwords, "group")
        .map(|group| (group, String::new()))
        .collect();
    groups.reverse();
    while let Some((group, path)) = groups.pop() {
        let path = if matches!(group.attribute("fingerprint"), None | Some("" | "null")) {
            path
        } else {
            let name = group
                .attribute("name")
                .unwrap_or("-")
                .replace(['/', '\\'], "-");
            import.folder(&format!("{path}/{name}"))
        };
        for entry in children(group, "item") {
            let mut item = depot_item(entry, &favorites);
            item.folder.clone_from(&path);
            import.add(item);
        }
        let mut inner: Vec<_> = children(group, "group")
            .map(|group| (group, path.clone()))
            .collect();
        inner.reverse();
        groups.extend(inner);
    }
    Ok(import)
}

fn depot_item(entry: Node, favorites: &HashSet<String>) -> Draft {
    let source_kind = text(entry, "type");
    let mut item = Draft::of(
        match source_kind.as_str() {
            "1" => CARD,
            "2" | "4" | "7" => SECURE_NOTE,
            "3" => IDENTITY,
            _ => LOGIN,
        },
        &text(entry, "description"),
    );
    item.notes = text(entry, "comment");
    for node in entry.children().filter(Node::is_element) {
        let value = content(node);
        match node.tag_name().name() {
            "hitems" | "description" | "comment" | "type" => {}
            "username" if item.kind == LOGIN => item.username = value,
            "password" if item.kind == LOGIN => item.password = value,
            "url" if item.kind == LOGIN => item.uri(&value),
            "customfields" => {
                for field in children(node, "field") {
                    depot_field(&mut item, field);
                }
            }
            "tans" if source_kind == "5" => {
                for tan in children(node, "tan") {
                    let number = text(tan, "number");
                    let number = if number.is_empty() { "0" } else { &number };
                    for part in tan.children().filter(Node::is_element) {
                        let name = part.tag_name().name();
                        if name != "number" {
                            item.text(&format!("tan_{number}_{name}"), &content(part));
                        }
                    }
                }
            }
            name => {
                if name == "fingerprint" && favorites.contains(&value) {
                    item.favorite = true;
                }
                item.text(name, &value);
            }
        }
    }
    item
}

fn depot_field(item: &mut Draft, field: Node) {
    let get = |name: &'static str| match field.attribute(name) {
        Some(value) => value.to_owned(),
        None => text(field, name),
    };
    let (name, mut value, kind) = (get("name"), get("value"), get("type"));
    if kind == "3"
        && let Ok(days) = value.trim().parse::<i64>()
        && let Some(date) = days
            .checked_sub(25_569)
            .and_then(|days| days.checked_mul(86_400))
            .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
    {
        // Days since 30 December 1899.
        value = date.format("%Y-%m-%d").to_string();
    }
    let detail = match (item.kind, name.as_str()) {
        (CARD, "IDS_CardHolder") => "cardholderName",
        (CARD, "IDS_CardNumber") => return item.card_number(&value),
        (CARD, "IDS_CardExpires") if item.expiration(&value) => return,
        (CARD, "IDS_CardCode") => "code",
        (IDENTITY, "IDS_IdentityName") => return item.full_name(&value),
        (IDENTITY, "IDS_IdentityEmail") => "email",
        (IDENTITY, "IDS_IdentityFirstName") => "firstName",
        (IDENTITY, "IDS_IdentityLastName") => "lastName",
        (IDENTITY, "IDS_IdentityCompany") => "company",
        (IDENTITY, "IDS_IdentityAddress1") => "address1",
        (IDENTITY, "IDS_IdentityAddress2") => "address2",
        (IDENTITY, "IDS_IdentityCity") => "city",
        (IDENTITY, "IDS_IdentityState") => "state",
        (IDENTITY, "IDS_IdentityZIP") => "postalCode",
        (IDENTITY, "IDS_IdentityCountry") => "country",
        (IDENTITY, "IDS_IdentityPhone") => "phone",
        (SECURE_NOTE, "IDS_InformationText") => {
            item.note(&value);
            return;
        }
        _ => {
            let kind = match kind.as_str() {
                "1" => HIDDEN,
                "5" => BOOLEAN,
                _ if get("visible") == "0" => HIDDEN,
                _ => TEXT,
            };
            return item.field(&name, &value, kind);
        }
    };
    item.set(detail, &value);
}

pub(super) fn passworddragon(source: &Source) -> Result<Import> {
    let document = parse(source.text()?)?;
    let mut import = Import::new();
    for record in children(find(&document, "PasswordManager")?, "record") {
        let mut item = Draft::login(
            &text(record, "Account-Name"),
            &text(record, "URL"),
            &text(record, "User-Id"),
            &text(record, "Password"),
        );
        let category = text(record, "Category");
        if category != "Unfiled" {
            item.folder = import.folder(&category);
        }
        item.notes = text(record, "Notes");
        for node in record.children().filter(Node::is_element) {
            let (name, value) = (node.tag_name().name(), content(node));
            if name.starts_with("Attribute-") && value != "null" {
                item.text(name, &value);
            }
        }
        import.add(item);
    }
    Ok(import)
}

pub(super) fn pwsafe(source: &Source) -> Result<Import> {
    let document = parse(source.text()?)?;
    let root = find(&document, "passwordsafe")?;
    let delimiter = root.attribute("delimiter").unwrap_or_default();
    let mut import = Import::new();
    for entry in children(root, "entry") {
        let (user, email) = (text(entry, "username"), text(entry, "email"));
        let mut item = Draft::login(
            &text(entry, "title"),
            &text(entry, "url"),
            first(&[&user, &email]),
            &text(entry, "password"),
        );
        item.folder = import.folder(&text(entry, "group").replace('.', "/"));
        item.notes = text(entry, "notes");
        if !delimiter.is_empty() {
            item.notes = item.notes.replace(delimiter, "\n");
        }
        if !blank(&user) && !blank(&email) {
            if !item.notes.is_empty() {
                item.notes.push('\n');
            }
            item.notes.push_str("Email: ");
            item.notes.push_str(&email);
        }
        import.add(item);
    }
    Ok(import)
}

pub(super) fn safeincloud(source: &Source) -> Result<Import> {
    let document = parse(source.text()?.trim_start_matches(whitespace))?;
    let mut import = Import::new();
    for card in children(find(&document, "database")?, "card") {
        if card.attribute("template") == Some("true") || card.attribute("deleted") == Some("true") {
            continue;
        }
        let mut item = Draft::new(card.attribute("title").unwrap_or(""));
        item.favorite = card.attribute("star") == Some("true");
        let fields: Vec<_> = children(card, "field")
            .map(|node| (node, content(node)))
            .filter(|(_, value)| !blank(value))
            .collect();
        if card.attribute("type") == Some("note") {
            item.kind = SECURE_NOTE;
        } else if fields
            .iter()
            .any(|(node, _)| node.attribute("autofill") == Some("cc-number"))
        {
            item.kind = CARD;
        }
        for (node, value) in &fields {
            let name = node.attribute("name").unwrap_or("");
            let kind = node.attribute("type").unwrap_or("").to_lowercase();
            if item.kind == CARD {
                match node.attribute("autofill") {
                    Some("cc-number") => item.card_number(value),
                    Some("cc-name") => item.set("cardholderName", value),
                    Some("cc-exp") if item.expiration(value) => {}
                    Some("cc-csc") => item.set("code", value),
                    _ if kind == "notes" => item.notes.push_str(&format!("{value}\n")),
                    _ => item.field(name, value, if kind == "pin" { HIDDEN } else { TEXT }),
                }
                continue;
            }
            let login = item.kind == LOGIN;
            match kind.as_str() {
                "login" if login && item.username.is_empty() => item.username = value.clone(),
                "one_time_password" if login && item.totp.is_empty() => item.totp = value.clone(),
                "password" | "secret" | "one_time_password" => item.field(name, value, HIDDEN),
                "notes" => item.notes.push_str(&format!("{value}\n")),
                "weblogin" | "website" if login => item.uri(value),
                _ => item.text(name, value),
            }
        }
        for notes in children(card, "notes") {
            item.notes.push_str(&content(notes));
            item.notes.push('\n');
        }
        if item.kind == LOGIN {
            // The field named like a password, or else the first hidden one, which also stays.
            let named = item.fields.iter().position(|(name, _, kind)| {
                *kind == HIDDEN && PASSWORD_NAMES.contains(&name.to_lowercase().as_str())
            });
            if let Some(index) = named {
                item.password = item.fields.remove(index).1;
            } else if let Some(field) = item.fields.iter().find(|field| field.2 == HIDDEN) {
                item.password = field.1.clone();
            }
        }
        import.add(item);
    }
    Ok(import)
}

pub(super) fn stickypassword(source: &Source) -> Result<Import> {
    let document = parse(source.text()?)?;
    let database =
        child(find(&document, "root")?, "Database").context("The file has no Database element")?;
    let groups: HashMap<_, _> = children(database, "Groups")
        .flat_map(|node| children(node, "Group"))
        .filter_map(|group| Some((group.attribute("ID")?, group)))
        .collect();
    let accounts: HashMap<_, _> = children(database, "Accounts")
        .flat_map(|node| children(node, "Account"))
        .flat_map(|account| {
            children(account, "LoginLinks")
                .flat_map(|node| children(node, "Login"))
                .filter_map(move |login| Some((login.attribute("SourceLoginID")?, account)))
        })
        .collect();
    let mut import = Import::new();
    for login in children(database, "Logins").flat_map(|node| children(node, "Login")) {
        let Some(id) = login.attribute("ID").filter(|id| !blank(id)) else {
            continue;
        };
        let account = accounts.get(id);
        let get = |name| {
            account
                .and_then(|account| account.attribute(name))
                .unwrap_or("")
        };
        let mut item = Draft::login(
            get("Name"),
            get("Link"),
            first(&[
                login.attribute("RealName").unwrap_or(""),
                login.attribute("Name").unwrap_or(""),
            ]),
            login.attribute("Password").unwrap_or(""),
        );
        item.notes = get("Comments").replace("/n", "\n");
        let mut path = Vec::new();
        let mut parent = get("ParentID");
        while let Some(group) = groups.get(parent)
            && path.len() < 64
        {
            path.push(group.attribute("Name").unwrap_or("-").replace('/', "-"));
            parent = group.attribute("ParentID").unwrap_or("");
        }
        path.reverse();
        item.folder = import.folder(&path.join("/"));
        import.add(item);
    }
    Ok(import)
}
