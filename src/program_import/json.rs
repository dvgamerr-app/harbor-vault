//! JSON exports.
use super::*;
use std::collections::{HashMap, HashSet};

fn entries(value: &Value) -> impl Iterator<Item = (&String, &Value)> {
    value.as_object().into_iter().flatten()
}

fn hidden(yes: bool) -> u8 {
    if yes { HIDDEN } else { TEXT }
}

/// Keeps the members that have no place of their own as custom fields.
fn rest(item: &mut Draft, row: &Value, mapped: &[&str]) {
    for (name, value) in entries(row) {
        if !mapped.contains(&name.as_str()) {
            item.text(name, &string(value));
        }
    }
}

pub(super) fn avast(source: &Source) -> Result<Import> {
    let root = source.json()?;
    let mut import = Import::new();
    for row in list(&root.0["logins"]) {
        let mut item = Draft::login(
            &string(&row["custName"]),
            &string(&row["url"]),
            &string(&row["loginName"]),
            &string(&row["pwd"]),
        );
        item.notes = string(&row["note"]);
        import.add(item);
    }
    for row in list(&root.0["notes"]) {
        let mut item = Draft::of(SECURE_NOTE, &string(&row["label"]));
        item.notes = string(&row["text"]);
        import.add(item);
    }
    for row in list(&root.0["cards"]) {
        let mut item = Draft::of(CARD, &string(&row["custName"]));
        item.notes = string(&row["note"]);
        item.set("cardholderName", &string(&row["holderName"]));
        item.card_number(&string(&row["cardNumber"]));
        item.set("code", &string(&row["cvv"]));
        item.set("expMonth", &string(&row["expirationDate"]["month"]));
        item.set("expYear", &string(&row["expirationDate"]["year"]));
        import.add(item);
    }
    Ok(import)
}

/// An HTML page with JSON in its text area.
pub(super) fn clipperz(source: &Source) -> Result<Import> {
    let root = parse_json(&html_text(source.text()?, "textarea")?)?;
    let mut import = Import::new();
    for entry in list(&root.0) {
        let label = string(&entry["label"]);
        let mut item = Draft::new(label.split(' ').next().unwrap_or(""));
        item.notes = string(&entry["data"]["notes"]).replace("\\n", "\n");
        // The label of the field that gave the password, and whether it names a password.
        let mut password: Option<(String, bool)> = None;
        for (_, field) in entries(&entry["currentVersion"]["fields"]) {
            let (label, value) = (string(&field["label"]), string(&field["value"]));
            let kind = hidden(field["hidden"] == true);
            match string(&field["actionType"]).to_lowercase().as_str() {
                "password" => {
                    let named = PASSWORD_NAMES.contains(&label.to_lowercase().as_str());
                    if item.password.is_empty()
                        || named && password.as_ref().is_none_or(|old| !old.1)
                    {
                        let old = Zeroizing::new(std::mem::replace(&mut item.password, value));
                        if let Some((label, _)) = password.replace((label, named)) {
                            item.field(&label, &old, HIDDEN);
                        }
                    } else {
                        item.field(&label, &value, kind);
                    }
                }
                "email" | "username" | "user" | "name" if item.username.is_empty() => {
                    item.username = value;
                }
                "url" if item.uris.is_empty() => item.uri(&value),
                "email" | "username" | "user" | "name" | "url" => item.field(&label, &value, kind),
                _ => {
                    let empty = item.password.is_empty();
                    csv::guess(&mut item, &label, &value, kind);
                    if empty && !item.password.is_empty() {
                        password = Some((label, true));
                    }
                }
            }
        }
        item.note_if_empty();
        import.add(item);
    }
    Ok(import)
}

pub(super) fn dashlane(source: &Source) -> Result<Import> {
    fn note(row: &Value, name: &str, mapped: &str) -> Draft {
        let mut item = Draft::of(SECURE_NOTE, name);
        rest(&mut item, row, &[mapped]);
        item
    }
    let root = source.json()?;
    let mut import = Import::new();
    for (section, rows) in entries(&root.0) {
        for row in list(rows) {
            let get = |name: &str| string(&row[name]);
            let item = match section.as_str() {
                "ADDRESS" => {
                    let mut item = Draft::of(IDENTITY, &get("addressName"));
                    item.set("address1", &get("addressFull"));
                    item.set("city", &get("city"));
                    item.set("state", &get("state"));
                    item.set("postalCode", &get("zipcode"));
                    item.set("country", &get("country").to_uppercase());
                    let mapped = [
                        "addressName",
                        "addressFull",
                        "city",
                        "state",
                        "zipcode",
                        "country",
                    ];
                    rest(&mut item, row, &mapped);
                    item
                }
                "AUTHENTIFIANT" => {
                    let (login, second, email) =
                        (get("login"), get("secondaryLogin"), get("email"));
                    let user = first(&[&login, &second]);
                    let mut item = Draft::login(
                        &get("title"),
                        &get("domain"),
                        first(&[user, &email]),
                        &get("password"),
                    );
                    if !blank(user) && !blank(&email) {
                        item.notes = format!("Email: {email}\n");
                    }
                    item.notes.push_str(&get("note"));
                    item.totp = first(&[&get("otpUrl"), &get("otpSecret")]).into();
                    if !blank(&login) {
                        item.text("secondaryLogin", &second);
                    }
                    let mapped = [
                        "title",
                        "domain",
                        "login",
                        "secondaryLogin",
                        "email",
                        "password",
                        "note",
                        "otpUrl",
                        "otpSecret",
                    ];
                    rest(&mut item, row, &mapped);
                    item.note_if_empty();
                    item
                }
                "BANKSTATEMENT" => note(row, &get("BankAccountName"), "BankAccountName"),
                "IDCARD" => note(row, &get("Fullname"), "Fullname"),
                "PAYMENTMEANS_CREDITCARD" => {
                    let mut item = Draft::of(CARD, "");
                    item.card_number(&get("cardNumber"));
                    item.set("cardholderName", &get("owner"));
                    let name = [get("bank"), item.detail("brand").to_owned()];
                    let name: Vec<_> = name.into_iter().filter(|part| !blank(part)).collect();
                    item.name = name.join(" - ");
                    item.set("code", &get("securityCode"));
                    item.set("expMonth", get("expireMonth").trim_start_matches('0'));
                    item.set("expYear", &get("expireYear"));
                    let mapped = [
                        "cardNumber",
                        "owner",
                        "bank",
                        "securityCode",
                        "expireMonth",
                        "expireYear",
                    ];
                    rest(&mut item, row, &mapped);
                    item
                }
                "IDENTITY" => {
                    let mut item = Draft::of(IDENTITY, &get("fullName"));
                    item.full_name(&get("fullName"));
                    item.set("username", &get("pseudo"));
                    rest(&mut item, row, &["fullName", "pseudo"]);
                    item
                }
                "PAYMENTMEAN_PAYPAL" => {
                    let mut item = Draft::login(
                        first(&[&get("name"), "PayPal"]),
                        "",
                        &get("login"),
                        &get("password"),
                    );
                    rest(&mut item, row, &["name", "login", "password"]);
                    item
                }
                "EMAIL" => continue,
                _ => note(row, "Generic Note", ""),
            };
            import.add(item);
        }
    }
    Ok(import)
}

pub(super) fn enpass(source: &Source) -> Result<Import> {
    let root = source.json()?;
    let mut import = Import::new();
    let rows: HashMap<_, _> = list(&root.0["folders"])
        .iter()
        .map(|row| (string(&row["uuid"]), row))
        .collect();
    let mut folders = HashMap::new();
    for row in list(&root.0["folders"]) {
        let id = string(&row["uuid"]);
        let mut path = Vec::new();
        let mut seen = HashSet::new();
        let mut at = id.clone();
        while let Some(row) = rows.get(&at)
            && path.len() < MAX_DEPTH
            && seen.insert(at.clone())
        {
            path.push(string(&row["title"]).replace('/', "-"));
            at = string(&row["parent_uuid"]);
        }
        path.reverse();
        folders.insert(id, import.folder(&path.join("/")));
    }
    for row in list(&root.0["items"]) {
        let mut item = Draft::new(&string(&row["title"]));
        item.favorite = row["favorite"].as_i64().unwrap_or(0) > 0;
        item.folder = folders
            .get(&string(&row["folders"][0]))
            .cloned()
            .unwrap_or_default();
        let fields = list(&row["fields"]);
        let template = string(&row["template_type"]);
        let has_password = fields
            .iter()
            .any(|field| field["type"] == "password" && !blank(&string(&field["value"])));
        let login = template.starts_with("login.")
            || template.starts_with("password.")
            || !template.contains("identity.") && has_password;
        if template.starts_with("creditcard.") {
            item.kind = CARD;
        } else if !login {
            item.kind = SECURE_NOTE;
        }
        for field in fields {
            let value = string(&field["value"]);
            let kind = string(&field["type"]);
            if blank(&value) || kind == "section" {
                continue;
            }
            let placed = match (item.kind, kind.as_str()) {
                (LOGIN, "username" | "email") if item.username.is_empty() => {
                    item.username.clone_from(&value);
                    true
                }
                (LOGIN, "password") if item.password.is_empty() => {
                    item.password.clone_from(&value);
                    true
                }
                (LOGIN, "totp") if item.totp.is_empty() => {
                    item.totp.clone_from(&value);
                    true
                }
                (LOGIN, "url") => {
                    item.uri(&value);
                    true
                }
                (LOGIN, ".Android#") => {
                    // android://<certificate>==@<package>
                    let package = value.rsplit_once("==@").map_or_else(
                        || value.replace("androidapp://", "").replace("android://", ""),
                        |(_, package)| package.to_owned(),
                    );
                    item.uri(&format!("androidapp://{package}"));
                    true
                }
                (CARD, "ccType") => true,
                (CARD, "ccName") => item.fill("cardholderName", &value),
                (CARD, "ccNumber") if item.detail("number").is_empty() => {
                    item.card_number(&value);
                    true
                }
                (CARD, "ccCvc") => item.fill("code", &value),
                (CARD, "ccExpiry") if item.detail("expYear").is_empty() => item.expiration(&value),
                _ => false,
            };
            if !placed {
                item.field(
                    &string(&field["label"]),
                    &value,
                    hidden(field["sensitive"] == 1),
                );
            }
        }
        let note = string(&row["note"]);
        if !blank(&note) {
            let long = std::mem::replace(&mut item.notes, note.trim_end().to_owned());
            if !long.is_empty() {
                item.notes.push('\n');
                item.notes.push_str(&long);
            }
        }
        item.note_if_empty();
        import.add(item);
    }
    Ok(import)
}

pub(super) fn fsecure(source: &Source) -> Result<Import> {
    let root = source.json()?;
    let mut import = Import::new();
    for (_, row) in entries(&root.0["data"]) {
        let get = |name: &str| string(&row[name]);
        let mut item = match row["type"].as_i64() {
            Some(1) => Draft::login(
                &get("service"),
                &get("url"),
                &get("username"),
                &get("password"),
            ),
            Some(2) => {
                let mut item = Draft::of(CARD, &get("service"));
                item.set("cardholderName", &get("username"));
                item.card_number(&get("creditNumber"));
                item.set("code", &get("creditCvv"));
                let expiry = get("creditExpiry");
                if !item.expiration(&expiry) {
                    item.text("Expiration", &expiry);
                }
                item.text("PIN", &get("password"));
                item
            }
            _ => continue,
        };
        item.favorite = row["favorite"].as_i64().unwrap_or(0) > 0;
        item.notes.insert_str(0, &get("notes"));
        item.note_if_empty();
        import.add(item);
    }
    Ok(import)
}

pub(super) fn gnome(source: &Source) -> Result<Import> {
    let root = source.json()?;
    let mut import = Import::new();
    for (ring, rows) in entries(&root.0) {
        for row in list(rows) {
            let label = string(&row["display_name"]);
            let website = label.starts_with("http");
            let name = if website {
                let name = label.replace("http://", "").replace("https://", "");
                name.chars().take(30).collect()
            } else {
                label.clone()
            };
            let mut item = Draft::login(
                &name,
                if website { &label } else { "" },
                &string(&row["attributes"]["username_value"]),
                &string(&row["secret"]),
            );
            item.folder = import.folder(ring);
            rest(
                &mut item,
                &row["attributes"],
                &["username_value", "xdg:schema"],
            );
            import.add(item);
        }
    }
    Ok(import)
}

pub(super) fn passky(source: &Source) -> Result<Import> {
    let root = source.json()?;
    ensure!(
        root.0["encrypted"] != true,
        "Unable to import an encrypted Passky backup"
    );
    let mut import = Import::new();
    for row in list(&root.0["passwords"]) {
        let site = string(&row["website"]);
        let mut item = Draft::login(
            &site,
            &site,
            &string(&row["username"]),
            &string(&row["password"]),
        );
        item.notes = string(&row["message"]);
        item.note_if_empty();
        import.add(item);
    }
    Ok(import)
}

pub(super) fn passman(source: &Source) -> Result<Import> {
    let root = source.json()?;
    let mut import = Import::new();
    for row in list(&root.0) {
        let get = |name: &str| string(&row[name]);
        let (user, email) = (get("username"), get("email"));
        let mut item = Draft::login(
            &get("label"),
            &get("url"),
            first(&[&user, &email]),
            &get("password"),
        );
        item.folder = import.folder(&string(&row["tags"][0]["text"]));
        if !blank(&user) && !blank(&email) {
            item.notes = format!("Email: {email}\n");
        }
        item.notes.push_str(&get("description"));
        item.totp = string(&row["otp"]["secret"]);
        for field in list(&row["custom_fields"]) {
            if field["field_type"] == "text" || field["field_type"] == "password" {
                item.field(
                    &string(&field["label"]),
                    &string(&field["value"]),
                    hidden(field["field_type"] == "password"),
                );
            }
        }
        item.note_if_empty();
        import.add(item);
    }
    Ok(import)
}

pub(super) fn passwordboss(source: &Source) -> Result<Import> {
    let root = source.json()?;
    let mut import = Import::new();
    let expiry = |item: &mut Draft, text: &str| {
        if let Some((month, year)) = month_year(text) {
            item.set("expMonth", &month);
            item.set("expYear", &year);
        } else {
            item.text("Expiration date", text);
        }
    };
    let custom = |item: &mut Draft, fields: &Value| {
        for field in list(fields) {
            item.text(&string(&field["name"]), &string(&field["value"]));
        }
    };
    if root.0.is_array() {
        for row in list(&root.0) {
            let get = |name: &str| string(&row[name]);
            let card = row["itemTypeName"] == "CreditCard";
            let mut item = Draft::of(if card { CARD } else { LOGIN }, &get("name"));
            item.folder = import.folder(&get("folder"));
            item.notes = get("notes");
            let mut mapped = vec![
                "id",
                "itemType",
                "itemTypeName",
                "logoColor",
                "folder",
                "name",
                "notes",
                "customFields",
                "tags",
            ];
            if card {
                item.card_number(&get("cardNumber"));
                item.set("cardholderName", &get("nameOnCard"));
                item.set("code", &get("securityCode"));
                expiry(&mut item, &get("expirationDate"));
                item.text("Issuing Bank", &get("issuingBank"));
                item.text("Issue Date", &get("issueDate"));
                item.field("PIN", &get("pin"), HIDDEN);
                mapped.extend([
                    "cardNumber",
                    "nameOnCard",
                    "securityCode",
                    "expirationDate",
                    "cardType",
                    "issuingBank",
                    "issueDate",
                    "pin",
                ]);
            } else {
                item.uri(&get("url"));
                item.username = get("username");
                item.password = get("password");
                item.totp = get("totp");
                if blank(&item.username) {
                    item.username = get("email");
                    mapped.push("email");
                }
                mapped.extend(["url", "username", "password", "totp"]);
            }
            custom(&mut item, &row["customFields"]);
            let tags: Vec<_> = list(&row["tags"]).iter().map(string).collect();
            item.text("Tags", &tags.join(", "));
            for (name, value) in entries(row) {
                if !mapped.contains(&name.as_str()) {
                    let secret = PASSWORD_NAMES.contains(&name.to_lowercase().as_str());
                    item.field(name, &string(value), hidden(secret));
                }
            }
            item.note_if_empty();
            import.add(item);
        }
        return Ok(import);
    }
    let folders: HashMap<_, _> = list(&root.0["folders"])
        .iter()
        .map(|row| (string(&row["id"]), import.folder(&string(&row["name"]))))
        .collect();
    for row in list(&root.0["items"]) {
        let details = &row["identifiers"];
        if details.is_null() {
            continue;
        }
        let card = row["type"] == "CreditCard";
        let mut item = Draft::of(if card { CARD } else { LOGIN }, &string(&row["name"]));
        item.uri(&string(&row["login_url"]));
        item.folder = folders
            .get(&string(&row["folder"]))
            .cloned()
            .unwrap_or_default();
        item.notes = string(&details["notes"])
            .replace("\\r\\n", "\n")
            .replace("\\n", "\n");
        for (name, value) in entries(details) {
            let text = string(value);
            match name.as_str() {
                "notes" | "ignoreItemInSecurityScore" => {}
                "custom_fields" => custom(&mut item, value),
                "cardNumber" if card => item.card_number(&text),
                "nameOnCard" if card => item.set("cardholderName", &text),
                "security_code" if card => item.set("code", &text),
                "expires" if card => expiry(&mut item, &text),
                "cardType" if card => {}
                "username" | "email" if !card && item.username.is_empty() => item.username = text,
                "password" if !card => item.password = text,
                "totp" if !card => item.totp = text,
                name if !card && item.uris.is_empty() && URI_NAMES.contains(&name) => {
                    item.uri(&text)
                }
                name => item.text(name, &text),
            }
        }
        item.note_if_empty();
        import.add(item);
    }
    Ok(import)
}

pub(super) fn psono(source: &Source) -> Result<Import> {
    let root = source.json()?;
    let mut import = Import::new();
    psono_folder(&mut import, &root.0, "", 0)?;
    Ok(import)
}

fn psono_folder(import: &mut Import, row: &Value, path: &str, depth: usize) -> Result<()> {
    ensure!(depth < 64, "Folders are nested too deeply");
    for folder in list(&row["folders"]) {
        let name = string(&folder["name"]).replace('/', "-");
        psono_folder(import, folder, &format!("{path}/{name}"), depth + 1)?;
    }
    for row in list(&row["items"]) {
        let kind = string(&row["type"]);
        let prefix = if kind == "mail_gpg_own_key" {
            "mail_gpg_own_key"
        } else {
            &kind
        };
        let get = |name: &str| string(&row[format!("{prefix}_{name}").as_str()]);
        let mut item = Draft::login(
            first(&[&get("title"), &string(&row["name"])]),
            &get("url"),
            &get("username"),
            &get("password"),
        );
        item.notes = get("notes");
        let mut mapped = vec!["title", "notes", "url", "username", "password"];
        match kind.as_str() {
            "website_password" => {
                item.field("website_password_auto_submit", &get("auto_submit"), BOOLEAN);
                item.text("website_password_url_filter", &get("url_filter"));
                mapped.extend(["auto_submit", "url_filter"]);
            }
            "totp" => {
                item.totp = get("code");
                mapped.push("code");
            }
            "note" => item.kind = SECURE_NOTE,
            "environment_variables" => {
                item.kind = SECURE_NOTE;
                for pair in list(&row["environment_variables_variables"]) {
                    item.text(&string(&pair["key"]), &string(&pair["value"]));
                }
                mapped.push("variables");
            }
            "mail_gpg_own_key" => {
                item.kind = SECURE_NOTE;
                item.notes = get("public");
                item.field("mail_gpg_own_key_private", &get("private"), HIDDEN);
                mapped.extend(["public", "private"]);
            }
            _ => {}
        }
        let mapped: Vec<_> = mapped
            .iter()
            .map(|name| format!("{prefix}_{name}"))
            .collect();
        let mut mapped: Vec<_> = mapped.iter().map(String::as_str).collect();
        mapped.extend(["type", "name"]);
        if kind == "website_password" {
            mapped.extend(["autosubmit", "urlfilter"]);
        }
        rest(&mut item, row, &mapped);
        item.folder = import.folder(path);
        import.add(item);
    }
    Ok(())
}

pub(super) fn keeper(source: &Source) -> Result<Import> {
    let root = source.json()?;
    let mut import = Import::new();
    let folder = |name: &Value| string(name).replace("\\\\", "-").replace('/', "-");
    for row in list(&root.0["shared_folders"]) {
        import.folder(&folder(&row["path"]));
    }
    let mut drafts: Vec<(String, Draft)> = Vec::new();
    for row in list(&root.0["records"]) {
        let mut item = Draft::login(
            &string(&row["title"]),
            &string(&row["login_url"]),
            &string(&row["login"]),
            &string(&row["password"]),
        );
        item.notes = string(&row["notes"]);
        let mut fields = Json(row["custom_fields"].clone());
        keeper_kind(&mut item, &string(&row["$type"]), &mut fields.0);
        for (key, value) in entries(&fields.0) {
            keeper_field(&mut item, key, value);
        }
        for place in list(&row["folders"]) {
            for name in ["folder", "shared_folder"] {
                let name = import.folder(&folder(&place[name]));
                if item.folder.is_empty() {
                    item.folder = name;
                }
            }
        }
        item.note_if_empty();
        drafts.push((string(&row["uid"]), item));
    }
    // A record can point at the address, card or file of another one.
    for (index, row) in list(&root.0["records"]).iter().enumerate() {
        for (key, ids) in entries(&row["references"]) {
            let (kind, _) = keeper_key(key);
            let kind = kind.strip_suffix("Ref").unwrap_or(kind);
            let ids = ids
                .as_array()
                .map_or(std::slice::from_ref(ids), Vec::as_slice);
            for id in ids {
                let found = drafts
                    .iter()
                    .find(|(uid, _)| !uid.is_empty() && *uid == string(id))
                    .and_then(|(_, item)| item.fields.iter().find(|field| field.0 == kind))
                    .cloned();
                if let Some((name, value, _)) = found {
                    drafts[index].1.text(&name, &value);
                }
            }
        }
    }
    for (_, item) in drafts {
        import.add(item);
    }
    Ok(import)
}

/// Splits `$type:label:1` into its type and label.
fn keeper_key(key: &str) -> (&str, &str) {
    let (kind, name) = match key.strip_prefix('$') {
        Some(key) => key.split_once(':').unwrap_or((key, "")),
        None => ("", key),
    };
    (kind.trim(), without_number(name.trim()))
}

fn without_number(name: &str) -> &str {
    match name.as_bytes() {
        [.., b':', digit] if digit.is_ascii_digit() => &name[..name.len() - 2],
        _ => name,
    }
}

/// Moves the fields of a card, identity or key to their own places.
fn keeper_kind(item: &mut Draft, kind: &str, fields: &mut Value) {
    let mut take = |name: &str| {
        let Some(fields) = fields.as_object_mut() else {
            return Json(Value::Null);
        };
        let key = fields
            .keys()
            .find(|key| {
                let key = without_number(key);
                key.strip_suffix(':').unwrap_or(key) == name
            })
            .cloned();
        Json(key.and_then(|key| fields.remove(&key)).unwrap_or_default())
    };
    let number = match kind {
        "bankCard" => {
            item.kind = CARD;
            let card = take("$paymentCard");
            item.set("cardholderName", &string(&take("$text:cardholderName").0));
            item.card_number(&string(&card.0["cardNumber"]));
            item.set("code", &string(&card.0["cardSecurityCode"]));
            let expiry = string(&card.0["cardExpirationDate"]);
            match expiry.split_once('/') {
                Some((month, year)) if !year.contains('/') => {
                    item.set("expMonth", month);
                    item.set("expYear", year);
                }
                _ => item.text("Expiration date", &expiry),
            }
            item.field("PIN", &string(&take("$pinCode").0), HIDDEN);
            None
        }
        "driverLicense" => Some(("licenseNumber", "$accountNumber:dlNumber")),
        "ssnCard" => Some(("ssn", "$accountNumber:identityNumber")),
        "passport" => Some(("passportNumber", "$accountNumber:passportNumber")),
        "sshKeys" => {
            let pair = take("$keyPair");
            let private = string(&pair.0["privateKey"]);
            let passphrase = item.password.clone();
            if blank(&private) {
                item.kind = SECURE_NOTE;
                item.field("Passphrase", &passphrase, HIDDEN);
            } else {
                item.ssh(&private, &passphrase);
            }
            if item.kind != SSH {
                item.text("Public key", &string(&pair.0["publicKey"]));
            }
            None
        }
        _ => return,
    };
    if let Some((key, field)) = number {
        item.kind = IDENTITY;
        item.set(key, &string(&take(field).0));
        let name = take("$name");
        item.set("firstName", &string(&name.0["first"]));
        item.set("middleName", &string(&name.0["middle"]));
        item.set("lastName", &string(&name.0["last"]));
    }
    // These kinds have no login of their own.
    let username = std::mem::take(&mut item.username);
    item.text("Username", &username);
    let password = std::mem::take(&mut item.password);
    if kind != "sshKeys" || item.kind == SSH {
        item.field("Password", &password, HIDDEN);
    }
    for uri in std::mem::take(&mut item.uris) {
        item.text("URL", &uri);
    }
}

fn keeper_field(item: &mut Draft, key: &str, value: &Value) {
    let (kind, name) = keeper_key(key);
    let name = first(&[name, kind, key]);
    let values = value
        .as_array()
        .map_or(std::slice::from_ref(value), Vec::as_slice);
    for value in values {
        keeper_value(item, kind, name, value);
    }
}

/// One value of a typed Keeper field.
pub(super) fn keeper_value(item: &mut Draft, kind: &str, name: &str, value: &Value) {
    let join = |value: &Value, names: &[&str], separator: &str| {
        names
            .iter()
            .map(|name| string(&value[*name]))
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(separator)
    };
    let get = |name: &str| string(&value[name]);
    match kind {
        "oneTimeCode" if item.kind == LOGIN && item.totp.is_empty() => {
            item.totp = string(value);
        }
        "oneTimeCode" => item.field("TOTP", &string(value), HIDDEN),
        "url" if item.kind == LOGIN => item.uri(&string(value)),
        "url" => item.text("URL", &string(value)),
        "host" => {
            item.text("Hostname", &get("hostName"));
            item.text("Port", &get("port"));
        }
        "keyPair" => {
            item.text("Public key", &get("publicKey"));
            item.field("Private key", &get("privateKey"), HIDDEN);
        }
        "securityQuestion" => {
            item.text("Security question", &get("question"));
            item.field("Security question answer", &get("answer"), HIDDEN);
        }
        "appFiller" => {}
        "date" | "birthDate" | "expirationDate" => {
            // Midnight of the computer that made the export.
            let date = value
                .as_i64()
                .and_then(chrono::DateTime::from_timestamp_millis)
                .map_or_else(
                    || string(value),
                    |date| {
                        date.with_timezone(&chrono::Local)
                            .format("%Y-%m-%d")
                            .to_string()
                    },
                );
            item.text(name, &date);
        }
        "name" => item.text(name, &join(value, &["first", "middle", "last"], " ")),
        "address" => item.text(
            name,
            &join(
                value,
                &["street1", "street2", "city", "state", "zip", "country"],
                ", ",
            ),
        ),
        "phone" => {
            let part = |name: &str, before: &str, after: &str| {
                let text = get(name);
                if text.is_empty() {
                    text
                } else {
                    format!("{before}{text}{after} ")
                }
            };
            let text = [
                part("region", "(", ")"),
                part("number", "", ""),
                part("ext", "ext. ", ""),
                part("type", "(", ")"),
            ]
            .concat();
            item.text(name, text.trim());
        }
        "bankAccount" => {
            let (other, account) = (get("otherType"), get("accountType"));
            let parts = [
                ("Type", first(&[&other, &account]).to_owned()),
                ("Account Number", get("accountNumber")),
                ("Routing Number", get("routingNumber")),
            ];
            let parts: Vec<_> = parts
                .iter()
                .filter(|(_, value)| !value.is_empty())
                .map(|(name, value)| format!("{name}: {value}"))
                .collect();
            item.text(name, &parts.join(", "));
        }
        kind => item.whole_field(
            name,
            &string(value),
            hidden(matches!(kind, "pinCode" | "secret")),
        ),
    }
}

pub(super) fn protonpass(source: &Source) -> Result<Import> {
    let bytes = source.entry("Proton Pass/data.json")?;
    let root = Source {
        bytes: &bytes,
        ..*source
    }
    .json()?;
    ensure!(
        root.0["encrypted"] != true,
        "Encrypted ProtonPass exports are not supported. Export again without encryption"
    );
    let mut import = Import::new();
    for (_, vault) in entries(&root.0["vaults"]) {
        let folder = string(&vault["name"]);
        for row in list(&vault["items"]) {
            // 2 is in the trash.
            if row["state"] == 2 {
                continue;
            }
            let data = &row["data"];
            let content = &data["content"];
            let get = |name: &str| string(&content[name]);
            let mut item = Draft::new(&string(&data["metadata"]["name"]));
            item.notes = string(&data["metadata"]["note"]);
            item.favorite = row["pinned"] == true;
            item.folder = import.folder(&folder);
            match string(&data["type"]).as_str() {
                "login" => {
                    for uri in list(&content["urls"]) {
                        item.uri(&string(uri));
                    }
                    let (user, email) = (get("itemUsername"), get("itemEmail"));
                    item.username = first(&[&user, &email]).into();
                    if !blank(&user) {
                        item.text("email", &email);
                    }
                    item.password = get("password");
                    item.totp = get("totpUri");
                }
                "alias" => item.username = string(&row["aliasEmail"]),
                "creditCard" => {
                    item.kind = CARD;
                    item.set("cardholderName", &get("cardholderName"));
                    item.card_number(&get("number"));
                    item.set("code", &get("verificationNumber"));
                    // YYYY-MM
                    let expiry = get("expirationDate");
                    if let Some((year, month)) = expiry.split_once('-') {
                        item.set(
                            "expMonth",
                            month.get(..2).unwrap_or(month).trim_start_matches('0'),
                        );
                        item.set("expYear", year);
                    } else {
                        item.text("Expiration date", &expiry);
                    }
                    item.field("PIN", &get("pin"), HIDDEN);
                }
                "identity" => proton_identity(&mut item, content),
                "sshKey" => {
                    item.ssh(&get("privateKey"), "");
                    if item.kind != SSH {
                        item.text("Public key", &get("publicKey"));
                    }
                }
                "wifi" => {
                    item.kind = SECURE_NOTE;
                    item.field("Password", &get("password"), HIDDEN);
                    item.text("SSID", &get("ssid"));
                    let security = match content["security"].as_i64() {
                        Some(1) => "WPA",
                        Some(2) => "WPA2",
                        Some(3) => "WPA3",
                        Some(4) => "WEP",
                        _ => "Unknown",
                    };
                    item.text("Security", security);
                }
                "note" | "custom" => item.kind = SECURE_NOTE,
                _ => {
                    item.kind = SECURE_NOTE;
                    for (name, value) in entries(content) {
                        if value.is_string() || value.is_number() {
                            item.text(name, &string(value));
                        }
                    }
                }
            }
            proton_fields(&mut item, &data["extraFields"]);
            if data["type"] != "identity" {
                for section in list(&content["sections"]) {
                    proton_fields(&mut item, &section["sectionFields"]);
                }
            }
            import.add(item);
        }
    }
    Ok(import)
}

fn proton_fields(item: &mut Draft, fields: &Value) {
    for field in list(fields) {
        let kind = string(&field["type"]);
        let value = &field["data"][match kind.as_str() {
            "totp" => "totpUri",
            "timestamp" => "timestamp",
            _ => "content",
        }];
        item.field(
            &string(&field["fieldName"]),
            &string(value),
            hidden(matches!(kind.as_str(), "totp" | "hidden")),
        );
    }
}

fn proton_identity(item: &mut Draft, content: &Value) {
    let get = |name: &str| string(&content[name]);
    item.kind = IDENTITY;
    let full = get("fullName");
    let parts: Vec<_> = full.split_whitespace().collect();
    item.set(
        "firstName",
        first(&[parts.first().unwrap_or(&""), &get("firstName")]),
    );
    item.set(
        "lastName",
        &if parts.len() > 1 {
            parts[parts.len() - 1].to_owned()
        } else {
            get("lastName")
        },
    );
    item.set(
        "middleName",
        &if parts.len() > 2 {
            parts[1..parts.len() - 1].join(" ")
        } else {
            get("middleName")
        },
    );
    for (key, name) in [
        ("email", "email"),
        ("phone", "phoneNumber"),
        ("company", "company"),
        ("ssn", "socialSecurityNumber"),
        ("licenseNumber", "licenseNumber"),
        ("passportNumber", "passportNumber"),
        ("address1", "organization"),
        ("address2", "streetAddress"),
        ("city", "city"),
        ("state", "stateOrProvince"),
        ("postalCode", "zipOrPostalCode"),
        ("country", "countryOrRegion"),
    ] {
        item.set(key, &get(name));
    }
    item.set(
        "address3",
        format!("{} {}", get("floor"), get("county")).trim(),
    );
    for (name, value) in entries(content) {
        match name.as_str() {
            "extraPersonalDetails"
            | "extraAddressDetails"
            | "extraContactDetails"
            | "extraWorkDetails" => proton_fields(item, value),
            "extraSections" => {
                for section in list(value) {
                    proton_fields(item, &section["sectionFields"]);
                }
            }
            "fullName"
            | "firstName"
            | "middleName"
            | "lastName"
            | "email"
            | "phoneNumber"
            | "company"
            | "socialSecurityNumber"
            | "passportNumber"
            | "licenseNumber"
            | "organization"
            | "streetAddress"
            | "floor"
            | "county"
            | "city"
            | "stateOrProvince"
            | "zipOrPostalCode"
            | "countryOrRegion" => {}
            name => item.text(name, &string(value)),
        }
    }
}
