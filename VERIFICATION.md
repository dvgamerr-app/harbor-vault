# Ownership transfer and Collections — native checkpoint, 2026-12-08

## Desktop parity follow-up — 2026-12-23

"Live" ในตารางนี้หมายถึง Vaultwarden 1.38.0 แบบ local ที่ใช้แล้วทิ้ง ไม่ใช่
Bitwarden cloud. GPUI ตรวจด้วย isolated harness ที่เรียก handler โดยตรง ไม่มีการคลิกจริง.
egui reference ไม่ได้ features ชุดนี้.

| ขอบเขต | ผลและข้อจำกัด |
|---|---|
| Sign-in / register | client version 2026.12.0; registration รับ token แบบ plain text; แก้การอ่าน Premium; V1 และ V2 account ผ่าน live สำหรับ main vault operations |
| Shared unlock | persisted Lock ที่ค้าง (held) ถูก relock หลัง restart/rebind แล้ว แทนข้อจำกัดในบันทึกก่อนหน้า |
| SSH (`src/ssh_keys.rs`) | RSA/ECDSA keys และ import แบบมี passphrase; agent forwarding และตัวเลือกการถาม (ทุกครั้ง/ไม่ถาม/จำจนล็อก) มีแล้วแต่ยังไม่ได้ลองกับ ssh -A จริง; legacy PEM ไม่รองรับ |
| Session timeout (`src/session_timeout.rs`, `src/system_events.rs`) | Never, on restart, idle, sleep, lock, action Lock/Log out และ organization policy รวมบัญชี server; ไม่ได้สั่ง sleep/lock จริง; maximum-timeout policy ตรวจด้วยการ inject ผ่าน proxy เท่านั้น |
| Two-step | WebAuthn (`src/webauthn_login.rs`) ใน password, SSO และ device login ตรวจด้วย software key เท่านั้น ไม่มี key จริงหรือ Windows dialog; Duo (`src/duo.rs`) ตรวจเฉพาะการรับลิงก์ `bitwarden://` กลับ ไม่เคยลองกับ Duo จริง และใช้ไม่ได้ขณะแอป Bitwarden จาก Store ถือลิงก์นี้อยู่; login ด้วย passkey (`src/sso/passkey.rs`) ยังไม่เคยลองกับ server หรือ passkey จริง |
| TLS / device login | ใช้ OS trust roots ร่วมกับ bundled roots; Login with device ผ่าน end to end |
| หน้าบัญชี (`src/server/account.rs`, `src/password_change.rs`, 2026-12-29) | ผ่าน live ทั้ง core และหน้าต่างแอปจริง: เปลี่ยน master password (PBKDF2; Argon2id เฉพาะ core), อุปกรณ์, fingerprint, ลบบัญชี; web vault 2026.11.5 ล็อกอินด้วยรหัสที่แอปเปลี่ยนให้ได้และ fingerprint ตรงกัน; เจ้าขององค์กรถูกปฏิเสธการลบ; ยังไม่ตรวจการลบบัญชีที่ใช้รหัสจากอีเมล |
| Generator | email forwarders 6 services (`src/forwarders.rs`) กับ mock server เท่านั้น; organization generator policy |
| Push (`src/notifications.rs`) | ผ่าน live; offline write queue ไม่มีในต้นแบบ จึงไม่นับเป็นงานค้าง |
| Transfer | import เข้าบัญชี server (`src/server/import.rs`), ZIP พร้อม attachments, account-restricted export; ยังไม่ตรวจกับ official clients |
| Import ตรงจากบัญชี (`src/program_import/online/`, 2026-12-29) | 1Password: ลงชื่อเข้าใช้และดาวน์โหลดกับ server จำลองที่ใช้ข้อมูลตัวอย่างของ Bitwarden, ค่าเข้ารหัสตรงกับ test vectors; LastPass: blob ตัวอย่างสาธารณะ 100/100 รายการตรง; Keeper: fixture ของ Bitwarden 38 รายการ ข้าม 2 รายการไฟล์แนบเหมือนต้นแบบ; บริการจริงลองเฉพาะด้วยอีเมลที่แต่งขึ้น ถึงขั้นถามกุญแจ/อนุมัติอุปกรณ์ ไม่เคยลงชื่อเข้าใช้บัญชีจริง; 1Password SSO ไม่เคยรันครบทุกขั้น; LastPass SSO ใช้ลิงก์ `bitwarden://` จึงติดข้อจำกัดเดียวกับ Duo; การบันทึกลงคลังจากหน้าจอนี้ตรวจแค่ว่าเอกสารของ LastPass/Keeper ผ่าน parser |
| KeePass | รองรับ Twofish แล้ว; ไฟล์แนบไม่นำเข้าเหมือนต้นแบบ |
| รายงานวินิจฉัย (`src/diagnostics.rs`) | CSV จาก About; ตัดอีเมล ที่อยู่ server และชื่อในเครื่องหมายคำพูดออก |
| ขวาไปซ้าย | ต้นแบบ desktop ไม่ตั้งทิศทาง rtl จึงไม่มีงาน |
| macOS / Linux | โค้ดใหม่มี stub แต่ไม่เคย compile เพราะเครื่องตรวจไม่มี toolchain |
| Quick unlock (`src/pin_unlock.rs`, `src/biometric_unlock.rs`) | บัญชี server ที่บันทึกไว้เท่านั้น; PIN ผ่าน live; Windows Hello ไม่เคยแสดง prompt เพราะเครื่องตรวจรายงานว่าไม่มี; local vault ไม่รองรับ |
| Tray (`src/tray.rs`, `src/gpui_tray.rs`) | minimize/close/start to tray ปิดเป็นค่าเริ่มต้น; เปิดแอปซ้ำขณะมี tray จะแสดงหน้าต่างเดิม; harness แยกผ่าน 15 จุด แต่ใช้ stub ของหน้าหลัก; start at login (HKCU Run), checkbox ใน Settings, SSH approval ดึงหน้าต่างกลับ และ Explorer restart จริงยังไม่ได้รัน; ต้นแบบรวมเป็นตัวเลือกเดียว "Keep running in the background" |
| Installer (`installer/`) | ผ่าน 13 จุดในโฟลเดอร์และ registry key ทดสอบ: ติดตั้ง, อัปเกรด, ปฏิเสธขณะแอปเปิด, ถอนโดยคงไฟล์คลังและ registration ของแอปอื่น; exe ที่ติดตั้งรันแค่ `--help`; ไม่ลงนาม และยังไม่ได้ลองหน้าจอติดตั้งหรือเครื่องอื่น |
| Organizations | collections, permissions, policies, attachments, member removal ผ่าน live: V1 50 และ V2 52 checks; ไม่รวม export/max-timeout policies, ownership transfer, providers, custom roles, groups |
| Secure note / ประเภทรายการ | note แบบ Markdown เต็ม panel และ 5 ประเภท (AC-note-markdown, AC-item-types) ผ่านหน้าจอทดสอบกับทั้งคลัง local และบัญชี live |

นอก scope/เลื่อน (อ้างต้นแบบ bitwarden-clients `51b9d34dd2`): desktop app ไม่มี UI
ของ PAM/access request และไม่มี manual key rotation จึงไม่ทำ; มีเฉพาะ automatic
V1 → V2 upgrade หลัง flag `force-upgrade-v2-encryption` ที่ปิดเป็นค่าเริ่มต้น จึงเลื่อนไว้.
Item Share ยังถูกตัดออกตามคำสั่งผู้ใช้.

สคริปต์ `checks/*.js` และไฟล์ผล `checks/*.json` ที่เอกสารอ้างถึงไม่อยู่ใน repository นี้
ผลที่บันทึกไว้จึงรันซ้ำจาก repository ไม่ได้.

## App-wide UI audit — 2026-12-10

| Files | Old → new |
|---|---|
| `gpui_preview.rs`, `gpui_creation.rs` | Eight quick-create buttons → one primary Add for the selected item type plus a guarded type menu; scrolling Save/Cancel → pinned footer; Close/Escape preserves dirty drafts until Keep editing/Discard; repeated editor titles → one title with the item type |
| `gpui_preview.rs`, auth modules | Mouse-only region/mode links → native Buttons; connected server → compact host/change row; long authentication cards → tracked scroll with a visible scrollbar; password setup/change → inline busy indicator |
| `gpui_send.rs`, `gpui_send_form.rs` | Fixed toolbar and unbounded names → wrapping toolbar and bounded names with tooltips; action wall → Edit/Copy plus More; redundant read-only Cancel and unusable password controls removed; local/blocked/error empty states explain the next action |
| `gpui_preview.rs` | Duplicate dialog/underlay feedback → feedback in the active surface; duplicated Generator heading/history row → compact mode/result/actions/options; unavailable-feature lists removed from Settings |
| `gpui_vault_scope.rs`, `gpui_ownership.rs`, `design.rs` | Long organization labels/actions → bounded names or wrapping actions; missing loader/inbox/warning assets → bundled assets; shared input, dropdown, spacing and type tokens retained |
| `egui_reference.rs` | Save/Cancel scrolling with long forms → fixed actions below the form; undersized Copy → standard button target; About → short reference-edition description |

Source review covered every GPUI page and supporting UI module: credentials,
verification/recovery, Signup, SSO/device/key connector/initial password,
Vault/search/scopes/folders, all item types, custom/date/URI/SSH fields,
attachments, copy/action menus, batch/assignment/ownership and destructive/proof
dialogs, Send, Generator/history, transfer, Settings/capture and About. The
retained egui reference was reviewed separately; it does not gain native-only
features in this change.

Native layout evidence: 84 seeded cases at 1180×680 and 11 at 1400×900,
plus the built egui sample screenshot. Long auth forms were also scrolled to
their submit/back controls; long editors retain Save/Cancel at the viewport
bottom. Actual window-message callbacks passed for Keep editing, Escape's dirty
draft guard and Discard. Source/context guards for account, item, generation,
permissions and destructive confirmation remain in place. Some protected/server
variants were reviewed in source rather than exercised against a real account.

All seven final gates passed: changed UI format, strict all-target/all-feature
Clippy, all 29 existing tests, all-bin build, rustdoc, the patched dependency's
future lint and whitespace. Evidence: `target/ui-audit-gates/result.json`,
`target/ui-audit-matrix.json`, `target/ui-audit-images`.
The isolated fixture blocks remote jobs, browser registration, SSH/IPC and system
clipboard IO. Physical keyboard/screen-reader certification, real OS pickers and
live server transactions were not performed; the attempted synthetic Tab/Space
capture is not counted as a keyboard pass. No new committed tests or dependencies
were added for this audit.

## Item details and account UX — 2026-12-10

| File | Old → new |
|---|---|
| `src/gpui_item_details.rs`, `src/gpui_preview.rs` | Separate value/action cards and bottom action wall → grouped credential rows, inline Show/Copy, compact TOTP, direct URI launch, pinned Edit/Favorite/More/Close and one drawer feedback location |
| `src/gpui_accounts.rs`, `src/design.rs` | Separate identity/Lock/Switch/Sign out stack → bounded account trigger with direct account entries, standalone Lock and confirmed Sign out in the menu; long identities truncate with full tooltip |
| `src/gpui_attachment_upload.rs`, `src/gpui_attachments.rs` | Choose then Upload plus idle Cancel → Upload file starts a validated selection and immediately submits once; failed files remain available for Retry/Change/Cancel; blocked accounts show the reason without an empty form |
| `src/gpui_preview.rs`, `src/gpui_ownership.rs` | Superseded single-item archive/delete UI state removed; the existing row-menu handlers provide lifecycle confirmation and current-account/permission checks |
| `Cargo.toml`, `vendor/proc-macro-error2-2.0.1` | Registry dependency → project-local compatibility patch; the only upstream source change is `pub extern crate proc_macro`; original tests/licenses retained and global cache unchanged |

Owned native checks passed in two processes at 1180×780 and 1400×780. Seven
target guard cases, username copy, automatic upload dispatch exactly once,
retained file after the local rejection worker, Cancel and stale-item picker
results passed. The auto-submit probe uses an explicit fixture permission hook;
it does not certify a real server upload. Eight rendered-button callbacks were
exercised through window messages: Show/Hide, password/TOTP/username Copy, Edit,
Close and the account menu. Long account text and single Copy feedback were
visually rechecked after correction. No real account, network, registry, SSH/IPC
endpoint or system clipboard was used. Physical keyboard/a11y and live-server
acceptance were not performed.

Evidence: `target/ux-runtime/result-details-1180.json`,
`target/ux-runtime/result-accounts-1400.json`, `target/ux-details-1180.png`,
`target/ux-copy-feedback-1180.png`, `target/ux-menu-click-1180.png` and
`target/ux-accounts-1400.png`. Temporary example source was removed.

All seven final gates pass: changed-file format, strict all-target/all-feature
Clippy, 29 existing tests, all-bin/all-feature build, rustdoc, the original
`pub_use_of_private_extern_crate` lint denied on the patched crate, and diff
whitespace. Logs: `target/ux-gates/result.json`. Both native executable names
were rebuilt, including `target/debug/harbor-vault.exe`; E0365 and the prior
future-incompatibility summary are absent from current build/Clippy output.

The initial extra lint command, `cargo rustc -p proc-macro-error2`, hit Cargo's
resolver panic: `did not find features ... NormalOrDev ... activated_features`.
Full output is retained in `target/ux-gates/future-lint-cargo-package-panic.log`.
Direct `--manifest-path` compilation passed with the lint denied; offline
resolution first lacked upstream `trybuild` metadata, so the successful check
used normal registry resolution. No test or application gate was weakened.

## Shared form styles — 2026-12-10

Shared logical-pixel spacing and typography now reach all 20 native UI modules
and the egui reference. Source assertions confirm one Input constructor and one
Select constructor behind the shared helpers, no remaining native text-size/gap
shorthands, and no browser-registration status in the global messages area.
Browser status is confined to App preferences, including pending/error states.

Passed: changed-UI-file rustfmt check, strict all-target/all-feature Clippy,
all 29 existing tests, all-bin/all-feature build, rustdoc and git diff --check.
An isolated GPUI gallery built from the production helper bodies was rendered
and visually inspected: text, masked, disabled, search, select and auto-growing
multiline controls. Image: target/ui-polish-native.png. The temporary example
source was removed; shipping binaries are target/debug/harbor-vault.exe and
target/debug/harbor-vault-gpui.exe. No live account or vault was opened.
Full-page screenshots for every route and physical keyboard/a11y acceptance
were not performed. The existing proc-macro-error2 future-compatibility warning
remains.

Current desktop checkpoint, 2026-12-09

Current source follow-up: both newly added preference restore callers (Add account
and server selection) now report load errors rather than using .ok(). Existing
region/self-hosted restore behavior is preserved. The shared environment selector
uses focusable GPUI Buttons, with the original click handler and disabled guard,
instead of mouse-only divs. This reaches Login, Signup and Password hint.
cargo check --all-targets --all-features --locked --offline passed after the changes:
target/login-region-check.log. No executable rebuild, vault access, runtime or
physical keyboard/pixel acceptance was performed for this source follow-up.

Resumed main build, 18:50: file replacement access succeeded after the user's
game update. cargo build --bin harbor-vault --locked --offline exited 0 (1m14s).
Main binary: target/debug/harbor-vault.exe, timestamp 18:50:37, 105939456 bytes.
This includes the Item Share withdrawal and sign-in preference error handling.
Log: target/resumed-main-build.log. The old 12:05 build/file-lock limitation below
is historical. No normal app launch, live login or monitor acceptance is claimed.

Latest user instruction: continue coding without executable builds; use cargo check.
Sign-in preferences: missing file remains distinct from IO/JSON/size/pending errors.
GPUI displays restore/save notices; save refuses corrupt or existing pending data,
creates the pending file exclusively, flushes it, then replaces the valid old file.
The JSON schema and non-secret fields are unchanged. Existing unrelated changes
to sign-in preferences remain in place. cargo check --all-targets --all-features
--locked --offline passed (target/login-prefs-check.log); upstream proc-macro-error2
future-incompatibility warning remains. No new test cases or executable build;
runtime persistence failure cases are not claimed as verified.

Focused monitor close/reopen check, 2026-12-09: two owned GPUI processes passed.
The first native window moved to DISPLAY2 at x=2589, y=-100, w=1196, h=868,
then closed through WM_CLOSE and the application's existing accepted-close hook.
The settings and the second process's native GetWindowRect/monitor matched exactly.
Both processes exited 0. window_state.rs and window_placement.rs were byte-identical
to shipping sources; the diagnostic snapshot disables browser registration, agents,
shared unlock and OS clipboard and uses synthetic vault/isolated app-data paths.
Evidence: target/send-ui-check-20261209/placement-owned-1796800212117/result.json.
The user's settings remained DISPLAY1 (1112,349,1196,832). This rules out an
unconditional restore reset in this isolated flow, not the user's reported failure.
Shipping-executable/user-launch close/reopen acceptance remains open.

Post-withdrawal shipping check: target/debug/harbor-vault-gpui.exe --self-test
completed with exit 0. Encrypted persistence/wrong-password/tamper rejection,
server KDF/cipher vectors, passkey and in-process SSH checks pass on this binary.
Evidence: target/send-ui-check-20261209/current-gpui-self-test.log.
This is synthetic core verification; it does not prove GUI sign-in, live-server
acceptance or monitor close/reopen. OS pipe integration was not run.

Latest read-only window/build diagnosis, 2026-12-09: no harbor process is running.
The shared settings currently contain DISPLAY1 at x=1112, y=349, w=1196, h=832.
This does not establish what caused the change from the previously observed DISPLAY2.
Windows Restart Manager identifies UAGame.exe (PID 191368, parent GameLoader.exe
PID 190012) as holding target/debug/harbor-vault.exe. Neither process was stopped.
The main executable remains the 12:05:48 build; harbor-vault-gpui.exe is the newer
13:52:56 build. The lock explains the failed main-executable replacement, not the
monitor restore complaint. Close/reopen on monitor 2 remains unverified.

User scope correction, 2026-12-09: Item Share was unwanted and has been withdrawn.
The new UI, item-create API and configuration loader were removed. Item Send links,
edits and auth removal are denied; existing Item Sends can only be deleted in the UI.
The earlier 5 API/9 UI checks used synthetic accounts and loopback HTTPS only;
they are withdrawn-feature evidence, not current acceptance or real-vault sharing.

The user's cargo run produced target/debug/harbor-vault.exe at 12:05:48 and
opened process 194308 at 12:05:51. Read-only GetWindowRect/MonitorFromWindow/
GetMonitorInfoW inspection found DISPLAY2, x=2581, y=171, width=1196, height=868.
LOCALAPPDATA/Harbor Vault/harbor.window-settings matches that monitor and all four
coordinates. This supersedes historical notes below saying the executable is unknown.
It proves current placement persistence; user close/reopen acceptance remains open.
No window move, resize, close or normal app launch was performed by this check.

Current executable --self-test passed (OS pipe integration was not requested/run).
Existing tests passed: library 12, desktop integration 10, structured integration 7.
The combined cargo test command hit Windows error 32 because the main executable
was open; the two integration executables built by that attempt at 12:07:29–30
were run directly, and cargo test --lib passed separately. No tests were added.
Logs: target/send-ui-check-20261209/{self-test,tests-lib,tests-desktop,tests-structured}.log.
Clippy (all targets/features), cargo fmt --check and cargo doc --no-deps passed.
No second build of all shipping bins was attempted while the user's app was open.

Native Send UI passed 16 assertions through rendered Button callbacks and real
workers: Text/File creation, encrypted Text payload/password proof, account-scoped
link fragment, edit preserving password, confirmed auth removal/delete, dirty
Keep editing/Discard, and stale callbacks after discard/Lock. The private desktop
made 10 owned HTTPS requests including one encrypted file upload. Inputs, Selects
and file selection use typed hooks; clipboard uses an owned sink. Browser host,
SSH transport and shared unlock are disabled only in the diagnostic snapshot.
Evidence: target/send-ui-check-20261209/result.json; run: bun target/send-ui-check-20261209/verify.js.
No physical pointer/keyboard, native picker, real clipboard, live account, full
policy/error matrix, locale sorting or full visual/accessibility pass is claimed.
Historical checks/ references below are checkpoint records; that directory is absent.

Send backend — implemented checkpoint, 2026-12-09

Session/Desktop expose typed send_policy_options for an unlocked server account.
Legacy Disable Send/Send Options and Send Controls use source organization scope,
the SDK's final per-organization decision, type union, independent Item Share checks,
and first auth/domain/deletion policy in source order. Invalid facts return a Sync
error rather than granting defaults; membership removal invalidates Send facts.

Encrypted cache marker 13 retains these facts. Owned marker-10 snapshots still open
without rewriting, require Sync for Send permissions, and gain marker 13 on Sync.
No account KDF, crypto format, dependency or existing vault-data migration changed.
Evidence: checks/send-policy-result.json; audit: bun checks/send-policy-verify.js.
555 native/SDK/source policy cases, 5 invalid-input cases, 8 cache checks;
At the policy checkpoint: 131 Rust sources, six gates and 29 existing tests verified.

Send crypto/model core เพิ่มแล้ว: Text/File/Item, 16-byte key, SDK derivation,
account-wrapped key, password proof, preserved-auth edits และ sealed Item metadata.
ตรวจ native ↔ SDK 78 cases, invalid 84, file decrypt 12, password proof 26,
preserve auth 78; Item codec 8 ชนิดไม่ใช่สิทธิ์แชร์ทั้ง 8 ชนิด.
Audit: bun checks/send-crypto-verify.js; หลักฐาน checks/send-crypto-result.json.
Crypto checkpoint เดิม: 133 Rust sources, six gates/29 tests; dependency/cache marker ไม่เปลี่ยนในขั้นนั้น.
Decoder คืน error สำหรับ record เสีย/UUID/count ผิด แทน SDK default/fallback หรือ integer casts.

Send inventory เชื่อม Sync → encrypted cache → Session/Desktop read APIs แล้ว.
เก็บ raw ciphertext/unknown fields พร้อม account UUID; ถอดรหัสเฉพาะตอนอ่าน.
Array ว่างแทนของเดิม; UUID ซ้ำใช้ค่าท้าย/ตำแหน่งแรก; normalize UUID case aliases.
ถ้า Sends หาย/null เก็บ ciphertext เดิมแต่ปิด read จนได้ complete Sync.
Record เสีย/ID ผิดยังเป็น failure row แทน SDK drop/default; ไม่ซ่อนแถวปกติ.
Cache marker 14 เป็น optional addition; marker 13 เดิมเปิดโดยไม่ rewrite และต้อง Sync.
ตรวจ owned V1/V2: healthy 80, unavailable 40, source 2, Sync 14, cache 20,
Desktop 36 และ identity/precedence 14; inventory checkpoint เดิมมี 135 Rust sources/gates 6/6/tests 29.
รวม actual Session persist/unlock, Desktop Lock/local guard และ Item content 8 ชนิด.
Audit: bun checks/send-inventory-verify.js; หลักฐาน checks/send-inventory-result.json.

Send mutation controller เชื่อม Desktop/Session → HTTPS → read-back/cache แล้ว.
รองรับ Text create, Edit Text/File/Item, confirmed Delete และ remove auth.
Edit ใช้ key เดิม; Preserve ใช้ auth จาก current record และไม่ส่ง password/emails.
ตรวจ source name/count/auth/domain/email UTF-16 <2500, policy/Premium ส่วนตัวหรือองค์กร.
เปลี่ยน type หรือ file ID ไม่ได้; File ไม่มีชื่อถูกปฏิเสธ; Item edit ต้อง email auth.
HTTP accepted แล้วอ่านกลับผิด/เสีย หรือ cache save fail คืน accepted + notice ไม่ใช่ retry create.
HTTP refused/transport ambiguous เก็บ ciphertext เดิมและปิด read/write inventory จน Sync.
Delete รายการเสียได้หลัง confirm; Cancel/Lock/local และ reuse committed control ไม่ส่งซ้ำ.
ตรวจ 122 owned scenarios, HTTPS 114 requests/66 mutations, SDK 34, password proof 2,
source validators 69, guards 76, accepted 42, post-acceptance notices 16, cache 8.
Mutation checkpoint เดิม: 136 Rust sources/gates 6/6/tests 29; schema marker 14/dependencies ไม่เปลี่ยนในขั้นนั้น.
Audit: bun checks/send-mutation-verify.js; หลักฐาน checks/send-mutation-result.json.

Send failed-delete retry เชื่อมแล้ว: เก็บ confirmed attempted DELETE failures
ใน encrypted account inventory; UUID canonical/unique และคงคิวผ่าน empty/missing Sync.
Full Sync สำเร็จแล้ว retry; success/404 ลบแถวและคิว, failure อื่นคงคิวและรายงานโดยไม่ fail Sync.
Cancel/no-confirm หรือ committed control ที่ไม่ได้เริ่ม HTTP ใหม่ไม่สร้างคิว.
Cache marker 15 เพิ่ม optional queue; marker 14 เดิมเปิดโดยไม่ rewrite.
Offline unlock ไม่ส่ง HTTP; แยกบัญชีและตรวจ queue metadata ก่อนใช้.
ถ้าบันทึกคิวไม่ได้ คืน original request error พร้อม cache error ไม่อ้างว่า durable.
ถ้าลบสำเร็จแต่บันทึกผลไม่ได้ รายงาน warning; restart ยัง retry 404 ได้ปลอดภัย.
ตรวจ 27 scenarios/33 separate processes, HTTPS 26/DELETE 14, validation 6,
รวม 6 reported failure warnings; mutation regression 122/HTTPS writes 66/SDK 34/source 69 ผ่าน.
Retry checkpoint เดิม: 136 Rust sources/gates 6/6/tests 29; dependencies/vault format ไม่เปลี่ยนในขั้นนั้น.
Audit: bun checks/send-delete-retry-verify.js; หลักฐาน checks/send-delete-retry-result.json.

File Send create/upload เชื่อม Desktop/Session แล้ว: policy/Premium ส่วนตัวหรือองค์กร,
cap 500 MiB, fileLength จาก ciphertext จริง, Direct multipart หรือ signed Azure PUT.
Azure ไม่มี bearer token, URL ต้อง HTTPS ไม่มี credentials/fragment, ไม่ follow redirect,
และ renew URL ได้หนึ่งครั้งตาม SDK. ส่ง encrypted filename และใช้ key เดียวกับ file bytes.
ตรวจ UUID/key ว่าเป็น slot ใหม่ก่อนเลือก rollback target; ไม่ลบ existing/unverified UUID.
ยกเลิกก่อน POST ไม่ส่งงาน; ระหว่าง slot/upload รอ upload จบแล้ว rollback ตาม source.
หลัง commit ไม่รับ cancel ซ้ำ. Rollback ล้มเหลวเก็บในคิว; cache error ต้องรายงานแยก.
HTTP accepted แล้ว response/read-back/cache เสียคืน accepted notice แทน duplicate create.
ตรวจ 93 scenarios, HTTPS 199/162 mutations, SDK metadata 43/file decrypt 49,
cancel/Lock 8, guards 22, cleanup 33, accepted notices 15 และ size boundaries 3.
Mutation regression 122/SDK 34 และ deletion retry 27/33 processes ผ่าน.
137 Rust sources, gates 6/6/tests เดิม 29; cache schema 14/15 และ dependencies ไม่เปลี่ยน.
Audit: bun checks/send-file-upload-verify.js; หลักฐาน checks/send-file-upload-result.json.
SDK single-blob Azure PUT คงตาม source; ยังไม่รับรอง provider >256 MiB/block staging
หรือไฟล์จริง 500 MiB. ยังไม่มี recipient/download/native Send/Share UI/live acceptance.

Send recipient/file download and native
Send/Share surfaces, Share feature-flag/Premium authority, billing,
VFO1/access request, partial-edit/performance and physical/pixels/a11y/live/full
parity remain open. User monitor executable identification is still pending.


Legacy Fix จาก Attachments modal ตรวจแล้ว: 9 private-desktop processes,
9 menu/16 Button callbacks, 77 SDK decrypt checks และ 19 HTTPS mutations.
ครอบคลุม success/proof/personal blob, slot/upload/Sync failure, corrupt legacy file,
Lock ก่อน commit และระหว่าง commit; เก็บไฟล์เดิมจน upload ไฟล์ใหม่สำเร็จ.
Audit: bun checks/row-modal-fix-verify.js; หลักฐาน checks/row-modal-fix-result.json.
Production source ไม่เปลี่ยน; source/executable ตรงกับ six gates/29 tests ที่ผ่านแล้ว.


Historical modal attachment transfer — verified checkpoint, 2026-12-09

Fixed gpui_row_menu.rs: while UploadAttachment owns the backend in its worker,
the independent attachment dialog now renders the existing upload form instead
of losing its progress and Cancel control. Committed Close/Cancel remain disabled;
Lock hides the session immediately and lets an already-sent request reconcile.
No endpoint, key format, permission, cache schema or dependency changed.

Before-fix private-desktop fixture reproduces the absent control. After:
14 native processes/14 menu/47 Button callbacks,
124 SDK decrypt checks/28 HTTPS mutations/526 frames.
Upload: normal, personal blob, password proof, slot/upload/Sync failures and busy Lock.
Download: exact bytes, picker Cancel/error, late close/Lock, authenticated corruption
rejection and preservation of an existing destination file. All eight item kinds
retain unrelated decrypted data. Six current gates/29 existing tests pass.
Audit: bun checks/row-modal-transfer-verify.js; evidence: checks/row-modal-transfer-result.json.
Picker responses are injected at the IO boundary; no real account or system clipboard.
Physical picker/Azure/live validation,
Share/Send, full billing flags, VFO1/access request, partial-edit/performance and
physical/pixels/a11y/full parity remain open. User monitor executable is still unknown.


Historical row More options core — verified checkpoint, 2026-12-09

Native More options now dispatches Favorite, Edit, Attachments, Clone, collection
assignment and lifecycle actions against the menu's item/account/generation.
Edit/Clone/Attachments resume after password confirmation without a Viewed event.
Attachments use an independent dialog target and source entitlement checks.
Row lifecycle and collection operations preserve unrelated checkbox selection.
Fresh password dialogs retain focus for Enter/Escape; stale menu commands are
rejected during Sync, after Lock and after account changes.

Evidence: checks/row-menu-result.json; audit: bun checks/row-menu-verify.js.
283 source cases; 20 owned native processes,
50 real PopupMenu callbacks/47 Button callbacks,
21 loopback HTTPS mutations, three proof continuations,
24 local cases across eight kinds; six gates/29 existing tests pass.
Source hashes (130), SDK hashes (80), ten source icons and fixture adapters audited.

Attachment picker จาก More options ตรวจเพิ่มแล้ว: 6 private-desktop processes,
6 menu/9 Button callbacks; เลือกไฟล์, Cancel, picker error และ late result หลังปิด dialog,
Lock หรือปิด dialog แล้วเปลี่ยนบัญชี ผ่านทั้งหมด; ขณะ dialog เปิดยังบล็อกการเปลี่ยนบัญชี.
หลักฐาน checks/row-picker-result.json; ตรวจด้วย bun checks/row-picker-verify.js.
ไม่เปลี่ยน production source; ยังไม่รับรอง physical picker หรือ upload/download transfer จาก modal.

Copy and quick-copy regressions use an isolated memory clipboard.
No real account, registry, system clipboard or OS URL handler was used.

Still open: conditional Share via link/Send; complete billing pricing/checkout flags;
VFO1/restricted-list/access request; upload/download transfer regressions for this modal;
personal partial-edit parity; large-vault latency; physical right-click/pixels/a11y/live
and full application parity. Monitor-reopen executable identification is pending.


Historical single-item assignment selection — implemented checkpoint, 2026-12-09

Assign to Collections from one item's details now retains unrelated checkbox
selection by reusing the dialog's typed Item origin. Successful Selection-origin
bulk assignment still clears its selection. Current scope/access reconciliation
still prunes unavailable items; a restricted/missing full-cipher write response
evicts the affected item without clearing the other selected items.
Cancel, wrong proof and write failure retain selection; retry follows the same
origin. No endpoint, encryption, permission, schema or dependency changed.

Evidence: checks/row-assignment-result.json; audit: bun checks/row-assignment-verify.js.
Source 7 cases; one before-fix process reproduces unrelated selection
loss (its single-item response also exercises target eviction). After: 8
private-desktop processes/21 captured real Button callbacks/8 loopback
HTTPS mutations/349 frames. All eight item types preserve decrypted data.
Production selection/collection callbacks are driven through typed fixture hooks;
this does not certify physical checkbox input. Six current gates/29 existing
tests pass; 126 source hashes, dependencies and 80 pinned SDK files verified.
Full row More options, VFO1/access request, Send and physical/pixels/a11y/live/full
application parity remain open. Monitor-reopen runtime identification remains open.


Historical Favorite metadata — implemented checkpoint, 2026-12-09

Favorite now follows the source's user-metadata permissions. Read-only ciphers use
PUT /ciphers/{id}/partial with only favorite and the existing folder; editable
ciphers use the existing full encrypted-item route and revision. Password-hidden
and item-password-protected records can change Favorite through the backend
without obtaining secret proof. The detail button has separate Favorite
availability and account/ID/generation/worker guards. Initial whole-item detail
proof still applies. Trash and premium Archive allow Favorite; expired-premium
Archive, invalid permission metadata and unknown reprompt refuse the operation.
Write failure leaves the snapshot unchanged. Post-write Sync failure reports that
the server was updated; an unconfirmed refreshed flag is also an error.

Evidence: checks/favorite-result.json; audit: bun checks/favorite-verify.js.
Original source: 269 executed cases. Native: 15 processes,
27 captured detail/navigation Button callbacks, 195 backend-direct
worker calls, 215 owned HTTPS writes and 641 frames. SDK comparisons
cover all eight types in 12 matrices, including read-only/proof/hidden,
blob/V2/XAES/personal, Trash and Archive. Decrypted item keys, fields, stored SSH
metadata, attachments and lifecycle survive; derived URI checksums are validated.
Local encrypted persistence/reopen/Trash/Lock/missing-item checks: 5 groups.
Six current gates and 29 existing tests pass; 126 current sources pinned.
The fixture uses isolated profiles, a private desktop, loopback TLS and memory
clipboard. No real account, system clipboard, browser/registry/SSH/shared-unlock
writes, physical input/pixels/a11y/live acceptance are certified. Row More options,
VFO1/access request, Send and full application parity remain open. The executable
used for the reported monitor-reopen failure is still awaiting runtime evidence.


Historical Row Launch — implemented checkpoint, 2026-12-09

Login rows now have the source's 40px Launch website icon. The controller resolves
the first currently launchable URI from the open backend without opening details,
requesting item-password proof, copying data or collecting Viewed. Regex URIs are
excluded; the original CipherUri protocol allowlist, case/string preservation and
bare-domain http prefix are retained. Launch stays available in Trash/Archive.
Account/generation/worker/modal guards reject stale callbacks; a completed Sync
uses the new URI. Copy controls still fit the 160/224px options column.
Bare-domain detection reuses the existing hostname/IP parser (only helper visibility
changed) with 11257 source-locked tldts 7.6.0 ICANN/private/wildcard/exception
rules. Its MIT notice remains in assets/licenses/tldts.txt. No dependency or vault
format changed. External-link SVG comes from the source material-icons assets.

Evidence: checks/row-launch-result.json; audit: bun checks/row-launch-verify.js.
Original projection comparison: 22736 cases. Native: 9 processes,
11 captured Button callbacks/8 captured outbound URIs/137 frames,
including Sync/stale callbacks, proof/viewPassword=false, Trash/Archive, unsupported
schemes/regex/empty and the existing Note Copy. Six current gates/29 tests pass.
No actual browser/protocol handler, physical input/pixels/a11y/live is certified.
The existing native legacy list still omits partialData records; original VFO1 can
include restricted records, so that list/access-request parity remains open.
More options and full application parity remain open. Earlier gates are historical;
this checkpoint pins 125 current source files.


Historical quick-copy preference and source icons — implemented checkpoint, 2026-12-09

Settings now has the source's "Show quick copy actions in vault" checkbox.
The preference is desktop-wide, defaults to combined Copy, survives restart across
executable folders, and remains set across Lock/account changes. A separate bounded
appearance-settings record preserves invalid/pending data and reports save failures
while retaining the committed mode. Existing account clipboard settings are unchanged.
Quick mode shows three Login icons (password hidden when viewPassword=false) and
two Card icons, including disabled empty/unauthorized fields. Other kinds retain
combined Copy. Both modes reuse the existing field/proof/event/clipboard controller.
The options column is 160/224 px and Copy/User/Key/Clock/Hashtag SVGs are copied from
the source material-icons assets. More options and launch actions remain separate work.

Evidence: checks/quick-copy-result.json; audit: bun checks/quick-copy-verify.js.
Five original service cases, five persistence groups and five asset loads pass.
Current native checks: 8 processes/169 Button callbacks/
168 copies/14 proofs/1539 frames, plus captured original Checkbox and
Popover callbacks. Quick mode covers six variants plus shared-preference restart;
combined mode covers all eight source kinds. Write failure/rollback/retry, empty/
restricted/Unicode, wrong proof/Escape, stale Sync/selection/Lock/account and event
failure/retry pass with memory clipboard. Six current gates/29 existing tests pass.
This checkpoint pins 124 current source files; earlier gates are historical.
No physical input/hit testing/system clipboard/pixels/a11y/live/full-parity claim.


Historical default row Copy — implemented checkpoint, 2026-12-09

Rows now copy directly when one field is available and show a field menu for
multiple fields; SSH always uses a menu and Secure note uses its direct button.
Trash/Archive hide Copy. Backend resolution rechecks current ID, lifecycle,
field permission and proof, preserves exact values, and generates entitled TOTP.
Public source fields bypass reprompt; protected fields resume a bound pending Copy
after verification, then clear the transient grant. Copy does not open details or
emit Viewed. Selection/worker/Lock/account changes invalidate retained callbacks.
Copy success survives an event-save failure with a visible error and retained queue.
The drawer's existing whole-item verification and detail-event gates stay separate.

Evidence: checks/row-copy-result.json; audit: bun checks/row-copy-verify.js.
Source: 243 cases/nine files. Native: 6 processes,
126 rendered Button callbacks/125 copies/14 proof continuations,
1167 frames; normal/proof/viewPassword=false/events-disabled/empty/Unicode,
wrong proof/Escape, stale selection/held Sync/Lock/account and event-save/retry pass.
Local backend: seven kinds/30 cases including five source-address shapes.
Six current root gates pass, with 29 existing tests. No permanent tests were added.
Earlier checkpoint gates apply to their historical sources; this checkpoint pins
the current 123 source files. Storage format, dependencies and window placement
are unchanged. Clipboard checks use memory and captured component callbacks.
Quick-copy preference, full options-column/icon design, More options, physical
input/hit testing/system clipboard/pixels/a11y/live and full parity remain open.


Historical Login username Copy — implemented checkpoint, 2026-12-09

Login details now show Copy username beside a nonempty username. The controller
copies current displayed Login metadata after item_access Allowed, independently
of viewPassword; existing whole-item reprompt remains unchanged. Empty usernames
hide the row/button, Unicode and surrounding whitespace are preserved, and copying
creates no client event. Current-item/type/Lock/worker guards reject stale callbacks.
The existing owned-clipboard expiry/minimize behavior is reused.
Owned original directive/listener cases: three. Rendered callbacks with a memory
clipboard: six processes/1116 frames/212 callbacks, including five username
copies and four TOTP-code copies without extra events. Restricted-password access,
empty/proof/Unicode, stale selection/Lock/account, held Sync worker and event-cache
failure/retry pass. All six current gates/29 existing tests pass. Only the username
row and its guarded controller changed; backend permissions/data/dependencies did not.
Evidence: checks/login-username-result.json; audit: bun checks/login-username-verify.js.
This is details Copy; table/context-menu username actions remain separate work.
System clipboard, physical hit testing/pixels/a11y/live and full parity remain unverified.


Rendered button callbacks — acceptance checkpoint, 2026-12-09

197 real rendered Button callback invocations pass across four private-desktop
processes/990 frames, including all 22 copy/reveal event kinds plus Viewed.
Normal and events-disabled matrices cover eight detail/editor item kinds; Show/Hide,
Copy values, existing/new/clone rules, disabled/proof guards, cache failure/HTTP retry
and four retained-callback invocations after Lock/account change pass. Clipboard
read/write uses process memory; the system clipboard was not read or written.
The harness copies gpui-component 0.5.1 into checks, preserves 210 of 211 files and
captures its actual callback plus original disabled guard. Production source (119
files), dependencies and executable remain unchanged; current six gates/29 tests
remain applicable. Audit: bun checks/vault-buttons-verify.js;
checks/vault-buttons-result.json. Physical pointer/hit testing, pixels/a11y/live and
large-vault latency remain unverified. The later username checkpoint above adds details Copy and TOTP-code callback
coverage; other source-parity work remains open.


Copy/reveal events — implementation and routing checkpoint, 2026-12-09

The native handlers now route 22 source copy/reveal event kinds through the encrypted
client-event queue. Sensitive events require current item proof/view permissions;
metadata Viewed keeps its existing behavior. Show logs after revealing, Hide does not.
New/clone editor reveal actions do not log. Card-number, username, TOTP-code and SSH
copies have no event; legacy Identity fields keep their original event-free behavior.
Event persistence errors report that the action completed without undoing Copy.
Payload 12 is retained; the previous Viewed-only enum rejects new action records.
Owned evidence: 80 executed original-method cases and five inspected callsites;
392 backend cases/24 new action cache modes/96 HTTPS. Native routing: three
processes/512 frames, eight existing/clone item kinds in normal and disabled
matrices, proof/Lock/account checks and two HTTPS failure/retry requests. All six
root gates/29 existing tests pass. Audit: bun checks/vault-action-events-verify.js;
checks/vault-action-events-result.json.
Native probes call production post-action routing and open real edit/new/clone forms;
The later rendered-button checkpoint above invokes those callbacks with a memory
clipboard; system clipboard IO remains unverified. Physical input,
pixels/a11y/live, large-vault persistence latency, remaining events/custom endpoint
UI and full application parity remain unverified.


Reprompt Escape — diagnosis checkpoint, 2026-12-09

Two dispatched Escape cancellations pass through guarded native row navigation;
Cancel clears the password and reopening keeps sensitive access restricted.
Navigation to another item is blocked while the confirmation is open. The earlier
failure was caused by the fixture calling select_item directly behind that modal,
replacing the focused input. The controlled invalid transition reproduces this
separately. No production fix was needed: all 118 source hashes and the shipping
executable are unchanged. One private-desktop process/85 frames/two prototype
item decrypts/two HTTPS requests pass; current six gates/29 tests remain applicable.
Evidence: checks/reprompt-escape-result.json; audit: bun checks/reprompt-escape-verify.js.
This verifies GPUI keystroke dispatch, not physical keyboard/pointer/pixels/a11y/live.


Cipher view events — checkpoint, 2026-12-09

Opening an existing organization item now queues event 1107 with its cipher and
organization UUIDs when authenticated useEvents is enabled. Re-rendering, Sync,
selecting the same open item and new unsaved drafts do not add view events;
closing and reopening does. Reprompt protects secrets separately from view metadata.
The shared encrypted queue uses payload 12 for cipher events; payload 11 acceptance
records remain readable. Exact previous header/event readers reject the new format,
and authenticated downgrade to 11 is rejected. Failed uploads remain retryable.
Owned checks: six source cases, 184 backend cases including 80 view cases, 12
acceptance/24 view cache modes and 88 HTTPS. Native: nine processes/315
frames/23 HTTPS and 12 prototype item decrypts; six root gates/29 tests pass.
Audit: bun checks/vault-view-events-verify.js; checks/vault-view-events-result.json.
Copy/reveal routing is implemented in the later checkpoint above; button callbacks
and custom endpoint UI remain unverified. Collection currently persists
through the existing synchronous encrypted snapshot; large-vault selection latency
is unmeasured. The later guarded-navigation probe confirms two Escape cancellations and cleared
password input; the earlier failing fixture bypassed modal navigation.
Physical input, pixels/a11y/live and full application parity remain unverified.


Ownership acceptance event queue — checkpoint, 2026-12-09

Event 1618 now persists in the account's encrypted cache after successful,
unlocked ownership transfer when authenticated organization useEvents is enabled.
Explicit Lock suppresses collection after committed transfer; refused close does not.
Payload 11 binds queue ownership to authenticated account metadata. Payloads 8–10
remain readable without rewrite and require Sync before migration decisions.
The queue holds at most 10,000 records; capacity blocks event-required transfer
before writes. Upload uses standard US/EU/self-host endpoints, batches of 100,
exact HTTP 200 and no redirects. Failed/unattempted records survive restart.
Acknowledgements persist before continuing; persistence failure restores the batch
in memory and reports possible duplicate delivery. GPUI checks every 60 seconds
while unlocked, defers across editors/dialogs/pickers and preserves foreground
status and user idle time. Broader event kinds and endpoint override UI remain open.
Owned evidence: 96 backend cases/12 cache modes/80 HTTPS; nine native processes/
278 frames/12 prototype item decrypts/21 HTTPS, including four event requests.
All six root gates and 29 existing tests pass. Current audit:
bun checks/ownership-events-verify.js; checks/ownership-events-result.json.
Current exhaustive transfer regression passes 172 cases/84 prototype items/24
files/448 HTTPS; current Leave passes 96 cases/88 HTTPS. Earlier results below
remain historical evidence. No real account, physical input, pixels/a11y or
full enforcement/application parity certification is claimed.


Ownership migration — historical native dialog checkpoint, 2026-12-09

Session/Desktop can now read the organization transfer requirement from authenticated
Sync/cache facts. Selection matches the source: strict transfer flag, SDK role/status
filtering, earliest millisecond revision with stable ties, then Confirmed organization
lookup. Personal Trash/Archive count toward migration; missing default collection
is reported without inventing a destination. The context includes the authenticated
account UUID and grants no write authority by itself.

New migration facts use authenticated cache payload 10. Payloads 8/9 remain readable
without rewrite and require Sync before migration decisions. Exact predecessor header/
metadata reject the new format; authenticated downgrade attempts and malformed cached
candidates are rejected. Owned metadata/cache checks: 380 cases, 12 cache modes,
0 HTTP requests. Original source: 36 cases; pinned SDK policy filtering: 80 cases.
Evidence: checks/ownership-migration-20261209/metadata-result.json.

Session/Desktop now revalidate the confirmation/account/proof, upgrade every legacy
file, refetch and transfer all personal items through one commit boundary. File failure
prevents share; committed HTTP/Sync errors report partial work without replay. Missing,
partial, wrong-ID or duplicate echoes evict unconfirmed views before and after Sync.
Success requires authoritative destination/collection and preserved Trash/Archive state.
Owned HTTPS checks: 172 cases, 84 prototype item decrypts, 24 prototype file decrypts
and 448 requests; Session and Desktop entry points both exercised. Current metadata
380 cases/12 cache modes and ordinary Fix 72 cases/20 prototype decrypts pass.
Evidence: checks/ownership-migration-transfer-20261209/result.json; audit:
bun checks/ownership-migration-transfer-verify.js. Six root gates/29 existing tests pass.

Session/Desktop Leave now revalidate account/organization/default/count and use one
PUT revoke-self followed by Sync. Successful revoke clears the departed organization
views, encrypted key metadata and runtime keys, including on failed/stale Sync and
cache reopen. Personal items and other organization keys/data are preserved. No key
for the departing organization is required. Owned Leave: 96 cases/88 HTTPS requests.
Current transfer regression: 172 cases/84 prototype items/24 files. Six root gates
and 29 existing tests pass. Evidence: checks/ownership-leave-result.json; audit:
bun checks/ownership-leave-verify.js. No real membership was changed.

Original event collection/upload/API methods pass 19 owned cases: event 1618,
unlocked/useEvents gates, per-account disk queue, 60-second schedule, batches of
100, status-200-only success and failure requeue. Native acceptance queue/upload
is now implemented within the checkpoint above; full enforcement parity is unverified.

GPUI now opens the source transfer/Leave confirmation after initial server unlock
and successful Sync, deferring across dirty editors and other dialogs. Escape and
overlay clicks do not confirm or dismiss it. Actions bind account/context/stage and
generation; Go back and worker submission invalidate old callbacks. Protected items
require the existing password proof. After committed errors, Sync and review obtains
a fresh confirmation. Lock hides immediately; committed window close waits.
Owned native: 9 processes/248 frames, 12 prototype item decrypts and 17 HTTPS
requests. Real Escape, WM_CLOSE, account switch and dirty-editor/Settings deferral
were exercised; submission calls the production handlers. No physical pointer or
keyboard-submit, pixels/a11y/live certification is claimed. Six root gates/29 tests
pass; backend sources remain unchanged from the retained transfer/Leave checkpoint.
Evidence: checks/ownership-native-result.json; audit: bun checks/ownership-native-verify.js.
Default-collection locale collation remains unverified; other native checkpoints
retain their recorded source scope.


## Attachment Upload — native checkpoint, 2026-12-09

Evidence: checks/attachment-upload-result.json; audit:
bun checks/attachment-upload-ui-verify.js. Server/Desktop and native ordinary-item
Upload are implemented. The native picker receiver is substituted in owned checks;
physical OS picker/input and visual/a11y/live acceptance remain unverified.

The selected regular file is read in bounded zeroizing chunks, limited to 500 MiB.
Current proof/edit/storage, duplicate names and revision are checked before mutation.
Fresh AES-64 file keys use typed SDK symmetric-key wrapping; the text encryptor
cannot wrap arbitrary binary keys under XAES. Cipher ID/item key/content and existing
attachments are preserved. Slot metadata/identity is validated, encrypted multipart
filenames are sent for Direct, and Azure blob/block upload renews expiring SAS URLs
before block and block-list. Only a validated new ID is eligible for cleanup;
known existing IDs are never deleted. Errors include cleanup/Sync failures and do
not imply rollback or automatically replay requests. Inaccessible response echoes
evict stale full cache views before and after Sync. Success requires Sync confirmation.

195 owned backend/file/cache cases span 24 personal/org, legacy/V2, field/blob and
wrapped/fallback contexts; 170 uploaded files decrypt byte-for-byte with the pinned
prototype SDK and use 170 distinct AES-64 keys. API/storage HTTPS: 588 requests.
Additional pinned SDK renewal cases: 5; original source characterization: 240.
Owned quota/block cutoff are 64/128 bytes and renewal time is deterministic; this
does not certify an actual 500 MiB load or a real Azure service. Multipart MIME is
checked on received wire headers because Bun's parsed File.type drops that header.

Native Upload: 10 processes/503 frames, 6 prototype decrypts, 23 HTTPS requests.
The selected-file form renders with no existing attachments. Choosing a file does
not submit; Enter/Submit validates scope and generation, Escape/Cancel clears it.
Consumed-byte progress is rendered while Sync is blocked; success waits for Sync.
Retry and fresh VerifyItem retain the file; navigation/account/Lock/close clear it.
Before commit, Lock/close cancel; after commit, Lock hides and close waits.
Current-source Download: 504 cases/4 processes/171 frames; Fix: 72 cases/20 prototype
decrypts/3 processes/95 frames; Delete: 480 cases/8 processes/425 frames.
Current storage: 156 cases/12 cache modes. Six root gates/29 existing tests pass;
80 pinned SDK files remain unchanged. No real account mutation, physical input, pixels/a11y/live certification or
complete attachment/application parity is claimed.


## Upload storage prerequisites — checkpoint, 2026-12-09

Evidence: checks/attachment-storage-result.json; audit:
bun checks/attachment-storage-verify.js. This is not implemented native Upload.

Organization metadata now stores optional attachment_storage derived from the
wire maxStorageGb. Fresh missing/null/zero means no storage; positive values mean
storage available. Negative or malformed values are rejected. A missing cached
fact remains unknown and requires Sync. Confirmed/provider organization lookup
matches the original OrganizationService; 18 original stream cases were executed.
Personal items reuse current personal-or-organization Premium entitlement.
Session/Desktop checks current proof and explicit edit, independently of viewPassword
or delete permission. Organization storage is independent of the user's Premium.

New facts use authenticated cache payload marker 9. Old marker 8 still opens without
rewriting; a payload-8 predecessor rejects marker 9 and an authenticated marker-8
downgrade of new facts is rejected. Owned cache formats cover password v1, password
v2 and shared across four legacy/V2 and AES/XAES account contexts (12 combinations).
156 backend cases, 18 source mapping cases, six root gates and 29 existing tests
pass. No Upload POST/file transfer/native chooser or real account mutation was run.

Current-source attachment regressions remain required after transfer/UI work.
Older checkpoint verifiers pin their earlier source and are not current-code proof.

## Attachment Delete — ordinary full-item checkpoint, 2026-12-09

Current implementation adds ordinary-vault per-file deletion, current item proof,
explicit edit/delete flags, one body-free DELETE and post-mutation Sync. Metadata
is available without viewPassword; Download/Fix retain separate sensitive-access
guards. A corrupt file name/key renders a per-file error row. Missing/partial or
wrong-ID delete responses evict the old full item before and after stale Sync.
GPUI uses the existing confirmation dialog and captures account/item/file/generation.

Owned evidence: checks/attachment-delete-20261209/source-result.json (6 original
component paths, 24 permission combinations, 140 pinned SDK calls) and
flow-result.json (480 backend/cache cases, 624 HTTPS requests). The source SDK
accepts a wrong returned cipher ID; native validation deliberately rejects it.
No real account mutation or trust-store change was performed.

At the Delete checkpoint, regressions passed: Download 504 backend cases, 72 prototype decrypts,
511 HTTPS requests, 4 GPUI processes/169 frames; Fix 72 backend cases, 20 prototype
decrypts, 346 HTTPS requests, 3 GPUI processes/108 frames. All six root gates pass,
including 29 existing tests. Snapshot audit: bun checks/attachment-delete-verify.js;
checks/attachment-delete-result.json records the four changed source fingerprints
and records native Delete interaction verified within the owned environment.

Native Delete evidence: checks/attachment-delete-native-20261209/result.json.
Eight private-desktop GPUI processes/433 frames and 12 HTTPS requests cover
Enter/Escape on rendered dialogs, wrong/correct proof, HTTP failure/retry, hidden
passwords, stale item/generation, actual account switch, Lock and real WM_CLOSE
before/after commit. Late callbacks call the shared production handler; an
additional account mismatch injects a stale confirmation snapshot. Five explicit
fixture adapters disable registry/SSH/shared listeners and add tick/render counters;
production confirmation and authorization bodies remain unchanged.

No physical input, pixels, a11y or live account acceptance is certified. General
upload/admin/emergency/PAM and complete attachment/application parity remain open.

## Attachment Download to a new file — current checkpoint

Evidence: checks/attachment-download-result.json. Audit:
bun checks/attachment-download-verify.js.

Session/Desktop/GPUI now downloads keyed attachments to an explicitly chosen new
file. Current item reprompt/view-password access and exact attachment membership
are checked before URL lookup. GET current URL, 404 cached-URL fallback, HTTPS
without embedded credentials/fragments, bearer-free file GET, no redirects and
HTTP 200 are shared with Fix. The item key unwraps the file key, all bytes are
authenticated before creating a destination, and plaintext/key buffers zeroize.
No server cipher writes or automatic opening of downloaded files.

Source evidence: 11 original component cases, original Desktop anchor-download
method, and 100 real pinned SDK URL calls intercepted in memory. Native owned
HTTPS: 504 cases across 24 legacy/V2-user × AES/XAES-org × personal/org × field/
blob × wrapped/fallback item-key contexts. All 72 successful saves match exact
binary/empty inputs and pinned WASM decrypts; authenticated cache snapshots remain
unchanged across 72 reopens. Cache comparison uses stored authenticated payloads,
because runtime blob hydration may regenerate field ciphertext during unlock.
Denied proof/hidden access, missing item/file, malformed key, old encryption,
API/file failure, missing/unsafe URL, redirects, 206, corrupt MAC, oversize bodies,
missing parent, relative path, cancel and existing destinations fail safely.
Size-limit tests use a recorded 64-byte plaintext fixture cutoff in place of
500 MiB, exercising declared and streamed over-limit bodies. No 500 MiB load test.

Four real GPUI private-desktop processes (170 frames) exercise the normal
Download handler and its production picker continuation. Only the OS picker
receiver is replaced by an owned channel. Five basename/reserved-name cases,
wrong/correct proof, picker Cancel/error, item/job/Lock invalidation, real WM_CLOSE
with a late reply, normal save, existing-path rejection, cancellation while file
HTTP is paused and a destination created during the download all pass. Existing
bytes survive the race. Actual platform save-dialog interaction/physical input,
all-page pixels and OS accessibility are not certified. Total requests: 511
GETs; no bearer reaches file storage. Profiles/CAs are isolated, listeners and
browser registration are disabled, and real user files/vaults are untouched.

Desktop uses create_new without overwriting; filesystem write failure reports
that partial authenticated plaintext may remain. The native suggestion removes
path components/invalid characters and handles Windows device names. Item,
account, job, Lock and close changes invalidate the picker continuation; backend
access is rechecked after selection. Before file creation Lock can cancel; once
write commit starts it hides data and waits for worker completion. Fix regression
passes on these shipping sources: 72 cases/20 prototype decrypts/346 HTTPS and
three native processes. Six root gates and 29 existing tests pass; no dependency
versions, cache format or preserved SDK source changes.

Limits: current full individual-vault items only. Admin/emergency/PAM-specific
download flows, ordinary upload/delete UI, enforced auto-migration, overwrite/
auto-rename behavior, remembered download folder and full visual/live acceptance
remain incomplete. Save starts in the vault directory, following current export
conventions, and requires a new destination. Monitor user-launcher identity and
the broader hierarchy/filter/lease work remain open.

## Previous attachment Fix checkpoint


## Native per-file attachment Fix encryption — current checkpoint

Evidence: checks/attachment-fix-result.json; audit:
bun checks/attachment-fix-verify.js.

Session/Desktop/GPUI now expose the source Fix encryption action for accessible,
authenticated legacy attachment files. Old bytes are downloaded over HTTPS without
an API bearer, authenticated/decrypted in memory, and re-encrypted under fresh
AES-64 file keys. Metadata is wrapped with the current item key; existing cipher
content, owner and item-key material are not rewritten. Slot creation uses
attachment/v2 and revision concurrency; Direct uses multipart data/filename data,
Azure uses authenticated-storage PUT and the block/list protocol above 256 MiB.
Existing API token refresh was extracted unchanged and reused for direct upload.
Cargo enables reqwest's existing multipart feature; no dependency versions or
cache format change.

Owned TLS fixture: 72 cases, 20 successful file repairs and password-cache reopens,
20 pinned prototype-WASM file decrypts, 346 requests including native flows.
Direct/Azure/block/404 URL fallback, MAC-corrupt/download/create/upload/cleanup/
old-delete/Sync failures, absent delete cipher, ignored delete, unsafe URL,
redirect rejection and cancellation are exercised. Original files are not deleted
until new upload succeeds. Cleanup only targets a validated new slot; failures
Sync and report partial results. Success requires authoritative Sync to show the
new encrypted metadata and absence of the old ID. No bearer reaches file storage.
The Azure block branch uses a reversible fixture cutoff of 128 bytes instead of
256 MiB; the production transport body is unchanged. A 500 MiB load test is not
claimed.

Three actual private-desktop GPUI processes (102 render frames) check item
reprompt, incorrect/correct proof, metadata hidden before proof, Fix handler,
native WM_CLOSE rejection during upload, Lock before commit (no writes), and Lock
after commit (immediate hiding, server completion, locked cache reopened offline).
Normal completion shows updated metadata and rejects a stale old-file action.
The shared SSO callback previously overwrote unrelated results as Vault opened;
the status write now runs only when exiting the SSO route. Native assertions retain
SSO route cleanup while preserving attachment-result text. All three exit zero.
Fixture adapters disable browser registration, SSH and shared listeners; profiles
and CAs are owned; no OS trust-store changes or real user vault/account writes.

Current-source transfer/Collections (96 transfers/238 HTTPS) and org user fields
(85 HTTPS) remain green. Six root gates and 29 existing tests pass; 80 preserved
native SDK files and 142 AC headings/35 ordered links remain intact.

Limits: verified file repairs use legacy user parents (wrapped and parent-fallback
item keys). Modern-parent synthetic legacy files still need investigation; org/PAM
attachment-specific acceptance, expired-SAS renewal and general upload/download/
delete UI are not certified. Per-file repair does not implement the enforced
personal-items auto-upgrade/transfer flow. Physical input, all-page pixels/a11y,
live-account acceptance and the user's monitor-launcher identity remain open.

## Historical guard/source-only checkpoint


## Legacy attachment preflight correction and upgrade source checkpoint

Native before repro failed with "Legacy attachment bytes were silently rekeyed"
for a wrapped item key. The pinned SDK rejects AttachmentsWithoutKeys across all
12 field/blob/key contexts, including wrapped item keys. server_blob.rs now checks
every attachment before either key branch. The owned negative probe covers all
12 contexts; the same 96 successful transfers/96 WASM decrypts, 238 HTTPS requests,
100 password-cache reopens and 125 GPUI frames still pass. Archive/My folder
regression and six root gates/29 existing tests also pass. No cache/dependency change.

Separately, actual pinned SDK upgrade_attachment executes 40 legacy-parent cases
with 168 intercepted requests, no real network. GET attachment URL (404 falls back
to cached URL), GET encrypted file, POST /ciphers/{id}/attachment/v2, upload and
DELETE old attachment. Slot metadata includes adminRequest=false, encrypted
fileName/key, encrypted fileSize and lastKnownRevisionDate. The response uses
cipherResponse; attachment size is a string. Direct upload uses multipart field
data with filename data; Azure uses PUT with x-ms headers and no API Authorization.
The decrypted uploaded file exactly matches the owned input for both transports.
DELETE returns {cipher}; absent cipher is an error even if server deletion happened.

Download/corruption/create failures retain the old file. Upload failure deletes
the new slot; cleanup failure leaves both files and returns an upload error.
Old-delete failure leaves both files; no successful migration is claimed. Missing
delete cipher leaves the old+new repository copy while the server has only new;
native implementation must reconcile with authoritative Sync before retrying.
Synthetic modern-parent legacy files fail inside the pinned SDK before slot
creation and are not included as successful upgrade cases. This is a fixture
limitation requiring further investigation, not a claim about all real V2 data.

Native download/upload/migration UI is still pending. Source wrappers expose a
per-file Fix action; the enforced personal-items transfer upgrades old files
before sharing. Ordinary Assign to Collections calls share directly and relies
on SDK rejection. Source checkpoint is not native migration completion.
Evidence: checks/attachment-upgrade-result.json; final audit:
bun checks/attachment-upgrade-verify.js.


## Native ownership transfer and collection assignment — current checkpoint

Evidence: checks/organization-transfer-result.json. Audit:
bun checks/organization-transfer-verify.js.

96 native transfers, 96 pinned-WASM decrypts, 100 password-cache reopens,
111 PUT / 12 POST / 115 Sync GET requests and 125 actual GPUI render frames. Four legacy/V2-user × AES/XAES-org
matrices cover all eight item kinds, fields/blobs where supported, wrapped keys
and authenticated parent fallback. Pinned prototype WASM decrypts native output,
checking ID/content/fields/history/attachment filenames and keys/FIDO/URI match.
Existing item-key material is retained; keyless fallback receives AES-64.

Source comparison retains 48 crypto cases, 288 intercepted SDK requests and 29
original form/batch cases. Native choices execute default/prefill/row permission
vectors and retain a view-only active collection. Empty/duplicate/invalid/501-item
selections, malformed source memberships and twelve legacy keyless-file
cases fail before mutation. Four lost-access cache reopens contain no stale item;
four partial-operation failures preserve completed personal transfers after Sync.

The actual GPUI private-desktop process unlocks the password cache, retries fresh
reprompt, rejects empty collections, clears choices on owner change, cancels
without mutation, transfers, replaces existing membership, evicts lost access and
clears drafts on Lock. Native fixture adapters disable browser registration, SSH
and shared listeners. Personal dialogs show Organization; an existing org is fixed.
No real account, OS trust-store change, physical-input or pixel/a11y certification.
Org Archive/My folder regression runs on these same shipping sources. Root fmt,
clippy, 29 existing tests, bin build, docs and shipping self-test passed in the
final audit; 80 preserved native SDK files and cache marker 8 remain unchanged.

Still incomplete: legacy attachment files encrypted directly by the old parent
key require download/re-encrypt/upload migration; current code rejects them before
HTTP. PAM/restricted rows and leases, full hierarchy/filter memory, live-server
acceptance and all-page visual/a11y remain full-goal work. User-launcher identity
is missing for the monitor-position complaint. No completion claim for the full AC.

## Historical source characterization


At this historical checkpoint native implementation was pending. It establishes the source
behavior before changing ownership/key scope or adding an assignment UI. Evidence:
checks/organization-transfer-source-result.json, audited with
bun checks/organization-transfer-source-verify.js.

The exact packaged prototype WASM executes 48 personal field/blob × item-kind ×
legacy/V2-user × AES/XAES-org cases. Transfer preserves the cipher ID and existing
item-key material, attachment keys and FIDO credentials, and produces organization
fields. Clone's new-key/attachment-stripping path must not be reused. Another 48
direct plaintext views with no key receive AES-64 item keys while retaining
attachment key material; authenticated parent-fallback decoding still needs native
fixtures and is not claimed by these plaintext-view checks.

Actual SDK methods issue 288 intercepted requests across 48 cases. No network is
used. Bulk transfer uses PUT /ciphers/share with ciphers and collectionIds. Single
transfer uses PUT /ciphers/{id}/share with cipher and collectionIds; the cipher body
omits its ID. Collection replacement uses PUT /ciphers/{id}/shared-folders_v2 with
sharedFolderIds and a response containing cipher. When cipher is absent, the SDK
raises MissingField and retains its old repository entry; the original TypeScript
wrapper then deletes that local entry. Native must not retain stale read access.
Bulk assignment uses POST /ciphers/bulk-shared-folders with organizationId,
cipherIds, sharedFolderIds and removeSharedFolders, rather than legacy collection
routes. The component adds selected collections before optionally removing the
active collection. Partial success across those operations must not be called a
rollback. Requests include encryptedFor/encryptedByKeyId and revision concurrency.

Executed original methods cover six default-collection cases, three single-item
prefill cases, eight row permission cases and twelve desktop batch eligibility
cases. Single Desktop entry excludes readOnly collections before opening its
dialog. Batch uses all scoped collections and the source edit-all override; multiple
source organizations, archived items, Trash and selected collection rows are
blocked in the characterized cases. Personal items can mix with one organization.
Required selection, enabled Confirmed org choices, fresh reprompt and rejection of
already-owned transfer sources are source contracts. A provider context is not
silently treated as a new-item direct-membership choice.

All 108 shipping source hashes, Cargo.lock and the executable match the prior
verified user-fields checkpoint, so Cargo gates were not rerun for these owned
JavaScript probes and docs. Prototype npm integrity/revision/WASM and 80 preserved
SDK source hashes are checked. The mock now sets Response.url, required by the
WASM HTTP adapter; early mock responses without it failed with url parse. No live
accounts, user settings, registry or trust stores were changed. No permanent tests
were added. Full Angular, native HTTPS/cache/GPUI transfer flow, actual keyless
cipher fixtures, PAM rows, all-page visual/a11y and live-account acceptance remain
unverified. The monitor complaint still needs the user's executable path.

# Organization Archive and My folder user fields — 2026-12-08

server.rs no longer requires personal ownership for Archive/Unarchive or selected
My folder moves. These are user fields in the source and do not require edit or
viewPassword permission. The existing full-cipher/key/reprompt, Trash/state,
premium and unique max-500 guards remain. No ciphertext, owner or collections are
rewritten. Folder moves also retain archived rows after premium expires. Desktop
and GPUI already use the shared methods; the corrected guards enable their existing
dialogs and workers without adding an alternate action path.

Evidence: checks/organization-user-fields-result.json; final command:
bun checks/organization-user-fields-verify.js. Original canBeArchived getter ran
32 owner/permission/state combinations. Original archive/unarchive methods ran
four request/upsert cases preserving collections; the original SDK move adapter
ran two mixed personal/org ID cases. Observable/model stubs isolate these methods;
this is not full Angular or an SDK move_many implementation test. Source utilities
retain reprompt, and source premium is from personal or organization entitlement.

Before changing production, four owned legacy/V2 × AES/XAES matrices reproduced
the personal-only denials with no HTTP calls. Afterward, the owned TLS fixture
passes 28 successful writes, four intentional HTTP failures and four ignored writes
that return success but do not confirm state. It performs 36 Sync GETs and 36
password-cache reopens, asserting private ciphertext, owners and collections remain
identical. Cases include readOnly/hidden full org items, mixed-owner batches,
fresh/wrong reprompt proof, expired premium, archived folder moves, missing current
keys, unsupported/partial inputs, invalid IDs/selections/destinations and no replay.

Actual GPUI adds six successful writes, one intentional failure and six Sync GETs
in 115 render frames on an isolated desktop. Archive confirmation, Cancel,
fresh reprompt failure/retry, Unarchive, folder selection, retained selection after
HTTP failure and Lock cleanup all use production handlers. Totals: 43 PUTs and 42
GETs. Registry, SSH and shared listeners are disabled in audited native copies;
no user settings, trust store, real account or user clipboard data is changed.

Six root gates and 29 existing tests pass. Cargo.lock and cache marker 8/roles
remain unchanged. Owned historical directory/scope fixture expectations now allow
folder moves while retaining premium/clone/failure restrictions. No permanent tests
were added. Initial fixture setup found a missing generated native helper and an
unused untyped policy closure; both helper issues were corrected before execution.

Limits: this covers supported full ciphers. The source also permits user-field
changes on PAM-restricted rows, which native still skips; that presentation/access
flow remains pending. Ownership transfer/collection assignment, full hierarchy and
filter memory, all-page pixels/OS accessibility and live-account acceptance remain
incomplete. No physical-input or full Angular-runtime certification is claimed.
The monitor complaint still needs the executable path supplied by the user.

# Restricted item list visibility — 2026-12-08

restrictions.rs shares source policy selection/dedup with creation and builds
per-kind allowed-organization view rules. Session retains raw/encrypted records
and projects a non-authorizing ScopeDirectory. GPUI filters successful candidates
before list/search/counts, including Trash/Archive, and hides a kind filter only
when no organization permits that kind. Failure views remain visible. Sync removes
hidden batch/cursor targets while retaining already-open details and dirty editors.
Cipher authorization, reprompt, export and direct service actions retain their own
checks; this change does not globally revoke by-ID access through a UI rule.

Policy selection matches original Sync: nonempty policiesNew overrides policies;
empty policiesNew falls back, both missing clear, duplicate IDs use the last value.
The view-org set includes Confirmed and provider organizations, including disabled
Confirmed orgs; Accepted contexts may contribute a policy but are not view choices.
The first effective policy for an org controls that org's allowance for a kind.

Marker 8 authenticates view facts without changing cryptographic roles 1/2/3.
The pinned previous marker-7 header rejects it; a validly authenticated downgrade
to marker 7 is rejected. Old markers 6/7 retain prior reads and refresh notices,
without eager writes; their restricted/unknown creation guards remain effective.
Invalid owner maps, duplicate allowed owners and inconsistent unions are rejected.
Reapplying snapshots clears previous hidden rows/type filters/notices.

Evidence: checks/restricted-view-result.json; final command
`bun checks/restricted-view-verify.js`. Original Sync/PolicyData/restriction methods
execute with owned stubs: 12 cases and 252 source/native view vectors, plus type
filter/failure-view contracts. Four snapshot transitions and three actual encrypted
cache roles pass with synthetic personal rows. The owned HTTPS fixture executes
16 Sync/password-cache reopens across legacy/V2 users × AES/XAES org keys, retaining
12 records including failure/trash/archive rows; GPUI adds three Sync requests and
25 render frames. It verifies dirty-editor retention, batch/cursor reconciliation,
search/Trash/Archive filtering, policy clearing and Lock cleanup. Six root gates and
29 existing tests pass. No dependency or lockfile changes.

The first owned source fixture omitted bundled assets and failed compilation;
the fixture now copies them. Backend/native fixture compilation also found an
incorrect synthetic field name and a moved fixture enum, corrected in helpers.
An initial native probe tried searching a locked backend; the driver now reports
empty locked UI rows, matching the production render boundary. Final probes pass.
No permanent tests were added. No real account, trust-store, registry or user-window
changes were made. Native tests call shipping handlers on a private desktop with
registry/SSH/shared listeners disabled in audited copies; no physical-input, full
pixels, Angular runtime or OS accessibility certification is claimed. Fresh
regressions pass: 432 clone HTTPS creates/Sync/password reopens/WASM decrypts and
12 cache groups, plus 37 creates/38 Syncs/36 WASM decrypts and 30 GPUI frames for
creation. Clone GPUI and edit probes remain historical.
Organization move/archive, full hierarchy/filter memory, full visual/a11y and
live-account acceptance remain incomplete. The monitor complaint still needs the
path of the executable launched by the user.

# Organization clone destinations and restriction facts — 2026-12-08

Clone now carries an explicit Personal/Organization destination through
Session/Desktop/GPUI. Organization source access requires a managed source
collection, current keys, sensitive/reprompt access and the existing clone flag;
it does not borrow edit permission. Owner/Collections prefill the source, and
shared-only sources cannot select a default collection even across organizations.
Personal sources under the ownership policy receive the source default owner/
collection. Source-based choices remain non-authorizing; Save rechecks source
Manage, current destination ownership/collections/readOnly state, keys and policies.
The legacy API remains personal-source-only: organization sources require the
explicit-destination API and cannot silently become My vault copies.

Every clone gets a fresh 64-byte AES item key under its destination User/Org key.
Personal V2 uses a new blob; organization targets use fields. The old personal-V2
clone path supplied the original blob to the ordinary-edit rekey guard; the new
path starts from its independently reencrypted projection. Attachments, FIDO and
source permission/local metadata are stripped. Source data remains unchanged.
Names gain ` - Clone`. Entitled server clones retain the source archivedDate,
matching original form initialization; local archived clones retain their prior
active-draft behavior. Dedicated organization move/archive flows remain separate.

RestrictedItemTypes policy 15 now supplies a global create/clone kind union.
Actual prototype SDK filtering confirms it applies to Owner/Admin as well as
User/Custom, including Accepted contexts; provider/disabled/unsupported contexts
are exempt in the characterized cases. The original PolicyRecordMapper and
restricted$ mapping confirm missing data defaults to Card, explicit empty arrays
restrict nothing, and multiple policies form a union. Malformed data does not
authorize creation. Add buttons/entry handlers and Clone/Save recheck the union;
the native fixture also verifies a live policy refresh blocks Login Clone/Add.
Historical checkpoint: list/view filtering was completed in the later visibility
section above; this earlier clone proof covers creation/clone guards.

Restriction facts are authenticated in payload marker 7, retaining cache
cryptographic roles 1/2/3. Marker 4 and 6 snapshots remain readable; missing facts
require Sync before create/clone. No read-only eager rewrite is introduced. The
previous marker-6 reader rejects marker 7, and a validly authenticated header
downgrade to 6 is rejected against the new payload. Malformed restriction inputs
publish Unavailable authority instead of a permissive old-format Ready state.

Evidence: checks/organization-clone-result.json, audited by
`bun checks/organization-clone-verify.js`. Nine original menu cases, five original
collection cases and the original clone-reset block were executed with owned
service/control stubs. Nine actual SDK policy roles and four original restriction
data cases were compared with native. The source clone block resets ID/key,
attachments and FIDO, while retaining archive/date values until server creation.

The owned HTTPS matrix creates 432 clones across all eight kinds, personal
fields, personal V2 blobs, organization fields/blobs/parent fallback, three
destination scopes, and four legacy/V2-user × AES/XAES-org matrices. All 432 reopen
through password cache and decrypt in the exact packaged prototype WASM, preserving
known content, fields/history, credentials and source plaintext key independence.
The source remains unchanged. Guards cover clone flags, hidden values, removed
Manage, shared-to-default attempts, personal ownership policy, restricted kinds
and archive entitlement/preparation. Personal sources exercise the legacy clone
API; organization sources also prove that implicit destination calls are rejected.
Twelve cache-role groups cover old marker-4/6 reads, absent authority, previous-
reader rejection and authenticated downgrade rejection.

The previous-reader fixture is pinned to the marker-6 source hash recorded in the
prior checkpoint. A regression refresh initially made that fixture accidentally
read the current marker-7 implementation; the resulting failure was in the
fixture. Its predecessor is now reconstructed and hash-checked against the saved
source before extraction, and the complete current-source run passes. Successful
flow output also records all production source/binary hashes; the final audit
matches those and the actual probe log rather than accepting a stale result file.

A real GPUI process on a private desktop unlocks an owned cache and creates three
clones through shipping handlers/HTTPS: organization to personal, cross-org, and
personal to a policy-selected default collection. It checks name/source-owner
prefill, dirty navigation, source preservation, restriction refresh and Lock.
The combined run has 435 creates and 437 Syncs. No live account, real user window,
registry or trust-store mutation is involved. Physical input, pixels and OS
accessibility are not certified.

The current-source regression fixtures also cover 37 new-item creates/38 Syncs/
36 SDK decrypts with GPUI, plus 64 organization blob edit PUT/Sync/cache/WASM cases
and 96 generic blob codec roundtrips. Final root gates cover fmt, all-target/
all-feature clippy with warnings denied, 29 existing tests, all binaries, rustdoc
and shipping --self-test. No permanent test was added. Existing vendor deprecation
and proc-macro-error2 future-compatibility warnings remain. The initial clone
fixture's 55-second watchdog expired with exit 143; its deadline was increased for
the complete 432-case run, and the final selected processes exit normally.

The audit records 107 current Rust source hashes, seven changed files, unchanged
lockfile, 80 preserved SDK hashes, pinned npm integrity/WASM revision, 142 AC
headings (original 141 in order) and 35 ordered document links. Remaining work
at that checkpoint included restricted-kind view/read behavior; the remaining work
now includes organization move/archive, full
collection hierarchy/filter memory, real-server acceptance and all-page visual/
platform validation. The monitor complaint remains unconfirmed against the
user's executable; no running Harbor process was present at the latest inspection.

## Previous organization blob edit format integration

Organization blob edits now write legacy fields through the source typed content
schema, matching SDK revision 42c83915711d555a032d577a8f6b05f1efafde8a. Existing
wrapped item-key material remains unchanged but is freshly wrapped. Parent-fallback
records instead receive a new 64-byte AES item key; attachment keys and filenames
are reencrypted under it without changing the attachment plaintext key. URI
checksums are regenerated, while passkeys, custom fields and password history
remain. encryptedFor is the user UUID and encryptedByKeyId is the Org parent ID.
The ordinary Save/permission/reprompt/revision guards still precede conversion.

The API attachment mapper now supplies attachments2 without an attachments array
or obsolete filename map, matching the original CipherRequestModel conversion.
It is shared by blob resealing and organization field writes. Content building
and authenticated field projection are shared between the existing blob codec
and the new organization writer. No dependency, lockfile or cache format changed;
stored blobs remain readable and only change format on an explicit item Save.

The source typed conversion discards unknown blob content. Native organization
conversion now follows that behavior; personal writes and the generic blob
resealer continue preserving unknown authenticated content. This distinction is
explicit in the acceptance criteria. The SSH editor still regenerates the public
key comment from the renamed item; source SDK encryption alone preserves the
supplied comment. The interoperability adapter maps API keyFingerprint to the
SDK Cipher's fingerprint and converts attachments2 to Cipher attachment rows;
these are request/domain representation differences, not changes to ciphertext.

Evidence: checks/organization-edit-format-result.json, audited with
`bun checks/organization-edit-format-verify.js`. The exact packaged prototype WASM
characterized 64 before cases: eight kinds × wrapped/parent-fallback keys × four
legacy/V2-user and AES/XAES-org matrices. All 64 native edits previously wrote
blobs, while the source wrote fields. The same complete after matrix now verifies
native fields, key policy and decrypted content with that WASM, including 32 stable
wrapped item keys, 32 new AES fallback keys, 64 preserved attachment keys and eight
passkey cases. The source typed projection drops unknown root/type fields in all
cases. No network request is permitted during the WASM comparisons.

An owned certificate-validated HTTPS server additionally received 64 real Session
PUTs and 64 Syncs. All 64 converted records reopened through password cache with
the same projected items. The original generic blob probe still passes 96
roundtrips, including personal unknown-content/key/attachment preservation and
wrong-owner/namespace/version/schema rejection.

Because this changes shared encoding helpers, the creation regression was rerun
from fresh current-source copies: 37 actual owned HTTPS creates, 38 Syncs, 36
prototype-WASM decrypts and one real GPUI process with 27 frames. Owner/Collections,
dirty/empty-selection guards, policy refresh, cache unlock, Save/Sync and Lock
still pass. Registry registration, SSH and shared listeners are disabled only
by the five audited adapters in that copied native fixture.

Final root checks passed once on the completed source: fmt, all-target/all-feature
clippy with warnings denied, 29 existing tests, all binaries, rustdoc and shipping
--self-test. No permanent test was added. Existing vendor deprecation and
proc-macro-error2 future-compatibility warnings remain. The audit checks 107 source
hashes, exactly four changed Rust files, unchanged lockfile, all 80 preserved SDK
hashes, the pinned npm integrity/WASM/source hashes, 142 AC headings (original 141
in order), and 35 ordered document links.

This verifies owned Session/SDK/HTTPS/cache behavior and the creation GPUI regression.
It does not certify live-account acceptance, physical input, all-page pixels or OS
accessibility. Organization clone/move/archive, complete collection hierarchy and
scope/filter memory remain unfinished. The user's monitor/launcher complaint is
still unresolved; these checks did not touch real user windows or settings.

## Previous organization creation integration

New-item Owner/Collections now reaches Session/Desktop/GPUI Save. The owner Select
is searchable; the collection popover supports multiple choices and scrolling.
Organization/collection scope prefills the owner without silently choosing personal.
Owner changes close the collection popover and reset source defaults; ownership and
collection changes participate in the existing unsaved guard. Save requires a
nonempty editable collection selection for organization items and rechecks current
membership, policy, collection ownership/readOnly state and key availability.

Sync derives direct membership from organizationsNew/organizations, not raw
isMember. Provider-only membership is excluded from ownership choices; overlap keeps
direct membership. Enabled Confirmed owners, source collection ordering/defaults
and effective OrganizationDataOwnership policy 5 are carried into encrypted cache
metadata. Missing old-cache facts are Unknown and require Sync before creation.
Authenticated payload marker 6 prevents older readers or downgraded headers from
silently treating these snapshots as older formats. Cryptographic cache roles 1/2/3
are unchanged. Personal cloning also checks the current ownership policy; organization
cloning remains gated.

Each new cipher receives a fresh 64-byte AES item key wrapped under User/Org. New
organization ciphers use legacy fields even under an XAES parent, matching the
exact prototype SDK; personal V2 uses its blob format. encryptedFor remains the user
UUID and encryptedByKeyId identifies the parent. Organization writes use
POST /ciphers/create with separate cipher/collectionIds; personal uses POST /ciphers.
The already-transitive bitwarden-api-api 4.0.0 is now a direct exact dependency for
PolicyType; a parsed lockfile comparison confirms every package version is unchanged.

Evidence: checks/organization-create-flow-result.json, produced by
`bun checks/organization-create-flow-verify.js`. A certificate-validated owned HTTPS
server received 37 actual native creates and 38 Sync requests. The backend covered
all eight organization item kinds plus personal creation in four legacy/V2-user ×
AES/XAES-org matrices. The exact packaged prototype WASM decrypted 36 native
ciphertexts. Twelve cache-role groups verified reopen, old-cache Unknown behavior,
previous-reader rejection and authenticated downgrade rejection. Nine original
SDK policy vectors and two actual original Sync/OrganizationData constructor vectors
verify policy and membership derivation; the prior five original collection vectors
and owner-filter vector remain pinned.

One real GPUI process on a private desktop unlocked the owned cache and drew 27
frames. Shipping handlers verified Owner/Collections changes, dirty navigation,
popup closure, empty-selection rejection, actual HTTPS Save/Sync, policy refresh
removing My vault, and Lock clearing draft/data/readiness. Only copied fixtures
disable registry registration, SSH and shared listeners; the final audit reverses
those five adapters and checks the copied shipping bodies against 107 current
source hashes. No real account, user window/settings, registry or trust store changed.

Final gates passed: fmt, all-target/all-feature clippy, 29 existing tests, all binary
builds, rustdoc and shipping --self-test. Existing vendor deprecation and
proc-macro-error2 future-compatibility warnings remain; root clippy passed with
warnings denied. No permanent test was added. The audit preserves 80 SDK hashes,
142 AC headings (original 141 in order) and 35 ordered documentation links.

Organization clone/move/archive, full hierarchy/filter memory, physical input,
all-page pixels/OS accessibility and real-server acceptance remain incomplete.
Existing native org-blob edits preserve blobs while the pinned SDK rewrites them
as fields; this known delta still prevents a full write-parity claim. The monitor
complaint remains unconfirmed against the user's actual launcher; the real saved
geometry was only read, and no running Harbor process was present at inspection.

## Previous organization creation SDK characterization

The prototype's exact npm SDK 0.2.0-main.1277 was downloaded into an owned check
directory, checked against package-lock's SHA-512 integrity, and matched to its
VERSION revision 42c83915711d555a032d577a8f6b05f1efafde8a. Actual packaged WASM
executed four legacy/V2-user × AES/XAES-org matrices. New organization ciphers use
field encryption in this revision, with fresh 64-byte AES cipher keys wrapped by
the organization parent; personal blob selection depends on security version >=2.
The native reference org blobs also decrypted in the actual WASM.

Twelve SDK create calls ran against owned in-memory fetch/repository responses:
POST /ciphers without collections, or POST /ciphers/create with cipher and
collectionIds. Result encryption IDs, repository updates and response decryption
were checked; no socket/live-account request was made. The response fixture sets
Response.url to the intercepted URL because the WASM transport expects a real
response URL; a blank synthetic Response URL had caused a stalled API probe.
The stalled owned process was stopped and the corrected probe completed normally.

Actual source form methods supplied five collection cases and one organization
filter case. Desktop owner options require isMember, enabled and Confirmed;
provider-only access is excluded. New collection options require assigned and
not readOnly, even if manage is true, with source auto-selection/default behavior.
Actual SDK filtering supplied nine OrganizationDataOwnership-policy cases:
User/Custom are subject to policy 5, including Accepted membership; Owner/Admin
and provider contexts are exempt in the tested inputs.

`checks/organization-create-result.json` records the pinned artifact/source
hashes, four crypto matrices, 12 intercepted creates and 15 form/policy vectors.
Source contracts are in the pinned
[SDK encryption policy](https://github.com/bitwarden/sdk-internal/blob/42c83915711d555a032d577a8f6b05f1efafde8a/crates/bitwarden-vault/src/cipher/cipher_client/mod.rs)
and [SDK creation flow](https://github.com/bitwarden/sdk-internal/blob/42c83915711d555a032d577a8f6b05f1efafde8a/crates/bitwarden-vault/src/cipher/cipher_client/create.rs).
No production source, dependency or cache format changed in this checkpoint;
105 source/executable hashes still match the previous six passing root gates,
so those gates were not rerun. The native destination editor/submit guards and
policy/membership cache state still need implementation. The SDK also rewrites
an existing org blob to fields, while current native edits preserve that blob;
this is an explicit unresolved parity difference, not a verified match.

## Previous organization Sync/scope checkpoint

Supported full org ciphers now reach field/blob projection through their actual
Org key. Ready contexts exclude ciphers missing an org key, including Ready(empty);
Unavailable contexts retain non-usable failure views. Failed org ciphertext may
be cached without key metadata under marker 5; usable org records still require
the metadata. Existing read/edit/lifecycle/TOTP guards remain, while organization
creation/clone/move/archive destinations remain gated.

organizations::ScopeDirectory exposes non-authorizing ownership/collection
membership. Desktop/GPUI now navigate All vaults, My vault, organizations and direct
collections, including scoped search/folder candidates/counts. Trash and Archive
span all vaults. Manual scope navigation clears row/batch selection, removed
collections reconcile to their organization, and removed organizations to All.
Lock/account-reset clears the directory and scope. Org creation controls direct
users to My vault until destination creation is implemented.

Directory changes now conservatively invalidate only affected organizations
before projection, including label-only changes, rather than every org. Key
revocation still prunes before persistence. Owned invalid-folder probes confirm
an unrelated org survives an affected-org directory change, and password/shared
reopen does not resurrect revoked views or keys.

Evidence: `checks/organization-scope-result.json` records 48 original cipherInScope
vectors, four original missing-key exclusion vectors, four legacy/V2 × AES/XAES
SDK/Session/Desktop matrices, field/blob Sync and edit preparation, direct
collection membership, global Trash/Archive, password/shared cache restore,
revocation, unavailable/empty contexts and three missing-metadata failure-cache
roles. No HTTP writes were made. The actual GPUI fixture unlocked an owned cache,
called the shipping scope-navigation handler and drew 14 real frames on a private
desktop. It checked scope rows, global Trash/Archive, the creation guard, failure
selection and Lock clearing. Registry registration, SSH and shared listeners were
disabled only in this copied fixture. It did not certify physical input, pixels,
OS accessibility or real server acceptance.

Final gates passed: fmt, all-target/all-feature clippy, 29 existing tests, all
binaries, rustdoc and shipping --self-test (exit 0; OS pipe integration skipped).
The 105 source hashes, executable hash, unchanged lockfile and 80 SDK hashes are
recorded alongside 142 AC headings and 35 ordered documentation links. Five unused
fixture helper warnings and existing vendor/future-compatibility warnings remain;
root clippy is clean. Full collection hierarchy/navigation, scope/filter memory
and organization destination flows remain incomplete. The monitor complaint is
still unconfirmed against the user's launcher; no real user settings were changed.

## Previous per-cipher failure checkpoint

Sync now projects supported ciphers independently. A failed cipher receives the
source `[error: cannot decrypt]` name and an explicit failure flag, retains its
ciphertext, and carries no partly decoded or stale secret. Healthy rows continue.
Malformed/duplicate identifiers still reject the batch. Failed rows deny ordinary,
batch and agent access. GPUI explains the failure in the details panel, and SSH
failure rows have an empty subtitle instead of attempting to parse an empty key.

Authenticated cache payload marker 5 distinguishes these views from previous
readers; crypto roles 1/2/3 stay unchanged. Restore retains failed ciphertext and
skips both blob hydration and legacy URI backfill for failure views. A subsequent
successful Sync clears the failure state.

Owned evidence: `checks/cipher-failure-source-result.json` executes the original
decryptManyLegacy method in four vectors with owned Rx/client/view stubs.
`checks/cipher-failure-probe.log` exercises one healthy and twelve failed rows,
all eight supported kinds, bad envelopes/keys/URIs, late partial decryption,
three cache roles, previous-reader and authenticated-downgrade rejection, restore,
access denial, invalid identifiers and recovery through the existing self-check.
Three generated SDK blob cases also preserve the authenticated item type when
the outer type is wrong, missing or unsupported.
Full Angular/WASM, GUI failure-row rendering and real HTTP mutations remain
unverified. Root gates are recorded in `checks/cipher-failure-gates.json`.
Final result: fmt, all-target/all-feature clippy, 29 existing tests, all binaries
and rustdoc passed. The shipping executable's `--self-test` exited 0 with captured
output; OS pipe integration was explicitly skipped. Final source/executable
hashes, 142 acceptance headings, 35 ordered links and 80 preserved SDK hashes are
recorded in `checks/cipher-failure-result.json`. Six unused owned fixture helpers
and existing vendor deprecation/future-compatibility warnings are outside the
clean root clippy result. No real account, user cache, registry or GUI was changed.

## Previous directory checkpoint

organizations.rs parses organizationsNew with organizations fallback, merges
provider membership without replacing direct metadata, and retains encrypted
Sync collection names, external IDs, role/permission flags, default-user email
and enabled-access-rule metadata. Role/status ABI values are pinned from official
server enum snapshots; policy behavior executes the local prototype classes.

Individual-vault policies preserve Owner/provider inheritance, the explicit
canEditAllCiphers role checks, manage/assigned/readOnly, deletion limits and source
org mismatch ordering. Default collections cannot be renamed/deleted here;
nonempty default-user email blocks name changes even after name-decryption failure.
Collection names use only Org keys. Failed/missing/wrong keys yield visible error
rows retaining flags and the default-email name override. Unknown collection kinds
and nonboolean native flags fail closed rather than copying JS truthiness.

Session and Desktop expose directory views; local/locked Desktop requests return
empty directories. Cache payload marker 4 authenticates the optional directory,
independently of crypto roles 1/2/3. Previous record-only readers reject 4, while
directory-absent snapshots keep their previous marker and remain readable. Foreign
subjects and authenticated directory/marker mismatches are rejected.

Directory changes currently invalidate all retained org views before cipher
projection/persistence, so failed Sync cannot restore stale directory permissions.
This is a conservative intermediate step: per-cipher failure/view projection must
be completed before enabling org Sync. Effective premium is updated at this same
profile boundary; modern premium flags override the legacy fallback.

Org cipher single/batch Trash/Restore/permanent-delete eligibility now uses the
server delete/restore flags separately from edit; absent org permissions deny.
Selection permits eligible org rows, while folder-move/archive stay individually
gated. organizationUseTotp grants the source per-item entitlement together with
existing key/partial/viewPassword/reprompt guards. No org HTTP writes are executed.

Owned source/model probes cover 20 collection/role policies, four metadata merges,
three failed-name projections and four original billing predicates (31 vectors).
Actual SDK crypto exercises six collection rows in each legacy/V2 × AES/XAES
matrix; Session probes cover password/shared/Desktop restore, Lock, lifecycle
request preparation, TOTP, premium precedence and directory changes before a bad
cipher. Codec/cache regressions remain separate; org rows are injected only in
the fixture because shipping Sync still skips them. Full WASM/Angular, GUI,
real accounts, destination writes and full org acceptance remain unproved.

Final code passes fmt --check, clippy all-targets/all-features with -D warnings,
all 29 existing tests, build --bins and doc --no-deps (locked/offline where
applicable). Directory and Session each pass four legacy/V2 × AES/XAES matrices;
the 96 scoped-codec cases and nine cache-role compatibility groups also pass.
All 104 shipping/fixture source bodies match apart from appended hooks. Five
production files changed: lib.rs, organizations.rs, server.rs, server_cache.rs
and desktop.rs. Cargo.lock, the 80 SDK source/adaptation hashes, 141 original AC
keys plus the organization AC (142 total), and 35 ordered docs links are preserved.
No permanent tests were added. Existing vendor/future SDK warnings remain; two
unused helpers in the owned probe do not affect the clean root clippy gate.

Evidence: checks/organization-directory-result.json,
checks/organization-directory-20261208/probe-result.json,
checks/organization-directory-20261208/source-result.json and gates.json.

# Prior organization scoped field/blob codec — 2026-12-08

The existing V2 key/blob primitives now live in a shared Scope holding an explicit
User or Organization parent slot. Public Account APIs still delegate to User;
KeyContext exposes only installed organization scopes. The same projection/reseal
path validates both source and projected ownership, rejects partial/malformed keys,
and checks existing item-key material before an ordinary edit. This preserves
parent fallback and attachment wrapping without allowing a silent owner/rekey.

Session cache restore dispatches org records through Org scope even for legacy
users. Edit preparation reseals existing blobs as blobs and keeps existing org
field-format records as fields. encryptedFor uses the user UUID (including cached
password restores); encryptedByKeyId uses the parent key ID. Org edit defaults
false unless explicitly true, retaining personal legacy-null compatibility.
Malformed nonboolean org edit flags are denied. Sync still skips org rows: this
is not organization UI, collection authorization or server-write acceptance.

Org-record snapshots now use authenticated payload_version=3; metadata-only
snapshots keep 2 and old personal records keep no marker. Cryptographic roles
1/2/3 are independent. Org records without encrypted key metadata and validly
authenticated org records mislabeled as version 2 are rejected. A copied,
hash-bound previous metadata-only Header parser/validator rejects version 3;
old/personal metadata-only cases still reopen. Removing all org raw records permits
marker 2 at the next normal write. Existing pending and v1 backup rules remain.

Owned SDK reference Payload types independently generate/open VaultItem envelopes
through the installed DataEnvelope API. Ninety-six projection/edit/reseal cases
cover eight kinds, wrapped-item and parent-fallback variants, four legacy/V2 ×
AES/XAES org matrices and personal public-Account regressions. They preserve
unknown content, passkey scalars, URI checksums, password-history dates and
attachment keys; reject wrong owner, namespace, version, authenticated schema,
unplanned rekey and corrupt blobs without legacy-field fallback. Four injected
Session matrices cover edit preparation, default/hidden permissions and password/
shared blob restore. Three-role metadata and org-marker suites are separate.

Fifteen original TS vectors execute actual BaseResponse, CipherResponse,
CipherPermissionsApi, CipherRequest and enums for request metadata, edit/view
defaults and partialData. This does not execute the full original WASM encryption
policy, Angular, GPUI, real accounts or HTTP writes. SDK new-org format selection,
collections, create/clone/move/lifecycle flows and full authorization remain open.

Final code passes fmt --check, clippy all-targets/all-features with -D warnings,
all 29 existing tests, build --bins and doc --no-deps (locked/offline where
applicable). All 103 shipping/fixture source bodies match apart from appended
probe hooks. Five production files changed: v2_crypto.rs, server_blob.rs,
server_org.rs, server.rs and server_cache.rs. Cargo.lock, the 80 SDK source/
adaptation hashes, 141 original AC keys plus the organization AC (142 total),
and all 35 ordered docs links are preserved. Existing vendor deprecation and
proc-macro-error2 future warnings remain. No permanent tests were added.

Evidence: checks/organization-blob-result.json,
checks/organization-blob-20261208/probe-result.json,
checks/organization-blob-20261208/source-result.json and gates.json.

# Prior organization fresh SDK contexts — 2026-12-08

Shipping KeyContext now builds a new SDK Client from encrypted V1/V2 user state
for each Sync or password/shared cache restore. Direct wrappers are parsed at the
SDK stage; provider RSA keys unwrap provider organization keys, which are rewrapped
to the user's public key before SDK installation. Missing private state is
Unavailable, conversion failure is Unavailable with a bounded logged reason, and
successful empty membership is Ready(empty). SDK parsing/installation failure
returns before replacing the previous published context or encrypted metadata.

After validated installation, Sync publishes membership, prunes old org raw/data
views that have no usable key, and persists changed metadata/pruned views before
cipher projection. Unchanged membership skips this extra write. A later
cipher error therefore cannot preserve revoked org data across password/shared
restart. Session item-key/access helpers use Organization slots and reject missing,
foreign or malformed wrappers without a User fallback. The existing account-state
parser is shared; no SDK/vendor/dependency/cache-format change was needed here.

Owned console probes exercise four context matrices and four Session matrices:
actual AES/V1 and XAES/signed-V2 accounts crossed with AES/XAES organization keys.
They check direct/provider/item-key roundtrips, wrong/missing organization and
User-wrapper rejection, fresh empty stores, unavailable/private/provider cases,
failed SDK batches retaining published context/metadata/cache, password/shared
reconstruction and revocation persisted before a deliberately bad personal cipher.
The revoked org raw/decrypted row is an owned fixture injection: shipping Sync
still skips org ciphers, so this does not certify organization views or mutations.
The prior three-role metadata/cache compatibility/failure probe is also reused.

An initial unconditional preprojection write failed the existing reprompt/cache
regression: a held v1 cache writer rewrote a cache after another opener had
upgraded it, so the original legacy backup correctly blocked the next upgrade.
The fix limits early persistence to changed metadata or pruned org data; backup
checks and existing assertions remain intact. An initial clippy type-complexity
failure was resolved with a named ConvertedKeys result, without suppressing lint.

The final code passes all five root gates (fmt, clippy with -D warnings, all 29
existing tests, build --bins and doc --no-deps). The previously failing reprompt
test also passes in isolation. Shipping/fixture source-body hashes match for all
103 source files; only server.rs, server_org.rs and v2_crypto.rs changed from the
metadata checkpoint. Cargo.lock and all 80 preserved SDK/adaptation hashes are
unchanged. The 141 original AC keys plus the organization AC (142 total) and all
35 ordered documentation links remain. Existing vendor/future SDK warnings remain.

Evidence: checks/organization-context-result.json,
checks/organization-context-20261208/probe-result.json,
checks/organization-context-20261208/gates.json and reprompt-regression.log.
No GUI, network,
real account, registry, installed app or user cache was touched. Blob projection,
collection policies/permissions, writes and GPUI remain required for full acceptance.

# Prior organization encrypted metadata/cache — 2026-12-08

Shipping server_org.rs now retains encrypted token account/private-key metadata,
UUID-bound direct/provider organization maps and provider wrappers. Sync stages
the metadata beside its existing data commit. The module validates types, UUIDs,
per-key/total bounds and account binding without interpreting encrypted strings
as verified keys. Source EncString accepts malformed strings into its wrapper;
SDK conversion/initialization error semantics remain a subsequent integration.

Snapshots carry this metadata only inside their existing encrypted payload.
An optional authenticated header payload_version=2 distinguishes the extension
without changing cache-role versions 1/2/3. Legacy records omit both fields; new
readers reopen them without rewriting. The copied original strict Header parser
accepts old records and rejects new headers. No user cache was opened or migrated.

Console-only owned probes cover five metadata groups, all three cache roles and
real Session.apply_sync/persist/unlock_saved/shared restore. They check provider
override, nullable keys, empty revocation across restart, wrong account/type/size,
encrypted metadata roundtrip, future/tampered/authenticated-but-inconsistent
payload markers, old-read stability and pending-file retention. Synthetic wrapper
markers characterize metadata only; the SDK crypto matrices below remain separate.
No GUI, real account, registry, installed app or user placement was touched.

Five root gates pass: fmt --check, clippy all-targets/all-features -D warnings,
29 existing tests, build --bins and doc --no-deps, all locked/offline where applicable.
The console fixture preserves all 103 shipping source bodies except appended
probe hooks, and all 80 SDK source/adaptation hashes plus Cargo.lock are unchanged.
The prior 141 ordered AC keys remain with the organization AC (142 total), and
all 35 ordered documentation links resolve. Vendor deprecation and future
proc-macro-error2 warnings remain; no permanent tests were added.

Evidence: checks/organization-metadata-20261208/probe-result.json,
checks/organization-metadata-20261208/gates.json and checks/organization-metadata-result.json.
Organization ciphers are still skipped. Fresh SDK context, blob/field scoping,
collection permissions/writes and GPUI remain required before org acceptance.

# Prior organization crypto/source characterization — 2026-12-08

This checkpoint prepares the full organization/collection port. Shipping Sync still
skips organization ciphers; no organization UI, cache metadata or mutations are
enabled here. All 102 shipping source files, the dependency lock and shipping
executable match the preceding folder-keyboard checkpoint. Its five root gates
were not rerun for this probe-only/docs change; hashes were rechecked instead.

The owned SDK-only probe compiles with the existing locked/offline dependencies
and creates its own account/RSA/key material in memory. Four matrices use actual
legacy AES/V1 and XAES/signed-V2 account state crossed with AES/XAES organization
keys. The probe checks the generated account/key algorithm rather than trusting
its matrix label. It verifies organization-key roundtrip, per-item wrapping and
field decrypt, wrong organization/user/provider and user-key-fallback rejection,
provider RSA→symmetric organization unwrap→user RSA rewrap, membership replacement,
failed batches and fresh-context isolation. Provider keys in this probe are AES;
the generated asymmetric wire format is RSA-OAEP-SHA1. Other wire formats and vault
blob/collection authorization are not certified by these matrices.

Two installed SDK behaviors are reproduced, not patched: initialize_org_crypto
with an empty vector leaves old organization slots in the same store; a batch
with a valid key followed by a corrupt key returns error after installing the
first key/removing previous slots. Therefore key-store presence alone is not a
membership decision, and a failed initialization cannot be published as a fresh
complete context. Nonempty successful replacement drops omitted organization
keys, while a fresh client has no prior membership.

Thirteen original TypeScript vectors execute KeyService.setOrgKeys,
buildSdkOrgKeys, toUserEncryptedOrgKeys, toSdkOrgKeys, the encrypted-organization-key
domain classes and CipherService.excludeCiphersMissingOrgKey. Observable/state/
crypto/SDK services are owned stubs; real cryptography is checked separately above.
Cases prove null/unavailable keys differ from ready empty membership, provider
conversion/skipping, provider-over-direct ID overwrite, SDK-before-state ordering,
conversion-failure persistence and absence of a state update after an SDK error.
These do not execute Angular or demonstrate end-to-end organization access.

AC-vault-organization-keys is newly documented as pending native acceptance.
The old 141 ordered AC keys/35 links remain, giving 142 current AC headings. Source
permission-model inspection also records edit=false, viewPassword=true when
missing/null, and delete/restore=false without permissions; the existing personal
permission(null) compatibility fallback must not become an organization policy.

Evidence: checks/organization-crypto-result.json and probe-result.json,
source-result.json, main.rs and source.js under checks/organization-crypto-20261208.
The finalizer rechecks source/installed-SDK hashes, 79 preserved vendor files/one
adaptation record, lock and unchanged shipping code/executable. No permanent tests,
new dependency, network request, real account, user settings, GUI or installed
state were used. The owned keys/plaintext are not written or logged. Cache reader/
writer staging, organization key contexts, per-cipher failure behavior, scoped
GPUI, permissions and permitted mutations remain required implementation work.

# My folders filter tree keyboard — 2026-12-08

The folder filter renderer moved from gpui_preview.rs to gpui_folder_filter.rs.
Rendering and key handlers share the existing folder projection/counts. A per-open
Entity owns stable row focus handles/subscriptions and an ID/position cursor.
There is one tree Tab stop; Arrow/Home/End move focus and scroll without selecting,
Left/Right expand/collapse or visit a parent/direct child, Enter/Space call the
existing subtree selector, and * expands sibling groups. Clear is now a footer
shown for a nonempty selection and restores row/search focus. Closing clears the
option query; reopen and Lock reset the per-menu focus state. Existing schema,
core folder matching/selection, vault operations and dependencies are unchanged.

- Five actual GPUI processes create/unlock owned encrypted local vaults, seed 85
  folders and three notes, render actual scenes/dispatch trees and dispatch keys.
  All five selected processes exit normally.
- Twenty-five native key steps compare focus/expansion and non-selection with the
  original FilterTreeComponent.onKeydown method executed through Bun. Four more
  original activeIndex vectors check identity, old-position, first-row and empty
  fallback. The owner/row/DOM functions are owned stubs; Angular is not executed.
- Native cases cover Tab entry, boundaries, offscreen scrolling, parent/child and
  sibling expansion, Space/Enter subtree/partial/unfiled selection, Clear focus,
  search and empty results, identity fallback after Tab, forced search expansion,
  unavailable selected-row removal, Escape/reopen and Lock cleanup.
- Clear with no rows is verified by entering a character into the real option
  input after the footer disappears. With a real new-item editor present, forced
  row key attempts cannot change the folder selection/expansion or encrypted
  vault bytes; Ctrl+L still closes the menu and clears its state.
- A private desktop has no normal OS activation. The fixture posts WM_ACTIVATE
  only to its own HWND so GPUI delivers its real focus subscriptions. This is an
  activation-event adapter, not physical-window or hardware-focus certification.
  Diagnostic reads after Lock avoid calling the deliberately closed backend.
- All 102 shipping source bodies are compared to fixture copies after reversing
  three adapters and stripping diagnostics. Only gpui_preview.rs and the new
  gpui_folder_filter.rs change from the previous source checkpoint. Core folders,
  the dependency lock, assets and all 79 SDK files/one adaptation record retain
  their hashes. The 141 ordered AC headings and 35 doc links remain unchanged.
- fmt, strict Clippy, all 29 existing tests, all four binaries and rustdoc pass.
  Existing vendor deprecation and dependency future-compatibility warnings remain.
  No permanent tests or new dependencies were added.

Evidence: checks/folder-keyboard-result.json and tree-result.json/gates.json under
checks/folder-keyboard-20261208. The finalizer also executes the source active-index
vectors and checks source hashes. No user window/settings/clipboard, installed
browser/Bitwarden listener, registry or physical input was used. Presentation
pixels, platform ARIA/accessibility, flat-sidebar/global keyboard and full app
parity remain unverified or unfinished. The user-launcher identity question for
the monitor complaint remains open; this tree change makes no claim about it.

# Placement metadata failures no longer stop native startup — 2026-12-08

window_state::application_path previously decoded/migrated geometry before GPUI
opened. Two retained before-fix private-desktop processes exit 1 with Invalid
window settings and no UI for corrupt shared or legacy data. The native port now
resolves the shared location separately, migrates/restores inside the window error
boundary and shows a dedicated window_notice. This notice survives normal auth
errors, fake-vault unlock and Lock. The move observer/final close save run only
when the shared location exists. The original draft/commit close guards remain.

Pending reads and no-op saves now reject the retained pending file before reading
or replacing primary metadata. Invalid/oversized/overflow/pending data stays in
place. Relative/missing LOCALAPPDATA or a directory-creation failure opens a usable
window with an unavailable notice rather than returning before UI. The existing
version-1 geometry and portable vault/account paths are unchanged. The capture
constructor independently resolves its sidecar path and no longer decodes geometry.

Current retained evidence: checks/window-startup-result.json, before-result.json,
startup-result.json, native-result.json, settings-close-result.json and gates.json
under checks/window-startup-20261208, plus checks/window-startup-position-result.json.

- Before: two expected exit-1 processes reproduce the actual pre-UI failure; original
  bytes and before source/binary hashes remain available.
- After: ten startup variants and five core groups pass in twelve processes:
  corrupt shared/legacy, oversized, overflow, pending with/without primary,
  relative/missing/file LOCALAPPDATA, valid legacy migration and shared precedence.
  Fake local vault create/unlock remains usable; warnings survive Lock; geometry
  files are retained and independently confirmed capture changes still work.
- Geometry: four groups/eight processes still preserve DISPLAY2 with negative y,
  normal x/y/w/h, observer save, close before debounce, cross-directory relaunch,
  minimized close and maximized close with normal restore bounds.
- Capture: six groups/twelve processes (including one storage probe) repeat the
  prior confirmation, timeout, Escape/Lock/Settings-close, restart/global account,
  invalid/pending and deny-delete failure/rollback/retry checks after the locator
  refactor. Readback uses actual Windows affinity, not a replacement implementation.
- All 32 selected after-fix processes exit normally. Five root gates pass and all
  29 existing tests pass. No permanent tests added. The finalizer compares all
  101 shipping source bodies with the fixture after reversing three adapters,
  checks the unchanged close-guard body, dependency lock, assets, 79 SDK files plus
  one adaptation record, and 141 ordered AC headings/35 ordered doc links.
- An initial after-fix fixture run had an incorrectly escaped display-name literal;
  its nine earlier variants passed, and the name assertion failed before migration.
  Regenerating the fixture restored the native display literal; the complete final
  run passes. No product code was changed for that harness failure.

No user metadata/window, real clipboard, installed browser/Bitwarden IPC listener,
registry or physical input was used. Private-desktop state/scene checks do not
certify presentation pixels, all-page keyboard/platform accessibility or real
server/original Electron parity. The user's actual launcher path is still unknown;
this proven startup defect does not establish the cause of their monitor complaint.
Historical missing-artifact caveats in the earlier checkpoint remain applicable.

# Windows capture preference and monitor reopen — 2026-12-08

Current retained evidence is checks/screen-capture-result.json and
checks/window-position-result.json. Earlier checks/ and target/ disappeared from
the workspace during this session, for an unknown reason. Historical results
below remain a record of past runs; missing files are not current retained proof.
The source tree, Cargo.lock and SDK hash manifest survived. This checkpoint
rebuilt the native fixture, shipping executables and all five root gates.

Windows App preferences now contains the source Allow screenshots checkbox.
Missing settings allow capture. Unchecking applies protection to the own HWND and
opens the source-style OK-only confirmation for ten seconds. Enter confirms;
Escape, timeout, Lock or Settings close restores allowance. Process close during
preview retains the last confirmed on-disk preference. The native port commits
protection only after OK, whereas the source writes true before its confirmation.
Allowing capture commits immediately. Metadata is bounded/versioned, shared across
accounts and builds in LOCALAPPDATA/Harbor Vault, locked and atomically replaced.
Invalid/pending metadata is retained and disables the unavailable control. A failed
confirmation save rolls back the native preview and reports the error. The final
UI puts this error directly beneath Allow screenshots inside the Settings panel,
while retaining the startup/main-page notice. The failure fixture draws the real
GPUI scene with that error present; this does not certify presentation pixels.

- Source method/default execution: four original method vectors with owned
  dialog/Rx stubs; default false and the 10000 ms deadline. Four original TS/HTML
  file hashes recorded. This does not execute Angular or Electron.
- Native: six scenario groups, eleven actual GPUI processes and one storage probe.
  Real GetWindowDisplayAffinity returns 0/17; actual GPUI Enter/Escape, real
  ten-second timeout, Lock, unconfirmed-close restart, confirmed cross-directory
  restart/global account scope, deny-delete rename failure/rollback/retry and
  invalid/pending retention pass. An additional Settings-close preview/reopen
  confirmation case passes. Five storage groups include competing writers.
- Geometry: four groups/eight additional GPUI processes pass on actual DISPLAY2,
  including negative y, observer save, immediate close before debounce, another
  executable directory, minimized close and maximized close with normal bounds.
  Expected normal (2605,-709,1350,1100), then (2630,-684,1325,1075), is restored.
  Native moves are sent from a worker outside the GPUI update borrow, so native
  move/resize callbacks run as they do for external window movement. The initial
  in-update fixture attempt missed these callbacks and is not a product failure.
- The account-navigation fixture first requested Add while Settings was open;
  the existing guard correctly refused. The final fixture closes Settings before
  the successful Add. No navigation guard was weakened.
- Five root gates pass: fmt, strict all-target/all-feature Clippy, 29 existing
  tests, all four binaries, and no-dependency rustdoc. Existing vendor deprecation
  and dependency future-compatibility warnings remain. No permanent tests added.
- Shipping source bodies are compared with fixture copies after reversing three
  adapters and stripping observations; all 79 preserved SDK files, dependency lock,
  141 ordered AC headings and 35 ordered documentation links are checked.

No user settings/window, real clipboard, installed browser/Bitwarden listener,
registry or physical input was used. Affinity readback is not a capture-pixel or
all-recorder guarantee; see Microsoft's SetWindowDisplayAffinity documentation.
The user's monitor complaint remains unresolved against their actual launcher:
the real shared file still dates from Dec 7 10:33, and its executable/shortcut path
has been requested. The shipping current geometry code was not changed because
these isolated reproductions preserve position. Full parity remains unfinished.

# Native keyboard navigation of virtual vault rows

gpui_item_keyboard.rs resolves the cursor by item ID against the current filtered
and ranked table rows. Arrow/Home/End move and scroll without opening details;
Enter uses original selection/reprompt, and Space shares the checkbox's live
permission and 500-item selection boundary. Cursor state is reconciled on query/
data changes and reset on Lock/account navigation. Native row controls retain
their own Enter/Space through an excluded row context in the list bindings.

The owned native fixture draws real GPUI scenes/dispatch trees before key actions.
Navigation and Space use the public GPUI keystroke dispatcher. Enter goes through
the owned window's native WM_KEYDOWN path because dispatch_keystroke simulates an
IME newline; Enter/Space releases use owned WM_KEYUP with a root acknowledgement
after the event and scene draw. No-focus batches have no control release callback
to wait for. These adapters are observations/input delivery, not replacement
keyboard handlers. All copied shipping source bodies are compared after reversing
the fixture adapters. No user window, physical input or installed browser is used.

Cases exercise 502 items per account, offscreen boundaries, original row controls,
empty/failed search, selection of 501 eligible items with the 500 cap, a denied
policy row, real password reprompt and same-ID account/Lock reset. All ten cases
pass for legacy/V2, including over 1,000 dispatched key presses and scene frames
in each batch-cap case. Ten pending-state guard regressions also pass; all forty
selected successful processes exit normally. Existing tests: 29 pass; fmt,
clippy, build and doc pass. Original SDK 79 files and dependency versions remain.
Evidence: checks/item-keyboard-result.json. Scene/layout/event verification does
not claim presentation pixels, all-page keyboard or platform screen-reader parity.

# Previous checkpoint: account navigation with confirmation or pending edits

The shared VaultUi.navigate guard now includes Delete and Archive confirmation.
Two actual before-fix GPUI cases reproduce switching B to A and clearing the
confirmation while its native dialog was open. The only product change is two
conditions in gpui_preview.rs; all callers of navigate keep their existing guards.
The before executable and failure probes are retained for comparison.

Ten actual GPUI/WASM/proxy cases pass for legacy/V2 keys: Delete, Archive, unsaved
item edits, Settings and password hint. Each calls the production Switch and Add
handlers, verifies no job/account/data/order change and preservation of the pending
state, then explicitly cancels/discards owned input and successfully navigates to A.
Delete/Archive/Settings use actual native component dialogs, and edits use the real
editor model. The fixture supplies non-reprompt owned items so item permission and
verification are established before opening these dialogs. No Delete/Archive write
is submitted. Programmatic handler calls prove the guard/state behavior, without
physical clicking or a claim that all dialog pixels were painted on the private
desktop. Password hint covers one pending-auth branch; other auth/modal states
and the separate unsafe full-runtime restart remain outside this evidence.

Evidence: checks/account-guards-result.json. Ten guard cases and fourteen prior
manual-navigation cases pass against source-matched native fixtures; all fifty
selected successful processes exit normally. Existing tests: 29 pass; fmt,
clippy, build and doc also pass. All 79 preserved SDK sources and dependencies
are unchanged. Two before-fix failures retain their own diagnostics and executable.

# Previous checkpoint: manual account switching and Add account

Fourteen actual private-desktop GPUI/WASM/proxy cases pass: legacy/V2 keys each
exercise manual A/B navigation with a held remote Lock and unchanged SDK revision,
background shared Unlock, full Sync HTTP 503, cancelled navigation, corrupt MRU
metadata, five-account admission and Add/local-vault use. Two fresh processes also
read back the actual persisted MRU/startup identity. The original twelve GPUI
retirement cases and ten core/WASM regressions pass against the current bodies.
Evidence: checks/manual-switch-result.json; detailed manual-switch-20261208
gpui/regression/single results and manual-switch-retirement-20261208 GPUI results.

The native popover shows email, server hostname and Locked/Unlocked state. Central
navigation parks the previous keys with their inactivity/suppression, clears the
old contents when the worker borrows Desktop, and routes from the returned actual
identity. Unlocked remote targets perform full Sync; HTTP failure retains the
selected unlocked target and exposes the status. Cancel locks the actual target,
without locking the parked source or synthesizing a new navigation Unlock.

Identity-only account-order metadata is bounded, locked and atomically replaced;
corrupt/pending records are retained with a visible warning. Capacity counts actual
known authenticated contexts and in-memory identities, allows existing accounts,
and rejects a sixth account before password/SSO/device/signup IO. Local vaults do
not consume that server-account allowance. Original TS capacity/sort function
bodies execute separately in source-result.json; Angular/router are not executed.

Production bodies are compared to both copied native fixtures. All 79 preserved
SDK source hashes and root dependency versions are unchanged. Fixture profiles
use hard links to their completed native binaries to avoid repeated large copies.
No installed browser, registry, physical input or user vault/clipboard was used.
Native frames prove rendering/lifecycle for these cases; whole-app pixel/a11y,
custom profile avatars and runtime dirty-editor/modal/pending-auth switch guards
remain unproved. Full-runtime replacement with a held remote Lock remains unsafe;
the existing restart guard stays. All 29 existing tests and five root gates pass.
An initial test build overlapped an owned proxy process and failed with Windows
Access denied; tests-binary-in-use.log retains that failure. After the GUI/proxy
processes exited, tests/build/doc passed without changing production code.

# Previous checkpoint: GPUI scoped sign-out and retained-session navigation

GPUI attaches its current typed sharing controller before dispatching a backend
worker. DesktopVault.sign_out derives the identity from the actual open session,
retires that peer, then deletes account records. Explicit and server-triggered
sign-out use the same boundary. A cleanup/retirement failure locks the current
server session and returns the real error; other retained sessions remain. Closed
controllers can retire safely without a new live queue. GPUI clears the closed
session on failure and does not report deletion success or restart all peers.

The production poller now binds inactive unlocked remote identities. Saved-account
selection reuses a retained session through SwitchAccount, without suspending its
peer or publishing a manual Unlock. A cancelled restore locks the actual restored
identity. Normal cache/password/SSO unlock paths retain their actual-auth behavior.
Preferences, timeout and account refresh handling include the navigation job.
Automatic runtime replacement is blocked around retained remote sessions.

Evidence: checks/gpui-retirement-result.json. Twelve private-desktop GPUI windows
connect to the actual proxy and original SDK WASM with legacy/V2 keys, covering:

- Explicit and negative-server-revision sign-out of B while A's received Lock is
  persisted/held. The actual saved-account path restores A, keeps its revision and
  timestamp, and sends no new Unlock during a full SDK retry interval. Releasing
  the request uses the original SharedApply job and clears A's actual UI session.
- A real Windows handle allowing read/write but denying deletion makes B cleanup
  fail. B's cache/context remain, its UI contents/session are cleared, the error is
  visible, and the held A Lock still applies through the unchanged runtime.
- Sharing stops while B's original revision worker holds Desktop. The UI closes
  that runtime, refuses replacement around retained A, then the worker deletes B
  through its attached closed controller. A is restored locally with sharing still
  unavailable. This case has no queued A remote Lock; generic recovery of such a
  Lock remains the separate unresolved issue below.
- Cancellation while the actual retained-navigation worker is held publishes Lock
  for the restored A identity, drops its memory keys, and reaches the browser SDK.
- Controlled inactive age and an owned focus message let the original GPUI timer
  expire A while B's original revision worker owns Desktop. A-only Lock reaches the
  browser; B's displayed/returned data and runtime remain intact. This uses the
  production retained binding, with no binding adapter.

Eight non-stopped/non-expiry cases then unlock A through its actual password cache;
the browser observes a fresh genuine Unlock. Only the initial two password logins
hit token endpoints. Ten previous core/WASM multi/single-account cases also pass.
All 44 selected processes exit normally, with 29 existing tests and five root gates.
Dependencies and all 79 preserved SDK source hashes are unchanged; exact fixture
body comparison and docs AC/link baseline are recorded in the result artifact.

The fixture seeds the initial real logins/SDK announcement, holds incoming requests
or navigation/revision workers, and adds observations. SSH listening is disabled
only in the copied GUI fixture. Each GUI profile lacks a sibling proxy, so browser
registration fails before registry IO; the test launches the real proxy externally
with the owned profile. No installed browser, live registry, physical input, user
SSH/clipboard content, pixel/a11y or long-idle/sleep proof is claimed. Full manual
Switch/add-account retention, source statuses/order/MRU/max-five and automatic SSO
composition remain unfinished. Native render/timer progress proves lifecycle and
data behavior for these cases, rather than the entire visual design.

# Account-scoped original SDK peer lifetimes

Current production runtime owns up to five original SDK peer lifetimes on the
same encrypted renderer client. Binding changes/pause preserve each peer's recorded
state. Explicit Control.forget_account revokes the target's generation/destinations,
fences its timestamp IO and cancels only its callbacks/SDK tasks. It must precede
deleting that account's protected records. Rebinding after logout creates a fresh
peer; a mere navigation does not publish manual Unlock. Protected UUID replacement
also retires the old peer. Stale config/metadata errors are checked against the
current lifecycle before they can stop an unrelated account.

checks/account-peer-result.json is the final source/SDK/dependency/docs/gates
artifact. Four original WASM/actual proxy/runtime/Desktop cases exercise legacy/V2
keys and foreground/inactive B Lock held across actual A sign-out. They retain B's
request, timestamp, revision and live configuration; do not manufacture B Unlock;
reject A's old key while logged out; and reopen A through actual password login.
The copied fixture directly checks retired callback catalog/URL/timestamp/Lock
behavior and unchanged storage, using the production cancellation/IO fence.

Two prior multi-account, eight single-account, ten expiry and eight background
Unlock cases also pass: 32 original WASM cases / 64 successful owned processes.
Expiry storage failure still invokes the genuine SDK callback and dedicated stop
notice. A regression initially exposed loss of a remembered UUID across unbind;
the corrected runtime reuses that peer and the original assertions pass unchanged.

The protected-context catalog has a new non-secret account-contexts.lock sidecar.
Save/forget/enumeration acquire it before per-account locks, so membership cannot
change halfway through enumeration. Two controlled native cases before the fix
produce Account context disappeared; two after the fix prove the catalog lock is
held, logout waits, the old snapshot has both accounts and the next has only B.
The fixture pauses immediately before the actual load call; data validation and
production load/save/forget bodies remain intact. It uses owned DPAPI records.

All 68 processes selected for the final evidence exit normally. Copied production
bodies match after declared owned TLS, seed/probe helpers and one fixture-only
catalog error trace. Original SDK source hashes remain exact (79 files). The
direct bitwarden-threading 4.0.0 dependency was already in Cargo.lock; every other
resolved package is unchanged. Root gates are recorded alongside 29 existing tests.

This checkpoint changes runtime/driver/context IO, not GPUI sign-out/switcher wiring.
No current GPUI, installed browser, real registry, full restart reattachment or
instant SDK key-zeroization proof is claimed. Scoped cancellation prevents future
driver IO and clears destinations; SDK-owned task/key drops follow its unchanged
cancellation lifecycle. A full close/start with retained open sessions remains the
reproduced unsafe strategy below. Older failed fixture diagnostics are retained;
the final result uses only the fresh successful orchestration.

# Held received Lock across runtime replacement — diagnostic

checks/restart-held-lock-result.json verifies four actual original WASM/proxy/
Runtime/Driver/Desktop cases: legacy/V2 keys, each with quiet rebind and with a
manual Unlock synthesized from an existing open session. Account B's received
Lock is persisted before the real request is held. After close, that old request
is rejected; the new Runtime binds A/B while the same Desktop still owns B's keys.

Quiet replacement reports Locked to the browser while Desktop B remains open.
Reannouncing B's existing snapshot makes the actual browser SDK invoke Unlock,
with no fresh password/shared unlock of Desktop. Neither is correct reattachment.
Each case observes encrypted peer-state exchange and another 6.2 seconds, including
the production five-second retry interval. This bounds the observation; it does not
prove permanent loss for every schedule. Inactive A remains retained in each case.

All twelve owned processes exit normally. Copied product bodies match after the
declared owned TLS and appended seed/probe helpers; every root source matches the
inactive-timeout checkpoint, and all 79 preserved SDK sources remain exact. No
product fix, real browser/registry access or full GPUI restart/switcher proof is
claimed. Root checks were not repeated because product sources/dependencies did
not change; the copied integration executable was compiled and run. This evidence
blocks global runtime replacement as a retained-session implementation strategy.

# Inactive timeout and account-scoped Lock publication

GPUI now retains the existing non-secret expiry capability independently of its
backend worker. The original timer drops expired inactive sessions using the
existing focus/suppression/numeric policy and publishes Lock for each bound remote
identity. Backend replacement refreshes that capability. Foreground data stays
intact. The driver invalidates only the expired account's queued actions while
preserving its live gate; the controller neither selects another foreground nor
adds an account/UUID. Its expiry event records Lock even for a paused binding,
while newer lifecycle revisions supersede stale events.

Evidence: checks/inactive-timeout-20261208/runtime-result.json, single-result.json
and gpui-result.json. Final source/SDK/dependency/docs/gates:
checks/inactive-timeout-result.json. Ten original WASM/actual proxy/runtime cases
cover normal expiry, a held old request, suppression, paused binding and failed
timestamp persistence for legacy/V2 keys. They check focused retention, a worker
lease, foreground B remaining open, A-only generation revocation, no unnecessary
configuration fetch, scoped Lock publication and failure without a false B Lock.
The storage notice avoids claiming the vault was unchanged after local expiry.
Eight previous single-account WASM regressions also pass.

Two actual isolated GPUI lifecycles execute the production timer and worker code.
An owned focus message and backdated inactive metadata avoid physical input and
five-minute waits. While the worker still owns Desktop, the timer removes A,
records its Lock, continues ticking and retains B's data. The worker returns with
B intact and the original close callback exits normally. A fixture-only retained
binding adapter supplies A alongside B; production account-switcher wiring is
still pending. The SSH listener is disabled only in the copied fixture. No sibling
proxy is supplied to the GUI cases, so browser registration fails at the existing
missing-proxy preflight; no live registry/installed browser is used.

All 38 owned processes exit normally. Source bodies match after removing declared
TLS, metadata/input/render/retained-binding/age adapters. This does not prove full
switcher UI, configured remote timeout policies, restart with held Lock, lifecycle
revision exhaustion or capability refresh after a worker panic. Those remain
separate from the passing ordinary timer/worker paths. No SDK/wire/cache format,
dependency or permanent test change.

# Background Unlock without foreground navigation

Desktop now tracks its selected route as non-secret memory, separately from
startup-file writes and the currently open session. Actual open/switch and valid
password/SSO/device/cache entry points update that route. A validated shared action
for another account restores only an inactive session, without replacing the
foreground vault, clearing its reprompt/search state, changing startup preferences
or consuming another pending SSO flow. Background Lock/suppression stay scoped to
that account, including the already-locked case.

Evidence: checks/background-unlock-20261208/runtime-result.json and single-result.json;
final source/SDK/dependency/docs/gates: checks/background-unlock-result.json.
Eight actual original-WASM/real-proxy cases cover legacy and V2 keys with cache,
fresh password-backed SSO, no-master Connector and a live-gate change while the
background account's Sync is held. The stale Sync result is rejected before cache
or memory insertion. Wrong keys cannot replace the foreground or trigger online
fallback from an existing snapshot; no-master receipt creates no password cache.
Every case continues through unlocked/locked foreground, login, populated local
vault and another pending SSO account. Item IDs, reprompt, startup identity and the
pending step are checked. Eight prior single-account password/no-master/stale/
storage cases also pass; all 32 owned processes exit normally.

Production bodies remain intact in the copied fixture except an owned TLS root;
typed seed helpers and read-only runtime/request observers are appended. Initial
automatic Connector unlock is skipped only in the no-master seed, preserving the
production shared-grant/profile/crypto/Sync path. Token/profile ciphertext is reused
exactly. The original SDK can retry a rejected key, so the fixture correlates each
receipt by target account and an expected-key boolean without printing the key.
The initial token mismatch and uncorrelated-event failures remain diagnostic
artifacts; the final passing run uses these explicit correlations.

The existing-session fast path rechecks the retained key inside the guarded commit
to reject an intervening expiry. Non-secret identity drafts are cloned before
session insertion; their subsequent IO stays outside the session/selection mutexes
and failures become preference notices. These two additional timing/failure
branches are compiled; this fixture adds no deterministic expiry-interleaving or
late identity-write failure injection. No GPUI multi-account, physical/live IdP,
installed browser or real registry proof is claimed. Runtime restart/held-Lock
ordering, inactive timeout publication and GPUI status/order/limit remain open.

# Per-account shared-unlock runtime

src/shared_unlock_driver.rs now accepts an atomic set of account decisions;
unchanged accounts keep their generations even when another gate changes.
src/shared_unlock_runtime.rs keeps foreground navigation separate from retained
account bindings, with independent lifecycle/config revisions, live flags and
error notices. At most five blocking configuration workers run concurrently;
stale results cannot re-enable a changed binding. Single-account public methods
remain connected to the existing GPUI callers.

Evidence: checks/multi-account-runtime-20261208/runtime-result.json and
single-result.json; final source/SDK/dependency/docs/gate hashes are in
checks/multi-account-runtime-result.json. Two multi-account WASM cases use
distinct owned HTTPS servers/UUIDs and distinct cipher IDs, legacy and V2 keys,
the real runtime/driver/Desktop/cache, real proxy and original SDK WASM. They
verify a held config worker does not block another account, old config is
discarded, navigation preserves revisions, a queued A Lock survives B's config
change, B's own stale request fails at the selection/config guard, notices remain
scoped (including removal/rebind), invalid/duplicate/six-account binds are atomic,
and a received inactive Lock preserves foreground contents. Cached restore and
navigation cause no extra token request. Eight prior single-account WASM cases
also pass: password/no-master/stale/storage for each key generation. Twenty owned
processes exit normally; no live registry, installed browser or GPUI is exercised.

The persisted-Lock/pause suspicion does not reproduce as permanent loss in the
observed case: the first held Lock is persisted then rejected after suspend; the
SDK retains its prior in-memory unlocked state and periodically retries the same
Lock timestamp. After bind/resume, actual Desktop Lock succeeds, with the original
timestamp unchanged. This is a runtime proof, not a new protocol fix. Initial
same-key sync correctly skips the driver callback; the fixture explicitly uses
state-changing requests to hold one. Background Unlock is verified above. Restart
while a Lock is held, timeout/manual publication and GPUI status/order/maximum-five
remain unproved or unfinished.

# Inactive-session backend foundation

The actual Desktop backend retains owned inactive sessions in memory and exposes
only non-secret identity/expiry handles. The copied fixture executes unchanged
production bodies with an owned TLS root and appended typed seed helpers. Two
owned HTTPS accounts use distinct servers and UUIDs; legacy and V2 generations
each pass 11 groups. After initial login, the server rejects any network request;
switching, cached restore and driver callbacks complete without one.

Evidence: checks/account-sessions-20261208/runtime-result.json and runtime.js;
source hashes and fresh root gates: checks/account-sessions-result.json.

Verified scope: unlocked/locked/logged-out targets, no contents on locked routes,
duplicate password/SSO/device/cache entry rejection before HTTP, scoped logout
while another session remains open, independent numeric expiry and focus rule,
background suppression, unchanged same-key receipt, wrong-key/UUID rejection,
background Lock preserving foreground contents, malformed settings retaining all
keys, and backend destruction clearing sessions despite surviving metadata handles.
The target may expire during switch preflight; a missing retained session returns
Locked instead of claiming it opened. That branch is compiled; deterministic
concurrent-expiry scheduling is not exercised by this fixture.

This is backend evidence only: GPUI still uses its previous switch behavior.
Per-account live config/generations and original WASM runtime evidence now follow
in the current checkpoint above. Remaining Lock/restart ordering, UI statuses,
ordering/maximum-five, background timeout publication and isolated GPUI
multi-account execution remain unfinished. No permanent tests, installed browser,
live registry or user windows were changed by this verification.

# Windows native-host manifests and startup worker

| Evidence | Verified scope |
|---|---|
| checks/browser-host-20261208/core-result.json / core.js | Six actual production-core groups: fresh/idempotent/moved proxy; user/machine and 32/64 ownership conflicts; invalid/oversized/modified/pending files; registry read/partial-write/retry/late-conflict model; real Windows sharing-denied rename retaining old/pending bytes; bounded UTF-16 paths/parser. Executes three upstream generator/map methods; official allowlists and six targets match, with product description as the explicit branding difference |
| gpui-result.json / gpui.js | Six actual isolated GPUI lifecycles: ready, foreign host, read failure, partial write, missing proxy and close while held. The UI continues processing while its worker is held; dedicated notices reflect the outcome and the original close callback exits normally |
| gpui-result.json manifestLaunchedDiscover | Paths discovered through the fake registration map and actual generated Chrome/Firefox JSON launch the real harbor-vault-proxy. Original WASM completes Discover to both DesktopMain and DesktopRenderer: four encrypted RPCs, 16 frames, then clean host/proxy shutdown with browser stdin still open |
| prepare.js / prepare-gpui.js / source-adapter.json | Production bodies retained, replacing only the registry construction boundary with the owned fake. Win32 registry implementation remains compiled but is not invoked. UI input/render observers and disabling the installed SSH listener exist only in the copied fixture; no fake proxy/pipe/Noise/discover code |
| gates.json / fmt.log / clippy.log / tests.log / build.log / doc.log | Fresh root formatting, strict Clippy, 29 existing tests, all bins and rustdoc. Exact docs identities, source/SDK/dependency/executable hashes: checks/browser-host-result.json |

Windows browsers discover manifest paths through registry entries and inspect
32/64-bit views; native messages use a native-endian length prefix. The generated
manifests retain the source host name, stdio type and exact release allowlists.
See [Chrome native messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging)
and [Edge native messaging](https://learn.microsoft.com/en-us/microsoft-edge/extensions/developer-guide/native-messaging).
Bounded REG_SZ reads and UTF-16 validation follow
[RegGetValueW](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-reggetvaluew).

Upstream overwrites HKCU entries; Harbor intentionally refuses an observed
foreign owner, including a machine entry that a new user entry would shadow.
Checks are repeated before publication/per-value writes; this is not atomic
arbitration with a concurrently running unrelated installer. Existing valid
manifests survive partial registration failure and can be retried. Unknown or
pending file bytes are retained and surfaced rather than discarded.

The worker updates a dedicated browser notice, not a vault-operation error or
sharing-config notice. Generated metadata contains no bearer or vault key.
Manifest allowlists do not attest a raw local pipe client; the prior connection/
Noise NN limitations still apply.

No actual registry/installed browser, live account, physical input or full visual/
a11y proof is claimed. Dev unpacked-extension ID discovery, Appx execution aliases
and non-Windows registration are unfinished. No permanent tests added. Earlier
checkpoint evidence follows.

# Connector/TDE shared bootstrap and Lock-route regression

| Evidence | Verified scope |
|---|---|
| checks/shared-bootstrap-modes-20261208/runtime-result.json | 12 original WASM→production pipe/proxy/Noise/runtime/driver/Desktop cases: legacy/V2 Connector and TDE without master password, wrong keys, changed Connector capability, shared-cache reopen without profile/Sync, and master-password Lock routing. Four additional direct-driver denials keep the live gate enabled but omit TDE device key or remembered choice |
| runtime.js / profiles | Initial primary/shared snapshots are absent; accepted no-master unlocks create only shared cache. Reopening uses that snapshot; denied actions leave no vault snapshot. Received actions produce no manual echo |
| password-before.json / password-before.log | Actual pre-fix Desktop failure: Password-cache account incorrectly requires an online-only Lock route. The unconditional online-account assignment is replaced with actual Session offline-cache capability |
| gpui-result.json | Two actual isolated GPUI master-password lifecycles assert online-only identity is absent before and after shared Lock, then use the real saved-password worker/manual events, sensitive dialog cleanup and original close callback/pipe rebind |
| prepare.js / source-adapter.json | Owned TLS, fake protected grant/device proof and private fixture observation only. Automatic Connector/device unlock is skipped in the backend fixture, so the peer receive path is isolated; no fake runtime, driver, router or crypto |
| gates.json / fmt.log / clippy.log / tests.log / build.log / doc.log | Fresh root fmt, strict Clippy, 29 existing tests, all-bin build and rustdoc. Final source/docs/SDK/dependency hashes: checks/shared-bootstrap-modes-result.json |

The production fix is limited to Desktop's post-bootstrap online Lock identity:
password-backed sessions retain offline unlock; no-master sessions retain their
authenticated online route. Current root sources, unchanged dependencies and all
79 pinned native SDK files are checked against the prior checkpoint.

Fake device proof proves the real local permission gate, not server enrollment or
the full automatic TDE/Connector UI flow. Those automatic flows have earlier
separate evidence; their composition with first shared bootstrap, installed host,
live accounts and physical/visual/a11y remain unproved. No permanent tests added.

# Authenticated first shared unlock checkpoint

| Evidence | Verified scope |
|---|---|
| checks/shared-bootstrap-20261208/runtime-result.json / runtime.js | 16 original WASM→production pipe/proxy/Noise/runtime/driver/Desktop cases, legacy/V2: auth-only first unlock, wrong key, changed profile or Sync UUID, failed Sync, forced-password policy, cancellation during held Sync and corrupt offline snapshot. Initial state has no primary/shared snapshot; failures create none, and corrupt bytes are retained without network fallback |
| checks/shared-bootstrap-20261208/gpui-result.json | Two actual isolated GPUI lifecycles from authenticated SSO locked state, first shared unlock, sensitive Settings/dialog cleanup on shared Lock, actual saved-password reopen/manual events, live config notices, account changes and original close callback/pipe rebind |
| prepare.js / prepare-gpui.js / source-adapter.json | Fake protected auth-only grants are seeded before actual Pending::resume/profile validation; owned TLS and appended fixture helpers/input observers are the only adapters. No fake shared runtime/driver/router or cryptographic substitute |
| gates.json / fmt.log / clippy.log / tests.log / build.log / doc.log | Final root gates, 29 existing tests, dependency/SDK/source/doc and executable hashes in checks/shared-bootstrap-result.json |

SSO checkpoint/resume saves identity separately from user-key proof. The actual
key must pass the original approved/connector constructors, fresh authenticated
profile and full Sync. Password-change requirements leave a barrier and require
the normal sign-in/update flow. An existing corrupt offline snapshot does not
silently select network bootstrap; an eligible pending authenticated SSO route
explicitly uses its fresh grant even when prior cache exists.

The request validates before cache IO and again before its serialized memory
commit; cancellation while Sync is held leaves no snapshot or opened vault.
Already-open matching keys return Unchanged without a cache restore. No new keys
or master-password proofs are generated by the sharing path. No cache schema,
SDK bodies, dependency versions or permanent tests change.

The new fixtures cover the standard SSO master-password account bootstrap. Their
grant is a typed fake authenticated seed, not a real OAuth/IdP exchange. Browser
installation, live accounts, physical/visual/a11y, connector/TDE bootstrap and
simultaneous inactive-account parity are not proved here. Earlier evidence follows.

# GPUI-owned shared-unlock runtime checkpoint

| Evidence | Verified scope |
|---|---|
| checks/shared-runtime-20261208/runtime-result.json | Eight original WASM→actual owned pipe/proxy/Noise/SDK/runtime/driver/Desktop/cache cases: legacy/V2 password/no-master, stale queued key, fatal timestamp storage failure. A stored false flag can enable through fresh config; false/invalid/404 config disables sharing and recovery clears its notice. Account changes and close/rebind are checked |
| checks/shared-runtime-20261208/gpui-result.json | Two actual GPUI lifecycles on isolated Windows desktops: real saved-account choice/startup, received unlock, Lock while Settings is open, revealed/generated/dialog/selection/data/agent cleanup, actual saved-password worker/manual Unlock/Lock publication, config notices/recovery, account changes, original WM_CLOSE callback and pipe rebind |
| prepare-gpui.js / gpui-hooks.rs / source-adapter.json | Production source with owned TLS and appended typed fake account seeds. UI observation/input hooks and disabling the installed SSH listener exist only in the copied fixture. No fake runtime/driver/router/crypto is used |
| gates.json / fmt.log / clippy.log / tests.log / build.log / doc.log | Root fmt, strict Clippy, 29 existing tests, all-bin build and rustdoc; final hashes and docs integrity in checks/shared-runtime-result.json |

The runtime starts separate Main/Renderer discover handlers and the pinned peer
with no destinations. Config fetches run off the UI thread; the current gate and
protected context/settings/TDE checks determine participation. Controller commands
are bounded to 32; suspend/bind/manual Lock invalidate pending apply generations.
An old controller is rejected after close, including a same-account no-op bind
(the first owned shutdown run exposed that missing check).

The GPUI request worker owns Desktop/cache IO; the UI consumes its typed effect,
loads account preferences after received Unlock, and applies timeout suppression
without treating it as activity. Shared events do not overwrite operation errors.
Lock clears sensitive UI state even with a dialog open; it is not a manual echo.
Fatal storage stops sharing and keeps the vault state honest. Full account logout
restarts the peer rather than retaining its in-memory key state.

No permanent tests, installed browser registration, live account, physical input,
full visual/a11y or inactive-account/first-login-bootstrap proof is claimed.
The fixtures observe UI state programmatically; SSH network/OS agent delivery and
clipboard ownership are not exercised here. Earlier checkpoint evidence follows.

# Production SDK driver and Desktop apply checkpoint

checks/shared-driver-20261208 drives the real native driver into the production
Desktop/cache boundary using fake authenticated accounts and owned TLS/pipes.

| Evidence | Verified scope |
|---|---|
| main.rs / runtime.js / runtime-result.json | 40 direct-driver cases: V1/V2, valid/no-master/TDE-denied keys, wrong key/user/account, feature/settings disabled, local/setup route protection, stale generation, cancellation, host/receiver close, bounded 32-command queue, duplicate UUID, actual timestamp callbacks and separate-process timestamp restore |
| runtime-result.json | 10 original WASM→production proxy/Windows pipe/Noise/peer/real driver→Desktop/cache cases: password/no-master/trusted TDE, encrypted persisted-lock rejection and timestamp-write failure, each with V1/V2. Actual items open, master reprompt is preserved, accepted remote Lock wipes data and persists first, and no manual echo is produced |
| pending-before.log / pending-after.log / fault-result.json | Old protocol read returned the previous timestamp despite an interrupted pending write. The guarded read now reports Storage and stops the host. Actual encrypted write failure disconnects the proxy, preserves Storage through subsequent Closed callbacks and leaves the vault unchanged rather than claiming Lock succeeded |
| prepare.js / integration/src / source-adapter.json | Production source copied unchanged except owned TLS and appended typed fake account/key/grant/storage-fault helpers. No fake driver, copied IPC router or crypto substitute is used. Every production file/adapter and pinned SDK source hash is checked in the final manifest |
| gates.json / fmt.log / clippy.log / tests.log / build.log / doc.log | Final root formatting, strict Clippy, 29 existing tests, all-bin build and rustdoc. checks/shared-driver-result.json binds source, dependency, docs and executable hashes |

The driver begins disabled without a selected account. Its caller must supply the
current feature decision, set destinations before peer start and update them when
selection/settings/config change. The protected flag remains the last-authenticated
snapshot. The current implementation targets the native single active vault; it
does not unlock inactive accounts concurrently or bootstrap a never-unlocked login.
Received apply paths do not publish manual events. Suppression is an effect for
the future application consumer; Desktop has no leader in the source topology.

GPUI queue consumption/runtime ownership, live config polling, manual Lock/Unlock
publication with real session keys, suppression UI handling, browser registration,
full key rotation and broader parity remain open. This checkpoint proves no GPUI
input, installed browser/native host, live account or complete app feature.
No permanent tests were added. Prior checkpoints below are historical.

# Protected logged-in account context checkpoint

checks/shared-account-20261208 exercises the production account-context store and
Desktop completion/cleanup paths with owned Windows profiles and TLS only.

| Evidence | Verified scope |
|---|---|
| main.rs / runtime.js / runtime-result.json | Five store groups and one separate-process restart: protected identity/URL/mode/flag, device/email/UUID/filename binding, caller-forged objects, malformed token/config, corrupt/future/tampered/oversized/pending records retained, fresh settings, real TDE proof/choice, password-change barrier, regional URLs and scoped cleanup |
| runtime-result.json / requests.json | 24 Desktop HTTPS cases with legacy and original SDK V2 keys: native password, direct login, resumed SSO master, typed approved TDE trusted/temporary, typed connector, feature disabled, failed Sync/cache commit, visible context persistence failure, Lock/password-cache reopen/Sign out, cache-only restore without minting context and actual Windows sharing violation followed by logout retry |
| prepare.js / integration/src | Source copied unchanged except owned Session TLS root and appended fake context/proof/grant helpers. Production account/store/Session/Desktop bodies remain identical; final manifest verifies every copied file and adapters |
| gates.json / fmt.log / clippy.log / tests.log / build.log / doc.log | Final root formatting, strict Clippy, 29 existing tests, all-bin build and rustdoc; checks/shared-account-result.json binds hashes and docs integrity |

The DPAPI record stores no password, token or raw user/device key. It is separate
from unchanged cache formats and not reconstructed from plaintext cache headers.
Old/cache-only restore does not create identity. Common Desktop completion saves
only after full Sync and cache commit; failures surface in preference notices.
Invalid/pending context cannot participate. Account reads serialize with writers,
and full cleanup failure keeps the open session for retry. Device proof remains
in the separate TDE store. Only Windows saves this metadata; other platform secure
storage is unfinished.

The source feature flag is captured at authentication; mid-session live config
updates remain required. This API is not wired to peer dispatch or GPUI, and it
does not perform active-account/generation validation or apply a received key.
Approved/connector variants use typed fake key seeds before the original Session/
profile/Sync/completion methods; no approval/connector HTTP flow or new SDK crypto
is substituted. No physical input, live account, browser registration or permanent
tests were used. Older checkpoint results below are historical.

# Production native SDK IPC checkpoint

checks/ipc-backend-20261208 exercises src/ipc.rs and the promoted pinned SDK
through actual owned Windows pipes. No real vault, installed host or GPUI startup
is used in this checkpoint.

| Evidence | Verified scope |
|---|---|
| dependency-audit.json / vendor UPSTREAM.json | All 1,050 previous lock packages/checksums retained; nine registry and three local additions; 79 native adapter files retain hashes. Portable workspace Cargo metadata intentionally changes |
| source-oracle.js / source-result.json | 22 executed original TypeScript vectors using source Main/Renderer service bodies, guards and routing utility with fake Electron/native callbacks |
| runtime.js / runtime-result.json | 11 production pipe groups, including 14 direct TS comparisons: Main/Renderer, remote wrappers and absent topic, browser group membership/CLI exclusion, sender spoofing, malformed/deep/invalid bytes, ignored forwarded/relay messages, unsupported/self/Own, bounded serialized size, lag recovery, disconnect, shutdown with held clients/receivers and same-scope rebind |
| interop.js / interop-result.json / encrypted.rs | 10 original WASM↔production backend/Noise/peer cases: V1/V2, disabled destinations on both sides, unknown user, newer persisted lock, replay/tamper, 160 KB both ways and restart invalidation/re-handshake. Every native launch also passes encrypted Main↔Renderer discover RPC and canonical typed key encoding |
| gates.json / fmt.log / clippy.log / tests.log / build.log / doc.log | Final root formatting, strict all-target/all-feature Clippy, 29 existing tests, all-bin build and rustdoc; hashes bound in checks/ipc-backend-result.json |

The original Renderer has no group resolver; the initial implementation was
corrected after executing the source oracle. Only Main resolves browser groups.
The source has permissive JS byte coercion; production rejects invalid byte/topic/
endpoint types recoverably. Native sender identity is the first connection
announcement, not an OS-attested browser identity or a forwarded Web origin.
Noise NN does not authenticate an active MITM. The pipe DACL proof belongs to
checks/native-pipe-result.json; this checkpoint does not repeat other-user tests.

The fake driver retains fake keys/settings. Production account permissions,
feature/TDE trust, decryption context, durable manual/received lock callbacks,
shared-cache application, GPUI lifecycle and browser registration remain open.
No permanent tests were added. Earlier checkpoint results below are historical.

# Shared-key cache — native boundary checkpoint

checks/shared-cache-20261208 verifies production cache staging and Session opening
with legacy and original SDK-generated V2 keys. SDK/GPUI peer dispatch is pending.

| Evidence | Verified scope |
|---|---|
| runtime.js / runtime-result.json / requests.json | Nineteen owned HTTPS flows: new password v2, v1 upgrade after restore, exact backup, pending/conflicting-backup preservation, bad wrapped signing key rejection before migration, legacy/V2 shared item restoration, wrong key/server/email/UUID and AAD subject forgery, master reprompt, no-master snapshot without a password cache, password-change barrier, logout and partial-save recovery |
| supplemental.js / supplemental-result.json | Two actual approved-key→password-v2 cases retain both master-password and shared opening. A real v1 image from checks/shared-state-20261208 is copied, opened using the production library and migrated; the original 845 bytes stay unchanged and the new backup matches exactly |
| security-before.log / security-after.log / security-prepare.js | Regression reproduced before fix: timestamp selected an older signed crypto version. Two real SDK-signed vectors now choose verified version 3 over signed version 2 with a newer timestamp/unsigned claim 999, in both primary/sidecar directions |
| integration/src / source-adapter.json | Production source copied with owned TLS trust and typed fake grant/cache/RSA/signing helpers. Production methods remain unchanged. SDK-derived signing state is used; invalid-key coverage corrupts the wrapped signing ciphertext actually authenticated by the SDK |
| gates.json / fmt.log / clippy.log / tests.log / build.log / doc.log | Final formatting, strict all-target/all-feature Clippy, 29 existing tests, all-bin build and rustdoc; hashes and completion evidence in checks/shared-cache-result.json |

Primary v1/v2 headers omit the new optional subject, preserving old AAD. New master
logins create v2; successful v1 restore stages encrypted backup then replacement.
The shared snapshot lives in a distinct directory/domain with header version 3,
bound UUID and no duplicated raw user key. A no-master account gains no local
password, master verifier or primary password cache. Legacy account identity is
not guessed. A conflicting backup/pending file requires resolution before retry.

Shared-key opening is a low-level backend operation. Its caller must still prove
feature/account/origin permissions and trusted TDE participation. The fixtures
seed fake grants and caches; they do not prove live accounts, full key rotation,
peer dispatch, GPUI/physical input or browser installation. Native lock timestamps,
account/decryption context, destination updates, bootstrap and broader platform/
visual/a11y work remain open. No permanent tests were added.

# Shared-unlock disk state — historical native account lifecycle checkpoint

checks/shared-state-20261208 verifies the new production account store and its
TDE proceed/logout hooks. The native peer/account driver remains unfinished.

| Evidence | Verified scope |
|---|---|
| runtime.js / core-result.json | Five groups using the actual production library: source false/false defaults, four executed original TS proceed-choice vectors, timestamp retention across Lock/process restart, server/email/subject and canonical identity guards, corrupt/oversized/future/pending record retention, account-scoped cleanup and 200 competing settings/timestamp updates from two processes |
| integration.js / integration-result.json / requests.json | Eighteen Desktop worker flows over owned HTTPS: Remember true/false for master/device/admin/JIT proceed; all four storage failures stop before downstream request; actual state inspected before approval POST or organization-key GET; Lock/reopen, open-vault Sign out, setup logout, required-password-change logout, expired-SSO cleanup and failed-cleanup retry; DPAPI device-key bytes retained |
| source-adapter.json / integration/src | Production source copied for owned TLS only, with fake DPAPI grant/cache/device seeding helpers and a typed restricted-grant constructor. Production methods are unchanged; one later error-documentation comment differs. No certificate validation bypass, registry/OS trust or installed browser mutation |
| gates.json / fmt.log / clippy.log / tests.log / build.log / doc.log | Current root formatting, strict all-target/all-feature Clippy, 29 existing tests, all-bin build and rustdoc pass; checks/shared-state-result.json binds evidence and hashes |

Proceed stores both preference effects atomically. Pending/corrupt records cause
an error before approval/key creation, preserving prior bytes and retry state.
An account file lock serializes settings and timestamp writers. Reads bypass a
memory cache. Logout clears the sharing record, not the DPAPI device proof; the
empty serialization-lock file may remain. No permanent tests were added.

The fixture seeds fake credentials and V1 encrypted cache solely to reach cleanup
boundaries. It does not establish live login, real organization actions, GPUI/
physical input, shared-key vault opening or peer lifecycle. lastManualLock disk
IO is implemented, but SDK manual/received callbacks are not connected. Settings
alone do not prove an authenticated account or trusted TDE device. Native peer
dependencies/backend, account subject/cache binding, shared bootstrap, browser
registration and other-platform/full visual/a11y work remain open.

# Windows native messaging — historical production transport checkpoint

checks/native-pipe-20261208/runtime-result.json records 20 runtime groups using
the production library server and actual harbor-vault-proxy executable. All
profiles and pipe scopes belong to the fixture; no installed host, browser,
registry, user window, account, clipboard or trust store was operated.

| Evidence | Verified scope |
|---|---|
| runtime.js / runtime-result.json | Production frame codec and six original announcement vectors; exclusive binding; actual protected DACL with one non-inherited current-user allow ACE; announcement-before-data; immutable connection IDs; targeted/broadcast routing; 1 MiB frames both ways; partial browser and named-pipe header/body across replies; malformed/truncated/oversized/invalid UTF-8 rejection; cleanup, host teardown with browser stdin open, rebind and absent-host exit |
| interop.js / interop-result.json | Four original SDK WASM↔pinned Rust cases over the actual production proxy and Windows pipe: V1/V2 keys, bidirectional manual/received Lock/Unlock and lock-persistence callback order, 160 KB fragmentation both ways, native process loss/CryptoInvalidated/re-handshake; encrypted wire contains neither raw nor encoded fake user key |
| clippy.log / tests.log / build-bins.log / doc.log / fmt.log | Current root strict all-target/all-feature Clippy, existing tests, all-bin build, rustdoc and formatting gates; final exit/result evidence in checks/native-pipe-result.json |

Noise NN still supplies no active-MITM authentication. The transport is configured
to reject remote clients and uses a current-user-only protected DACL inspected on
the live owned pipe; no other-user or remote-machine connection attempt was made.
The new Rust peer fixture uses an account/key supplied through a separate owned
control channel. It exercises the source wrapper and connection-bound source
forwarding; it is not the production account/vault driver. Native SDK dependencies
remain scoped to the adapter workspace. No permanent tests were added.

App startup/settings, durable lock timestamps, shared-key cache opening, GPUI/TDE
bootstrap, browser registration/delivery and broader E2E/visual/a11y remain open.

# Shared unlock — historical native protocol interoperability checkpoint

checks/shared-native-20261208 compiles pinned IPC/shared-unlock source at
42c83915711d555a032d577a8f6b05f1efafde8a against existing published SDK 4 types.
Its scoped lock adds native Noise dependencies and stable curve versions; the
production Cargo.lock is unchanged. No production app/GUI behavior changed.

| Evidence | Verified scope |
|---|---|
| interop-result.json / final-interop.log | Twelve actual Rust↔SDK WASM cases, 13 owned native processes, 126 wire frames (26 handshake, 99 transport, one invalidation); legacy/modern keys, bidirectional events, disabled destinations, wrong account/origin, newer persisted lock, replay/tamper, 160 KB fragmentation both ways and process restart/re-handshake |
| source-diff.json | Native-only gating/export changes in 11 files, original Noise/fragment/peer code bodies, native spawn shim and manifests; original source hashes remain in the prior upstream manifest |
| final-build.log / final-clippy.log / features.log | Native adapter build and strict Clippy pass; no test-support feature enabled. SDK Result<(), ()> callback lint policy is inherited from its pinned workspace; no crypto/API error handling removed |

The fixture uses a stdio frame bridge and fake driver/account keys. The driver
receives its expected fake key through a separate control command; the peer
wire itself contains neither raw nor serialized test key. A native decrypted
subscriber confirms replay/tampered frames are dropped before peer reconciliation.
Origin cases exercise the generic native serving-peer role, not a real browser
host or Desktop settings. Lock persistence is a driver callback/model value;
no application disk/DPAPI/vault lifecycle is proved here. Both sides exit normally.

No installed browser, user window/account, named pipe, native host registration,
registry, clipboard or OS trust was operated. No production source/dependency/
executable or permanent test changed. Root gate evidence still comes from the
unchanged TDE checkpoint; original SDK reference/adapter/fixture source is retained
for the next native transport integration. Native transport isolation, app account/
cache validation, shared settings, GPUI and full E2E/visual/a11y remain unfinished.

# Shared unlock — historical source and protocol checkpoint

checks/shared-unlock-20261208 uses the installed SDK 0.2.0-main.1277 and its
VERSION commit 42c83915711d555a032d577a8f6b05f1efafde8a. The Desktop native Cargo
revision c5e53d3 is older and lacks the peer-state/last-lock driver hooks;
that mismatch is retained as negative evidence, not the chosen source model.
Pinned upstream source files and hashes are retained for native reuse.

| Evidence | Verified scope |
|---|---|
| sdk-peers.json | Five actual WASM peer cases with owned in-memory encrypted IPC and fake clock: bidirectional manual Lock/Unlock, destination disabled at either side, account mismatch and persisted newer Lock rejecting older peer Unlock; serialized test key absent from captured wire frames |
| source-settings.json | 37 original TS method vectors: client/feature/disabled/allow-desktop destinations; false defaults, account isolation and clear-on-logout metadata with stub store; actual driver routing/timeout/last-lock calls; initial destinations before announcement, manual/shared hook no-echo, subscription dedup/removal |
| message-tests.log | Five existing Rust tests from the exact upstream message.rs with existing SDK crypto/UserId types and a payload-name trait shim: newer/older/zero/equal timestamp rules; not the native IPC engine |
| upstream-sdk-source.json | Exact SDK revision and downloaded source hashes; no separate checkout, Git metadata or system integration used |

No production Rust/dependency/default executable changed. Source/state-provider/
Rx dependencies are stubbed for TS probes; actual WASM peers use owned memory
backends, not Windows pipes or native messaging. No live account, user browser,
window, clipboard, registry/host registration or OS trust was operated. No
native vault opening, cached shared unlock, origin attack/replay/tamper or full
interop/physical/visual/a11y proof is claimed. Root gate evidence remains the
unchanged TDE checkpoint; the throwaway Rust harness uses the exact root lock.
PLAN.md records dependency/transport/settings/cache/driver/UI work still needed.

# Fresh TDE JIT — native checkpoint

18 owned Desktop HTTPS cases and nine actual GPUI executions pass under the
exact root lock. The native typed Logged in!/Remember/Continue route runs both
source endpoint flags, creates V2 account keys and recovery/device wrapping,
checks generated crypto against the authenticated profile and decrypts the
fixture item. Remember on/off, loading retry, write retry, accepted recovery/
device/empty-response/Sync/storage failure, organization/late subject/master
changes, pre-cancel, scoped logout, pending restart and online device reconnect
are exercised. Accepted partial writes cannot regenerate account keys.

All five final root gates pass: fmt, strict all-target/all-feature Clippy,
29 existing tests, all-bin build and rustdoc. Default harbor-vault.exe is rebuilt.
No permanent tests, dependency upgrade or storage format migration were added.
All 141 ordered BDD keys and 35 ordered local Markdown links remain unchanged.
The owned fixture stopped normally and helper sources/manifests were hashed
and removed; protected fake profiles, compiled probes, logs and JSON remain.

The isolated GPUI suite retains production rendering/workers/Close callback and
uses programmatic input. It executes actual logout modal Escape/Enter, held
Close/Escape during key commit and Lock/online unlock. No real account, user
window/input/clipboard or system trust was operated. A fake DPAPI auth grant,
fixture CA/device ID and placement path are injected; SDK/HTTP/device proof are
otherwise native. Request logs contain 513 requests (seven intentional 503s),
17 account/recovery proofs, ten stored-device proofs and four checks that an
untrusted returned device key is still stored without device enrollment.

No password cache is created for these no-master accounts; only protected grant
and scoped device proof remain. Source choice=false disables sharing; the
native shared-unlock subsystem/preferences, source success toasts, physical/full
visual/a11y/live interoperability and crash-process recovery remain unverified
or unfinished. Broader Desktop parity is still in progress.

Evidence: checks/tde-jit-result.json plus desktop-result.json, native-result.json,
requests.json and final-gates.json under checks/tde-jit-20261208. The source/
crypto-only checkpoint below is historical and is superseded for native setup.

# Fresh TDE JIT — historical source and crypto checkpoint

checks/tde-jit-20261208 contains 12 calls to the original SDK
0.2.0-main.1277, 26 executed original TS controller/service method-body cases,
and six native Rust SDK crypto/model cases under the exact root Cargo.lock.
No production Rust or default executable changed in this research.

| Evidence | Verified scope |
|---|---|
| sdk-probe.json | Both invite flags and Remember choices; V2 state/account public-private proof, recovery unwrap and actual device-private/user/public wrapping; invalid org rejected before fetch; account/recovery/device/combined failure; 200 empty account-key reply rejected; open-invite omission |
| source-probe.json | Actual route/controller/service bodies: new vs existing account, missing email/error/loading, sharing-choice order, V2/device/unlock write order, V1 rejection, failures, Desktop/browser navigation, toasts, confirmed/canceled logout and invite decision |
| native-crypto.json / crypto-build.log | Rust high-level TDE generator matches four source request/state trees; actual recovery/device/account proofs, independent fresh keys and invalid org key rejection |

All SDK fetch calls are replaced; source Angular/Rx dependencies are owned
stubs and crypto generation is offline. Only nonsecret field trees/metadata and
an organization public key are retained. These do not prove native setup UI,
real HTTPS registration, storage lifecycle, shared unlock, physical input or
full visual/a11y/live interoperability. The next implementation plan is in
PLAN.md. Existing production gate evidence remains checks/jit-password-result.json;
root gates are not rerun for unchanged production source/dependencies.

# Initial password after SSO — native implementation

21 owned HTTPS Desktop cases pass under the exact root lock: modern new JIT,
invite flag, legacy old-key TDE permission, V1/V2 offboarding, untrusted readonly,
policy loading/404/rejection, risk warning cancel, write/recovery failures and
subject/MP changes before and after generation. Successful setup preserves the
original item and supports Lock/new-password cached unlock. Partial accepted
writes cannot regenerate account crypto. Fourteen actual GPUI executions pass,
including source risk/logout modal Escape/Enter, load retry, recovery failure,
old-key offboarding, Lock/new-password cached unlock and held Close/Escape.
The production renderer/workers/Close callback run on an isolated Win32 desktop;
fields and keyboard callbacks are driven programmatically. Fixture logs contain
552 requests, 24 master proofs, 11 original-key proofs and eight recovery proofs.

Evidence: checks/jit-password-result.json and the implementation/desktop-result,
native-result, requests and final-gates JSON under checks/jit-password-20261207.
The fixture stopped normally; owned helper sources are hashed and removed.
All 141 BDD keys and 35 ordered local Markdown links remain unchanged.

All five root gates pass: fmt, strict all-target/all-feature Clippy, 29 existing
tests, all-bin build and rustdoc. Production source and default binary changed;
the source-research-only statement below describes the earlier checkpoint.

Fixtures seed a fake authenticated DPAPI grant and existing device proof;
breach answers are deterministic stubs. TLS and SDK/master/recovery/key/item
proofs otherwise execute native code. No live account, physical input, full
visual/a11y or crash-process guarantee. Fresh TDE JIT was still unimplemented
at this earlier initial-password checkpoint.

# Initial password after SSO — historical source and crypto checkpoint

At that earlier research checkpoint the native form was pending. Evidence in
checks/jit-password-20261207 contains 18 original SDK calls, 35 executed original
TS class-body cases and seven native Rust SDK crypto/model cases. The latter
reuse the actual registration_kdf function extracted from src/registration.rs.

| Evidence | Verified scope |
|---|---|
| sdk-contract.json | Authenticated JIT creation, invite flag endpoints, optional separate recovery PUT, invalid organization key, initial/recovery failure, generated-password unwrap and US/EU/Gov/self-hosted/lookalike KDF selection |
| source-contract.json | Actual component/service/SSO-strategy bodies with owned stubs: four setup types, forced full Sync, org/current policy selection, source MP/KDF/crypto write ordering, old-key preservation requests, failures and confirmed/canceled logout |
| native-factory-before.log | Negative reproduction: unmodified v4 high-level JIT factory used Argon2 fields where pinned source self-hosted request uses PBKDF2 |
| native-crypto.json / crypto-build.log | Exact root lock; actual existing registration_kdf plus SDK typed generation matches source request field trees and KDF values, preserves generated master-password proof, makes fresh keys and recovery wrapping, rejects bad org public key |

SDK fetch is replaced even for public-looking API URLs; no network/account is
used. Angular imports/metadata and service dependencies are stubbed, so this is
not a full Angular/Rx runtime proof. Native crypto runs offline with fake keys;
only public organization key material and nonsecret field trees/KDF values are
retained. No new native setup UI, real HTTPS setup flow, live action, physical
input, pixel/a11y or crash recovery is claimed. No production Rust source,
dependency, executable or permanent test changed during this research.

# Existing-master Key Connector migration — native checkpoint

30 owned HTTPS Desktop cases and 11 actual GPUI process executions pass with
the root Cargo.lock. The fixture seeds a real encrypted old-password cache and
a Windows DPAPI SSO grant. Successful V1/V2 migration wraps the exact original
encoded user key and preserves an existing encrypted item. All five ordinary
root gates pass with 29 existing tests; default harbor-vault.exe is rebuilt.

| Evidence | Verified scope |
|---|---|
| checks/connector-migration-20261207/desktop-result.json | V1/V2 migration, decoded-existing PUT vs invalid GET POST, original item, old-cache removal, scoped logout on connector/vault/subject/domain failure, pre-canceled operation, role/provider exclusions, leave confirmation/error and accepted-leave Sync-only retry |
| checks/connector-migration-20261207/native-result.json | Real SsoResume/master proof/migration workers, rendered migration card and real warning modal Escape/Enter callbacks; leave failure/Sync retry, held WM_CLOSE and Escape, persistent barrier rejecting old cache during commit, Lock/connector reconnect |
| checks/connector-migration-20261207/final-gates.json | fmt, strict all-target/all-feature Clippy, existing tests, all-bin build and rustdoc |

All operations target owned fake accounts on loopback TLS and an isolated
Windows desktop. Only the fixture CA/device ID, seeded grant/cache and placement
paths are adapted; production renderer, workers and Close callback are retained.
Input is programmatic. No user window/input/clipboard, system trust, live IdP or
organization is operated; full visual/a11y and crash-process recovery remain
unverified. Initial non-modal native runs are superseded by the final modal
matrix. No permanent test or dependency/schema change was added.

# Existing-master Key Connector migration — source contract checkpoint

This historical source-contract checkpoint preceded the native implementation above. `checks/connector-migration-20261207` now
contains executed contracts that constrain its implementation:

| Evidence | Verified scope |
|---|---|
| sdk-contract.json | 22 installed original SDK cases, V1/V2: absent/existing/empty/malformed GET, 401/500/transport fallback, connector/vault failure and locked client |
| source-contract.json | 18 actual original TS class-body cases: managing organization exclusions/order, SDK-before-metadata success, logout/no metadata clear on failure, full Sync/page redirects, conversion and confirmed/canceled/failed leave |

Every successful SDK migration unwraps to the exact original encoded user key
and decrypts an item encrypted before migration. A decoded existing connector
key selects PUT with fresh material; GET 200 with `{}` or invalid JSON selects
POST. Connector failure prevents vault enrollment. Vault rejection happens
after connector mutation; no cross-service rollback is demonstrated. The SDK
does not itself clear host master-unlock metadata; the TS wrapper does after
success. The native core4 derive_key_connector helper is a different algorithm.

SDK fetch is replaced, all URLs/accounts/data are owned `.invalid` fixtures;
Angular metadata/imports are stripped and controller dependencies stubbed.
This source-only research did not verify native migration or real HTTPS; the
separate native checkpoint above supplies that evidence. No live account action,
pixel/a11y validation or permanent test is claimed. No Rust source changed in
the source-research step itself.

# Key Connector new-account enrollment — native verification checkpoint

The enrollment snapshot preceding existing-master migration, with the exact
root Cargo.lock, passed 23 Desktop HTTPS cases
and 18 actual GPUI process executions. Final evidence is in
checks/connector-enrollment-20261207/final/runtime-result.json and native-result.json.
The combined owned TLS fixture records 515 application request attempts,
including three intentional socket resets; internal relay hops are excluded.
Source-style retry is implemented: failed connector/vault submission retains
bound domain confirmation. A fresh explicit retry revalidates the account and
creates fresh keys only while current account crypto is empty. If the server
accepted the first request despite an error response, retry stops before any
further key submission. V1 connector upload error still logs out.

| Evidence | Verified scope |
|---|---|
| final/desktop-result.json | V1/V2, invite flag endpoints, PUT after existing key, name fallback, validation/errors/cancellation, transport reset, five retry cases and Lock/reconnect |
| final/native-result.json | Original VaultUi render and real worker/action flows; held Escape/WM_CLOSE, restart, cached v1 password fallback, transport error, five retry cases and no late fake-open |
| retry/repro.log | Before fix, failed V2 submission lost confirmation and the regression assertion failed |
| sdk-transport*.json | Executed source SDK falls back from GET transport error to POST under both endpoint flags |
| root-locked-verification.json | Exact root lock copied to both temporary manifests; fixture differs only in its own package name; 29-test/all-bin pass before final retry fix |

All five final root gates pass: fmt, strict all-target/all-feature Clippy,
29 existing tests, all-bin build and rustdoc, with --locked/--offline where
applicable. Restart Manager later reported no file owner, so ordinary root
cargo test/build succeeded and target/debug/harbor-vault.exe was updated.
The earlier UAGame file-lock and independent temporary-lock runs are historical
evidence, superseded by the locked final matrix and original root gates.
Owned helper sources/manifests were hashed and removed; logs, certificates,
compiled probes and protected fixture data remain. No permanent tests were added.

New native info icon and the sanitized SDK-compatible GET-to-POST transport
fallback are included. No plaintext connector/user key or offline password
cache is persisted for connector sessions. There is no atomic cross-service
rollback or durable secret journal. Fresh OAuth grants/cache are fixture-seeded;
no live IdP, account or organization was operated. Native input is programmatic;
physical input, complete pixel parity and a11y remain unverified.

Other JIT routes, packaged callbacks, other OS stores,
organization-vault parity and the broader original requirements remain active.

Earlier checkpoints below describe their historical source snapshots; later
implementation evidence above supersedes their unfinished-status notes.

# Enrolled Key Connector SSO unlock — 2026-12-07

Enrolled accounts now use source eligibility, bounded authenticated HTTPS
user-keys retrieval and installed SDK KeyConnectorKey unwrap (legacy type 0 and
authenticated wrapping). A distinct Session proof checks subject/email/profile,
connector status and original account crypto before Sync; password/device proofs
retain their connector rejection. Invalid URLs/redirects, malformed/oversized
responses, wrong keys or changed identities cannot open data.

Connector sessions retain only the DPAPI authenticated grant before publishing
the vault. No plaintext connector/user key or offline password cache is written.
Lock offers an online Unlock without a password field; relaunch revalidates and
refreshes before retrieval. Sign out removes the grant. Optional encrypted
PrivateKey metadata is now retained/hydrated for legacy verification, without a
new envelope/cache version. Remembered verification can follow that durable
authenticated-grant commit. New enrollment/JIT/master migration remain required.

| Change | Before → after |
|---|---|
| src/key_connector.rs / Cargo.toml / Cargo.lock / src/lib.rs | no connector client → bounded SDK unwrap with already-resolved v4 API model dependency |
| src/server.rs | universal connector rejection → distinct authenticated Connector proof, retaining rejection in other proofs and validating current private metadata |
| src/sso.rs / src/sso/connector.rs / src/sso/device.rs | requirement-only route → enrolled auto unlock/retry with refresh/profile guards and encrypted private metadata across restore |
| src/desktop.rs | all online-only commits discard auth grant → connector retains grant, mode identity and remembered proof; Lock/reconnect/Sign out lifecycle |
| src/gpui_preview.rs / src/gpui_sso.rs | password-oriented Lock and no restoring Cancel context → online connector card, focused restoring progress, cancellation/retry and cached fallback |
| docs / README.md / PORTING.md / PLAN.md | broad unsupported status → scoped enrolled-account behavior and BDD; enrollment/migration/JIT still pending |

| Evidence | Scope |
|---|---|
| checks/key-connector-20261207/runtime-result.json | 28 Desktop cases: legacy/V2 and old type-0 wrapping, response aliases, refresh/retry, URL/response/status/key/identity rejection, conflict/no-enrollment/master-option no-fetch, cancellation, old encrypted metadata hydration, two real HTTPS origins, lost grant, Lock/offline rejection/Sign out and cross-process reconnect |
| checks/key-connector-20261207/native | Five actual GPUI worker/action flows on an owned isolated desktop: legacy/V2 Lock/reconnect, failed retrieval/retry, Cancel during held restore GET and real v1 cached-password fallback; no physical/full pixel/a11y certification |
| checks/key-connector-20261207/source-result.json | Eight static original/installed-v4 SDK contracts; independent WebCrypto and pinned WASM V2 fixtures exercise SDK crypto separately, not Angular service execution |
| checks/key-connector-20261207/requests-fifth.json | 228 recorded HTTPS requests in the final pass, including the separate connector proxy; inspect/stop control requests excluded; no fixture assertion errors |
| checks/key-connector-20261207/final-gates.json / cleanup-result.json | Final fmt, strict all-target/all-feature Clippy, 29 existing tests, all-bin build and rustdoc pass; 26 hashed owned helper files removed and fixture stopped; original 141 AC keys/35 links preserved; preexisting vendor deprecation/cfg/future warnings remain |

Earlier requests-first through fourth snapshots are diagnostic history. The
first legacy reconnect found omitted encrypted PrivateKey metadata; retaining/
hydrating it fixed verification. Native retry found its connector mode reset
after auth input reset; restoring the mode after all controllers fixed it.
Native Cancel found no restoring SSO action context; the progress card now has
that context and cached fallback is preserved. Both failed native artifacts are
retained as result-first/error-first. Disposable helper module paths/token-edit
errors were corrected before the passing run. Strict Clippy also caught an
unnecessary email String copy in
the connector-card scope check; that copy was replaced by a borrow after the
native proof, without changing its behavior. No permanent tests were added per
root CLAUDE.md. No live IdP/connector/account was operated. New enrollment/JIT,
existing-master migration, shared unlock, other OS stores, packaged delivery,
organization vault and full visual/a11y parity remain required broader work.
Older checkpoint sections retain their historical scope.

# Long-lived SSO admin approval — 2026-12-07

Source AdminApproval is type 2, posted with the existing bearer to admin-request.
Its private request context is long-lived and independent of the standard
fifteen-minute type-0 deadline. Windows DPAPI binds the separate bounded record
to canonical account/server/subject/device. Back, Cancel, Lock and logout retain
it. Pending restore derives its fingerprint locally and refetches by bearer;
manual missing/denied requests are replaced. Automatic SSO checks an existing
request before trusted-device unlock without creating a new request.

Approved keys must pass authenticated identity, original account crypto and
Sync before vault access. Manual approval consumes its record before trust;
automatic Login consumes it after trust, following the source's distinct paths.
Storage/cleanup/invalid-proof failures do not expose a session. SSO restore,
browser completion and OTP now pass the caller's trust commit guard through to
the native Close handler. Lock cannot resurrect late results. Authenticated
standard-device approval also clears a stale scoped admin record, following the
component cleanup; switching to master password drops in-memory approval context.

| Evidence | Scope |
|---|---|
| checks/admin-approval-20261207/runtime-result.json | 27 Desktop cases: legacy/V2 with/without master password, 40-day admin request, opt-out, denied/missing, capabilities, Back/Cancel, four DPAPI binding forgeries, corrupt/save/delete failures, wrong key/foreign identity, 401, trust retry, pending request surviving actual Sign out, standard type-0 smoke; cross-process pending/approved restore |
| checks/admin-approval-20261207/native | Six actual GPUI worker/action flows on an owned isolated desktop: normal, V2/no-master, Back/same phrase, Cancel, approved restore and WM_CLOSE during automatic SSO trust followed by Lock/release/no late data |
| checks/admin-approval-20261207/source-result.json | Seven static original-source contracts: enum, authenticated API, disk state, component lifecycle, SSO ordering, waiting HTML and stored model; no Angular service execution claimed |
| checks/admin-approval-20261207/requests-first.json / requests-second.json | 281 owned HTTPS requests and real anonymous SignalR MessagePack WSS; independent WebCrypto approval wrapping and original-key Sync; no fixture assertion errors |
| checks/admin-approval-20261207/final-gates.json / cleanup-result.json | Final fmt, strict all-target/all-feature Clippy, 29 existing tests, all-bin build and rustdoc pass; 29 hashed owned helpers removed, fixture stopped; original 141 AC keys/35 links preserved; preexisting vendor warnings remain |

The first 40-day probe exposed standard TTL validation in a shared pending
helper. Status validation is now separate; the passing case exercises the fix.
The first native helper build had missing Arc qualification and a JobKind
comparison unsupported by that enum; only the helper was corrected. Existing
standard answering/requester TTL and cache behavior remain. Native controller
proof precedes the final cosmetic Fingerprint phrase label; it does not certify
full pixel/a11y parity. The final header needed a missing StyledExt import, caught
by strict Clippy and corrected. The last standard-device stale-admin cleanup is
source-conformance work after these native probes; no separate runtime case is
claimed for that cleanup. Failed request creation storage reports that the request
was sent but cannot restore its private key after that failed save. No live
admin/IdP/account is operated. JIT/Key Connector/shared unlock, other OS stores,
packaged delivery and full parity remain open. Older sections retain historical
scope.

# SSO device approval and Windows trust — 2026-12-07

Authenticated SSO now uses the original Desktop type-0 request and anonymous
MessagePack push, followed by authenticated GET with the existing bearer. It
does not repeat password/authorization token exchange. SDK approval decryption,
authenticated subject/profile and original account crypto precede Sync. Source
capability flags, default Remember this device, options/Back/fresh request,
twelve-second Resend, request expiry and supported master-password alternative
are connected to native workers.

SDK DeviceKey trust sends exactly three wrapped fields and protects the device
key with subject/account/server/device-bound Windows DPAPI after server success.
Keys survive Lock/logout; fresh authenticated SSO can decrypt server wrapping.
Missing wrapping reports lost trust; invalid proof is removed. Storage failure
retains an accepted package for local retry without another PUT. Committed trust
blocks native Close, while Lock/cancellation prevents late vault restoration.

| Evidence | Verified scope |
|---|---|
| checks/sso-device-20261207/runtime-result.json | 36 distinct Desktop cases, legacy/V2 and no-master original-key Sync, master alternative/opt-out, refresh, denied/stale/invalid responses, subject/profile/HTTP failures, Back/Resend/Cancel/expiry, reset/setup guards, cross-process trusted unlock, DPAPI identity forgery, lost/invalid trust, storage/network retry; protected authenticated-grant seed, not browser IdP |
| checks/sso-device-20261207/native | Seven actual GPUI worker/timer/action flows on owned isolated Windows desktop: normal, V2/no-master, opt-out, Back/fresh phrase, Cancel, storage retry, WM_CLOSE during held PUT then Lock/release/no late vault |
| checks/sso-device-20261207/source-result.json | Five static original-source contract checks with hashes: authenticated type-0/API, capabilities, trust persistence/order, exact request model, lost-trust/decrypt path; not execution of Angular services |
| checks/sso-device-20261207/requests-first.json / requests-second.json | 395 owned HTTPS requests, real anonymous WSS; independent WebCrypto legacy and pinned WASM V2 oracle validates SDK user/private/public wrapping; no fixture assertion errors |
| checks/sso-device-20261207/docs-result.json | Original ordered 141 AC keys and 35 local links preserved |
| checks/sso-device-20261207/final-gates.json | fmt, strict all-target/all-feature Clippy, 29 existing tests, all-bin build and rustdoc pass after removal of 30 hashed owned helper sources/manifests; fixture stopped and process absence confirmed; preexisting vendor deprecation/cfg and proc-macro-error2 future warnings remain |

The earlier denied-case probe stopped on `Ok(None)` before replacement approval;
its failed harness result is excluded and superseded by runtime2/denied. The
initial documentation checker dropped link anchors; it was corrected to compare
complete targets. Neither failure was a product regression. No permanent tests
were added, following root CLAUDE.md. Admin requests, complete JIT/offboarding/
Key Connector, shared unlock, other OS stores, live IdP/account, physical input
and full pixel/a11y remain unverified or incomplete. Previous checkpoint sections
below retain their historical scope.

## Standard Login with device — 2026-12-07

Known devices now have the standard type-0 requester flow: original RSA-2048
SPKI/local fingerprint → anonymous WSS SignalR MessagePack → matching type-16
notification → secret-code approval fetch → SDK key decapsulation → access-code
password grant/OTP → authenticated profile/private-key verification → Sync/cache.
Push is only a trigger; stale IDs cannot grant access. Resend after twelve seconds
replaces the key/code/phrase. Back, Cancel/Escape and Lock discard the request,
including its private key and code. Reopening creates a new fingerprint. The
actual Desktop imports JslibServicesModule, which binds ViewCacheService to
NoopViewCacheService; the cache service is component-scoped. Its shared
two-minute comment describes extension behavior, not Desktop navigation.

Approved-key sessions write cache v2 when a usable password wrapper exists. The
authenticated header carries typed wrapping/KDF/identity metadata; the original
user key derives the payload key and is omitted from its snapshot. Offline proof
unwraps the same key before opening the payload. Password/SSO v1 remains intact;
older-reader rejection follows its original version/field checks and was not
exercised by running an old binary. No eager migration occurs. No password wrapper
means explicit online-only behavior. Protected-item verification is retained.

| Artifact in checks/device-login-20261207 | Checked scope |
|---|---|
| runtime/*/result.json | 22 retained Desktop cases: legacy/nested/V2, original private data/offline proof, no-master, OTP/provider/email/new-device, stale push, denial/replacement, resend, cancel/expiry/unknown device, wrong/foreign/missing/tampered state, failed Sync and restricted admin reset; old back/back-silent expectations are superseded |
| native-result.json | Seven retained GPUI flows on an owned isolated Windows desktop: known-device visibility, fingerprint, legacy/V2 open, OTP/new-device, dispatched Cancel action, wrong-key denial and unknown-device hidden button; cached Back expectation is superseded by the Desktop follow-up |
| source-result.json; codec-result.json | Nine executed original TS request/API cases; published @microsoft/signalr-protocol-msgpack 10.0.0 frames, ignored Date timestamp extension, every approval-frame split, matching/foreign IDs, ping/other/close, malformed/oversized/trailing data |
| requests-first.json; requests-second-final.json | 235 production-path fake HTTPS requests and real WSS delivery without fixture assertion errors; query/access-code values excluded from request logs; no live notification or account |
| docs-result.json; helper-hashes.json | Original 141 ordered AC keys and 35 local links retained; 26 owned temporary sources hashed/removed, fixture stopped |

Desktop Back follow-up: `checks/device-desktop-back-20261207` contains an executed
Noop service with an Angular signal shim, actual Desktop DI/component-provider
inspection, a current Desktop case and a current native constructor/worker/Back
case. Both discard old private context, start a different fingerprint and expose
no vault data. No abandoned request expires/resets the current Login form.
Seventeen additional fixture HTTP requests have no assertion errors: four new
type-0 POSTs and no response re-fetch on reopening. The composite scope is
23 Desktop cases and eight native flows, nine TS model/API cases plus the Desktop
Noop binding proof. The superseded Back/cache cases remain explicitly excluded.
This follow-up's 22 owned helper sources were hashed/removed and its fixture
stopped. Its gates.json records final checks; the consolidated result is
`checks/device-login-result.json`.

The first native harness was corrected to let programmatic Change events settle
before its explicit lookup, and to wait for the terminal wrong-key response before
asserting the error. Failed harness artifacts remain; assertions were retained.
Input was programmatic; there is no physical pointer/keyboard, full-page pixel,
a11y, live account or real fifteen-minute idle certification. V2 fixtures use
the previously pinned WASM oracle state and independent WebCrypto RSA transport.
At this earlier checkpoint: authenticated SSO/admin requester, trust enrollment, OS secure-store
unlock and broader source parity remain required follow-up.

Final checks: fmt, strict all-target/all-feature Clippy, 29 existing tests,
all-bin build and rustdoc pass. Presentation cleanup moved the Device
Enter exclusion into the shared input predicate and changed Resend from disabled
to hidden until twelve seconds, matching the original template's conditional.
These were checked by source inspection/format/Clippy/build; the unit-test scope
is unchanged and no new physical/pixel claim is made. Preexisting vendor
deprecation/cfg and proc-macro-error2 future-compatibility notices remain.
The direct Rustls dependency used by temporary adapters was removed; resolved TLS
version/features are identical before/after and production keeps its transitive
TLS backend through reqwest/tungstenite.

## SSO Unlock after waiting past bearer expiry — 2026-12-07

The authenticated locked route now survives access-token expiry. Unlock shares
the restore refresh helper and protected-token whitelist, then runs the original
profile identity/key/reset guards before password proof. Browser/OTP attempts
retain their five-minute timeout. Refresh updates credentials in memory before
profile IO, including when saving fails. A memory-only pending-profile flag stays
set across failures until all guards pass; retry cannot skip validation or reuse
an old rotated refresh token. Unchanged fresh-token proof does not reset expiry.
Memory-only remembered-device proof survives refresh and is saved after cache
commit; extra refresh fields cannot replace it. No record/cache schema changed.

Both restore and Unlock now use scoped cache/auth-record/sign-out cleanup for
authenticated profile 401/403 and refresh invalid_grant. GPUI returns through the
existing clear_passwords helper. Per-base FileLock already prevents concurrent
backend access; packaged second-instance focus/URI delivery remains pending.

| Artifact | Checked scope |
|---|---|
| checks/sso-wait-20261207/result.json / requests.json | 25 public Desktop cases, 55 fake HTTPS requests; legacy/V2 original key and offline cache, fresh/near/expired, wrong proof, failed/stale profile repeated guards, admin restriction, restore/Unlock 401/403 and invalid_grant scoped cache cleanup, cancellation during POST/profile, save failure using new memory token, malformed/transient retry, browser/OTP timeout and TDE/unsupported-method guards |
| checks/sso-wait-20261207/native-result.json / requests-native.json | Seven actual GPUI constructor/discovery/worker/action/WM_CLOSE flows, 22 HTTPS requests: expired Unlock, wrong-proof correction, profile retry, invalid grant, current 401, action-dispatched Cancel during profile and closed expired locked record retention |
| checks/sso-wait-20261207/source-result.json | Six cases executing the extracted actual ApiService.handleApiRequestError method; only authenticated 401/403 triggers invalidAccessToken logout; JSON/logout shims, not full Angular runtime |

Grants are synthetic authenticated seeds. The probes inject coherent Instant/UTC
and DPAPI-sealed deadlines after startup; no system clock is changed. This proves
the expired-state transitions, not a real long idle/sleep-resume interval. Native
input/action dispatch is programmatic, with SSH pipe startup suppressed and real
WM_CLOSE limited to owned HWNDs on isolated desktops/profiles. No user account,
window, browser, clipboard or system trust is operated. Live IdP/account, physical
input, full-page pixel/a11y and platform sleep/resume remain unverified. A disk
write failure may leave only old tokens on disk even while the current process
can use new tokens; do not claim successful persistence. Requester/trust, Key
Connector/JIT, OS protocol/stores, organization vault and broader goal stay open.
Earlier checkpoint sections retain their original tested scope.

All five final Cargo gates pass with 29 existing tests and current native
binaries. Twenty-one owned helper sources were hashed/removed and fixtures
stopped. Production hashes match the probes except a documented removal of a
duplicate route assignment already performed by clear_passwords; that UI file
returns to its prior checkpoint bytes. Existing vendor/proc-macro warnings remain.
No permanent testcase was added. Consolidated: `checks/sso-wait-result.json`.

## SSO locked-account restore refresh — 2026-12-07

Restore now refreshes a DPAPI-protected near-expiry/expired bearer before profile
revalidation, following ApiService.refreshAccessToken and the five-minute source
threshold. Only authentication token/lifetime fields change; key/KDF/options/
features/subject remain the original checkpoint. Rotated credentials are protected
before profile IO. Missing/empty/non-string optional refresh_token retains the
previous token. Missing expires_in uses JWT exp only for scheduling, followed by
the normal authenticated profile check; it is never identity proof. Native rejects
empty/non-Bearer tokens and lifetimes outside 1–86400 seconds; source model alone
is more permissive. invalid_grant uses shared scoped sign-out/cache/preferences
cleanup. Transient failures retain records; canceled workers remove late writes.

Evidence:

| Artifact | Checked scope |
|---|---|
| checks/sso-refresh-20261207/source-result.json | Eight actual TS model cases, six extracted actual refresh/error method cases, five actual threshold cases; environment/token/timeout/fetch shims, not full Angular runtime |
| checks/sso-refresh-20261207/result.json / requests.json | 26 cross-process Desktop cases, 49 fake HTTPS requests; legacy/V2 original-key unlock/offline cache, fresh/near/expired, optional/empty/wrong-type refresh fields, JWT fallback, profile retry without duplicate refresh, malformed/status/expiry/changed identity/keys, synchronized Cancel during POST and after rotation, pending-file failure and scoped cache cleanup; zero fixture assertion errors |
| checks/sso-refresh-20261207/native-result.json / requests-native.json | Four actual GPUI constructor/discovery/worker/WM_CLOSE flows on owned Win32 desktops/profiles: refreshed locked close retains rotated tokens, original-key unlock/cache, invalid grant returns to Login, transient profile error keeps checkpoint; eight HTTPS requests; programmatic input/actions, no physical/pixel/a11y claim |

The initial authenticated grant is seeded, and requests use an owned HTTPS
fixture CA. No live IdP/account or system trust is involved. Checkpoint write
failure can leave a server-rotated token unavailable in the old record; report
this and require fresh sign-in if the server invalidated it. Pending bytes are
retained. Long-running in-memory locked-route refresh, multiple-process instance
coordination, device requester/trust, Key Connector/JIT, OS protocol, other secure
stores, organization vault and full live/physical/pixel/a11y parity remain open.
Earlier checkpoints below retain their original tested scope; restore expiry
handling is extended by this section.

Final five gates pass with 29 existing tests and current native binaries.
Production source hashes match the core/native probes. Twenty-three owned helper
sources were hashed/removed and fixtures stopped. Existing vendor/proc-macro
warnings remain; clippy also emitted an OS error 32 incremental-cache note while
exiting 0. No permanent testcase was added. Consolidated evidence:
`checks/sso-refresh-result.json`.

## SSO authenticated-but-locked restart — 2026-12-07

`checks/sso-restart-20261207/result.json` passes 21 cross-process Desktop cases:
legacy/nested/V2 existing-key unlock and offline cache; explicit and late Cancel;
OTP challenge exclusion; tamper/version/oversize/expiry; wrong device/account;
changed profile subject/email/keys/connector; malformed reset; revoked bearer;
synchronized cancellation during profile IO; admin reset; failed checkpoint write.
The original absolute expiry and feature snapshot survive DPAPI/restart. An old
DPAPI implementation independently opens new records and the extracted primitive
opens old records; wrong entropy is rejected. No cache/items before master proof.

`native-result.json` passes four actual GPUI constructor/discovery/worker/action
flows on owned Win32 desktops/profiles: automatic locked-account restoration and
WM_CLOSE retaining the grant; original-key unlock/cache and checkpoint cleanup;
Cancel removing it; profile 401 returning to sign-in. Password field starts empty
and focused. The fixture recorded 20 production-path HTTPS GETs with zero fixture
assertion errors. No user window, profile, account or system trust was operated.
SSH pipe startup is suppressed in the native adapter. Initial authenticated
grants are seeded, so this is not another full browser/IdP authentication proof;
browser exchange is covered separately below. Programmatic actions do not prove
physical input, pixel or accessibility parity. The retained close fixture has
encrypted-only credential bytes and non-secret account metadata in its envelope.

This covers Windows within the original unexpired grant lifetime. Expired-grant
refresh, passwordless requester/trust enrollment, Key Connector/JIT, packaged
callbacks, automatic organization SSO discovery, other OS stores and live-server
compatibility remain incomplete. Existing cache and remembered-proof formats
are unchanged. Cancellation deletion failures remain visible; inaccessible files
cannot be claimed removed. No permanent testcase was added.

Final five Cargo gates pass with 29 existing tests and current native binaries.
Strict clippy first caught a collapsible if and duplicate SsoResume pattern;
both were corrected without changing behavior. Original probe hashes and the
three exact post-probe differences (documentation, equivalent let-chain and
duplicate removal) are retained in assert-result.json. Twenty-two owned helper
sources were hashed/removed and the fake HTTPS fixture stopped. Existing vendor
and proc-macro future warnings remain. Consolidated: `checks/sso-restart-result.json`.

## Native login-approval runtime and primary labels — 2026-12-07

`checks/approval-native-20261207/native-result.json` passes nine actual GPUI
Settings/worker/controller/action flows on owned Win32 desktops and profiles:
approve, deny, empty, load-error, Escape, PUT error, close during re-fetch,
Lock during re-fetch and Lock after PUT commit. Duplicate submit is gated;
approval focus is checked. A real WM_CLOSE targets only the owned process HWND;
the original close hook blocks closure during commit. No late dialog/unlock.
Synthetic Session/key plus fixture CA/device ID seed only; SSH pipe listener is
suppressed in the adapter. This is programmatic action proof, not physical input.

Before-fix artifacts show incorrect import/export wording on WM_CLOSE and File
operation wording when closing the review. Both now name login request response.
The owned window PNG also exposed dark primary text. A component-label-only
attempt still rendered black on this pinned build; explicit semantic
`primary_action` uses white label content and replaces 22 primary action calls.
Secondary labels retain body color. ID-based color inference is removed.
`before-button-color.png`, `inherited-label-color.png`, `ui-approve/dialog.png`
and `pixel-colors.json` retain the observed progression. The single 1416×939
capture has no clipping in this dialog and visibly correct white primary text;
it does not prove all page/viewport/hover/disabled/a11y parity.

Requester, push, trust enrollment and the full goal remain incomplete.

Final five gates pass: fmt, strict all-target/all-feature clippy, 29 existing
tests, all-bin build and rustdoc. Final hashes match the native probe sources.
Seventeen owned helper sources were hashed/removed; the fake fixture stopped.
`checks/approval-native-result.json` consolidates nine native flows, nineteen
production-path HTTPS requests and the inspected capture/5.78:1 primary contrast.
Existing vendor/proc-macro future warnings remain; no permanent testcase added.

## Native login-request answering — 2026-12-07

`checks/login-approval-20261207/result.json` passes 16 public Desktop flows from
owned authenticated Session seeds and five malformed vectors. Fake HTTPS checks
pending/latest loading, approve/deny source PUT payload, valid replacement-key
rejection, answered/expired/foreign-account rejection, GET and uncertain PUT
errors, empty/stale lists, Lock and synchronized cancellation during re-fetch.
Reviews are consumed before answering; retry cannot silently resend a response.
No live request, message, user account, window or system trust was operated.

Independent Bun HMAC/HKDF/BigInt over all 7,776 source EFF words confirms the
Desktop SHA-256-SPKI fingerprint. Independent WebCrypto RSA-OAEP-SHA1 decrypts
the SDK response to the exact original legacy 64-byte key and a V2/XAES encoded
key. Source Deny also sends a wrapped key with requestApproved=false; native
preserves that payload and never sends masterPasswordHash/plaintext user key.
Original TS sources are hashed; this is an independent algorithm comparison,
not execution of the full Angular application or an IdP.

GPUI Security → Review login requests opens the source-style Login request
dialog, explicit Confirm access/Deny access, metadata/fingerprint, busy buttons,
Escape/Close and Lock cleanup. The later runtime/capture checkpoint above adds
nine programmatic native flows and one viewport; physical/full-pixel/a11y remain
unverified. Requester-side receipt, auth-only expired-grant refresh, push,
admin/device trust enrollment and the full goal remain incomplete.

Final five gates pass: fmt, strict all-target/all-feature clippy, 29 existing
tests, all-bin build and rustdoc. The fixture recorded 29 production-path HTTPS
API requests; nine owned helper sources were hashed/removed and fixture stopped.
`checks/login-approval-result.json` consolidates results and final production
hashes. Existing vendor deprecation/cfg and proc-macro-error2 future warnings
remain. No permanent testcase was added.

## Native SSO development path and master unlock — 2026-12-07

`sso.rs` and `sso/callback.rs` implement the source Desktop development browser
handoff. Existing `gpui_sso.rs` cards/controllers use a single waiting worker,
shared LoginControl and the selected environment. Callback code/PKCE/OTP and
authenticated-but-locked restart is now covered by the separate checkpoint
above. Profile email is fetched
under the bearer before master-password key verification; no password grant is
substituted and no cache/items are exposed before proof. Existing user keys and
V2 state flow into normal Session/Sync/cache. Source password-login policy does
not block SSO, while explicit admin reset still routes into password change.

| Evidence | Verified scope |
|---|---|
| checks/sso-flow-20261207/source-hashes.json / requests-final.json / requests-ui.json | Actual TS SsoUrlService, TokenRequest and SsoTokenRequest executed in fixture; every token form matches source serialization/device/2FA fields; S256 verifier matches captured browser challenge and original redirect; no username/password grant |
| checks/sso-flow-20261207/core-result.json / core-run.log | 31 public Desktop flows: normal/legacy/V2, Authenticator/Email/YubiKey/chooser, Windows remember and authenticated-email rescope, ignored password-login policy, admin route, wrong master, old item and offline cache, cancel/local switch, malformed callback/token/profile/options/control email/KDF/key, expiry/HTTP/Sync/cache failure and explicit unsupported unlock classification |
| checks/sso-flow-20261207/adapter-hashes.json | Production module snapshot; fixture CA and absolute paths; owned wrapper executes original remaining-lifetime method for aged and expired grants, so unlock cannot restart a token lifetime |
| checks/sso-flow-20261207/callback-result.json / callback-run.log | 13 raw HTTP cases, six original-source URL vectors for US/EU/nested self-host and Unicode/escaped fields; all ports busy, occupied address-family fallback, past-Instant expiry, empty preconnect ignored; original five-minute timeout unchanged |
| checks/sso-flow-20261207/bind-behavior.json / preconnect-before.json | Before-fix reproductions: std localhost bind selected IPv4 on a port held on IPv6; empty TCP connection caused callback failure (Windows 10053). Native now owns all resolved families and ignores incomplete/disconnected preconnections. Completion response delivery errors are logged without discarding a validated code |
| checks/sso-flow-20261207/native-ui-result.json / ui-native.log / ui-adapter-hashes.json | 11 actual GPUI worker/controller flows on owned isolated Windows desktop/profile: standard, OTP/email, repeated challenge retaining Email/no duplicate send, wrong-password correction, admin change/logout, unsupported device approval and action-dispatched Escape/Cancel during start/browser/token, invalid state; fields cleared, no late route/vault resurrection |
| checks/sso-flow-20261207/assert-result.json | 118 core + 38 native production-path HTTPS requests, 41 fixture-only browser-URL registrations, zero fixture assertion errors; 141 original AC keys/35 local links retained; production hashes match probes |

The native harness captures `open_url` to an owned file and delivers the callback
programmatically; it does not launch a user's browser or prove a live IdP login.
GPUI action dispatch is not physical keyboard/pointer, pixel or accessibility
proof. A harness assertion initially misclassified intentional device-approval
Cancel; that diagnostic guard was corrected and all eleven flows rerun with old
result files removed. The observed native HTTP reset led to the separate empty
preconnect reproduction and production transport fix, not an ignored failure.

This verifies the existing-master-password development path on Windows. TDE,
Key Connector/domain enrollment, passwordless/JIT, auth-only expired-grant
refresh, automatic discovery/RequireSso cache, packaged OS protocol, organization
vault and cross-platform/live/pixel/a11y remain incomplete. Auth-only identities use the separate DPAPI checkpoint above and remain distinct
from offline vault caches. Native adds an
authenticated profile request rather than trusting an entered email or decoding
unverified JWT display claims; source uses token account claims. Callback HTTP
method/host/size guards are stricter than Node defaults. No source JS runtime,
dependency upgrade, system trust change or permanent testcase is introduced.

All five final gates pass (`checks/sso-flow-20261207/gates.json`): fmt, strict
all-target/all-feature clippy, 29 existing tests, all binaries and rustdoc.
Twenty-two owned helper/adapter sources were hashed and removed; fixtures,
executables, logs and results remain. Every owned fake server exited normally
after its stop endpoint. Final production hashes match the verified source;
existing vendor deprecation/cfg and proc-macro future notices remain.

## Native mandatory password change — 2026-12-07

`password_change.rs` now consumes a restricted validated Login/2FA/admin grant.
It loads profile/applicable policies without hydrating ciphers or saving a vault
cache; the GPUI route provides current/new/confirm/hint, source strength/breach
warnings and policy requirements. Current proof is checked before POST password
or admin PUT temporary-password. New authentication/unlock data uses token KDF
and PM31088 salt from the same config snapshot as PM27060 login prelogin.
Both endpoints rewrap the existing user key; no account-key rotation occurs.
Successful HTTP enters Updated and wipes secrets before scoped cache cleanup;
cleanup retry cannot repeat the request. A non-secret account marker prevents
offline access to an old cache after known required change, including restart.

| Evidence | Verified scope |
|---|---|
| checks/password-change-20261207/fixtures.log / source-hashes.json | Eight actual TS files: change service, API, request classes, KDF/range/unlock models and MasterPasswordService auth/unlock methods; real original SDK crypto; 30 generated source request/key round trips; thin state/observable/keygen shims, not full Angular runtime |
| checks/password-change-20261207/policy-eligibility.json / core-result.json | 160 actual SDK organization eligibility cases match native: accepted/confirmed, enabled, policies, provider-user and all valid roles; source policy evaluator remains covered by earlier 47 cases |
| checks/password-change-20261207/core-result.json / core-run.log / requests.json | 30 public Desktop flows, 278 fake HTTPS requests; no fixture assertion errors; ordinary/admin/V2/2FA/sticky, PM31088 on/off, Unicode/BOM/NEL, token/auth/unlock KDF differences, Argon2, empty hint, wrong current/same password/policy/warnings/cancel/HTTP/expiry/malformed grant; new online/offline password opens unchanged item, old password rejects |
| checks/password-change-20261207/requests.json | Cleanup case posts once despite retry; rejected/canceled/weak-policy cases post zero; transient HTTP case fails unapplied once then succeeds once; no cipher mutation requests; marker survives canceled grant/restart and logout preserves another account sentinel |
| checks/password-change-20261207/cache-compat.json / core-run.log | Independently re-encrypted earlier cache with NEL salt and no discriminator opens under original Rust normalization; wrong password, tampered ecmascript discriminator and unknown normalization reject; original bytes restored; legacy source fixture has an empty inventory |
| checks/password-change-20261207/native-ui-result.json / ui-native.log / requests-ui.json | Six actual native GPUI worker/controller flows on owned isolated Windows desktop/profile: legacy/admin/2FA, wrong-current correction, actual Weak warning dialog with No preserving fields/entities and Logout confirmation, Updated cleanup with wiped fields/retry; all success/logout clears secrets and replaces input entities; 30 HTTPS requests, cleanup posts once |
| checks/password-change-20261207/adapter-hashes.json / ui-adapter-hashes.json | Production source hashes and exact owned adapter differences: fixture CA and breach URL, absolute child paths, programmatic native driver and timeout; no production network bypass |

Source auth normalizes using ECMAScript and raw KDF bytes; SDK unlock retains
its own normalization. New caches authenticate `kdfSaltNormalization=ecmascript`;
pre-discriminator caches retain their earlier derivation. No eager rewrite or
silent fallback. Legacy outer Key uses email when no nested unlock exists;
that compatibility fallback extends the modern stored-unlock path.

Live accounts/servers, actual physical input, pixel layout, accessibility,
cross-platform locale and full application parity remain unverified. Only
instrumented native transitions are claimed. Source fixtures use fake proofs;
no user's window, vault or system trust store was operated. See gates.json for
the final formatting/clippy/existing-test/build/rustdoc result; no permanent
testcase is added under the root CLAUDE instruction.

All five final gates passed (gates.json): fmt, strict all-target/all-feature
clippy, 29 existing tests, all binaries and rustdoc. Initial clippy caught missing
spaces in the visibility assignment; only that formatting changed after native
probes, verified against the recorded pre-format hash. The final production
hash snapshot records this delta. Twenty owned helper/adapter sources were hashed
and removed; fixtures, binaries, results and logs remain. Both fake server runs
exited normally after their stop endpoint. Existing vendor deprecation/cfg and
proc-macro future-incompatibility notices remain; no permanent tests were added.

## Identity password-policy prerequisite — 2026-12-07 (historical checkpoint)

The temporary guard and missing-change-form statements below describe that
checkpoint; the restricted form/service above supersedes them.

`password_policy.rs` decodes identity requirements with BaseResponse spelling/
null precedence, evaluates source UTF-16 length/Unicode case-change/ASCII number
and exact !@#$%^&* special rules, and requests change only for enforced policy.
`PendingLogin` retains a violated policy from 2FA, skips new-device policy, and
passes it in a redacted LoginToken to Session. Session checks final/current and
inherited policy before decrypt/Sync/cache; existing admin reset, connector and
token guards retain precedence. Required-change errors contain no credentials.

| Evidence | Verified scope |
|---|---|
| checks/password-policy-20261207/source-result.json / source-cases.json | Actual BaseResponse, policy response/options, combine/merge and evaluator methods executed for 47 cases; score boundaries/undefined, UTF-16 emoji, Unicode case, ASCII numbers, exact special set and null/spelling precedence; source hashes |
| checks/password-policy-20261207/native-result.json / native.log | 47 native differential cases and seven malformed-type rejections; 13 public Desktop flows: direct/connect weak, none/off/pass, sticky/eased/final weak 2FA, new-device ignored malformed policy, cascade, malformed policy, admin and invalid-token precedence; denied has no account cache; four allowed flows open and offline-unlock |
| checks/password-policy-20261207/requests.json | 49 fake HTTPS requests; only none/off/pass/device reach Sync; no live account or server |
| checks/password-policy-20261207/production-hashes.json | Production module snapshot; owned transport adapter adds only fixture CA and absolute child paths |

Source Desktop DI imports JslibServicesModule and has no invite override; its
binding is NoopOrganizationInviteService, and default finish omits web invite
fields. This corrects the earlier assumption that web invitation acceptance was
a missing Desktop route. It does not remove organization vault/SSO/password-change
requirements. Native policy guard is a prerequisite only: `/change-password`
form/service, admin recovery update, policy persistence and full original runtime
remain pending. Source collector executes isolated actual methods, not Angular;
Unicode case checks use this host's default locale. Native malformed types fail
closed instead of reproducing JS coercion. No native visual/a11y claim is made.
All five final gates passed (`checks/password-policy-20261207/gates.json`): fmt,
strict all-target/all-feature clippy, 29 existing tests, all binaries and rustdoc.
Nine authored helper/adapter files were hashed and removed; fake fixtures,
results/logs/probe retained and fixture stopped. No permanent tests were added.
Existing vendor deprecation/cfg warnings, Windows incremental-lock notes with
successful exits, and proc-macro future-incompatibility notice remain.

## Signup manual Back/reset and Cancel — 2026-12-07

The Start result branch previously focused Email without replacing input state.
Actual GPUI/controller callbacks showed that a pasted link survived Back and
the next CheckEmail for an edited email. `apply_signup_result` now calls the
existing `clear_signup_inputs` before focusing Email on Start. The Password
branch remains separate, preserving source warning No behavior.

| Evidence | Verified scope |
|---|---|
| checks/signup-reset-20261207/before-back.json / before-native.json / before-probe.exe | Native before-fix callback: link nonempty after Back and after new email; same input entity; Cancel drops flow |
| checks/signup-reset-20261207/after-back.json / after-native.json / after-probe.exe | Same native flow after fix: empty link after Back/new email and different input entity, so active undo cannot address the previous entity |
| checks/signup-reset-20261207/after-warning.json | Weak warning No → Password preserves master/confirmation/hint and verified context; Cancel then clears password/hint |
| checks/signup-reset-20261207/after-cancel.json | Cancel while start worker is pending leaves Credentials and empty inputs; returned proof is discarded and backend Signup state absent |
| checks/signup-reset-20261207/requests.json | Fake HTTPS only: config and send-verification-email; no verification-click, finish, breach lookup or Login |

The owned probe calls actual GPUI actions/controller/worker transitions on an
isolated desktop/profile with fixture-only CA and result instrumentation. It
does not certify physical key/pointer input, direct Ctrl+Z interaction, pixel or
accessibility parity. No user window was operated and no live account was used.
All five final gates passed (`checks/signup-reset-20261207/gates.json`): fmt,
strict all-target/all-feature clippy, 29 existing tests, all binaries and rustdoc.
Eleven authored helpers/adapters were hashed and removed; fake fixtures/results,
before/after binaries and logs retained, fixture stopped. No permanent test added.
Vendor deprecation/cfg warnings and the existing proc-macro future notice remain.

## Signup CLI verification handoff — 2026-12-07

`launch::SignupLaunch` parses the original HTTPS email link against explicit
`--server` before IO and owns a redacted zeroizing VerificationLink. Native entry
passes this to GPUI, selects that environment, disables saved-account restore
for the launch and moves the parsed proof into the Desktop worker. The same
typed verification transition is reused by manual link entry. The egui reference
rejects this native command. Other command behavior is preserved.

| Evidence | Verified scope |
|---|---|
| checks/signup-launch-20261207/cli-result.json / cli.log | 29 parser checks: both argument orders; US/EU/self-host subpath; typed email/environment; Debug/error redaction; missing/repeated/conflicting flags; foreign/insecure/unsupported/malformed routes; retained App/Help/Preview/SelfTest |
| checks/signup-launch-20261207/native-result.json / valid-ui-result.json / expired-ui-result.json / requests.json | Actual native entry/parser/controller/GPUI worker through fixture CA adapter on isolated desktop/profile; valid becomes Password, expired becomes Expired, foreign exits 1 before network; correct selected server/email; password and link fields empty; restore_pending=false; 4 HTTPS requests, no authorization headers or registration-start/finish |
| checks/signup-launch-20261207/production-hashes.json | Production module snapshot; adapters change only fixture CA and absolute child paths; UI copy adds result instrumentation and timeout, native entry copy changes only module paths |
| checks/signup-launch-20261207/release-entry-result.json | Built production binaries: egui rejects native handoff, native rejects mismatched region, native Help lists the command; expected exit codes and no proof in diagnostics |

These checks use fake proofs only; no live email/server or user's running window
was used. No URL association/registry/default-browser state was changed. Source
Desktop `processDeepLink` dispatches SSO/Duo/import callbacks, not personal Signup;
Windows gpui 0.2.2 stores on_open_urls but has no dispatch caller. OS installation/
delivery remains pending, as do invitation/policy and pixel/keyboard/a11y parity.
CLI arguments can be visible to local process inspection; redacted Rust state
does not conceal argv. All five gates passed (`gates.json`): fmt, strict clippy,
29 existing tests, all binaries and rustdoc. Eleven authored helper/adapter files
were hashed and removed, fake fixtures/results/probe retained, server stopped.
Existing vendor deprecation/cfg warnings and proc-macro future notice remain.

## Signup state, native cards and controlled Login — 2026-12-07

`src/signup.rs` owns memory-only Start/CheckEmail/Password/Confirm/Expired/Created
state. `DesktopVault` exposes worker operations; `src/gpui_signup.rs` provides
native cards, source warning text, a masked bound-link input, strength display,
consent and breach checkboxes, error/status and Cancel/Escape. Normal auth paths
drop Signup state. Finish success transitions to Created before automatic Login;
failure after that point cannot submit/finish/back into another registration.

| Evidence | Verified scope |
|---|---|
| checks/signup-flow-20261207/native-result.json / native.log / requests.json | Public Desktop methods through fixture-only CA transport; 50 HTTPS requests; disabled gate; self-host consent false; email/check/verify/expired/reset; mismatch; weak No; Lock; strong V2 Login/Sync and offline cache; failed Login with exactly one finish; Authenticator challenge handoff; explicit finish retry; expired finish; pre-assessment cancellation; exposed/combined warning and breach HTTP failure |
| checks/signup-flow-20261207/sdk-result.json / sdk.log | Pinned original SDK independently opens keys from native direct/retry finishes using master-password unlock; wrong password and modified signed state rejected; unexpected live fetch forbidden |
| checks/signup-flow-20261207/native-ui-result.json / native-ui.log | Seven instrumented GPUI states on isolated desktop/profile: Start, disabled, CheckEmail, Password, warning dialog, Expired, Created; timed clean exit 0; user's running old application untouched |
| checks/signup-flow-20261207/production-hashes.json | Production module snapshot for the public controller probe; transport adapter adds only fixture CA, absolute child paths and fake breach URL; formatting subsequently applied |
| checks/signup-flow-20261207/docs-result.json | Flat docs links, unique acceptance keys, one H1 per page and balanced fences |

No live email/account/breach query was sent. Registration proof/password are
fake fixture values. Native smoke verifies launch/render-path/shutdown only;
it does not certify mouse/keyboard, focus order, pixel layout or accessibility.
Manual email-link entry is interim; OS URL/protocol delivery, invitations and
organization policies remain pending. The complete reconstruction goal is not
achieved by this checkpoint. All five final gates passed in
`checks/signup-flow-20261207/gates.json`: fmt, strict all-target/all-feature
clippy, 29 existing tests, all binaries and rustdoc. Vendor deprecation/cfg
warnings and the existing proc-macro future-incompatibility notice remain.
Sixteen authored helper/adapter files were hashed and removed; fake fixtures,
logs, results and probe binaries remain. No permanent testcase was added.

## Signup password-strength parity — 2026-12-07

`registration::password_strength` now follows the source's 256 UTF-16-unit cap,
ordered/deduplicated global words plus ASCII-split email-local context, and
ECMAScript trimming (BOM included, NEL excluded). The source JS package is zxcvbn
4.4.2. Production remains Rust: the existing zxcvbn 3.1.1 engine is vendored with
an opt-in 256 entry point and JavaScript repeat/date/sequence matching; SDK callers
keep the original 100-character/native-matching entry point. Surrogate units are
mapped injectively for indexing and restored when computing sequence ordinals.
Passwords used for key derivation are never transformed by the meter.

| Evidence | Verified scope |
|---|---|
| checks/signup-strength-20261207/cases.json / source-result.json / native-result.json | Actual source PasswordStrengthService and declared JS dependency vs public native wrapper, 130 cases: long prefixes, 256-unit boundaries, empty input, email context, supplementary/private-use Unicode, trim/date whitespace, line terminators, repeat/sequence edges; no score differences |
| native-sequence.log / native-result.json | Original SDK long-password score remains 1 where new source-compatible API returns 4; eight original regex cases and original zero-delta sequence behavior remain unchanged; oversized email context rejected |
| unicode-check.log / sequence-check.log | Expanded differential first exposed eight regex and three zero-delta sequence score differences; fixed through the opt-in matching mode, not per-case score overrides |
| vendor-result.json / vendor/zxcvbn-3.1.1/HARBOR-PATCH.md | Only lib.rs and matching/mod.rs differ from installed crate; 15 package files including scoring formulas, dictionaries and MIT license are byte-identical; source/patch/wrapper hashes recorded |

Authored source/native probe files were removed; fake corpus/results and helper
hashes remain. No account, email, HIBP or running user app was contacted in this
pure scoring stage. Signup cards, warnings, state/worker/URL handling and automatic
Login/Sync still require implementation and end-to-end/native visual checks.
The source-meter mismatch recorded below is resolved for this new API; it remains
an intentional compatibility property of the unchanged SDK entry point.

Final gates (`checks/signup-strength-20261207/gates.json`): fmt, strict all-target/
all-feature Clippy, 29 existing tests, build-bins and rustdoc passed. Original
vendor/proc-macro warnings remain. No authored permanent tests were added; the
vendored package retains its existing source tests and original MIT license.

## Signup preflight — 2026-12-07, original preflight-stage evidence

`registration/preflight.rs` adds bounded selected-server config settings, source
regional marketing defaults, password/confirm/hint validation and a personal
verification-link parser bound to the selected vault origin/deployment path.
Retained proofs zeroize and Debug omits links/tokens. Unsupported invitation or
duplicate query parameters are rejected. Desktop exposes locked-state settings
and link verification; Registration.finish now also rejects a hint equal to the
password before generating keys. No Signup button or new GPUI route is enabled yet.

The HIBP helper uses the source SHA-1 range protocol and Add-Padding header; only
five uppercase hash characters leave the client, without bearer/cookie. HTTP,
malformed and oversized replies fail explicitly rather than becoming a clean
password result. This is stricter than source AuditService.passwordLeaked, which
does not inspect response status; its strict sibling does. No real HIBP request
or verification email was sent in these checks.

| Evidence | Verified scope |
|---|---|
| checks/signup-preflight-20261207/source-result.json | Actual BaseResponse/ServerConfigResponse executed for nine settings cases; actual compareInputs validator plus source UTF-16 form rules for nine password/confirm/hint cases; actual AuditService range builder/parser for three cases, including legacy HTTP-error behavior; original source hashes |
| checks/signup-preflight-20261207/native-result.json / source-flow-result.json | Nine native settings/form cases; four accepted/eight rejected verification links, bound email verification and rejected expired proof; five padded breach requests including HTTP/malformed/size failures; 42 production module hashes, 19 fake HTTPS requests, no cache |
| same source/native results | Actual source PasswordStrengthService with declared zxcvbn 4.4.2 compared with installed native SDK on nine fake passwords; one 122-UTF-16-unit case scores 4 in source and 1 in SDK because SDK truncates at 100 characters, while source caps at 256 units |
| server-stopped.json / helper-hashes.json | Fixture stopped; ten authored helper files removed, fake fixtures/results/source hashes and JS oracle dependency retained; no permanent tests or user-app interaction |

The strength difference is recorded as unfinished parity work; the SDK's
100-character estimator was not silently substituted into Signup. Remaining:
source-compatible strength/weak-exposed warning, GPUI Start/CheckEmail/Finish/
expired cards, worker/focus/Enter/Cancel, URL/OS delivery, automatic login and
end-to-end native/source verification. These preflight results do not complete
Signup or the full docs goal.

Final gates in `checks/signup-preflight-20261207/gates.json`: fmt, strict all-target/
all-feature Clippy, 29 existing tests, build-bins and rustdoc passed. Existing vendor
warnings and occasional Windows incremental-finalization sharing notes remain;
the checks exited successfully. No new dependency was added to the production app.

## V2 personal-vault integration — 2026-12-07

This section supersedes older notes saying V2 always stops before Sync/cache.
Production Session now retains verified V2 state and optional authenticated cache
metadata. SDK helpers handle XAES fields and typed item-key wrapping. server_blob
projects verified content into encrypted internal fields for existing native
read/search/history/custom-fields/editor/export paths. Authenticated type overrides
outer metadata; partial/PAM and organization items are skipped and remain outside
this personal implementation. Malformed blobs fail without legacy fallback.
Create/edit/clone send blob-only sensitive data and verified encryptedFor/key ID.
Attachments/localData preserve their key; source attachment request maps are kept.
Legacy fields inside V2 accounts upgrade on save; User fallback is preserved via
typed wrapping rather than silently changing an attachment key.

| Evidence | Verified scope |
|---|---|
| checks/v2-integration-20261207/source-flow-result.json | 41 production module hashes; source copies differ only by explicit module paths and one fixture-CA injection; HTTPS validation, redirect refusal and timeout retained; 44 fake requests, 12 writes decrypted by actual pinned SDK |
| checks/v2-integration-20261207/native-result.json / writes.json | Public Desktop Login/Sync/read/edit eight types, hidden custom fields, history/password change, search projection, new note/clone and export ten items; nine writes retain unknown root/type-data content; clone strips attachments/passkeys |
| same native result / native-flow-mixed.log | Lock/offline unlock without requests, wrong password, restart and refresh/Sync; reprompt and hidden/read-only gates; tampered token state stops before Sync/cache, bad blob stops before cache; cache signed state is reverified |
| mixed-seed.json / writes.json | Actual SDK accepts initial missing-item-key blob and legacy-field cipher in modern account; native edits both, SDK opens both writes; source User fallback and its attachment filename/key remain valid |
| source-flow-result.json / server-stopped.json | Fixture stopped and seven authored helper files removed; no permanent tests, no live account and no changes to user's running app |

The first fixture missed API response defaults for a newly created note; its SDK
response adapter was corrected. A later rerun hit the existing export overwrite
guard; the owned previous export was archived, then the fixture reset and the
full flow passed. These were fixture corrections, not weakened product checks.
V2-specific challenge completion, source metadata-model edge differential,
organization/PAM/key-rotation flows, Signup UI and live/native visual verification
remain pending. This evidence does not certify the full docs goal.

Final gates (`checks/v2-integration-20261207/gates.json`): fmt, strict all-target/
all-feature Clippy, 29 existing tests, build-bins and rustdoc all passed. Vendor
deprecation/cfg and existing proc-macro future-compatibility warnings remain.

## V2 signed-state and blob codec — 2026-12-07, original codec-stage evidence

`src/v2_crypto.rs` uses installed Bitwarden core/crypto 4.0, synchronous verified
account-state initialization and the SDK DataEnvelope/versioned-sealable macro.
`schema.rs` ports the pinned CipherBlobV1 schema, validates all eight kinds and
clears parsed secrets on drop. The codec retains authenticated unknown JSON;
kind comes from the authenticated payload, not unsigned outer type metadata.
Source item-key default/reuse, fresh CEKs, format_version 1, VaultItem namespace
and payload version "1" interoperate with actual SDK WASM, not a second local
implementation of the format. Production does not execute Node/Bun.

| Evidence | Verified scope |
|---|---|
| checks/v2-crypto-20261207/sdk-fixtures.json | Actual pinned SDK 0.2.0-main.1277 encrypted/decrypted views for eight types, common fields/history and Login URI/TOTP/passkey |
| checks/v2-crypto-20261207/native-fixtures.json / roundtrip-result.json | Native opens all eight SDK blobs; SDK opens 16 fresh/reused native seals and compares every view field except the intentionally fresh item key; reused plaintext keys match; eight unknown-field native roundtrips |
| checks/v2-crypto-20261207/native-tamper.log | Four mutated account crypto fields rejected; missing signing metadata rejected; signed-public-key omission accepted; unsigned claimed securityVersion ignored; validly sealed future payload and other namespace rejected; per-kind malformed format/envelope/item key rejected |

The probe initially compared randomized wrapped-key ciphertext and then compared
fresh plaintext keys; both were invalid oracle assumptions and were corrected.
Source cipher types are BankAccount=6, DriversLicense=7, Passport=8; the probe now
uses the actual artifact enum. Full V2 login/Sync/cache/reprompt/write integration,
partial-view/permission/attachment projection, source metadata-model edge oracle,
and fake-HTTP no-Sync/cache checks remain pending. No live account, visual/a11y
claim or data migration is covered by this codec evidence. V2 login still stops
after signature verification; the codec must not be treated as a completed vault.

Final gates in `checks/v2-crypto-20261207/gates.json`: fmt, strict all-target/all-feature
Clippy, all 29 existing tests, build-bins and rustdoc passed. Documentation check:
10 files, 139 unique acceptance IDs, 35 valid local links and balanced fences.
Two authored helper files were removed; fixture data, helper hashes, logs and
result JSON remain. No permanent tests were added and the user's old app was untouched.

## Modern password prelogin and independent unlock — 2026-12-07

Production password_prelogin.rs fetches one unauthenticated /api/config snapshot
per attempt and POSTs identity/accounts/prelogin/password. The source flag defaults
false: API mode ignores response salt; SDK mode uses the supplied salt, falling
back to normalized email for null/missing while preserving an empty string.
API BaseResponse case/null precedence differs from SDK typed parsing and is kept
separate. Metadata preserves the selected salt; server::derive trims/lowercases
at the boundary without changing password bytes. Source modern minima apply to
prelogin and nested unlock; existing native upper bounds remain.

PendingLogin owns a Zeroizing password because nested MasterPasswordUnlock may
use a different salt/KDF from authentication. No password is serialized or exposed
through Debug. Valid nested unlock works without a top-level Key; malformed or
tampered nested data cannot fall back to a valid Key. Existing token/challenge/
cancellation/Sync/cache commit gates remain. V2 account keys still fail before
Sync/cache; this stage does not complete V2 signed-state/blob/Sync/write support.

Cache header.kdf gains optional kdfSalt only when selected metadata differs from
email. Open and item reprompt use that authentication derivation. Legacy email
headers stay unchanged and there is no migration rewrite. New salt metadata is
authenticated, including changed spelling that derives the same normalized key.
Old binaries cannot open entries requiring a different authentication key from
email derivation; they must retain those bytes.

| Evidence | Verified scope |
|---|---|
| checks/password-prelogin-20261207/source-result.json / source-cases.json | 24 curated inputs: 23 actual source DefaultPasswordPreloginService/API/model plus pinned SDK executions and one separately observed SDK panic; one flag read, API/SDK spelling/null/salt differences, PBKDF2/Argon2 minimums; original source hashes |
| checks/password-prelogin-20261207/normalization-cases.json | 5 actual LegacyCompatKeyService.makeMasterKey cases, with performance decorators removed only in evaluator; source salt trim/lowercase and unchanged password, independent Node PBKDF2/authentication-hash vectors |
| checks/password-prelogin-20261207/core-result.json / core-final.log | All 24 native model cases, 12 master keys compared to actual pinned SDK PureCrypto output, 5 normalization vectors; 9 direct/2FA/cache/reprompt flows using public Desktop entry points and a fixture-CA-only transport adapter |
| checks/password-prelogin-20261207/requests.json | Source normalized email-only prelogin requests; source authentication hash; independent unlock salt/KDF, including Argon2; one config/prelogin across repeated challenge/error/correct-code retries; no legacy fallback on modern HTTP 500 or malformed/missing/flat data; config-500 logged default, malformed selected flag rejected |
| checks/password-prelogin-20261207/profiles-final | Fake encrypted caches only; correct/wrong password, offline reopen and item reprompt with custom/empty salt; five salt-tamper variants retained unchanged, including same-normalized-key spelling; legacy headers omit new salt; failure/V2/cancel paths create no authenticated cache |
| checks/password-prelogin-20261207/source-sdk-panic-note.json / unlock-minimum-note.json / initial-probe-note.json | SDK panics on Argon2 parallelism zero; native rejects. SDK also rejects one-iteration modern Argon2 unlock, so modern source minima apply to both derivations. Initial fixture conflated a repeated provider challenge with invalid-factor error; fixture corrected and both behaviors asserted |
| checks/password-prelogin-result.json | Source/production hashes, final gates, documentation checks, request assertions and helper cleanup |

Compatibility differences are explicit: only modern HTTP 404/405 falls back to
the old flat API endpoint. Config transport/HTTP/JSON failure is logged and uses
the source default; there is no persisted config fallback/override cache. A
malformed selected flag is rejected. Replies are bounded to 1 MiB, salt to 1024
bytes, and existing native KDF maxima remain. Typed serde errors are replaced by
a generic message so a server-controlled string cannot enter an error chain.
The SDK parallelism-zero panic is not copied into native. The source evaluator
uses collectors/stubs rather than the full Angular/RxJS/router runtime.

No real account/server/email, new GPUI visual/a11y audit, V2 signed-state/blob
support, cross-platform runtime or Signup end-to-end is claimed. Email/YubiKey/
new-device UI probes from earlier stages were not rerun; this stage checks the
shared protocol/continuation code with Authenticator and existing tests.
Authored throwaway helpers are removed; fake profiles/keys/binaries/logs remain.

Final gates all exited 0: `cargo fmt --check`,
`cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`
(12 library + 10 Desktop + 7 structured = 29 existing tests),
`cargo build --bins`, and `cargo doc --no-deps`. Existing vendor deprecation/cfg
and proc-macro-error2 future-incompatibility warnings remain; none were suppressed.
No permanent tests, dependency upgrade or cache migration was introduced.

## Registration service and V2 key creation — 2026-12-07

This is a backend service stage, not a completed Signup UI or new-account Login.
Production registration.rs starts registration on the selected identity service,
accepts null/204 or a bounded token, verifies an emailed token and posts a typed
finish model. Context binds email/server/proof in memory with redacted Debug;
JSON/proof buffers are zeroizing. The source email/name payload is retained;
empty name becomes null and consent is explicit. Desktop rejects all three
operations when a local/server vault is open or a login challenge is pending.
Registration success never authenticates, creates a local vault or writes cache.

Bitwarden core/crypto/identity 4.0 crates supply V2 XAES/RSA/ML-DSA44/security-state
generation and typed models; SDK memory hardening remains enabled. The generated
key context is dropped before network IO. Pinned WASM SDK environment KDF differs
from the published native core default on self-hosted servers. The native adapter
therefore selects the source KDF and uses SDK public state/key/derive helpers:
Argon2id 6/32MiB/4 for bitwarden.com/eu hosts/subdomains, PBKDF2/600000 otherwise.
The initial mismatch and oracle-only synthetic Response.url/module-path issues
are recorded, rather than silently changing the source cryptographic behavior.

| Evidence | Verified scope |
|---|---|
| checks/registration-service-20261207/source-service-result.json / email-cases.json | Actual source API start/null/token/204/error/click methods and finish-to-SDK mapping with omitted web-only tokens; 17 cases from actual Angular 21.2.17 email regex; source hashes; collectors, not full Angular runtime |
| checks/registration-service-20261207/source-kdf-cases.json / sdk-oracle-request.json | Actual pinned SDK registration request and 11 actual host/KDF cases, including US/EU, self-hosted, Gov, spoofed suffix, port and path; HTTP collected in memory without live traffic |
| checks/registration-service-20261207/core-result.json / core-complete.log / requests.json | Native Rust service with fixture CA transport adapter; actual source prefix plus KDF-only probe; start/click/finish, error/body/type/size/URL/redirect rejection, verbatim name/email/consent, subpath, no local cache/vault mutation, open-vault and pending-login guards |
| checks/registration-service-20261207/sdk-unlock-result.json / sdk-unlock-complete.log | Native-generated account keys opened by the pinned WASM SDK, signed public key/security state verified, wrong password and modified signature/security state denied; exact source authentication hash/KDF/model keys; no raw password/bearer/cookie in finish requests |
| checks/registration-service-20261207/initial-kdf-drift.json / requests-initial-argon-drift.json | Initial default-KDF difference and the compatibility fix; initial fake data retained separately |
| checks/registration-service-result.json | Final source/production hashes, gate results, documentation checks and actual native-launch smoke scope |

Native limits beyond the source service are name 1024 bytes, password 4096 bytes,
proof 16 KiB and reply 64 KiB. Source password/hint lengths use UTF-16 units.
Typed finish success requires valid JSON; clicked success ignores the body.
All HTTP used owned fake HTTPS/CA; source SDK HTTP was collected in memory.
No live email/account, original Angular desktop runtime, Signup UI, deep link,
expired-link screen, strength/breach/policy UI, disabled-registration gate,
marketing defaults, automatic login, modern Login/Sync or organization invites
are claimed. Existing native authentication remains legacy-key oriented; no
Create account action is exposed prematurely. No permanent tests were added.

Final gate: `cargo fmt --check`, strict all-targets/all-features Clippy, `cargo test`
(29 existing tests), `cargo build --bins`, and `cargo doc --no-deps` all exited 0.
The actual new binary opened a stable main GPUI window and closed normally with
exit 0 on its own desktop/profile; this is launch/close smoke, not Signup UI or
pixel/a11y validation. Existing vendor warnings and the Windows incremental
finalization os-error-32 note remain in logs; Clippy still exited 0. No vendor
warnings were suppressed and no unrelated caches were cleaned.

## Password hint and 2FA recovery handoff — 2026-12-07

Production: auth_help.rs validates source hint email (plus native length/control
bounds), uses the existing secure Session client for an unauthenticated email-only
POST /api/accounts/password-hint, accepts 2xx/204 without parsing the ignored body,
and reports status/transport errors without displaying server response content.
It builds US/EU/self-hosted recovery URLs, retaining base paths and rejecting
unsafe addresses. Desktop permits hint only while locked with no pending login.
GPUI adds the source native Hint card/environment/email/Request/Cancel route,
Enter submission, success text/Login return, error retry, Escape and stale-worker
cancellation. It adds the source system-browser /#/recover-2fa action on actual
2FA, retaining pending proof/deadline and omitting credentials/query. The first
native Login's optional Authenticator field/read path is retired in favor of
challenge routes; legacy backend/egui OTP behavior remains. No new dependency,
vault/cache/remember schema or permanent tests.

| Evidence | Verified scope |
|---|---|
| checks/auth-help-20261207/source-result.json / source-cases.json / source-urls.json | 7 actual PasswordHint submit/validation/Cancel cases and request model; actual ApiService method flags; 6 actual recovery/environment URL cases with router/toast/API/launch collectors; source HTML/directive/locale inspected; source hashes |
| checks/auth-help-20261207/core-result.json / core.log | Source cases matched via actual helper/Desktop; owned HTTPS email-only/no bearer/cookie, verbatim payload, empty/non-JSON/202/204 success, 400/429/500/redirect errors without body leak or redirect follow, base path, transport failure, unsafe URL rejection; fake local vault/cache/remember/preferences unchanged; unlocked/pending guards |
| checks/auth-help-20261207/native-result.json / native-exit.json | Owned isolated desktop HarborAuthHelp20261207, 39 render frames; actual hint card/workers, password wipe, required, Enter success, HTTP error/retry, environment state, Escape/email retention, Cancel rejects held late result without changing vault; recovery launch collector preserves proof/deadline and denies new-device; ordinary challenge Login and plain Authenticator Enter still work exactly once |
| checks/auth-help-20261207/native-failure-note.json / native-diagnostic.json | Initial real native panic and redacted diagnostic: email acquired a newline from propagated Enter; observed shape_line/input layout frames retained in the note |
| checks/auth-help-result.json | Exact source/production hashes, 136 unique AC headings/35 valid local links, balanced fences and one H1 per docs page |

Native testing found single-line InputState.enter propagating its action; without
an auth form consumer, simulated IME processing appended a newline before submit
and Input TextElement panicked during shape_line. The shared auth root now consumes
that propagated action while existing PressEnter subscriptions submit once.
Unlocked input actions continue propagating. This fixes the actual cause without
trimming data after insertion or changing the dependency. Reproduction and the
same hint/plain-Authenticator key dispatch pass. A later temporary driver compile
error borrowed a fixture string for a static input value; making that fixture an
owned String fixed only the driver. Diagnostic helpers are not production code.

Only a copied Session client trusts the fixture CA. The verification wrapper
references original modules with explicit advanced_search child paths; GPUI copy
adds a frame counter/method driver and replaces its recovery open_url call with a
URL collector. No real email or browser navigation occurred. Native retains the
entered hint email in memory on return; full original-router remembered-email
rehydration is unverified. Native email bounds/control rejection and existing
HTTPS-only environment policy are deliberate boundary differences.

Cancel cannot undo an email request already accepted by a server; it rejects late
UI/session results. Recovery handoff is not proof of completing web recovery.
Registration Start/Finish and org invites remain unimplemented, with no browser
shortcut substituted. No full Angular/router, live email/account, physical
keyboard/pointer, pixel or a11y claim. The user's PID 134112 was untouched; owned
server stopped and authored throwaway sources removed after use, with fixture
profiles/certificates/binaries/logs/results retained.

Final cargo fmt --check, strict Clippy all targets/features, all 29 existing
tests, build --bins and rustdoc pass. Existing vendor cfg/deprecation and
proc-macro-error2 future-compatibility warnings remain. Latest main binary is
target/debug/harbor-vault.exe. Other incomplete requirements remain full-goal work.

## Remember two-step login on Windows — 2026-12-07

Production: remember_device.rs adds a separate versioned DPAPI store (token limit
16 KiB/file limit 64 KiB) bound to Windows user plus account/server/device entropy.
It uses UI-forbidden CryptProtectData/CryptUnprotectData, zeroizes native buffers
before LocalFree, and writes encrypted pending files atomically. Existing
windows-sys gains its Cryptography feature; no new crate or vault/cache format.
server_cache.rs exposes its existing account hash internally for scoped paths.
login_challenge.rs implements explicit OTP > stored provider 5 > empty, clears
proof on nonempty HTTP 400 provider challenges, preserves it through new-device
OTP, and handles source TwoFactorToken property casing. Session carries pending
remember state; Desktop saves it after key/Sync/cache commit, reports read errors
with online fallback and save errors alongside authenticated success. Sign out
preserves this separate proof. GPUI adds the source unchecked 30-day checkbox
with a minimum 32px target, disables it while busy/on unsupported platforms, keeps
it on API retry and resets on method/Lock/account/mode changes.

| Evidence | Verified scope |
|---|---|
| checks/remember-device-20261207/source-result.json / source-cases.json / source-replies.json | 4 actual LoginStrategy.buildTwoFactor precedence cases, actual processTwoFactorResponse + TokenService set/get/clear preserving another email, actual TokenRequest/PasswordTokenRequest/TokenTwoFactorRequest remember serialization; 7 BaseResponse property cases; source checkbox/reset inspected; source hashes retained |
| checks/remember-device-20261207/core-result.json / core.log | Real Windows DPAPI roundtrip, no plaintext, account/server/device swapped-blob rejection, malformed/oversize/unsupported version retains bytes; 7 source reply cases, strict issued-token validation and pending failure preserves old/pending data; actual HTTPS KDF/key/Sync/cache, remember=1/provider 5=0, logout persistence, explicit OTP precedence/unchecked behavior, expired token clearing, reported corrupt-read fallback/save-failure success, invalid-key and held-token/Sync cancellation never persist new proof/cache |
| checks/remember-device-20261207/native-result-1.json / native-result-2.json / native-exit-*.json | Two distinct native processes on owned isolated desktop HarborRememberDevice20261207, final 117 + 10 render frames; actual worker/checkbox state, wrong-code retry retains choice, Email/YubiKey switch resets, issued proof persists through Sign out, rejected provider 5 clears it, replacement token saved; fresh process DPAPI load/provider 5 still requires new-device OTP, succeeds after verification and retains identical remember bytes |
| checks/remember-device-result.json | Exact production/source hashes, 10 encrypted fixture records inspected, 134 unique BDD headings/35 valid local links, balanced fences/one H1 per page |

Source stores a global email-only disk record; native deliberately scopes it to
server/account/device and protects it for this Windows user. It is independent
of logout and is not portable vault data. The label requests 30 days; server
response governs expiry, with no fabricated client deadline. Provider 5 still
requires the password grant and all ordinary key/Sync/commit checks. Non-Windows
secure storage remains unimplemented and the checkbox is disabled with a reason.

Only a copied Session client trusts the owned fixture CA; original modules are
referenced through the verification wrapper, with explicit advanced_search child
paths. Private Store path access and GPUI render/method drivers are verification
adapters only. Native checkbox state is driven programmatically, not a physical
pointer. A policy rejection blocked recursive cleanup of owned fake profiles;
verification continued using fresh profiles without deletion. Initial and final
fake profiles remain. Authored helper sources are removed after use; certificates,
profiles, encrypted bytes, binaries and result/log files remain. The owned server
was stopped and user PID 134112 remained untouched.

Miri is unavailable on the active stable Windows toolchain (diagnostic in
checks/remember-device-miri.log); platform DPAPI was exercised natively with
adversarial inputs. No full Angular/Rx runtime, real account/server 30-day expiry,
other-OS secure store, physical checkbox/hardware/pointer, pixel or a11y proof.
The DPAPI ownership/entropy/UI/free contract was checked against Microsoft:
[CryptProtectData](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata),
[CryptUnprotectData](https://learn.microsoft.com/en-us/windows/desktop/api/dpapi/nf-dpapi-cryptunprotectdata).

Final cargo fmt --check, strict Clippy all targets/features, all 29 existing
tests, build --bins and rustdoc pass. Existing vendor deprecation/cfg and
proc-macro-error2 future-compatibility warnings remain. Latest main binary:
target/debug/harbor-vault.exe. The full project goal remains active; the scoped
limits above and other incomplete requirements still need work.

## YubiKey OTP sign-in — 2026-12-07

Production: login_challenge.rs adds Yubikey provider 3, source priority/order
among supported native methods, and a shared private provider-ID mapping for
classification, request forms and advertised methods. Trimmed OTP preserves case
and content. server.rs reports a YubiKey continuation for legacy login challenges;
its initial optional code remains Authenticator. gpui_preview.rs adds the source
instruction/chooser label and configures the verification input as masked for
YubiKey, replacing the entity/undo state when switching methods. Enter, required,
busy, deadline, cancellation, token/key/Sync and commit gates remain shared.

| Evidence | Verified scope |
|---|---|
| checks/yubikey-login-20261207/source-result.json / source-cases.json / source-tokens.json | 32 actual DefaultTwoFactorService priority/order/selection cases over Email/Authenticator/YubiKey; 3 actual TwoFactorAuth.submit + TokenTwoFactorRequest/PasswordTokenRequest/base-model cases; trim/case/newDeviceOtp/provider 3/remember 0; original password/autofocus/verbatim HTML and locale labels inspected; source hashes retained |
| checks/yubikey-login-20261207/core-result.json / core.log | 28 nonempty supported source cases matched through actual HTTPS login/selection; real fixture KDF/account envelope/Sync/cache; provider 3, uppercase rejection, whitespace trim, wrong-code retry/fixed deadline, required/no Resend/unavailable choice, new-device chain and repeated provider selection, legacy challenge message/initial Authenticator scope, cached Unlock, expiry/unsupported provider and cancellation before token/cache commit |
| checks/yubikey-login-20261207/native-result.json / native-exit.json | Owned isolated desktop HarborYubiKeyLogin20261207, 53 render frames; actual card/chooser/workers, all three method switches and input reset, mask argument configuration, required/no Resend, actual GPUI Enter key dispatch exactly one token request for wrong/correct OTP, timeout closes chooser, Cancel rejects held token and preserves old cache, cached Unlock |
| checks/yubikey-login-20261207/production-hashes.json / requests.json | Exact production hashes and fake HTTPS method/path/provider trace; no proof/code/token values logged |

Verification copies alone trust the owned fixture CA and expose an accelerated
private deadline. Native adds a render counter and records the input helper's
masked argument; the helper and dependency's masked setter were inspected. This
proves mask configuration, not painted pixels or accessibility. Enter dispatch
runs outside the entity update through GPUI's focused input handling; no manual
InputEvent emission is used for YubiKey Enter. No production TLS/time changes,
dependencies, permanent tests or raw hardware adapters were added.

The initial core probe incorrectly expected a YubiKey challenge message while
supplying an Authenticator code to a YubiKey-only fixture; that fixture returned
its generic invalid-code response. The corrected probe separately checks the
challenge message with an empty initial code, rejects reinterpretation of a
YubiKey OTP in the legacy Authenticator field, then confirms legacy TOTP success.
No production workaround was made; initial failure log is retained.

Limits: no actual YubiKey, OS keyboard injection, USB/NFC, full Angular/browser
runtime, pointer/pixel or platform a11y proof. Keyboard OTP is distinct from
WebAuthn/passkey. Duo/WebAuthn, remember-device persistence, recovery/SSO/TDE,
modern crypto and forced password-change UI remain full-goal work. User PID
134112 was untouched; owned server stopped and authored throwaway sources removed
after verification. Aggregate: checks/yubikey-login-result.json.
Final cargo fmt --check, strict Clippy all targets/features, all 29 existing
tests, build --bins and rustdoc pass. Docs have 133 unique AC headings and 35
valid local links, balanced fences and one H1 per page. Existing vendor and
future-compatibility warnings remain; Clippy also emitted a Windows incremental
finalization note (os error 32) and exited zero. Latest main binary is
target/debug/harbor-vault.exe; the user's older window remains untouched.

## Email 2FA and native method selection — 2026-12-07

Production: login_challenge.rs accepts advertised Email provider 1, keeps supported
methods and the optional bounded masked email hint in memory, uses source default
Authenticator priority and Email-first choice order, preserves selection across
repeated challenges, trims factor codes, and sends the password/device proof to
/two-factor/send-email-login without bearer. desktop.rs activates Email after
storing pending state so delivery errors retain the route for retry. Automatic
send happens once per attempt; explicit Resend can repeat. Switching clears code
without extending five minutes. gpui_preview.rs adds Email description/Resend and
the native Select another method modal; timeout/Lock closes it. Existing token
acceptance, cancellation and cache-commit gates remain unchanged.

| Evidence | Verified scope |
|---|---|
| checks/email-twofactor-20261207/source-result.json / source-cases.json | 24 actual DefaultTwoFactorService provider/default cases; actual Email ngOnInit/sendEmail methods and request base/model, with promise/API/state collectors; automatic once/resend/failure/busy; exact password-flow body and API authentication flags; source hashes |
| checks/email-twofactor-20261207/core-result.json / core.log | 12 supported source cases matched through actual HTTPS login/selection, not reconstructed native logic; actual KDF/account envelope/Sync/cache; Email automatic/resend/trimmed leading-zero code, unavailable choice rejected, method order/default/switch, repeated-provider reply retains Email without resend, new-device OTP retained through Email, delivery failure/expiry/cancel while send held, malformed hint/unsupported provider rejected, cached Unlock has no network |
| checks/email-twofactor-20261207/native-result.json / native-exit.json | Owned isolated desktop HarborEmailTwoFactor20261207, 91 render frames; actual workers/card/modal, Escape key dispatch closes only chooser, method selection clears code, one automatic send across switches, explicit Resend and InputEvent Enter retry/success, expiry closes modal, delivery error/recovery, Cancel during held automatic send preserves old cache, cached Unlock |
| checks/email-twofactor-20261207/production-hashes.json / requests.json | Exact production hashes and fake HTTPS path/method/scenario trace, no credential/proof/code/token values logged |

Only verification copies trust the fixture CA and expose a private deadline
accelerator. The native render counter/method driver wraps copied GPUI source;
other modules point to original files, with explicit advanced_search child paths.
Production HTTPS/time behavior is unchanged. Initial core invocation lacked its
own profile directories and failed before network; creating those fixture
directories resolved it. No production change was made for that fixture error.

Limits: supported chooser includes Email/Authenticator only. Other provider
priorities/options, remember-device persistence, recovery, SSO/TDE, modern crypto
and forced password-change UI remain full-goal work. No live account/email, full
Angular/Rx runtime, source paste auto-submit, physical keyboard, pointer/pixel or
platform accessibility proof claimed. Enter is a component event; Escape is GPUI
key dispatch. User PID 134112 was untouched. No permanent tests/dependencies or
production TLS exceptions were added; authored probe sources are removed after
use and the owned loopback server is stopped. Aggregate: checks/email-twofactor-result.json.
Final cargo fmt --check, strict Clippy all targets/features, all 29 existing
tests, build --bins and rustdoc pass. Docs have 132 unique AC headings, 35 valid
local links and balanced fences. Existing vendor deprecation/cfg and future-
compatibility warnings remain; test compilation also reported Windows incremental
finalization os error 32, then exited zero. Latest main binary remains
target/debug/harbor-vault.exe; the older user window is untouched.

## New-device OTP and Authenticator continuation — 2026-12-07

Production: new login_challenge.rs owns source reply classification, zeroizing
memory-only derived master/hash/codes and the five-minute challenge lifetime.
server.rs shares successful token/key/Sync completion with legacy login and
rejects mandatory reset, Key Connector and unsupported token types. desktop.rs
owns pending state and the cancellation/cache-commit gate. gpui_preview.rs adds
the native verification card, resend, retry, Enter/Back/Escape, timeout and stale
worker protection. Existing direct login, optional Authenticator and cached
Unlock contracts remain. No permanent tests or production TLS exceptions added.

| Evidence | Verified scope |
|---|---|
| checks/login-challenge-source-result.json / source-cases.json | 30 actual ApiService classifier cases with response-class adapters; actual TokenRequest and PasswordTokenRequest models; leading zero/verbatim device code, device/provider form; source timeout constant and continuation/resend call sites inspected |
| checks/login-challenge-core-result.json / core.log | HTTPS fixture with actual KDF, account envelope, full Sync and encrypted cache; NewDevice/Resend/wrong code/device→Authenticator; fixed deadline, transport/client/crypto cleanup, redacted Debug, unsupported provider/SSO/reset/connector/token type rejection; no cache before auth; cancel while token or Sync held; single-attempt control and accepted-token deadline phase; legacy connect/cached Unlock |
| checks/login-challenge-20261207/native-result.json / native-exit.json | Owned isolated desktop HarborLoginChallenge20261207; 64 render frames; actual sign-in/resend/complete workers, required/retry, component Enter event and GPUI Escape dispatch, route/input cleanup, timeout, late-result cancellation with unchanged cache, cached Unlock; accepted token suppresses verification deadline during held Sync |
| checks/login-challenge-20261207/requests.json / source-hashes.json | Loopback request path/method/fixture trace and exact production-source hashes; no proof/code/token values logged |

The original login strategy cancels its challenge timer once a token is accepted,
before Sync in the success handler. Native uses a separate token-response flag
and final commit gate: retry/resend/step transitions cannot extend five minutes;
accepted token stops verification expiry during Sync; manual Cancel can still
prevent cache commit. A commit already started may finish an authenticated cache
while the UI stays locked. No challenge itself grants vault access.

Verification adapters: copied Session client trusts only the owned fixture CA;
private helpers accelerate pending/UI deadlines and disconnect to an owned closed
port. The entry wrapper points to original source modules; copied advanced_search
has explicit child paths. No production clock/TLS bypass. An initial fake server
process was restarted after fixture edits; the initial native Escape probe tried
key dispatch inside an active entity update and was corrected in the harness to
dispatch outside that borrow. No production workaround was needed; initial log
is retained. Authored harness sources are removed after use; fixture profiles,
certificates, binaries and result/log files remain. The owned server was stopped.

Limits: new-device email OTP is distinct from email-2FA. Other providers/provider
selection, SSO/TDE, modern account crypto and forced password-change UI remain
unsupported. No live account/email, full Angular/Rx runtime, source paste auto-
submit, physical keyboard, pixel or accessibility parity claimed. The user's
running PID 134112 was untouched. Aggregate checks/login-challenge-result.json
records 131 unique BDD headings, 35 valid local links and exact source hashes.
Final cargo fmt --check, strict Clippy all targets/features, all 29 existing
tests, build --bins and rustdoc pass. Existing vendor deprecation/cfg and
proc-macro-error2 future-compatibility warnings remain. Latest main binary is
target/debug/harbor-vault.exe; the older user window remains running separately.

## Background personal server sync — 2026-12-07

Production: background_sync.rs/lib.rs adds pure five-minute/six-hour/revision
decisions; server.rs tracks successful Sync start time and performs revision-aware
background reads; server_cache.rs adds optional authenticated last_sync with legacy
None; desktop.rs applies scoped accountDeleted sign-out and locks even if cleanup
fails; gpui_preview.rs schedules the quiet worker, defers edits/dialogs/popovers/
SSH/other jobs, preserves idle/status, and rejects late unlocked results via the
existing Lock worker lifecycle. Manual Sync remains forced. No new production
dependency, native vault migration, permanent tests or live account use.

| Evidence | Verified scope |
|---|---|
| checks/background-sync-source-result.json / source-cases.json | 19 actual-source cases: MessagingMain.scheduleNextSync replacement/closed window, AppComponent checkSyncVault five-minute/six-hour cadence, DefaultSyncService.needsSyncing old/equal/new/missing/zero/negative revisions; virtual Date/timeout/observable/API collectors, source SHA256 retained |
| checks/background-sync-core-result.json / core.log | Source cases matched; HTTPS loopback uses actual Session/Desktop/Cache request/parser/writer code with fixture CA and virtual-clock adapters only. Cached Unlock has no network; unchanged revision skips full read/preserves grant and records timestamp; forced/changed reads update snapshot and clear grant; HTTP/malformed/decryption failures retain data/time; pending failure retains both encrypted cache/pending bytes and in-memory timestamp; legacy reads do not rewrite; negative revision removes only active fake account, preserving another account and local marker; cleanup failure still locks |
| checks/background-sync-20261207/native-result.json / native-exit.json | Owned isolated desktop HarborBackgroundSync20261207, actual GPUI cached Unlock/revision/full-read workers over HTTPS; five-minute/six-hour checks accelerated through controlled timestamps; draft/dialog/folder-popover deferral, unchanged idle/status, error/recovery, delayed worker Lock, encrypted reply reopen and deleted-account sign-out; render frames and exit recorded |
| checks/background-sync-20261207/requests.json | Loopback request path/method/scenario trace, including refresh, revision and full Sync; no access token/password/secret values logged |

Native probe initially found generic selection reconciliation clearing user status
after background completion. The fix snapshots/restores background status around
that common cleanup and leaves ordinary selection behavior unchanged. The initial
probe result is retained. The first loopback certificate was incorrectly a CA
end-entity and was rejected by rustls; regenerated as a non-CA certificate. A
fixture-only root trust anchor is injected in a copied Session client; production
HTTPS validation is unchanged. The verification entry wrapper points to original
modules, with explicit child-module paths for advanced_search and virtual UTC
clock only in copied Session/GPUI sources. Authored drivers are removed after use.

Limits: no full original Electron/Rx runtime, real account/TLS deployment, physical
keyboard, pixel/a11y, push notifications, offline write queue, modern cipher/key
rotation or simultaneous unlocked accounts. Native defers editable/dialog states
rather than refreshing beneath drafts. Failed cache save may leave decoded memory
newer while retaining old encrypted bytes/time, matching existing manual Sync.
Account-deletion proof covers fake active/local/other account files only. The
user's running PID 134112 was not moved, closed, captured or replaced.

Final gates pass: cargo fmt --check, strict Clippy all targets/features, all 29
existing tests, build --bins and rustdoc. Existing vendor cfg/deprecation/future-
compatibility warnings remain; Clippy also reported a Windows incremental-cache
finalization note (os error 32) and still exited zero. Docs audit checks 130 unique
AC headings, 35 local links, balanced fences, exact native/production hashes and
the final HTTPS request sequence. The owned loopback server was stopped and
authored Rust/Bun/PowerShell sources removed; fake profiles/certificates, binaries,
logs/results remain. Aggregate: checks/background-sync-result.json. Full project
goal remains active; the limits above are still unverified or unimplemented.

## Personal server export — 2026-12-07

Production: new export_policy.rs/server_export.rs; server.rs evaluates Sync policy
and exports raw fields; server_cache.rs authenticates/persists optional policy with
legacy Unknown; desktop.rs shares its existing writer with server sessions;
protected_transfer.rs accepts authenticated account KDF; vault_transfer.rs shares
its CSV row writer and summary; gpui_preview.rs permits server Export, shows
scope/policy/omission notices and keeps remote Import disabled. No production
dependency, vault migration, permanent tests or live account mutation.

| Evidence | Verified scope |
|---|---|
| checks/server-export-policy-source-result.json / server-export-policy-core-result.json | 970 cases: actual DefaultSync organization/policy methods, source data/mapper/restriction union and pinned SDK PolicyClient.filter_by_type compared with Rust; accepted/confirmed/other status, owner/admin/custom/user/provider, org enabled/usePolicies, policy types 5/10/15, duplicate/precedence/default-card cases; malformed/Unknown denied |
| checks/server-export-source-result.json | Actual pinned SDK 0.2.0-main.1277 decrypts eight-kind source account-encrypted V1 vector; actual source CipherView/type views, export constructors and Individual JSON/CSV builders produce expected payload; source SHA256 retained |
| checks/server-export-core-result.json / server-export-core.log | Public Desktop/Session cached-account exports match all eight JSON projections and CSV bytes; wrong master, legacy/denied/hidden/unknown-reprompt/corrupt/blob/incomplete JSON fail before file creation; restricted/gated counts, read-only export, fresh master and unchanged item grant, no cache mutation, Lock/Cancel/no-overwrite/remote Import gates; five prior local CSV byte fixtures still match; account PBKDF2 and Argon2 protected exports; actual Cache.write policy round-trip |
| checks/server-export-native-20261207/native-result.json / server-export-native-exit.json | Owned isolated native desktop HarborServerExport20261207; real cached Unlock and JSON/CSV/protected workers, required/mismatch/wrong-master forms, policy/restricted/legacy forms, frozen captured passwords and Lock rejecting late picker; render count and terminal exit recorded; save picker substituted in copied source |
| checks/server-export-sdk-result.json | Pinned SDK opens three native protected files (core PBKDF2, core Argon2 and GPUI), validates UUIDv4/payload, UI JSON/CSV equal actual source; Node authenticates actual native-written cache and compares policy; source hashes rechecked |

The source encrypted fixture uses SDK SSH `fingerprint`; fake API cache adapts it
to the source API/domain `keyFingerprint` name. Initial adapter omitted that map,
then corrected it without changing production codec. SDK requires a folder
revision timestamp absent from exported JSON, so fixture adapter supplies a fixed
date (FolderExport omits that field). Unused domain/key/UI dependencies are
adapters; actual export/view methods run. Initial helper fixes also included SDK
KDF spelling `pBKDF2` and local CSV fixture IDs. These were verification harness
failures, not production behavior changes.

Limits: no full original Rx/caller runtime, live Sync/login/account, physical
keyboard, OS save-picker interaction, pixel/a11y or monitor reconfiguration claim.
Native keeps authenticated snapshot order instead of original getAllDecrypted
locale sorting. Unknown/malformed metadata and unsupported encrypted formats fail
closed instead of source leniency. Blob/sealed ciphers, organization/account-
restricted/ZIP/attachment exports and remote Import remain work. Protected account
export retains existing supported envelope KDF bounds (including Argon2 t>=2).
No user window was moved, closed, captured or replaced.

Final gates: cargo fmt --check, cargo clippy --all-targets --all-features --
-D warnings, cargo test (29 existing tests), cargo build --bins and cargo doc
--no-deps all pass. Existing vendor deprecation/cfg and dependency future-
compatibility warnings remain. docs audit: 129 unique AC headings, 35 existing
local links, balanced fences, final native source hash and source model hashes.
See checks/server-export-result.json. Authored throwaway Rust/Bun/PowerShell
drivers were removed; fake profiles, binaries, logs/results and verification-only
SDK/PapaParse packages remain. The earlier server-export dead-code Clippy failures
at the window-placement checkpoint are resolved by this integration.

## Window placement across builds — 2026-12-07

window_state.rs adds shared LOCALAPPDATA/Harbor Vault placement, one-time legacy
read/copy and identical-write suppression. gpui_preview.rs restores and saves at
that path, debounces move/resize by 400 ms, and retains the final close save.
Vault/account paths are unchanged. The previously open PID 134112 remains untouched
and runs the older executable; it does not receive these code changes in memory.

- checks/window-position-shared-result.json: unmodified production binary on owned
  isolated desktop HarborPlacement20261207. SetWindowPos moves the titled main
  window to actual DISPLAY2 (2630,-694,1250,810); settings appear before close;
  same-directory and other-directory process reopen preserve all four bounds and
  monitor name. Test LOCALAPPDATA is isolated; no user window input/capture.
- checks/window-position-path-core.log: throwaway Rust probe of migration, retained
  legacy bytes, shared directory resolution, unchanged timestamp on identical save,
  conflicting pending retention, negative coordinates and monitor relocation.
- Initial native harness selected an untitled auxiliary window on reopen, causing
  close timeout. Selecting the exact Harbor Vault title corrected the harness;
  the owned leftover process was stopped. No production change for that failure.
- cargo check/build succeed. At this checkpoint strict Clippy failed on nine unused
  symbols in the unfinished personal-server-export work; the completed integration
  above now passes strict Clippy. No lint was suppressed.
  cargo test passes all 29 existing tests; cargo fmt --check and cargo doc --no-deps
  pass. checks/window-position-assert-result.json records Bun strict assertions
  across all three native bounds and the core migration/retention checks.
  Full original user-window drag/physical monitor reconfiguration is unverified.

## Password-protected JSON transfer — 2026-12-07

Production: protected_transfer.rs/lib.rs, server.rs::stretch visibility only,
vault_transfer.rs format and desktop.rs password-aware methods, gpui_preview.rs
format/fields/confirmation/secret snapshots. JSON/CSV wrappers remain available.
Docs index/source/FR/BR/BDD/design/risk status, PORTING and PLAN updated. No new
production dependency, native vault migration, permanent tests or live account use.

| Evidence | Verified scope |
|---|---|
| checks/protected-transfer-source-result.json | Actual source envelope/key-generation/KDF-bound/importer password methods with pinned SDK PureCrypto; five fixtures including PBKDF2, Argon2id, Unicode and literal non-Base64 salt; 23 invalid settings rejected before source password prompt |
| checks/protected-transfer-core-result.json | Rust reads all five SDK fixtures; wrong key/validation MAC/data MAC rejected; source cost bounds, malformed/size/overhead checks, random output, actual local locked/cancel/pending rollback/repeated fresh IDs/no-overwrite/master authentication, unchanged export vault, old JSON/CSV APIs and backend reopen |
| checks/protected-transfer-sdk-native-result.json | Actual source password/envelope methods and pinned SDK decrypt three native outputs, including GPUI; payload bytes equal plaintext exports; UUIDv4, 16-byte salt and distinct salt/IV/validation values checked |
| checks/protected-transfer-native-20261207/native-result.json | Instrumented production methods: 34 protected render frames, actual Unlock/export/Argon2 import workers, required/mismatch before picker, file/master visibility independent, cleared input/undo state and frozen credentials, wrong file password rollback, Cancel/Lock and Unlock reads 13 rows |
| checks/protected-transfer-native-exit.json | Owned process 133784 exited 0 on isolated desktop HarborProtected20261207; no action on user windows |

Reference SDK VERSION is 42c83915711d555a032d577a8f6b05f1efafde8a. Service adapters
provide Utils/random, Node HMAC hkdfExpand and a parent importer that captures
decrypted plaintext; SDK KDF/AES are actual WASM. This does not run the full original
app, original domain import or live account. Downloaded SDK is verification-only.
The first native harness used the wrong synthetic save-receiver nesting and did
not compile; corrected only that helper to match the actual receiver contract.
Final helper build/run passed, then authored probe/helper sources were removed;
fake profiles/binaries/logs/results and pinned reference package remain.

Limits: native save result was synthetic; physical keyboard/Tab, OS picker,
pixels/locale/a11y were not tested. Upper Argon2 limits were not allocated; native
cost bound values were inspected and invalid settings exercised. Salt cap is 1024
UTF-8 bytes; generated salts are 24-character Base64 strings used literally.
Whitespace-only export/import asymmetry follows source and was not runtime-probed.
The source import password callback is represented inline natively.
Account-restricted/remote/org/ZIP, original verification modal and export password
Generate/Copy/strength controls remain full-goal work. Final fmt, all-target/all-feature
Clippy with -D warnings, 29 existing tests, all-bin build and rustdoc passed; vendor
deprecation/future-compatibility warnings remain. Ten docs/35 relative links/five
protected scenarios and the workflow were checked. Gate/doc results are in
checks/protected-transfer-result.json; no blanket source/runtime parity claim.

## Personal CSV import — 2026-12-07

Changed src/csv_import.rs/lib.rs (bounded zeroizing parser), vault_transfer.rs
(shared TransferFormat, compatible ExportFormat alias, validated CSV-to-item staging),
desktop.rs (format-aware atomic import with old JSON APIs) and gpui_preview.rs
(shared format selector/picker text/worker snapshot and stale format guard).
Updated index/source/FR/BR/BDD/design/risk status, PORTING and PLAN. No new dependency,
vault migration, permanent test or remote destination.

| Evidence | Verified scope |
|---|---|
| checks/csv-import-source-result.json | Actual BitwardenCsvImporter.parse and BaseImporter parsing/URI/folder/cleanup methods with PapaParse 5.7.0; ten cases/13 rows, minimal view/Utils/log adapters; not original SDK/runtime |
| checks/csv-import-*.expected.json / *.actual.json | Matched item/folder/metadata projections: source-export roundtrip, aliases/defaults/favorite/last field delimiter, nested folder parents/ISO dates/URI truncation, BOM/duplicate header and all six delimiters |
| checks/csv-import-core-result.json | Actual DesktopVault locked/cancel/malformed/protected/date/UTF-8 errors leave old bytes; oversized bytes/column bound; no secret in parser error; pending retained and memory/disk rolled back; reimport fresh IDs, original/archive retained, JSON API works and Lock/reopen six rows |
| checks/csv-import-native-20261207/native-result.json | Instrumented production GPUI + actual Unlock/import workers: 18 CSV import render frames, default JSON, Confirm clears path, stale picker format rejected, frozen worker format, two new IDs, malformed error/unchanged vault, Lock cancels late picker/closes dialog and Unlock reads eight rows |
| checks/csv-import-native-exit.json | Owned PID 129416 exited 0 on isolated desktop HarborCsvImport20261207; no input or changes to user windows |

The first disposable backend probe incorrectly expected Work//Bad to fail; source
and existing folder validation permit it. Corrected that fixture and used a fresh
owned profile; no production change or user data deletion followed the failed
probe. Initial output/profile retained as evidence. Final core/native passed.

Limits: native tokenization intentionally rejects malformed quotes/unequal row
widths rather than returning the source's warning-bearing partial rows. Native
supports ISO archive timestamps/dates, not every JS Date input; a URI cut through
a UTF-16 surrogate pair errors instead of storing invalid Unicode. Bounds are
32 MiB, 4096 columns and 100000 items; row-cap/Unicode-cut branches were inspected
but not separately exercised by the probes. Native file picker results were
synthetic; OS dialog interaction, physical keyboard/Tab, pixels/locale/screen reader,
live account/server destination and complete original runtime remain unverified.
CSV cannot recover source-export-omitted metadata. Temporary source helpers/probes
removed; fake fixtures/binaries/results/logs remain. Final fmt, all-target/all-feature
Clippy with -D warnings, 29 existing tests, all-bin build and rustdoc passed. Vendor
deprecations/future-compatibility and one incremental-cache finalization warning
remain; final commands exited 0. Ten docs/35 relative links/five new BDD scenarios
checked. Aggregate: checks/csv-import-result.json; full Bitwarden parity goal stays active.

## Personal CSV export — 2026-12-07

Changed src/vault_transfer.rs (format + pure CSV), desktop.rs (shared authenticated
writer + preserved JSON APIs) and gpui_preview.rs (format Select/loss notice/extension
and frozen picker-to-worker format), plus docs/PLAN/PORTING. No vault migration,
new dependency or permanent tests. CSV intentionally exports only Login/Note and
flattens fields; it does not retain history/FIDO2/attachments/URI match metadata.

| Evidence | Verified scope |
|---|---|
| checks/csv-export-source-result.json | Actual source getDecryptedExport/buildCsvExport/buildCommonCipher + pinned PapaParse 5.7.0, five cases; fake cipher/folder/restriction adapters, no full SDK/runtime |
| checks/csv-export-*.expected.csv / *.actual.csv | Byte equality for mixed rows/fields/URI/archive, quotation/CRLF/Unicode/BOM/space/formula behavior, Note-first, empty and omitted-only vaults |
| checks/csv-export-core-result.json | Actual DesktopVault: password/locked/cancel gates create no file, existing bytes retained, accurate CSV counts, JSON API bytes unchanged, Lock/backend reopen same CSV, unchanged vault; pure duplicate/legacy Note errors retain data |
| checks/csv-export-core-20261206/native-result.json | Instrumented production GPUI methods and actual workers; twelve CSV render frames, default/reopen JSON, selection, synthetic picker continuation retains captured CSV despite later state change, source bytes/counts, Cancel, empty-password/no-picker and Lock |
| checks/csv-export-native-exit.json | Owned process 135760 exited 0 on isolated desktop HarborCsvExport20261206; user app untouched |

Limits: native method driver bypassed OS save-dialog interaction; no physical
keyboard/Tab, screenshots/pixels, screen reader, locale, live account or complete
original runtime run. Old successful JSON picker checks do not certify new CSV
interaction. CSV import is implemented in the newer section above; server/encrypted/
ZIP exports and organization policy remain full-goal work. Authored temporary probes/helpers were removed; fake fixtures,
binaries, hashes and results remain. Final fmt, all-target/all-feature Clippy with
-D warnings, 29 existing tests, all-bin build and rustdoc passed; vendor deprecation
and future-compatibility warnings remain. Ten docs, 35 relative links and five CSV
BDD scenarios checked. Aggregate: checks/csv-export-result.json.

## Encrypted Generator history — 2026-12-06

Production: src/generator_history.rs, lib.rs, desktop.rs, server.rs and
gpui_preview.rs. Documentation: architecture/FR/BR/BDD/design/index, PORTING and PLAN.
Generator history is distinct from item Password history and public generator settings.

| Evidence | Verified scope |
|---|---|
| checks/generator-history-source-result.json | Actual TS track/take/clear methods and record class, five deterministic cases with a fake state adapter; not the SDK encryption runtime |
| checks/generator-history-core-result.json | Order/metadata/dedup/200 cap/take/clear/empty; account/region binding, wrong key/tamper/pending retention, padding, redacted Debug; actual local and cached server64-key backend; scoped logout and cleanup failure after Lock; no network |
| checks/transfer-ui-native-20261206/generator-history-ui-result.json | Instrumented production methods, 14 rendered history frames; nested draft/history/confirmation, posted Win32 Escape/Enter, focus, stale callback guards, Lock/Unlock; generated output survives failed history write |
| checks/generator-history-reopen-result.json | Separate process reads persisted history without rewriting history/vault |
| checks/generator-history-clippy.log | all-target/all-feature Clippy with -D warnings passed |
| checks/generator-history-tests.log | Existing cargo test suite passed; no new permanent tests |
| checks/generator-history-build.log / generator-history-doc.log / generator-history-fmt.log | bins build, cargo doc --no-deps and cargo fmt --check passed |

Source hash for the native probe matches current gpui_preview.rs. Authored throwaway
probe/driver sources were removed; fake profiles, binaries, hashes, results and logs
remain. The owned native probe exited 0. User app PID 134112 was left untouched.

Limits: no live account/network or complete original SDK/runtime run; no legacy SDK
history import or key-rotation migration. The native key derivation/storage format
differs from SDK SecretState. Successful OS clipboard writes, physical keyboard/Tab,
pixels, locale/icons and a11y were not verified. Posted native messages and render
counts do not establish those. The full Bitwarden parity goal remains active.

# Verification and limits

## Username generator preferences / settings v2 — 2026-12-06

The existing generator preferences now include Username type/navigation, EFF word
flags, Plus configuration email and Catch-all domain/type. Password/Passphrase
kind remains independent. Only the active algorithm's settings are updated;
inactive algorithms retain their last saved settings. Standalone selection is
remembered, while a temporary Login draft generator preserves the root selection
and restores that mode when closed. Draft website context and generated output
are never fields in the settings schema.

Source metadata's public classifiers explicitly include these configuration values
and exclude website. They remain plaintext public account settings, separate from
the encrypted vault and from generator history. Blank email/domain (JavaScript
trim) get source account-email/domain defaults in memory; customized nonblank
values remain unchanged. Legacy v1 files decode with Username defaults and are
not rewritten on read. A successful mutation writes v2; older binaries reject
the extended schema. No vault data format migration is involved. Existing strict
size/schema/account checks and pending/atomic-write behavior are retained.

`checks/username-preferences-source-result.json` executes the actual two source
constraint adjusters against five synthetic cases, including BOM/NBSP whitespace,
customized values and the unanchored account-domain match. It does not execute the
complete original app. `checks/username-preferences-core-result.json` records
missing/no-write behavior, all Username configuration round trips, independent
password kind, account/region isolation, scoped removal, v1 read without rewrite,
v2 on successful save, pending retention/recovery and three malformed-file cases.
The first checker mistakenly searched the substring `website` inside the legitimate
`catchall_website` flag; the corrected checker validates exact schema keys. The
failed log/profile and final strict checks were retained separately.

Native `username-preferences-{edit,verify}-result.json` and exit logs under
`checks/transfer-ui-native-20261206` use actual GPUI Unlock/poll/control/regenerate
paths in an isolated desktop. The first process saved Word, Plus and Catch-all
configuration, retained the Passphrase kind, checked a synthetic draft's root-tab
and website separation, then cleared/restored state through Lock/Unlock. The
second process restored every control from disk. Settings and vault SHA-256 were
identical before/after this read-only restart. No real account or alias-service
request was used. Physical mouse/keyboard routing, pixels, locale/a11y acceptance,
organization policy and egui preferences remain unverified. Generator-history work
is documented in the newer section above. Forwarders remain
unimplemented. User windows were left unchanged.

Final fmt, all-target/all-feature Clippy, all 29 existing tests, all-bin build and
rustdoc passed (`checks/username-preferences-*.log`). Vendor warnings and an earlier
incremental-cache finalization warning remain; all final commands exited zero.
Disposable probe sources were removed; fake profiles, binaries and logs remain.

## Item password history — 2026-12-06

Implemented local and personal-server history updates plus the GPUI Password
history dialog. `password_history.rs` detects a changed nonempty Login password
and changed/deleted named nonempty Hidden fields. Values are prepended in the
source's order (later Hidden fields first), with first matching Hidden name used
for duplicate names. The newest five survive; a first password from empty does
not add history. Only a changed nonempty previous Login password updates its
passwordRevisionDate. Rust `None` custom-field patches retain unloaded rows under
the existing API; explicit `Some([])` removes them.

Local history lives in the already encrypted v4 transfer metadata, including
native records without imported payloads. Native metadata validation now permits
history and the minimal Login password revision-date object. Existing v1–v4 files
remain readable; the first history-bearing successful save selects v4. Shared
prepare_update covers GPUI and reference local commits. Imported unknown history
properties are retained on kept rows; current credentials are still rebased.
Server edits prepend newly encrypted rows with the item key, retaining existing
ciphertext/unknown properties and clone rekeying. History is separate from general
display/agent data; readers require sensitive access and a valid reprompt grant.
Entry passwords are Zeroizing and Debug is explicitly redacted.

Evidence: `checks/password-history-source-result.json` executes the actual two
TypeScript cipher-service methods on five synthetic cases with a fixed Date and
minimal enum/class/decrypt adapters; this is not the complete original runtime.
`checks/password-history-core-result.json` matches source ordering and revision
dates, exercises actual server AES encryption/decryption and viewPassword/reprompt
gates through a disposable copy of the private helpers, and exercises public local
save/read/export APIs: native creation, password/Hidden changes, Hidden removal,
no duplicate history on favorite, cap five, failed-save byte/history rollback,
Lock/reopen, v4 envelope, redacted Debug and stripped display metadata.

`checks/transfer-ui-native-20261206/password-history-ui-result.json` records an
isolated GPUI driver using actual production methods. Five history rows rendered,
focus entered the dialog and returned on Close, navigation/Settings stayed
blocked, a stale Copy index failed, and Lock removed the dialog/identity and
denied history access. The probe did not write the OS clipboard. It did not
exercise physical keyboard input, live server/network saves, screenshot/icon
parity, locale parity or accessibility. Temporary probe sources were removed;
fake fixtures, output and logs remain. Production windows were left unchanged.

Final fmt, all-target/all-feature Clippy, all 29 existing tests, all-bin build and
rustdoc passed (`checks/password-history-{fmt,clippy,tests,build,doc}.log`). Vendor
deprecation/future-compatibility warnings remain; an incremental-cache finalization
warning occurred during an earlier cargo check, which still exited successfully.

## Bitwarden personal JSON transfer foundation / local v4 — 2026-12-06

Backend foundation and native Import/Export dialogs/file-picker integration are
implemented. Local import/export and native picker cancellation passed on the
final binary. Lock integration passed with a disposable driver calling production
GPUI methods; physical keyboard routing and visual/accessibility acceptance remain
unverified, and the remaining formats/destinations are incomplete.

The tools navigation opens a local-only modal without changing the underlying
page. Export resets its masked password input before the native Save picker.
Picker callbacks are scoped to the current dialog generation. A single-use atomic
gate makes pre-write cancellation and storage mutation mutually exclusive; Lock
discards pending callbacks, and a committed write must finish before window close.
Worker completion reports counts and preserves a locked session after late results.

`checks/transfer-lock-result.json` records a separate isolated native GPUI driver.
It queued a simulated picker result immediately before Lock, held real import and
export workers before their commit gates, and delayed return of both completed
and failed real exports until after Lock. Every result left the UI empty/locked
and the backend locked; cancelled writes preserved vault bytes and created no
output. The password input entity was replaced. After a completed write, native
WM_CLOSE was rejected while the result was held; the window remained usable and
subsequent Lock reported completion truthfully. The successful export contained
all 16 fake records. These are actual production methods with scheduling hooks,
not a physical Ctrl+L or system-lock test and not a real picker open during Lock.

A suspected stale Cancel state was refuted by a visible isolated-window probe:
the existing transfer body rendered 9 times before commit and 14 total, showing
the committed gate while the worker result was still held. Earlier hidden-window
runs did not establish that any frame rendered and are invalid evidence for that
hypothesis. The proposed refresh change was removed; source SHA-256 matches the
previously validated production source. No new production fix was retained.

`checks/transfer-control-result.json` records pre-cancelled import/export rejection,
unchanged original vault bytes, rejection of cancellation after commit and five
export/cancel races. All five observed races cancelled before writing; a separate
successful committed operation covers that branch. This proves the backend gate,
not native modal interaction. `checks/transfer-ui-native-result.json` separately
records native interaction: an instrumented disposable build imported/exported
eight fake records, followed by a restart with the unchanged production binary
and a second import/export yielding 16 distinct IDs. Invalid import retained the
vault hash; wrong export password created no file. Save cancellation returned
without a native picker; selecting an existing file and accepting Windows'
replacement confirmation retained its exact contents. The tested production copy
matches target/debug SHA-256, and the owned hidden-desktop app exited normally.

The temporary probe logged label bounds and boolean state only, allowing actual
button coordinates to be identified without changing production source. The
picker harness required WM_CHAR filename input and topmost-dialog selection;
earlier WM_SETTEXT/command-only attempts did not select a file. Redundant Save
commands produced nested replacement prompts and an expected missing-dialog
failure after acceptance; all owned workers were collected. Probe sources were
removed, while fake profiles, output, hashes, logs and native picker images remain.

The default-desktop visual attempt was minimized; GPUI hidden-desktop captures
were black. Native Windows file-dialog captures rendered successfully, but do not
prove GPUI visual or accessibility acceptance. Existing user windows were left
unchanged. Lock/close scheduling is covered by the instrumented native driver
above; physical keyboard/OS-lock delivery remains unverified. No original app/live account,
browser import, remote destination or other transfer format is claimed here.

Final checks: fmt, all-target/all-feature Clippy, all 29 existing tests, all-bin
build and rustdoc passed (`checks/transfer-ui-{fmt,clippy,tests,build,doc}.log`).
Vendor deprecation and proc-macro-error2 future-compatibility warnings remain.

Window-position diagnosis: `generator-preferences-native-20261206` retained
DISPLAY2, x=2787, y=-723, 1196×719. The subsequent visual test was launched from
`transfer-ui-visual-20261206`, which had no window-settings file. Portable settings
are beside each executable; switching test directories did not reuse the dragged
window's saved position. Reuse the same executable/profile for placement checks.

`vault_transfer.rs` stages personal plaintext JSON before mutation: eight cipher
types, folder relationships, multiple URI rows, nullable structured values and
custom fields including unknown source types. Desktop allocates fresh native IDs
and commits the whole staged import using the existing encrypted pending/rename
path. Export produces individual Bitwarden JSON, excludes Trash, maps native
identities to self-contained GUID relationships, and preserves unexposed cipher,
URI and custom-field properties, embedded FIDO2 data and the first five history
entries. Unchanged SSH public-key comments/fingerprints are retained.

`Item.transfer_metadata` is optional, zeroizing and encrypted with the rest of the
vault. Presence selects local envelope version 4 and AAD `harbor-vault-v4`; v1/v2/v3
still decode without rewriting on read. A v4 header changed to versions 1–3 fails
authentication. Metadata under an authenticated older format is explicitly rejected
by the reader. Master-password export verification uses PBKDF2 against the active
unlocked key/salt, rather than trusting a replacement file on disk.

GPUI display and both agent snapshots remove opaque metadata. Server display copies
also remove it; server encoding rejects a local transfer payload. Existing-item
saves reacquire metadata from the backend, rebase known values, and reindex custom
fields/URI rows after reorder. This avoids stale copies of edited credentials in
the retained snapshot while preserving unknown row attributes. GPUI and reference
local commit paths share the update helper. Revision/archive times come from the
mutation edge; Clone resets creation/revision dates and clears embedded FIDO2 and
attachments, matching the source form's clone rule. Legacy note/provider archive
behavior remains supported. Imported empty Login usernames use the retained first
FIDO2 username in basic/table/advanced subtitles; provider key material is not used.

Owned parsed JSON strings are recursively wiped, metadata is zeroized on replacement
and Drop, and export bytes use Zeroizing. No real account, remote request, OS passkey
registration or user vault was used by the checks.

Disposable core checks passed in `checks/vault-transfer-core-final5-20261206`:

- Eight typed records, four nullable/missing/empty-URI variants, folder relationships
  and empty folders, FIDO2/history/future attributes, GUID export relationships.
- Twelve malformed/encrypted/org/reprompt/unsupported-type/date/history cases leave
  the destination byte-identical; oversized input is rejected before parsing.
- Wrong export password creates no file; an existing destination is never overwritten.
  An existing encrypted pending file causes complete import rollback in memory/on disk.
- Multiple edit/reorder/favorite commits retain row attributes and current values;
  old known credential copies disappear from metadata. Clone removes FIDO2/attachments.
  Archive/unarchive, Lock/reopen, local FIDO subtitle/search and stripped agent data pass.
- Real encrypted v1/v2/v3 read-back, v4 metadata read-back, and three header-downgrade
  failures. Legacy note and provider-only passkey archive/read-back remain valid.

Differential check executed 13 actual source `toView` methods plus BaseImporter
cleanup with minimal view adapters. All 12 source cipher views matched after native
import/export, including nullable values and SSH comments. This is a model/format
comparison, not a complete source Importer service or original app runtime test.
An earlier fixture exposed the new parser using `update_primary_uri` in the wrong
direction: first URI became empty. Switched to `set_uris`; the retained pre-fix
comparison fails and final comparisons pass. Evidence: source-before log/hash,
`checks/vault-transfer-{probe,source,result}.json` and final5 logs/profile.

Remaining: physical keyboard/visual/a11y transfer acceptance; server destinations/
export policy; encrypted/CSV/ZIP/browser transfer; actual
attachments; RSA/ECDSA/encrypted SSH keys; local reprompt; provider registration;
complete history clipboard/keyboard/visual acceptance. Duplicate source folder names are rejected because
the current local model uses names as identities. Old native archived records with
no date require an explicit unarchive/rearchive before JSON export; no date is invented.
Legacy secure-note content in the generic Secret field must be moved into Notes
before export. Provider-only native passkeys have no Bitwarden cipher mapping and
cause export to fail before file creation. A partial plaintext file may remain after
an OS write/sync failure; that fault path is reported but was not fault-injected.

No permanent tests were added. Authored disposable helper sources are removed after
verification; encrypted fake profiles, synthetic plaintext fixtures, binaries and
logs remain. The full docs goal stays active.

Final gates passed on current source: format/check, all-target/all-feature Clippy
with warnings denied, 29 existing tests, all-bin build and rustdoc. Existing vendored
deprecation/future-compatibility warnings remain. Source/helper hashes and scoped
results are in `checks/vault-transfer-result.json`; helper removal and BDD heading
uniqueness were checked with Bun strict assertions.

## Password / passphrase account preferences — 2026-12-06

The original checkpoint persisted typed public Password/Passphrase options and
last password type in a bounded version-1 `generator-settings` file; the v2
Username extension above supersedes that storage scope. Canonical
account identity includes region. The vault format and generated-value storage are
unchanged. GPUI loads after successful Unlock, before binding fresh controls;
valid changed options save atomically, retaining the other mode's last saved values.
Invalid intermediate inputs do not save. Lock clears memory/output/clipboard and
keeps disk options; Desktop sign-out removes only that account's entry. Load/save
and post-logout cleanup errors are reported without overwriting corrupt/pending
files or undoing a successful logout.

Source metadata `random-password.ts` and `eff-word-list.ts` classify settings as
plain public account data in GENERATOR_DISK, clearing on logout. Default option
mapping matched source using Bun strict assertions. Existing Rust password and
passphrase validation remains authoritative; this does not certify new source
Unicode/locale or policy parity.

Disposable core assertions passed: full round trip (both modes/all option fields,
Unicode separator), canonical email, same email across US/EU, local/account isolation,
selective removal, invalid write retention, pending preservation, malformed/oversize/
duplicate-account rejection. Separate synthetic encrypted server-cache profiles
proved Desktop Unlock/Sign-out removes settings; corrupt settings produce a cleanup
notice while logout completes and removes cached identity. No live network calls.

Native GPUI PID 122400 loaded the preseeded Passphrase mode, nine words, Unicode
separator and both flags; inspected `shots/generator-preferences-restored.png`.
The subsequent edit observation changed page and window size, invalidating that
automation round. Stopped sending input and retained that process; that attempt
does not prove edit, failure, Lock or restart. Existing user process 104112 was untouched.
The native fixture vault remained byte-identical. User interaction may continue;
do not close, move or replace either retained process automatically.

Follow-up: used a separate non-input Windows desktop, `HarborGeneratorCheck20261206A`,
without switching the user's desktop. Worker and app HWND thread desktop identity
were checked before input; executable path/PID guards excluded user processes.
Native control events and durable settings assertions passed 31 observations:

- Set Password length 32, Passphrase seven words, separator `|` and both flags.
- Invalid `x` leaves saved settings unchanged. After Lock, attempted old-generator
  edit to 11 also leaves settings unchanged. Unlock restores the saved mode/controls;
  toggling a flag preserves seven words, separator, number and Password length.
- Close/relaunch restores Passphrase controls; a second close/relaunch restores
  Password length 40 after recovery. Changing minimum numbers to 2 reads the restored
  length from the live control and preserves the inactive Passphrase settings.
- An authored pending file blocks a save of length 40: original settings and pending
  contents remain unchanged. Moving that fixture aside and clicking Regenerate saves
  current controls, preserving the other mode's values.

All three isolated processes (127188, 126504, 127084) exited 0 with empty stderr;
the fixture vault remained byte-identical. Final process inventory showed only the
user-interacted process 122400, which received no input from this follow-up.
PrintWindow returns black on the non-input desktop: these are native behavior/effect
checks, not lifecycle pixel, warning-text, generated-output-wipe or full a11y proof.
Evidence: `checks/generator-isolated-result.json`, individual result/state/exit JSON
and worker logs in the isolated profile. This supersedes the earlier behavioral gap.

Evidence: `checks/generator-preferences-{probe,signout,source,result}.json` and logs.
Authored disposable probe/verification/native-helper sources were removed; fake
profiles, binaries, logs and screenshots remain. No permanent tests were added.
Forwarders, organization policy, native lifecycle visual/a11y and egui
preference runtime remain unfinished; the full docs goal stays active.

Current source passed `cargo fmt --check`, all-target/all-feature Clippy with
warnings denied, 29 existing tests, all-bin build and rustdoc. Vendored dependency
deprecation/future-compatibility warnings remain. Aggregate source hashes match
the checked implementation; final strict assertions confirmed helper-source removal.
The isolated follow-up changed no implementation source; source hashes still match
those gates, so the full build/test suite was not rerun for additional native checks.

## Login FIDO2 subtitle fallback and protected URI redaction — 2026-12-06

`server.rs`: shared first-credential userName decoder, reused by advanced projection
and guarded login_subtitle(). Normal username (including whitespace) takes precedence;
only empty usernames use the first FIDO2 userName, with no fallback to later entries.
Null/empty/missing metadata yields empty text; malformed arrays/rows/ciphertext error.
No credential private key, handle or provider material is decoded. Desktop delegates
remote reads and preserves local usernames; no Item/vault/cache format was changed.
GPUI/reference basic lazy loaders and row subtitles now use the guarded fallback.
Bank and SSH subtitle paths remain unchanged. Metadata errors retain search controls,
show no partial results, and allow public-name recovery with an inline subtitle warning.

Exact source LoginView getter and SearchService.searchCiphersBasic extraction:
15 cases × three proof phases, 45 getter cases and 468 query/item pairs matched
over permitted/withheld projections. Includes normal/whitespace username precedence,
first-null/empty versus later entries, Unicode, absence, restricted/unsupported proof,
invalid metadata and lazy public-name skip. Dummy private-key fields deliberately
contain invalid ciphertext and are never needed. Local empty/normal username,
missing/non-Login/closed access and the previous 126 advanced queries pass.

Related reproduced bug: Session.display_contents cleared the primary URI but left
the multi-URI vector searchable for protected records. The probe failed with
"Protected URI matches before verification" and before/verified/revoked=true/true/true.
The shared display-copy redaction now zeroizes/clears uris too; probe returns
false/true/false. The existing reprompt test adds public uri_rows assertions for
withheld/verified/revoked states. Original records/ciphertext remain unchanged.

Final native main PID 119564/error PID 128864, each exit 0/stderr empty: fallback-user
finds Entry 01 and appears under its name; cafe + 東京 finds the Unicode subtitle.
Both protected-fido and protected.test show 0/1/0/0 before proof/verified/closed
details/Lock-reopen. Error fixture: a matching good record plus a corrupt passkey
record yields Search failed and no partial rows; searching Entry 10 recovers that
row with Subtitle unavailable. Captures visually inspected and row pixels asserted.
Snapshots unchanged, user PID 104112 untouched; no native window moved/resized.
Evidence: checks/login-fido-{cases,output,source-result,probe-result,native-pixels,result}.json,
checks/protected-uri-{before,result}.json, logs and shots/login-fido-*.png.

fmt, all-target/all-feature Clippy, all 29 existing tests, all-bin build and rustdoc
passed after the URI fix; vendor warnings remain. Extended one existing test, no
new permanent test functions/files. Authored helpers removed. EgUI runtime, complete
passkey providers, live/original app, remaining locales and full keyboard/a11y are
not certified; the full docs goal remains active.

## Advanced-search cache — 2026-12-06

`advanced_search/cache.rs`: backend-owned zeroizing indexes for two ordered-ID
scopes (table and folder counts), LRU eviction, latest successful normalized query
and ranked positions per scope. Basic queries do not load an index; repeated and
changed advanced queries reuse the same projection/index. Parser/resource errors
preserve a valid cached index; a failed projection never creates a partial entry.
The uncached ranked API remains for oracle/one-shot use and busy-backend basic
routing, not the normal rendering path. No disk index or new dependency/schema.

Desktop local cache clears before commit/Lock. Session cache clears on proof
changes, request/sync and before UI-to-worker transfer; session drop wipes it.
Session.data is now crate-visible with a public read-only data() accessor; both
reference readers were migrated. Current data mutation paths remain centralized.
Reference local cache clears on commit/Lock and remote search uses Session cache;
a busy remote backend cannot be indexed as an authoritative local snapshot.
Ordinary selection without a proof change retains the index.

Deliberate source-cache difference: source tests cipher count/latest revision for
an account/org. Equal-count subsets or reordered inputs are not a sufficient
native cache key, since ranking/document positions depend on the actual input.
Native uses complete ordered IDs plus explicit backend invalidation instead.
The resulting hits/order continue to match an uncached source Lunr index for the
current scope; this does not claim identical source cache heuristics.

Disposable public-API probe: loader count=18 across reuse, normalized/changed
queries, errors, reordered scopes, equal-count disjoint subsets, two-entry LRU,
clear/explicit zeroize and failed-projection recovery. Cached backend results match
all 126 source-oracle queries over before/verified/revoked phases. Same-count local
name/Text edits, encrypted reopen, worker clear, closed-session rejection and
local→server→local switching with the same item ID pass. Session remains Send.
Synthetic debug-build benchmark, 1,000 Login documents/all 1,000 hits: uncached
45,407µs, cold cache 36,217µs, 100 warm same-query calls total 6,603µs. Warm calls
assert the projector is never invoked. One-run diagnostic numbers exclude server
decryption and native rendering; broad large-vault performance is not certified.

Native PID 115652: exact query >fields:protected\-text gives 0 rows before proof,
1 after master-password verification, 0 immediately after closing details, and
0 after Lock/reopen. Own-window captures visually inspected; seven fixed row
boundary samples per phase independently assert 0/1/0/0. Snapshot bytes unchanged,
exit 0/stderr empty. Initial harness input without an escaped hyphen and incomplete
text replacement was corrected, not counted as a pass. PID 104112 is untouched.
Evidence: checks/advanced-cache-{probe,native-pixels,native-exit,result}.json,
shots/advanced-cache-* and logs. Authored probe/harness sources were removed.

fmt, all-target/all-feature Clippy with own warnings denied, 29 existing tests,
all-bin build and rustdoc passed. No permanent tests added; vendor warnings remain.
Not certified: egui runtime, live/original app, very large vault/cold remote indexing,
full org/collection sync, all BDD E2E or full keyboard/a11y. Basic FIDO2 fallback,
remaining locales and other full-docs requirements still need work.

## Search debounce — 2026-12-06

Source Desktop searchText$ uses SearchTextDebounceInterval=100, then
distinctUntilChanged. GPUI now keeps editable InputState text separate from the
applied search_query. Each change cancels the previous owned Task, waits 100ms,
and applies only changed text that still matches the current input in an open
session. Ordinary category/page navigation retains search; callbacks never change
the page. Lock and explicit folder navigation cancel pending work and zeroize the
applied text. Queued text is Zeroizing; no detached search task survives reset.
Parsing/selection reconciliation/reveal resets happen after the settled change.
Reference egui uses applied text/deadline with remaining-time repaint scheduling;
Lock clears raw/applied/deadline. It is compile checked, not runtime certified here.

Native PID 114760, isolated encrypted test profile, no movement/resizing: raw
>name:alpha was visible with all seven old rows at 51.93ms after input; settled
results contained three rows. Replaced >name:vis with >name:visa after 68.03ms.
The snapshot at 163.63ms from the older input / 95.60ms from the latest input still
contained the three prior rows, then showed Visa card only. This verifies the
superseded query did not publish empty results at its older deadline. Lock was
sent 35.96ms after another input; after waiting and reopening, search was empty
and all seven rows returned. Pixel probes count seven fixed row boundaries,
with screenshots visually inspected. Source/GPUI guards, both reset paths,
reference deadline and timings/rows were asserted using Bun node:assert/strict.
Evidence: checks/search-debounce-{native,result}.json and shots/search-debounce-*.

Final native exit 0/stderr empty, encrypted snapshot unchanged. Earlier probe
iterations are retained; one unrelated fast-drag replacement produced malformed
test input and is excluded. The final probe avoids that step. No claim of exact
OS paint latency, native folder-reset timing, egui runtime or duplicate-query reveal
E2E. fmt, all-target/all-feature Clippy, 29 existing tests, all-bin build and rustdoc
passed; vendor warnings remain. Authored helper removed; no permanent tests added.
Index cache/large-vault performance, basic FIDO2 fallback, original/live-server
runtime, remaining locale/full keyboard/a11y and the overall docs goal remain open.

## Advanced search integration — 2026-12-06

`advanced_search.rs`/`projection.rs`: service trim/lowercase/NFD and `>` routing,
eleven field projections with source Text/Array behavior, URI hostname/host:port/
port/processed path (regex retains original), Card-star removal and attachment
last-extension stripping. `desktop.rs`/`server.rs`: authoritative local or encrypted
server metadata through current proof/password gates. Custom names and Text values
only; hidden/boolean/linked/unknown values are never decrypted for indexing.
SSH uses source encrypted fingerprint; first FIDO2 userName is the advanced subtitle
fallback. Basic FIDO2 fallback is still missing. Malformed metadata rows error.

GPUI table/folder counts/selection use one ranked-row path, with category and folder
scopes before search. Reference egui uses the same service route; compiled only.
No plaintext disk index, vault migration or retained cache: each operation builds
and drops a zeroizing index. This makes proof revocation, Lock, account changes and
same-count edits independent of source's revision-count cache. Source cache and
large-vault performance/debounce parity remain pending. Native parser/projection/
resource errors are explicit and recoverable; source instead catches errors into
empty results. Source's unbounded fuzzy work is capped as documented below.

Source evidence: 21 projected rows and 126 ranked queries match locked source
extractors and Lunr 2.3.9 across before-proof, verified and revoked phases. Node
crypto independently constructs encrypted cache and per-item keys. Deliberately
invalid ciphertext in Hidden/Boolean/Linked/unknown values remains unread. Covers
raw organization ID metadata, not live organization sync (still unsupported).
Separate backend probe verifies basic queries never load the index, parser and
resource errors, Lock rejection, same-count local name/Text mutation (old hits
disappear/new hits appear) and encrypted Lock/reopen. The original profile-lock
failure was resolved by using an isolated backend profile, not by closing the user's
app. Evidence: advanced-integration-{cases,output,differences,result}.json and logs.

Native final profiles (all exit 0, stderr empty): ranking-final (Alpha, Work Alpha,
Protected Alpha), port (Work Alpha), attachment (Work Alpha), fido (Passkey metadata),
hidden (no results), fuzzy-required (Work Alpha, Protected Alpha), flow-final (syntax
error, recovery, retained Alpha details on appended bad field, recovery, No folder
count=3, Lock clears list/drawer). Seven final test cases; snapshots under
shots/advanced-native-*.png. The earlier ranking snapshot with no query and earlier
flow with selection removed by intermediate valid queries are excluded from those
passes. Harness waits for focus, uses fresh profiles, never moves/resizes windows,
and operates only its launched PIDs. PID 104112 is left untouched.

fmt, all-target/all-feature Clippy with own warnings denied, 29 existing tests,
all-bin build and rustdoc passed; vendor warnings remain. No permanent test sources
added; authored helper sources removed after recording evidence. Not certified:
egui runtime, live server/original app, complete org/collection flows, all BDD E2E,
large-vault performance/cache/debounce, remaining locales or full keyboard/a11y.

## Monitor 2 reopening / automation interference — 2026-12-06

User reported moving the app to monitor 2 and seeing it return to monitor 1.
The active test process was PID 104112 from advanced-integration-ui-20261206.
The disposable automation called SetWindowPos(140,180,1280,900) on every invocation;
this could override the user's own drag. That command was removed and the helper
was retired. No further input, movement, close or replacement is sent to that app;
it is left open because its editor may contain the user's work.

Separate fresh profiles using the current built binary, without an intervention
between reopen and observation: normal monitor-2 bounds x=2660,y=-674,w=1280,h=900
saved and restored exactly after close/reopen. Maximized monitor-2 bounds
x=2552,y=-782,w=1456,h=2528 also restored exactly; saved normal bounds stayed
2660,-674,1280,900 with maximized=true and monitor \\.\DISPLAY2. All four owned
test launches exited 0. Evidence: checks/window-reopen-{baseline,maximized}.json.
No production placement-code change was justified by these reproductions.

At this diagnosis point advanced-search integration was in progress: native routing and
backend projection compiled, 21 projection rows and 123 ranked queries matched
source extraction/Lunr before/after proof/revocation. One native custom Text query
passed. Subsequent native cases were invalidated by automation input-clearing
failure/user interaction and are not passes. A later backend/local-edit probe hit
the live test profile's file lock; it must run on a separate profile. Full native
integration validation was pending; see the completed integration slice above.

## Advanced-query index core — 2026-12-06

`src/advanced_search/index.rs`, re-exported through `advanced_search.rs`: native
extracted Text/Array tokenizer, selective source accent pipeline, eleven field
boosts, BM25/three-decimal vectors, UTF-16 wildcard/fuzzy token sets, required and
prohibited clauses, query boosts and stable ranked results. Results reference
input document positions; no new vault schema, runtime JS, disk index or cache.
Document/token/index storage implements zeroization and intentionally omits Debug.

Exact locked Lunr 2.3.9 Builder oracle: 1,092 queries across eight corpora (empty,
typed fields, repeated tokens, arrays versus strings, accents, CJK/emoji, numeric
edges, ties, exclusions, required terms, wildcard paths and fuzzy transpositions).
All document order and scores matched within relative tolerance 1e-11. Disposable
probe also checks empty results after explicit index zeroization and rejection of
nonfinite fuzzy distance. Evidence: `checks/advanced-index-{cases,output,differences,result}.json`.
fmt, all-target/all-feature Clippy with own warnings denied, all 29 existing tests,
all-bin build and rustdoc passed. Vendor warnings remain. No permanent tests added;
authored probe/comparator sources were removed after verification.

Explicit compatibility limit: fuzzy construction and token-set intersection stop
after 1,000,000 work steps; nonfinite/greater-than-limit distances error immediately.
Source is unbounded. No partial results are returned on this error.
Backend field/attachment/organization projection, permission/account/data
invalidation and GUI `>` routing are pending. This core comparison does not certify
native advanced-search flows, original application runtime or the full app goal.

## Advanced-query parser foundation — 2026-12-06

`src/advanced_search.rs` / `src/lib.rs`: typed clauses for the eleven Bitwarden
Lunr index fields, optional/required/prohibited presence, escaped terms/fields,
wildcard pipeline flags, fuzzy distance, boost, defaults and negated-query state.
Lexer spans use UTF-16 offsets, including source dangling-escape behavior. Parser
accepts the expression inside `>`; service lowercase/NFD is deliberately separate.
Numeric modifiers retain JavaScript-number semantics, including overflow infinity;
this stage does not execute fuzzy expansion or scoring. Raw terms, lexemes/errors
implement zeroization; Error Debug redacts the message while Display preserves it.
MIT copyright/license retained in `licenses/lunr.txt`.

Exact locked Lunr 2.3.9 oracle: 6,326 valid-UTF8 inputs, 3,479 parsed and 2,847
rejected; all clause values/defaults/field order/negation or error message/start/end
matched. Source builder field order was extracted and checked. Covers all fields,
presence, escape/separators, repeated modifiers, wildcard, malformed syntax, Unicode
and large numeric modifiers. A disposable check also proved redacted Debug and
explicit zeroize behavior. Evidence: `checks/advanced-parser-{cases,output,differences,result}.json`
and logs. Authored probe/comparator sources removed; source/oracle/data retained.

fmt, all-target/all-feature Clippy with own warnings denied, existing tests, all-bin
build and rustdoc passed. Vendor warnings remain in logs. No permanent tests added.
No GUI search route, index, ranking, field/attachment/org projection or cache
invalidation is enabled by this parser. These remain required next stages; no
native runtime/advanced-search/full-goal completion claim is made.

## Whole-row hover — 2026-12-06

`src/gpui_preview.rs::item_row`: ghost Name-button hover → parent 56px full-width
hover in source brand-softer #eef6ff; transparent custom Name button retains the
same click/tooltip/control. Native PID 124708: Select/Name/Type/My folder hover,
leave, adjacent row, checkbox toggle/clear, Name open/Escape and minimum-width
hover passed. Eight uniform blank scanlines (7,400 pixels) matched expected blue/
white across the row width; adjacent-row samples remained white. This is scoped
scanline/visual evidence, not a full pixel/a11y certification.
fmt/build passed; process exit 0, stderr empty and encrypted fixture unchanged.
Evidence: `checks/row-hover-{pixels,result,native-result}.json`, `shots/row-hover-name.png`
and `shots/row-hover-minimum-folder.png`. A synthetic drag-out/Enter attempt did not
establish keyboard activation; it is not counted as passed. Keyboard handlers are
unchanged; broader tests were not rerun for this style-only slice. No permanent
tests added; authored UI helper removed. Advanced-search source preparation remains
active and has not enabled `>` in the app.

## Typed search subtitles / permission and recovery — 2026-12-06

| File / field | Previous → current |
|---|---|
| src/search.rs | generic username target → lazy fallible subtitle loader, invoked at most once only for terms missing from name/notes/host/ID; raw/normalized strings zeroize; errors retain item context |
| src/vault.rs | adds search_subtitle: Bank uses raw bankName per non-i18n source getter; other supported types reuse existing mapped table subtitle; mismatched Bank details are an error |
| src/gpui_preview.rs | category/folder/query filters return Result; existing can_reveal gate precedes subtitle formatting; table/folder popover report errors without partial results and retain search controls/selection; successful reconciliation clears its own search error |
| src/egui_reference.rs | shared fallible query with the existing gate; explicit error and no partial/empty-result claim; compile checked, not runtime certified |
| src/desktop.rs, tests/desktop.rs | retires obsolete Filter::matches wrapper; sidebar counts and five existing category assertions use matches_category directly; assertions retained |

Source oracle extracted actual Card/Identity/Bank/Passport/License/Login/Note getter
bodies and SearchService.searchCiphersBasic. 279 source rows × 34 queries = 9,486
item/query pairs in each of permitted and withheld-subtitle modes matched. Reused
275 frozen table-source inputs but compared Bank with bankName, not the localized
table utility. Node crypto independently checked the deterministic Ed25519 seed's
public-blob SHA256 fingerprint. Empty/short/name-matching queries never invoked a
failing subtitle loader; pending multi-term matching invoked it once; failures
propagated. Evidence: `checks/search-subtitle-{cases,output,result}.json` / probe log.
No permanent tests added; authored probe/comparator/UI helper sources removed.
Final fmt, 29 existing tests, all-target/all-feature Clippy with own warnings denied,
all binaries build and rustdoc passed. Vendor deprecation/future-compat warnings
remain in logs; final source/runtime hashes are in search-subtitle-result.json.

Initial native PID 114336: Card/Identity/Bank/Passport/License/SSH queries each found
one; bank table type and cardholder-only query found none. Initial malformed-SSH
PID 118264 exposed an early return that removed the table toolbar; those error
captures are excluded from final success evidence. The table now keeps its normal
toolbar and inserts the error only in the results area, with Search unavailable
instead of a false zero-result count.

Final-source PIDs 118968 / 122132 / 120172: error and folder-popover error, query
recovery, selected details retained during error and recovered afterward; restricted
subtitle query = 0 and protected query before/after proof/after item switch = 0/1/0;
Card/Bank/Passport positive queries were repeated on the final binary. All processes
exited 0 with empty stderr. Two encrypted local fixtures and all copied account-cache
files stayed byte-identical. Final hash: `checks/search-subtitle-final-exit.json`;
`shots/search-subtitle-{error-final,folder-error-final,error-selection-preserved,error-selection-recovered,restricted,protected-before,protected-after,proof-revoked,final-card,final-bank,final-passport}.png`.

Limits: source Login's FIDO2-username fallback is not represented in current Item
metadata; extra/encrypted SSH formats, other actual UI locales, 100ms debounce,
advanced Lunr, source runtime, egui runtime and full accessibility remain open.
The native reveal/proof gate remains stricter than unconditionally searching a raw
subtitle; this slice does not certify source policy parity or full-app completion.

## Search hostname / English minimum length — 2026-12-06

| File / field | Previous → current |
|---|---|
| src/search_hostname.rs, src/lib.rs | private hostname extractor/validator adapted from locked tldts-core 7.6.0; standard IPv6 validation, permissive scheme/port parsing, percent-decoded special hosts, frozen 136 Unicode IP-mapping ranges |
| licenses/tldts-core.txt | retains the adapted source's MIT copyright/license |
| src/search.rs | full URI/folder targets → Login hostname targets only, regex match 4 skipped; English threshold 2 UTF-16 units with Han/Hiragana/Katakana/Hangul exception |
| src/gpui_preview.rs | stale field-list placeholder → source English `Search vault` |

Compared exact hostname strings/null with the source's tldts 7.6.0 bundle and
Bitwarden Utils exclusions over 5,728 structured/mutated URI and Unicode IP-range
boundary cases: zero differences. The first probe exposed source-specific Unicode
case handling and lone-dot preservation; a broader mutation probe exposed scheme
detection past an earlier path/query delimiter. Shared extraction now follows the
first invalid scheme character, preserving all source validation. No app network
request or JavaScript runtime was added. URI temporary buffers zeroize.

24 search queries / 72 item-query pairs matched the extracted original basic method,
exact hostname library and English `isSearchable` rules. Native PID 114368: counts
host/path/query/secondary/regex/folder/short/clear/favorites-short = 1/0/0/1/0/0/3/3/0.
The initial CJK capture used an ANSI automation message and typed `q`; excluded and
retained as `hostname-search-cjk-ansi-failed.png`. Unicode rerun PID 116080 used
SendMessageW/U+6771 and displayed `東`, finding only `東京 account` (1 result).
Both processes exited 0, stderr empty, encrypted fixture bytes unchanged. Captured
hashes identify those tested builds. After replacing internal numeric scheme tags
with a Rust enum, the final source again matched all 5,728 hostname cases and 24
search queries; final native PID 112240 showed host/no-path/CJK counts 1/0/1,
exit 0, empty stderr and unchanged vault. Current-binary evidence is
`checks/hostname-search-final-runtime.json` and `shots/hostname-search-final-{host,no-path,cjk}.png`.
Other evidence: `checks/hostname-{cases,output,differences}.json`,
`checks/hostname-search-{queries,output,result,native-result,unicode-result}.json`;
`shots/hostname-search-{host,no-path,no-query,secondary,no-regex,no-folder,short,cjk,favorite-short}.png`.
Disposable probe source removed; downloaded source/oracle retained as evidence.
Final fmt check, 29 existing tests, all-target/all-feature Clippy with own warnings
denied, all binaries build and rustdoc passed. Vendor deprecation/future-compat
warnings remain captured in the logs. Final source/oracle hashes and MIT-license
equality were recorded in `checks/hostname-search-result.json`.

This supersedes the earlier full-URL/folder native search extension. Folder scope
still uses My folders; data was not migrated. App UI is currently English only.
Structured subtitle targets, actual other-language settings, debounce, advanced
Lunr, original runtime and egui runtime remain unverified. No full-search parity claim.

## Basic-search terms / NFD — 2026-12-06

| File | Previous → current |
|---|---|
| src/search.rs, src/lib.rs | new parsed zeroizing AND-term query, ECMAScript whitespace, lowercase/NFD removing only U+0300–036F, normalized metadata targets, notes and ID prefix >=8 UTF-16 units |
| Cargo.toml / Cargo.lock | reuses already locked ICU normalizer 2.4.0 as a direct dependency; no vault-format change |
| src/desktop.rs | category then whole-string match → separate category predicate plus shared query; convenience wrapper retained for existing callers |
| src/gpui_preview.rs | parse once per input change, combine category/query/folder scope, clear parsed state on Lock and folder navigation |
| src/egui_reference.rs | concatenated substring match → shared query after existing category predicate; compile checked, not runtime certified |

Disposable oracle extracted the original `SearchService.searchCiphersBasic` method
and supplied equivalent name/username/notes/hostname fixture targets: 81 query/item
pairs and 11 normalization cases matched. Category/privacy probe checked 5 filters
× 4 lifecycle states, missing-term rejection, password/TOTP exclusion. ECMAScript
BOM/NBSP splitting and NEL non-splitting are covered. Probe/comparator source removed.

Native PID 115664, final binary: cross-field accent query, notes, reversed term order,
missing term, ID prefix, excluded password and clear query were inspected. Counts
1/1/1/0/1/0/3; exit 0, stderr empty, encrypted fixture byte-identical.
Evidence: `checks/basic-search-{cases,output,result,native-result}.json`, gate logs,
`shots/search-{accent-cross-field,notes,term-order,no-results,id-prefix,no-password,cleared}.png`.

Scope limits: existing full-URL/folder and username targets remain native extensions;
source hostname-only and all structured subtitles are not yet ported. Source locale
minimum-length/CJK behavior, 100ms debounce, Lunr `>` and actual source runtime remain
unverified. No claim of full search parity or full application completion.
Final fmt, 29 existing tests, all-target/all-feature Clippy with own warnings denied,
all binaries build and rustdoc passed. Vendor deprecation/future-compat warnings
remain in captured logs. No permanent tests or source fixture helpers were retained.

## Hidden custom-field character count — 2026-12-06

`src/password_display.rs` + `src/lib.rs`: port source ColorPassword character
classification with its frozen emoji ranges and JavaScript ASCII word/digit rules.
A disposable Rust probe was compared with the source JavaScript for all 1,112,064
valid Unicode scalars; every tone matched. Surrogate code units are not valid Rust
strings. `chars()` matches source `Array.from`, including separate combining/ZWJ
code points. No permanent tests were added; probe source was removed.

`src/gpui_preview.rs`: Hidden details now offer Show/Hide character count after
permitted reveal. Numbered 28px cells wrap; hide removes the cells while retaining
the toggle until item/account/Lock transitions clear both sets. The existing Copy
action still fetches the raw permitted field, separate from numbered cell labels.
Light color tokens were checked directly against source `tw-theme.css`.

Native PIDs 111424 / 121900 / 117676 are terminal: normal/minimum, reveal/count,
hide/reshow, count off, item reset, 33-code-point Unicode fixture/wrapping, Lock and
restricted cache were inspected. Restricted fields have neither reveal nor count
actions; local original fixture and account-cache ciphertext stayed byte-identical.
All three stderr logs are empty. Evidence: `checks/password-display-result.json`,
source ranges/tones and gate logs; `shots/count-unicode-minimum.png`,
`shots/count-restricted.png`, `shots/count-rehidden.png`, `shots/count-off.png`.
Final palette-only build PID 119116: `shots/count-final-minimum.png`, 33 cells,
exit 0, stderr empty and vault byte-identical. Exact rendered main/number/special/
odd/even pixels were found in the count grid and compared with source light tokens;
see `checks/password-display-palette-pixels.json`. Final fmt/Clippy/build passed;
29 existing tests and rustdoc passed before the palette-only constants adjustment.
Full screen-reader access, selection-copy, org events, dark theme and source runtime
pixel equivalence remain unverified. Reference renderer count is not implemented.

## Custom-field dialog hints — 2026-12-06

`src/gpui_preview.rs`: Add dialog now renders the four source type hints and the
Linked-only HTML field label hint. Select confirmation refreshes the deferred body;
Edit label has neither hint, matching the source template. All five English strings
were compared exactly with the desktop locale. No persisted data changed.
Evidence: `checks/custom-hints-result.json` and fmt/Clippy/build logs.
Native PID 103208: all four type hints updated at 1280×900; Linked wrapped and
switched back to Text at 1196×719, removing the label hint. Existing Linked label
edit showed neither hint, as in the source. Clean Cancel/close completed; process
is terminal, stderr empty, fixture ciphertext byte-identical, captured EXE hash
matches the current build. Screenshots: `shots/hints-add-{text,hidden,checkbox,linked}.png`,
`shots/hints-minimum-{linked,text}.png`, `shots/hints-edit-linked-label.png`.
Full keyboard/accessibility remain unverified.

## Sidebar overlay and custom-field editing — 2026-12-06

| File / field | Previous → current |
|---|---|
| src/gpui_preview.rs / navigation | hidden native scroll area → visible vertical scrollbar, shared handle and fixed app/account sections; wheel/track/drag verified |
| src/gpui_preview.rs / details | 380px in-flow split pane → 460px absolute right overlay over the main panel, fixed Close header, independent scrollbar/occlusion; root-owned focus and guarded Escape after open/Save |
| src/custom_fields.rs | read model → serializable zeroizing drafts, source index, ordered linked options, defaults/validation and CR/LF display sanitation |
| src/vault.rs | v1/v2 only → additive optional fields and authenticated v3 when present; v1/v2 still readable, no startup rewrite |
| src/server.rs / src/desktop.rs | raw-only preservation → explicit editable drafts, source-index/type/revision+fields fingerprint checks, encrypted add/edit/delete/reorder, immutable restricted/unsupported rows and clone rekeying; metadata callers with None still retain raw |
| src/gpui_preview.rs / custom fields | no editor → Text/Hidden/Checkbox/Linked controls, add/edit-label dialog, delete/move, required-label/dirty/Cancel guards, eyes and imported-text edit history |
| src/egui_reference.rs | server-only detail reads → local detail reads/copy and preservation in metadata edits; reference custom-field editor remains pending |
| README.md; PORTING.md; PLAN.md; docs/0,2,3,4,5,6,9 | missing scope/migration → current behavior, user layout override, v3 compatibility and two new BDD headings |

Source/core: original linked decorators matched 27 option positions/defaults, six
unsupported linked kinds and required/whitespace-label behavior. Private encrypted
probes verified unchanged ciphertext, add/edit/delete/reorder, retained unknown
properties, fresh clone key, seven invalid-source/stale cases, four restricted
mutations, no forbidden Hidden decrypt, read-only/reprompt guards, local v1/v2/v3
and authenticated downgrade failure. Source fingerprint also detects changed raw
fields when revisionDate stays unchanged. Eleven HTML input sanitation cases
passed (CR/LF only, preserving tabs/Unicode). No live API write was made.

Native local: PID 121692 completed label/value edits, Checkbox false, linked
Password, added Text, move, deleted Hidden, required label, nested dialog Escape,
dirty window-close rejection and Save. A decrypted check proved exactly the four
expected fields and all other metadata unchanged. Later that window moved and
showed a new SSH draft from unattributed input; those later actions were excluded.
The window was left untouched to retain that draft (still live at final audit).
An initial label-click attempt did not establish focus; direct input was used to
verify value editing. Full label/a11y interaction remains uncertified.

Focus regression: the component Button replaces an externally supplied focus
handle. Moving ownership to the overlay container and restoring it after Save
fixed Escape. PIDs 120216/122640 verified normal/minimum open/close, focus return,
after-Save Escape, click-through prevention, required/disabled Add, validation
clearing, Hidden creation/masking/eye, dirty Escape, discard with byte-identical
vault, Lock/unlock and the four stored fields. Both exited 0. Primary-color text
was corrected to use the native Button label rather than a custom child color.

Imported multiline regression: cached editor PIDs 121256 and 120004 terminated;
the captured panic was `text argument should not contain newlines` in GPUI text
shaping. Text/Hidden initialization now strips CR/LF for display while retaining
untouched raw model strings; edit-back stays dirty. Final PID 113928 (exact target
EXE hash) verified multiline edit display, clean untouched Cancel, edit-back
discard, forbidden Hidden blank/disabled, no Hidden add choice, immutable unknown
row, protected proof/revocation and nested dialog layering. It then verified both
window sizes, Escape, menu drag, Lock and exited 0 with empty stderr. The encrypted
cache remains byte-identical to its baseline. The old retained native binary
(PID 117080) rejected v3 without changing the local file and exited 0.

Layout: final-source captures at 1280×900 and 1196×719 have identical visible
creation/header regions before/after opening: 35,600 + 49,600 = 85,200 equal pixels,
with nonempty text checks. This proves the captured visible regions; the source
layout keeps the table in its unchanged main flex container and adds the overlay
as an absolute child. Wheel/track/drag and reachable About were observed; header
and account controls remain fixed. Initial misplaced scrollbar and failed-focus
captures are not counted as successful final checks. Hidden windows produced
blank captures; successful final captures use owned PrintWindow at background
z-order, not desktop screenshots. Later uncontrolled state changes were excluded.

Final gates passed: fmt (again after removing helpers), 29 existing tests,
all-target/all-feature Clippy with own warnings denied, all binaries, rustdoc,
and Windows named-pipe self-check. One earlier diagnostic failed removing its
scratch directory with Windows sharing error 32; serial same-binary repro and
the final gate passed, owner unidentified, no cleanup suppression/code change.
The first stale probe after adding the fingerprint was correctly rejected;
refreshing the explicit draft before testing forbidden ciphertext passed.
Vendor deprecation/future-compat and incremental-cache notices remain external.

Evidence: `checks/overlay-custom-edit-result.json`, `overlay-fixed-runtime-result.json`,
`overlay-pixels-data-result.json`, `custom-edit-{core,text,native}-result.json`,
`custom-edit-{fmt,tests,clippy,build,doc,self-check}.log`, retained failure/repro logs,
and `shots/overlay-*.png` / `custom-edit-*.png`. Three closed local profiles decrypt
to exactly the expected four fields. 119 unique BDD headings / 35 local links
checked; specification counts are not passed E2E counts. Temporary probe sources
removed; binaries, profiles, logs and images retained. No forced-monitor code.

Remaining full-port work includes live server compatibility, reference editor,
source hints/count coloring/events, complete keyboard/label/a11y/pixel parity,
organizations/SSO/Send/import/export/background sync and other documented gaps.
The full Desktop goal remains active.

## Passport, License and document dates — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/document_date.rs; src/lib.rs | absent → shared zeroizing date parts/drafts, source parse/combine/calendar/numeric rules and English display |
| src/structured.rs; src/vault.rs | unsupported kinds → Passport 13 / DriversLicense 11 typed fields, source order/labels/masks/Copy/subtitles; enum readers fail on unknown new kinds |
| src/server.rs | skipped types 7/8 → personal decode/create/update/clone through the existing authenticated structured-field paths |
| src/gpui_preview.rs | absent categories/forms → License/Passport entries, three-part dates, raw preservation, edit history, dirty and pre-Save validation, masked monospace identifiers |
| src/egui_reference.rs | absent forms → shared date groups and transient drafts cleared on close/Lock; source fields and masks |
| PLAN.md; PORTING.md; README.md; docs/0,2,3,4,6,9 | missing document types → source index, requirements/design and two BDD headings with scoped evidence |

Disposable probes compared original DateFieldGroup parse/combine/validation code
with 1,540 calendar groups, numeric edits, date display and both subtitle getters.
Field order/labels/sensitive/Copy availability match the original 13/11-field forms
and views. English month labels/default selection were compared with source locale
messages. Checks include year 0000's source 1900 mapping, leap years, partial dates,
raw preservation, edit-back canonicalization and initially invalid imported values.
Evidence: `checks/document-source-{cases,result}.json`, `document-core-result.json`
and `document-core.log`.

Current-source private server probe passed both types' complete encrypted decode/
create/update/clone payloads, null empty fields, item-key and unknown-field retention,
fresh clone key, hidden ciphertext preservation, read-only/reprompt guards and atomic
failure on a corrupt encrypted date field. A synthetic six-item encrypted cached
account was created; no real server or real vault was used. Evidence:
`checks/document-server-result.json` / `document-server.log`.

Owned local GPUI PID 119468 passed normal/minimum views, both filters/subtitles,
English dates, identifiers masked by default, license-number eye, untouched editor
close without dirty/rewrite, dirty Close/Cancel/Keep, rejected February 29, 2023 Save
with unchanged file bytes, numeric-filter correction to 2024 and successful Save,
license metadata-only edit, new License with leading-zero identifier, new Passport
with empty optional dates and Lock/unlock/reopen. A separate decrypt probe verified
all four records: exactly the intended passport date/license class changes, every
other original field unchanged, unchanged raw license dates and new record values.
Evidence: `document-native-data.json/.log`, `shots/document-*.png` and retained profile
`checks/document-items-ui-20261206/`. An uncontrolled resize caused an early coordinate
attempt to hit the wrong fields; it was not counted as the calendar check. Stable
1196×719 retry images `document-nonleap-verified` / `document-invalid-save-rejected`
and byte comparison prove the reported rejection. Process exited normally, code 0.

Owned synthetic cached PID 113752 passed protected Passport reprompt → proof/details,
Hidden License with blank/disabled identifier/date fields, metadata-only form, Cancel
and Lock. Its encrypted cache is checked unchanged in the final evidence. Occluded
screen captures were discarded; subsequent captures used PrintWindow on the owned
HWND, preserving the user's other windows. Process exited normally, code 0.

Reference date-group headless rendering passed at 260/344/500px for normal,
overlength imported-year and invalid edited dates; untouched values stayed unchanged.
Evidence: `checks/document-egui-layout.json/.log`. Reference native document interaction
and complete keyboard/focus walks are not certified by that layout probe.

Final fmt, all 29 existing tests, all-target/all-feature Clippy with warnings denied,
all-bin build, rustdoc and Windows named-pipe diagnostic passed. Clippy's redundant
zero guard was corrected without suppressing the lint. Logs are
`checks/document-items-{fmt,tests,clippy,build,doc,self-check}.log`.
Final executable PID 123656 reopened the four-record local file, showed source date
controls, independent Passport/national-ID eyes with monospace values, source
-- Select -- defaults and clean Cancel of existing/empty drafts. PID 123728 repeated
cached protected Passport proof, hidden License/date controls, Cancel and Lock.
Both exited normally, code 0. Exact target executable hashes match both final
profiles. Final local vault bytes are unchanged from copied input; both cached
profiles retain their original encrypted cache hashes. Strict final evidence checks
all 24 domain fields are EncString, 116 unique BDD headings and 35 local links.
See `checks/document-items-result.json` and `shots/document-final-*.png`.
Disposable source helpers were removed; results, synthetic profiles and binaries retained.
No dependencies, permanent
test cases or encrypted storage versions changed. Limits: live API compatibility,
organizations, event collection, exact blur/touched timing, pixel/platform a11y and
locale parity remain pending. The native form shows validation feedback immediately;
source cross-field messages also depend on group blur/touched state. Imported
overlength numeric day/year is capped on first edit; English date display uses chrono
calendar bounds and reports unsupported imports explicitly while retaining raw data.
116 BDD headings remain specifications, not 116 automated tests.

## Source table subtitles — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/structured.rs | model summaries only → table-specific Card/Identity/BankAccount formatting, source short-number/UTF-16/whitespace behavior |
| src/vault.rs | no table subtitle → shared typed dispatch, Login/local Passkey username, empty Note, supported SSH fingerprint; parse errors returned |
| src/gpui_preview.rs | name-only item button → name + muted individually truncated subtitle, same single button/56px virtual row; can_reveal checked before formatting |
| src/egui_reference.rs | name-only item button → bounded two-label clickable cell with one focus target, name tooltip, button role and visible focus outline; independent truncation |
| PLAN.md; PORTING.md; README.md; docs/0,2,3,4,6,9 | pending/misidentified bank subtitle → actual table utility behavior and AC-native-table-subtitles |

The source table calls `CipherViewLikeUtils.subtitle(row, i18nService)`, so BankAccount
uses English source account-type labels plus masked digits, not model bankName.
275 cases evaluated original extracted Card/Identity getters and bank-table utility,
then compared native results: empty/short/formatted/leading-zero/Amex numbers,
unknown types, Unicode/UTF-16 suffixes and whitespace. This caught a trailing-space
Identity mismatch; the shared formatter was corrected and all cases passed.
An unpaired UTF-16 suffix is normalized to the browser-visible replacement character
for comparison with Rust UTF-8 strings. Existing typed fields conflate absent/empty
source values; no schema/normalization change was made. Supported SSH fingerprint
and malformed-key error were checked separately. Evidence:
`checks/table-subtitle-{source,core}.json`, cases JSON and core log.

Owned GPUI PID 96048 used a synthetic 501-item encrypted local vault. Standard and
1196×719 views showed Login, Card, Identity, BankAccount, Note, SSH and native Passkey
subtitles; unknown bank type with number 1234 showed *234. Long username stayed
inside the name column. Card/Bank detail drawers, Tab via the next row checkbox to
its item button, Enter opening Account/Card, and scroll through Fixture 501 passed.
Rows remained 56px and subtitle text introduced no additional focus target. An empty
New Card opened via keyboard Space was closed without Save. Process exited code 0.

Owned cached synthetic PID 123204 showed no Protected A/B or Hidden value subtitles,
while Read only showed its allowed username. Successful item proof exposed only A's
subtitle; selecting Hidden removed that grant/subtitle and kept Hidden's row blank.
B prompted independently; Escape cancelled and Lock cleared the view. Process exited
code 0. Cache hash comparison and final build evidence are collected in
`checks/table-subtitle-result.json`. Screenshots: `shots/table-subtitle-*.png`.

Reference egui cell headless rendering passed at widths 80/180/300: two independently
truncated single-line labels, bounded width and 44px cell height. This check caught
natural content shrinking the initial cell to 33px; minimum height now preserves
44px. Reference native PID 116620 launched/closed normally, but targeted synthetic
mouse messages did not switch its auth tab, so its native table interaction is not
certified. Evidence: `checks/table-subtitle-egui-layout.json/.log`.

Final fmt, all 29 existing tests, all-target/all-feature Clippy with warnings denied,
all-bin build, rustdoc and Windows named-pipe diagnostic passed after the reference
cell correction. Logs: `checks/table-subtitle-{fmt,tests,clippy,build,doc,self-check}.log`.
Final executable PID 122536 repeated 501-item normal/minimum/scroll-to-last checks;
PID 114788 repeated restricted rows, successful A proof, revoked A subtitle on Hidden
selection and Lock. Both exited 0. Final profiles match the target executable hash;
both cached fixture copies retain their original encrypted cache hashes, and final
local vault bytes match the copied input. Strict evidence also checked 114 unique
BDD headings and 35 local links. Final screenshots use `table-subtitle-final-*`.
Owned disposable source helpers were removed; profiles/binaries/results retained.
No permanent test cases,
new dependencies or data-format changes. 114 BDD headings are specifications, not
114 executed tests. Full table icons/columns/a11y, Login server FIDO username fallback,
other SSH formats, original Electron runtime/pixel comparisons and live server parity
remain pending. This change does not restore forced monitor-2 placement.

## Bank account cipher and native form — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/vault.rs; src/structured.rs | unsupported kind → BankAccount with ten zeroizing camelCase fields, source masks/order/labels, account-type choices and bank-name summary |
| src/server.rs | skipped type 6 → personal sync/create/update/clone; existing raw-key/unknown-field/permission guards retained |
| src/gpui_preview.rs; src/egui_reference.rs | absent category/form → Bank accounts/create entry and shared structured forms; ASCII PIN edits; source Copy availability; GPUI independent eye suffixes |
| PLAN.md; PORTING.md; README.md; docs/0,2,3,4,6,9 | bank gap → implemented foundation, source index, design and AC-bank-account; remaining parity limits explicit |

Disposable current-source server/model probe passed all ten encrypted fields on
decode/create/update, per-item-key preservation, fresh-key clone, unknown raw-field
preservation, hidden metadata-only save without ciphertext replacement, read-only
rejection, reprompt grant, corrupt-bank decode atomicity, local encrypted round-trip
and wrong-password rejection. No real server or real vault was used.
`checks/bank-account-core-result.json` / `bank-account-core.log` retain results.

Source comparison checked exact ten-field order/labels/sensitive flags, seven account
types plus empty choice and EncString declarations for every field against the local
Bitwarden checkout. `checks/bank-account-result.json` records scoped evidence.

Owned GPUI PID 118868 passed local unlock, Bank accounts filter/count, masked four
values, native Edit PIN filtering (`a9-07x` appended to a leading-zero PIN), independent
eye, keyboard Down/Enter Checking → Savings, Save, new Bank account with leading-zero
account number, minimum 1196×719 scroll/Save, Lock/blank unlock and reopen, remasked
PIN, populated Clone and Cancel. The process exited normally with code 0. Screenshots
are `shots/bank-account-*.png`; retained synthetic profile/executable is
`checks/bank-account-ui-20261206/`. A separate decrypt probe verified both records,
all ten original fields, changed type/PIN, empty type and leading-zero new number;
clone cancellation added no record. See `bank-account-native-data.json/.log`.

Final fmt check, all 29 existing tests, Clippy all targets/features with warnings
denied, all-bin build, rustdoc and Windows named-pipe diagnostic passed. Logs are
`checks/bank-account-{fmt,tests,clippy,build,doc,self-check}.log`. The exact executable
used for native checks matches the final build hash in `bank-account-result.json`.
Existing vendored dependency deprecation/future-compatibility notices remain.
No permanent test cases or dependencies added.
113 BDD headings are acceptance specifications, not 113 runtime tests.

Limits: no live server/API feature-gate compatibility proof, original Electron runtime
comparison, pixel parity, platform accessibility certification or event collection.
Native egui compiled but its bank interactions were not exercised. Bank-name summary
is stored/searchable; table subtitle rendering was still pending at this slice and
is implemented by the follow-up above. Bank-specific native hidden/read-only/
reprompt gates were proved at core level, not repeated with a cached native bank fixture.
Physical display reconfiguration and a new process restart are not certified here;
window persistence remains the separately verified implementation below.

## Master-password reprompt dialog — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/gpui_preview.rs / RepromptDialogBody, queue_reprompt | Inline drawer verification form → deferred native 520px modal using source title/description, autofocus, eye suffix and OK/Cancel; protected underlay stays gated |
| src/gpui_preview.rs / verify_item, reset_reprompt_input | Submit any string from selected item → required validation and actual protected target, busy guard, replacement input entities/mask reset and stable worker-time keyboard focus |
| src/gpui_preview.rs / cancel/close, poll, Lock | Separate inline cancellation → shared Cancel/Escape cleanup, late-proof cancellation retained, successful proof closes modal, dirty hidden drafts retain discard/keep |
| src/gpui_preview.rs / input Enter | Dialog-wide Enter action → InputEvent::PressEnter with exact input focus check; suffix eye keeps Enter/Space click behavior |
| src/gpui_preview.rs / navigation, Settings, SSH | Existing dialog guards → include reprompt body/pending state and notifications; Lock removes the dialog |
| docs / README / PORTING / PLAN | Inline reprompt description → source/FR/BR/design and AC-native-reprompt-dialog; 112 unique BDD headings |

- Source: password-reprompt.component.ts/html, PasswordRepromptService, password-
  input-toggle directive and English desktop messages. Required validation precedes
  proofOfDecryption. Native preserves the existing worker/backend proof, item-scoped
  grants and hidden/read-only gates. Native still replaces credentials after failed
  submit (existing behavior); no cache/account schema or proof algorithm changed.
- Disposable encrypted cache fixture contained Protected A/B, Hidden value and Read
  only. It reused current server_cache source plus the fixture's PBKDF2 derivation;
  the actual public DesktopVault API reopened it, rejected a wrong password, accepted
  the correct password, denied a grant for the other item and denied hidden reveal.
  Cost was 600000 iterations; no online login, sync or server mutation was made.
- Initial owned PIDs 104808/101516 exposed an Enter bug: the eye's focused suffix
  is inside Input's key context, so Input emits PressEnter even for that child. A
  dialog-wide Enter binding and then an unfiltered InputEvent handler both submitted
  unexpectedly. Final handler checks the input's exact focus handle, preserving
  native keyboard clicks. Earlier failing screenshots remain as regression evidence.
- Final exact executable PID 115584 opened the source dialog before details. Input
  autofocus and empty Enter validation worked. Tab/Space showed the dummy password;
  Enter on the eye hid it without starting proof. Enter in the input started proof;
  busy controls were disabled with a blank/remasked input. Wrong password kept the
  dialog, focused a fresh blank input and showed the error without network wording.
  Correct password closed it and opened A. The 1196×719 capture showed the error,
  input, eye and both actions fully inside the modal.
- Switching to B required a new blank proof. A targeted Enter immediately followed
  by Escape cancelled while the proof was still running (busy screenshot with no
  modal), then status became Verification cancelled. Reopening B still required
  proof, demonstrating no accepted late grant. Cancel button also closed the prompt.
  Hidden value retained disabled reveal/copy, and Read only retained disabled edit/
  mutation controls. Lock after closing the prompt returned to blank cached Unlock.
  Runtime Lock while a modal is active, dirty protected draft re-verification and
  pending SSH deferral were inspected in code, not newly exercised in this fixture.
- All three owned native processes exited 0. Original/repro/final/verified encrypted
  cache hashes matched. Grants and credential plaintext were not persisted. Final
  native logs had no panic or known fixture credential. Keyboard actions were
  targeted WM_KEY events; no manual keyboard or platform screen-reader claim.
- After the focus correction, final fmt, 29 existing tests, Clippy all targets/
  features with warnings denied, all-bin build, rustdoc and Windows named-pipe
  diagnostic passed. Existing dependency notices remain. Root CLAUDE.md says Skip
  write testcase; disposable Rust fixture and Bun/UI helper sources were removed.
- Strict Bun evidence: checks/reprompt-dialog-result.json, fixture-result.json,
  reprompt-dialog-*.log/sha256 and shots/reprompt-dialog-*.png. Documentation has
  112 unique BDD headings, balanced fences and 35 local links; these are acceptance
  specifications, not 112 executed E2E cases. Native profiles/binaries retained.
  No live server, local reprompt setting, SSO/no-master-password proof, batch/delete
  eye controls, egui modal or full Desktop accessibility/pixel-parity certification.

## Remember Windows monitor and geometry — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/window_placement.rs / forced placement | Hard-coded DISPLAY2 selector/centering → removed; GPUI restores saved monitor identity/work-area-relative position and size; disconnected display or unreachable titlebar recovers on primary |
| src/window_state.rs / lib.rs | No window record → bounded strict version-1 harbor.window-settings, normal screen x/y/w/h/maximized plus optional monitor name/work-area origin, atomic pending-file replacement; old geometry-only records read without rewrite |
| src/gpui_preview.rs / startup, close | Default size and forced monitor → OS default when no saved state; restore saved state, save only after existing close guard accepts; report save failure without trapping exit |
| src/egui_reference.rs / startup | Forced monitor-2 call → removed; egui keeps OS placement and has no new geometry persistence |
| docs / README / PORTING / PLAN | Forced-monitor requirement → latest user instruction to remember monitor/location/size; AC-native-monitor-remembered replaces the old monitor-two criterion; AC-native-window-geometry added |

- The user's later instruction removed forced monitor 2 entirely, superseding the
  earlier request. No DISPLAY2 selector or position_on_second_monitor call remains
  in src. Monitor names are read from Windows, not hard-coded as a preferred device.
  Normal bounds use GetWindowRect. Minimized/maximized capture uses normal placement
  converted from workspace to screen coordinates; minimized sentinel bounds are
  never persisted. Monitor identity rebases position when its work-area origin moves.
- Disposable Rust probes passed positive dimensions/overflow rejection, negative
  coordinates, preserving primary placement, unreachable titlebar recovery, large
  size fitting, bounded/invalid-file retention, pending failure, no read-time rewrite
  and unchanged vault/account sentinels. Monitor probe additionally covered relative
  work-area rebase, primary recovery, old records without monitor, monitor roundtrip
  and invalid monitor names. Physical display unplug/rearrangement was not performed.
- Final exact executable used retained profile checks/window-geometry-final-20261206.
  PID 108356 moved to (2690,-500), 1250×810 and closed: settings recorded that normal
  rectangle and Windows monitor identity. PID 109092 moved to primary (140,180),
  1280×840, minimized, then closed: settings retained those normal bounds rather than
  (-32000,-32000). PID 114088 maximized from that normal rectangle, closed and stored
  maximized:true. PID 109040 opened maximized; Windows Restore returned exactly to
  (140,180), 1280×840. Native read hashes were unchanged before accepted close.
- Two later ordinary captures differed from stored bounds after long uncontrolled
  intervals. They are retained as unattributed observations, not counted as passing
  restart checks; code inspection found no later placement loop, and no external
  window-manager setting was changed. Controlled startup capture/close then proved
  exact restoration on primary (PID 112892) and secondary with negative y (PID 111416).
  Additional 49-sample, 250ms passive watches ran for over 12 seconds on each display
  (PIDs 113384/115564); coordinates and dimensions stayed unchanged. These are Win32
  handle measurements, independent of foreground/occlusion and not screenshot proof.
- PID 110736 encountered an owned existing pending file on close. It exited 0,
  logged Cannot remember window bounds / previous pending file retained, and left
  the previous settings byte-identical. The owned fixture was removed after content
  verification. All owned final native processes exited 0; vault hash was unchanged.
  Dirty-draft refusal still precedes remember in the handler; this ordering was
  inspected, not newly exercised as a runtime dirty-close test in this slice.
- Final fmt, 29 existing tests, Clippy all targets/features with warnings denied,
  all-bin build, rustdoc and Windows named-pipe diagnostic passed after removing the
  forced-monitor code. Dependency notices remain. No permanent tests were added.
  Strict Bun assertions verified both core results, native records, executable/vault
  hashes, pending failure, source guards, 111 unique BDD headings, balanced fences
  and 35 local links. BDD headings are specifications, not 111 automated executions.
- Evidence: checks/window-geometry-result.json, core-result.json, monitor-core-result.json,
  window-geometry-*.json/log and editor-visibility-result.json. Geometry captures use
  numeric records; screen images that could show an occluding application were
  removed. Owned helper sources were removed; binary/profile artifacts retained.
  Scope: main Windows GPUI window and compatibility entry. Forced termination does
  not save, display names can change when Windows re-enumerates devices, and egui
  persistence / macOS / Linux window restoration are not implemented in this slice.

## Item editor secret visibility — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/gpui_preview.rs / field_with_input, visibility_button | Duplicated auth eye layout → shared label-focus/input renderer and native 32px eye/eye-off with stable named tooltip |
| src/gpui_preview.rs / EditorSecret | Password permanently masked, TOTP/structured separate Show text → typed Password/TOTP/sensitive structured targets and independent mask-only toggle using existing per-editor reveal set |
| src/gpui_preview.rs / editor_secret_allowed | Render-only restrictions or separate handlers → recheck opened/busy/source can_reveal and clone eligibility at activation; old unloaded server TOTP stays unavailable |
| docs / PORTING / README / PLAN | Missing editor suffix parity → source/FR/BR/design and AC-native-editor-visibility |

- Read source Login password/TOTP, Card number/code and Identity SSN/passport
  password-toggle suffixes and viewHiddenFields guard. Existing draft/backend
  validation and persistence were retained. New/Edit/Clone state still starts masked.
- Owned native PID 109116 used three real encrypted fixtures on monitor 2. Login
  Password revealed alone; TOTP Tab/Space revealed independently, Enter hid it.
  Closing after toggles did not ask to discard, and vault bytes matched the initial
  hash. Card Number and Security code revealed independently, including keyboard
  focus. At 1196×719, scrolling reached both fields and Save/Cancel. Save without
  value edits succeeded and reopening reset both masks. Identity SSN/passport
  toggled independently; Lock removed the editor and a fresh unlock/reopen showed
  both masked. Clone Login started masked, then both values toggled; closing did
  not create an item. New Login accepted/revealed a draft secret; Lock discarded it.
- Disposable backend reopen asserted an item count of three and all six original
  secret values unchanged after the native flows (checks/editor-visibility-values-
  after.json). Encrypted bytes may change on Save because of nonce/re-encryption;
  the no-edit toggle/Close check separately asserts byte equality. PID exited 0.
- This editor runtime preceded the later Windows geometry extension in this turn;
  final gates and executable smoke are recorded with that feature below. Screenshots
  shots/editor-visibility-*.png and checks/editor-visibility-*.log retain its evidence.
  Keyboard events were targeted WM_KEY events. No live restricted server, missing
  legacy server TOTP, expired clone permission or platform screen-reader runtime
  proof; those guards were inspected in code, not inferred from local fixtures.
  Reprompt/batch/delete eye controls remain pending. No permanent tests added.

## Authentication password visibility — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/gpui_preview.rs / auth_password_field | Permanently masked master/confirmation fields → independent suffix eye/eye-off buttons, 32px, native keyboard focus, click toggle and busy guard; shared by local, server and saved-account auth routes |
| src/gpui_preview.rs / clear_passwords | Replace credential entities → also reset both visibility flags; retains existing submit/mode/account/Lock cleanup and prevents undo restoring an old credential |
| src/design.rs / NativeAssets | Four icons → six with embedded eye/eye-off; no network assets |
| docs / README / PORTING / PLAN | Missing auth visibility → source/FR/BR/design and AC-native-auth-visibility; 109 unique BDD headings |

- Read login.component.html, input-password.component.html and the common
  password-input-toggle.directive.ts. Source uses a click toggle, initial false,
  changing eye icon and state-independent toggleVisibility label. Native uses the
  installed InputState::set_masked (does not alter value/selection) and focusable
  Button instead of its built-in mouse-hold mask control with tab_stop(false).
- PID 66672 used a new disposable profile on monitor 2. Master showed the entered
  fixture while confirmation remained masked; Tab/Space revealed confirmation,
  Enter hid it and showed a native focus ring. At 1196×719 both fields, eye buttons
  and submit were visible. Server master also toggled; switching back to Local
  reset both fields and icons. A mismatched create showed the original validation
  error and cleared/remasked credentials. Then matching values created an actual
  encrypted empty vault after toggling both fields. Busy screenshot showed empty
  disabled inputs/buttons. Lock returned to an empty masked input. Tab/Enter
  revealed a fresh unlock value; Home/insert/backspace still allowed successful
  unlock with the same credential. Process exited 0.
- Native screenshots exposed a stale dynamic Show tooltip after click. GPUI keeps
  a visible hover tooltip entity, while Button captures its text when built. The
  shared helper now uses the source's stable Toggle visibility wording. Final PID
  108292 used a separate retained profile with a byte-identical copy of the fixture
  vault and exact final executable. Actual pointer hover displayed the same correct
  Toggle master password visibility tooltip in both masked and visible states.
  Final executable unlocked the fixture successfully, then exited 0.
- Normal captures restored monitor-2 bounds (2572,12), 1416×939; later OS-sized
  captures were 1454×943 on that display. Keyboard tests sent targeted WM_KEY events
  to the owned window, not a human keyboard session. Vault SHA-256 before/after
  Lock/Unlock and both profiles matched. Non-executable profile files contained no
  plaintext fixture credential; native logs contained no fixture values or panic.
- Final fmt, 29 existing tests, Clippy all targets/features with warnings denied,
  all-bin build, rustdoc and Windows named-pipe diagnostic passed after tooltip fix.
  Existing dependency deprecation/future-compatibility notices remain. No permanent
  tests added per root CLAUDE.md. Disposable Bun evidence asserted source/reset
  contracts, artifact hashes, gates, 109 unique BDD headings, balanced fences and
  35 local links; it does not automate interpretation of screenshots.
- Evidence: checks/auth-visibility-result.json, checks/auth-visibility-*.log and
  shots/auth-visibility-*.png. Owned helper sources removed after verification;
  executable/profile artifacts retained. BDD counts are specification headings,
  not automated scenario executions. No live server auth, saved-account runtime,
  platform screen reader, egui toggle or full Desktop pixel-parity claim.

## Numeric session timeout foundation — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/session_timeout.rs / lib.rs | Fixed duration → validated numeric minutes, seven source presets and Custom; separate bounded versioned per-account storage with atomic replacement |
| src/gpui_preview.rs / Security | Read-only five-minute setting → local select and Custom Hours/Minutes, immediate valid saves, accepted-value timer and visible save-error rollback |
| src/gpui_preview.rs / automatic lock | Fixed elapsed check → accepted numeric timeout with source focused-view suppression; remote retains default five minutes and disabled configuration |
| docs / README / PORTING / PLAN | Fixed timeout description → local numeric foundation, source references, limitations and AC-native-session-timeout; 108 unique BDD headings |

- Source: session-timeout input/settings components, settings component service
  and VaultTimeoutService. Numeric presets are 0/1/5/15/30/60/240 minutes; Custom
  requires nonnegative whole hours, minutes 0–59 and a positive total. Focused
  views suppress numeric auto-lock. Native preserves its previous five-minute
  default; this is not a claim about the source's injected default configuration.
- Disposable Rust checks covered all seven expiry boundaries, focused suppression,
  four valid and six invalid Custom values, overflow, missing-file default without
  write, local/US/EU isolation, unchanged other preferences, and four malformed or
  oversized files retained. Existing pending files fail without replacement.
- Owned native PID 115220 ran on monitor 2 at (2572,12), 1416×939; minimum
  1196×719. Unlock and selecting Custom did not create a settings file. Custom
  0h7m saved; invalid -7 showed an error and retained the saved hash. Correcting
  back to 7 cleared validation without rewriting. One-minute timeout remained
  unlocked beyond a minute after a targeted WM_ACTIVATE notification; a targeted
  inactive notification then locked it. These were synthetic Windows focus events,
  not a manual Alt-Tab or human keyboard-focus test. Process exited 0.
- Restarted the final executable as PID 105700 using the same disposable profile.
  Security displayed the retained one-minute value and load did not rewrite it.
  Creating an owned pending fixture then selecting 15 minutes showed the save
  failure, restored one minute and retained the settings hash. The fixture was
  removed after strict content verification. Process exited 0; vault hash unchanged.
- Final cargo fmt --check, 29 existing tests, Clippy all targets/features with
  warnings denied, all-bin build, rustdoc and Windows named-pipe diagnostic passed.
  Dependency deprecation/future-compatibility notices remain. No permanent tests
  added (root CLAUDE.md); disposable helper sources removed after verification.
- Strict Bun evidence: checks/session-timeout-result.json and core-result.json;
  logs checks/session-timeout-*.log; screenshots shots/session-timeout-*.png.
  Executable hashes match the final build; native logs contain no panic or known
  fixture passwords. Documentation has 108 unique BDD headings, balanced fences
  and 35 existing local links. BDD is specification coverage, not 108 automated runs.
- Scope remains local numeric/Custom Lock. Remote policy evaluation/configuration,
  Never, system idle/lock/sleep/restart modes, timed Logout, PIN and biometrics are
  pending. No live server-policy, original Desktop runtime or cross-platform proof.

## Minimize when copying — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/clipboard.rs / Entry, Options | Delay-only account record → optional default-off minimizeOnCopy, false omitted; typed options API, original delay APIs retained and preserve flag through shared validated atomic update |
| src/gpui_preview.rs / Copy callers | Clipboard ownership only → Window passed from all six Copy paths; write value/start ownership deadline before conditional window minimize; clearing never invokes minimize |
| src/gpui_preview.rs / Account preferences | Clear clipboard only → source checkbox/hint, 32px target, immediate per-account save and state rollback on failure; session open loads both settings or defaults safely |
| src/gpui_preview.rs / save_clipboard_options error | Previous success status remained visible after failure → clear old status before showing error for either option |
| docs / README / PORTING / PLAN | Missing minimize setting → source/FR/BR/design and AC-native-minimize-copy; 107 unique BDD headings |

- Read source settings-dialog.component.ts/html, desktop-settings.service.ts,
  DesktopCopyListenerService and messaging.main.ts. The source flag is per-user,
  default false, retained on logout; Copy sends minimizeOnCopy and the main process
  minimizes only when enabled. Native matches that flow and keeps the existing
  canonical portable account identity rather than source user UUID storage.
- Disposable Rust probe passed missing/legacy default-off without read rewrite,
  local/US/EU isolation, enable/reload, old delay API retaining the new flag, false
  omission and old strict-schema rejection of enabled entries. Invalid boolean
  strings and existing pending files failed without replacing settings. Old-schema
  rejection is a parser characterization, not an old executable runtime test.
- Owned PID 112336 opened monitor 2 at (2572,12), 1416×939. Default-off Generator
  Copy wrote a 14-character generated fixture without minimizing. Enabling the
  checkbox saved minimizeOnCopy:true with the same tenSeconds delay. Copy minimized
  the window; Windows IsIconic and clipboard hash confirmed it. After 11 seconds,
  the clipboard was empty while the window remained minimized. Exit 0.
- A later 32px checkbox target improvement was included in PID 113528. Restarted
  the same profile and saw the retained checked flag. Minimum 1196×719 showed the
  checkbox, hint and Close. Login Copy wrote the known disposable fixture and
  minimized; restore retained the item and copied value. Tab×2/Space turned the
  checkbox off and the false field was omitted without changing delay. A forced
  pending-write failure kept it off; Login Copy afterward did not minimize. Exit 0.
- That failure reproduced a UI defect: the earlier saved-status message remained
  beneath the new error. Both option callers share save_clipboard_options; its
  error arm now clears status. Rebuilt and reran all final gates. Final PID 112808
  saved on then off, hit the same pending-file error, showed only the error and
  retained unchecked state/unchanged settings bytes. Copy of the Login fixture
  afterward succeeded without minimizing. Exit 0. The earlier save-failed screenshot
  is the reproduced defect; final-save-failed is the corrected result.
- The three runtime phases are recorded with separate executable hashes. The final
  copied executable exactly matches target/debug/harbor-vault.exe; the earlier
  Generator/expiry and restart/minimum observations precede the target-size/status
  refinements described above. Vault SHA256 stayed unchanged across all phases.
  Pending failure fixtures were removed only after checking their exact owned
  contents. No real account or user credential was used.
- Final fmt, 29 existing tests, all-target/all-feature Clippy -D warnings, all-bin
  build, rustdoc and Windows/named-pipe self diagnostic passed. Existing dependency
  warnings remain. No permanent tests were added under CLAUDE.md; disposable Rust,
  Windows and Bun source helpers were removed after verification.
- Evidence: checks/minimize-copy-{core-result,result}.json, enabled/off settings
  snapshots, native state/clipboard JSON, settings failure/vault hashes, three
  executable hashes and final gate/self-check logs; shots/minimize-copy-* retain
  observed UI and regression captures. Strict Bun assertions checked source text/
  flow, Copy routing/order, native states/hashes, 107 unique BDD headings, balanced
  fences and 35 local links. BDD heading count is not E2E coverage.
- Remaining: real-account switching UI, native Copy matrix for structured/SSH/TOTP/
  notes, blocked-Copy cases with minimize enabled, cross-platform minimize and full
  a11y coverage. Those paths share the helper and their prior permission checks,
  but were not all exercised natively in this round. Tray/background behavior and
  the other Desktop Settings/features remain incomplete.

## Desktop Settings dialog and tabs — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/gpui_preview.rs / Settings entry | Flat tools route replacing item context → deferred Settings dialog over current route/selection; old Settings tools branch removed |
| src/gpui_preview.rs / SettingsDialogBody | Single mixed card → Security, Account preferences, App preferences underline tabs in source order, owned focus/arrows/Home/End/Space/Enter and bounded panel scroll |
| src/gpui_preview.rs / content and lifecycle | Session/clipboard/SSH mixed together → respective tabs, in-dialog success/error text, Close/Escape handling, reopen at Security, Lock cleanup and queued SSH approvals while Settings is open |
| docs / README / PORTING / PLAN | Flat Settings design → source modal/tab mapping, FR-native-settings-dialog and AC-native-settings-dialog; 106 unique BDD headings |

- Read Desktop settings-dialog.component.html/ts: Security, Account preferences and
  App preferences; clipboard belongs to Account preferences and SSH to App preferences.
  Reused the installed GPUI TabBar/Tab and existing source behavior, preserving
  immediate account-local preference saves. The dialog builder captures a separate
  render entity instead of reading VaultUi during Root construction, following the
  existing Generator dialog pattern. Unsupported PIN/biometrics/theme/language/
  background/autotype preferences remain explicit limits, without fake controls.
- Initial cargo check found a misplaced navigation hook and an unavailable color
  constant; both were corrected before native verification. An initial process was
  opened before linker completion, then closed without interaction. After the build
  ended, the executable was recopied and its hash checked before the verified run.
- Verified owned PID 112796 on monitor 2 at (2572,12), 1416×939 and minimum
  1196×719. Selected Multi URL before opening Settings. Security appeared over the
  still-selected item. Right switched to Account preferences; a native select
  changed Never to 10 seconds and Enter saved it without closing the dialog.
  Success feedback appeared inside Settings and the settings JSON matched.
- App preferences showed SSH controls. Enabling the existing agent changed its
  status to Listening · Windows OpenSSH pipe through the deferred body notification.
  No SSH key or signing request was involved in this test. Minimum size kept tabs
  and Close visible while the content panel scrolled. Home selected Security, End
  selected App preferences, Left selected Account preferences; Space/Enter retained
  the open dialog and visible tab-group focus.
- Tab focused Clear clipboard and Enter opened its dropdown. Escape closed that
  dropdown; the next Escape closed Settings and returned to the selected Multi URL.
  Close also returned to that item. Reopening began at Security and the next Account
  tab retained the saved 10-second value. These are targeted keyboard checks, not a
  complete focus trap, screen-reader or WCAG audit.
- Guarded Ctrl+L was not sent because the owned window could not gain foreground;
  no global keystroke was delivered to another app. Left Settings open without input
  while running checks; the process stayed live. A later capture found the owned
  window minimized; restored it through Windows APIs without app key/mouse input.
  At 09:56:16 local time it showed Unlock, no Settings dialog and the locked status,
  proving automatic five-minute idle Lock cleanup. Closed normally with exit 0.
  The cause of window minimization was not determined or treated as an app defect.
- Final fmt, 29 existing tests, all-target/all-feature Clippy -D warnings, all-bin
  build, rustdoc and Windows/named-pipe self diagnostic passed. Existing dependency
  deprecation/future-compatibility warnings remain. No permanent tests were added
  under CLAUDE.md; the disposable Windows/Bun helper sources were removed after checks.
- Evidence: checks/settings-dialog-result.json, final gate/self-check/native logs,
  vault before/after hashes and shots/settings-dialog-* standard/minimum captures.
  Strict Bun checks source tab placement/order, retirement of the flat route,
  executable/vault hashes, saved setting, 106 unique BDD headings, balanced fences
  and 35 local links. BDD count does not mean 106 passing E2E scenarios.
- Remaining: native dirty-draft/pending-dialog/concurrent-SSH guards, failure feedback
  after this modal change, full a11y/focus-trap verification, live accounts and other
  Settings implementations. Existing clipboard storage/error probes remain valid;
  the new in-dialog error rendering was inspected in code. Complete Desktop design,
  route and feature parity is not yet achieved.

## Clipboard Never/restart/failure follow-up — 2026-12-06

| Files / field | Previous → current |
|---|---|
| Runtime evidence / clipboard-followup-result.json | Never/restart UI unverified → owned native keyboard selection, Never persistence, Lock/exit clearing and save-failure rollback observed |
| PLAN / docs index / FR-settings-clipboard-delay | Pending native gaps → evidence and limits updated; 105 BDD headings unchanged |

- No application code changed. Reused the exact prior tested executable and local
  disposable profile. The temporary Windows helper used window-targeted WM_CHAR,
  Up/Down/Enter messages and DPI awareness instead of global SendKeys/foreground
  attachment. Window DPI was 96. This interaction succeeded; it does not prove the
  exact cause of all earlier pointer/focus/window-position failures, and no GPUI or
  platform patch was made based on them.
- Owned PID 111656 on monitor 2 used Up×6/Enter in Clear clipboard to select Never.
  Both UI and persisted account JSON showed never. A generated 14-character fixture
  remained unchanged after a 12-second wait; Lock cleared the owned clipboard. Core
  Never-no-deadline coverage from the prior round remains the evidence beyond that
  finite runtime observation. The process closed normally with exit 0.
- Restarted the same executable/profile as PID 110604. After unlocking, Settings
  showed Never without another selection/save. Settings SHA256 matched before and
  after restart, proving the read did not rewrite them.
- Created an owned pending-file fixture, then selected 10 seconds. The UI displayed
  “Clipboard preference was not saved” with the existing-file cause and returned to
  Never. Both saved settings and pending fixture bytes stayed unchanged. Generator
  Copy after that failed save remained unchanged past 12 seconds, confirming the
  effective in-memory delay also stayed Never. Closing the process cleared the owned
  value; exit 0. The task's pending fixture was removed only after verifying its
  exact contents. The valid Never setting remains in the disposable profile.
- Vault bytes stayed identical to the pre-feature native fixture and both native
  executables match target/debug/harbor-vault.exe. Native logs contain no panic or
  fixture password. Evidence: clipboard-followup-{never-initial,never-retained,
  lock-cleared,never-settings}.json, settings before/after restart/failure/final
  hashes, clipboard-restart-{copy-initial,copy-retained,exit-cleared}.json and native
  logs. Inspected screenshots: clipboard-followup-never-saved / never-locked,
  clipboard-restart-never-loaded and clipboard-restart-save-failed.
- Strict Bun assertions checked those artifacts, unchanged vault, pending cleanup,
  exact executable hashes, 105 unique BDD headings, balanced fences and 35 local
  links. Existing 29 tests and Rust/Windows gates from the prior unchanged build
  were inspected rather than rerun. No permanent tests or helper sources added.
  Remaining: live account/cross-account UI, every field's native Copy, invalid-read
  fallback UI, other delay durations on a real clock and cross-platform runtime.
  The broader Desktop design/flow port is still incomplete.

## Desktop Clear clipboard preferences — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/clipboard.rs / lib.rs | No timed policy → exported typed seven delays, five-minute default, zeroizing owned value with monotonic deadline, bounded versioned account preferences with atomic pending write |
| src/account_state.rs / desktop.rs | Startup-only identity helper → share canonical validation; current opened account identity reused by startup remembering and clipboard preferences, locked access rejected |
| src/gpui_preview.rs / Copy and timer | Last-owned text only → one copy helper for SSH/structured/TOTP/Login/notes/Generator; each copy replaces deadline, 100 ms timer drops expired ownership and clears only exact text match; Lock/exit reuse ownership clearing |
| src/gpui_preview.rs / Settings | Session/SSH cards → Account preferences Clear clipboard select; immediate account-local save, selection rollback on failure, session open loads the account value or reports error and uses five minutes |
| src/gpui_preview.rs / URI label | Default → Default (Base domain), matching the personal Desktop fallback; Browser-only global setting UI was not added |
| docs / README / PORTING / PLAN | Clipboard timeout gap → source/FR/BR/NFR/design and AC-native-clipboard-delay; 105 unique BDD headings |

- Read Desktop settings-dialog.component.ts/html, autofill-settings.service.ts,
  autofill/constants, platform/services/system.service.ts and clipboard.main.ts.
  The source has seven choices and a five-minute default, per-user local storage,
  clears matching text and replaces the scheduled timeout. The global URI strategy
  settings UI is Browser-only, so the proposed Desktop global control was dropped
  before implementation; existing URI Default now shows its Base domain fallback.
- Disposable deterministic Rust probe passed all seven serialized keys/durations,
  exact expiry boundary, Never no deadline, value/nonvalue ownership comparisons,
  same-value replacement deadline and default behavior. Three portable identities
  (local, US and EU with the same fixture email) persisted isolated settings while
  startup preference bytes stayed unchanged. Missing settings did not create a file.
  Unknown delay/version, duplicate entries and oversized settings failed without
  replacing bytes; an existing pending file blocked writes and preserved both files.
  An initial probe compilation used a private source constructor; the disposable
  fixture was corrected to use the existing public SavedAccount fields.
- Native owned PID 106672 initially opened monitor 2 at (2572,12), 1416×939.
  Settings showed default 5 minutes and all seven choices. Selecting 10 seconds
  produced the matching account-local JSON and status. Generator Copy produced a
  nonempty 14-character fixture; after 11 seconds it was empty. Replacing the copied
  value with other-application-fixture preserved that value beyond expiry. Copying
  the same generated value again after seven seconds kept it present past the first
  deadline, then it expired after the replacement deadline. Only hashes/lengths were
  recorded in clipboard JSON; the test generated value was never a real credential.
- Minimum 1196×719 Settings/options were inspected on monitor 2. Later input attempts
  moved/minimized the owned window and the supposed Never selection actually left
  fiveMinutes in the settings file. Those attempts are not passing Never evidence.
  The first keyboard unlock attempt also failed; guarded global input was stopped,
  and window-targeted text input unlocked the fixture. No app-code workaround was
  added for the input harness. Never and full restart settings UI remain unverified;
  their model/storage behavior passed. Core and runtime evidence are separated.
- Native process closed with exit 0. Vault SHA256 was unchanged throughout Settings
  and clipboard activity. The native executable hash matches the final target binary.
  All GPUI value writes now pass the copy helper; the only direct writes are that
  helper and ownership clearing. egui remains without clipboard-delay controls.
- Final fmt, 29 existing tests, all-target/all-feature Clippy -D warnings, all-bin
  build, rustdoc and Windows named-pipe self diagnostic passed. Existing dependency
  deprecation/future-compatibility warnings remain. No permanent tests were added;
  disposable probe/helper/evidence sources were removed after verification.
- Evidence: checks/clipboard-delay-{core-result,result}.json, core/native logs,
  copy-initial/copy-expired/external-retained/repeat-retained/repeat-expired JSON,
  vault before/after hashes and final Rust/self-check logs; shots/clipboard-delay-
  settings.png and minimum-options.png. Strict Bun assertions checked source option
  order/durations/default, exact model results, runtime hashes, copy routing, 105
  unique BDD headings, balanced fences and 35 local links. BDD count is not E2E count.
- No live server account, clipboard history purge, OS screen-lock event, all-field
  native Copy matrix, settings-save failure UI or cross-platform runtime was tested.
  Account storage uses the existing canonical server/email portable identity rather
  than the source user UUID. Full Settings tabs/PIN/biometrics/session-timeout options
  and the broader Desktop port remain incomplete.

## Login URI match detection — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/gpui_preview.rs / UriInput | Read-only match label → per-row Show/Hide, focused Select, seven source-ordered choices and unknown keep-current option; state/subscription travels with row on Move |
| src/gpui_preview.rs / change_uri_match, finish_uri_match | No match changes → row-entity-bound accepted draft value, advanced warning with Continue/Cancel/help; Cancel/Escape resets select and focus, unchanged advanced value does not warn |
| src/gpui_preview.rs / Lock, navigation, Save, Generator | No match modal state → pending confirmation blocks navigation/Save/Generator/URI mutation; Lock closes and drops it with the editor; Continue rechecks current permission and row identity |
| docs / README / PORTING / PLAN | Read-only match gap → source mapping, advanced-warning business rule/design and AC-native-login-uri-match; 104 unique BDD headings |

- Read the local source uri-option.component.ts/html and its advanced dialog/specs
  under E:/bitwarden-clients/libs/vault/src/cipher-form/components/autofill-options,
  domain-service.ts and Desktop English messages. Strict Bun assertions checked
  source option order, strategy integers and exact advanced-warning text. Default
  remains null; native labels advanced choices inline instead of adding the source's
  disabled Advanced options separator. Account-default value display is not added.
- Owned native PID 115136 opened monitor 2 at (2572,12), 1416×939 and resized to
  1196×719. Show focused the select; the complete option menu fit both sizes.
  Starts with showed Warning; Cancel returned Default. Regular expression showed
  its matching warning; Escape returned Default. Continue accepted Starts with
  into the draft; selecting it again showed no warning. Cancelling Regular
  expression restored the accepted Starts with without another warning.
- Native keyboard Up×5/Enter selected Default from Starts with; Down×6/Enter
  selected Regular expression and opened Warning without accepting it. Ctrl+L
  while that warning was open locked the vault and removed the warning/editor.
  Process closed normally with exit 0. The help target was inspected in source;
  the external browser link was not opened during verification.
- Vault hashes matched before explicit Save, including after Continue. Minimum-size
  Save reported Vault saved; reopened editor showed Starts with. A disposable Rust
  vault::load comparison decrypted saved and baseline fixtures, changed only the
  expected first-row match to Some(2), then compared the entire serialized Contents.
  Three URLs, unknown Some(99), private fields and the other legacy item all matched.
  Pending Default/Regular-expression edits followed by Lock did not change saved bytes.
- Some repeated standard-size screen copies showed an overlapping desktop window;
  those captures were not used to assert outcomes. Resizing produced the inspected
  minimum-size captures for same-value/no-warning, restore, keyboard and Lock flows.
- Final cargo fmt --check, cargo test (29 existing tests), all-target/all-feature
  Clippy -D warnings, cargo build (all bins), rustdoc and main Windows/named-pipe
  self diagnostic passed. Native executable hash equals the final target binary.
  Existing dependency warnings remain. No permanent tests were added under CLAUDE.md;
  disposable probe/helper/evidence sources were removed after checks passed.
- Evidence: checks/uri-match-result.json, uri-match-persistence.json, before/
  before-save/after-save/final hashes, native logs, Rust gate/self-check logs and
  shots/uri-match-{options,starts-warning,cancelled,escaped,minimum-options,
  minimum-restored,minimum-same-no-warning,keyboard-default,keyboard-warning,
  reopened-select,pending-locked}.png. Bun assertions also checked balanced Markdown
  fences, 104 unique BDD headings and 35 local links; these counts are not E2E counts.
- This round did not test every strategy natively, change match and reorder in one
  native run, exercise a live HTTP account or complete screen-reader/a11y coverage.
  The prior full-row transport/metadata probes remain evidence for server encoding;
  the current native persistence proof is local. Global match defaults, browser
  autofill, desktop app pairing and the broader Desktop port remain incomplete.

## Login multiple URLs — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/vault.rs | Primary URL only → optional ordered LoginUri list with legacy primary mirror, authenticated v2 for typed-list saves, v1 read compatibility and 32 MiB encoded write cap |
| src/desktop.rs / src/egui_reference.rs | Primary-only search/update → search every URL, preserve extra rows on primary-only edits and clones |
| src/server.rs | Partial URI handling → decrypt all rows, preserve match/unknown metadata by source index, refresh encrypted SHA256/base64 checksums, reject stale revisions and upgrade old cached rows in memory |
| src/gpui_preview.rs | Single Website input → ordered bounded URL editor with Add/Remove/Move/focus, all-URL details and first non-desktop Generator context |
| docs / README / PORTING / PLAN | URI editing gap → source/architecture/FR/BR/design and AC-native-login-url-list; 103 unique BDD headings |

- Prepared encrypted server bodies and authenticated local cache probes passed:
  reorder/edit/delete/new rows, numeric unknown match preservation, metadata follows
  its original row, checksums, legacy primary compatibility, invalid origins,
  fresh-key cloning, hidden-password preservation and malformed-match rejection.
  Same-count server reorder with a newer revision rejects stale Save and Clone;
  a fresh snapshot preserves metadata. Old cache upgrade does not rewrite bytes.
  These checks did not send HTTP requests or use a live Bitwarden account.
- Local probes passed v1 read without rewrite, typed-list v2 roundtrip, legacy-only
  v1 writes, wrong-password rejection and authenticated downgrade rejection. A
  pre-feature executable rejected the v2 fixture without changing bytes. A 25 MiB
  secondary URI that exceeds the encoded 32 MiB cap failed with both memory and
  vault bytes rolled back and no pending file.
- Owned native full-flow PID 110136 opened monitor 2 at (2572,12), 1416×939;
  1196×719 minimum was inspected. Untouched legacy edit had no false dirty guard.
  Add focused/revealed the new row; Move up/down and Remove preserved row match
  metadata. Generator skipped desktopapp://, then reflected reordered draft URLs.
  Clipboard outputs matched first.example.test@mail.test and
  new.example.test@mail.test. Bytes stayed unchanged until explicit Save.
  Save/reopen decryption proved three ordered rows, preserved match values and
  unchanged private fields/other legacy item. Search SECOND.EXAMPLE found the
  secondary URL. Cancel/Discard and Lock passed without another save; process exit 0.
- New v2 reader PID 106640 unlocked the saved two-item fixture and locked again,
  exit 0. Its overwritten uris-v2-reopened screenshot shows Favorites and is not
  evidence of URL details. Final executable PID 81500 opened at the same monitor-2
  bounds and closed with exit 0; an overlapping desktop window prevented a reliable
  final visual unlock check, so that check was not claimed or repeated with typing.
  Final copied executable hash matches target/debug and vault bytes remain unchanged.
- Final fmt, 29 existing tests, all-target/all-feature Clippy with -D warnings,
  all-bin build, rustdoc and Windows named-pipe self diagnostic passed. Existing
  dependency deprecation/future-compatibility warnings remain. An initial build
  raced disposable-example cleanup; after cleanup a Clippy unnecessary_unwrap
  finding was fixed using if-let and the complete final gates passed.
- Evidence: checks/uris-result.json plus uris-{server,local,clone-local,revision,
  format,size}-result.json, uris-persistence.json, clipboard JSON, SHA256 files and
  final gate logs; shots/uris-* retain standard/minimum/native flow captures.
  Disposable probe/example/helper sources were removed; no permanent tests added
  under CLAUDE.md. Strict Bun assertions checked 103 unique BDD headings, balanced
  fences and 35 local document links. BDD heading count does not mean 103 E2E passes.
- Remaining: match-setting controls/advanced warnings, app pairing/browser autofill,
  complete keyboard/a11y coverage and live server integration. Organizations,
  collections/sharing, SSO, Send, import/export and the other Desktop gaps recorded
  below remain. This completes the multiple-URL slice, not the entire port.

## Website-name Catch-all — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/generator.rs | Random Catch-all only → typed WebsiteCatchall, source-style hostname/raw fallback and deterministic concatenation, stripping one domain-leading @ |
| src/gpui_preview.rs | No website context/type controls → Random/Website name radios, owned roving focus/key handlers, Login primary URL snapshot excluding desktopapp://, empty standalone/context guard and existing Use/Save lifecycle |
| assets/licenses/tldts.txt | No hostname-source attribution → retained upstream copyright/MIT license for the adapted extraction behavior |
| docs / README / PORTING / PLAN | Website context gap → source/FR/BR/design and 102 BDD headings; additional URI and remaining Generator/Desktop gaps retained |

- Source read: EmailRandomizer website-name uses Utils.getHostname(request.website)
  or the original request value, then EmailCalculator.concatenate; the calculator
  strips one leading @ from domain without trimming. Random mode keeps its distinct
  raw-domain double-@ quirk. CipherForm passes the first non-desktopapp URI. Native
  currently has one editable primary URI, which it snapshots per dialog and excludes
  desktopapp:// case-insensitively. No network or mailbox provisioning is introduced.
- Compared the compact Rust extraction/output against Bitwarden's pinned tldts
  7.6.0 bundle using the same Utils wrapper and concatenate behavior: 119 cases from
  source hostname specs plus selected edges, empty/domain-leading-@ variants. Unicode,
  subdomains, userinfo/ports/query/fragment, IP literals, percent decoding, structural
  validation and original-string fallback passed. Early checks found dot-only hosts,
  malformed bare ports and then bracketed IPv6 regression; all were corrected and
  the complete 119-case comparison passed with zero mismatches. Disposable panic-on-
  random RNG also passed WebsiteCatchall, with old generator modes smoke checked.
  Evidence: checks/website-generator-{cases,differential,source-result}.json/probe.log.
- Initial owned native PID 114436 showed correct mouse Random/Website results and
  minimum layout. Keyboard attempt from a mouse-only Radio retained footer focus and
  activated Cancel, rather than changing a radio. Inspection confirmed the installed
  Radio/RadioGroup have no keyboard handler. Final local wrappers use owned focus,
  one tab stop for the selected choice, visible border and Space/Enter/arrows/Home/
  End handling; internal radios do not add duplicate tab stops. The earlier keyboard
  clipboard artifact is the reproduced issue, not a passing result.
- Final owned PID 111380 opened monitor 2 at (2572,12), 1416×939; 1196×719 minimum
  passed. Down selected Website name with visible focus and produced exactly
  example.com@mail.test from https://example.com/login and @mail.test. Space,
  Tab/Shift+Tab and Enter kept the dialog open with selected-radio focus; scroll
  reached Domain name while Use/Cancel remained outside that scroll area. Copy/Use
  matched, and vault bytes were unchanged until explicit item Save.
- Save persisted the website username. Disposable Rust decryption/reopen checks
  verified every other Login field, the other Note and item count two stayed equal.
  Native saved details displayed the chosen username and original URL. Changing the
  draft URL and reopening generated vault.example.com@mail.test, excluding synthetic
  userinfo/port/path/query. Cancel retained the draft; a spaced/mixed-case desktopapp
  URI produced empty output/disabled Use and the missing-context helper. Invalid
  `not a url` reproduced source raw fallback, then Lock closed the dialog and cleared
  copied output without saving those draft URL changes.
- Same-process unlock reset Random/blank domain. Standalone Website name with a
  populated domain remained empty, proving no previous draft URL was reused; Left
  returned to Random and Copy matched the eight-character local-part format. Final
  Lock cleared clipboard, exit 0. Both owned native processes are closed. Final vault
  bytes equal after-Save bytes, so later context/Cancel/Lock checks made no writes.
  Screenshots: shots/website-generator-*.png; final-minimum-domain, keyboard-arrow/
  keyboard-space, refreshed-context, desktop-excluded and standalone-empty capture
  the final flows. Clipboard artifacts store properties/hashes, not copied plaintext;
  synthetic fixture values in screenshots are disposable.
- Final fmt, 29 existing tests, clippy all targets/features -D warnings, build/docs
  and primary Windows diagnostic/named pipe passed; logs use the website-generator
  prefix. Native-tested executable matches the final build byte-for-byte. Vendored
  deprecation/future-compat warnings remain. Strict Bun checks also verified source
  outputs, persistence/clipboard properties, vault boundaries, PNG dimensions, absence
  of panic/fixture secrets in logs, license, 102 unique BDD headings, balanced fences
  and 34 local doc links. Result: checks/website-generator-result.json. Disposable
  Rust/JS/PowerShell and downloaded reference source/bundle removed; no permanent tests.
- Limits: this does not certify every exotic malformed URI against all tldts paths,
  the full Angular runtime, screen-reader behavior or remote-account flows. Native
  uses Rust IPv6 validation and no PSL lookup/optimized tldts fast paths. Additional
  URI editing/first-non-desktop fallback, forwarded services, account defaults, durable
  settings/history, organization policy and complete Desktop parity remain goal work.

## Login draft Generator dialog — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/gpui_preview.rs / Editor | Manual Login values only → Generate username/password actions and scoped Username or Password/Passphrase modal reusing the current Generator |
| src/gpui_preview.rs / lifecycle | No generator result target → target/draft ID/existing snapshot, current permission guard, Use patches one masked input, Cancel/escape/focus/Lock cleanup and modal notification |
| src/gpui_preview.rs / action style | Use label did not follow primary contrast → use-generated explicitly recognized by the existing primary-label helper |
| docs / README / PORTING / PLAN | Generator editor gap → source/FR/BR/design and 101 BDD headings with remaining features explicit |

- Source: DesktopCredentialGenerationService.generateCredential returns empty for
  canceled/empty results. CredentialGeneratorDialogComponent returns selected value,
  scopes the form by password/username and disables empty Use. LoginDetailsSection
  patches only a nonempty generated username/password; source specs assert editable
  buttons and null-result preservation. Native adds explicit Cancel and retains
  regular item Save as a separate operation. Website-context/history remain pending.
- Permission checks occur on open, displayed Use and apply. Existing Login username
  needs edit; password additionally needs sensitive access. Clone retains can_clone.
  Apply checks the frozen draft ID and rejects an existing target removed from the
  loaded list; Lock closes the modal and discards the editor. Permission/stale-ID
  failure injection against a live server was not performed; these guards were
  inspected alongside the existing backend permission implementation.
- Owned fixture checks/draft-generator-ui-20261206 contains one Login and one Note.
  Native PID 102860 opened monitor 2 at (2572,12), 1416×939. Initial scripted unlock
  returned incorrect-password; re-entering the fixture password succeeded. No code
  change was made for that input attempt. Escape from Username left original input
  unchanged and returned focus; Use filled an EFF username and cleared owned Copy.
  Password Use inserted a masked 14-character value. Invalid numeric text cleared
  output/disabled Use and did not close the dialog when clicked. Switching to
  Passphrase and separator | worked at minimum 1196×719; Use patched that field.
- Vault bytes were identical before and after all those Cancel/Use operations up
  to explicit Save. Save persisted exactly the generated username/passphrase hashes.
  Disposable Rust load checks retained every other Login field, the other Note and
  count two. Evidence: draft-generator-{before,before-save,after-save}.sha256,
  persistence.json/log and clipboard property/hash JSON; no copied plaintext logged.
- A second native PID 108356 reopened the saved item and Copy matched the generated
  passphrase hash; minimum Username/empty email/Escape returned focus unchanged.
  Runtime review showed the Use text still black after a component-label attempt;
  final implementation uses the existing helper's explicit white primary label.
- Final native PID 109628 verified corrected white Use at minimum size, Clone Login
  password generation/Apply with masked destination, Copy then Ctrl+L while another
  generator dialog was open: modal/draft disappeared and clipboard was empty.
  Unlock returned the ordinary two-row table. New Login Username Use matched the
  generated Copy hash; switching to empty plus email disabled Use (click did not
  apply/close). Explicit Cancel retained the generated username and returned focus.
  Final Lock/close exited 0. All three owned processes exited 0 and are closed.
- Final vault bytes equal after-Save bytes, proving the later Edit/Clone/New/Lock
  checks made no further saves. Screenshots: shots/draft-generator-*.png; early
  username/password-dialog and final-minimum show the reproduced text-color issue,
  end-clone-dialog/end-new-dialog show the correction. Generated values are owned
  disposable fixture outputs. stdout/stderr contain no panic or fixture secrets.
- Final fmt, 29 existing tests, clippy --all-targets --all-features -D warnings,
  build/docs and main Windows diagnostic/named pipe passed; logs use the
  checks/draft-generator prefix. Vendored deprecation/future-compat warnings remain.
  Final native-tested executable matches target build. Bun strict artifact checks
  passed persistence/clipboard hashes, unchanged vault boundaries, PNG dimensions,
  101 unique BDD headings, balanced fences and 33 local doc links. Result:
  checks/draft-generator-result.json. Disposable Rust/PowerShell/JS removed; no
  permanent test added under CLAUDE.md.
- Limits: original Angular runtime comparison, full focus/screen-reader parity,
  remote account flows/permission expiry injection and encrypted-memory inspection
  were not performed. Website-context catch-all, account defaults/persistent settings,
  history, enterprise policy, forwarded services and full Desktop parity remain goal
  work. This certifies only the recorded native/local flows, not all BDD scenarios.

## Native Username Generator — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/generator.rs | Password/passphrase only → typed RandomWord/PlusAddress/Catchall, EFF word with optional capital/four digits, source eight-character random email parts and zeroizing output |
| Cargo.toml / Cargo.lock | Transitive regex only → direct existing regex dependency for source parser; no new package version |
| src/gpui_preview.rs | Two Generator modes → third Username mode, Type select, word checkboxes, Email/Domain inputs, automatic regeneration/Copy/empty guard and existing Lock/clipboard lifecycle |
| docs / README / PORTING / PLAN | Username gap → source/FR/BR/design and 100 BDD headings, scoped implementation and remaining work |

- Source read from E:/bitwarden-clients: credential-generator root/options template,
  username/subaddress/catchall settings, defaults/constraints, UsernameRandomizer,
  EmailRandomizer, EmailCalculator, SdkRandomizer, SUBADDRESS_PARSER and source email
  specs. Root options include Password/Passphrase/Username. Native includes the three
  working local username algorithms; no forwarder-service request or fake alias.
- Disposable current-source Rust probe passed 100 seeded EFF word cases across all
  capitalize/include-number combinations and production OS RNG smoke. Fixed crypto
  test RNG generated synthetic eight-a email results. Bun strict assertions compared
  23 normal/malformed/existing-tag/multi-@/Unicode/line-break inputs to the source
  JavaScript regex, plus seven catch-all inputs to source behavior. This evaluates
  the source parser expression/characterization, not the full Angular/SDK runtime.
  Evidence: checks/username-probe.json and username-source-result.json.
- Owned local fixture checks/username-ui-20261206 copied the previous disposable
  encrypted vault. Native PID 111368 opened on monitor 2 at (2572,12), 1416×939;
  minimum 1196×719 also passed. Random word Copy matched EFF with defaults off;
  both flags produced a capitalized EFF word and exactly four digits. Plus extended
  foo+tag@example.com with eight characters; Tab preserved the full Email field.
  Malformed foo passed through unchanged, as source does. Catch-all example.com
  produced eight characters; leading @ retained source's double-@ quirk. Domain
  Tab preserved the complete value. Empty Type transition cleared owned clipboard
  and disabled Copy; keyboard Down/Enter confirmed Type with visible focus.
- Ctrl+L cleared the copied email. Unlocking the same process reset Password defaults,
  Username Random word/flags and blank Email/Domain. A first scripted reset navigation
  ran before async unlock completed and opened an empty Card editor; it was closed
  without editing/saving, then the observed reset flow passed. Final Lock/close
  exited 0; stdout/stderr contained no panic or fixture password/private-note values.
  Vault bytes stayed identical to checks/username-before.sha256. Screenshots are
  shots/username-*.png; clipboard JSON stores properties, not copied plaintext.
- Final fmt, 29 existing tests, all-target/all-feature clippy -D warnings, build,
  rustdoc and primary Windows named-pipe diagnostic passed (checks/username-*.log).
  The native-tested executable matches the final target build byte-for-byte.
  Vendored deprecation/future-compat warnings remain. Strict evidence additionally
  checked 100 unique BDD headings, balanced fences and 32 local documentation links;
  result: checks/username-result.json. Disposable Rust/PowerShell/JS scripts removed;
  no permanent test added under CLAUDE.md.
- Limits: authenticated-account email/domain fallback, website-context catch-all,
  forwarded email services, durable settings/history, organization policy and editor
  integration remain goal work. Empty source null is represented by empty output;
  malformed plus input and double-@ output intentionally retain source quirks.
  These are generated strings, not validated/provisioned mailboxes. Original runtime,
  screen-reader and full Desktop/design parity remain unverified/incomplete.

## Native Password / Passphrase options — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/generator.rs / src/lib.rs | No configurable shared generator → typed password/passphrase APIs, bounded requests, source ASCII classes/minimums, OS CSPRNG draws/shuffle and zeroizing output |
| assets/wordlists/ | No passphrase list → 7,776 official EFF words in original order, dice numbers removed, attribution and CC BY 4.0 link |
| src/gpui_preview.rs | Four password length presets → Password/Passphrase mode, defaults/options, automatic generation, numeric commit normalization, invalid/Copy guard, wrapping output and session reset |
| docs / README / PORTING / PLAN | Password-only gap → source/FR/BR/design and 99 BDD headings; username/history/policy/settings persistence gaps retained |

- Source read: password-generator/password-settings/passphrase-settings templates,
  defaults/boundaries, PasswordPolicyConstraints, passphrase constraints, legacy
  PasswordRandomizer, SDK request conversion and SDK randomizer specs. Personal
  defaults are 14 characters with upper/lower/digits and minimum digit one, or six
  words with hyphen separator. Source classes include !@#$%^&*, optional ambiguous
  exclusions, required minimums expanding length and upper/lower fallback if all
  classes are off. One uniformly chosen passphrase word receives one appended digit.
- The [official EFF list](https://www.eff.org/files/2016/07/18/eff_large_wordlist.txt)
  was retrieved, stripped of dice numbers and compared to every source word in order.
  All 7,776 words/uniqueness matched; hyphenated words are retained. Attribution
  identifies EFF/Joseph Bonneau and links the [EFF copyright policy](https://www.eff.org/copyright)
  and CC BY 4.0. The data stays bundled; generation performs no network IO.
- Disposable deterministic StdRng/CryptoRng probe passed 270 password combinations
  over every nonempty class mask, both ambiguity sets, 5/14/128 lengths and 0/1/9
  minimums. It checked exact effective lengths, included/excluded classes and minimum
  counts. Twelve passphrase cases checked 3/6/20 words, capitalization, exactly one
  optional digit and dictionary membership. Empty/space/BMP separators and invalid
  bounds/empty alphabet/multi-character/control separators were exercised; OS RNG
  smoke passed. No generated private value was logged. Evidence:
  checks/generator-probe-result.json and generator-probe.log.
- Native PID 100680 opened on monitor 2 at (2572,12), outer 1416×939. Default Copy
  had length 14 with upper/lower/digits. Setting minimum numbers/special to nine
  selected special and expanded displayed/input length to 20; clipboard had exactly
  9 digits/9 specials/one upper/one lower. Avoid ambiguous excluded IOl01. Length 4
  while editing cleared output/clipboard and disabled Copy. A 128-character output
  wrapped at outer 1196×719 and copied all 128 characters. Six | separated words
  with Capitalize/Include number copied six dictionary matches, six initial capitals
  and one digit. Ctrl+L cleared the owned clipboard; the process exited 0.
- That first resize exposed narrow minimum-count input boxes; their local wrappers
  now explicitly use a stretching flex column. Numeric commits also apply source
  bounds and an all-off selection restores upper/lower. Final native PID 108136
  verified the corrected minimum layout, default 14, intermediate 4→Tab commit 5,
  visible keyboard focus, Copy length 5 and all-off→upper/lower-only fallback. Lock
  cleared clipboard; unlocking the same process restored Password mode, length 14,
  minimums 1/0 and default classes. Copy length 14 passed; final Lock and exit 0.
- The native clipboard helper saved only counts/properties, never plaintext. JSON
  artifacts generator-{default,minimums,long,passphrase,invalid,locked,final-default,
  final-low,final-fallback,final-locked,reset}-clipboard.json corroborate screenshots
  under shots/generator-*.png. Early minimum-long is the reproduced narrow-input
  issue; final-minimum and session-reset show the corrected layout. The generated
  strings visible in screenshots are owned disposable test outputs.
- The owned encrypted vault stayed byte-identical across all generator operations,
  confirming no vault item/history save. Final Bun strict checks also verified all
  source words, native property files, clipboard clearing, session defaults, log
  absence of panic/test password, 99 unique AC headings, balanced fences and 31 local
  links. Result: checks/generator-result.json. The final profile executable was
  refreshed from the build; native full flows preceded a final semantics-preserving
  clippy let-chain rewrite of the two minimum-field event branches.
- Final fmt, 29 existing tests, clippy all targets/features -D warnings, build/docs
  and primary Windows diagnostic/named pipe passed. Tests/docs preceded the final
  lint-only rewrite; fmt/clippy/build/diagnostic followed it. Logs use
  checks/generator-*.log. Vendored deprecation/future-compat warnings remain. Temporary
  Rust/JS/PowerShell probes were removed; no permanent test added under CLAUDE.md.
- Limits: username generation, encrypted/durable history, per-account settings
  persistence, organization generator policies, editor integration, original runtime
  screenshot/colorized-password and full accessibility parity remain goal work.
  Native settings currently reset on Lock; source durable settings do not. Numeric
  malformed intermediate text shows a native error until corrected; valid numeric
  commits normalize. Native separator uses one Unicode scalar (source UTF-16 unit)
  and rejects control characters. Entropy-service failure and OS clipboard races
  were not injected. This does not certify the complete Generator/Desktop port.

## Selected personal Add to folder — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/server.rs | Single item folder assignments → unique max-500 selected move preflight/fresh proof, explicit Existing/Unfiled target, one PUT /ciphers/move and all-target sync/cache verification |
| src/desktop.rs | Single folder save only → retained paths plus transactional move_items with rollback and preserved full item/catalog state |
| src/gpui_preview.rs | Batch lifecycle/archive only → Add to folder, proof before searchable ID-based selector, duplicate ID suffixes, No folder/Save and existing guarded focus/cancel/error lifecycle |
| docs / README / PORTING / PLAN | Folder batch gap → source/FR/BR/design and 98 BDD headings; actual HTTPS/org/full-runtime limits retained |

- Source: VaultBatchBarService.bulkMoveToFolder reprompts before opening the folder
  dialog. BulkMoveDialogComponent uses selected cipher IDs, folder selector, count,
  Save/Cancel and moveManyWithServer. CipherSdkService passes optional folder ID.
  The generated [Bitwarden API](https://docs.rs/crate/bitwarden-api-api/4.0.0) lists
  PUT /ciphers/move. Source personal availability excludes Trash/collections, not
  archived items or edit/private-field permission. Native remains personal-only,
  explicitly defaults to No folder and rejects Keep/stale destination IDs.
- Disposable current-source local probe passed empty/duplicate/missing/Trash/501
  target and Keep/stale destination rejection before writes. Pending-directory save
  failure preserved exact encrypted bytes/memory. Moving three targets including
  an archived item to Family, No folder and back to Work retained all other fields
  and folder catalog; reopen equaled the initial snapshot. Separate 501-row fixture
  moved exactly 500 to Cap folder, rejected 501 and returned those 500 to No folder.
- Synthetic protected server probe had edit/viewPassword/delete/restore=false and
  premium=false, including an archived target. A prior drawer proof did not bypass
  a wrong batch password. Unknown reprompt/partial/org/Trash/missing/duplicate/501,
  Keep and stale/malformed folder IDs failed without IO. Loopback sent only selected
  one/two IDs: PUT move to b, GET sync, PUT move to null, GET sync. Both a/b have the
  same display name; membership remained b by ID. Full raw ciphertext/unknown fields
  and archived state were retained; other/trashed ciphers stayed identical. Cache
  reopen preserved No folder and no verification grant.
- Separate loopback cases returned HTTP 500 after one PUT, then accepted a PUT but
  returned unchanged membership in sync. Both returned errors with no automatic
  replay/per-item fallback; total observed sequence was PUT,GET,PUT,GET,PUT,PUT,GET.
  Evidence: checks/move-batch-probe-result.json and move-batch-probe.log.
- Initial native PID 85744 reproduced a layout problem: the installed Select root
  uses size_full and consumed dialog space, squeezing the generic names list. The
  final move body follows source's count-only presentation and bounds the selector
  to 32px. That initial run only opened/searched/cancelled; exact vault bytes matched
  before/after. Its early dialog screenshot is not the final layout evidence.
- Final native PID 112920 opened at (2572,12), outer 1416×939 on monitor 2. Selected
  Alpha/Gamma, searched Alpha and kept count 2. Search in the folder selector narrowed
  to Family. At minimum 1196×719, the full count/description/selector/Cancel/Save fit.
  Save moved both to Family and cleared selection; the search-hidden Gamma was
  verified in the full list. Selecting both again and Enter with default No folder
  cleared both memberships. Lock hid the session; process exited 0. PID 112100 then
  reopened the same file and visually confirmed both folder cells show em dashes.
- Cached native PID 107816 had explicit edit/private permission false; Add to folder
  remained available. Enter verified a fresh password before showing the selector.
  The options displayed Shared (a) and Shared (b); selecting b then Escape cancelled
  without a mutation. Reopening required a blank fresh password, and Ctrl+L closed
  the modal/session. It exited 0. Native cached encrypted bytes exactly match the
  original fixture; no remote mutation/proof was persisted. All native logs have no
  panic or fixture private values. No actual account or live HTTPS was used.
- Independent native-file reopen proved after-family and final No folder differ
  from baseline only in the selected Alpha/Gamma folder strings; all other fields,
  archived Beta, trashed Deleted and catalog are identical. Native cache reopen has
  four initial ciphers, folder a and PasswordRequired. Evidence:
  checks/move-batch-native-result.json. Passing images include move-batch-{final-dialog,
  final-options,option-search,minimum,both-family,unfiled-result,reopened-unfiled,
  cache-folder-step,cache-duplicate-options,cache-folder-b,cache-cancelled,
  cache-fresh-proof,cache-locked}.png under shots/.
- Final fmt, 29 existing tests, clippy all targets/features -D warnings, build/docs
  and primary Windows diagnostic/named pipe passed; checks/move-batch-*.log.
  Vendored deprecation/future-compat warnings remain. Strict disposable Bun assertions
  checked protocol/native results, current executable/cache hashes, Cancel bytes,
  98 unique AC headings, balanced fences and 30 local links. Result:
  checks/move-batch-result.json. Temporary Rust/JS/PowerShell sources were removed;
  compiled probes, encrypted fixtures and screenshots remain. No permanent test added.
- Limits: actual HTTPS server, organization/collection folder assignment, source
  runtime/pixel comparison and full table keyboard/screen-reader parity are still
  unverified. No source collation certification or concurrent remote folder deletion
  race was run. A failed remote result is not a rollback claim; sync before retrying.
  This completes this personal bulk command, not the complete Desktop goal.

## Selected personal Trash / Restore / permanent Delete — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/server.rs / lifecycle | Single lifecycle and whole-Trash delete only → typed BatchLifecycle, unique max-500 personal/full/policy/state/permission preflight, fresh password, one bulk request and all-target sync verification |
| src/server.rs / permissions | Item access and raw delete/restore checks together → same single-item gate plus shared raw permission predicate usable before a fresh batch proof |
| src/desktop.rs | Single actions → retained paths plus transactional batch Trash/Restore/selected Delete, with rollback; common batch_requires_password name replaces archive-specific method name and callers |
| src/gpui_preview.rs | Archive-only batch modal → typed shared modal/action footer, named Trash/Delete confirmation, optional-proof/direct Restore, zeroizing proof, success clear/error retain and shared agent refresh |
| src/gpui_preview.rs / keyboard | Password replacement blurred the dialog → retained body focus, scoped Enter/Escape handlers and busy guards; framework automatic keyboard dismissal disabled for this modal |
| docs / README / PORTING / PLAN | Lifecycle bulk gap → source/FR/BR/design and 97 BDD headings, with remaining org/live/runtime limits |

- Source read: VaultBatchBarService.bulkRestore checks restore permissions and fresh
  reprompt before direct restore; bulkDelete reprompts and opens its selected-ID
  dialog with permanent=true in Trash. BulkDeleteService preserves selected scope,
  and source HTML/locales distinguish soft/permanent danger confirmation. Generated
  [Bitwarden API 4.0.0](https://docs.rs/crate/bitwarden-api-api/4.0.0) confirms bulk
  lifecycle routes. Native soft-delete wording is Move to Trash, and its named/count
  confirmation is shared with Archive. No organization/admin routing is implemented.
- Disposable local Rust probe passed empty/duplicate/missing/mixed-lifecycle/over-cap
  rejection, injected pending-directory save failure with exact file/memory rollback,
  Trash→Restore full-content equality/reopen, and selected permanent deletion leaving
  the original unselected Trash alone. Separate 501-row owned fixture rejected 501,
  trashed/restored exactly 500, and restored all original data. SSH fixture disappeared
  from backend agent contents while trashed and returned on restore.
- Synthetic protected server probe had explicit delete/restore permissions true with
  edit/viewPassword false. Prior drawer verification did not accept a wrong fresh
  password. Unknown reprompt, partial/org/denied/missing/duplicate/mixed/over-cap inputs
  rejected before IO, with no retained verification. Loopback exercised exactly PUT
  /ciphers/delete {ids:[one,two]}, GET sync, PUT /ciphers/restore, GET sync, DELETE
  /ciphers and GET sync. Private raw ciphertext/unknown metadata and the archived flag
  survived Trash/Restore; selected deletion left the third trashed cipher. Reopening
  the encrypted cache confirmed the remaining target. HTTP 500 produced one request
  and error; unchanged/incomplete sync produced PUT+GET and error without replay.
  Evidence: checks/lifecycle-batch-{probe,extra}-result.json and corresponding logs.
- Owned native PID 113060 opened at physical (2572,12), outer 1416×939 on monitor 2.
  Selecting Alpha/Gamma then searching Alpha retained 2 selected and both names in
  confirmation. Escape before mutation preserved identical encrypted bytes. Minimum
  1196×719 kept the confirmation/actions reachable. Confirm Trash grew Trash 1→3;
  selecting only those two and Restore ran directly, restored active 0→2 and left
  original Trash/archived Beta intact. Gamma-only Trash→permanent Delete confirmed
  only Gamma; Cancel retained it, confirmed deletion left Unselected Trash. Lock
  cleared the session; process exited 0. All mutations used newly created test data.
- Cached native PID 105120 verified blank password step, wrong-password error with
  replacement input, and correct password→named Trash confirmation. Its initial
  Escape did not dismiss after verification; shots ending password-cleared from this
  first run are a reproduced failure, not proof of Cancel. Root cause: blur and input
  entity replacement left no focused dialog dispatch context. Installed Dialog also
  unconditionally dismisses keyboard Cancel, so the shared batch body now owns its
  scoped focus/actions and guards busy Cancel/Confirm itself.
- Final PID 113420 reproduced the same protected path on the current executable:
  Enter verified once, Escape dismissed confirmation, reopening required a fresh
  blank password, and Ctrl+L closed the modal/session. Process exited 0. Passing
  regression shots: shots/lifecycle-batch-focus-{confirm,escaped,fresh-password,
  locked}.png. Busy dismissal is guarded in code; no slow live-server race was run.
  No native remote mutation was confirmed. Native cached encrypted bytes remained
  identical to the source fixture and no proof was serialized. All native logs have
  no panic or private fixture values.
- Independent native-file reopen verified after-restore equals all initial fields,
  Cancel retains trashed Gamma, and final three items exactly equal the initial set
  minus Gamma, including original Trash and archived Beta. Evidence:
  checks/lifecycle-batch-native-result.json. Final strict Bun assertions checked those
  results, cache/executable hashes, cancel bytes, 29 existing tests, 97 unique BDD
  headings, balanced fences and 29 local links. Result: lifecycle-batch-result.json.
- Final fmt, 29 existing tests, clippy all targets/features with -D warnings, build,
  docs and primary Windows diagnostic/named pipe passed; checks/lifecycle-batch-*.log.
  Vendored deprecation/future-compat warnings remain. Disposable examples/scripts
  were removed; no permanent tests were added under root CLAUDE.md. Fixtures,
  compiled probes and screenshots remain. The initial disposable harness compile
  needed crate-local folder inclusion and secret-safe equality; final probe passed.
- Limits: source runtime/pixel comparison, actual HTTPS account, organization and
  collection deletion/restore, server concurrency/lease behavior, full keyboard/a11y,
  bulk move-to-folder and the rest of Desktop parity remain goal work. Only local
  persistence has rollback; a server request already accepted cannot be undone by
  cancelling/locking. Single-item and Empty trash retain their distinct scopes.

## Virtual item viewport — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/gpui_preview.rs / table | Eager controls for every filtered item → uniform_list with filtered model indices and a retained route-reset scroll handle |
| src/gpui_preview.rs / row | Content/padding height → fixed source 56px, full-width row, clipped Name/full tooltip, truncated Type/folder and centered 32px checkbox target |
| docs / README / PORTING / PLAN | Unverified virtualization gap → measured bounded native viewport; 96 BDD headings remain acceptance specifications |

- Source: libs/vault/src/components/vault-table-sizing.ts fixes rows at 56px;
  libs/components/src/table/v2/table-v2.component.ts supplies virtual viewport mode.
  Installed GPUI uniform_list measures a row and requests only a viewport range.
  Empty/no-results states bypass the list; counts, eligibility and selection still
  use all filtered model rows. No storage/network contract or dependency changed.
- Disposable range-only instrumentation (no names/IDs/private fields) recorded a
  maximum requested range of 11 rows in the owned 501-note fixture. Scrolling
  reached range ending at 501, with the final row above count and batch footers.
  Instrumentation also recorded one-row filtered ranges. This counts constructed
  controls per callback, including framework measurement; it is not a paint/frame
  benchmark. The first probe exposed intrinsic row width; explicit w_full fixed it.
- Native PID 113764 opened on monitor 2 at (2572,12), outer 1416×939. Header selected
  500; scrolling to the end kept the last row disabled. Searching Cap 500 from the
  bottom clamped the viewport to one result while retaining 500 hidden selections.
  Clicking the disabled row did not add it. Header clear removed the hidden set;
  the last row then selected normally and opened the Cap 500 drawer. An unsaved
  edit blocked row navigation; Cancel/Discard restored the original drawer.
  Minimum 1196×719 kept the row, footer and named one-item Archive confirmation
  reachable; Escape and Ctrl+L cancelled/locked. No mutation was confirmed.
- Uninstrumented PID 108672 verified visible keyboard focus, Tab×9 from Search and
  Space selecting the first row, final-row scrolling, no-results versus empty
  category, route reset to Cap 000 with selection cleared, and Lock. The checkbox
  target then received a final centering-only adjustment; final PID 105200 visually
  verified alignment/56px columns on the identical current executable. All three
  processes exited 0. Native stdout/stderr contain no panic or fixture secrets.
- Baseline PID 112704 used the old eager executable. Its synchronous WM_CHAR probe
  took about 2436ms and displayed p 500 rather than the intended Cap 500; the later
  virtual probe took about 224ms and displayed the full query. These are single,
  uncontrolled input-delivery samples with different selection states, so they
  establish no general speedup or latency parity. Raw timing JSON is retained.
- Independent disposable Bun strict assertions passed: original and copied encrypted
  fixture bytes remained identical, final profile executable matches target/debug,
  no row instrumentation remains in source/final logs, max range 11 and last index
  500, 29 existing tests, 96 unique AC headings, balanced fences and 28 local links.
  Results: checks/virtual-table-result.json. Diagnostic and fmt/test/clippy/build/doc
  logs use checks/virtual-table-*.log. Existing vendored deprecation/future-compat
  warnings remain; application clippy with -D warnings passed. Tests ran before the
  final checkbox alignment adjustment; fmt/clippy/build and native smoke followed it.
- Screenshots: shots/virtual-table-{501,selected-500,last-row,search,cap-blocked,
  clear-hidden,select-last,last-drawer,dirty-guard,discarded,minimum,batch-confirm,
  batch-cancelled,locked,final-checkbox-focus,final-keyboard-select,final-last,
  final-no-results,final-empty-route,final-route-top,final-locked,smoke-aligned}.png.
  Disposable source/scripts were removed; encrypted fixtures, binaries and evidence
  are retained. No permanent test was added, following root CLAUDE.md.
- Limits: no original-runtime pixel benchmark, live server, native screen-reader,
  full table roving/range keyboard, large folder-card/table combined viewport or
  locale collation certification. Filtering/eligibility still inspect the full model;
  bounded row controls do not prove constant-time filtering. Other bulk commands,
  organization routes and the full Desktop port remain incomplete.

## Vault selection and personal batch Archive/Unarchive — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/server.rs / batch archive | Single-item only → max 500 unique IDs, policy/state/entitlement preflight, fresh batch password, temporary grants always cleared, one PUT ids and all-target sync/cache check |
| src/desktop.rs | Single archive APIs → retained single paths plus batch eligibility/verification and one atomic local save with rollback |
| src/gpui_preview.rs / table | No item selection → independent ID checkboxes, visible All/Some/cap-clear, count/Clear/action footer and scope/Lock/snapshot reconciliation |
| src/gpui_preview.rs / dialog | Single archive confirmation only → protected batch verification then Archive confirmation; protected Unarchive verification/direct action; zeroizing transient secret and replaced input entities |
| docs / README / PORTING / PLAN | Personal archive-bulk gap → implemented path and 95 BDD headings; other bulk/org/large-table gaps retained |

- Source read: VaultItemsTable MAX_SELECTION_COUNT=500, restricted canSelect,
  sorted-row ID reconciliation; TableSelectionModel scoped toggleAll/max behavior;
  VaultBatchBarService canArchive/canUnarchive, fresh reprompt, bulkArchive confirm
  and bulkUnarchive without extra confirm; batch bar action ordering. Native body
  switches phase in one modal rather than opening a separate second source dialog.
- Disposable current-source Rust probe passed local empty/duplicate/stale/mixed/
  Trash target rejection, owned pending-file rollback with identical memory/file,
  two-target archive/reopen/unarchive and SSH key-list exclusion/restoration. Final
  local contents matched the original snapshot. Separate cap probe successfully
  archived/unarchived exactly 500 unique items atomically and rejected 501.
- Synthetic protected server batch with edit/viewPassword/delete permissions false
  remained archive-eligible as the existing personal archive gate allows. A prior
  drawer grant did not bypass wrong fresh password; validate-only and every failed
  preflight cleared temporary grants. Empty/duplicate/over-cap/missing/unknown
  reprompt/partial/organization/Trash/premium preflights rejected before IO; mixed
  lifecycle rejection was exercised on the local backend.
- Loopback exercised exactly PUT /ciphers/archive {ids:[one,two]}, GET sync, then
  PUT /ciphers/unarchive with the same IDs and GET sync. Sync dropped premium after
  archive; Unarchive still worked. Cache reopen kept archived flags, subsequent
  unarchive retained full raw metadata/ciphertext, and no drawer grant persisted.
  HTTP 500 produced one PUT/no replay; an incomplete sync produced PUT+GET and an
  error rather than success. Logs/results: checks/archive-batch-{probe,extra}.log
  and checks/archive-batch-{probe-result,extra-result}.json.
- Owned native PID 115396 opened at physical (2572,12) on monitor 2, outer 1416×939;
  minimum outer 1196×719 fit footer and confirmation. Selected Alpha/Beta, searched
  Alpha, retained 2 selected and both names in confirmation. Escape preserved exact
  encrypted bytes. Confirm Archive moved both out of active views; Archive count
  grew 2→4. Selecting them there and Unarchive ran directly, restored active 2→4,
  left the original two archives alone and cleared selection. Tab×9 from Search
  focused the first checkbox; Space selected it. Header select/clear and Lock worked.
  An earlier Tab×4 reached New note; that unused clean draft was cancelled, not saved.
- Native saved-cache fixture selected only the two eligible protected rows; unknown
  reprompt/partial rows stayed disabled. Wrong password showed error with empty
  replacement input and no confirmation. Correct password advanced to named Archive
  confirmation; Cancel and reopening required a fresh blank password again. Ctrl+L
  closed the modal and session. No native remote mutation was performed. The final
  build removed a redundant verification-success status message; cap run used that
  final executable, otherwise the tested phase flow is unchanged.
- Final native PID 71100 used a 501-note owned profile. Header selected exactly 500.
  Search-hidden selections remained; the 501st checkbox was disabled and clicking
  did not add it. At the cap, header toggle cleared the hidden 500; last row then
  selected normally. Native cap vault bytes remained identical. Foreground and OS
  modifier checks were normal, but SendKeys captures initially showed stale search
  text; explicit WM_CHAR to this owned window settled/verified the query. This is
  not evidence of normal large-table input latency or virtualization parity.
- Both native processes exited 0; logs contain no panic or fixture private values.
  Passing shots: shots/archive-batch-{hidden-selection,confirm,cancelled,
  minimum-confirm,saved,archive-list,unarchive-two,unarchived,active-restored,
  checkbox-focus,keyboard-selected,all-selected,all-cleared,restricted-selection,
  password-step,wrong-password,after-reprompt,password-cleared,cancel-lock,cap-500,
  cap-501-disabled,cap-blocked-click,cap-clear,cap-reselect}.png. Earlier cap search
  captures were inconclusive; archive-batch-keyboard was the unintended New-note step.
- Final fmt, 29 existing tests, clippy all targets/features with -D warnings, build,
  docs and primary Windows diagnostic/named-pipe passed. Evidence:
  checks/archive-batch-{fmt,tests,clippy,build,doc,self-check}.log. Existing vendor
  deprecation/future-compat warnings remain; no permanent tests per CLAUDE.md.
- Independent Bun strict check decrypted primary/baseline local vaults and compared
  complete contents, including SSH private key; verified seven unchanged items,
  lifecycle/folders, Cancel hash, 501 unchanged cap items/hash and four untouched
  authenticated cached server items with no serialized proof. Also checked HTTP/
  failure evidence, final cap binary identity, logs, gates, 95 unique BDD headings/
  fences and local documentation links. Result: checks/archive-batch-result.json.
  Removed disposable source/generation/native/check scripts; retained owned profiles,
  binaries, logs and screenshots. Selected project directory is not a Git checkout.

Limits: no live-account HTTPS interoperability or native protected Unarchive write.
Bulk move/trash/restore/selected-delete, org actions, source locale ordering, range/
roving keyboard, table virtualization/input latency and platform accessibility parity
remain goal work. Header All/Some uses a native button rather than source checkbox
semantics. BDD counts are specifications, not that many passed end-to-end tests.
Whole-project goal remains active and incomplete.

## Responsive folder cards and draft exit regression — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/folders.rs / card_columns | Absent → source 240px track/12px gap fit, 1–3 columns, zero-width fallback 3 |
| src/gpui_preview.rs / child cards | Fixed 230px cards/210px scroll region → equal measured grid tracks, three-row cutoff and same-grid Show all/less |
| src/gpui_preview.rs / card content | Plain name/count block → folder icon tile, own name, optional nested count, aligned trailing item count/chevron, clipped name/full-path tooltip |
| src/gpui_preview.rs / focus and scrolling | Ordinary buttons/fixed inner scroll → persistent focus handles for unchanged child set, first-revealed focus/autoscroll request, trigger focus on collapse, page scroll/minimum table height |
| src/gpui_preview.rs / new draft exit | Editor closes with phantom selected draft ID/error → selection reconciliation and obsolete error clearing on clean Cancel/confirmed Discard; existing matching selection retained |
| src/design.rs / NativeAssets | Check/down-chevron only → two additional local SVG assets for installed Folder/ChevronRight icons |
| docs / README / PORTING / PLAN | Responsive-card gap → personal support and 93 BDD headings; source/platform parity limits retained |

- Read original CardGridComponent columns/cutoff/expansion/focus/child-ID reset,
  HTML tracks and overflow layout, source card resolver and component specs. Default
  production expansion is false; no unused initiallyExpanded configuration added.
- Disposable Bun executed the actual original columns computed body against the
  current Rust helper: 1,668 widths, including zero, 1–1601 and fractional cases on
  both sides of 492/744px boundaries. All columns and three-row cutoffs matched.
  Evidence: checks/card-grid-{input,output,differential-result}.json and
  checks/card-grid-differential.log. This compares source logic, not Angular runtime.
- Native fixture: 13 Projects children, 11 Other children, a nested grandchild and
  six notes (four active, one Archive, one Trash). Standard outer 1416×939 showed
  three columns/nine cards; opening a drawer measured two columns/six. Minimum
  outer 1196×719 with drawer measured one column/three. Section count remained 13;
  Folder 00 counted two active subtree items and one nested folder.
- Show all appended all 13 to one grid and focused indices 9, 6 and 3 at 3/2/1
  columns. Enter opened Folder 09/06/03 respectively. Show less restored trigger
  focus; Enter re-expanded. Section collapse focused its header and Enter reopened
  without losing an editor draft. Expansion survived resize, and child/parent route
  changes returned to collapsed. Native cards/toggles use focus wrappers with inner
  Button Tab stops disabled, so hidden cards leave the dispatch/Tab tree.
- Full minimum-width page scrolling reached final long-name card, Show less and
  the item table. Collapsing from the bottom clamped the scroll and left the trigger
  visible/focused; Enter expanded again. Long names stayed inside their track, with
  item counts/chevrons aligned and full-path tooltip available. Existing dirty guard
  blocked card navigation while retaining a typed draft.
- Native checks found two implementation errors and one existing regression:
  installed Button has an intrinsic label container, so flexible content alone
  overflowed tracks; content now gets the measured track's definite width. Clipped
  overflow initially collapsed auto grid row heights; explicit 88px height fixed it.
  New Cancel/Discard left an invalid draft selection and empty drawer; reconciliation
  now closes it and clears obsolete errors. Clean/dirty new exits and existing Edit
  Cancel were rechecked; existing item details remained selected. Earlier
  card-grid-expanded/final-expanded images record the rejected layouts, not passes.
- Corrected-layout owned PID 100188, final draft-regression PID 112892; earlier PIDs
  82372/87388 also closed cleanly. All four exited 0, no panic/fixture-secret log
  output. Every native window started at physical (2572,12) on monitor 2. Final
  copied executable hashes identically to target/debug/harbor-vault.exe.
- Passing screenshots: shots/card-grid-{verified-collapsed,verified-expanded,
  focus-enter,return-parent,show-less-focus,keyboard-expand,two-columns,one-column,
  one-expanded,resize-expanded,one-focus-enter,two-expanded,two-focus-enter,
  route-recollapsed,draft-guard,section-collapsed,section-keyboard,
  clean-cancel-fixed,discard-fixed,existing-cancel-retained,scroll-down,bottom-scroll,
  collapse-bottom,expand-bottom-keyboard,locked}.png. Initial unfixed
  draft-discarded screenshot is the phantom-drawer reproduction.
- Final fmt, 29 existing tests, clippy all targets/features with -D warnings, build,
  docs and Windows diagnostic/named-pipe passed. Logs:
  checks/card-grid-{fmt,tests,clippy,build,doc,self-check}.log. Existing vendor
  deprecation/future-compat warnings remain. No permanent tests added per CLAUDE.md.
- Independent Bun strict verification matched before/after encrypted SHA256,
  decrypted the final envelope with node:crypto, checked six unique unchanged items,
  27 folders, private notes/lifecycles, source-case/gate evidence, native logs, final
  binary identity, 93 unique BDD headings/fences and documentation links. Result:
  checks/card-grid-result.json. Temporary probe/edit/comparison/native/check scripts
  removed; owned binaries/encrypted profiles/screenshots/logs retained.

Limits: personal folder source only; no org/shared grid, source runtime/pixel parity,
browser modified-click/new-tab behavior or native link/expanded-state accessibility
mapping. Same-set live sync/focused-card preservation was not exercised against a
real server. Read-only native flow did not change vault bytes; no account/network
behavior changed. Whole-project goal remains active and incomplete.

## Folder management bulk selection and parent search — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/gpui_preview.rs / parent select | Vec with cosmetic search → installed SearchableVec; label focuses select |
| src/gpui_preview.rs / management | No row selection → checkboxes, visible All/Some toggle, selected-count footer, Clear selection and named single/plural confirmation |
| src/gpui_preview.rs / selection state | Absent → ID selection independent of item chip, retained through search, reconciled to current root IDs, reset on route/Lock |
| src/desktop.rs / delete_folder(s) | Single unfile/save → single wrapper and batch preflight, one transactional local save over exact selected memberships |
| src/server.rs / delete_folder(s) | Single DELETE → retained bodyless single endpoint or one DELETE /folders {ids}, one sync/cache and all-folder/cipher unfiling verification |
| docs / README / PORTING / PLAN | Bulk gap → personal folder batch support, parent search fix and 92 BDD headings; other parity gaps retained |

- Source read: MyFolders selection/confirmation/reconciliation and its specs,
  TableSelectionModel scoped toggleAll/select/deselect, FolderBulkDeleteRequest and
  FolderApiService.deleteMany. A selected parent does not select descendants. Search
  does not clear selected rows; header toggle covers the current filtered rows.
- Disposable current-module/server-copy Rust probe passed: empty/duplicate/stale ID
  or changed name rejects before a write; local batch unfiles exact memberships in
  one save, preserves all seven items and lifecycles, keeps unselected nested paths
  and reopens correctly. Owned pending-file blocker caused a save failure with
  unchanged memory/catalog/file, then removal of that own blocker allowed success.
  Legacy single delete also passed. No permanent tests added (CLAUDE.md instruction).
- Synthetic loopback with duplicate Work names and restricted/reprompt ciphers
  verified exactly DELETE /folders {ids:[a,b]} followed by GET sync. No cipher write
  or delete was sent. Sync retained all raw fields/notes/lifecycles, unfiled selected
  IDs only, kept nested folder and persisted cache membership. Missing preflight
  targets caused no listener connection. A sync that omitted folders but left cipher
  folderIds failed; HTTP 500 failed without automatic sync/replay. Selected reprompt
  grant was cleared. Logs/result: checks/folder-bulk-probe.log and
  checks/folder-bulk-probe-result.json. Separate single-endpoint probe checked
  bodyless DELETE /folders/kid, one sync and four retained items; folder-bulk-single.log.
- Native owned PID 88740 started on monitor 2 at physical (2572,12), outer 1416×939.
  Parent search Kids filtered to Family/Kids; Enter + Save created empty
  Family/Kids/Newchild. Selected Family and Work, searched Family, retained 2 selected
  and confirmed both names. Cancel left identical encrypted bytes (before-delete
  and after-cancel SHA256 evidence). Clear visible removed only Family, retaining
  hidden Work; selecting visible again restored two selections.
- Resized to minimum outer 1196×719: footer and confirmation fit. Confirmed bulk
  delete removed Family/Work only; Family/Kids and Family/Kids/Newchild remained,
  and child route still showed Kids note/Newchild card. All seven items survived
  with active/Archive/Trash states and notes retained. Selection reconciled away
  deleted roots. Tab×3 from Search focused the first checkbox and Space selected it;
  one selected row opened named single confirmation. Cancel/Clear worked. Route
  navigation and Ctrl+L cleared selection; local unlock retained deletion and no
  selected rows. Owned window closed, process exited 0; logs have no panic/secrets.
- Screenshots: shots/folder-bulk-{management,parent-search,two-selected,
  hidden-selection,confirm,cancelled,clear-visible,minimum,minimum-confirm,remaining,
  keyboard-focus,keyboard-selected,single-confirm,cleared,child-retained,route-reset,
  select-all,locked,unlock-selection-reset,unfiled-items}.png.
- Final fmt, 29 existing tests, clippy all targets/features with -D warnings, build,
  docs and primary Windows diagnostic/named-pipe passed. Logs:
  checks/folder-bulk-{fmt,tests,clippy,build,doc,self-check}.log. Existing vendor
  deprecation/future-compat warnings remain.
- Disposable Bun strict check independently decrypted final local envelope, verified
  seven unique items, exact unfiling/retained secrets/lifecycles, four catalog paths,
  Cancel bytes, HTTP/rollback evidence, logs, gates, 92 unique BDD headings/fences
  and documentation links. checks/folder-bulk-result.json records the result.
  Temporary source/generation/native/check scripts removed; owned encrypted profiles,
  binaries, logs and screenshots retained. Working directory remains the selected
  project; it is not a Git checkout, and no commit/push was performed.

Limits: no native real-account bulk mutation/HTTPS interoperability. Header All/Some
uses a focusable native Button, not source indeterminate checkbox semantics; row
checkboxes support Tab/Space. Source table range selection, roving keyboard, platform
accessibility mappings, pixel parity, item bulk actions and responsive card overflow
remain pending. Whole-project goal remains active and incomplete.

## Item folder ID selector — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/folders.rs / membership | Internal map → exact ID/unfiled lookup plus typed FolderChoice |
| src/desktop.rs / item saves | Name-only interface → explicit folder choice, current-account lookup and existing transactional local save/clone |
| src/server.rs / edit/clone encoding | Changed names resolve uniquely → selected IDs or explicit null; Keep retains legacy callers and unchanged orphan IDs |
| src/gpui_preview.rs / all personal editors | Folder text input → labeled searchable Select, ID values, duplicate-ID labels and exact-membership edit/clone defaults |
| src/gpui_preview.rs / drafts | Item comparison only → selection ID included; new route default starts clean; stale choice errors retain draft |
| docs / README / PORTING / PLAN | New-item assignment gap → personal support and 91 BDD headings, retained parity limits |

- Read source item-details-section folderId control and Desktop vault-v3 initialValues
  from scoped/selected folder routes. Duplicate-ID suffixes and Keep current for an
  unavailable folder are native clarity/preservation extensions to the source UI.
- Disposable Rust probe compiled current modules and a byte-exact server source copy
  with extra probe functions. It exercised local existing folder/unfiled assignment,
  rejected stale choice without a write, clone and reopen; server duplicate names,
  empty-name ID, missing/invalid IDs, orphan edit/clone preservation, reprompt,
  read-only/hidden partial edits, revision/custom fields/extra URI retention and
  clone fresh-key re-encryption of custom values/TOTP. Passed.
- Synthetic loopback used real request/sync/cache paths: PUT /ciphers/one to work-b,
  PUT to null, then POST /ciphers clone to work-b, each followed by GET sync. Cache
  reopen retained exact memberships and sync cleared the selected reprompt grant.
  Result: checks/folder-editor-probe-result.json; build/run: folder-editor-probe.log.
- Native owned fixture checks: new Note from Work prefilled Work; clean Cancel had
  no discard prompt; Save persisted Work; reopen retained it. Search Kids/Enter
  selected Family/Kids; changing only folder prompted on Cancel, Keep editing and
  Save moved it. Clone inherited that source folder, then No folder saved an
  independent unfiled clone. Four original fixture notes remained unchanged.
- Synthetic saved-account unlock and item reprompt succeeded locally. Login edit
  defaulted to Work (work-a), list showed work-a/work-b and unnamed folder. Selecting
  work-b with identical displayed base name still prompted on Cancel; discarded it,
  then Ctrl+L and close. No native remote writes or real credentials were used.
- First native run exposed a search integration error: Vec delegate displays a
  search input but performs no filtering. Switched only the new item selector to
  installed SearchableVec, rebuilt and reproduced successfully. Existing parent
  folder dialog's Vec search is outside this slice and remains to fix separately.
- Final native process 105740 opened at physical (2572,12), outer 1416×939 on monitor 2.
  Initial owned process 109940 and final process both exited 0; logs contain no panic
  or fixture secrets. Screenshot evidence: shots/folder-editor-{route-new,
  clean-cancel,search-filtered,final-dirty,moved-kids,clone-default,clone-saved,
  duplicate-options,duplicate-dirty,final-locked}.png. Earlier search-focused image
  records the failed Vec behavior, not a passing filtering check.
- Final gates passed: cargo fmt --check, cargo test --all-targets --all-features
  (29 existing tests), cargo clippy --all-targets --all-features -- -D warnings,
  cargo build --bin harbor-vault, cargo doc --no-deps and primary Windows diagnostic
  including named-pipe transport. Logs: checks/folder-editor-{fmt,tests,clippy,build,
  doc,self-check}.log. Existing vendor deprecation/future-compat warnings remain.
- Disposable Bun strict check independently decrypts the final local envelope using
  node:crypto and verifies six unique items, exact folders, original notes/lifecycle,
  unchanged folder catalog, loopback evidence, logs, 29 tests, 91 unique BDD headings,
  balanced fences and local documentation links. Result: checks/folder-editor-result.json.
- Removed disposable probe source, generation/UI/check scripts after verification;
  retained owned encrypted profiles, compiled artifacts and evidence. CLAUDE.md says
  Skip write testcase; no permanent tests were added. Directory is not a Git checkout.

Limits: all supported item editors share the control, but native interactions this
slice covered Note and Login. No real server HTTPS interoperability, organization
assignment, bulk item moves, all-source keyboard/accessibility/pixel parity or full
Desktop completion is claimed. Whole-project goal remains active.

## Nested filter chip, subtree selection and context counts — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/folders.rs / counts | Active-only management loop → shared propagation over caller-supplied items; management still supplies active-only items |
| src/folders.rs / chip rows | Flat checkbox options → iterative visible tree, No folder first, collapsed defaults, search matches plus ancestors, expanded state and subtree counts |
| src/folders.rs / selection | One ID toggle → whole-subtree add/remove, Off/On/Mixed state and source append order; unknown selected ID can only be removed |
| src/gpui_preview.rs | Flat list → separate expand controls and focusable tri-state row buttons, option-search, aligned count column and state tooltips |
| src/gpui_preview.rs / state | Clear closed menu → Clear retains menu; Escape restores table search; route/Lock reset expansion/query; candidate counts ignore own folder selection |
| docs / README / PORTING / PLAN | Nested chip/count gap → personal support and 90 BDD headings; full keyboard/virtualization/accessibility gaps retained |

- Read source FilterMenuComponent subtrees/rowChecked/toggleOption/toggle,
  visibleRows/treeNodes/rowExpanded, FilterOptionDataRow open-state persistence,
  vault table buildNestedFolders and countOptions. Parent selection includes own
  value plus every descendant. A mixed parent's click selects all; a checked parent
  clears that set. Expanding never selects. Search keeps matches and ancestors,
  not every child of a matched parent, and a parent toggle still reaches hidden
  descendants. The unchanged exact OR predicate receives those selected IDs.
- Disposable Bun transpiled/executed original TreeNode/FolderView/ServiceUtils,
  folder tree, folderValues, FilterMenu method/computed bodies including markGroups,
  countOptions and buildFolderRows. Plain signal/option/host adapters supplied the
  controlled state. All 720 cases (six folder layouts, three categories, four
  selections, five option queries, two expansion states), 756 visible row states/
  counts/toggle results and 720 management-root count regressions matched. Tested
  partial/all/none, unrelated selections, exact append order, No folder, duplicate/
  orphan/unnamed paths, forced-open search and Archive/Trash candidate inputs.
  Native stale-selection removal guards passed. Evidence:
  checks/folder-chip-{input,output}.json, folder-chip-probe.log,
  folder-chip-differential.log and folder-chip-differential-result.json.
  Source used the native snapshot's ordered options; this is not full Angular,
  locale collation, signal-scheduling or native accessibility parity.
- Owned checks/folder-chip-ui-20261206 had eight notes: six active, one archived,
  one trashed, including one unfiled. Actual GPUI menu opened collapsed with No
  folder=1, Family=4, Work=1 and Empty=0. Selected Work, expanded Family/Kids and
  selected Toys: two rows remained, Family/Kids showed dash/mixed and their counts
  stayed four/two. Clicking Family selected its complete subtree while preserving
  Work; collapsing/reopening retained selection. Clicking Family again left Work;
  adding No folder showed Work and Unfiled. Captures:
  shots/folder-chip-{collapsed,work,family-expanded,kids-expanded,mixed,
  parent-selected,parent-collapsed-selected,parent-cleared,unfiled-added}.png.
- Clear left the menu open with no selection. Collapsed Family, searched Toys and
  observed only Family/Kids/Toys with forced-open ancestors. Clicking Family from
  that result selected all four subtree IDs, including hidden Pets, and four items
  displayed. Escape closed; Archive/Trash navigation reset option query/expansion
  but retained folder selection, showing one matching item with Family count one.
  Captures: shots/folder-chip-{clear-kept-open,collapse-before-search,search-toys,
  search-parent-selects-all,archive-counts,trash-counts}.png.
- In exact Family route, chip counts were Family=1, others=0. Selecting Work showed
  no results rather than leaking Work's item; Clear restored Family direct alone.
  Ctrl+L from the menu cleared route/query/expansion/selection; unlock returned to
  All items with a collapsed clean chip. From focused option-search, Tab then Space
  activated No folder and selected Unfiled. Table Search Toy reduced Family's count
  to one while No folder/Work were zero. Captures: shots/folder-chip-{route-counts,
  route-other-denied,route-clear,lock,reset,keyboard,main-search-counts}.png.
- Final native text/layout pass aligned counts across indentation levels; reopened
  the compiled app and checked expanded/partial state after that change:
  shots/folder-chip-final-{expanded,mixed}.png. Both owned UI processes closed
  normally with exit zero. Windows opened on monitor 2 at physical 2572,12, outer
  1416x939. No native operation wrote harbor.vault; before/after hashes are retained.
- Strict Bun checks confirmed both native runs kept identical encrypted bytes and
  independently authenticated/decrypted the final fixture: all eight notes, six
  active/one Archive/one Trash and unchanged note values. Also checked source result
  totals/management outputs, capture presence, no panics/fixture secrets in app logs,
  90 unique BDD headings/tags, balanced fences and local links:
  checks/folder-chip-check.log and checks/folder-chip-result.json. Capture contents
  were visually inspected; presence assertions do not automate UI semantics. The
  90 BDD headings are acceptance specifications, not 90 passing end-to-end tests.
- Final fmt, 29 existing all-feature tests, all-target/all-feature clippy with
  -D warnings, build and no-deps/all-feature docs passed:
  checks/folder-chip-{fmt,tests,clippy,build,doc}.log. Clippy initially found a cloned
  reference-to-slice and a collapsible conditional; fixed without lint suppression
  and reran the gates. Bun spawnSync captured primary --self-test --self-test-pipe
  exit zero and Windows named-pipe PASS: checks/folder-chip-self-check.log. Vendor
  deprecation/future compatibility warnings remain. Disposable Rust/Bun/PowerShell
  helpers removed; owned fixtures, compiled binaries, logs and captures retained.
- Installed GPUI Checkbox has only boolean state, so rows use focusable Buttons
  with drawn empty/tick/minus boxes and state tooltips. Source ARIA tree roles and
  roving Arrow/Home/End/* semantics are not implemented; Tab/Space, Escape and Ctrl+L
  are observed native checks. Virtualization, source responsive sizing/locale and
  full pixel/a11y parity remain incomplete. Selected unavailable IDs stay removable
  via the existing native extension. No real account/server, schema, API or OS service
  change; no credential read/sign or whole-Trash scope change.

## Folder tree, rolled-up totals and native drill-in — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/folders.rs / snapshot | Flat options/membership → owned flat-index tree with source path insertion, separate duplicate-name nodes, roots, child rows, active subtree counts and ancestor trails |
| src/gpui_preview.rs / My folders | All folders/full names/exact counts → root rows, direct child count and subtree item totals; count labels use singular/plural |
| src/gpui_preview.rs / route | Folder link used a chip → explicit in-memory exact folder route, root/ancestor/current breadcrumbs, immediate child cards, collapse, Edit/Delete/Add folder and exact own-item table |
| src/gpui_preview.rs / lifecycle | No folder route → scoped new-folder parent, local name-ID rename follow, successful in-view delete returns to list, route/search reset and unavailable-state guard |
| docs / README / PORTING / PLAN | Tree/drill-in gap → implemented personal source rules and 89 BDD headings; chip tree, locale and other gaps retained |

- Read supplied ServiceUtils.nestedTraverse, TreeNode, getNestedFolderTree,
  buildFolderRows/myFolderItemCounts/subtreeIds, resolveMyFolderTrail,
  sharedFolderName, myFolderSource and native Desktop filter/card/header callers.
  Root rows count all active descendants; a scoped table uses exact folder ID.
  Child cards pool each immediate child's descendants and breadcrumbs read own
  names. Orphan root rows keep joined paths; their breadcrumb/card own name may
  therefore differ. Unnamed folders remain flat. No synthetic parents are added.
- Native tree construction advances through path parts iteratively and stores
  parent/children as indices. Counts propagate in reverse insertion order because
  every parent is inserted before its children. This avoids recursive build/drop/
  ancestor calls without changing normal source path rules. Existing deterministic
  native option ordering is retained; locale collation and source equal-name input
  ordering parity are not established.
- Disposable Bun transpiled and executed the original TreeNode, FolderView,
  ServiceUtils, folder utils, row builder, trail resolver, own-name helper and
  myFolderSource. Controlled cipher metadata/scope/route adapters supplied only
  the fields these functions read. All 96 root rows/count combinations, 264 trails
  and 256 named-folder card sets matched native outputs. Cases included nesting,
  missing parents/intermediate paths, duplicates, unnamed/whitespace, delimiters,
  similar prefixes, orphan membership and Archive/Trash masks. Source inputs used
  the native snapshot's ordered options; this does not prove server input tie order
  or locale equivalence. A separate native 10,000-segment orphan path probe passed
  without recursion. Evidence: checks/folder-tree-{input,output}.json,
  folder-tree-differential-result.json, folder-tree-differential.log and
  folder-tree-probe.log. No full Angular/SDK runtime was launched.
- Owned native checks/folder-tree-ui-20261206 started with seven encrypted notes,
  five active, one archived and one trashed. Root Family showed four active subtree
  items/two direct child folders; its table showed Family direct alone. Kids card
  counted two items/one child; Kids table showed Kids direct alone and Toys table
  Toy direct alone. Breadcrumbs linked back through Kids/Family/My folders; collapse
  hid only cards. Add folder from Toys preselected Family/Kids/Toys, canceled without
  writing. Captures: shots/folder-tree-{roots,family,kids,toys,kids-crumb,collapsed,
  expanded,add-child-default,add-child-cancel}.png.
- Edited an existing item name without saving, then clicked a child card: dirty
  guard kept the same route/draft. Discarded explicitly; encrypted bytes remained
  identical. Captures: shots/folder-tree-{item-edit,draft-guard,draft-cancel,
  draft-discarded}.png. No credential permission/agent behavior was changed.
- Header Edit renamed local Family/Kids to Family/Children and followed the new
  name-ID route, preserving its own item. Descendant Family/Kids/Toys stayed at its
  original path. Header Delete then unfiled Kids direct/Deleted kid and returned to
  My folders; Family total fell from four to three. Orphan Missing/Parent/Leaf
  opened under breadcrumb Leaf with no invented ancestors or active rows. Ctrl+L
  hid the route and unlock returned to All items. Captures:
  shots/folder-tree-{renamed,delete-in-view,delete-return,orphan,locked,lock-reset}.png.
- Independent Bun PBKDF2/AES-GCM authenticated decryption after rename/delete checked
  all seven notes, unchanged fixture note values, Archive/Trash counts, memberships,
  catalog and exact child paths: checks/folder-tree-state-{renamed,deleted}.json and
  folder-tree-{rename,delete}-check.log. Evidence JSON contains only metadata/counts.
- Final UI text pass used singular labels and suppressed zero nested-folder text.
  Reopened the compiled native app at outer 1196x719 (client 1180x680) on monitor 2:
  breadcrumb, child cards and own table stayed visible, with 1 item labels.
  Capture: shots/folder-tree-minimum-family.png. Automation initially cleared its
  clipboard before GPUI pasted, so the field stayed empty and unlock was rejected;
  added a short wait only to the disposable helper and retried successfully. No app
  authentication change. Both owned UI processes closed normally, exit zero; normal
  opening bounds were physical 2572,12 outer 1416x939 on monitor 2.
- Strict Bun assertions checked source comparison totals, immutable navigation and
  discarded-draft bytes, successful mutation/final read invariants, authenticated
  state, native capture presence, no panics/fixture secrets in app logs, 89 unique
  BDD headings/tags, balanced fences and local doc links:
  checks/folder-tree-check.log and checks/folder-tree-result.json. Captures were
  visually inspected; file-presence assertions do not automate UI semantics. The
  89 BDD headings are acceptance specifications, not 89 passing end-to-end tests.
- Final fmt, 29 existing all-feature tests, all-target/all-feature clippy with
  -D warnings, build and no-deps/all-feature docs passed:
  checks/folder-tree-{fmt,tests,clippy,build,doc}.log. Bun spawnSync captured primary
  --self-test --self-test-pipe exit zero and Windows named-pipe PASS:
  checks/folder-tree-self-check.log. Vendor deprecation/future compatibility warnings
  remain. Disposable Rust/Bun/PowerShell helpers removed; owned fixtures, compiled
  probes/binaries, logs and captures retained. No OS service changes.
- Unknown route behavior is checked through model miss/deny assertions and the
  unavailable UI branch, not a new live-server disappearance runtime test. Full
  pixel/keyboard/a11y/source runtime parity, remote rename/sync integration, source
  locale sorting, collapsible chip tree/counts, responsive Show all card overflow,
  new-item folder prefill/duplicate-name assignment, bulk and organization scopes
  remain incomplete. No encrypted schema, HTTP, dependencies or permanent tests changed.

## Single-folder management and encrypted empty-folder catalog — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/vault.rs / Contents::folders | No standalone local folders → additive serde-default/omit-empty catalog; envelope/KDF unchanged |
| src/desktop.rs | Item-name-derived scope only → union with catalog; create, exact rename and delete/unfile via one local commit/rollback; server delegates by ID |
| src/folders.rs | Filter only → source delimiter split, trimmed leaf/parent composition and parent options excluding self/descendants |
| src/server.rs | Folder sync/read only → name-only encrypted POST/PUT and bodyless DELETE; current ID/name checks, sync/cache and expected-state verification |
| src/egui_reference.rs; src/server_cache.rs | Single-field Contents constructors → explicit empty catalog for agent export and existing fixture; no assertions weakened |
| src/gpui_preview.rs | Filter chip only → My folders search/table/exact active counts, row link, Add/Edit parent dialog, named Delete, inline failures, busy/Lock/draft guards |
| docs / README / PORTING / PLAN | Folder CRUD gap → personal single-folder support, schema downgrade note and 88 BDD headings; source tree/bulk/org gaps retained |

- Read source FolderApiService/FolderRequest, FolderService.delete, add-edit/delete
  dialogs, folder-utils, MyFolderActionsService and My folders table/row model.
  Server folders are user-owned metadata; operations do not reuse item edit or
  private-field permission gates. Delete unfiles rather than deleting ciphers.
  Source VFO1 name/parent rules are used; feature-flag negotiation is not implemented.
- Disposable Rust checks used real local encrypted save/open/reopen, empty-folder
  persistence, legacy Contents without catalog, exact rename/unfile, active/archive/
  trash and secret preservation, duplicate/stale/locked guards and pending-write
  rollback with unchanged encrypted bytes. A loopback HTTP fixture checked exact
  POST/PUT/DELETE paths, name-only authenticated ciphertext decrypted to expected
  values, no plaintext request name, bodyless DELETE and 204 without Content-Length,
  sync/cache reopen, unknown item field preservation and unchanged child paths.
  Rejected stale/unsafe IDs before HTTP and verified 403, post-ack 503, missing ID,
  save state mismatch and delete state mismatch errors. No live server used.
  Evidence: checks/folder-crud-probe.log.
- Bun executed the original parseFolderName/composeFolderName source with the
  delimiter supplied, then compared native split results across ten cases including
  empty/outer/repeated delimiters, Unicode and nested paths. All matched:
  checks/folder-crud-names-{input,output,result}.json and folder-crud-names.log.
- Initial native Add folder crashed with GPUI entity_map's cannot-read-VaultUi-while-
  updated panic, exit -1073740791: checks/folder-crud-app.stderr.log. Root dialog
  builders run inside VaultUi::render, so reading that same entity was reentrant.
  Moved dynamic body/controls to a separate FolderDialogBody render entity; the
  builder captures the title/body handle and the draft remains owned once by
  VaultUi. Explicit body notification updates busy/error state. Rebuilt and reran
  all native CRUD, failure and cancellation flows without panic. Also corrected
  Add folder to a normal primary Button so its label has readable contrast.
- Native profile checks/folder-crud-ui-20261206 started from an owned older-format
  six-item vault. No runtime account/server was used. Verified Add/required/slash
  validation, Escape/Cancel no-write, and a task-created pending-write marker causing
  inline failure with the draft retained. Removed only that marker and retried;
  Created empty persisted with count zero. Then created Work/New child through the
  parent select. Work edit parent options excluded Work and both descendants.
  Renamed Work to Office: three memberships changed, child paths did not.
  Captures: shots/folder-crud-{fixed-add,required,slash-error,save-failure,
  created-ready,parents,nested-created,edit-parents,renamed}.png.
- Named Office deletion Cancel/Escape/Ctrl+L left encrypted bytes unchanged. Confirmed
  Delete removed the folder and unfiled its three active/archive/trash items; six
  items and lifecycle counts stayed unchanged. Search for New child found one row;
  its editor retained missing parent Work after the parent rename/delete. Closed
  and restarted the actual app: Created empty and Work/New child still existed.
  Captures: shots/folder-crud-{delete-dialog,delete-cancel,delete-escape,delete-lock,
  deleted-ready,search,missing-parent,process-reopened}.png.
- Independent Bun PBKDF2/AES-GCM authenticated decryption asserted catalog, membership,
  six items, unchanged Archive/Trash and exact descendant paths after native create,
  rename/delete and process reopen: checks/folder-crud-state-*.json and
  checks/folder-crud-{empty,rename,delete,reopen}-check.log. Only metadata/counts were
  written to evidence JSON. Two corrected native processes closed normally with
  exit zero; initial crash is retained separately. All opened on monitor 2 at
  physical 2572,12, outer 1416x939.
- Strict Bun checks verified pre-crash/Cancel/Escape/failure and delete Cancel/Escape/
  Lock hash invariance, successful mutations changing bytes, process reopen leaving
  bytes unchanged, authenticated state/probe outputs, initial panic evidence and
  no panics/synthetic credentials in corrected app logs. Also checked 88 unique BDD
  headings/tags, balanced fences and local doc links: checks/folder-crud-check.log
  and checks/folder-crud-result.json. Native capture contents were visually inspected;
  capture-presence assertions do not automate UI semantics. BDD headings remain
  acceptance specifications, not 88 passing end-to-end tests.
- Final fmt, 29 existing all-feature tests, all-target/all-feature clippy with
  -D warnings, build and no-deps/all-feature docs passed:
  checks/folder-crud-{fmt,tests,clippy,build,doc}.log. Bun spawnSync captured primary
  --self-test --self-test-pipe exit zero and Windows named-pipe PASS:
  checks/folder-crud-self-check.log. Vendor deprecation/future compatibility warnings
  remain. Removed disposable Rust/Bun/PowerShell helpers; retained owned fixtures,
  compiled binaries, logs and captures. No permanent tests or OS service changes.
- The management table still shows full paths with exact active-item counts; source
  root tree, descendant rollup/drill-in, bulk deletion, organization scopes, full
  keyboard/a11y/pixel parity and live-server interoperability remain incomplete.
  The native parent selector retains and permits reselecting a missing parent;
  source retains it as a disabled selected option. Local identities remain names,
  so duplicate local full names are rejected. Older writers may drop the new empty-
  folder catalog, although populated names remain on items. No destructive migration.

## My folders multi-select and popover Lock — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/folders.rs; src/lib.rs | No folder filter model → immutable options/membership, OR matching, deterministic full-name ordering and distinct No folder |
| src/server.rs / folder_scope | Folder names only available to renderer → authenticated server IDs and raw membership, empty folders, duplicate labels and orphan-reference isolation |
| src/desktop.rs / folder_scope | No shared snapshot → local exact full-name identities or server snapshot; locked state empty |
| src/gpui_preview.rs | Search/category only → My folders chip, persistent multi-checkbox popover, Clear selection, exact category/search intersection and drawer reconciliation; locked account reset |
| src/gpui_preview.rs / keyboard | Unresolved/no-focus fallback → vault-window exact Lock chord interceptor before dispatch; other keystrokes propagate; popover close restores Search focus |
| docs / README / PORTING / PLAN | Folder scope gap → implemented read-only GPUI filter, 87 BDD headings and retained CRUD/tree/organization gaps |

- Read the supplied source's vault-items-table HTML/component and
  vault-filter-predicates.ts. The source My folders chip is multi-select, ORs exact
  IDs and pins No folder first. A disposable Bun check ran the actual matchesFolder
  body with a Set adapter against native FolderScope across 54 combinations of
  missing/empty/exact/unknown IDs, empty/multiple selections and No folder.
  All matched: checks/folders-filter-{input,output,result}.json and
  checks/folders-differential.log. This is a predicate comparison, not full SDK/UI.
- Disposable Rust probes used actual local encrypted save/open and authenticated
  server apply_sync/cache write/reopen. Checked local exact nested names, OR with
  No folder, All/Archive/Trash intersection, locked reset, empty server folders,
  duplicate Work labels with distinct IDs and orphan raw IDs excluded from No folder.
  Evidence: checks/folders-probe.log. Initial probe fixture had empty session tokens;
  cache validation correctly rejected it. Corrected synthetic tokens and reran in a
  separate owned profile. No credential or live server was used.
- Actual native local profile checks/folders-ui-20261206 had four active notes,
  one archived and one trashed. Verified selecting Work then No folder kept the
  menu open and showed two rows, search reduced it to Unfiled, Archive showed only
  Archived work and Trash only Deleted work. Nested Work/Projects did not match Work.
  Captures: shots/folders-{menu,work,work-unfiled,search,archive,trash}.png.
- Actual cached synthetic account displayed empty folder, two distinct Work options
  and Work/Projects. Selecting first Work displayed Server a, both displayed a+b,
  and second alone displayed b. Empty displayed No results found. Reunlock showed
  cleared selections. Captures: shots/folders-server-{menu,a,ab,b,empty,reset-menu}.png.
  The orphan item displayed no resolved folder name but did not become No folder
  in core matching. No new HTTP mutation or sync was requested by native UI.
- Runtime reproduced Ctrl+L failing after Clear selection: shots/folders-locked.png
  remained an open vault. The installed PopoverState closes without restoring focus,
  so a stale focused handle defeats the previous no-focus-only fallback. Changed
  close/Clear to focus Search and moved exact window-scoped Ctrl+L/macOS Cmd+L to
  the documented pre-dispatch interceptor with stop_propagation to avoid duplicate
  Lock. Rebuilt and observed Lock after Escape, after Clear and while the popover
  was open: shots/folders-{escape-lock-fixed,clear-lock-fixed,popup-lock-fixed}.png.
  macOS and other operating systems were not runtime-tested.
- First native launch used the older copied executable while build was still running;
  it showed no chip, was closed normally and excluded from feature results. Collected
  build completion, copied the new binary and tested the chip. Three owned native
  processes, including that first launch, closed normally with exit zero. All windows
  opened on monitor 2 at physical 2572,12, outer 1416x939.
- Strict Bun assertions confirmed unchanged local encrypted vault and cached account
  hashes throughout native filtering/Lock, probe outputs, capture presence, no
  synthetic credentials/panics in final app logs, 87 unique BDD headings/tags, balanced
  fences and local doc links: checks/folders-check.log and checks/folders-result.json.
  Captures were visually inspected; their presence assertions are not automated UI
  semantic tests. BDD headings are acceptance specifications, not 87 passing E2Es.
- Final fmt, 29 existing all-feature tests, all-target/all-feature clippy with
  -D warnings, build and no-deps/all-feature docs passed:
  checks/folders-{fmt,tests,clippy,build,doc}.log. Captured primary GUI-subsystem
  executable diagnostics via Bun spawnSync and asserted exit zero plus Windows
  named-pipe PASS: checks/folders-self-check.log. Vendor deprecation/future
  compatibility warnings remain. Disposable Rust/Bun/PowerShell helpers removed;
  owned fixtures, compiled binaries, logs and captures retained. No service changes.
- Folder CRUD, nested option tree, per-option counts, drill-in routes, organization
  scopes, full original runtime/pixel/a11y parity and live-server compatibility remain
  incomplete. No schema/envelope/dependency migration or new permanent tests.

## Archive lifecycle, credential exclusion and no-focus Lock shortcut — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/vault.rs / Item::archived | No typed archive state → additive serde-default flag; envelope/KDF versions unchanged |
| src/server.rs / sync/cache | Archive metadata ignored by displayed Item → hydrate raw archivedDate/isArchived on sync and cached unlock, including older typed snapshots |
| src/server.rs / mutation | No archive action → source PUT archive/unarchive {ids}, current personal-state/access checks, premium for archive only and expected-state sync/cache verification |
| src/server.rs / save and Clone | One metadata save path, archived Clone denied → explicit form save with expired-premium unarchive; other mutations preserve state; personal archived Clone starts active with fresh item key |
| src/desktop.rs | No archive filter/operation → active/Archive/Trash semantics, local archive save/rollback, archived Clone and SSH export exclusion |
| src/agent.rs; src/passkey.rs | Trash-only credential guards → archived SSH list/sign/pending-sign rejection and archived passkey assertion denial |
| src/gpui_preview.rs | No Archive UI → sidebar/count/badge, named confirm/Cancel, Unarchive, expired-account notice/save label, empty state and worker reconciliation; no-focus lock fallback |
| src/egui_reference.rs | No Archive filter → matching filter/read and SSH exclusion; form save uses explicit edit path/label; no new Archive/Unarchive action UI |
| docs / README / PORTING / PLAN | Archive gap → supported personal scope and 86 BDD headings; organization/lease/bulk/runtime gaps retained |

- Read DefaultCipherArchiveService, ArchiveCipherUtilitiesService, VaultItemDialog,
  CipherForm, createFilterFunction and the Desktop SSH agent filter. Native uses
  the same archive/unarchive paths and ids body. Personal premium is required only
  for archive; unarchive remains available afterward. Edit/private-value flags are
  independent user-field permissions, while current reprompt and supported-state
  checks still apply. Partial/organization policy and organization-derived premium
  remain unsupported; this is not full source authorization parity.
- A disposable differential check executed the original filter predicate with
  controlled type/deletion/archive metadata adapters. All 96 combinations of two
  types, six scopes and archive/trash/favorite flags matched native Filter::matches.
  Evidence: checks/archive-filter-{input,output,result}.json and
  checks/archive-filters.log. This did not run the full Angular/SDK module.
- Disposable Rust probes checked premium/free/unarchive, readonly/hidden-value
  independence, Trash/reprompt/grant-reset guards, explicit form-save versus other
  mutation behavior, unknown-field/ciphertext retention, fresh-key archived Clone
  and older-cache hydration from raw metadata. Real loopback HTTP exercised PUT
  /ciphers/archive and /ciphers/unarchive with exact ids bodies, sync and cache
  reopen. 403, post-ack 503 and unconfirmed state returned errors. No live server
  was contacted. Evidence: checks/archive-probe.log.
- Public agent protocol handlers rejected archived list/sign and the case where
  a key was archived while approval was pending, even when approval then returned
  true without a generation change. Archived passkey assertion was denied. Shared
  DesktopVault export excluded an archived SSH key and restored it after unarchive.
  Local tests covered old Item defaults, missing/Trash denial and pending-save
  rollback with identical encrypted bytes. These are core/protocol checks, not
  a new Windows OpenSSH archive-transition or OS provider runtime test.
- Actual GPUI profile checks/archive-ui-e9e43d95bc8844d9a38d51838c5af6fe opened
  on monitor 2 at physical 2572,12, outer 1416x939. Named Archive confirmation,
  Cancel/Escape/dialog Ctrl+L and an owned pending-write failure left vault bytes
  unchanged. Removing only that task-created marker allowed Archive; active counts
  fell, Archive counts rose and owned clipboard cleared. Inspected Archived badge,
  opened/canceled an archived Clone draft without writing, unarchived and rearchived.
  Captures: shots/archive-{active-drawer,confirmation,cancel,escape,lock,save-failure,
  confirmed,read,clone-draft,clone-cancel,unarchive,rearchived}.png.
- Independent Bun PBKDF2/AES-GCM authenticated decryption checked native unarchive
  and archive persistence, unchanged synthetic secret/other items and no cloned item.
  Restoring the archived Trash note increased Archive from 2 to 3 while active stayed
  2; moving it back restored Trash=1. Evidence: checks/archive-native-state-*.json,
  checks/archive-{unarchive,rearchive,trash-restore}-check.log,
  checks/archive-final-state.log and checks/archive-native-reopen.log;
  shots/archive-{trash-item,restored-from-trash,restored-in-archive,retrashed}.png.
- The owned cached account deliberately had old-style typed archived=false with raw
  archivedDate set and premium=false. Unlock displayed it in Archive, not All items;
  Unarchive remained available. Its editor displayed Unarchive and save. Canceled
  without online mutation; cache bytes stayed identical. Captures:
  shots/archive-server-{expired,edit-expired}.png.
- Runtime reproduced Ctrl+L failing outside dialogs. Temporary chord-only diagnostics
  showed action=false, contexts=0, focused=false: checks/archive-shortcut-app.stderr.log
  and shots/archive-shortcut-probe.png. GPUI had no focused dispatch node, so the
  view action was not resolved. Reused the existing keystroke observer for a fallback
  scoped to this vault window and only an unresolved lock chord with no focus.
  Focused inputs/dialogs retain normal action dispatch. Removed diagnostics, rebuilt
  and verified actual Lock from no-focus list, focused search and Archive dialog:
  shots/archive-shortcut-{fixed,input-fixed,dialog-fixed}.png. Data/cache invariants
  stayed intact. macOS Cmd+L was compiled but not runtime-tested.
- Strict Bun assertions checked native hashes, clone cancellation, authenticated
  decrypted counts/state, clipboard cleanup, unchanged cached account, probe outputs,
  shortcut repro/removal, no synthetic credentials/panics in app logs, 86 unique BDD
  headings/tags, balanced fences and local doc links. Results:
  checks/archive-result.json and checks/archive-check-native.log. Shortcut and visual
  UI checks were observed from native captures, not automated DOM assertions. The
  86 headings remain acceptance specifications, not 86 passing end-to-end tests.
- Final fmt, all-features tests (29 existing), all-target/all-feature clippy with
  -D warnings, build and no-deps/all-feature docs passed:
  checks/archive-{fmt,tests,clippy,build,doc}.log. Primary self-test and Windows
  named-pipe diagnostic passed: checks/archive-self-check.log. Vendor deprecation/
  future compatibility warnings remain. Three owned native processes closed normally
  with exit zero. Disposable Rust/Bun/PowerShell helpers were removed; owned fixtures,
  logs and captures remain. No permanent tests, dependencies or OS service changes.
- No live server archive/edit mutation, original full runtime/pixel/a11y audit,
  organization entitlement/leases or archive bulk selection. New metadata reads old
  files, but an older application can drop unknown Item fields when rewriting new
  files; downgrades do not preserve Archive. Full Desktop parity remains incomplete.

## Empty trash and scoped batch password verification — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/server.rs | Single trashed-item delete only → preflight every unique target, fresh shared password check for protected items, transient grants cleared on every outcome, one bulk DELETE body and post-sync target absence check |
| src/desktop.rs | No whole-Trash operation → exact confirmed loaded snapshot, empty/duplicate/stale/locked guards and one local save with existing rollback |
| src/gpui_preview.rs | Item-only confirmation → typed item/batch target, Trash header action, whole-snapshot count independent of search, optional masked password, current snapshot recheck and existing session/clipboard/worker lifecycle |
| docs / README / PORTING / PLAN | Empty trash gap → supported loaded personal scope with 85 BDD headings and remaining source bulk/organization differences |

- Read the Desktop bulk-delete adapter/service and SDK delete client/generated API
  and request model, linked in PORTING.md and docs/2-architecture.md. Personal bulk
  deletion uses DELETE /ciphers with an ids array, omitting organizationId; no purge
  endpoint or per-item request loop was added. The native whole-Trash shortcut does
  not implement the source row-checkbox selection UI or bulk operations elsewhere.
- Disposable Rust probes rejected empty, duplicate, active, missing/stale and locked
  local targets; a two-item pending-write failure retained every item and identical
  encrypted bytes. Server probes checked bad passwords, a denied target and two
  reprompt=1 targets. A valid shared proof prepared exactly the expected IDs, and
  verified_item was cleared after success and failure.
- A real loopback HTTP server exercised the current bulk operation with two
  protected targets: one DELETE /ciphers with exactly {ids}, followed by the usual
  sync. A 204 without Content-Length was accepted; data/raw/cache reopen contained
  only the unrelated active note. Separate 403, post-ack 503-sync and successful
  sync retaining targets all produced errors. Evidence: checks/empty-probe.log.
  These are owned mocks, not live Bitwarden/Vaultwarden compatibility results.
- Native profile checks/empty-ui-0914e8a26f084998ad7a650188d9dfc4 opened on
  monitor 2 at physical 2572,12, outer 1416x939. With two trashed local items and
  one active note, search Alpha displayed one row while confirmation explicitly
  counted both targets and included search-hidden items. Cancel/Escape/Ctrl+L each
  left vault bytes unchanged; Lock closed the modal. Captures:
  shots/empty-{filtered,confirm-filtered,cancel,escape,lock}.png.
- After unlock, an owned pending marker caused native Empty trash to fail. Both
  rows remained and encrypted bytes were unchanged: shots/empty-failure.png.
  Removed only that task-created text marker. Copied Alpha's synthetic value,
  confirmed the two-item batch while search hid Beta, and observed both removed,
  owned clipboard cleared and the unrelated note retained. Actual encrypted reopen
  proved the final single-note state: checks/empty-native-reopen.log. Captures:
  shots/empty-{confirm-success,success,cleared,retained-note}.png.
- The owned cached server fixture contains two protected targets, one explicitly
  delete-denied. Native dialog showed a blank masked password input. Wrong password
  returned its error; a correct password reached the denied-item guard and returned
  its error. Neither path reached request IO and cache bytes stayed unchanged.
  Reopening the dialog showed a cleared input. Captures:
  shots/empty-server-{dialog,masked,wrong,denied,input-cleared}.png.
- Rebuilt final UI clarified loaded scope and removed implementation-oriented copy.
  Reopened its cached account, inspected/canceled the new dialog, verified protected
  item A through the existing drawer, opened/canceled its existing single-item
  delete confirmation, then locked. Cache bytes remained identical. Captures:
  shots/empty-final-{dialog,single-verify,single-dialog,single-cancel,lock}.png.
  Both owned native processes closed normally with exit zero.
- Strict disposable Bun assertions checked native vault/cache hash invariants,
  changed bytes only after confirmed local success, encrypted reopen, unrelated-item
  preservation, owned clipboard cleanup, probe outcomes, absence of synthetic secrets
  and panics in app logs, 85 unique BDD headings/tags, fenced blocks and local doc
  links. Results: checks/empty-result.json and checks/empty-check-native.log.
  The 85 headings remain acceptance specifications, not 85 passing end-to-end tests.
- Final fmt --all -- --check, all-features tests (29 existing), all-target/all-feature
  clippy with -D warnings, build and no-deps/all-feature docs passed. Logs:
  checks/empty-{fmt,tests,clippy,build,doc}.log. The primary executable's self-test
  and Windows named-pipe diagnostic passed: checks/empty-self-check.log. Vendor
  deprecation/future compatibility warnings remain. No permanent tests, schema or
  dependency changes. Disposable Rust/Bun/PowerShell helpers were removed; isolated
  synthetic profiles, logs and captures remain.
- No live server authentication or mutation was performed. Organization/admin scope,
  restricted-item leases, automatic expiry, archive and multi-selection UI remain gaps.
  Unsupported/unloaded items remain outside this loaded personal Trash. A concurrent
  server change can leave new non-confirmed targets after sync; success therefore
  says confirmed items were deleted. A server-acknowledged/partial operation is not
  undone by a follow-up error or UI cancellation. Full feature, route, pixel and
  accessibility parity remains incomplete.

## Trash lifecycle permissions and confirmed permanent delete — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/server.rs / lifecycle | Edit gate for every mutation → explicit Delete/Restore flags; missing/malformed flags in an object deny; absent/null permission object keeps legacy edit fallback |
| src/server.rs / permanent delete | No operation → validate trashed/current/authorized target and identifier, DELETE without body, accept 204 without Content-Length, then sync/cache before success |
| src/desktop.rs | Soft trash/restore only → availability checks and authorized per-item permanent delete; local encrypted removal rolls memory back on failed persistence |
| src/gpui_preview.rs | Restore only in Trash → Delete permanently, named irreversible warning/Cancel, target/access recheck, Lock cancellation, clipboard cleanup, worker success/error and Trash-specific empty state |
| src/egui_reference.rs | Restore/trash button used Edit availability → same lifecycle availability as shared server backend; permanent-delete UI remains GPUI only |
| docs / README / PORTING / PLAN | Permanent delete gap → personal scope and 84 BDD headings; bulk/archive/org/live-server gaps retained |

- Read VaultItemDialog.delete/deleteCipher, ApiService.deleteCipher,
  CipherAuthorizationService.canDeleteCipher/canRestoreCipher, the Desktop event
  routing and EmptyVault's Trash state. Native confirmation names the target and
  states it cannot be restored. Current item access and explicit lifecycle flags
  remain authoritative; a hidden password does not itself forbid deletion.
- Disposable Rust probes exercised active/missing rejection, independent Edit versus
  Delete/Restore, boolean/missing/malformed flags, legacy readonly fallback, hidden
  values, required/unknown reprompt, grant reset, partial-item denial and path
  injection rejection. A real loopback HTTP server exercised the actual request
  method: DELETE /ciphers/delete-one returned 204 with no Content-Length, then GET
  /sync?excludeDomains=true returned the remaining unrelated item. Data/raw removal
  and encrypted cache reopen passed. Separate 403 and delete-ack/503-sync scenarios
  returned errors while retaining the previous local snapshot. No live server was
  contacted. Evidence: checks/delete-probe.log.
- The same probe checked local active/locked rejection and a pending-write conflict:
  deletion failed, memory retained its target and the encrypted bytes stayed
  unchanged. A second local profile was prepared for native checks. The synthetic
  rollback profile and its interrupted-write marker remain isolated under checks/.
- Actual GPUI profile checks/delete-ui-d1eba5d72e954f29920aea3bb1cf4f05 opened
  on monitor 2 at physical 2572,12, outer size 1416x939. In Trash, opened the named
  warning dialog; Cancel, Escape and Ctrl+L each left encrypted bytes unchanged.
  Ctrl+L closed the dialog and returned to locked auth. Captures:
  shots/delete-{trash-drawer,confirmation,cancelled,escape,lock-cancel}.png.
- After unlock, created an owned pending marker and confirmed deletion. Native UI
  reported the existing interrupted-save error and retained the selected target;
  encrypted bytes stayed unchanged. Capture: shots/delete-save-error.png. Removed
  only that task-created text marker, copied the synthetic target value, confirmed
  again and observed permanent-delete success, cleared owned clipboard and an empty
  Trash. The unrelated note remained. Encrypted reopen proved only that note was
  retained: checks/delete-native-reopen.log.
- Runtime exposed a misleading empty-state add-item instruction after the last
  trashed item was removed. The shared table empty branch ignored Trash. Its only
  native caller now distinguishes empty Trash, whitespace-only query and actual
  search no-results. Rebuilt/relaunched UI confirmed these states and the retained
  note: shots/delete-{empty-trash-final,no-results-final,whitespace-empty-final,
  retained-note-final}.png. Both native processes closed normally with exit zero.
- Strict Bun assertions verified identical vault hashes after Cancel/Escape/Lock/
  failed save, changed bytes after confirmed success, successful encrypted reopen,
  owned clipboard cleanup, probe outcomes, absence of the synthetic secret/panics
  in app logs, 84 unique BDD headings/tags, balanced fences and local doc links.
  Evidence: checks/delete-result.json and checks/delete-check-native.log. The 84
  headings are acceptance specifications, not 84 passing end-to-end tests.
- First final test run caught a changed error string in the existing legacy
  read_only_items_reject_edit_and_trash_before_any_request case. Kept that test and
  its assertions unchanged; restored its read-only error for the legacy branch
  without imposing Edit on explicit lifecycle flags. Narrow repro passed:
  checks/delete-legacy-readonly.log. Final fmt, all-features tests (29 existing),
  all-target/all-feature clippy with -D warnings, build and no-deps/all-feature docs
  passed: checks/delete-{fmt,tests,clippy,build,doc}.log. Primary executable self-test
  and Windows named-pipe diagnostic passed: checks/delete-self-check.log. Upstream
  vendor deprecation/future compatibility warnings remain.
- No permanent tests, schema/dependency change, OS service change or real-account
  mutation. Disposable Rust/Bun/PowerShell helpers were removed; owned profiles,
  logs and captures remain. No organization/restricted-item lease implementation,
  bulk Empty trash, archive or local automatic expiry. Native server permission
  failure screens and a live server delete were not exercised. A server DELETE
  already acknowledged before failed sync or UI Lock is not rolled back on the
  server; the UI retains its uncertainty advice. Full route/feature/pixel/
  accessibility parity remains incomplete.

## Login authenticator and native verification codes — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/vault.rs / Item::totp | No typed authenticator field → optional zeroizing seed with old-file default and size bound; encrypted envelope unchanged |
| src/totp.rs; src/lib.rs | No vault-code generator → explicit caller time, Base32/otpauth/Steam, existing ring HMAC and zeroizing key/code buffers |
| src/server.rs | Raw seed retained only → typed sync, encrypt/update/clear, clone rekey, hidden-field redaction and current premium/access check |
| src/server_cache.rs | No cached entitlement → encrypted premium flag with false default for older snapshots |
| src/desktop.rs | No code action → authorized current-item code generation; reprompt, hidden, trash, lock and premium gates; hidden mutations preserve seed ciphertext |
| src/gpui_preview.rs | No authenticator UI → masked Login seed with Show/Hide; grouped current code, one-second countdown and Copy recomputed at click time |
| docs / README / PORTING / PLAN | TOTP UI gap → supported personal scope and 83 BDD headings; remaining entitlement/capture differences explicit |

- Read local LoginDetails, LoginCredentials and TotpCountdown source, plus the
  [SDK implementation](https://sdk-api-docs.bitwarden.com/src/bitwarden_vault/totp.rs.html).
  A disposable Bun check independently calculated HMAC results and checked all 18
  RFC SHA1/SHA256/SHA512 vectors, 12 SDK examples (including Steam and filtered
  Base32), six digits/period/boundary cases and five invalid/oversized inputs.
  All 41 passed, including grouping and remaining seconds. Evidence:
  checks/totp-vectors-{input,output,result}.json and checks/totp-vectors.log.
- Disposable Rust probes exercised real server encode/decode using per-item keys,
  explicit seed clearing, None/legacy raw-cipher preservation, unknown-field
  retention, fresh-key clone encryption, hidden partial edit, rejected hidden seed
  injection, reprompt grant/reset, free-account denial and encrypted cache reopen.
  Local create/save/reopen, clone, trash/lock denial, old Item deserialization and
  absence of plaintext seed in the encrypted file passed. Final source probe:
  checks/totp-probe-final.log. No real HTTP request was made.
- Actual GPUI profile checks/totp-ui-2d8ce60d0e474f4aad4e66068125d047 opened
  on monitor 2 at physical 2572,12, outer size 1416x939. Opened a local Login,
  inspected grouped code/countdown, copied its current code, opened its masked
  authenticator field, used Show/Hide, changed the synthetic seed and saved.
  Actual backend encrypted reopen confirmed the new seed and expected fixed-time
  code: checks/totp-native-reopen.log.
- The native code changed across a real period boundary while the drawer stayed
  open. Both copies matched independently calculated codes at their respective
  click times and contained no display space. Lock cleared the owned clipboard.
  Captures: shots/totp-{code-first,edit-masked,edit-revealed,edit-hidden-again,
  after-save,countdown-before,countdown-after,locked}.png.
- The rebuilt final binary was relaunched in that owned profile, selected the
  synthetic server cache, unlocked it locally and displayed/copied the premium
  Login's current code. Its copy matched actual click time; Lock cleared its
  clipboard. Captures: shots/totp-{server-ready,server-code,server-copy,final-locked}.png.
  Both native processes closed normally with exit zero. No panic or plaintext seed
  appeared in their logs.
- Strict Bun assertions checked all native copies, period rollover, encrypted
  reopen, owned clipboard cleanup, seed absence from vault/preferences/logs,
  83 unique BDD headings/tags, balanced fences and local doc links. Evidence:
  checks/totp-result.json and checks/totp-check-native.log. BDD headings remain
  acceptance specifications, not a claim of 83 passing end-to-end tests.
- Final gates passed: fmt --all -- --check, test --all-features (29 existing tests),
  clippy --all-targets --all-features -- -D warnings, build and doc --no-deps
  --all-features. Logs: checks/totp-{fmt,tests,clippy,build,doc}.log. The primary
  executable's --self-test --self-test-pipe passed, including Windows named-pipe
  transport: checks/totp-self-check.log. Vendor deprecation/future compatibility
  warnings remain. Disposable Rust/Bun/PowerShell helpers were removed afterward;
  result files, isolated synthetic profiles and captures were retained.
- No online account login, sync or mutation was performed. Native premium/hidden/
  reprompt failure screens were not forced; backend gates were probed. QR capture,
  automatic copy, organization-derived/expiry-aware entitlement and egui TOTP UI
  remain gaps. Offline entitlement uses the last successful sync's profile.premium;
  an absent flag denies generation until sync. Older application versions rejecting
  unknown snapshot fields cannot read new snapshots. Empty decoded keys are rejected
  rather than using an empty HMAC key; ten-digit arithmetic avoids the SDK's u32
  overflow. Countdown uses integer generation time rather than rounded milliseconds.
  These differences and source mappings are recorded in PORTING.md. Full Desktop
  feature, route, pixel and accessibility parity remains incomplete.

## Remembered startup identity and next-account routing — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/account_state.rs; src/lib.rs | No startup preference → bounded 8 KiB versioned identity-only metadata, strict fields/canonical identity, pending write and replacement |
| src/server_cache.rs; src/server.rs | UI-supplied identity → typed canonical identity from the opened encrypted cache |
| src/desktop.rs | Open/Sign out had no remembered route → remember successful backend identity; resolve remaining account/local after Sign out; persistence failures remain notices |
| src/gpui_preview.rs | Manual startup choice → restore a locked route once; keyboard/input changes and explicit choices cancel restoration; stale scans cannot restore a removed account |
| docs / PORTING / README / PLAN | 81 BDD headings → 82, including remembered identity, locked startup, missing-target fallback and persistence failures |

- Disposable Rust probes checked six route-resolution cases, real encrypted local
  and cached-server opens, failed-password invariance, unsupported-file preservation,
  pending-file conflicts, oversized settings and unsafe server rejection. Preference
  failures did not turn a successful unlock into an authentication failure. Results:
  checks/active-probe-result.json and checks/active-probe-final.log.
- A parser probe found that Serde's unit Local variant accepted unknown fields.
  Replacing it with an empty struct variant preserved valid JSON and rejected the
  same input. Before/after: checks/active-unknown-check.json and
  checks/active-unknown-fixed.json. No permanent tests were added.
- Actual GPUI on monitor 2 (physical origin 2572,12) restored Alpha locked with a
  blank password. A wrong password left preference bytes unchanged. Opening Beta
  and relaunching restored Beta locked despite Alpha sorting first. Signing out
  Beta selected Alpha locked; signing out Alpha selected the existing local Unlock
  route. Local unlock/relaunch and a missing remembered target also selected local
  Unlock without authenticating automatically.
- After the final input-change subscriptions were built, a separate synthetic
  profile repeated Alpha unlock/Sign out and selected Beta locked. All owned windows
  closed normally with exit zero. Captures: shots/active-startup-locked.png,
  active-beta-relaunch.png, active-after-beta-signout.png,
  active-after-last-signout.png, active-missing-target.png and
  active-input-next-route.png (all under shots/).
- Strict disposable Bun assertions checked metadata-only settings, failed-password
  invariance, final routes/cache removal, probe outcomes, 82 unique BDD headings
  and tags, fenced blocks and local documentation links. Result:
  checks/active-result.json. The 82 headings are acceptance specifications, not 82
  passing end-to-end tests.
- Final gates passed: cargo fmt --all -- --check; cargo test --all-features
  (12 + 10 + 7 existing tests); cargo clippy --all-targets --all-features --
  -D warnings; cargo build; cargo doc --no-deps --all-features. Logs:
  checks/active-{fmt,tests,clippy,all-build,doc}.log. The primary executable's
  --self-test --self-test-pipe passed, including Windows named-pipe transport:
  checks/active-self-check.log. Upstream vendor deprecation/future compatibility
  warnings remain.
- No real online authentication, sync or server mutation was performed. Preference
  failure notices were checked through the actual backend, without a native UI
  filesystem-failure capture. Forced slow-I/O/paste/IME race stress and live SSH
  account switching were not repeated. Input changes are observed; normal typing
  and Sign out were tested with the final bindings.
- Only the last successfully opened identity is remembered. Next account uses
  catalog email/server order; source persistent user ordering, simultaneous unlocked
  sessions, avatars/account limits and SSO/TDE remain unported. A completed auth
  worker can persist its identity before UI cancellation is received; the canceled
  session is still locked. No cache format migration, dependency change or OS
  service modification. The full Bitwarden parity goal remains active.

## Saved personal accounts and guarded switching — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/server_cache.rs | Open by manually supplied identity only → typed metadata catalog with bounded streaming reads, version/email/endpoints/canonical filename checks and per-entry errors |
| src/server.rs | No catalog API → exported SavedAccount/SavedAccounts and metadata-only saved_accounts |
| src/gpui_preview.rs / auth | Manual server/email every time → background saved-account picker, readonly selected identity, local Unlock primary and explicit online alternative |
| src/gpui_preview.rs / session | Lock/Sign out only → guarded Switch accounts, active email/server caption, refreshed catalog after relevant operations and Sign out |
| docs / PORTING / README / PLAN | Account switch UI missing → single-session personal switching and 81 BDD headings; remaining full-source gaps explicit |

- Source account switcher enumerates known, not-logged-out accounts with email and
  server hostname, active status and next-account resolution. Harbor implements
  cache selection and switching through Lock; it does not preserve simultaneous
  unlocked sessions or an active-account preference across launches. It does not
  implement source avatar/account-limit/automatic-next-account routing yet.
- Catalog reads only typed public header metadata and ignores nonce/ciphertext
  values without base64 decoding/decrypting them. Each file is bounded at the
  existing 96 MiB envelope limit, including a capped reader for growth races.
  Listing is not AEAD authentication: actual Cache::open still verifies password,
  endpoint/email and AAD/ciphertext. Bad files produce visible errors without
  discarding valid entries; nonfiles and pending artifacts are not accounts.
- A background worker keeps discovery off the UI thread. Refresh requests coalesce
  while a scan runs, avoiding a missed refresh after cache mutation. Saved selection
  clears credential inputs, prefills readonly identity/environment and makes local
  Unlock the primary action. Online login needs an explicit separate action; no
  failed local unlock fallback was introduced.
- Disposable Rust probes created US/EU caches with the same email and a distinct
  self-hosted account. All three listed deterministically and unlocked independently.
  Cross-server password reuse was rejected. Wrong filename, invalid JSON, unsupported
  version, mismatched endpoint and an oversized file created with set_len produced five errors;
  pending artifacts were ignored. Results: checks/accounts-probe-result.json and
  checks/accounts-probe.log. No persistent tests added.
- Actual GPUI used owned profile
  checks/accounts-ui-d699f881c58c4061b4ff053d329e3372 on the monitor-2 layout
  (physical 2572,12). Selected US, unlocked its cache and copied its synthetic secret;
  Switch accounts hid the session and cleared owned clipboard. Selected EU; US
  password failed, EU password opened only EU data. Confirmed Sign out removed only
  EU cache and the picker refreshed to two entries. Self-hosted cache unlocked
  correctly. Switching during an edited draft was blocked until Cancel/Discard.
- Rebuilt final UI was reopened and the active sidebar showed beta@example.test
  with the self-hosted server while displaying only Hosted vault item. Captures:
  shots/accounts-{picker,us-open,switched-locked,eu-wrong-password,eu-open,
  after-signout,host-open,dirty-switch-blocked,active-identity}.png.
- Encrypted reopen confirmed US/self-hosted remained unlockable with their expected item names, EU was
  no longer unlockable, and the discarded draft did not persist. Strict Bun
  assertions checked catalog outcomes, current canonical identity hashes, exactly
  two remaining caches, clipboard cleanup, no accidental local vault creation,
  81 unique BDD headings/tags, fences and local doc links. Results:
  checks/accounts-native-result.json and checks/accounts-result.json.
- No actual online account/login/sync or server mutation was performed. SSH pending
  cleanup uses the existing Lock path; live SSH switching was not separately tested
  this round. Both owned native windows closed normally with exit zero. No cache
  format/storage migration, dependency change or OS service modification. egui
  retains manual identity entry; full account-policy/runtime/accessibility parity
  remains open.
- Final fmt check, all-feature tests (29), all-target/all-feature clippy -D warnings,
  default build, rustdoc and executable --self-test --self-test-pipe passed. Logs:
  checks/accounts-{fmt,tests,clippy,all-build,doc,self-check}.log. Existing vendor
  warnings remain. Temporary text probes removed; fixture/results retained.
  No permanent test files added, following CLAUDE.md.

## SSH fields, clipboard import and generated OpenSSH keys — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/agent.rs / generate | Internal ed25519:seed string → standard unencrypted OpenSSH Ed25519 private key; legacy loader retained |
| src/agent.rs / public metadata | Separate public/fingerprint computations → shared parse-once metadata projection; public_line remains compatible |
| src/desktop.rs | Public key accessor only → authorized public/fingerprint accessor plus existing wrapper |
| src/gpui_preview.rs / SSH editor | Generic Login controls/manual paste → readonly masked key, Show, validated clipboard import, public/fingerprint and auto-generation for new drafts |
| src/gpui_preview.rs / SSH reader | Public then generic secret block → Private/Public/Fingerprint order with per-field Copy and current-access checks |
| docs / PORTING / README / PLAN | Earlier SSH field scope → source mapping, OpenSSH compatibility limits and 80 BDD headings |

- Source form auto-generates Ed25519 when no initial key exists, displays readonly
  private/public/fingerprint fields and imports from clipboard. Source reader has
  independent private reveal and Copy for all three fields. The native form retains
  its earlier Generate action as a compatibility control; public comments still use
  the item name. Empty Login controls are omitted; earlier nonempty metadata remains.
- Root format finding: earlier generated seeds could sign inside Harbor but were
  not OpenSSH private-key files. New encoding follows the OpenSSH PROTOCOL.key
  container/check integers/private pair/padding, with sensitive intermediate buffers
  zeroized. Existing seed records remain unchanged and accepted by the loader.
  No automatic storage migration or new dependency. Direct legacy private Copy keeps
  its earlier raw representation; only newly generated keys claim OpenSSH format.
- Actual installed ssh-keygen -y and -l -E sha256 accepted five independently
  generated private keys and matched public data/fingerprints. Initial tool calls
  refused fixture files because inherited ACLs were too broad; only these owned
  fixture key files were changed to owner-only ACLs, then checks passed.
  Results: checks/ssh-form-format-result.json and checks/ssh-form-format.log.
- GPUI ran with owned synthetic profile
  checks/ssh-form-ui-26e628e59fb445e784bda89156acd8ec on the monitor-2 layout
  (physical origin 2572,12). New draft showed an automatically generated masked key.
  Imported an independently ssh-keygen-generated key; subsequent invalid clipboard
  import showed an error and preserved the valid key. Scrolled the native drawer to
  Save, then copied private/public/fingerprint and revealed the private value. Lock
  hid the values and cleared the owned copied private key. A second new generated
  SSH key was saved through the UI.
- Captures: shots/ssh-form-{new,invalid-import,editor-bottom,read,revealed,locked,
  generated-read}.png. The first wheel probe used client coordinates for WM_MOUSEWHEEL
  and did not scroll; the corrected probe used screen coordinates and Save was
  reachable. First import clicks missed after text wrapping changed layout; the
  corrected click showed the import/error states and persisted the external key.
- Encrypted reopen and strict Bun assertions check imported key equality, generated
  key format, exact public/fingerprint Copy, private Copy accepted by ssh-keygen,
  owner-clipboard clearing, no plaintext header in the vault, legacy seed loading,
  locked metadata access, 80 unique BDD headings/tags and local docs links. Results:
  checks/ssh-form-roundtrip.log and checks/ssh-form-runtime-result.json.
- RSA/ECDSA/password-encrypted import, SDK normalization and complete native
  keyboard/accessibility/pixel parity remain open. The source opens a password
  prompt for encrypted imports; Harbor explicitly rejects them. No real server,
  remote SSH, OS service change or provider interaction was tested this round.
  Native window closed normally with exit code zero. egui retains its earlier editor.
- Final fmt check, all-feature tests (29), all-target/all-feature clippy -D warnings,
  default build, rustdoc and actual executable --self-test --self-test-pipe passed.
  The diagnostic includes SSH signing/approval/lock races and the isolated native
  pipe, not a remote connection. Logs: checks/ssh-form-{fmt,tests,clippy,all-build,
  doc,self-check}.log. Existing vendor warnings remain. Temporary text probes were
  removed, fixture artifacts/results retained, and no permanent tests added.

## Personal Clone drafts and complete raw-field rekey — 2026-12-06

| Files / field | Previous → current |
|---|---|
| src/desktop.rs | No clone operation → authorized independent draft and save-time source/type/ID/credential checks; original remains unchanged |
| src/server.rs | Normal save encoder only → shared body encoder plus POST clone preparation with fresh account-wrapped item key and recursive cipher-field rekey |
| src/gpui_preview.rs | Edit/New drawer only → Clone action and source-bound draft provenance; Save calls save_clone; reprompt/permission checked while rendering and saving |
| docs / PORTING / PLAN | Clone pending → source-mapped personal Clone behavior and expanded existing AC-vault-clone-start; still 79 BDD headings |

- Source: cipher-form clone initialization sets ID null, key undefined, attachments
  empty and login FIDO2 credentials null; cipher authorization allows readable
  personal clones independently of edit permission. Restricted/Trash/archive and
  organization flows have additional policy. A throwaway Bun harness executed the
  actual original clone-mode block for login/non-login inputs, checking independent
  data, name retention and credential/attachment exclusion.
- Desktop draft generation writes nothing; source verification precedes access.
  Save rejects ID collision, changed type/lifecycle or copied provider credential
  metadata. Local save uses the existing rollback/persistence path. Server save
  sends POST /ciphers and syncs; normal edit retains its existing PUT/revision path.
- Full raw server payload is cloned before known form values are applied, so extra
  URIs/match modes, TOTP, password history, custom and future fields survive. Numeric
  version-prefixed cipher strings are authenticated and encrypted with a fresh key;
  unsupported/malformed strings fail before HTTP, including ambiguous future opaque
  strings shaped like cipher versions. Other opaque values remain unchanged.
  Source attachments/FIDO2 and server ID/revision/permission metadata are removed.
- Throwaway Rust probes passed for five local and five server types. Assertions
  covered new key and source immutability, custom/future encrypted fields and extra
  URI decode with the new key, duplicate-name folder-ID retention, personal read-only
  cloning, reprompt grant/revoke, hidden/clone-denied/restricted/org/archive rejection,
  unsupported encryption, ID collision, trash and locked behavior. Logs:
  checks/clone-probe-final.log and checks/clone-server-result.json. These are pure
  payload and disposable persistence checks; no real HTTP mutation was performed.
- Actual GPUI used owned profile checks/clone-ui-e8908332478146bdae34693696d3a54f
  at physical 2572,12 on the monitor-2 layout. Clone opened a prefilled Secure note
  drawer with original name/folder/multiline notes/favorite. Modified draft Cancel
  displayed Discard confirmation; file bytes stayed identical. Save of a second
  draft created an eleventh item with a new ID and unchanged source. Lock in another
  clone draft left file bytes unchanged and hid the values. Native file load proved
  the saved clone independent and no discarded item persisted.
  Captures: shots/clone-{source-note,note-draft,cancel-guard,note-saved,second-draft,locked}.png.
- Strict Bun assertions checked source block, Rust outcomes, native draft/cancel/Lock
  hashes, 79 unique BDD headings/tags, fences and local doc links:
  checks/clone-result.json and checks/clone-check.log. No permanent tests added.
- No real-server interoperability, org/archive policy parity, OS provider or full
  route/accessibility certification. egui remains a reference without Clone UI.
  No dependency/storage migration or SSH service change. Owned GPUI process closed
  normally with exit code zero. Temporary text probes removed; fixture/results kept.
- Final fmt check, all-feature tests (12 core/cache + 10 desktop + 7 structured =
  29), all-target/all-feature clippy -D warnings, default build and rustdoc passed.
  Actual executable --self-test --self-test-pipe passed the isolated Windows pipe
  diagnostic. Logs: checks/clone-{fmt,tests,clippy,all-build,doc,self-check}.log.
  Existing vendor deprecation warnings remain. No permanent test files were added.

## Secure note fields, multiline area and Copy — 2026-12-05

| Files / field | Previous → current |
|---|---|
| src/gpui_preview.rs / note editor | Generic Login controls → Name, Folder, Notes; nonempty legacy fields remain explicitly labeled |
| src/gpui_preview.rs / shared field and input state | Forced 40px multiline height and mutable row count → component sizing with fixed five-row Notes / three-row SSH input via bounded auto-grow |
| src/gpui_preview.rs / note reader | Empty credential/password placeholder → omitted for normal notes; Copy notes checks current item access and uses owned clipboard cleanup |
| src/egui_reference.rs / note editor and reader | Generic empty username/password/URL controls → note-only fields; legacy values retained; existing Notes copy remains |
| docs / PORTING / PLAN | Generic note UI → source mappings, compatibility limits and 79 BDD headings |

- Reference: cipher-form.component.html only renders login-details for Login;
  additional-options-section.component.html uses Notes textarea rows=5. The source
  cipher-view omits login credentials for notes; additional-options.component.html
  provides readonly Notes and Copy notes. Legacy credential fields are a documented
  Harbor compatibility extension, not a source feature or automatic conversion.
- Initial native capture showed Notes remained 40px tall. Removing the override
  alone still collapsed to one row when set_value recomputed wrapped line count.
  The installed component's bounded auto-grow clamps to the intended row count.
  Final shots/note-final-editor.png shows the five-row area; note-multiline-input.png
  and note-final-saved.png show actual native Enter input and the saved two lines.
- Native runtime used synthetic owned profile
  checks/note-form-ui-b1cab2ef0ec4443fa1146dbc4adaf49a on DISPLAY2. Created a note
  through UI, copied exact LF-separated text, locked, and unlocked the vault.
  Selecting the legacy note and Copy notes returned that note's original two lines.
  Editing then confirming Discard left the encrypted file hash unchanged.
  Captures: shots/note-{copied,locked,legacy-read,legacy-editor,discard-guard,discarded}.png.
- Throwaway Rust load assertions confirmed exact new note text, no fabricated
  username/secret/URI, and unchanged legacy username/private/URL/notes. Strict Bun
  assertions checked copied bytes, owned clipboard clearing on Lock, plaintext
  absence in ciphertext, selection-specific Copy, discard hash, 79 unique tagged
  BDD headings, balanced fences and local doc links. Results: checks/note-result.json,
  checks/note-roundtrip.log and checks/note-check.log. Sending LF as WM_CHAR in the
  first probe did not insert a newline; the final UI check used native Enter keydown.
- egui changes are compile/source checked, not runtime parity-certified this round.
  No real server/account mutation or OS integration was tested. Item reprompt and
  hidden/read-only gates remain in their existing paths; no storage/dependency change.
- Final fmt check, all-feature tests (29), all-target/all-feature clippy with
  -D warnings, default build and rustdoc passed. Logs:
  checks/note-form-{fmt,tests,clippy,all-build,doc}.log. Existing vendor warnings
  remain. Owned native process closed normally with exit zero. Temporary text
  probes were removed, and fixture/capture/results retained. No permanent tests
  were added, following CLAUDE.md.

## Native default and compatible launch boundary — 2026-12-05

| Files / field | Previous → current |
|---|---|
| Cargo.toml / default features and bins | egui default → GPUI default; historical GPUI alias retained, explicit harbor-vault-egui target |
| src/main.rs, src/native_entry.rs, src/gpui_compat.rs | Separate entry handling → shared native dispatch; plain launch opens Harbor Vault GPUI |
| src/egui_reference.rs, src/egui_entry.rs | Previous main moved intact → explicit reference entry and in-process legacy preview renderer |
| src/launch.rs, src/lib.rs, src/self_check.rs | Repeated global argument reads → one OS-string parser and typed PipeCheck before vault startup |
| README / PORTING / docs / PLAN | Previous default and source paths → native commands, explicit reference captures and 78 BDD sections |

- Throwaway Rust/Bun matrix: 29 CLI cases passed, including conflicting/duplicate
  flags, missing screenshot path, ordering, Unicode/spaces and non-Unicode OS paths.
  Cargo metadata confirms the default binary, default GPUI feature and three targets.
  See checks/native-default-parser-result.json. No permanent tests were added.
- Plain cargo build produced all three Windows GUI-subsystem executables. A copied
  primary executable with no options opened an actual Zed::Window titled Harbor
  Vault on DISPLAY2 (physical origin 2572,12; outer 1416x939). Through native input,
  created a disposable vault, saved a secure note, locked and unlocked it. Closing
  and opening the historical GPUI alias unlocked the same existing item on DISPLAY2.
  Screenshots: shots/native-default-{start,saved,locked,reopened,alias-reopened}.png.
- Runtime --help and --self-test --self-test-pipe passed for all three executables;
  the pipe check uses the isolated diagnostic endpoint, not the standard SSH agent.
  All three rejected a simultaneous normal launch with the shared vault lock held.
  Four invalid command combinations in a fresh directory failed before vault IO.
  checks/native-default-runtime-result.json records these results.
- Primary and alias --demo --screenshot paths containing spaces/Thai produced
  inspected 1180x780 reference captures while the real fixture vault was open.
  Its encrypted bytes remained identical. These are egui reference captures,
  not GPUI images. Native screenshots above are separate PrintWindow captures.
- Runtime profile: checks/native-default-ui-f90a8404891d4800ac256e85d47df29e,
  synthetic data only. No real account/server mutation, storage migration,
  dependency addition or OpenSSH service change. No release packaging or
  full route/pixel/accessibility parity claim.
- Final gates passed: fmt check, all-feature tests (12 core/cache + 10 desktop +
  7 structured = 29), all-target/all-feature clippy with -D warnings, default build,
  rustdoc and the core/reference --no-default-features check. Existing vendor
  deprecation warnings remain. Logs: checks/native-default-{fmt,tests,clippy,
  final-build,doc,headless}.log. Strict Bun checks confirmed 78 unique AC headings
  with tags, balanced fences, local docs links and native monitor metadata:
  checks/native-default-docs-result.json. Temporary text probes were removed;
  fixture profiles, captures and result logs remain. Both owned native windows
  were closed normally with exit code zero after verification.

## Bitwarden read-view composition and auth-mode status — 2026-12-05

| Files / field | Previous → current |
|---|---|
| src/structured.rs / readonly projection | Individual editor fields → source-ordered Name, multiline Address, combined Expiration and grouped number display |
| src/gpui_preview.rs, src/main.rs | Reused raw field values in read drawers → separate display/copy values; card brand heading and empty-section behavior follow source |
| Auth mode selection in both renderers | Previous mode's Lock/error/input state could remain → clear stale status and credentials on an actual mode change, retaining worker guards |
| tests/structured.rs | 4 cases → 7 tests, with the ten original pipe cases in one named table and two composition cases |
| docs / PORTING / README | Pending readonly composition → implemented behavior, canonical optional-string limits and 76 BDD sections |

- Source reference: IdentityView::fullName/fullAddressPart2, the actual view
  component's addressFields getter, CardView::expiration, and
  CreditCardNumberPipe::transform/spec. The component copies newline-based
  addressFields; the distinct fullAddressForCopy getter is not used or substituted.
- Read metadata is separate from the six/eighteen editor fields. Empty identity
  groups are omitted. Card heading remains for an empty card; raw empty number
  suppresses its field even though the source formatter returns spaces. Expiration
  has no Copy button, matching the source. Number/SSN/passport reveal state remains
  independent and resets on item navigation/Lock. Permission gates precede projection.
- Ten original pipe examples were table-driven in the existing test file to follow
  the user's anti-sprawl instruction. First compilation failed for the missing APIs
  (checks/read-view-tests-first.log). Final suite: 12 core/cache, 10 desktop and 7
  structured tests, all 29 passed in checks/read-view-tests.log.
- A throwaway Rust probe emitted 80 number, 6 identity and 6 expiry outputs. A Bun
  TypeScript transpiler executed the original source pipe/getters and strictly
  compared all 92 results, including short/invalid numbers, whitespace, missing
  city/postal placeholders and future-century expiry. Result:
  checks/read-view-source-result.json. Missing optional month is canonicalized as
  absent, as the source SDK serializes empty strings; other optional/BOM differences
  are documented in PORTING.md. This is fixture evidence, not all-input parity.
- GPUI native runtime used disposable
  checks/read-view-ui-bd0bbf04540e4d5bad23980d4500b90f. It showed Visa details,
  formatted 4111 groups and 05 / 2028 while Copy returned the original hyphenated
  number. Name copy returned the composed name; Address copy retained all four
  newline-separated lines. Both clipboard outputs were checked against expected
  synthetic values; Lock then cleared the app-owned clipboard.
- Actual screenshots inspected: shots/read-view-{card,card-revealed,identity,
  identity-small,empty-card,hidden,readonly,reprompt}.png. The empty card showed only
  its heading/actions; no false Number or Expiration. The multiline address and
  actions stayed reachable at 1180×680. Startup remained on DISPLAY2 at (2572,12).
  The copied encrypted cache was synthetic; no online sign-in, sync, save or server
  mutation was invoked. SHA-256 proved local vault bytes unchanged after browsing.
- Regression reproduction came from the preceding native session: Local mode still
  showed "Server vault locked" after switching. Both mode callers were traced.
  GPUI now clears the old Lock message in both directions and clears an unsent
  password. Evidence: shots/read-view-{local-locked,mode-to-server,server-locked,
  mode-to-local,unsent-input,mode-input-cleared}.png. egui's matching handler compiles;
  its full native interaction remains unverified.
- Final fmt, all-feature clippy (-D warnings), binary builds, docs and native
  isolated-pipe self-check passed. Logs: checks/read-view-{clippy,build,doc,
  self-check}.log. Existing dependency deprecation/future-compatibility warnings
  remain. Original TypeScript source was not changed; temporary helper sources
  were removed after verification, leaving only owned fixtures/results.
- Still open: full original-runtime/pixel/accessibility parity, live server and
  organization policy, account switching/SSO/other challenges, folders/lifecycle,
  background sync, import/export/Send and OS integration. This completes the
  readonly-composition slice and leaves the complete thread objective active.

## Structured Card and Identity — 2026-12-05

| Files / field | Previous → current |
|---|---|
| src/structured.rs, src/vault.rs / Item::details | General private string → optional typed Card (6 fields) / Identity (18), with zeroizing values; missing field stays legacy |
| src/server.rs | Flattened read-only strings → typed decrypt and per-field encrypted save; unknown raw fields and item keys retained |
| src/desktop.rs | Hidden-value actions cleared the private string → also remove typed details before preparing partial mutations |
| src/gpui_preview.rs, src/main.rs | General editor → grouped type-specific fields, native choices, sensitive reveal and individual copy |
| src/design.rs, Cargo.toml | Missing dropdown glyph → embedded geometric SVG assets; existing transitive chrono is now direct for the UI's current-year input |
| docs, README, PORTING, PLAN | Card/Identity editing gap → implementation and explicit limits; BDD adds 3 sections (74 total) |

- Source: card-details-section, identity form, card/identity view sections,
  CardView::getCardBrandByPatterns and normalizeExpiryYearFormat. Source brand order
  and the unformatted Mastercard requirement are preserved. Expiry normalization
  happens on Save in native; Angular normalizes on each valueChanges event.
- No encrypted envelope version change. Existing local/cache Items without details
  still deserialize, retain the exact opaque private string and show a legacy hint.
  No ambiguous colon/newline conversion occurs. Metadata updates to an old cached
  server item retain its raw card/identity ciphertext; sync before editing its
  structured values. Existing files were not migrated or overwritten.
- Typed details follow the existing conservative viewPassword and item-reprompt
  gates. Redaction drops the complete typed record; hidden editors render empty
  disabled typed controls and allow metadata changes only. Session::prepare_save
  restores old details for validation and preserves their ciphertext. Read-only
  and item verification checks still run before any request.
- Tests first failed with missing structured API in checks/structured-tests-first.log.
  Final all-feature tests passed: 12 core/cache, 10 desktop and 4 structured cases
  (26 total), in checks/structured-tests-final.log. Coverage includes source brand/
  expiry examples, Unicode/newlines, type/size rejection, legacy/typed encrypted
  reopen, new/existing card/identity encryption under per-item keys, unknown payload
  retention, hidden fields, reprompt and old cached metadata edits.
- Native GPUI verification used disposable checks/structured-ui-242f9ead871040fa92b8f6a3047a1e4d.
  Actual forms created a card and identity, saved them, locked and reopened them.
  A throwaway Bun crypto probe decrypted that owned vault and strictly asserted
  every entered field, Visa detection, normalized 28 → 2028 and exact legacy bytes.
  No private value appeared in the encrypted envelope. Runtime summary is in
  checks/structured-runtime.json; snapshots are shots/structured-*.png.
- Native reveal and field copy worked; Lock cleared the value owned by the app's
  clipboard tracking. Native choices show Select, month names, American Express
  and dropdown arrows. Source-style card heading updates with the selected brand.
  The final legacy hint and disabled hidden-value controls were visually inspected.
- A synthetic five-item encrypted server cache unlocked without a network request.
  Hidden card details were redacted; its metadata editor contained empty disabled
  card controls. Read-only identity mutation buttons were disabled. Protected card
  rejected a wrong password and exposed typed values after correct verification.
  No sign-in, sync, save or server mutation was invoked for this fixture.
- Both standard 1400×900 and minimum 1180×680 client sizes were inspected on DISPLAY2
  (outer window at 2572,12). Long identity forms scroll to their actions; navigation
  scrolls to Settings/About at the minimum size. No browser/DOM/axe pass is claimed.
- Final fmt check, all-feature clippy with -D warnings, both binaries, docs and
  native isolated-pipe self-check passed. Logs: checks/structured-{clippy-final,
  build-final,doc,self-check}.log. An initial fmt check found the last added test
  block unformatted; cargo fmt corrected it and the final check passed. Existing
  upstream deprecation/future-compatibility warnings remain.
- egui uses the typed core and updated form/detail code and compiles. Its complete
  native form interaction was not verified in this slice. Remaining source visual
  work includes composed identity full name/address, combined card expiration and
  card-number grouping. Live server/organization policy, all other parity gaps and
  the complete thread objective remain open. No commit/push or remote mutation.

## GPUI SSH transport and native approval — 2026-12-05

- Ported the existing SSH core into GPUI Settings and a gpui-component modal,
  based on desktop ssh-agent.service and approve-ssh-request. Added generation,
  public-key display/copy, explicit session-only enable/disable and listener status.
  The prompt identifies the key, digest and host binding; requesting process is
  explicitly unknown. Every signature requires approval within 60 seconds.
- DesktopVault exports only valid active Ed25519 keys with unprompted private-value
  permission. Drawer verification never grants agent access. Worker start, Lock,
  disable and close invalidate generation, clear keys and drop queued approvals.
  The core rechecks generation after receiving approval, before signing.
- First native reproduction found an invisible modal: Root stores dialog state
  but requires the app to render Root::render_dialog_layer. Added the layer in
  VaultUi::render and repeated the same OpenSSH request successfully.
- Actual standard Windows endpoint `\\.\pipe\openssh-ssh-agent` was tested with
  Windows OpenSSH and a disposable GPUI-created vault/key. `ssh-add -L` returned
  exactly the generated public key. `ssh-keygen -Y sign` after Approve once exited
  0, and `-Y verify` returned a Good file signature and exited 0. No remote SSH
  server, account, authorized_keys or service setting was changed.
- Separate requests after Decline, 60-second expiry, Ctrl+L during approval and
  window close all failed with no signature file. Locked listing returned no
  identities (exit 1); disabling on the locked form and closing the app released
  the endpoint (ssh-add exit 2). The Windows ssh-agent service remained Stopped.
- Screenshots: shots/ssh-{new-editor,saved,public-details,settings,listening,
  approval,approved,declined,locked,disabled-locked,expired,closing-pending}.png.
  The native window was on DISPLAY2 at physical (2572,12), size 1416x939.
  Runtime outputs are in checks/gpui-ssh-ui-38f8f9a1d188410ea68809f710e2dc44;
  checks/gpui-ssh-runtime.json summarizes strict assertions over those artifacts.
- Tests first failed for the missing export APIs (checks/gpui-ssh-tests-first.log).
  Final 10 core/cache plus 9 desktop tests passed, including cached SSH permission
  isolation after a drawer grant. Build, fmt, all-feature clippy with -D warnings,
  docs and isolated-pipe native self-check passed in checks/gpui-ssh-*.log.
  Existing upstream dependency warnings remain.
- Still open: remote SSH authentication, Unix transport runtime, original app
  parity, requesting process identity, forwarding, remembered approvals, RSA/ECDSA,
  encrypted key import, SSH-triggered unlock and protected-key signing flow.
  Also unchanged: the wider docs gaps including organizations/SSO/Send/import-export
  and OS passkey integration. This is not a complete Bitwarden Desktop port.

## Item reprompt and server permission gates — 2026-12-05

- Source reference: desktop viewCipher/editCipher/passwordReprompt, shared
  PasswordRepromptService and PasswordRepromptComponent::proofOfDecryption.
  Added typed ItemAccess and a local master-password proof against the cache key.
  The grant belongs to one item's drawer and is never serialized. Selection,
  sync, Lock and cached-session restore clear it; unsupported policy stays denied.
- Both renderers now consume redacted Session::display_contents. Private-value
  reveal/copy and editing honor viewPassword/edit. A partial edit preserves hidden
  password/SSH ciphertext. Protocol preparation now authorizes before every HTTP
  mutation, fixing the previous trash path that preceded the read-only check.
- Reprompt KDF work runs off the UI thread. Cancel discards late worker grants;
  protected drafts stay hidden if verification has been revoked. Protected SSH
  keys are excluded from egui agent state even after a drawer grant, and worker
  transitions invalidate its pending approvals. Full SSH reprompt is still pending.
- Five new core characterization tests first failed with missing APIs in
  checks/reprompt-tests-first.log. All 10 core/cache tests and 8 integration tests
  passed in checks/reprompt-tests.log: wrong/correct password, item isolation,
  unknown/hidden policies, pre-request read-only rejection, hidden ciphertext
  preservation and non-persistence of grants. No network is used by these tests.
- Final fmt, all-feature clippy (-D warnings) and both builds passed. Existing
  native self-check also passed with --self-test-pipe, including a real Windows
  named-pipe connection on an isolated harbor-self-check-PID endpoint. This does
  not certify the standard OpenSSH pipe or remote SSH authentication. Logs:
  checks/reprompt-{clippy,build,self-check}.log. Existing dependency warnings remain.
- Native GPUI runtime used a disposable cache with four synthetic records. It
  showed the prompt before details, rejected a wrong password, accepted the
  correct one, required verification again after switching items, discarded a
  cancelled in-flight proof, disabled hidden-value controls, and disabled read-only
  mutation controls. A hidden-value editor exposed metadata with its secret input
  disabled. Screenshots: shots/reprompt-*.png. No save/sync/server call was made.
- A misleading network-uncertainty suffix observed on local proof failure was
  removed; final screenshot reprompt-wrong-password.png shows only the password
  error. Disabled actions were made visibly dimmed.
- egui's updated caller/forms compile and use the same tested core. Its full native
  reprompt interaction and live server policy behavior are not claimed as runtime
  passes. No-master-password/SSO verification is not enabled. General egui draft
  navigation guards, organization-derived permissions, TOTP, multi-account and
  other remaining docs requirements stay open.
- No cache/vault format change. The native preview process was closed; its owned
  checks/reprompt-ui-e919c7b1d716463ebbb165e1ab63642c directory contains synthetic
  verification data and a copied binary. Temporary helper sources were removed.
- Strict Bun assertions passed for the docs index/backlinks, local file links,
  FR tags and 68 unique AC sections; the 10 native screenshot artifacts exist and
  were inspected. Read-only protocol tests use pure prepare_save, so a future
  failing authorization check cannot accidentally send a network request.

## Encrypted server snapshots and local unlock — 2026-12-05

- Added a separate versioned AES-256-GCM cache under harbor.accounts, keyed by a
  hash of normalized endpoint/email identity. Cache material is prepared only
  after successful online authentication/challenges and initial sync. Metadata
  is authenticated; tokens/account key/item data are encrypted. Account PBKDF2 or
  Argon2 settings are retained and the cache key has its own HMAC purpose.
- Both UIs now offer explicit Unlock saved vault without a network request; Lock
  keeps the cache and clears the open session; confirmed Sign out removes only
  the active account's cache/pending file. First online operation after cached
  unlock refreshes the token; successful refresh/sync persists the new snapshot.
- Tests first failed with the missing cache API in checks/cache-tests-first.log.
  Five cache tests now pass: encrypted persistence/update, wrong-password/tamper/
  environment isolation, Argon2 and KDF bounds, interrupted writes, and actual
  DesktopVault cached unlock/permission masking/Lock/Sign out/account isolation.
  Logs: checks/cache-tests-focused.log. Existing 8 integration tests also passed
  in checks/cache-tests.log. No live server is used by these tests.
- Final fmt, all-feature clippy (-D warnings), both builds and existing native
  self-check passed; see checks/cache-{clippy,build,self-check}.log. Dependency
  deprecation and proc-macro-error2 future-compatibility warnings remain.
  The last build also reported Windows error 32 while finalizing its incremental
  cache directory; it still exited 0 and produced both binaries. That compilation's
  incremental cache cannot be reused by the next build.
- egui sample/screenshot modes cannot authenticate or write account cache; both
  the form and its handler reject that path because previews do not acquire the
  portable vault writer lock.
- A throwaway fixture binary reused the current cache/server source to prepare
  synthetic encrypted data; no production bypass or fixture flag was added.
  The real GPUI executable opened that cache, locked without deleting it,
  reopened it, cancelled Sign out (1 file retained), then confirmed Sign out
  (0 files). See checks/cache-ui-result.json and shots/cache-gpui-*.png.
- egui displayed the new form and dispatched cached unlock validation; its
  automated text input was inconclusive, so the full egui cached-unlock UI flow
  is not claimed as a runtime pass. Its caller compiles and uses the same Session
  API as GPUI. No live account, TOTP challenge, token rotation or network outage
  was tested in this pass; BDD records those remaining checks.
- This changes only server cache persistence. Existing harbor.vault files are
  untouched. Offline write queues, PIN/biometrics, automatic account selection,
  account switch UI, SSO, organizations and other full-parity work remain open.
- The 65 AC sections, FR tags, docs index/backlinks and local file links passed
  throwaway Bun strict assertions. Temporary edit/assertion/input/fixture source
  scripts were removed. Automatic approval review rejected deleting the owned
  checks/cache-native-fixture.exe with "blocked by policy"; the compiled fixture
  and checks/cache-ui-7dae1f7df1774cacafd62ba167ab0a46 preview directory remain.
  Preview processes are closed; their files contain synthetic test data only.

## Bitwarden native design alignment — 2026-12-05

- References: official Bitwarden design-update screenshots and the supplied
  desktop/shared component source. `docs/9-design.md` records exact tokens,
  source paths, screen inventory and deliberate layout differences.
- `src/design.rs` replaces separate green palettes with shared navy/blue/light
  tokens and embedded Inter. GPUI uses focusable component Buttons, a vault table,
  right drawer, centered auth and Generator/Settings/About. egui retains SSH
  integrations with matching styles, a table/drawer and scrollable forms/settings.
- Final fmt check, all-feature clippy (`-D warnings`), all-feature build and
  `cargo doc --no-deps --all-features` passed. Existing 8 integration tests passed;
  no persistent tests were added. Logs: checks/design-{build,clippy,tests,doc}.log.
- Throwaway Bun strict assertions passed for all 10 docs pages, relative links,
  FR tags, 60 unique AC sections, embedded TrueType header and OFL license.
  The new five AC sections include outlines; this count is not 60 runtime passes.
- A disposable vault was created, saved, reopened and favorited through GPUI.
  Inspected auth, empty table, saved table, details, editor, no-results and tools
  screenshots in shots/design-gpui-*.png; no user account or vault was used.
- Native Windows reported both final binaries on `\\.\DISPLAY2`. The GPUI
  minimum-size editor scrolled to visible Save/Cancel at 1180x680; see
  shots/design-gpui-small-editor-scrolled.png. Navigation has its own scroll area.
- A GPUI hover-style panic found during the first runtime check was fixed by
  letting Button own hover behavior and using ButtonCustomVariant for navigation.
  Reopening the vault and navigating the tools no longer panicked.
- Native Tab/Enter probes produced visible focus and opened a table item's drawer;
  this is not a complete accessibility audit. There is no DOM for Playwright/axe.
- egui demo screenshots cover table/details, Generator, Integrations and About.
  Automated wheel delivery to egui was inconclusive, so scrolling there is not
  recorded as a runtime pass; source uses ScrollArea and the editor uses vscroll.
  Live server challenges and SSH approval were not exercised in this visual pass.
- Full route/pixel parity, SSO, Send, import/export, organizations and OS provider
  integration remain pending. Existing vendor deprecation/future-compat warnings
  remain. UI changes do not modify the vault format or migrate user data.
- Throwaway edit/assertion/input scripts were removed. Automatic approval review
  rejected cleanup of checks/design-native-e557f84f2ea04a6da8cce651a0b4c480
  with "blocked by policy"; that directory retains only the owned preview binary,
  disposable encrypted test vault/lock and stderr log. No preview process remains.

## Startup on monitor 2 — 2026-12-05

- Both native entry points now call the shared Windows placement helper. Device
  `\\.\DISPLAY2` is selected by name, with primary-monitor fallback. On this
  machine DISPLAY2 is enumerated before DISPLAY1; positional list indexing would
  therefore select the wrong monitor.
- `cargo build --all-features --bins`, all-feature clippy with `-D warnings`,
  formatting and the existing 8 integration tests passed. Logs: checks/monitor-*.
- A throwaway Bun assertion compiled the actual Rust centering function and
  checked portrait monitor 2, negative origins, primary geometry and oversized
  windows. The temporary probe was removed. Physical unplug/fallback was not run.
- Runtime verification passed for both applications. Windows reported each on
  `\\.\DISPLAY2`, with window rectangle [2682,72,3878,891] fully inside working
  area [2560,-774,4000,1738]. Evidence: checks/monitor-runtime.json and visually
  inspected shots/monitor-gpui.png, shots/monitor-egui.png. egui used --demo;
  GPUI remained on the locked startup form. No real credentials were entered.
- Both test windows closed normally. No monitor layout or user vault was changed.

## GPUI real personal-vault port — 2026-12-05

Replaced the sample-only GPUI state with the shared Rust vault/server core. Added
native create/unlock and server credential forms, item editing, metadata search,
favorites, trash/restore, worker IO, draft guards, Ctrl/Cmd+L and inactivity lock.
The egui binary remains the default. Details and source mappings: PORTING.md.

Verified:
- Five original filter cases were translated before implementing desktop.rs;
  the initial test invocation failed because the shared library did not yet exist
  (`checks/gpui-port-tests-first.log`).
- `cargo test --all-features`: 8 integration tests passed, including 3 tests of
  actual isolated encrypted persistence, wrong password, retained pending data,
  failed-save rollback and exclusion of a second writer. No real vault was used.
- Throwaway Bun `node:assert/strict` differential check: 160 matching decisions
  between the original TypeScript createFilterFunction body and compiled Rust
  Filter::matches, over five item types, favorite/deleted flags and eight filters.
  The adapter supplies the original helper results for plain personal CipherViews;
  it does not simulate the SDK, organization scopes or search service. Removed
  the temporary probe after running it. Full original Jest suite was not run.
- `cargo clippy --all-targets --all-features -- -D warnings`: passed.
- `cargo build --all-features --bins`: passed for both binaries. Rebuilt GPUI
  after aligning native input controls to the app's light theme.
- Existing `harbor-vault.exe --self-test` run with Start-Process -Wait: exit 0;
  server KDF/cipher/sync, permission/reprompt gates, encrypted persistence, passkey
  crypto and SSH approval/signature/framing checks passed. OS transport test was
  explicitly not run. See checks/gpui-port-self-test.log.
- Runtime UI checks use copied executables in separate checks/ directories, whose
  local-vault paths cannot overlap the normal target/debug/harbor.vault.
- On the final native Windows build, automated input created an actual encrypted
  disposable vault and saved a login. Visually inspected screenshots confirm the
  dirty-draft navigation guard, persisted item after lock/reopen, favorites,
  trash/restore and reveal/hide. The lock screen hides item data. Evidence:
  shots/gpui-port-{auth,saved,draft-guard,locked,favorites,trash,reveal}.png.
- A final Bun assertion verified the UI-generated file is a version-1 encrypted
  envelope containing none of the disposable plaintext values; 23 docs links
  resolve. The scripted local fixture was removed afterward. A vault left by an
  earlier interrupted launch in checks/gpui-automated was preserved.
- The initial two UI launches exited between shell calls before complete scripted
  checks. Holding the final launcher alive until the app exited let the full local
  UI checks run. Runtime checks did not use the normal portable-vault directory.
- The final CloseMainWindow probe exceeded its 5-second wait; the retained launcher
  then returned exit 0 with no application stderr. Shutdown latency needs further
  observation; this is not evidence of immediate shutdown on every machine.

Remaining limits: no live server login/TOTP/CRUD test or production mutation;
no original installed-app comparison, OS integration or accessibility acceptance.
In-flight writes can finish after UI lock/cancel; late results cannot reopen it.
Server reprompt is blocked until implemented, rather than silently bypassed.
Vendored dependency warnings and proc-macro-error2's future-incompatibility warning
remain upstream limitations. See checks/gpui-port-{build,tests,clippy}.log.

## GPUI native preview — 2026-12-05

- Added optional `gpui-preview` feature and separate `harbor-vault-gpui` binary
  using the published GPUI 0.2.2 crate. `harbor-vault` remains the default binary.
- The preview contains four in-memory samples, category/favorites filters, item
  selection, reveal/hide, favorite toggling and a lock/reopen screen. It does not
  read vault files, connect to accounts, or expose an SSH endpoint.
- `cargo build --features gpui-preview --bin harbor-vault-gpui` passed on Windows
  x86-64 with Rust 1.99.1 (first build: 4m 16s).
- `cargo fmt --check` passed.
- `cargo clippy --all-targets --all-features -- -D warnings` passed; output is in
  `checks/gpui-clippy.log`. Vendored dependencies still emit upstream warnings;
  Cargo also reports future incompatibility in proc-macro-error2 2.0.1.
- `cargo test --all-features` passed with zero tests in both binaries; output is
  in `checks/gpui-test.log`. No persistent test cases were added.
- A throwaway Bun `node:assert/strict` check compiled the actual Rust model and
  checked visible item counts for all five filters and favorite removal. Passed;
  its temporary files were removed.
- Opened the Windows executable normally and visually inspected the captured
  `shots/gpui-library.png` (1196 x 811 including window borders). The sidebar,
  sample list and selected-item details render successfully.
- The initial hidden launch did not expose an app window and was terminated.
  Normal launch displayed the window. It exited before the subsequent automated
  click probe, so that probe did not verify reveal/favorite/lock interactions.
- This is a framework preview, not a full UI migration or proof of vault/security,
  accessibility, other-platform, live-server, or original-client parity.

## Business-flow BDD before native edits — 2026-12-05

Inspected the original Desktop entry/main/routes, shared redirect/login logic, active-account switching, vault actions, settings, Send/import/export/generator, SSH, FIDO2 UI, clipboard, power and window services. Wrote app/docs/ first: nine Thai pages, 23 capability mappings and 53 Given/When/Then scenarios, with original source symbols, native gaps and open runtime questions. These are acceptance specifications, not 53 executed tests.

Then changed only session-related native copy in src/main.rs: server header action Lock vault → End server session; added a sign-in-again notice for ending a session or five minutes of inactivity; completion status now states that the server session was cleared on this device. Local vault copy remains Lock vault. No protocol, persistent storage, migration or remote account changes.

Verification this round:
- rebuild_check returned build passed and app-screenshot passed (1180×780).
- Rebuilt target/debug/harbor-vault.exe timestamp is later than the edited main.rs timestamp.
- Inspected checks/round-0/screenshot.png: new session notice is readable on the server welcome screen.
- Read-only node:assert/strict checks through the available JS REPL passed: nine pages, one H1 per page, back-links/index coverage, all relative file links exist, all 53 scenarios reference an existing FR.
- Standalone cargo fmt --check was refused by build_command_run: “MCP tool call requires approval, but approval policy is never.” Direct shell launch also failed with Access is denied before running Cargo. Standalone fmt/clippy/test/--self-test and a Bun-launched assertion check were therefore not executed this round; previous successful runs below are historical, not fresh results.
- Git status could not run through the command tool for the same approval restriction; the prior handoff identifies this folder as not a Git repository. No .git path was read or changed.

Remaining limits: no original runtime available, no live account tests or remote writes, and no OS provider/SSH transport validation. rebuild_check says mechanics comparison is incomplete: no runtime measurement against mechanics.json, with 17 estimated values. Build and screenshot success do not establish behavioral parity.


## Deep-mode follow-up — 2026-12-05

`cargo build --offline` completed successfully (exit 0, dev profile). Only MECHANICS.md and this verification note changed; application code was not changed because native analysis returned no rules or function addresses. No runtime tests were repeated for this documentation-only update. The attempted native string search and pseudocode both rejected the selected installer text target. Original executable comparison remains blocked.

## Passed

- Native cargo build, Rust 1.99.1 toolchain, Windows x86-64.
- cargo clippy --all-targets --all-features -- -D warnings.
- cargo test completes; there are no Cargo unit tests. This is not the evidence for cryptographic behavior.
- Executable screenshots draw a nonblank 1180×780 native window and exit. Both welcome and explicitly labelled sample library pictures were visually inspected.
- Craft Anything rebuild_check reports build and app screenshot passed.
- Diagnostic core assertions cover authenticated encryption round-trip, on-disk save/overwrite/reopen, wrong password, ciphertext tampering, passkey RP/exclusion/counter/ES256 signature, SSH identities/signature/explicit approval/lock race/malformed payloads and host binding tamper/forwarding rejection. See checks/self-test.log for the latest execution.

## Failed / not verified

The added Windows named-pipe transport test failed with:

    Error: Connect diagnostic Windows named pipe
    Caused by:
        Access is denied. (os error 5)

The failure occurs after the pipe server is created. The cause is not yet proven to be sandbox policy versus access control. No permission escalation or weakened pipe ACL was used. The original failing OS test remains available with:

    target/debug/harbor-vault --self-test --self-test-pipe

Core checks run separately with --self-test and include framed transport through an in-memory duplex stream. Passing those does not establish actual Windows OpenSSH compatibility. macOS socket execution, real SSH server authentication, forwarding and process identification have not been validated.

Passkey OS registration and website sign-in are not implemented. No Windows provider or macOS extension has been installed or tested. The ES256 core has only a diagnostic caller.

No server, login, remote sync or original executable was supplied as a runnable reference. UI equivalence and complete behavior parity remain unverified. Card/identity data uses generic fields instead of all original structured fields.

Craft Anything explicitly reports mechanics comparison incomplete: the sheet is readable but no runtime measurements against those values were made, and another builder turn cannot resolve that comparison from current reference evidence. Do not treat a readable mechanics sheet or its source literals as proof.

A Bun-launched child-process check was denied by the environment (uv_spawn EPERM); running the executable directly works. Bun strict assertions can inspect the resulting log and artifacts without creating a child process.

## Server account implementation — 2026-12-05

Changed Cargo.toml/Cargo.lock and added server.rs plus eight unmodified vendored RustCrypto packages. main.rs now exposes cloud/self-hosted account login, cancellable worker tasks, sync, server saves and session clearing; vault.rs adds memory-only server data and equality; self_check.rs calls server diagnostics. README/QUESTIONS/PLAN/MECHANICS describe the current support boundary.

Verified on this checkout:
- cargo fmt and cargo clippy --offline --all-targets --all-features -- -D warnings: exit 0. Vendored dependencies emit upstream deprecation/check-cfg warnings; no application lint errors.
- cargo test --offline: exit 0; the crate has zero unit tests. Meaningful behavior checks run through the existing --self-test diagnostic.
- cargo build --offline: exit 0, rebuilt target/debug/harbor-vault.exe.
- target/debug/harbor-vault.exe --self-test: exit 0 (checks/server-self-test.log); independent crypto vectors, tamper rejection, URL rules, per-item key/folder decoding and atomic sync decode failure, plus existing vault/passkey/SSH diagnostics.
- Throwaway Bun node:assert/strict script: independent PBKDF2/auth hash/AES-CBC/HMAC vectors passed; script removed.
- rebuild_check: build passed; screenshot passed, 1180x780. Screenshot inspected at ../checks/round-0/screenshot.png. Mechanics sheet readable but runtime comparison remains incomplete.

Not verified: live cloud or self-hosted login, token refresh, remote CRUD, server certificate/proxy environments, actual TOTP challenge, and original runtime equivalence. No account credentials were supplied and no production server was contacted. The saved server path is implemented rather than a mock, but should not be described as proven end-to-end. OS passkey providers and the previously failed Windows SSH pipe remain unchanged and incomplete.
# Existing custom-field detail view — 2026-12-06

| File / field | Previous → current |
|---|---|
| src/custom_fields.rs; src/lib.rs | absent → zeroizing read model, explicit wire types, exact Boolean rule and 27 source linked labels |
| src/server.rs; src/desktop.rs | raw-only preservation → authenticated custom-field reads, forbidden Hidden values omitted before decrypt, corrupt known fields reported; no payload/local-format writes added |
| src/gpui_preview.rs | no detail section → ordered cards, multiline Text, masked monospace Hidden with independent Show/Hide/Copy, readonly Checkbox, Linked labels, empty/unsupported rows; existing clipboard preferences reused; reveal reset on selection/session/job return |
| src/egui_reference.rs | absent → corresponding read-only section, reveal reset on refresh/selection/Lock; compiled but custom-field runtime not certified |
| README.md; PORTING.md; PLAN.md; docs/0,3,4,6,9 | missing custom-field read status → source mapping, scoped requirements/design and AC-custom-fields-view |

Disposable source/private-encryption probe passed 270 linked-label combinations
derived from original enums/decorators/English locale, seven type cases and nine
Boolean values. It checked ordered/multiline/empty reads, Hidden restriction
(including corrupt ciphertext that must never be read), item reprompt/revocation,
unchanged fields on metadata Save, fresh clone key/decrypt with unknown properties
retained, explicit corrupt-known/invalid-list errors and encrypted cache reopen.
No live server request was made. Core evidence:
`checks/custom-fields-core-result.json`, `custom-fields-core.log`,
`custom-fields-source-cases.json`.

Native GPUI PID 102864 exited 0 after normal 1280×900 and minimum 1196×719 drawer
checks: Text line breaks, Boolean true/uppercase-false, Login/Card/Identity Linked
labels, empty rows/unsupported notice, Hidden Show/Copy, restricted Hidden without
actions, proof dialog, Lock/unlock and masked reopen. A first clipboard-owner
assertion could not identify GPUI's owner; it did not inspect contents or count
as a pass. Immediate equality checks after intentional fixture Copy passed.
An initial minimum-size row click used the earlier row position; it did nothing,
then the observed row position was used successfully.

After adding reset on job/display refresh, final gates passed: fmt, 29 existing
tests, all-target/all-feature Clippy with warnings denied, all binaries, rustdoc,
and Windows named-pipe self-check. Vendor deprecations/future-compat notices and
an incremental-cache sharing notice remain outside own-source warnings.
Final GPUI PID 122148 exited 0 after exact final executable checks at minimum:
Text/Hidden/Checkbox, intentional Hidden Copy equality, restricted Hidden, native
master-password proof, masked verified fields and Lock. Both fixture cache files
remain byte-identical to their encrypted baseline; final profile EXE hash matches
`target/debug/harbor-vault.exe`. Source reset checks also confirm no forced monitor2.

Evidence: `checks/custom-fields-result.json`, `custom-fields-native-baseline.json`,
`custom-fields-{fmt,tests,clippy,build,doc,self-check}.log`, and
`shots/custom-fields-*.png`. 117 unique BDD headings and 35 local links checked;
these are specification counts, not passed E2E counts. Temporary probe sources
removed; fixture profiles, executable artifacts and evidence retained.

Still pending: custom-field add/edit/delete/reorder and local format, hidden count/
coloring, organization events, complete keyboard/a11y/pixel/runtime parity and
live-server verification. The full Desktop port remains in progress.

## TDE master-password alternative — 2026-12-07

`checks/tde-choice-20261207/result.json` passes six source route/capability vectors
executed from SsoComponent and LoginDecryptionOptionsComponent method bodies,
five malformed payloads, expiry/Cancel and Key Connector guards. A throwaway
adapter seeds only an owned authenticated grant: actual public Desktop choice,
wrong-password retry, unchanged deadline, original-key personal-item HTTPS Sync,
cache commit and correct/wrong offline unlock are exercised. Before explicit
choice no vault/cache is exposed. Fixture records one Sync and one helper setup
request; no live account, browser, user window or OS trust was operated.

GPUI now offers Use master password on Device approval only for authenticated
`hasMasterPassword=true`, using the existing worker/fresh-field/focus path.
This continuation has no native UI runtime/pixel/physical/a11y evidence; prior
SSO runtime evidence predates this button. Device/admin approval, remembered trust,
JIT, Key Connector and the broader goal remain incomplete.

All five final gates pass: fmt, strict all-target/all-feature clippy, 29 existing
tests, all-bin build and rustdoc. Eight owned helper sources were hashed/removed,
the fake server stopped, and final production hashes match the probe sources.
`checks/tde-choice-result.json` consolidates this checkpoint. Existing vendor
deprecation/cfg and proc-macro-error2 future-compatibility warnings remain.

Retraction check: existing encrypted Item Send still decodes, but Desktop link, edit
and auth-removal routes all reject with Vault item sharing is disabled (3/3).
Endpoint for the check was closed loopback; no network request was needed.
Result: target/send-ui-check-20261209/no-share-check/result.json.
Retraction passed all-target/all-feature Clippy and harbor-vault-gpui shipping build;
the new build is target/debug/harbor-vault-gpui.exe. No vault/account data was deleted.
