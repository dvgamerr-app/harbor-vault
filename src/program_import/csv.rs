//! Comma-separated and other plain-text exports.
use super::*;
use crate::csv_import::{Row, rows, rows_with};

/// A row of a file whose first row names the columns.
pub(super) struct Record<'a> {
    header: &'a Row,
    cells: &'a Row,
}
impl<'a> Record<'a> {
    pub(super) fn get(&self, name: &str) -> &'a str {
        self.columns()
            .find(|(column, _)| *column == name)
            .map_or("", |(_, value)| value)
    }

    /// Whether the file has this column.
    fn has(&self, name: &str) -> bool {
        self.columns().any(|(column, _)| column == name)
    }

    pub(super) fn columns(&self) -> impl Iterator<Item = (&'a str, &'a str)> + use<'a> {
        self.header.iter().zip(self.cells).map(|(name, value)| {
            (
                name.strip_prefix('\u{feff}').unwrap_or(name),
                value.as_str(),
            )
        })
    }

    /// Cells after the last named column.
    fn extra(&self) -> impl Iterator<Item = &'a str> + use<'a> {
        self.cells
            .iter()
            .skip(self.header.len())
            .map(|cell| cell.as_str())
    }

    /// Keeps the columns that have no place of their own as custom fields.
    fn rest(&self, draft: &mut Draft, mapped: &[&str]) {
        for (name, value) in self.columns() {
            if !mapped.contains(&name) {
                draft.text(name, value);
            }
        }
    }
}

fn filled(row: &Row) -> bool {
    row.iter().any(|cell| !blank(cell))
}

pub(super) fn records(
    rows: &[Row],
    mut each: impl FnMut(&Record, &mut Import) -> Result<()>,
) -> Result<Import> {
    let mut import = Import::new();
    if let Some((header, rows)) = rows.split_first() {
        for cells in rows.iter().filter(|row| filled(row)) {
            each(&Record { header, cells }, &mut import)?;
        }
    }
    Ok(import)
}

fn named(source: &Source, mut each: impl FnMut(&Record, &mut Import)) -> Result<Import> {
    records(&rows(source.bytes)?, |row, import| {
        each(row, import);
        Ok(())
    })
}

fn unnamed(source: &Source, mut each: impl FnMut(&[&str], &mut Import)) -> Result<Import> {
    let rows = rows(source.bytes)?;
    let mut import = Import::new();
    for row in rows.iter().filter(|row| filled(row)) {
        let cells: Vec<_> = row.iter().map(|cell| cell.as_str()).collect();
        each(&cells, &mut import);
    }
    Ok(import)
}

pub(super) fn arc(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let url = row.get("url");
        let mut item = Draft::login(&host(url), url, row.get("username"), row.get("password"));
        item.notes = row.get("note").into();
        import.add(item);
    })
}

pub(super) fn ascendo(source: &Source) -> Result<Import> {
    unnamed(source, |row, import| {
        let [name, .., notes] = row else {
            return;
        };
        let mut item = Draft::new(name);
        item.notes = or_empty(notes);
        if row.len() > 2 && row.len() % 2 == 0 {
            for pair in row[1..row.len() - 1].as_chunks::<2>().0 {
                let (field, value) = (pair[0], pair[1]);
                if blank(field) || blank(value) {
                    continue;
                }
                guess(&mut item, field, value, TEXT);
            }
        }
        item.note_if_empty();
        import.add(item);
    })
}

/// Places a value by the name of its field, or keeps it as a custom field.
pub(super) fn guess(item: &mut Draft, field: &str, value: &str, kind: u8) {
    let name = field.to_lowercase();
    if item.password.is_empty() && PASSWORD_NAMES.contains(&name.as_str()) {
        item.password = value.into();
    } else if item.username.is_empty() && USERNAME_NAMES.contains(&name.as_str()) {
        item.username = value.into();
    } else if item.uris.is_empty() && URI_NAMES.contains(&name.as_str()) {
        item.uri(value);
    } else {
        item.field(field, value, kind);
    }
}

pub(super) fn avast(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        import.add(Draft::login(
            row.get("name"),
            row.get("web"),
            row.get("login"),
            row.get("password"),
        ));
    })
}

pub(super) fn avira(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let url = row.get("website");
        let (user, second) = (row.get("username"), row.get("secondary_username"));
        let mut item = Draft::login(
            first(&[row.get("name"), &host(url)]),
            url,
            first(&[user, second]),
            row.get("password"),
        );
        if !blank(user) {
            item.notes = second.into();
        }
        import.add(item);
    })
}

pub(super) fn blackberry(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        if row.get("grouping") == "list" {
            return;
        }
        let mut item = if row.get("grouping") == "note" {
            Draft::new(row.get("name"))
        } else {
            Draft::login(
                row.get("name"),
                row.get("url"),
                row.get("username"),
                row.get("password"),
            )
        };
        item.favorite = row.get("fav") == "1";
        item.notes = row.get("extra").into();
        item.note_if_empty();
        import.add(item);
    })
}

pub(super) fn blur(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let label = match row.get("label") {
            "null" => "",
            label => label,
        };
        let url = row.get("domain");
        let (email, user) = (row.get("email"), row.get("username"));
        let mut item = Draft::login(
            first(&[label, &host(url)]),
            url,
            first(&[email, user]),
            row.get("password"),
        );
        if !blank(email) {
            item.notes = user.into();
        }
        import.add(item);
    })
}

pub(super) fn buttercup(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let mut item = Draft::login(
            row.get("title"),
            first(&[row.get("URL"), row.get("url"), row.get("Url")]),
            row.get("username"),
            row.get("password"),
        );
        item.folder = import.folder(row.get("!group_name"));
        item.notes = first(&[
            row.get("note"),
            row.get("Note"),
            row.get("notes"),
            row.get("Notes"),
        ])
        .into();
        for (name, value) in row.columns() {
            if ![
                "!group_id",
                "!group_name",
                "!type",
                "title",
                "username",
                "password",
                "url",
                "note",
                "notes",
                "id",
            ]
            .contains(&name.to_lowercase().as_str())
            {
                item.text(name, value);
            }
        }
        import.add(item);
    })
}

pub(super) fn chrome(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let url = row.get("url");
        // android://<certificate>@<package>/
        let package = url
            .strip_prefix("android://")
            .and_then(|rest| rest.split_once('@'))
            .map(|(_, rest)| rest.split('/').next().unwrap_or(rest));
        let mut item = Draft::login(
            first(&[row.get("name"), package.unwrap_or("")]),
            &package.map_or(url.to_owned(), |package| format!("androidapp://{package}")),
            row.get("username"),
            row.get("password"),
        );
        item.notes = row.get("note").into();
        import.add(item);
    })
}

pub(super) fn codebook(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let (user, email) = (row.get("Username"), row.get("Email"));
        let mut item = Draft::login(
            row.get("Entry"),
            row.get("Website"),
            first(&[user, email]),
            row.get("Password"),
        );
        item.folder = import.folder(row.get("Category"));
        item.favorite = row.get("Favorite") == "True";
        item.notes = row.get("Note").into();
        item.totp = row.get("TOTP").into();
        if !blank(user) {
            item.text("Email", email);
        }
        for name in ["Phone", "PIN", "Account", "Date"] {
            item.text(name, row.get(name));
        }
        item.note_if_empty();
        import.add(item);
    })
}

pub(super) fn dashlane(source: &Source) -> Result<Import> {
    let rows = rows(source.bytes)?;
    let has = |name: &str| {
        rows.first()
            .is_some_and(|header| header.iter().any(|column| column.as_str() == name))
    };
    // One person's details, spread over a row per detail.
    if has("type") && has("title") {
        let mut names = 0;
        let mut item = Draft::of(IDENTITY, "");
        records(&rows, |row, _| {
            personal_detail(&mut item, row, &mut names);
            Ok(())
        })?;
        if names == 1 {
            let mut import = Import::new();
            import.add(item);
            return Ok(import);
        }
    }
    records(&rows, |row, import| {
        let mut columns = row.columns().map(|(name, _)| name);
        let mut item = match (columns.next(), columns.next()) {
            (Some("username"), _) => {
                let mut item = Draft::login(
                    row.get("title"),
                    row.get("url"),
                    row.get("username"),
                    row.get("password"),
                );
                item.folder = import.folder(row.get("category"));
                item.notes = row.get("note").into();
                item.totp = first(&[row.get("otpUrl"), row.get("otpSecret")]).into();
                row.rest(
                    &mut item,
                    &[
                        "title",
                        "note",
                        "username",
                        "password",
                        "url",
                        "otpSecret",
                        "otpUrl",
                        "category",
                    ],
                );
                item
            }
            (Some("type"), Some("account_name")) => payment(row),
            (Some("type"), Some("number")) => identification(row),
            (Some("type"), Some("title")) => {
                let name = if row.get("type") == "name" {
                    ["title", "first_name", "middle_name", "last_name"]
                        .map(|name| row.get(name))
                        .into_iter()
                        .filter(|part| !blank(part))
                        .collect::<Vec<_>>()
                        .join(" ")
                } else {
                    row.get("item_name").to_owned()
                };
                let mut item = Draft::of(SECURE_NOTE, &name);
                row.rest(&mut item, &[]);
                item
            }
            (Some("title"), Some("note")) => {
                let mut item = Draft::of(SECURE_NOTE, row.get("title"));
                item.notes = row.get("note").into();
                row.rest(&mut item, &["title", "note"]);
                item
            }
            _ => Draft::new(""),
        };
        item.note_if_empty();
        import.add(item);
        Ok(())
    })
}

fn personal_detail(item: &mut Draft, row: &Record, names: &mut usize) {
    match row.get("type") {
        "name" => {
            *names += 1;
            let name = ["first_name", "middle_name", "last_name"].map(|name| row.get(name));
            item.set("title", row.get("title"));
            item.set("firstName", name[0]);
            item.set("middleName", name[1]);
            item.set("lastName", name[2]);
            item.set("username", row.get("login"));
            item.name = [row.get("title"), name[0], name[1], name[2]]
                .into_iter()
                .filter(|part| !blank(part))
                .collect::<Vec<_>>()
                .join(" ");
        }
        // An identity has one place for each; the others stay as fields.
        "email" => {
            if !item.fill("email", row.get("email")) {
                item.text("email", row.get("email"));
            }
        }
        "number" => {
            if !item.fill("phone", row.get("phone_number")) {
                item.text("phone_number", row.get("phone_number"));
            }
        }
        "address" => {
            let places = [
                ("address1", "address"),
                ("city", "city"),
                ("postalCode", "zip"),
                ("state", "state"),
                ("country", "country"),
            ];
            let first = places.iter().all(|(key, _)| item.detail(key).is_empty());
            for (key, column) in places {
                if first {
                    item.set(key, row.get(column));
                } else {
                    item.text(column, row.get(column));
                }
            }
        }
        _ => {}
    }
    row.rest(
        item,
        &[
            "type",
            "title",
            "first_name",
            "middle_name",
            "last_name",
            "login",
            "email",
            "phone_number",
            "address",
            "country",
            "state",
            "city",
            "zip",
            "item_name",
        ],
    );
}

fn payment(row: &Record) -> Draft {
    let account = row.get("account_name");
    let mut item = Draft::of(CARD, account);
    match row.get("type") {
        "credit_card" | "payment_card" => {
            item.name = first(&[row.get("name"), account]).into();
            item.set("cardholderName", account);
            item.card_number(row.get("cc_number"));
            item.set("code", row.get("code"));
            item.expiration(&format!(
                "{}/{}",
                row.get("expiration_month"),
                row.get("expiration_year")
            ));
            row.rest(
                &mut item,
                &[
                    "account_name",
                    "account_holder",
                    "cc_number",
                    "code",
                    "expiration_month",
                    "expiration_year",
                    "name",
                ],
            );
        }
        "bank" => {
            item.set("cardholderName", row.get("account_holder"));
            item.set("number", row.get("account_number"));
            row.rest(
                &mut item,
                &["account_name", "account_holder", "account_number"],
            );
        }
        _ => row.rest(&mut item, &[]),
    }
    item
}

fn identification(row: &Record) -> Draft {
    let (kind, name, number) = (row.get("type"), row.get("name"), row.get("number"));
    let mut item = Draft::of(IDENTITY, format!("{name} {kind}").trim());
    let mut mapped = vec!["name", "number"];
    if kind != "tax_number" {
        item.full_name(name);
    }
    match kind {
        "passport" => item.set("passportNumber", number),
        "social_security" => item.set("ssn", number),
        "license" => {
            item.set("licenseNumber", number);
            item.set("state", row.get("state"));
            mapped.push("state");
        }
        _ => item.set("licenseNumber", number),
    }
    row.rest(&mut item, &mapped);
    item
}

pub(super) fn delinea(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let login = !row.get("URL").is_empty();
        let mut item = Draft::of(
            if login { LOGIN } else { SECURE_NOTE },
            row.get("Secret Name"),
        );
        for (name, value) in row.columns() {
            match name {
                "Secret Name" => {}
                "Password" if login => item.password = value.into(),
                "URL" if login => item.uri(value),
                "Username" if login => item.username = value.into(),
                "Folder" => item.folder = import.folder(value),
                "Notes" => item.notes.push_str(value),
                name => item.field(name, value, if name == "Password" { HIDDEN } else { TEXT }),
            }
        }
        import.add(item);
    })
}

pub(super) fn encryptr(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let mut item = Draft::new(row.get("Label"));
        item.notes = [row.get("Notes"), row.get("Text")]
            .into_iter()
            .filter(|text| !blank(text))
            .collect::<Vec<_>>()
            .join("\n\n");
        match row.get("Entry Type") {
            "Password" => {
                item.username = row.get("Username").into();
                item.password = row.get("Password").into();
                item.uri(row.get("Site URL"));
            }
            "Credit Card" => {
                item.kind = CARD;
                item.set("cardholderName", row.get("Name on card"));
                item.card_number(row.get("Card Number"));
                item.set("code", row.get("CVV"));
                let expiry = row.get("Expiry");
                if !item.expiration(expiry) {
                    item.text("Expiry", expiry);
                }
            }
            _ => {}
        }
        item.note_if_empty();
        import.add(item);
    })
}

pub(super) fn enpass(source: &Source) -> Result<Import> {
    fn label(name: &str) -> String {
        name.strip_prefix('*').unwrap_or(name).trim().to_lowercase()
    }
    let mut header = true;
    unnamed(source, |row, import| {
        if row.len() < 2 || (std::mem::take(&mut header) && row[0].eq_ignore_ascii_case("title")) {
            return;
        }
        let mut item = Draft::new(row[0]);
        // A name, pairs of labels and values, then perhaps a note.
        let end = if row.len() % 2 == 0 {
            item.notes = or_empty(row[row.len() - 1]);
            row.len() - 1
        } else {
            row.len()
        };
        let pairs: Vec<_> = row[1..end]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| (pair[0], pair[1]))
            .collect();
        let has = |name: &str| pairs.iter().any(|(field, _)| label(field) == name);
        if ["cardholder", "number", "expiry date"].into_iter().all(has) {
            item.kind = CARD;
        } else if !["username", "password", "email", "e-mail", "url", "website"]
            .into_iter()
            .any(has)
        {
            item.kind = SECURE_NOTE;
        }
        for (field, value) in pairs {
            if blank(value) {
                continue;
            }
            let name = label(field);
            let placed = match (item.kind, name.as_str()) {
                (LOGIN, "url" | "website") => {
                    item.uri(value);
                    true
                }
                (LOGIN, "username" | "email" | "e-mail") if item.username.is_empty() => {
                    item.username = value.into();
                    true
                }
                (LOGIN, "password") if item.password.is_empty() => {
                    item.password = value.into();
                    true
                }
                (LOGIN, "totp" | "one-time code") if item.totp.is_empty() => {
                    item.totp = value.into();
                    true
                }
                (CARD, "cardholder") => item.fill("cardholderName", value),
                (CARD, "number") if item.detail("number").is_empty() => {
                    item.card_number(value);
                    true
                }
                (CARD, "cvc") => item.fill("code", value),
                (CARD, "expiry date") if item.detail("expYear").is_empty() => {
                    item.expiration(value)
                }
                (CARD, "type") => true,
                _ => false,
            };
            if !placed {
                match field.strip_prefix('*') {
                    Some(field) => item.field(field.trim(), value, HIDDEN),
                    None => item.text(field, value),
                }
            }
        }
        import.add(item);
    })
}

pub(super) fn firefox(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let url = first(&[row.get("url"), row.get("hostname")]);
        if url != "chrome://FirefoxAccounts" {
            import.add(Draft::login(
                &host(url),
                url,
                row.get("username"),
                row.get("password"),
            ));
        }
    })
}

/// Sections of notes, applications and websites, each with entries between `---` lines.
pub(super) fn kaspersky(source: &Source) -> Result<Import> {
    fn entries(text: &str) -> Vec<Vec<(&str, String)>> {
        if !text.contains("\n---\n") {
            return Vec::new();
        }
        let mut entries = Vec::new();
        for part in text.split("\n---\n").filter(|part| part.contains('\n')) {
            let mut entry: Vec<(&str, String)> = Vec::new();
            let mut lines = part.split('\n');
            while let Some(line) = lines.next() {
                let Some((key, value)) = line.split_once(':') else {
                    continue;
                };
                let mut value = value.strip_prefix(' ').unwrap_or(value).to_owned();
                // The last field takes every line that is left.
                if matches!(key, "Comment" | "Text") {
                    for line in lines.by_ref() {
                        value.push('\n');
                        value.push_str(line);
                    }
                }
                entry.push((key, value));
            }
            if !entry.is_empty() {
                entries.push(entry);
            }
        }
        entries
    }
    let text = Zeroizing::new(lines(source.text()?));
    let mut rest = text.as_str();
    // A header stands first or after an entry or an empty section; comments can hold the same words.
    let mut section = |header: &str| {
        let start = rest.match_indices(header).map(|(at, _)| at).find(|at| {
            let before = &rest[..*at];
            let end = before.trim_end_matches('\n');
            end.is_empty()
                || before.ends_with('\n')
                    && ["\n---", "Websites", "Applications"]
                        .iter()
                        .any(|mark| end.ends_with(mark))
        });
        let Some(start) = start else {
            return "";
        };
        let section = &rest[start + header.len()..];
        rest = &rest[..start];
        section
    };
    let notes = section("Notes\n\n");
    let applications = section("Applications\n\n");
    let websites = section("Websites\n\n");
    let mut import = Import::new();
    let get = |entry: &[(&str, String)], name: &str| {
        entry
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.clone())
            .unwrap_or_default()
    };
    for entry in entries(notes) {
        let mut item = Draft::of(SECURE_NOTE, &get(&entry, "Name"));
        item.notes = get(&entry, "Text");
        import.add(item);
    }
    for entry in entries(websites).into_iter().chain(entries(applications)) {
        let site = get(&entry, "Website name");
        let name = [
            if site.is_empty() {
                get(&entry, "Application")
            } else {
                site
            },
            get(&entry, "Login name"),
        ];
        let name: Vec<_> = name.iter().filter(|part| !blank(part)).cloned().collect();
        let mut item = Draft::login(
            &name.join(": "),
            &get(&entry, "Website URL"),
            &get(&entry, "Login"),
            &get(&entry, "Password"),
        );
        item.notes = get(&entry, "Comment");
        import.add(item);
    }
    Ok(import)
}

pub(super) fn keepassx(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        // A group without entries is a row too.
        if ["Title", "Username", "Password", "URL", "Notes", "TOTP"]
            .iter()
            .all(|name| blank(row.get(name)))
        {
            return;
        }
        let mut item = Draft::login(
            row.get("Title"),
            row.get("URL"),
            row.get("Username"),
            row.get("Password"),
        );
        let group = row.get("Group");
        item.folder = import.folder(group.strip_prefix("Root/").unwrap_or(group));
        item.notes = row.get("Notes").into();
        item.totp = row.get("TOTP").into();
        import.add(item);
    })
}

pub(super) fn keeper(source: &Source) -> Result<Import> {
    unnamed(source, |row, import| {
        if row.len() < 6 {
            return;
        }
        let mut item = Draft::login(row[1], row[4], row[2], row[3]);
        item.folder = import.folder(row[0]);
        item.notes = row[5].trim_end().into();
        for pair in row.get(7..).unwrap_or_default().as_chunks::<2>().0 {
            if pair[0] == "TFC:Keeper" {
                item.totp = pair[1].into();
            } else {
                item.text(pair[0], pair[1]);
            }
        }
        import.add(item);
    })
}

/// Also reads Passbolt, which exports the same columns.
pub(super) fn lastpass(source: &Source) -> Result<Import> {
    let text = source.text()?;
    let html;
    let text = if text.trim_start().starts_with('<') {
        html = html_text(text, "pre")?;
        html.as_str()
    } else {
        text
    };
    records(&rows(text.as_bytes())?, |row, import| {
        let folder = match row.get("grouping") {
            "(none)" => String::new(),
            grouping => import.folder(grouping),
        };
        if row.has("profilename") && row.has("profilelanguage") {
            let person = [
                "title",
                "firstname",
                "lastname",
                "address1",
                "phone",
                "username",
                "email",
            ]
            .iter()
            .any(|name| !blank(row.get(name)));
            let mut item = Draft::of(IDENTITY, row.get("profilename"));
            for (key, name) in [
                ("firstName", "firstname"),
                ("middleName", "middlename"),
                ("lastName", "lastname"),
                ("username", "username"),
                ("company", "company"),
                ("ssn", "ssn"),
                ("address1", "address1"),
                ("address2", "address2"),
                ("address3", "address3"),
                ("city", "city"),
                ("state", "state"),
                ("postalCode", "zip"),
                ("country", "country"),
                ("email", "email"),
                ("phone", "phone"),
            ] {
                item.set(key, row.get(name));
            }
            let title = row.get("title");
            let mut letters = title.chars();
            if let Some(letter) = letters.next() {
                item.set(
                    "title",
                    &format!("{}{}", letter.to_uppercase(), letters.as_str()),
                );
            }
            item.folder.clone_from(&folder);
            item.notes = row.get("notes").into();
            if !person || !blank(row.get("ccnum")) {
                let mut card = Draft::of(CARD, row.get("profilename"));
                card.folder = folder;
                card.set("cardholderName", row.get("ccname"));
                card.card_number(row.get("ccnum"));
                card.set("code", row.get("cccsc"));
                if let Some((year, month)) = row.get("ccexp").split_once('-') {
                    card.set("expYear", year);
                    card.set("expMonth", month.strip_prefix('0').unwrap_or(month));
                }
                if !person {
                    card.notes = row.get("notes").into();
                }
                import.add(card);
            }
            if person {
                import.add(item);
            }
            return Ok(());
        }
        let mut item = if row.get("url") == "http://sn" {
            secure_note(row)
        } else {
            let mut item = Draft::login(
                row.get("name"),
                row.get("url"),
                row.get("username"),
                row.get("password"),
            );
            item.notes = row.get("extra").into();
            item.totp = row.get("totp").into();
            item
        };
        item.favorite = row.get("fav") == "1";
        item.folder = folder;
        import.add(item);
        Ok(())
    })
}

/// LastPass keeps cards and addresses as notes with a line per field.
fn secure_note(row: &Record) -> Draft {
    let name = row.get("name");
    let extra = Zeroizing::new(lines(row.get("extra")));
    let kind = extra.lines().next().unwrap_or("");
    let map: &[(&str, &str)] = match kind {
        "NoteType:Credit Card" => &[
            ("Number", "number"),
            ("Name on Card", "cardholderName"),
            ("Security Code", "code"),
            ("Expiration Date", "expMonth"),
        ],
        "NoteType:Address" => &[
            ("Title", "title"),
            ("First Name", "firstName"),
            ("Last Name", "lastName"),
            ("Middle Name", "middleName"),
            ("Company", "company"),
            ("Address 1", "address1"),
            ("Address 2", "address2"),
            ("Address 3", "address3"),
            ("City / Town", "city"),
            ("State", "state"),
            ("Zip / Postal Code", "postalCode"),
            ("Country", "country"),
            ("Email Address", "email"),
            ("Username", "username"),
        ],
        _ => {
            let mut item = Draft::of(SECURE_NOTE, name);
            item.notes = extra.to_string();
            return item;
        }
    };
    let card = kind.ends_with("Card");
    let mut item = Draft::of(if card { CARD } else { IDENTITY }, name);
    let mut rest = extra.split('\n').skip(1);
    while let Some(line) = rest.next() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key == "Notes" {
            item.notes.push_str(value);
            for line in rest.by_ref() {
                item.notes.push('\n');
                item.notes.push_str(line);
            }
        } else if let Some((_, detail)) = map.iter().find(|(name, _)| *name == key) {
            item.set(detail, value);
        } else {
            item.text(key, value);
        }
    }
    if card {
        // "June,2020"
        let expiry = item.detail("expMonth").to_owned();
        let (month, year) = expiry.split_once(',').unwrap_or((&expiry, ""));
        let number = [
            "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
        ]
        .iter()
        .position(|name| month.trim().to_lowercase().starts_with(name))
        .map(|index| (index + 1).to_string());
        item.set("expMonth", &number.unwrap_or_default());
        item.set("expYear", year);
    }
    item
}

pub(super) fn logmeonce(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        if ["name", "url", "username", "password"]
            .iter()
            .all(|name| blank(row.get(name)))
        {
            return;
        }
        let mut item = Draft::login(
            row.get("name"),
            row.get("url"),
            row.get("username"),
            row.get("password"),
        );
        item.folder = import.folder(row.get("group"));
        import.add(item);
    })
}

pub(super) fn meldium(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let mut item = Draft::login(
            row.get("DisplayName"),
            row.get("Url"),
            row.get("UserName"),
            row.get("Password"),
        );
        item.notes = row.get("Notes").into();
        import.add(item);
    })
}

pub(super) fn msecure(source: &Source) -> Result<Import> {
    /// `Label|number|value`, of which only the value matters.
    fn value(cell: &str) -> &str {
        cell.splitn(3, '|').last().unwrap_or(cell)
    }
    /// The label of a cell in that form.
    fn label(cell: &str) -> Option<&str> {
        let mut parts = cell.splitn(3, '|');
        let label = parts.next()?;
        let number = parts.next()?;
        parts.next()?;
        number
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then_some(label)
    }
    let mut import = Import::new();
    for row in &rows_with(source.bytes, Some(b','), None)? {
        if row.len() < 3 {
            continue;
        }
        let cell = |index: usize| row.get(index).map_or("", |cell| cell.as_str());
        let name = row[0].split('|').next().unwrap_or("");
        let mut item = Draft::new(name);
        item.folder = match cell(2) {
            "Unassigned" => String::new(),
            folder => import.folder(folder),
        };
        match cell(1) {
            "Web Logins" | "Login" => {
                item.username = value(cell(5)).into();
                item.uri(value(cell(4)));
                item.password = value(cell(6)).into();
                item.notes = cell(3).replace("\\n", "\n");
            }
            "Credit Card" => {
                item.kind = CARD;
                item.card_number(value(cell(4)));
                if let Some((month, year)) = value(cell(5)).split_once('/') {
                    item.set("expMonth", month.trim());
                    item.set("expYear", year.trim());
                }
                for entry in row.iter().skip(2).filter(|entry| !blank(entry)) {
                    match label(entry) {
                        Some("Security Code") => item.set("code", value(entry)),
                        Some("Name on Card") => item.set("cardholderName", value(entry)),
                        Some(_) => {}
                        None => {
                            item.notes.push_str(entry);
                            item.notes.push('\n');
                        }
                    }
                }
                for index in [8, 10, 11] {
                    if let Some(label) = label(cell(index)) {
                        let line = format!("{label}: {}\n", value(cell(index)));
                        item.notes.push_str(&line);
                    }
                }
            }
            kind => {
                item.kind = SECURE_NOTE;
                if !blank(kind) {
                    item.name = format!("{kind}: {name}");
                }
                for entry in row.iter().skip(3).filter(|entry| !blank(entry)) {
                    item.notes.push_str(entry);
                    item.notes.push('\n');
                }
            }
        }
        import.add(item);
    }
    Ok(import)
}

pub(super) fn myki(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let mut item = Draft::new(row.get("nickname"));
        item.notes = row.get("additionalInfo").trim_end().into();
        let mapped: &[&str] = if row.has("url") {
            item.uri(row.get("url"));
            item.username = row.get("username").into();
            item.password = row.get("password").into();
            item.totp = row.get("twofaSecret").into();
            &["url", "username", "password", "twofaSecret"]
        } else if row.has("authToken") {
            item.totp = row.get("authToken").into();
            &["authToken"]
        } else if row.has("cardNumber") {
            item.kind = CARD;
            item.set("cardholderName", row.get("cardName"));
            item.card_number(row.get("cardNumber"));
            item.set("expMonth", row.get("exp_month"));
            item.set("expYear", row.get("exp_year"));
            item.set("code", row.get("cvv"));
            &["cardNumber", "cardName", "exp_month", "exp_year", "cvv"]
        } else if row.has("firstName") {
            item.kind = IDENTITY;
            for (key, name) in [
                ("title", "title"),
                ("firstName", "firstName"),
                ("middleName", "middleName"),
                ("lastName", "lastName"),
                ("phone", "number"),
                ("email", "email"),
                ("address1", "firstAddressLine"),
                ("address2", "secondAddressLine"),
                ("city", "city"),
                ("country", "country"),
                ("postalCode", "zipCode"),
            ] {
                item.set(key, row.get(name));
            }
            &[
                "title",
                "firstName",
                "middleName",
                "lastName",
                "email",
                "firstAddressLine",
                "secondAddressLine",
                "city",
                "country",
                "zipCode",
            ]
        } else if row.has("idType") {
            item.kind = IDENTITY;
            item.full_name(row.get("idName"));
            item.set("country", row.get("idCountry"));
            let key = match row.get("idType") {
                "Passport" => "passportNumber",
                "Social Security" => "ssn",
                _ => "licenseNumber",
            };
            item.set(key, row.get("idNumber"));
            &["idName", "idNumber", "idCountry"]
        } else if row.has("content") {
            item.kind = SECURE_NOTE;
            item.notes = row.get("content").trim_end().into();
            &["content"]
        } else {
            return;
        };
        let mapped = [mapped, &["nickname", "additionalInfo"]].concat();
        row.rest(&mut item, &mapped);
        import.add(item);
    })
}

pub(super) fn netwrix(source: &Source) -> Result<Import> {
    let mut rows = rows_with(source.bytes, Some(b';'), None)?;
    // Some exports quote each whole row once more.
    if rows
        .first()
        .is_some_and(|header| header.len() == 1 && header[0].contains(';'))
    {
        let text = Zeroizing::new(
            rows.iter()
                .map(|row| row.first().map_or("", |cell| cell.as_str()))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        rows = rows_with(text.as_bytes(), Some(b';'), None)?;
    }
    const URIS: [&str; 8] = [
        "Internetseite",
        "Internetadresse",
        "Webseite",
        "Webseite1",
        "Website",
        "Webmail",
        "Web page",
        "URL",
    ];
    records(&rows, |row, import| {
        let mut item = Draft::login(
            row.get("Beschreibung"),
            "",
            row.get("Benutzername"),
            row.get("Passwort"),
        );
        item.folder = import.folder(first(&[
            row.get("Organisationseinheit"),
            row.get("Organisational unit"),
        ]));
        item.notes = first(&[row.get("Informationen"), row.get("Kommentare")])
            .trim_end()
            .into();
        for name in URIS {
            item.uri(row.get(name));
        }
        item.totp = row.get("One-Time Passwort").into();
        let mapped = [
            &URIS[..],
            &[
                "Organisationseinheit",
                "Organisational unit",
                "Beschreibung",
                "Benutzername",
                "Passwort",
                "Informationen",
                "Kommentare",
                "One-Time Passwort",
            ],
        ]
        .concat();
        row.rest(&mut item, &mapped);
        import.add(item);
        Ok(())
    })
}

pub(super) fn nordpass(source: &Source) -> Result<Import> {
    records(&rows(source.bytes)?, |row, import| {
        let mut item = Draft::of(
            match row.get("type") {
                "password" => LOGIN,
                "credit_card" => CARD,
                "note" => SECURE_NOTE,
                "identity" => IDENTITY,
                _ => return Ok(()),
            },
            row.get("name"),
        );
        item.folder = import.folder(row.get("folder"));
        item.notes = row.get("note").into();
        if !blank(row.get("custom_fields")) {
            for field in list(&parse_json(row.get("custom_fields"))?.0) {
                let kind = if field["type"] == "hidden" {
                    HIDDEN
                } else {
                    TEXT
                };
                item.field(&string(&field["label"]), &string(&field["value"]), kind);
            }
        }
        match item.kind {
            LOGIN => {
                item.username = row.get("username").into();
                item.password = row.get("password").into();
                item.uri(row.get("url"));
                if !blank(row.get("additional_urls")) {
                    for uri in list(&parse_json(row.get("additional_urls"))?.0) {
                        item.uri(&string(uri));
                    }
                }
            }
            CARD => {
                item.set("cardholderName", row.get("cardholdername"));
                item.card_number(row.get("cardnumber"));
                item.set("code", row.get("cvc"));
                if !item.expiration(row.get("expirydate")) {
                    item.text("Expiration date", row.get("expirydate"));
                }
                item.field("PIN", row.get("pin"), HIDDEN);
                item.text("ZIP code", row.get("zipcode"));
            }
            IDENTITY => {
                item.full_name(row.get("full_name"));
                for (key, name) in [
                    ("address1", "address1"),
                    ("address2", "address2"),
                    ("city", "city"),
                    ("state", "state"),
                    ("postalCode", "zipcode"),
                    ("email", "email"),
                    ("phone", "phone_number"),
                ] {
                    item.set(key, row.get(name));
                }
                item.set("country", &row.get("country").to_uppercase());
            }
            _ => {}
        }
        import.add(item);
        Ok(())
    })
}

pub(super) fn padlock(source: &Source) -> Result<Import> {
    let rows = rows(source.bytes)?;
    let mut import = Import::new();
    let Some((header, rows)) = rows.split_first() else {
        return Ok(import);
    };
    for row in rows
        .iter()
        .filter(|row| row.len() >= 2 && row.len() == header.len())
    {
        let mut item = Draft::new(&row[0]);
        item.folder = import.folder(row[1].split(',').next().unwrap_or("").trim());
        let has_password = header
            .iter()
            .zip(row)
            .skip(2)
            .any(|(name, value)| name.trim().eq_ignore_ascii_case("password") && !blank(value));
        for (name, value) in header.iter().zip(row).skip(2) {
            let column = name.trim().to_lowercase();
            if blank(value) || column.is_empty() {
                continue;
            }
            if item.username.is_empty() && USERNAME_NAMES.contains(&column.as_str()) {
                item.username = value.to_string();
            } else if PASSWORD_NAMES.contains(&column.as_str()) {
                // Such as a PIN next to the password.
                if item.password.is_empty() && (column == "password" || !has_password) {
                    item.password = value.to_string();
                } else {
                    item.field(name, value, HIDDEN);
                }
            } else if URI_NAMES.contains(&column.as_str()) {
                item.uri(value);
            } else {
                item.text(name, value);
            }
        }
        import.add(item);
    }
    Ok(import)
}

pub(super) fn passkeep(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let get = |name: &str| first(&[row.get(name), row.get(&format!(" {name}"))]);
        let mut item = Draft::login(get("title"), get("site"), get("username"), get("password"));
        item.folder = import.folder(get("category"));
        item.notes = get("description").into();
        item.text("Password 2", get("password2"));
        import.add(item);
    })
}

pub(super) fn passpack(source: &Source) -> Result<Import> {
    /// The export nests JSON texts in JSON; an unreadable one is left out, as in Bitwarden.
    fn nested(text: &str, key: &str) -> Result<Vec<Json>> {
        if blank(text) {
            return Ok(Vec::new());
        }
        let outer = parse_json(text)?;
        Ok(list(&outer.0[key])
            .iter()
            .filter_map(|row| parse_json(row.as_str()?).ok())
            .collect())
    }
    records(&rows(source.bytes)?, |row, import| {
        let mut item = Draft::login(
            row.get("Entry Name"),
            row.get("URL"),
            row.get("User ID"),
            row.get("Password"),
        );
        let folder = nested(row.get("Tags"), "tags")?
            .iter()
            .map(|tag| string(&tag.0["tag"]))
            .find(|tag| !blank(tag))
            .unwrap_or_default();
        item.folder = import.folder(&folder);
        item.notes = [row.get("Notes"), row.get("Shared Notes")]
            .into_iter()
            .chain(row.extra())
            .filter(|text| !blank(text))
            .collect::<Vec<_>>()
            .join("\n\n");
        for field in nested(row.get("Extra Fields"), "extraFields")? {
            item.text(&string(&field.0["name"]), &string(&field.0["data"]));
        }
        import.add(item);
        Ok(())
    })
}

pub(super) fn passwordagent(source: &Source) -> Result<Import> {
    unnamed(source, |row, import| {
        if row.len() != 5 && row.len() < 9 {
            return;
        }
        let shift = usize::from(row.len() == 10 && row[0] == "0");
        let mut item = Draft::login(row[shift], "", row[1 + shift], row[2 + shift]);
        if row.len() == 5 {
            item.notes = row[4].into();
            item.uri(row[3]);
        } else {
            let folder = row[8 + shift];
            if folder != "(None)" {
                let folder = folder.replace('>', "/");
                item.folder = import.folder(&folder);
            }
            item.notes = row[if shift == 1 { 5 } else { 3 }].into();
            item.uri(row[4]);
        }
        item.note_if_empty();
        import.add(item);
    })
}

pub(super) fn passwordwallet(source: &Source) -> Result<Import> {
    unnamed(source, |row, import| {
        let cell = |index: usize| row.get(index).copied().unwrap_or("");
        let mut item = Draft::login(cell(0), cell(1), cell(2), cell(3));
        item.folder = import.folder(cell(5));
        item.notes = cell(4).replace('¬', "\n");
        import.add(item);
    })
}

pub(super) fn passwordxp(source: &Source) -> Result<Import> {
    let mut rows = rows(source.bytes)?;
    if let Some(header) = rows.first_mut() {
        for name in header {
            let english = match name.as_str() {
                "Titel" => "Title",
                "User name" | "Benutzername" | "Gebruikersnaam" => "Username",
                "Konto" => "Account",
                "Passwort" | "Wachtwoord" => "Password",
                "Geändert am" | "Gewijzigd" => "Modified",
                "Erstellt am" | "Gemaakt" => "Created",
                "Läuft ab am" | "Verloopt op" => "Expire on",
                "Beschreibung" | "Beschrijving" => "Description",
                "Geändert von" | "Gewijzigd door" => "Modified by",
                _ => continue,
            };
            **name = english.into();
        }
    }
    ensure!(
        rows.first()
            .is_some_and(|header| header.iter().any(|name| name.as_str() == "Title")),
        "The file has no Title column. Export it with English, German or Dutch column names"
    );
    let mut group = String::new();
    records(&rows, |row, import| {
        let title = row.get("Title");
        if title == ">>>" {
            return Ok(());
        }
        if let Some(name) = title
            .strip_prefix('[')
            .and_then(|title| title.strip_suffix(']'))
        {
            group = name.into();
            return Ok(());
        }
        let mut item = Draft::login(
            title,
            row.get("URL"),
            row.get("Username"),
            row.get("Password"),
        );
        item.folder = import.folder(&group);
        item.notes = row.get("Description").into();
        row.rest(
            &mut item,
            &["Title", "Username", "URL", "Password", "Description"],
        );
        item.note_if_empty();
        import.add(item);
        Ok(())
    })
}

pub(super) fn remembear(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        if row.get("trash") == "true" {
            return;
        }
        let mut item = Draft::new(row.get("name"));
        item.notes = row.get("notes").into();
        match row.get("type") {
            "LoginItem" => {
                item.uri(row.get("website"));
                item.username = row.get("username").into();
                item.password = row.get("password").into();
            }
            "CreditCardItem" => {
                item.kind = CARD;
                item.set("cardholderName", row.get("cardholder"));
                item.card_number(row.get("number"));
                item.set("code", row.get("verification"));
                if let Ok(month @ 1..=12) = row.get("expiryMonth").trim().parse::<u8>() {
                    item.set("expMonth", &month.to_string());
                }
                if let Ok(year) = row.get("expiryYear").trim().parse::<u16>() {
                    item.set("expYear", &year.to_string());
                }
                item.text("PIN", row.get("pin"));
                item.text("Zip Code", row.get("zipCode"));
            }
            _ => {}
        }
        import.add(item);
    })
}

pub(super) fn roboform(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let mut item = Draft::login(
            row.get("Name"),
            first(&[row.get("Url"), row.get("URL")]),
            row.get("Login"),
            first(&[row.get("Pwd"), row.get("Password")]),
        );
        item.folder = import.folder(row.get("Folder"));
        item.notes = row.get("Note").into();
        if !blank(row.get("Rf_fields")) {
            for field in std::iter::once(row.get("Rf_fields")).chain(row.extra()) {
                let parts: Vec<_> = field.splitn(3, ':').collect();
                if parts.len() < 3 {
                    continue;
                }
                let checkbox = parts[2]
                    .strip_prefix("rck:")
                    .is_some_and(|rest| !rest.contains(':'));
                let value = parts[if checkbox { 1 } else { 2 }];
                item.text(
                    if parts[0] == "-no-name-" {
                        ""
                    } else {
                        parts[0]
                    },
                    value,
                );
            }
        } else if !blank(row.get("RfFieldsV2")) {
            let (mut users, mut passwords) = (0, 0);
            for field in std::iter::once(row.get("RfFieldsV2")).chain(row.extra()) {
                let parts: Vec<_> = field.splitn(5, ',').collect();
                if parts.len() < 5 {
                    continue;
                }
                let value = parts[4];
                let kind = if parts[3] == "pwd" { HIDDEN } else { TEXT };
                match parts[0] {
                    "TOTP KEY$" => item.totp = value.into(),
                    "User ID$" if value == item.username => {}
                    "Password$" if value == item.password => {}
                    "User ID$" => {
                        users += 1;
                        item.field(&format!("Alternate User ID {users}"), value, kind);
                    }
                    "Password$" => {
                        passwords += 1;
                        item.field(&format!("Alternate Password {passwords}"), value, kind);
                    }
                    "-no-name-" => item.field("", value, kind),
                    name => item.field(name, value, kind),
                }
            }
        }
        item.note_if_empty();
        import.add(item);
    })
}

pub(super) fn safari(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let mut item = Draft::login(
            row.get("Title"),
            first(&[row.get("Url"), row.get("URL")]),
            row.get("Username"),
            row.get("Password"),
        );
        item.totp = row.get("OTPAuth").into();
        item.notes = row.get("Notes").into();
        import.add(item);
    })
}

pub(super) fn saferpass(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let url = row.get("url");
        let mut item = Draft::login(&host(url), url, row.get("username"), row.get("password"));
        item.notes = row.get("notes").into();
        import.add(item);
    })
}

pub(super) fn securesafe(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let url = row
            .columns()
            .find(|(name, _)| name.to_lowercase().contains("url"))
            .map_or("", |(_, value)| value);
        let mut item = Draft::login(
            row.get("Title"),
            url,
            row.get("Username"),
            row.get("Password"),
        );
        item.notes = row.get("Comment").into();
        import.add(item);
    })
}

pub(super) fn splashid(source: &Source) -> Result<Import> {
    unnamed(source, |row, import| {
        if row.len() < 3 {
            return;
        }
        let mut item = Draft::new(row[1]);
        item.folder = import.folder(row[row.len() - 1]);
        item.notes = or_empty(row[row.len() - 2]);
        let start = if matches!(row[0], "Web Logins" | "Servers" | "Email Accounts") {
            let cell = |index: usize| row.get(index).copied().unwrap_or("");
            item.username = cell(2).into();
            item.password = cell(3).into();
            item.uri(cell(4));
            5
        } else {
            2
        };
        for value in row.get(start..row.len() - 3).unwrap_or_default() {
            if !blank(value) {
                item.notes.push_str(value);
                item.notes.push('\n');
            }
        }
        item.note_if_empty();
        import.add(item);
    })
}

pub(super) fn truekey(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let kind = row.get("kind");
        let mut item = if kind == "login" {
            let mut item = Draft::login(
                row.get("name"),
                row.get("url"),
                row.get("login"),
                row.get("password"),
            );
            item.notes = row.get("memo").into();
            item
        } else {
            let mut item = Draft::of(SECURE_NOTE, row.get("title"));
            item.notes = row.get("note").into();
            item
        };
        item.favorite = row.get("favorite").eq_ignore_ascii_case("true");
        if kind == "cc" {
            item.kind = CARD;
            item.set("cardholderName", row.get("cardholder"));
            item.card_number(row.get("number"));
            if let Some((month, year)) = month_year(row.get("expiryDate")) {
                item.set("expMonth", &month);
                item.set("expYear", &year);
            } else {
                item.text("Expiration date", row.get("expiryDate"));
            }
        } else if kind != "login" {
            let document = row.get("document_content");
            if !blank(document) {
                item.notes = document.into();
            }
            for (name, value) in row.columns() {
                if ![
                    "kind",
                    "autologin",
                    "favorite",
                    "hexcolor",
                    "protectedwithpassword",
                    "subdomainonly",
                    "type",
                    "tk_export_version",
                    "note",
                    "title",
                    "document_content",
                ]
                .contains(&name.to_lowercase().as_str())
                {
                    item.text(name, value);
                }
            }
        }
        import.add(item);
    })
}

pub(super) fn upm(source: &Source) -> Result<Import> {
    unnamed(source, |row, import| {
        if let [name, user, password, url, notes] = row {
            let mut item = Draft::login(name, url, user, password);
            item.notes = or_empty(notes);
            import.add(item);
        }
    })
}

pub(super) fn yoti(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        import.add(Draft::login(
            row.get("Name"),
            row.get("URL"),
            row.get("User name"),
            row.get("Password"),
        ));
    })
}

pub(super) fn zohovault(source: &Source) -> Result<Import> {
    named(source, |row, import| {
        let name = first(&[row.get("Password Name"), row.get("Secret Name")]);
        if name.is_empty()
            && ["SecretData", "CustomData", "Notes", "TOTP", "login_totp"]
                .iter()
                .all(|name| blank(row.get(name)))
        {
            return;
        }
        let mut item = Draft::login(
            name,
            first(&[row.get("Password URL"), row.get("Secret URL")]),
            "",
            "",
        );
        item.folder = import.folder(row.get("Folder Name"));
        item.favorite = row.get("Favorite") == "1";
        item.notes = row.get("Notes").into();
        item.totp = first(&[row.get("TOTP"), row.get("login_totp")]).into();
        for line in row
            .get("SecretData")
            .lines()
            .chain(row.get("CustomData").lines())
        {
            let Some((field, value)) = line.split_once(':') else {
                continue;
            };
            if blank(field) || blank(value) || field == "SecretType" {
                continue;
            }
            let lower = field.to_lowercase();
            if item.username.is_empty() && USERNAME_NAMES.contains(&lower.as_str()) {
                item.username = value.into();
            } else if item.password.is_empty() && PASSWORD_NAMES.contains(&lower.as_str()) {
                item.password = value.into();
            } else {
                item.text(field, value);
            }
        }
        item.note_if_empty();
        import.add(item);
    })
}
