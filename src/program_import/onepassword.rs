//! 1Password exports: 1PUX, 1PIF and the CSV files of version 6 and 7.
use super::csv::{Record, records};
use super::*;

/// Fills the place that a field designates in the item; tells whether it had one.
fn place(item: &mut Draft, id: &str, value: &str) -> bool {
    match (item.kind, id) {
        (LOGIN, "username") if item.username.is_empty() => item.username = value.into(),
        (LOGIN, "password") if item.password.is_empty() => item.password = value.into(),
        (LOGIN, id) if item.totp.is_empty() && id.starts_with("TOTP_") => item.totp = value.into(),
        (CARD, "ccnum") if item.detail("number").is_empty() => item.card_number(value),
        (CARD, "cvv") => return item.fill("code", value),
        (CARD, "cardholder") => return item.fill("cardholderName", value),
        // YYYYMM
        (CARD, "expiry") if item.detail("expYear").is_empty() && value.len() == 6 => {
            let (Some(year), Some(month)) = (value.get(..4), value.get(4..)) else {
                return false;
            };
            item.set("expMonth", month.strip_prefix('0').unwrap_or(month));
            item.set("expYear", year);
        }
        (CARD, "type") => {}
        (IDENTITY, "firstname") => return item.fill("firstName", value),
        (IDENTITY, "lastname") => return item.fill("lastName", value),
        (IDENTITY, "initial") => return item.fill("middleName", value),
        (IDENTITY, "defphone") => return item.fill("phone", value),
        (IDENTITY, "company") => return item.fill("company", value),
        (IDENTITY, "email") => return item.fill("email", value),
        (IDENTITY, "username") => return item.fill("username", value),
        _ => return false,
    }
    true
}

fn address(item: &mut Draft, value: &Value) {
    item.set("address1", &string(&value["street"]));
    item.set("city", &string(&value["city"]));
    item.set("state", &string(&value["state"]));
    item.set("postalCode", &string(&value["zip"]));
    item.set("country", &string(&value["country"]).to_uppercase());
}

pub(super) fn pif(source: &Source) -> Result<Import> {
    let mut import = Import::new();
    for line in source.text()?.lines().filter(|line| line.starts_with('{')) {
        let row = parse_json(line)?;
        let row = &row.0;
        if row["trashed"] == true {
            continue;
        }
        // Windows vaults and others name the parts of an item differently.
        let windows = !blank(&string(&row["hmac"]));
        let (details, overview) = if windows {
            (&row["details"], &row["overview"])
        } else {
            (&row["secureContents"], row)
        };
        let has = |name: &str| !blank(&string(&details[name]));
        let mut item = Draft::new(&string(&overview["title"]));
        item.kind = if windows {
            if has("ccnum") || has("cvv") {
                CARD
            } else if has("firstname") || has("address1") {
                IDENTITY
            } else {
                LOGIN
            }
        } else {
            match string(&row["typeName"]).as_str() {
                "securenotes.SecureNote" => SECURE_NOTE,
                "wallet.financial.CreditCard" => CARD,
                "identities.Identity" => IDENTITY,
                _ => LOGIN,
            }
        };
        item.favorite = !matches!(
            &row["openContents"]["faveIndex"],
            Value::Null | Value::Bool(false)
        ) && row["openContents"]["faveIndex"] != 0;
        if windows {
            for uri in list(&overview["URLs"]) {
                item.uri(&string(&uri["u"]));
            }
        } else {
            for uri in list(&details["URLs"]) {
                item.uri(&string(&uri["url"]));
            }
            if item.uris.is_empty() {
                item.uri(&string(&row["location"]));
            }
        }
        item.password_history(&details["passwordHistory"], "value", "time");
        item.password = string(&details["password"]);
        item.notes = lines(&string(&details["notesPlain"]));
        let sections = list(&details["sections"]).iter();
        for (fields, id, value, name) in
            std::iter::once((&details["fields"], "designation", "value", "name"))
                .chain(sections.map(|section| (&section["fields"], "n", "v", "t")))
        {
            for field in list(fields) {
                pif_field(&mut item, field, [id, value, name]);
            }
        }
        item.note_if_empty();
        import.add(item);
    }
    Ok(import)
}

fn pif_field(item: &mut Draft, field: &Value, [id, value, name]: [&str; 3]) {
    let raw = &field[value];
    let id = string(&field[id]);
    if item.kind == IDENTITY && id == "address" && raw.is_object() {
        return address(item, raw);
    }
    let value = match raw.as_i64() {
        Some(at) if field["k"] == "date" => utc_date(at),
        _ => string(raw),
    };
    if blank(&value) || place(item, &id, &value) {
        return;
    }
    let name = string(&field[name]);
    let name = if blank(&name) { "no_name" } else { &name };
    if name == "password" && item.history.iter().any(|(old, _)| *old == value) {
        return;
    }
    let kind = if field["k"] == "concealed" {
        HIDDEN
    } else {
        TEXT
    };
    item.field(name, &value, kind);
}

pub(super) fn pux(source: &Source) -> Result<Import> {
    let bytes = source.entry("export.data")?;
    let root = Source {
        bytes: &bytes,
        ..*source
    }
    .json()?;
    let mut import = Import::new();
    let vaults = list(&root.0["accounts"])
        .iter()
        .flat_map(|account| list(&account["vaults"]));
    for row in vaults.flat_map(|vault| list(&vault["items"])) {
        let item = pux_item(row, &mut import);
        import.add(item);
    }
    Ok(import)
}

fn pux_item(row: &Value, import: &mut Import) -> Draft {
    let category = string(&row["categoryUuid"]);
    let (overview, details) = (&row["overview"], &row["details"]);
    let mut item = Draft::of(
        match category.as_str() {
            "101" | "002" => CARD,
            "003" | "100" | "111" | "113" | "114" => SECURE_NOTE,
            "103" | "106" | "004" | "104" | "105" | "107" | "108" => IDENTITY,
            _ => LOGIN,
        },
        &string(&overview["title"]),
    );
    item.favorite = row["favIndex"] == 1;
    item.archived = row["state"] == "archived";
    for uri in list(&overview["urls"]) {
        item.uri(&string(&uri["url"]));
    }
    if item.uris.is_empty() {
        item.uri(&string(&overview["url"]));
    }
    let tag = string(&overview["tags"][0]);
    let tag: Vec<_> = tag
        .split(' ')
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |letter| {
                format!("{}{}", letter.to_uppercase(), letters.as_str())
            })
        })
        .collect();
    item.folder = import.folder(&tag.join(" "));
    for field in list(&details["loginFields"]) {
        let value = string(&field["value"]);
        let designation = string(&field["designation"]);
        if !value.is_empty() && matches!(designation.as_str(), "username" | "password") {
            item.kind = LOGIN;
            if designation == "username" {
                item.username = value;
            } else {
                item.password = value;
            }
            continue;
        }
        let name = string(&field["name"]);
        match string(&field["fieldType"]).as_str() {
            "P" => item.field(&name, &value, HIDDEN),
            "C" => {
                let on = if value.is_empty() { "false" } else { "true" };
                item.field(&name, on, BOOLEAN);
            }
            _ => item.text(&name, &value),
        }
    }
    if category == "005" {
        item.password = string(&details["password"]);
    }
    item.password_history(&details["passwordHistory"], "value", "time");
    item.notes = lines(&string(&details["notesPlain"])).trim_end().into();
    for section in list(&details["sections"]) {
        for field in list(&section["fields"]) {
            pux_field(&mut item, &category, field, &string(&section["title"]));
        }
    }
    item.note_if_empty();
    item
}

fn pux_field(item: &mut Draft, category: &str, field: &Value, section: &str) {
    let Some((kind, raw)) = field["value"]
        .as_object()
        .and_then(|value| value.iter().next())
    else {
        return;
    };
    let value = match (kind.as_str(), raw.as_i64()) {
        ("date", Some(at)) => utc_date(at),
        ("email", _) if raw.is_object() => string(&raw["email_address"]),
        _ => string(raw),
    };
    if blank(&value) && !raw.is_object() {
        return;
    }
    let (id, title) = (string(&field["id"]), string(&field["title"]));
    if kind == "sshKey" {
        let private = string(&raw["privateKey"]);
        let metadata = string(&raw["metadata"]["privateKey"]);
        return item.ssh(first(&[&metadata, &private]), "");
    }
    if kind == "address" && item.kind == IDENTITY {
        return address(item, raw);
    }
    let placed = match item.kind {
        LOGIN => match (category, id.as_str(), title.as_str()) {
            (_, _, "username" | "password") => place(item, &title, &value),
            ("110", "url", _) | ("112", _, "hostname") if item.uris.is_empty() => {
                item.uri(&value);
                true
            }
            ("112", _, "credential") if item.password.is_empty() => {
                item.password.clone_from(&value);
                true
            }
            (_, id, _) if id.starts_with("TOTP_") => place(item, id, &value),
            _ => false,
        },
        CARD if category == "101" && id == "owner" => item.fill("cardholderName", &value),
        IDENTITY if kind == "email" => item.fill("email", &value),
        IDENTITY => {
            let detail = match (category, id.as_str()) {
                ("103" | "106", "fullname")
                | ("104" | "108", "name")
                | ("105" | "107", "member_name")
                    if item.detail("firstName").is_empty() =>
                {
                    return item.full_name(&value);
                }
                ("103", "address") => "address1",
                ("103" | "104", "country") | ("106", "issuing_country") => "country",
                ("103" | "104", "state") => "state",
                ("103", "number") => "licenseNumber",
                ("106", "number") => "passportNumber",
                ("108", "number") => "ssn",
                ("105", "org_name") | ("107", "company_name") => "company",
                ("105", "phone") => "phone",
                _ => "",
            };
            if detail.is_empty() {
                place(item, &id, &value)
            } else {
                item.fill(detail, &value)
            }
        }
        _ => place(item, &id, &value),
    };
    if !placed && !(title == "password" && item.history.iter().any(|(old, _)| *old == value)) {
        item.reprompt |= field["guarded"] == true;
        let hidden = if kind == "concealed" { HIDDEN } else { TEXT };
        item.field(first(&[&title, section]), &value, hidden);
    }
    if kind == "email" {
        item.text("provider", &string(&raw["provider"]));
    }
}

pub(super) fn mac_csv(source: &Source) -> Result<Import> {
    csv(source, false)
}

pub(super) fn windows_csv(source: &Source) -> Result<Import> {
    csv(source, true)
}

fn csv(source: &Source, windows: bool) -> Result<Import> {
    let rows = crate::csv_import::rows_with(source.bytes, None, Some(b'\\'))?;
    records(&rows, |row, import| {
        let columns: Vec<_> = row
            .columns()
            .map(|(name, value)| (name, name.to_lowercase(), value))
            .collect();
        let get = |name: &str| {
            columns
                .iter()
                .find(|(_, lower, _)| lower == name)
                .map_or("", |(_, _, value)| value)
        };
        if blank(get("title")) {
            return Ok(());
        }
        let mut item = Draft::new(get("title"));
        item.notes = [get("notesplain"), get("notes")]
            .into_iter()
            .filter(|text| !blank(text))
            .collect::<Vec<_>>()
            .join("\n");
        item.kind = if windows {
            windows_kind(row)
        } else {
            match get("type") {
                "Credit Card" => CARD,
                "Identity" => IDENTITY,
                _ => LOGIN,
            }
        };
        let mut email = "";
        for (name, lower, value) in &columns {
            if blank(value)
                || csv_place(&mut item, lower, value, windows)
                || matches!(
                    lower.as_str(),
                    "ainfo"
                        | "autosubmit"
                        | "notesplain"
                        | "ps"
                        | "scope"
                        | "tags"
                        | "title"
                        | "uuid"
                        | "notes"
                        | "type"
                )
                || lower.starts_with("section:")
                || lower.starts_with("section ")
            {
                continue;
            }
            if lower == "email" && email.is_empty() {
                email = value;
                if item.kind == LOGIN {
                    continue;
                }
            }
            if let ("created date" | "modified date", Ok(at)) = (lower.as_str(), value.parse()) {
                item.text(&format!("1Password {name}"), &utc_date(at));
                continue;
            }
            let secret = ["password", "key", "secret"]
                .iter()
                .any(|part| lower.contains(part));
            // "address 9: address"
            let name = if item.kind == IDENTITY
                && lower.starts_with("address ")
                && lower.ends_with(": address")
            {
                "address"
            } else {
                name
            };
            item.field(name, value, if secret { HIDDEN } else { TEXT });
        }
        if item.kind == LOGIN && !email.is_empty() {
            if item.username.is_empty() && !email.contains("://") {
                item.username = email.into();
            } else {
                item.text("email", email);
            }
        }
        item.note_if_empty();
        import.add(item);
        Ok(())
    })
}

fn windows_kind(row: &Record) -> u8 {
    static CARD_COLUMNS: LazyLock<[Regex; 2]> = LazyLock::new(|| {
        [r"(?i)\d+: number", r"(?i)\d+: expiry date"].map(|text| Regex::new(text).unwrap())
    });
    static PERSON: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)name \d+: (first name|initial|last name)|internet \d+: email").unwrap()
    });
    let has = |pattern: &Regex| {
        row.columns()
            .any(|(name, value)| !blank(value) && pattern.is_match(name))
    };
    if has(&PERSON) {
        IDENTITY
    } else if CARD_COLUMNS.iter().all(has) {
        CARD
    } else {
        LOGIN
    }
}

/// Fills the place that a column belongs to; tells whether it had one.
fn csv_place(item: &mut Draft, column: &str, value: &str, windows: bool) -> bool {
    match item.kind {
        LOGIN => match column {
            "username" | "password" => place(item, column, value),
            "url" | "urls" => {
                value.lines().for_each(|uri| item.uri(uri));
                true
            }
            _ => false,
        },
        CARD if column.contains("verification number") => item.fill("code", value),
        CARD if column.contains("cardholder name") => item.fill("cardholderName", value),
        CARD if column.contains("expiry date") && item.detail("expYear").is_empty() => {
            // Windows writes a whole date, others MM/YYYY.
            let parts: Vec<_> = value.split('/').collect();
            let (month, year) = match parts.as_slice() {
                [month, _, year] if windows => (month, year),
                [month, year] => (month, year),
                _ => return false,
            };
            item.set("expMonth", month.strip_prefix('0').unwrap_or(month));
            item.set("expYear", year.get(..4).unwrap_or(year));
            true
        }
        CARD if column.contains("number") && item.detail("number").is_empty() => {
            item.card_number(value);
            true
        }
        IDENTITY => [
            ("first name", "firstName"),
            ("initial", "middleName"),
            ("last name", "lastName"),
            ("username", "username"),
            ("email", "email"),
            ("default phone", "phone"),
            ("company", "company"),
        ]
        .iter()
        .find(|(name, _)| column.contains(name))
        .is_some_and(|(_, detail)| item.fill(detail, value)),
        _ => false,
    }
}
