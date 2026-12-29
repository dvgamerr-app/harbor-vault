# Native desktop parity — in progress

## ข้อกำหนดจากเจ้าของ 2026-12-28

- ใช้ลิงก์ `bitwarden://` เท่านั้น ไม่ใช้ชื่ออื่นเช่น `harborvault://`
- ต้องเข้ากันได้กับ Bitwarden 100%
- เหตุผลทางเทคนิค: หน้า `duo-redirect-connector.html` ของ server กำหนด
  `bitwarden://duo-callback` ตายตัวสำหรับ client `desktop` แอปส่งชื่ออื่นไปแทนไม่ได้
- สถานะ: `src/duo.rs` ลงทะเบียนลิงก์เฉพาะตอนรอ Duo และคืนค่าเดิมหลังจบ
  ยังไม่ได้ลองกับ Duo จริง และล็อกอินด้วย Duo ไม่ได้ขณะแอปอื่น เช่น Bitwarden จาก Store
  ถือลิงก์นี้อยู่

## สถานะ 2026-12-23

แทนข้อความ "ยังขาด/ยังไม่แก้" ในบันทึกเก่าด้านล่างเฉพาะรายการนี้; รายละเอียดและ
ข้อจำกัดการตรวจอยู่ใน [VERIFICATION.md](VERIFICATION.md#desktop-parity-follow-up--2026-12-23).

- เพิ่มแล้ว: SSH RSA/ECDSA และ passphrase import, session timeout ครบชนิดรวม policy,
  WebAuthn two-step, email forwarders, organization generator policy, push,
  server import/ZIP/account-restricted export, PIN/Windows Hello unlock,
  Windows tray และ start at login
- แก้แล้ว: held Lock หลัง restart/rebind ถูก relock
- นอก scope/เลื่อน: PAM/access request, manual key rotation, V1 → V2 auto-upgrade,
  autotype และ global shortcut ของ autotype
- เพิ่ม 2026-12-29: import ตรงจาก 1Password/LastPass/Keeper, KeePass แบบ Twofish, รายงานวินิจฉัย
- เพิ่ม 2026-12-29: Enter/ลูกศรจากช่องค้นหา, หน้าปุ่มลัด (F1), Ctrl+Alt+H เรียกแอปจากโปรแกรมอื่น (ปิดไว้ก่อน),
  ตั้ง TOTP จากภาพ QR, หน้า Password health และสำรองคลังในเครื่องรายวัน (เฉพาะ local vault)
- เจ้าของตัดออก 2026-12-29 ไม่ต้องทำและไม่ต้องเสนออีก: หน้าจอแบบขวาไปซ้าย (เช่น ภาษาอาหรับ),
  การเชื่อมกับ DuckDuckGo, import ตรงจากเบราว์เซอร์ในเครื่อง (ใช้ไฟล์ export แทน)
- installer: NSIS แบบไม่ลงนาม ต่อผู้ใช้ (`installer/`)
- รอเจ้าของ: signing certificate, ชื่อแอป, website passkey provider, ทดสอบ macOS, บัญชีทดสอบ
  Bitwarden cloud และ SSO

Current follow-up: preserve the newly added Add account/region preference restore,
but report read errors in both callers instead of converting them through .ok().
Invalid settings leave the app usable with empty/default choices and a notice;
the existing guarded save still retains the damaged/pending files. Verify with
cargo check --all-targets --all-features --locked --offline; no executable build.

Resumed checkpoint, 2026-12-09 18:50: user cleared the game/file-lock blocker.
Main executable replacement access succeeded; cargo build --bin harbor-vault
--locked --offline completed. target/debug/harbor-vault.exe now has timestamp
18:50:37 and size 105939456 bytes. The historical locked-build notes below are
superseded. No normal application launch or user monitor acceptance was performed.

Latest user instruction, 2026-12-09: skip executable builds and continue coding;
use cargo check instead. The main executable lock is not a coding blocker.

Current change: sign-in preference failures must be visible and must not overwrite
corrupt or pending settings. login_prefs.rs now returns Result<Option<_>> and uses
exclusive pending creation/flush/rename; both GPUI load callers report failures.
Validation: cargo check --all-targets --all-features --locked --offline passed.
No executable build or runtime acceptance is claimed for this change.

Scope correction from user, 2026-12-09

Do not implement or re-add sharing stored vault items/credentials with other people.
The added Share via link UI, item-creation API and feature-flag loader were removed.
Item Send copy/edit/remove-auth are denied; existing Item Sends are delete-only.
Focus on vault/login and remembered window geometry. This user scope overrides
prototype Item Share requirements and all historical parity backlogs below.

Current priority after user feedback, 2026-12-09

Latest diagnosis: Windows Restart Manager identifies UAGame.exe (PID 191368,
parent GameLoader.exe PID 190012) as holding the main executable. No harbor
process is running. Do not repeatedly rebuild or terminate the unrelated process.
The main executable is still the 12:05:48 build; the GPUI alias is built at 13:52:56.
Current settings record DISPLAY1 (1112,349,1196,832). The cause of the monitor
change is not established; file locking alone does not explain window placement.

Stop expanding disposable native harnesses. Finish the current runnable desktop
checkpoint and verify the user's monitor restore against the actual executable.
The user's `cargo run` opened target/debug/harbor-vault.exe (built 12:05:48).
Read-only Win32 inspection of that process found DISPLAY2 at x=2581, y=171,
w=1196, h=868; the shared window-settings file matches all four values.
Do not close the user's live window or launch another normal instance.
The owned Send callback check now passes 16 assertions over 10 loopback requests
and one file upload. Monitor close/reopen acceptance awaits the user's result;
the executable identity and current persistence are now known.

Native Send page — core flows implemented and checked, 2026-12-09

1. server/sends.rs / desktop.rs — account-resolved recipient link in a zeroizing
   value; source US/EU/self-hosted URL mapping, key in fragment, no query secrets.
2. gpui_send.rs / gpui_send_form.rs — Bitwarden name/deletion/options list, filters,
   search, drawer, Text/File forms, source policy/auth/date/count controls, picker,
   copy, confirmed delete/remove-auth and dirty guards.
3. gpui_preview.rs — native navigation, worker dispatch/results, account/generation
   binding, Lock/reset, progress and close-waits-for-upload/cleanup behavior.
4. Owned rendered Button callbacks, typed Input/Select/file hooks: Text/File create,
   edit preserving password, copy link, confirmed auth removal/delete, dirty/discard
   and stale callbacks after discard/Lock passed. Evidence: target/send-ui-check-20261209/result.json.
   Physical input, native file picker, all policy/error paths and full design remain unverified.
   No permanent test cases. Missing checks/ is historical evidence only.

Source Desktop copies recipient links and opens sender drawers; a separate native
recipient website is outside this page. Item Send creation still needs Share Item
authority/feature flag. Advanced billing, VFO1 and physical/pixels/a11y/full parity
remain open. Existing account/cache/vault formats and dependencies stay unchanged.

File Send creation/upload — implemented checkpoint, 2026-12-09

1. server/send_files.rs / send_crypto.rs — move prepared ciphertext without a copy;
   source 500 MiB cap, current policy/Premium, POST /sends/file/v2 with real encrypted
   length, verify slot identity/key before accepting any rollback target.
2. Native Direct multipart or SDK Azure single-blob PUT; renew Azure URL once.
   No bearer to signed blob URLs, HTTPS/identifier validation, progress, no redirects.
3. Preserve source cancellation: pending until upload finishes; cancel/failure rolls
   back the owned slot, persisting failed cleanup in the existing deletion queue.
   Final read-back/cache failures return accepted notices without duplicate creates.
4. Desktop delegates, owned HTTPS/SDK/cancellation/cache checks, six root gates and BDD.
   Final audit: bun checks/send-file-upload-verify.js.

Download/recipient access, native Send/Share UI and full original parity remain open.
Pinned SDK uses a single Azure PUT; its >256 MiB provider compatibility is a known
upstream limit, distinct from the accepted 500 MiB plaintext cap. No dependency or
cache-schema change is needed. Diagnostics never mutate real accounts.

Send deletion retry — implemented checkpoint, 2026-12-09

1. send_inventory.rs — optional account-bound failed-delete UUID queue; retain
   through full/empty/incomplete Sync, canonicalize and deduplicate IDs.
2. server/sends.rs / server.rs — enqueue only confirmed attempted DELETE failures;
   retry after successful full Sync, resolve success/404, keep other failures and
   report them without failing Sync. No offline-unlock network traffic.
3. server_cache.rs — optional marker 15 queue addition; old marker 14 opens unchanged.
4. Owned HTTPS/cache/restart checks, six root gates, BDD/status docs.
   Final audit: bun checks/send-delete-retry-verify.js.

This replays only a previously confirmed deletion for its original account.
File transport and native Send/Share surfaces remain separate unfinished work.

Send mutation controller — implemented checkpoint, 2026-12-09

Goal: connect Text creation, existing Send edits, confirmed delete/remove-auth to
real HTTPS and encrypted account state. File creation/upload, durable failed-delete
retry and the native Send/Share forms remain subsequent steps.

1. send.rs / send_validation.rs — typed accepted outcomes and edit auth input;
   source name/count/email/domain/Premium/auth/deletion checks before encryption.
2. send_inventory.rs / server/sends.rs — account-bound lookup/upsert/remove;
   reuse the existing Send key on edit, source routes, post-write read-back/cache.
   HTTP acceptance returns a notice rather than a duplicating retry on read failure.
3. desktop.rs — route only the unlocked server account; explicit confirmations and
   existing cancellation/commit control; no mutation from a local/locked vault.
4. Owned HTTPS + SDK/source/controller checks, six root gates and BDD/status docs.
   Final audit: bun checks/send-mutation-verify.js.

Risk: creates a separate server object containing encrypted secrets. No real-account
mutations in diagnostics. Validate before commit; accepted or ambiguous writes are
never automatically retried. Preserve ciphertext and invalidate incomplete reads.

Send inventory — implemented checkpoint, 2026-12-09

Goal: expose account-scoped Send records from authenticated Sync and offline cache.
This step does not add Send writes or native forms.

1. send_inventory.rs / send.rs — retain encrypted raw records, source replacement
   and duplicate ordering, lazy strict decryption and visible per-record failures.
   Missing Sends preserves prior ciphertext but requires a fresh complete Sync.
2. server.rs / server/sends.rs / desktop.rs — wire successful Sync, account restore,
   persistence and read APIs; locked/local accounts cannot read server Sends.
3. server_cache.rs — optional inventory with payload marker 14; old caches open
   without rewrite and require Sync, never defaulting to an empty Send inventory.
4. Owned source/SDK/cache/controller checks and the six existing root gates;
   update existing BDD and status docs. Final audit: bun checks/send-inventory-verify.js.

Risk: cached data includes ciphertext only; plaintext/key views exist only for the
unlocked account. Explicit empty Sync replaces old records; incomplete Sync does
not erase them. No dependency, password KDF, remote mutation or vault migration.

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
parity remain open. The user-launched executable and current DISPLAY2 persistence are identified; close/reopen acceptance remains pending.


Share via link / Send — implementation in progress

Source prerequisite verified: checks/send-source-20261209/result.json;
bun checks/send-source.js executes original TypeScript visibility (32768 vectors),
restricted reveal (4), stripping (8 kinds), proof (4) and desktop presenter (1).
Share uses Item Send with required email auth, Premium-from-any-source and
pm-34203-temporary-item-sharing (source default false). It excludes archived,
deleted, SSH and restricted/revealed restricted items. Org admin bypass follows
Send Controls checks; otherwise one non-read-only/non-hidden collection is enough.
Desktop presenter resolves the full cipher only after proof. Shared content removes
attachments, passkeys, password history and item key and sets reprompt to None.

Ordered implementation (full source behavior remains the target):
1. Pin the complete Send source at 42c83915711d555a032d577a8f6b05f1efafde8a:
   19 files are available under checks/send-source-20261209/sdk with hashes.
   bitwarden-send@4.0.0 is not published in the configured registry. Reuse installed
   crypto/core/API models and port the needed Send crypto/request code from this
   revision; do not upgrade account/vault storage to obtain the whole SDK runtime.
2. Session/organizations/server_cache — Send Controls metadata/cache implemented above;
   feature flags and
   premium-source and collection facts; old snapshots require Sync for missing
   facts. Add Send data compatibly without rewriting unrelated cipher/cache fields.
3. Native send model/crypto — core implemented and verified above; backend callers remain.
   Text/File/Item, authentication, per-Send 16-byte key,
   derive_shareable_key(send, send), user-wrapped key, sealed Item blob and metadata.
   Compare creation/decryption with pinned SDK; never expose clear key in API payloads.
4. server/desktop — create/edit/list/delete/remove-auth with authoritative policy
   rechecks; retain a successful mutation if read-back fails to avoid duplicate retry.
   File Send preserves source transport, cancellation and cleanup behavior.
5. GPUI — Send route/list/filter plus add/edit drawer and independent Share Item
   drawer; current account/ID/generation target, proof continuation without Viewed,
   dirty-close guard, recipient domain/2500-character validation, expiry policy,
   one-time access, active links, copy, delete and remove-auth confirmation.
6. Owned SDK/HTTPS/native dispatch checks, six root gates, updated BDD and docs.
   Final current-source audit will be bun checks/send-native-verify.js when implemented.

Risk boundary: share copies secrets to a separate encrypted server object. No API
write until the user submits the form, no simulated Share button before a working
controller, no plaintext snapshots/logs. Diagnostics use owned accounts/clipboard.
Physical/pixels/a11y/live/full parity and the user-launched monitor executable remain
open. Source-only evidence does not certify native Send or sharing implementation.


Legacy Fix จาก Attachments modal ตรวจแล้ว: 9 private-desktop processes,
9 menu/16 Button callbacks, 77 SDK decrypt checks และ 19 HTTPS mutations.
ครอบคลุม success/proof/personal blob, slot/upload/Sync failure, corrupt legacy file,
Lock ก่อน commit และระหว่าง commit; เก็บไฟล์เดิมจน upload ไฟล์ใหม่สำเร็จ.
Audit: bun checks/row-modal-fix-verify.js; หลักฐาน checks/row-modal-fix-result.json.
Production source ไม่เปลี่ยน; source/executable ตรงกับ six gates/29 tests ที่ผ่านแล้ว.


Modal attachment transfer — verified checkpoint, 2026-12-09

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
physical/pixels/a11y/full parity remain open. The user-launched executable is identified; close/reopen acceptance remains pending.


More options native core — implemented and verified:
- checks/row-menu-result.json: source 283, native 20,
  menu 50/Button 47, HTTPS mutations 21,
  local 24 across eight kinds, six gates/29 existing tests.
- Audit: bun checks/row-menu-verify.js. Conditional Share/Send, billing flags,
  VFO1/access request, physical transfers, partial-edit/performance and
  physical/right-click/pixels/a11y/live/full parity remain open.
- More-options file picker verified: 6 processes/6 menu/9 Button callbacks,
  selection/cancel/error/late-close/Lock/account; production unchanged.
  Audit: bun checks/row-picker-verify.js. Core modal upload/download verified above; legacy Fix verified separately; physical/live remain open.
- Monitor report remains open pending user executable identification.

Implemented core plan (full menu completion remains open):
1. Add current-ID typed menu capabilities and reuse full/proof-authorized commands;
   keep visibility distinct from secret-access grants. Include corrupt-row lifecycle
   metadata without granting decryption/edit access.
2. Mount the shared keyboard popup builder on the More options button and row context
   menu, preserving Ctrl+Shift right-click. Bind handlers to account/ID/generation.
3. Continue Edit/Clone/Attachments after password proof without Viewed; attachments
   get their own modal target and retain existing picker/account/cancel guards.
4. Dispatch row lifecycle/collection actions with explicit IDs and preserve checkbox
   selection using worker origin, including actions without a confirmation dialog.
5. Verify original source, authoritative backend and rendered menu/dialog handlers;
   run six gates and update BDD. Conditional Share via link/Send and checkout-flag
   billing integration remain part of the full goal and cannot be certified here
   until those controllers exist. No fake share action is added.

Single-item assignment selection prerequisite — implemented and verified:
- checks/row-assignment-result.json: source 7, before 1 process, after 8 processes,
  21 Button callbacks/8 HTTPS mutations; SDK eight types; six gates/29 tests pass.
- Audit: bun checks/row-assignment-verify.js. Full More options remains in progress.

Retained ordered plan:
1. Execute original row dispatch/refresh selection behavior and reproduce native
   single-item Assign clearing unrelated checkbox selections with an owned fixture.
2. gpui_preview.rs — successful Item-origin assignment retains checkbox selection;
   Selection-origin batch completion retains its existing clear behavior. Reuse the
   typed assignment origin already held in the dialog; do not add another state store.
3. Exercise actual detail/confirmation buttons, row and bulk success, failure/retry,
   Cancel and password confirmation with isolated TLS/native fixtures. Preserve all
   encrypted item data and scope-based selection reconciliation.
4. Six root gates and docs/BDD; final audit: bun checks/row-assignment-verify.js.
This is part of More options step 3, not completion of the full menu or Send.
No schema/dependency changes; physical pointer/pixels/a11y/live remain separate.

Favorite prerequisite — implemented and verified:
- checks/favorite-result.json: source 269; native 15 processes,
  27 Button callbacks/195 backend-direct calls/215 HTTPS writes;
  eight types × 12 SDK matrices, local 5 groups and six gates/29 tests.
- Audit: bun checks/favorite-verify.js. More options steps 3–5 below remain open.
- Monitor-reopen report still awaits identification of the user-launched executable.


More options — ordered implementation plan:
1. Characterize the complete source row menu and trace every command: Favorite,
   Edit, Attachments, Clone, Assign to Collections, conditional Share via link,
   Archive/premium nudge, Unarchive, Restore/Delete, corrupted-row Delete and context menu.
2. Favorite prerequisite is verified above. The historical native issue gated Favorite on
   edit permission and proof/full save; source has no reprompt and routes editable
   ciphers through item update, read-only ciphers through user-fields update.
   Preserve folder/encrypted data/revision; report failed write and post-write Sync
   failure truthfully. Verify source/SDK/fake HTTPS and rendered detail callbacks.
   Audit: bun checks/favorite-verify.js. This does not complete the row menu.
3. Add typed row-action metadata/dispatch bound to account/ID/generation and pending
   Edit/Clone/Attachments proof without artificial Viewed. Reuse explicit-ID lifecycle,
   assignment and attachment flows; preserve unrelated selections and dirty drafts.
4. Render source More options/context menu/premium behavior; integrate conditional
   share-link with Send rather than adding a nonfunctional menu command.
5. Verify full source/native/fake HTTPS matrix and six gates; reconcile docs/BDD.
No dependency/vault schema migration. More-options rendering, VFO1 restricted rows/
access request, Send integration and full parity remain open during prerequisite work.

Row Launch — implemented and verified:
- checks/row-launch-result.json pins 125 sources, 22736 projection cases,
  9 native processes/11 Button callbacks/8 captured URIs/137 frames,
  current six gates/29 tests and the Note Copy regression. Audit:
  bun checks/row-launch-verify.js. No OS handler was launched.
- More options, VFO1 partialData/restricted-list/access request, physical/pixels/
  a11y/live and full application parity remain open.

Retained row Launch implementation plan:
1. Characterize original LoginUri.canLaunch/launchUri, SafeUrls CipherUri allowlist,
   first-eligible selection, regex exclusion and row/SafeShell dispatch. Use the
   source-locked tldts 7.6.0 data for bare-domain detection (ICANN/private/wildcard/
   exception rules), reusing the existing native hostname parser; no new dependency.
2. uri_launch.rs + pinned suffix asset — pure URI projection preserving the original
   string/case/whitespace and http-prefix rule. Deny schemes absent from SafeUrls.
   Compare all generated source suffix/exception cases, not a HTTP-only subset.
3. DesktopVault — resolve Login URI metadata again from the current open backend;
   no drawer, item-password proof, Viewed/Copy event or item mutation. Keep source
   Launch availability in Trash/Archive. Locked/missing/decryption-failed items refuse.
4. GPUI row actions — source external-link SVG, fixed options column and existing
   Copy controls. Bind callback to current account/ID/generation and reject workers,
   stale sessions and modal actions; dispatch only through the validated resolver.
5. Owned backend + rendered callback checks with captured outbound URI (never the
   OS handler), root six gates and docs/BDD. Final audit:
   bun checks/row-launch-verify.js. More options/actual OS handlers remain separate.
No vault schema or dependency changes; suffix data carries its existing MIT notice.

Quick-copy preference and row presentation — implemented and verified:
- checks/quick-copy-result.json pins 124 sources and six gates/29 tests. Source/service
  5, store 5 groups, assets 5, native 8 processes/169 Button callbacks/168 copies/14 proofs/1539 frames pass.
- Shared preference restart, actual Checkbox callback failure/rollback/retry and
  source icon/column presentation pass. More options/launch, physical/pixels/a11y/
  system clipboard/live/full parity remain open. Audit: bun checks/quick-copy-verify.js.

Retained quick-copy implementation plan:
1. Characterize source global combined/quick state, settings label, Login/Card
   expanded icons and source options widths. Preserve default combined; quick
   mode keeps disabled empty icons and hides Login password when viewPassword=false.
2. vault_appearance.rs — add bounded, versioned, desktop-wide appearance metadata
   using the existing pending-file/lock pattern, separate from account clipboard
   preferences and vault data. Preserve invalid/pending bytes and report failures.
3. gpui_row_copy.rs/gpui_preview.rs — add immediate Settings checkbox, retain the
   committed mode after save failure, keep mode across Lock/account changes/restart,
   invalidate stale callbacks on mode change, and route quick icons through the
   existing field-authorized Copy/proof/event path. No duplicate copying controller.
4. design.rs/assets — source SVG icons and 160/224 px options widths; normal mode
   becomes an icon trigger. More options/launch controls remain separate parity work.
5. Owned source/store and actual native callback checks, then six root gates and
   docs/BDD. Final audit: bun checks/quick-copy-verify.js. No permanent tests.
No existing preference/storage schema or dependency changes. Removing the new
appearance module/control restores the previous default flow; vault data stays intact.

Historical default row Copy checkpoint (quick mode superseded above):
- Current checkpoint: checks/row-copy-result.json; source 243, native 6 processes/126
  Button callbacks/125 copies/14 proofs/1167 frames; local 30 cases; six gates/29 tests.
  Audit: bun checks/row-copy-verify.js. Wrong proof/Escape and held Sync/selection/
  Lock/account plus event-save/retry pass. Quick-copy preference, source column/icon
  design and More options remain open, along with physical/pixels/a11y/live/full parity.
- Executed original selectors, utilities, directive and Copy service: 243 cases,
  eight kinds/28 action slots/27 distinct field actions, nine source files.
  Source evidence: checks/row-copy-20261209/source-result.json; native/local evidence
  is separately pinned by the current checkpoint above.
- Default mode uses direct Copy for one available field, menu for multiple, disabled
  trigger for none; SSH always uses a menu, Secure note uses a standalone button.
  Trash/Archive hide Copy. Quick-copy preference remains part of full parity.
- Public row actions do not prompt: username, bank name/routing/branch, license
  first/middle/last names and passport given name/surname. Other actions prompt.
  Empty actual values never prompt/copy/toast. TOTP copies a generated entitled code.
  Copy/toast precede optional event collection; persistence failure must remain visible.

Retained row Copy implementation plan (change-plan; default flow verified, UI preference/design open):
1. Backend authority (desktop.rs/server.rs plus a typed copy-field module): expose
   only available field descriptors to rows, then resolve the current value again
   on click. Reject locked/missing/decryption-failed/restricted/Trash/Archive items.
   Preserve field-specific viewPassword and entitlement policy; do not infer it
   from redacted UI fields. Identity address uses source formatting. Server SSH
   public/fingerprint use stored encrypted metadata, not private-key derivation.
2. GPUI row controller: capture account + ID + typed field, never a secret. Resolve
   through backend, copy through existing OwnedCopy/minimize, then collect the
   matching event without navigating or creating Viewed. Disable during workers.
   Refresh value/availability/authority after menu display and before copying.
3. Reprompt continuation: stage pending action separately from selected details.
   Bind proof and continuation to the same account/ID/generation; cancel on Escape,
   Lock, account switch or invalidation. Copy only after successful proof, clear
   transient grant afterward, preserve draft guards and existing details behavior.
4. Native row renderer + table header: direct/menu/disabled and lifecycle behavior
   above, using existing component popup/button/focus conventions. Add source
   quick-copy preference and its wider options column; keep More options separate.
5. Verify actual rendered callbacks with owned local/server profiles and memory
   clipboard: all fields, no/single/multiple, public/protected/denied, exact Unicode,
   generated TOTP, empty/fresh-refetch, stale account/ID/menu/proof/worker, event
   failure/retry and no Viewed side effect. Then current six root gates and docs/BDD.
   Final acceptance artifact must pin the implemented source and native run evidence;
   the source-only command bun checks/row-copy-source.js cannot certify completion.

Scope/risk: no storage format/dependency/account migration, real-vault mutation or
More options implementation in this Copy change. Avoid weakening whole-item detail
verification to enable public row Copy. Keep existing detail callers until the new
path is verified. Rollback is reverting the new controller/module/callers together;
no persisted user data needs rollback. Full application parity remains open.

Login username Copy — implemented and verified:
- Added nonempty Login details Copy with current metadata authority, exact Unicode/
  whitespace preservation, no event and current-ID/Lock/worker guards. Backend/data/
  dependencies and whole-item reprompt are unchanged.
- Source 3 cases; six native processes/1116 frames/212 captured callbacks,
  five username/four TOTP-code copies plus held Sync/selection/Lock/account and
  storage failure checks pass. Six current gates/29 tests pass.
  Audit: bun checks/login-username-verify.js.
- Still open: source table/context-menu username actions, real clipboard/physical/
  pixels/a11y/live, remaining source parity and the full application goal.

Retained username implementation plan:
1. gpui_preview.rs — text-only Login username → source-labelled Username row and
   Copy username button only for nonempty Login usernames. Copy current displayed
   metadata after item_access Allowed; do not require viewPassword or create an event.
   Keep the current whole-item reprompt behavior and other item kinds unchanged.
2. Add a current-ID/Lock/job/type/empty guarded controller using existing clipboard
   lifetime/minimize behavior. A retained callback must not copy another selection.
   No storage schema, backend permission, dependency or authentication change.
3. Owned rendered callbacks + memory clipboard: normal, empty, proof, restricted,
   events-disabled, stale selection/Lock/account, and TOTP code no-event callback.
   Run current root gates and reconcile docs/BDD. Final audit:
   bun checks/login-username-verify.js. No physical/system clipboard/live claim.

Actual button callback acceptance — verified with memory clipboard:
- 197 captured rendered callbacks/4 processes/990 frames cover eight detail/editor
  kinds, disabled/proof/new/clone, held callbacks after Lock/account change and
  cache/HTTP retry. Production source/dependencies/exe are unchanged; retained six
  gates/29 tests match current hashes. Audit: bun checks/vault-buttons-verify.js.
- Details Copy username and TOTP-code callbacks are verified in the latest checkpoint;
  physical pointer/hit testing/pixels/a11y/live and all other source-parity gaps.
  The full goal remains active.

Retained callback acceptance plan:
1. Capture the real rendered Button callback and its existing disabled guard in an
   owned copy of gpui-component 0.5.1; pin all dependency source hashes and two
   diagnostic adapters. Do not edit Cargo registry, root dependencies or source.
2. Copy the current native fixture into isolated profiles/private desktops. Replace
   only app clipboard read/write calls with a memory adapter. Invoke captured Copy/
   Show/Hide callbacks outside VaultUi updates after a fresh render; compare values,
   visible state and event metadata. Include disabled/proof/Hide/new/clone cases.
3. Fix production only for demonstrated problems. Preserve backend gates and rerun
   appropriate current checks if production changes. Reconcile docs/BDD with the
   actual evidence; final audit: bun checks/vault-buttons-verify.js. Native callback
   acceptance does not certify physical pointer hit testing, screenshots or a11y.

Copy/reveal client events — kinds and post-action routing implemented:
- 22 source kinds now persist/upload through the shared encrypted queue; sensitive
  proof/permission, source field mapping and existing/new/clone editor rules apply.
  Verified 392 backend cases/24 action cache modes/96 HTTPS, three native routing
  processes/512 frames/2 HTTPS and six root gates/29 existing tests.
  Audit: bun checks/vault-action-events-verify.js.
- Rendered Copy/Show/Hide callbacks now pass in the later memory-clipboard
  checkpoint above; physical keyboard/pointer/pixels/a11y remain unverified. The
  earlier three-process checkpoint exercised post-action routing/forms only. Remaining events/custom
  endpoint UI, persistence latency, live and the full application goal remain open.

Retained implementation plan and source evidence:
1. Source characterization completed before porting: 80 executed original-method
   cases, 28 copy actions and 11 pinned source files. Copy occurs before event
   persistence; empty values, denied proof and unavailable TOTP do not copy/log.
   Hide does not log; add/clone forms do not emit edit reveal events. Card-number,
   username, TOTP-code and SSH-key copies have no event in the source mapping.
   Evidence: checks/vault-action-events-20261209/source-result.json.
2. ownership_events.rs/server/events.rs — Viewed-only typed kind → actual source
   copy/reveal variants using the same encrypted payload-12 queue and uploader.
   Keep source numeric types and null-free cipher/org binding; require current
   sensitive-access authority for secret actions, retaining metadata-view behavior.
   Verify exact previous enum reader rejects unknown kinds without rewriting cache.
3. gpui_preview.rs — record only after successful current-item Copy/Show in details
   and existing-item edit forms. Reuse the current controllers and field mappings;
   ignore Hide/new/clone/generated values and source actions with no event. Report
   event-save errors truthfully after a successful copy; never undo clipboard work.
   Preserve existing reprompt, hidden-field, TOTP and cancellation guards.
4. Owned mapping/cache/HTTPS/native form/selection/proof/Lock/late-action probes and
   root gates, then docs/BDD. Final audit: bun checks/vault-action-events-verify.js.
   Kinds and native post-action routing are implemented; actual button acceptance
   remains pending. No
   permanent tests, dependencies, real clipboard/accounts or trust-store changes.

Reprompt Escape diagnosis — verified without production changes:
- Guarded row navigation blocks target changes behind the dialog. Two GPUI Escape
  dispatches cancel and clear input; reopening grants no sensitive access. The earlier
  direct-selection fixture bypassed navigate and replaced the focused input.
- One owned native process/85 frames/2 HTTPS and two prototype item decrypts pass.
  All 118 source hashes/executable match the previous six-gate/29-test checkpoint.
  Audit: bun checks/reprompt-escape-verify.js. Physical/pixels/a11y/live remain open.

Vault client events — view checkpoint verified:
- Event 1107 collection/cache/Session/Desktop/native selection and reopen are implemented.
  Six original-source cases, 184 backend cases/36 cache modes/88 HTTPS, nine native
  processes/315 frames/23 HTTPS and six root gates/29 tests pass.
  Fixed the reproduced new-draft event error by requiring an existing readable item.
  Audit: bun checks/vault-view-events-verify.js.
- Still open: copy/reveal events, other kinds/custom endpoint UI, large-vault selection
  latency and physical keyboard/pixels/a11y/live validation. The guarded reprompt
  Escape diagnosis below passes; the earlier failure was a fixture guard bypass.
  Physical/pixels/a11y/live and
  the full application goal remain unverified. No complete-goal claim.

Ordered implementation and retained next steps:
1. View event 1107: ownership-only queue → typed cipher view metadata in encrypted
   payload 12, retaining payload 11 acceptance records and legacy 8–11 readability.
   Verify account/cipher/organization binding, usable decrypted metadata and useEvents;
   opening a reprompt item logs metadata view without granting sensitive access.
2. server/events.rs and desktop.rs → shared durable collection/upload path for view
   and acceptance; GPUI select_item logs once per explicit selection/open, never from
   render/timer/Sync, and reports persistence failure without undoing selection.
3. Owned original-source, encrypted cache/predecessor, HTTPS and native selection/
   Lock/account cases plus root gates; final audit: bun checks/vault-view-events-verify.js.
4. Next: copy/reveal event mappings in current supported item forms, then remaining
   event kinds and custom endpoint UI. These remain part of the full active goal.
   This first step does not fabricate events for unsupported actions or claim full
   event parity. No permanent tests, dependency changes, live accounts or clipboard IO.

Ownership acceptance event queue — verified checkpoint:
- Implemented steps 1–3 below. Step 4 backend/cache/HTTPS/native and all six root
  gates pass: 96 cases/12 cache modes/80 HTTPS, nine GPUI processes/278 frames/
  21 HTTPS and 29 existing tests. Audit: bun checks/ownership-events-verify.js.
- Current exhaustive regressions pass: transfer 172 cases/84 prototype items/24
  files/448 HTTPS and Leave 96 cases/88 HTTPS. Remaining follow-up: endpoint override
  UI/broader event kinds and physical/pixels/a11y/live parity. Full goal
  remains active. Monitor reopening awaits close/reopen acceptance on the identified executable.

Implementation plan and retained scope:
1. ownership_events.rs/organizations.rs/server_cache.rs — no native queue/useEvents
   facts → typed per-account acceptance records and optional known event entitlement.
   Store in the existing encrypted account snapshot; marker 11 protects new facts.
   Legacy payloads remain readable without rewrite; unknown event facts require Sync
   before enforced transfer. Validate account binding, UUID/date and cache bounds.
2. server/events.rs/server/ownership.rs/vault_transfer.rs — no collection/upload →
   collect event 1618 only after confirmed transfer and unlocked completion. Explicit
   UI Lock intent is separate from commit cancellation, so refused close is not Lock.
   Preserve the queue across Sync/Lock and clear with existing account sign-out.
   Upload to standard US/EU/self-host event endpoints, 100 records per batch, exact
   status 200, no redirects; stop on first error and keep failed/unattempted records.
   Persist after acknowledgements; persistence failure must keep retryable records.
3. desktop.rs/gpui_ownership.rs/gpui_preview.rs — add active-account facade and the
   60-second unlocked/idle UI check on the existing worker. Do not refresh user idle
   activity or replace foreground operation status for background event jobs. Defer
   across dialogs/editors/file pickers and other workers. No new external API calls
   during agent work beyond owned loopback fixtures.
4. Owned source/cache/HTTPS/GPUI probes and six root gates — exercise source useEvents,
   locked completion, restart/account isolation, failed batches and predecessor/
   authenticated-downgrade behavior; update docs/BDD from actual evidence. Use
   bun checks/ownership-events-verify.js as the final audit. No permanent tests or
   dependency changes; broader event kinds and endpoint override UI are not this step.

Organization data ownership enforcement — native dialogs and acceptance queue implemented; full parity unverified:
1. Executed original migration-info, prompt/enforcement, file-upgrade and revoke-self
   methods: 36 owned cases. Executed pinned SDK policy filtering with the original
   PolicyRecordMapper: 80 role/status/enable/provider cases. Evidence:
   checks/ownership-migration-20261209/source-result.json and policy-source-result.json.
   Desktop invokes enforcement at initial vault load and successful Sync, with an
   in-flight guard. This investigation does not implement native enforcement.
2. creation.rs/organizations.rs/server_cache.rs — current policy only records whether
   personal creation is allowed → retain typed migration policy and its revision/order,
   using a new authenticated payload marker and backward-readable legacy metadata.
   Use the earliest applicable policy whose data flag is exactly true, then require
   its organization to be Confirmed; do not fall through to a later organization.
   SDK retains policies with no matching context: the subsequent organization lookup
   is essential. Default collection comes from decrypted/sorted collection views;
   missing default causes no transfer and must not create a collection implicitly.
   Implemented typed candidate/revision and Session/Desktop read-only context.
   Fresh facts use marker 10; marker 8/9 read without rewrite and request Sync.
   Owned 380 cases/12 cache modes/0 HTTP pass, including exact predecessor header/
   metadata rejection, authenticated downgrade and invalid cached candidates.
   Evidence: checks/ownership-migration-20261209/metadata-result.json.
3. server/assignment.rs/server/attachments.rs/desktop.rs — manual selected assignment
   remains unchanged; add enforced all-personal transfer including Trash/Archive.
   Revalidate the displayed organization/default collection/account before any write.
   Upgrade every legacy attachment through the existing authenticated transfer,
   refetch items after upgrades, and refuse share if any keyless file remains.
   Use one operation-wide cancellation/commit boundary across all upgrades and share;
   a second file must not fail by attempting the same commit transition again.
   Preserve item/attachment fields and existing server IDs; partial committed work
   requires reconciliation and an explicit retry, never an automatic replay.
   Implemented server/ownership.rs and Session/Desktop entry points. Confirmation
   includes account UUID; current proof and personal-ID set are checked. The shared
   attachment helper permits inactive personal files only in validated migration
   scope; ordinary Fix keeps its inactive-item guard and one-shot commit semantics.
   Owned 172 cases/448 HTTPS requests, 84 prototype item decrypts and 24 file decrypts
   pass across Session/Desktop. Current metadata/cache 380/12 and Fix 72/20 pass.
   Six root gates/29 existing tests pass. Native confirmation/Leave and acceptance
   event collection remain step 4 work; no complete enforcement claim.
4. gpui_preview.rs plus a focused migration-dialog module — no enforcement UI →
   source warning, Accept transfer, Decline and leave, leave confirmation and Go back.
   Match source modal/design tokens, non-dismissible behavior and help link.
   Initial load/successful Sync check once per context; defer across dirty drafts,
   active jobs and other dialogs. Invalidate late actions on account/Lock/close.
   Only explicit confirmed Leave may call PUT /organizations/{id}/users/revoke-self,
   followed by Sync. Transfer failure must not revoke membership. Collect the source
   acceptance event only after successful transfer; do not fabricate success.
   Event source contract now executed in 19 owned collection/upload/schedule/API
   cases: event 1618, unlocked account and organization useEvents, per-account disk
   queue cleared on logout, 60-second scheduling and batches of 100. Only status 200
   succeeds; stop after the first failed batch and retain failed events. Native
   queue/upload integration remains open. Evidence: checks/ownership-events-20261209/source-result.json.
   Session/Desktop Leave is implemented with fresh account/context and one-shot
   commit checks. Successful revoke clears organization raw views, directory entries,
   encrypted key metadata and runtime keys before/after Sync, preserving personal and
   other-organization data. Failed/stale Sync cannot restore departed cached access.
   Owned 96 cases/88 HTTPS requests and current transfer 172 cases/84 prototype
   item decrypts/24 file decrypts pass; six root gates/29 tests pass. No real
   membership mutation. Native confirmation/Leave now reaches gpui_ownership.rs
   and GPUI worker/poll/reset/close paths. Verified 9 private-desktop processes/
   248 frames, 12 prototype item decrypts and 17 HTTPS requests. Real Escape,
   WM_CLOSE/account switch and dirty-editor/Settings deferral passed; stale stage/
   submission callbacks are rejected and committed errors require Sync and review.
   Fixed a demonstrated GPUI entity-read panic by capturing dialog titles before
   rendering and rebuilding the dialog on stage change. Six root gates/29 tests pass.
   Submission handlers were called directly in the owned fixture; physical pointer/
   keyboard-submit/pixels/a11y/live remain unverified. Event queue/upload is still
   required before full enforcement completion. Evidence: checks/ownership-native-result.json.
5. Owned source/HTTPS/crypto/cache/native probes — verify decision ordering, cache
   predecessor/downgrade behavior, multi-file upgrades, partial errors, confirmation,
   account/Lock/close, and existing manual-assignment/attachment behavior. Then run
   the six root gates once and update requirements/BDD/design from actual evidence.
   No real membership/vault mutation, permanent tests, dependency changes or admin/PAM
   expansion. Full enforcement remains open until this complete path is connected.
Source caveats: revoke-self failure leaves the original in-flight flag set; native
error/retry semantics must be decided explicitly. Source dismissals take the decline
branch, but both dialogs disableClose; Lock/account invalidation must not become Leave.
Current discovery check: bun checks/ownership-migration-source.js, then
bun checks/ownership-migration-policy-source.js. These prove source behavior only.

Attachment Upload — server and native ordinary-item flow verified with owned fixtures:
1. Verified original submit (16 cases), personal/org storage gate (24), raw upload
   service with pinned crypto (24), transport/cleanup (6), Azure blob/block/renewal
   methods (10), and pinned create-slot SDK (160). Source evidence:
   checks/attachment-upload-20261209/source-result.json. No real account requests.
   Names are case-sensitive duplicates; empty files and exactly 500 MiB are valid.
   Upload needs explicit edit and current proof, not permission to view passwords.
2. organizations.rs/server_cache.rs: add optional typed organization storage facts
   from maxStorageGb; distinguish legacy cached unknown facts from known no storage.
   Retain old payloads, protect new serialized facts with payload marker 9 and
   reject them in the owned predecessor decoder. Reuse existing profile Premium
   parsing (personal or organization entitlement). Validate member/provider mapping
   against source OrganizationService before applying the storage gate; do not
   substitute user Premium for organization storage. Legacy unknown needs Sync.
   Implemented optional attachment_storage and marker 9, plus Session/Desktop
   attachment_upload_access. Verified 18 original OrganizationService mapping cases,
   156 backend cases and 12 password-v1/password-v2/shared cache combinations;
   marker-8 read-without-rewrite, predecessor rejection and authenticated downgrade
   rejection. Six root gates/29 existing tests pass. Evidence:
   checks/attachment-storage-result.json; bun checks/attachment-storage-verify.js.
3. server/attachments.rs/desktop.rs: bounded selected local-file read, validate
   exact current item/owner/edit/proof and duplicate name before mutation, fresh
   AES-64 file key wrapped by the current item key, encrypted filename and bytes,
   revision concurrency, source create-slot then Direct/Azure upload. Preserve all
   item data and sibling files. Validate response identity and new metadata; never
   clean an existing attachment ID. Reconcile every committed result through Sync;
   missing/partial/lost-access results evict stale full views before/after Sync.
   Server/Desktop transfer implemented and verified: 195 owned cases across 24
   crypto contexts, 170 prototype binary decrypts and 170 distinct AES-64 file keys,
   588 API/storage HTTPS requests. Typed SDK wrapping is required for binary file
   keys under XAES; text-field encryption cannot wrap these bytes.
4. Reused current file transport and implemented source behavior where it differs:
   encrypted multipart filename; Azure one block over 256 MiB, SAS renewal before
   block and block-list when expiry is under one second, and validated slot cleanup
   on failed upload. Report original and cleanup/Sync failures without replay or
   a rollback guarantee. Keep Fix behavior and its regressions explicit.
   Verified Direct encrypted multipart filename/MIME, Azure blob/block, deterministic
   SAS renewal before block or commit, upload/cleanup/Sync failures and wrong-ID
   eviction. Fix regression passes 72 cases/20 prototype decrypts and 3 native GPUI
   processes/95 frames. Current storage 156 cases/12 cache modes and
   six root gates/29 existing tests pass. Native evidence is described below.
5. gpui_attachments.rs/gpui_preview.rs: native file chooser + selected-file form,
   size/duplicate/access reasons, Submit/Cancel and progress, same account/item/job
   generation invalidation as Download. Lock hides immediately, cancels before
   commit and locks the worker result after commit; committed close waits.
   UI reaches gpui_attachment_upload.rs, attachment picker and job handling.
   TransferControl gains a shared percent counter; Direct/Azure ciphertext readers
   report actual consumed bytes to GPUI's progress component. Selection survives
   retry/VerifyItem in the same context; navigation/account/Lock/close clear it.
   Generation snapshots reject old picker and Submit actions. Verified 10 GPUI
   processes/503 frames, 6 prototype decrypts and progress 0/10/50/100. Current-source
   Download 504 cases/4 processes/171 frames, Fix 72/3/95 and Delete 480/8/425 pass.
   Evidence: checks/attachment-upload-result.json; bun checks/attachment-upload-ui-verify.js.
6. Owned source/HTTPS/cache/GPUI acceptance for personal/org, legacy/V2, field/blob
   and item-key contexts; picker/late results/error retry/Lock/close; current-source
   Download/Fix/Delete regressions and six root gates/29 existing tests. Update
   affected requirements/BDD/design after evidence. No new permanent tests, real
   vault mutation, dependency upgrades or live acceptance claims.
   Current old attachment fixture generators pin cache 8/6 predecessor hashes;
   use explicit storage-aware owned regression adapters when regenerating against
   marker 9. Do not relax historical hashes or claim old verifiers cover new code.
Current native-stage audit: bun checks/attachment-upload-ui-verify.js. It includes
Upload GPUI acceptance and current-source Download/Fix/Delete regressions.
Current artifact: checks/attachment-upload-result.json. The pre-UI server artifact
is frozen at checks/attachment-upload-20261209/before-ui-result.json.
Admin/emergency/PAM, automatic transfer migration and broader visual/live parity
remain incomplete parts of the full goal, not redefined success for this phase.

Attachment Delete — verified for ordinary full server items:
1. Confirmed six original delete-component paths, 24 ordinary-vault permission
   combinations and 140 pinned SDK calls in an owned intercepted environment.
   Cancel makes no request; DELETE has no body and addresses only the target file.
   Explicit edit and permissions.delete are both required; viewPassword does not
   grant or remove deletion permission. No admin override in the ordinary vault.
2. Implemented in server/attachments.rs and desktop.rs: current item/attachment permission
   checks and one committed DELETE followed by Sync. Confirm response cipher ID
   and target absence before success; missing/partial/wrong-ID responses must not
   expose stale full item data, including after stale Sync. Do not replay DELETE.
   The pinned SDK accepts a wrong returned ID; native validation must reject it.
3. Implemented in server/attachments.rs and gpui_attachments.rs: per-file metadata error
   rows so authorized deletion remains available. Keep explicit sensitive-access
   checks in Download/Fix when metadata becomes available without viewPassword.
4. Implemented in gpui_preview.rs and gpui_attachments.rs: reuse the existing warning confirmation
   and worker controls, scoped to account/item/file and confirmation generation.
   Cancel, selection/account changes, Lock and close must invalidate stale actions.
   Preserve existing permanent-item and Empty Trash confirmation behavior.
5. Owned backend HTTPS/cache matrix passed 480 cases and 624 requests, including
   hidden passwords, legacy/corrupt file metadata, explicit permissions, cancellation,
   HTTP/Sync errors and missing/partial/wrong-ID responses with stale Sync.
   Native Delete passed 8 private-desktop GPUI processes/433 frames and 12 HTTPS
   requests: Enter/Escape, wrong/correct proof, error/retry, stale item/generation,
   actual account switch, Lock and real close before/after commit. Late actions
   call the production handler; additional account mismatch uses an injected snapshot.
   Current-source Download (504 backend cases,
   4 GPUI processes/169 frames) and Fix (72 cases, 3 GPUI processes/108 frames)
   regressions pass; six root gates and 29 existing tests pass. BDD/docs updated.
   No real account mutation, new
   permanent tests, dependency changes or cache migration.
Final audit: bun checks/attachment-delete-verify.js.
Current evidence: checks/attachment-delete-result.json and
checks/attachment-delete-native-20261209/result.json. Physical input, pixel/a11y and
live account acceptance remain unverified; this is not full application parity.
Admin/emergency/PAM access and general upload remain separate incomplete work.

Attachment Download — verified for current full server items:
1. Characterize the prototype URL/decrypt/desktop-save path. Reuse the current
   bounded bearer-free HTTPS file reader and share the authenticated URL/404
   fallback helper with Fix; keyed files use their decrypted per-file key.
2. Session/Desktop: current item/attachment access before IO; authenticate all
   bytes before a create-new destination write, with the existing commit gate.
   Never overwrite a destination; IO failure reports possible partial plaintext.
3. GPUI: Download for keyed attachments, safe basename suggestion and native save
   picker; account/item/job/Lock/close changes invalidate late picker results.
   Use existing worker/close/Lock semantics; preserve Fix for old files.
4. Verified 11 original component cases, original desktop download and 100 pinned
   SDK URL calls; 504 native backend cases across 24 legacy/V2, personal/org,
   field/blob and item-key contexts; 72 saved byte comparisons/prototype file
   decrypts/unchanged cache reopens; 511 HTTPS GETs, four GPUI processes
   (170 frames), late picker/Lock/close and atomic no-overwrite races.
   Root gates/29 existing tests and current-source Fix regression pass. No new
   permanent tests, real account writes, auto-open or dependency/cache changes.
Final audit: bun checks/attachment-download-verify.js.
General upload/delete, admin/emergency access, automatic migration and broader
visual/live acceptance remain separate parts of the full goal.

Native attachment Fix encryption — verified for supported authenticated legacy files:
1. server/attachments.rs: typed attachment rows behind current item access;
   bounded HTTPS download without API bearer forwarding, authenticated file
   decrypt and fresh AES-64 attachment key; source slot/upload/delete endpoints.
   Reuse reqwest multipart rather than hand-building a MIME payload.
2. Session/Desktop: preserve old attachment until upload succeeds, best-effort
   clean only the newly created slot on failure, always reconcile mutations by
   Sync and report cleanup/deletion/unconfirmed results. No rollback promise.
3. GPUI: per-file Fix encryption in item details with current reprompt/access.
   Before commit Lock cancels; after commit it hides secrets, waits for worker
   completion and locks. Close waits during mutation. Fixed the SSO result
   callback that overwrote unrelated worker success text as Vault opened.
4. Verified 72 backend cases, 20 prototype file decrypts/cache reopens, 346 HTTPS
   requests and three native processes (102 frames): pre-proof denial, wrong
   proof retry, close wait, Lock before/after commit, normal result and stale-ID
   rejection. Source SSO route/status cleanup also retained. Root gates/29 tests
   and current-source transfer/user-field regressions pass. No permanent tests
   or real-account writes. Azure block path uses a recorded 128-byte fixture
   threshold in place of 256 MiB; no 500 MiB load/capacity certification.
Final audit: bun checks/attachment-fix-verify.js.
Ordinary attachment upload/download/delete UI and enforced org migration remain
separate full-goal work; this step implements the source per-file repair action.

Legacy attachment migration — source/API investigation in progress:
1. Execute pinned SDK old-attachment share preflight for wrapped item keys and
   parent fallback. All 12 crypto contexts reject AttachmentsWithoutKeys before
   HTTP. Reproduced the native wrapped-key gap, then moved the guard before
   either wrapped-key or fallback branch; all 12 negative native cases now pass.
2. Corrected only the shared server_blob.rs transfer guard; successful keyed
   attachment behavior, item keys and request endpoints remain unchanged.
3. Characterized upgrade_attachment with 40 legacy-parent cases / 168 intercepted
   requests: Direct/Azure bytes decrypt correctly, URL-404 fallback, authenticated
   corruption/download/create/upload failures, cleanup failure, old-delete failure
   and missing cipher. Synthetic modern-parent legacy files fail inside the SDK
   before slot creation; native file migration still requires implementation.
4. Updated fixture/docs; root gates and transfer/user-field regression pass on
   current shipping sources. Final audit: bun checks/attachment-upgrade-verify.js.
The guard-only checkpoint below is historical. Native per-file repair now has
owned HTTPS/GPUI evidence above; enforced automatic transfer migration, modern
legacy-file fixtures and general attachment management remain full-goal work.

Organization ownership transfer and Collections — implemented for supported full ciphers:
1. assignment.rs and organizations.rs add non-authorizing typed choices, current
   org/key/collection checks, source defaults, edit-all override, locked read-only
   active membership and rejection of multiple source organizations/Archive/Trash.
2. server_blob.rs transfers typed legacy content without clone resets: preserve
   ID, existing wrapped item-key material, attachment keys and FIDO; keyless
   parent fallback gets AES-64. Legacy attachments without their own key are
   rejected before HTTP until file migration is implemented.
3. server/assignment.rs and Desktop use PUT /ciphers/share, single
   shared-folders_v2 replacement and POST bulk-shared-folders add/remove. Fresh
   reprompt and destination validation precede writes. Partial failures Sync
   completed writes without claiming rollback. Known lost access evicts cache
   before and after Sync, including a stale server response.
4. GPUI uses existing item/selection dialogs and workers: searchable personal
   destination, fixed existing org, required collection choices, source prefill,
   Transfer and add warning, fresh proof, Cancel and Lock cleanup.
5. Verified 96 native transfers, 96 pinned-WASM decrypts, 100 password-cache reopens,
   111 PUT / 12 POST / 115 Sync GET requests and 125 actual GPUI render frames.
   Source characterization retains 48 crypto/288 SDK-request/29 original-form
   cases. Existing org user-field flows are rerun on the same shipping sources.
   Final audit: bun checks/organization-transfer-verify.js.
Remaining: legacy keyless attachment file migration, PAM rows/lease support,
hierarchy/filter memory and full visual/a11y/live-account acceptance. The user
launcher for the monitor-position complaint is still unidentified.

Previous organization user fields — Archive and My folder:
1. Execute original archive view/menu predicates, archive/unarchive request/upsert
   methods and SDK folder-move adapter with owned inputs. Record user-field scope,
   premium, reprompt and collection-preservation contracts before changing guards.
2. server.rs: remove personal-owner-only restrictions from existing full-cipher
   archive and folder-move paths. Retain current key/access, partial/failure,
   reprompt, Trash/state, premium, uniqueness/500 cap and destination checks.
   Desktop/GPUI already call these shared guards; verify those real entry points.
3. Owned HTTPS/cache and native fixtures: mixed personal/org, readOnly/hidden,
   legacy/V2 × AES/XAES, single/batch Archive/Unarchive and My folder changes;
   assert ciphertext/owner/collections are unchanged and failures never replay.
4. Verified: original 32 archive predicates, four archive request/upsert and two
   SDK move-adapter cases; four before/after crypto matrices; 43 PUT/42 Sync,
   36 password-cache reopens and 115 GPUI frames; six root gates/29 tests.
   Updated affected fixture expectations and BDD/docs.
   Final verification: bun checks/organization-user-fields-verify.js.
Risk: these are per-user fields, never ownership transfer or ciphertext rewrites.
No schema/dependency change or live account writes. Legacy keyless attachment migration
and PAM/restricted-row presentation remain pending parts of the full goal.

Next: complete legacy keyless attachment file migration and PAM row/lease support,
then hierarchy/filter memory and full visual/a11y/live-account acceptance.

Previous restricted item visibility:
1. Characterize original policy Sync selection/dedup, restriction maps/view checks,
   type-filter visibility and failed-view/open-editor caller contracts.
2. Add typed per-kind allowed-organization view rules alongside creation facts;
   use source confirmed/provider view-org sets, first policy per org and a shared
   policy selector. Stage authenticated marker 8; old cached lists stay readable
   with a refresh notice until policy-aware Sync. Preserve encrypted/raw records.
3. ScopeDirectory exposes presentation-only visibility/type-filter snapshots;
   GPUI applies them before search/counts, including global Trash/Archive, drops
   hidden batch/cursor targets, and keeps already-open details/forms like source.
   Cipher authorization, reprompt and export retain their own checks.
4. Verified source/native 252 vectors, four snapshot transitions, encrypted cache
   roles 1/2/3 with old 6/7 reads and downgrade rejection, HTTPS 19 Syncs across
   four crypto matrices and GPUI 25 frames. Six root gates/29 existing tests pass.
   Evidence: checks/restricted-view-result.json; docs/BDD updated.
   Fresh regressions: 432 clone creates/Syncs/password reopens/prototype WASM
   decrypts plus 12 cache groups; creation 37 POST/38 Sync/36 WASM/30 GPUI frames.
   Final verification: bun checks/restricted-view-verify.js.
Risk: do not prune hidden records or confuse kind policy with decryption failure;
   failed views are appended after source policy filtering. No dependencies, live
   accounts or user-window mutation. Skipped: org move/archive and full visual/a11y.

Next: characterize source assign-collections/move-to-organization and Archive
service/menu guards, then implement their missing native paths. Keep this goal
open for hierarchy/filter memory, all-page visual/a11y and live-account acceptance.
Monitor repro still needs the executable path supplied by the user; no Harbor
process was running and the shared settings still contain DISPLAY2 x2591 y-328.

Previous organization clone destinations:
1. Execute original menu, clone-reset and collection-selection logic with owned
   inputs: manage-based org permission, archive entitlement, source owner/defaults,
   no attachments/FIDO and a fresh item key. Preserve these source contracts.
2. organizations/server: recheck current source access and manage permissions,
   creation policy/destination keys and collection restrictions at submission;
   reseal an independent clone through the destination format instead of reusing
   the old blob/key. Keep existing personal and local clone callers working.
3. Desktop/GPUI: expose non-authorizing clone defaults; use Owner/Collections for
   clone, retain source owner/collections, apply source Clone name suffix, and
   pass the explicit destination through Save and dirty/reset guards.
4. Verify source/native, actual SDK, owned HTTPS/cache and GPUI paths; run root
   gates once at completion and update BDD/docs. No permanent new tests.
5. Carry RestrictedItemTypes policy (15) through authenticated cache marker 7,
   enforcing its global creation/clone kind union, including Owner/Admin and the
   source default Card type. Old cache facts remain readable but need Sync before
   creation/clone; ordinary reads/edits keep their previous behavior. Compare SDK
   filtering and original restricted$ map; stage/reopen old facts without rewriting.
Final verification: bun checks/organization-clone-verify.js.
Verified on current source: 435 owned HTTPS clone creates, 437 Syncs, 432 exact
prototype WASM decrypts/password reopens, 12 cache-role groups (markers 4/6/7),
source menu/collection/reset cases and 9 SDK restriction roles + 4 data cases,
23 GPUI frames, 29 existing tests and six root gates. Creation regression
37 HTTPS creates/36 WASM decrypts and edit regression 64 PUT/Sync/cache/WASM
cases plus 96 generic codec roundtrips also pass. Evidence:
checks/organization-clone-result.json. Legacy personal clone API remains compatible;
organization sources require the explicit destination API.
Next: finish RestrictedItemTypes view/read/menu parity before organization
move/archive destinations, then full hierarchy/filter memory and platform UI checks.
Risk: never mutate source item or reuse its key/attachments/FIDO; failures must
not become silent personal ownership. No live-account writes or dependency change. Marker 7 stages restriction facts
while cryptographic cache roles remain unchanged. Skipped here: move/archive destinations and full visual/a11y certification.

Previous organization blob edit format conversion:
1. Characterize original SDK decrypt/encrypt across all eight types, wrapped and
   parent-fallback keys, four legacy/V2 × AES/XAES matrices; record unknown-field
   handling, URI checksums, attachments and passkeys before changing production.
2. server_blob/v2_crypto schema: share authenticated projection/content building;
   convert org blob edits through the source typed content schema into fields.
   Keep wrapped item-key material; generate AES keys for parent fallback and rewrap
   attachment keys. Personal blobs keep their existing codec and unknown content.
3. server: route org blob edits through that writer, preserving owner/collection,
   current permission/reprompt checks and revision concurrency. Serialize attachment
   requests with attachments2 as the original API mapper does.
4. Verify before/after with actual pinned WASM and root gates, update BDD/docs.
   Final verification: bun checks/organization-edit-format-verify.js.
Risk: source typed conversion discards unknown blob fields; this source behavior
is now explicit in BDD/porting notes. No live requests, user data mutation or cache schema
change in these checks. Skipped here: organization clone/move/archive.
Verified: 64 source/native before-after cases, 64 HTTPS PUT/Sync/password reopens,
96 generic blob roundtrips, creation regression with 37 HTTPS creates and 27 GPUI
frames, 29 existing tests and all six root checks. See
checks/organization-edit-format-result.json. Next: organization clone destinations.

Previous organization creation destinations:
The existing transitive bitwarden-api-api 4.0.0 is promoted to an exact direct
dependency for its generated PolicyType enum; no crate version upgrade is needed.
1. Pin the prototype's SDK npm artifact by package-lock integrity and its matching
   upstream revision. Execute its new-item encryption policy with owned keys;
   characterize legacy/V2 users and AES/XAES organization parents before choosing
   fields versus blob. No production codec decision from a guessed SDK policy.
2. Trace createWithServer and ownership/collection controls into API path/body,
   empty/default collection handling, organization access and current permissions.
3. Add a typed creation destination through Session/Desktop/GPUI editor and Save,
   rechecking live keys and destination permissions at submission. Preserve the
   existing-item owner/collection guards and personal create flow.
4. Run owned SDK/API preparation/native fixtures and existing gates, update BDD.
   Characterization checkpoint: checks/organization-create-result.json.
   Current root gates: bun checks/organization-create-flow-gates.js.
   Final evidence audit: bun checks/organization-create-flow-verify.js.
Skipped here: changing existing ownership, clone/move/archive and live mutations.
Characterization passed: exact WASM revision, four crypto matrices, 12 intercepted
SDK create requests, five source collection cases, one source organization filter
and nine actual SDK policy cases. Production creation is now implemented. Creation uses legacy
fields for every organization parent in this SDK; each cipher gets a fresh 64-byte
AES key. Scope access is insufficient for creation: Sync derives direct isMember from the
organization list and carries usePolicies plus effective policy type 5 into cache
marker 6. Save rechecks the source
Owner/Admin/provider exemptions, User/Custom applicability and collection rules.
Old caches missing these facts are explicitly unknown and cannot authorize creation.
Owner/Collections flow and fresh cipher keys are wired through Session/Desktop/GPUI.
Owned HTTPS/GPUI passed: 37 creates, 38 Syncs, 36 actual SDK decrypts, four crypto
matrices, 12 cache-role groups and 27 native frames. Six root gates including 29
existing tests, unchanged package versions, source-copy/doc/SDK audit all passed.
Evidence: checks/organization-create-flow-result.json. Next: resolve existing
organization clone/move/archive destinations after the current edit-format checkpoint.
Desktop collection controls require at least one selected editable collection;
the SDK's low-level unassigned-org endpoint does not authorize bypassing that UI
rule. Creation eligibility uses assigned && !readOnly, not canEditItems overrides.
Existing native org-blob edits preserve blobs while this SDK rewrites them as fields: resolve and
verify that known parity difference separately before claiming full write parity.

Organization Sync and scope integration:
1. server_org/server: replace the blanket org-cipher skip with source ready-key
   exclusion (unavailable differs from ready empty), retain per-row failures and
   scoped codec/permissions, and prune revoked views before projection without
   invalidating all organizations for a directory label/permission change.
2. organizations/desktop: expose a non-authorizing scope directory for All/My vault,
   org and direct collection membership; preserve global Trash/Archive behavior.
3. GPUI: add scope navigation inside the existing scrolling sidebar, scope list
   counts/search/folder candidates, reconcile removed scopes and clear account
   state on lock/switch. Guard personal creation in an org scope until org creation
   destinations are implemented; keep export, move and clone guards intact.
4. Verify original scope/key functions against owned backend and native fixtures,
   cache/password/shared reopen and revocation. Update BDD and verification.
   Final command: bun checks/organization-scope-gates.js.
No dependency or cache schema changes. New organization destinations remain next.
Verified: 48 original scope vectors + four original key-exclusion vectors, four
SDK/Session/Desktop matrices, actual GPUI cache/navigation/Lock with 14 frames,
29 existing tests, five root gates and shipping self-test. See
checks/organization-scope-result.json. Next: characterize source new-item format
policy, then implement organization creation/clone/move/archive destinations;
finish collection hierarchy and scope/filter memory with native input evidence.

Per-cipher Sync failure checkpoint:
1. vault.rs: add an explicit failure view with an empty subtitle; preserve old item decoding.
2. server.rs: isolate hydration/decryption per supported cipher, retain failed ciphertext,
   publish an empty failure view instead of stale secrets, deny failed-item access,
   and restore failure views without attempting to hydrate the damaged ciphertext.
3. server_cache.rs: authenticate payload marker 5 for failure views so previous readers
   cannot interpret them as editable records. Preserve existing cache roles and markers.
4. Update the existing self-check to prove mixed success/failure, no stale secret,
   ciphertext retention, access denial and subsequent recovery. No new test files.
   Final verification: bun checks/cipher-failure-gates.js after the owned cache probe.
Organization activation, destinations and GPUI scopes remain subsequent work.
Checkpoint verified: four source vectors, twelve failure rows, three cache roles,
three authenticated blob-type cases, 29 existing tests and five root gates.
Shipping self-test exited 0. See checks/cipher-failure-result.json; native GUI
failure-row rendering and real server acceptance remain unverified.

Current organization-vault work: complete the source organization/collection
access path, including legacy/V2 keys, cache, permissions, writes and GPUI scopes.
The current server projects organization ciphers with User/Org parent scopes,
directory permissions and GPUI navigation. Creation/clone/move/archive destination
flows and live-server write acceptance remain incomplete.

1. Characterization completed for the original KeyService user/provider-to-organization key chain,
   missing-key cipher exclusion and installed SDK key-store semantics with owned
   crypto material. Prove legacy/V2 users, AES/XAES organization keys, item-key
   isolation, revoked/empty keys, wrong-user keys and failed-batch behavior.
2. Fresh SDK context now initializes direct/provider organization keys per Sync
   and password/shared restore. Unavailable/null differs from Ready(empty); SDK
   errors preserve old context/metadata/cache. Successful membership is published
   and persisted before cipher projection, with stale org views pruned. Owned
   SDK/Session matrices exercise empty keys, failed batches and later cipher errors.
3. Shared Scope now routes field/blob projection and edit preparation through the
   actual User/Org parent. Preserve item-key material/attachments/unknown content;
   reject owner changes and unplanned rekeys. encryptedFor remains the user UUID,
   encryptedByKeyId uses the parent key. Org edit defaults false. Org-record cache
   payload_version=3 prevents metadata-only readers from opening unsupported data;
   absent/2 personal caches remain readable and cryptographic roles stay 1/2/3.
   Source new-org creation/encryption-format policy remains to characterize before
   wiring destinations; no org rows are enabled by this codec checkpoint.
4. Encrypted account/provider/organization metadata now travels Login→Sync→cache
   and password/shared restore. Optional authenticated payload_version=2 keeps
   roles 1/2/3 and old personal records readable; old readers reject new headers.
   Typed UUID/size validation, pending and backup barriers remain. Scoped restore
   now works; the organization/collection directory now persists under marker 4.
5. Desktop/GPUI organization/collection scopes, existing-item edits and lifecycle
   are wired. Next: organization create/clone/move/archive destinations using
   source policies and the characterized new-item encryption-format selection.
   Keep personal export scoped; do not expose organizations as personal items.
   Directory stage implemented: parse organizationsNew (fallback organizations), merge
   provider membership without replacing direct metadata, retain encrypted Sync
   collections, and project names with Org keys including failure/default-email
   handling. Port individual-vault collection policies with mismatched-org guards.
   Persist the optional directory under payload marker 4 so older record-only
   readers reject it, while absent/2/3 snapshots remain readable. Connect cipher
   delete/restore and organizationUseTotp to existing permission entry points.
   Org row activation and GPUI scopes now use per-cipher failure views and
   affected-organization invalidation before fresh projection. New destination
   writes remain gated. Final command: bun checks/organization-scope-gates.js.
6. Translate source permission/key/schema contracts into owned probes first, then
   fake HTTPS/native flows covering Sync/refresh/revocation/cache/Lock/restart,
   legacy/V2 and missing-key/error states. No real accounts/network or permanent
   tests. Verify source/SDK hashes, docs/BDD and the five root gates.

Integration facts from the current source:
- server.rs apply_sync now projects org ciphers, excludes missing keys in a Ready
  context and keeps unavailable-key failures as non-usable views. Restricted
  partialData remains excluded. Cache restore/edit use explicit User/Org scopes.
- server_cache::Snapshot now stores bounded encrypted account/provider/organization
  metadata with an authenticated payload-version marker. Legacy encrypted private
  keys survive Login/Sync/cache; Modern still owns the verified V2 user context.
  Offline SDK organization contexts and collection scopes now reconstruct.
- Personal permission(null) is permissive for legacy compatibility; source org
  cipher edit defaults false, viewPassword defaults true on null/missing, and
  missing delete/restore permissions default false. Do not reuse the personal
  compatibility fallback for organization operations.
- SDK provider workaround is possible with its public decapsulate/unwrap/
  encapsulate APIs and matches the original TS conversion. The generated probe
  covers AES provider keys and RSA-OAEP-SHA1 envelopes, not every wire variant.

Directory checkpoint: checks/organization-directory-result.json records 31 source
vectors, four actual SDK directory matrices, four Session/Desktop matrices,
96 codec regressions, nine cache-role groups and all five root gates/29 tests.
The source default-email name guard survives failure/cache/Lock; cipher lifecycle
uses delete/restore flags independently of edit, and org TOTP/new premium profile
flags follow the source entitlement boundary. Source-derived org/collection
metadata lives in encrypted payload 4, with prior 0/2/3 forms still readable.
Only owned data was injected; org Sync/GUI and destination/server-write acceptance
remain unfinished. Next: complete per-cipher source failure/view semantics, then
org/collection selection and the authorized create/clone/move flows.

Scoped codec checkpoint: checks/organization-blob-result.json records 96 SDK
reference-envelope roundtrips across all eight kinds, four scoped Session/cache
matrices, four context regressions, three cryptographic cache roles and three
org-marker role checks. Fifteen original TS request/response vectors and all five
root gates/29 existing tests pass. Org raw records use payload marker 3; original
metadata-only parsers reject it. Scope/ownership, parent IDs, existing item-key
material, attachment keys and unknown content are preserved. Source new-item
encryption policy, collection authorization/metadata, lifecycle/destinations and
GPUI/HTTP acceptance remain pending; this checkpoint does not enable org Sync.

The cryptographic characterization is a prerequisite, not organization UI support.
The probe changes no SDK/vendor/dependencies, shipping source or user data.
Evidence: checks/organization-crypto-20261208/probe-result.json and source-result.json.
There are now 142 AC headings; the prior 141 keys and 35 links are preserved.

Metadata/cache checkpoint: checks/organization-metadata-result.json records five
metadata groups, three cryptographic cache roles and real Session Sync/password/
shared restore without network or GUI. All five root gates and 29 existing tests
pass. No permanent tests, vendor/dependency changes, user cache migration or
organization access enablement. This checkpoint preceded the current SDK context
integration; the next action is now step 3 and full permission/collection/GPUI work.

SDK-context checkpoint: checks/organization-context-result.json records four
actual SDK context matrices and four real Session matrices (legacy/V2 × AES/XAES),
three cache-role regressions, all five root gates and 29 existing tests. Owned org
row injection proves pruning/persistence before a later cipher failure; it does
not certify org projection. SDK batch failure retains published context/metadata/
cache. Unchanged metadata avoids an extra v1 cache write; the existing backup and
reprompt assertions remain and pass. No vendor, lock, cache-format or permanent
test change. Org ciphers are still skipped pending scoped projection/permissions.

Current folder-tree keyboard checkpoint: implemented and verified against source tree/menu components.

1. Move the existing folder filter renderer to gpui_folder_filter.rs and share its
   exact visible-row projection between render and keyboard callbacks. Keep the
   original folder counts, subtree selection, unavailable rows and failure guards.
2. Add per-open keyboard state with stable row IDs/position fallback, native focus
   handles, one Tab stop and scroll tracking. Arrow/Home/End move focus only;
   Left/Right collapse/expand or visit parent/child; Enter/Space reuse selection;
   * expands sibling groups. Pointer actions and Clear return focus to the row.
3. Close/search/Lock/account lifecycle follows the existing menu/guards; clearing
   the menu search on close matches the original source. Native platform a11y and
   the flat sidebar's separate navigation are not certified by this tree change.
4. Execute original key-handler vectors and verify actual GPUI scenes/keys on an
   owned fake vault, including search fallback, empty, scroll, disabled state,
   selection and lifecycle. Keep non-secret/source/SDK and docs keys unchanged.
5. Source mappings/design/BDD updated; five native groups/processes, 25 source-key
   comparisons, four source active-index vectors, five root gates and 29 existing
   tests pass. No permanent tests, dependency/vault format/installed-app changes.
   Final command: bun checks/folder-keyboard-20261208/finalize.js.

Current window-startup checkpoint: invalid non-secret placement no longer blocks native access.

Before-fix evidence: checks/window-startup-20261208/before-result.json reproduces
two real native startup exits before UI for corrupt shared and corrupt legacy
geometry. The same launcher path failure also couples the independent capture
preference to window metadata. No vault/schema/monitor-forcing changes are needed.

1. window_state.rs: resolve/create the shared directory separately from legacy
   migration; reject retained pending writes on reads and saves, including no-op
   saves. Keep version-1 geometry and legacy migration behavior.
2. gpui_preview.rs: catch location/migration/restore failures after opening the
   own window, show a persistent placement notice, and attach observer/final save
   only when a shared path is available. Keep all draft/close guards.
3. gpui_screen_capture.rs: use the independent shared location without reading
   geometry; switch its only constructor caller. No screenshot preference change.
4. Reuse an owned private-desktop fixture: corrupt/oversize/overflow/pending,
   legacy migration and shared-path failure must keep an operable UI with notices
   and retained bytes; normal DISPLAY2 move/reopen regressions must still pass.
   No permanent tests, user settings, real browser/registry/clipboard or input.
5. Existing window BDD/source mappings and current evidence updated; all five root
   gates and 29 existing tests pass. Ten startup variants/five core groups, four
   geometry groups and six capture groups pass in 32 selected processes.
   Final command: bun checks/window-startup-20261208/finalize.js.

Current Settings checkpoint: Windows Allow screenshots implemented and verified.

1. Port the source desktop-wide preventScreenshots default false, inverse Allow
   screenshots checkbox, immediate native affinity and ten-second visible-window
   confirmation. Shared-unlock flags are internal source state, not a new manual
   Desktop settings toggle.
2. screen_capture.rs: bounded, versioned, locked atomic non-secret sidecar beside
   shared app window settings; retain invalid/pending files. Apply only to the
   borrowed own Win32 window through SetWindowDisplayAffinity. No vault/cache or
   dependency format changes, registry or installed-app writes.
3. gpui_screen_capture.rs/gpui_preview.rs: App preferences checkbox, source-style
   OK-only confirmation with Enter/Escape/ten-second rollback. Preview protection
   without persisting until OK; allow changes save immediately. Failed save restores
   previous affinity and reports errors. Lock/settings close cancel the preview;
   window/process close keeps the last confirmed preference. Revision guards reject
   stale timer callbacks. Default application behavior remains allowing screenshots.
4. Verify owned GPUI affinity readback, native confirmation, timeout/cancel/Lock,
   restart/global account scope and storage failure; execute source default/inversion
   vectors and keep original SDK hashes. No permanent tests or real capture tools.
   Final command: bun checks/screen-capture-20261208/finalize.js.

Risk: never claim screenshot prevention when the OS application failed, and never
persist an unconfirmed preview that could make the next window unreadable. Windows
display affinity is an OS capture feature, not a guarantee against every recorder.

Windows geometry recheck: four groups/eight private-desktop GPUI processes preserve
DISPLAY2 x/y/w/h, including close before debounce, minimized/maximized close and
restart from another build directory. No product placement change was justified.
User-launcher identity remains pending. Evidence: checks/window-position-result.json.
Earlier missing check artifacts are historical; use the new checkpoint in
VERIFICATION.md for current retained evidence.

Current keyboard plan:

1. gpui_preview.rs/gpui_item_keyboard.rs: add a list focus scope and item-ID cursor
   over the actual filtered/ranked rows. Arrow/Home/End move and scroll without
   opening details; Enter uses existing selection/reprompt flow; Space toggles the
   existing batch selection with live permission and 500-item limits.
2. Keep native row buttons/checkboxes and whole-row hover. Expose a visible list
   focus border and cursor marker; reconcile/reset cursor on filtering, data, Lock
   and account navigation. Reuse one selection boundary for checkbox and keyboard.
3. Verify native key bindings through GPUI dispatch_keystroke after explicitly
   drawing the owned private window's current scene. Cover offscreen navigation,
   filtering/empty/search errors, protected opening, batch cap and dialog/Lock/
   account guards. No physical input, real browser/registry, new dependencies or
   permanent tests; full platform screen-reader/tree navigation remains separate.
4. Update design/BDD and run affected native flows plus root gates. Final command:
   bun checks/item-keyboard-20261208/finalize.js.

Implemented and verified: ten native legacy/V2 keyboard cases and ten guard
regressions pass with forty successful owned processes. Batch-cap cases each
dispatch over 1,000 actual key presses and produce over 1,000 scene frames; native
row controls, protected proof, filtered/error results and same-ID account/Lock
reset pass. Existing tests: 29; five root gates pass. SDK 79 files/dependencies
remain unchanged. Scene/layout/event verification is not full pixel/a11y proof;
other tree/global keyboard and whole-app parity work remains.

Risk: stale cursor IDs or keyboard events must never open/select another account's
item or bypass reprompt/policy. Resolve IDs through the current search result and
existing backend permission checks at the action boundary.

Current guard fix plan:

1. Reproduce manual Switch/Add behind real Delete/Archive dialogs in an owned
   GPUI fixture; retain failing output before changing production code.
2. gpui_preview.rs navigate: include delete/archive confirmation in the shared
   modal guard, preserving existing dirty-editor, settings and pending-auth paths.
   All navigation callers use this guard; no SDK/session/storage format change.
3. Exercise legacy/V2 delete/archive/dirty/settings/password-hint cases, both
   Switch and Add blocked, then allow navigation after explicit cancellation.
   Run the affected existing multi-account flows and root gates after native
   processes exit; update BDD/status without adding permanent tests.
4. Final command: bun checks/account-guards-20261208/finalize.js.

Implemented two confirmation checks in the shared navigate guard. Both before-fix
native failures reproduce. Ten new guard cases and fourteen manual navigation
regressions pass on legacy/V2 with fifty successful owned processes, plus 29
existing tests and five root gates. Original SDK/dependency hashes and 141 docs
acceptance headings/35 local links remain. No new permanent tests. Other pending
auth/modal states, full visual/a11y and generic runtime recovery remain incomplete.

Risk: a confirmation opened for one account must not survive routing into another
account. Generic full-runtime reattachment remains unresolved; inspected SDK
close/start APIs cannot transfer a peer's recorded state through public methods,
and replaying an existing key as a new ManualUnlock remains invalid recovery.

Current manual-switch implementation:

1. Add bounded, identity-only account-order metadata with atomic writes and a
   separate lock; keep startup/cache formats unchanged. Order known usable accounts
   by MRU, retaining corrupt/pending data with a visible failure.
2. Desktop: enforce the source five-server-account admission limit before password,
   SSO/device/signup auth; count known authenticated/online-only and in-memory
   identities. Existing accounts remain switchable. Preserve idle/suppression when
   parking a session and expose only the selected non-secret identity.
3. GPUI: use a native account popover with email/host, Locked/Unlocked, MRU and Add
   account/limit state. Centralize manual/automatic/local selection, park the old
   session without Lock, clear the old UI after the backend is leased, and route
   from the actual returned identity/status. Full Sync only an unlocked remote
   switch; errors keep the selected account and show the real failure.
4. Keep pending-editor/modal/auth guards. Cancellation locks the actual completed
   target, never the parked account; navigation never publishes a manual Unlock.
   New jobs bind the actual foreground before suspending it for auth/IO.
5. Verify owned GPUI manual switch/add/local/locked/MRU/limit/error/cancellation
   and real SDK state, plus regressions and final root gates. No permanent tests,
   SDK changes, credential persistence or speculative restart-recovery API.

Current native evidence: all fourteen manual-switch GPUI/WASM cases pass for
legacy/V2 keys, with twelve previous retirement GUI cases and ten core/WASM
regressions. Two fresh processes verify MRU/startup identity after closing. The
source capacity predicate and MRU sort bodies execute separately. Copied native
bodies match production; original SDK 79 files and dependencies are unchanged.
All 29 existing tests and five root gates pass. Final command: bun checks/manual-switch-20261208/finalize.js.
Dirty editor/modal/pending-auth runtime coverage and whole-app visual/a11y remain;
the checks above prove the listed data/lifecycle flows only.

GPUI retirement and retained-session navigation are implemented and verified:

1. DesktopVault: attach the current typed sharing controller before dispatching a
   worker. Every explicit/server-deletion sign_out retires that account before
   deleting records; any failure locks its session and retains the actual error.
   A stopped runtime still permits safe retirement/deletion without a new queue.
2. GPUI: remove global restart on sign-out, clear a failed sign-out's exposed UI,
   and bind inactive unlocked identities as retained accounts. Restoring an existing
   retained session gets its own navigation job, without suspension/manual Unlock.
3. Saved-account restoration after logout reuses an existing unlocked session;
   normal locked-account SSO/password routes stay. Do not restart sharing around
   retained open keys when no runtime remains. Full switcher status/order/limit UI
   and generic restart reattachment remain separate unfinished requirements.
4. Verify actual private-desktop GPUI explicit/server-triggered logout, held other-
   account Lock, storage failure and reauthentication, plus scoped runtime regressions.
   Final: bun checks/gpui-retirement-20261208/finalize.js after five root gates.

Twelve actual GPUI/WASM/proxy cases pass for legacy/V2: explicit sign-out, server
deletion, a Windows no-delete file handle, stopped sharing during a borrowed
revision worker, cancelled retained navigation and inactive expiry while borrowed.
Two multi-account and eight single-account regressions also pass. All 44 selected
processes exit normally; 29 existing tests and five root gates pass. Original SDK
79-file hashes and dependency hashes are unchanged; docs retain 141 ACs/35 links.
The native fixture seeds two real logins and holds requests/workers; retained
binding, sign-out, result handling, navigation and timeout bodies are production.

Manual Switch/Add entry points now retain the old session and expose source
statuses/order/MRU/max-five behavior. Existing pending-editor/auth guards remain;
their runtime manual-switch coverage is still missing. Automatic saved-account
selection restores a retained unlocked target without a new Unlock event. Generic
full-runtime reattachment with a held remote Lock remains unresolved; the stopped-
runtime GUI case has no queued A Lock.

No SDK/cache format change, new design surface or permanent test files. Risk:
incorrect worker identity could delete/retire another account; derive identity from
the actual opened session at the deletion boundary, not visible text fields.

Previous runtime checkpoint: account-scoped SDK peer lifetimes.

1. shared_unlock_driver.rs: add a private scoped driver over the existing bounded
   driver. Filter SDK users to its protected account, cancel only its pending
   callback on retirement, and fence timestamp IO before account deletion. Preserve
   the standalone driver API and global validation/failure handling.
2. shared_unlock_runtime.rs: keep up to five original SDK peer lifetimes, sharing
   the existing encrypted renderer client. Binding removal/pause revokes eligibility
   while retaining recorded state; forget_account cancels only a signed-out peer.
   Other accounts keep their recorded state, pending requests and timestamps.
3. Exercise actual sign-out/relogin with a held Lock on the other account in both
   foreground/inactive routes, plus existing runtime/timeout/background cases.
   Do not enable retained-session UI or alter cache/wire/SDK formats in this step.
4. Final verification: bun checks/account-peer-20261208/finalize.js after the owned
   orchestration and five root gates; update affected docs with exact limitations.

All 32 original WASM cases pass: four actual account logout/relogin cases with
held foreground/inactive B Lock, two previous multi-account cases, eight single-
account regressions, ten expiry cases and eight background Unlock cases. A stale
binding/config result cannot recreate a retired peer. Retired callbacks cannot
enumerate/read/write/enqueue through their scoped driver; the common host stays up.

Verification exposed a separate protected-context catalog race. Enumeration now
shares a catalog lock with save/forget, always before per-account locks. A forced
interleaving reproduces Account context disappeared before the fix for both key
generations; after the fix logout waits for the two-account snapshot, then a new
snapshot contains only the remaining account. Four owned native cases pass. The
runtime checks lifecycle revision before consuming stale metadata/configuration
errors. Expiry retains its original direct SDK Lock path and storage failure notice.

These are 68 successful owned processes including the before/after catalog proof.
No GPUI retirement/switcher proof is claimed. Direct bitwarden-threading 4.0.0 was
already resolved transitively; no dependency version or pinned SDK body changed.

Risk: retiring the wrong peer could expose a previous login's key or lose another
account's pending Lock. Match canonical account identity, revoke its driver
generation before retirement, and retain original SDK bodies. This is memory-only;
no migration. Permanent tests and speculative restart-state APIs are skipped.

Held-Lock/runtime replacement is now a reproduced defect, not just an unproved
race. Four actual SDK WASM/proxy/runtime cases (legacy/V2 × quiet rebind/existing
session reannouncement) keep foreground B open after its Lock was persisted and
its held request was revoked by close. Quiet replacement advertises Locked while
Desktop remains open; reannouncing the existing key sends a fresh Unlock to the
browser. Twelve owned processes exit normally. No product source or SDK body was
changed. Evidence: checks/restart-held-lock-result.json.

GPUI now uses scoped retirement before record deletion, retains inactive bindings
and reuses unlocked saved targets, as verified above. The manual Switch/add-account
UI and full-runtime recovery remain. Do not reattach old keys through a new manual
Unlock event. No speculative cache schema, vendor protocol patch or permanent
tests are in scope.

Inactive-timeout publication is implemented and verified:

1. Invalidate one account's queued driver actions while preserving its live gate
   and every other account, so outbound expiry Lock needs no config refetch.
2. Publish expiry for an already-bound protected identity, including while paused,
   without adding accounts or changing foreground. Ignore stale lifecycle events.
3. Run the existing expiry capability from GPUI's timer even while its worker owns
   Desktop; refresh the capability when the backend is replaced.
4. Original WASM/runtime passes ten legacy/V2 expiry cases (normal, held request,
   suppressed, paused and timestamp-storage failure), plus eight single-account
   regressions. Two isolated GPUI windows run the original timer while a worker
   owns Desktop. All 38 processes exit normally. Evidence and root gates:
   checks/inactive-timeout-result.json.

The GPUI fixture supplies retained bindings and controlled inactive age; it does
not prove the still-unwired account switcher. Production timer/worker/capability
bodies are unchanged in that fixture. Storage notices no longer assert that the
vault did not change: local expiry can already have removed its keys when sharing
persistence fails, whereas a received Lock can fail before application.

No retained-session switching enablement, schema, SDK or registry change here.
Restart/held-Lock ordering and UI status/order/limit remain required.

Background Unlock is implemented and verified at backend/runtime level:

1. Desktop keeps the selected route as non-secret memory state, updated by actual
   open/switch and valid auth entry points, separately from encrypted startup IO.
2. Shared route validation returns foreground/background. The protected driver
   context still authorizes every request; inactive subject/key checks remain.
   Background cache/SSO restore uses the target's grant, never another pending
   foreground flow, and inserts only into the inactive-session store.
3. Background Lock/suppression never fall through to another foreground session.
   Keep all IO outside selection/session mutexes; persist only a cloned non-secret
   identity draft after a committed background bootstrap, with visible failure.
4. Eight original WASM cases pass with legacy/V2 keys: shared cache, fresh SSO,
   no-master Connector and a gate change during held background Sync. They check
   distinct foreground contents, locked/login/local/pending-SSO routes, unchanged
   startup identity/reprompt, wrong keys and no online fallback from an existing
   snapshot. Eight prior single-account cases also pass (32 owned processes).
   Exact source/SDK/dependency/docs and root gates: checks/background-unlock-result.json.

No cache schema, SDK protocol, registry or GPUI retained-session enablement in
this step. Connector automatic initial unlock is skipped only in the fixture seed
to isolate shared receipt. Inactive timeout publication now follows above;
restart ordering and retained-session UI/status/limit remain.

Per-account driver/runtime decisions are implemented. Unchanged account decisions
retain their request generation; each runtime account owns its binding/config
revision, feature result and error. Live-config workers are bounded to five.
Existing single-account GPUI callers retain their public entry points; the new
bind_accounts/refresh_account APIs serve the retained-account work below.
Original WASM/real proxy cases cover two environments/UUIDs, stale config,
unrelated vs own-account request revocation and account-scoped notices. The
persisted-Lock/pause hypothesis is narrowed by actual evidence: the rejected Lock
is retried at the same timestamp by the original SDK timer after resume, and then
locks the real session. No SDK change is needed for that observed case.
Background Unlock now follows above. Restart during a held Lock, UI retained
bindings and timeout publication remain required before enabling GPUI.
Evidence: checks/multi-account-runtime-result.json. No cache/wire-format, pinned
SDK body or registry change. Final verification is the owned orchestration and
five root gates; this checkpoint does not complete multi-account/UI parity.

Backend inactive-session foundation is implemented and exercised through two
actual owned HTTPS accounts plus a local vault, with legacy/V2 keys and actual
production-driver callbacks. It is not enabled in GPUI. The fixture proves
switching without HTTP, independent expiry/suppression, scoped Lock/logout,
duplicate-auth rejection, UUID isolation, failed-preflight retention and backend
destruction with surviving metadata handles. Per-account runtime/WASM evidence
now follows above; the remaining Lock ordering and UI/GPUI proof stay required.
Evidence: checks/account-sessions-20261208/runtime-result.json. Final source and
root gate evidence is recorded separately in checks/account-sessions-result.json.

Current multi-account change (in progress, not enabled in GPUI yet):

1. Add a memory-only store of inactive unlocked sessions. Move owned sessions,
   retain each account's online route and numeric idle policy, clear reprompt/
   search state on switch, and expose only non-secret identity/expiry capability.
   The UI must be able to expire inactive keys even while its worker owns Desktop.
2. Switch backend active accounts without opening a different account's contents
   or networking for a locked/logged-out target. Keep logout/Lock scoped to the
   intended account; backend destruction clears every retained key.
3. Replace the single selected-account driver/config gate with per-account live
   decisions/generations. Route shared actions to active or inactive sessions;
   handle durable Lock/cancellation races before enabling retention in the UI.
4. Wire source-style account switching/status/order/limit and per-account timeout
   publication into GPUI. Do not publish a manual Lock merely for navigation.
5. Verify actual multi-account HTTPS/IPC/GPUI, isolation, expiry, logout, pending
   auth and stale-key behavior, then final root gates and exact docs evidence.

Step 1/2 APIs may be verified independently, but the existing GPUI Switch behavior
stays in place until step 3/4 preserve remote Lock and timeout safety. No cache
format/schema change or permanent tests. The full inactive-account goal remains.

Implemented Windows browser-host checkpoint: six production-core groups, three
executed upstream generator/map methods and six actual isolated GPUI lifecycles
pass. Generated Chrome/Firefox manifests launch the real proxy; original SDK WASM
completes four encrypted Main/Renderer Discover RPCs and clean shutdown. Registry
construction is replaced by an owned fake only in the fixture; no real registry
or installed browser was touched. Fresh root gates and exact source/SDK/dependency/
docs hashes are recorded in checks/browser-host-result.json.

Actual Windows registry/installed-browser delivery, dev-extension discovery,
Appx/other OS registration, inactive-account parity and the remaining requirements
stay open. The six-step implementation/verification scope was:


1. Generate source-compatible Chrome/Firefox stdio manifests for the sibling
   harbor-vault-proxy.exe and six source Windows browser registry locations.
   Keep official origin/extension allowlists, name and framing unchanged.
2. Separate registry IO behind an internal boundary. Preflight both user/machine
   and 32/64-bit views; preserve foreign registrations. Recheck ownership before
   each user write. Bound and validate registry strings and manifest files.
3. Serialize owned manifest updates, preserve unknown/pending files and surface
   partial failures. Do not add install options or change cache/IPC formats.
4. Wire startup off the GPUI thread and display a dedicated browser notice that
   sharing config updates cannot erase. Missing proxy must fail before registry IO.
5. Verify source vectors, owned manifests, conflict/failure/retry cases and actual
   GPUI worker lifecycle with a fake registry boundary only. No live registry,
   installed browser or existing Bitwarden registration may be changed by tools.
6. Final root gates and exact source/dependency/docs evidence; actual browser/OS
   registration/delivery remains unproved until separately exercised.

Completed mode verification: 12 original WASM→runtime/driver/Desktop cases and
four direct TDE permission denials pass with legacy/V2/no-master keys. Two actual
isolated GPUI master-password lifecycles verify the post-bootstrap Lock route.
The pre-fix failure is retained: an SSO grant incorrectly forced online-only Lock
despite a valid password cache. Desktop now uses actual Session cache capability.
Fresh root gates and source/docs hashes: checks/shared-bootstrap-modes-result.json.

The backend fixture skips automatic Connector/device unlock to isolate receipt;
it does not prove the full automatic UI composition or a live IdP/account. No
permanent tests, installed browser host or registry changes were made.

Next complete change: source browser host manifests/registration/delivery, then
simultaneous inactive-account unlock and the remaining parity requirements.

Completed first-login shared bootstrap checkpoint (standard SSO master-password accounts):

16 actual runtime/WASM cases and two actual isolated GPUI lifecycles pass; final
source/docs/SDK/dependency integrity and root gates are recorded in
checks/shared-bootstrap-result.json. Protected auth-only seeds precede actual
resume/profile/crypto/Sync. No installed browser, live IdP, physical input,
connector/TDE bootstrap or simultaneous inactive-account proof is claimed.

Implemented step:

1. Save authenticated SSO identity in the existing protected sharing context after
   profile validation, before key unlock. Token/key stores stay separate; cached
   metadata still cannot mint identity.
2. Reuse actual SSO grant/profile, approved/connector key verification and full
   Sync. Reject setup, policy barriers and invalid identity/key; generate no keys.
3. Desktop received Unlock uses an eligible pending SSO grant, otherwise a verified
   snapshot. Only a missing snapshot may use a protected grant; corrupt snapshots
   must not silently fall back. Recheck cancellation/selection around IO and commit
   memory atomically. Persist verified cache outside the selection mutex.
4. Enable GPUI sharing on eligible authenticated locked SSO routes; keep browser,
   OTP and new-key setup disabled. Preserve no-echo and full sensitive UI reset.
5. Verify owned HTTPS/WASM/GPUI bootstrap and failure paths, then root gates and
   exact docs/source evidence. No schema/dependency change or permanent tests.

Browser registration, simultaneous inactive accounts and remaining parity follow.

Current GPUI/runtime checkpoint is implemented and verified in
checks/shared-runtime-result.json: eight actual runtime/WASM cases and two
isolated actual GPUI lifecycles. Main/Renderer discover/peer startup, bounded
controller/worker ownership, live config, selection invalidation, manual events,
received UI reset and fatal notices are connected. A post-close same-account
bind regression was found and fixed. Root gates and unchanged source/dependency/
docs identities are recorded there; no permanent tests or installed host.

Next complete change: source browser host registration/delivery and authenticated
first-login shared bootstrap; simultaneous inactive-account unlock and broader
parity remain required. Preserve current snapshot checks and account isolation.

Completed GPUI/runtime step:

1. Add an owned Windows runtime around Host/SDK clients/peer/driver. Start both
   discover handlers, set destinations before peer start, and bound controller
   commands. Expose suspend/bind/manual observation and the existing request queue.
   Fetch live config outside the UI thread; refresh settings/destinations and
   preserve fatal storage notices. Close all owned tasks/pipe handles explicitly.
2. Separate the protected flag snapshot from live authorization. The driver's
   explicit live gate may enable a feature that was off at login, while context,
   settings, TDE proof and pending-write checks remain mandatory. Produce an
   opaque local-unlock snapshot from the actual Session key on the existing worker.
3. Wire GPUI startup/timer/job completion, saved-account selection and Lock/close.
   Suspend shared requests during jobs/transitions; publish only actual local
   unlock transitions. Received actions use the same UI reset/preferences/data/
   agent lifecycle, without a manual echo. Consume suppression and show dedicated
   sharing notices without overriding vault-operation errors.
4. Verify the runtime against original WASM over owned pipe/proxy and live config
   changes, then actual GPUI lifecycle with owned accounts/isolated fixtures.
   Preserve fake TLS, profile seeding and any UI control hooks in checks only.
5. Final root fmt/strict Clippy/existing tests/all bins/rustdoc and evidence/docs
   integrity. Browser registration, first-login bootstrap and simultaneous
   inactive-account parity remain required subsequent work; no permanent tests.

Current driver checkpoint: src/shared_unlock_driver.rs implements the actual
pinned SDK driver over protected accounts and a bounded 32-command application
queue. Commands bind UUID/server/device, selected account, generation and an
explicit live feature gate. Duplicate UUIDs across environments are rejected.
Permission/trust/settings/identity are rechecked before/after cache IO; the final
selection check and memory mutation share a mutex with selection/driver close.
Cancellation uses the existing commit control. No received action publishes a
manual event. Same-account open state and master reprompt remain intact.

The native void timestamp callbacks now persist/reload actual disk state. A
failed read/write stops the host through its cloneable stop signal, and the
original fatal reason survives later Closed callbacks. Protocol reads reject
interrupted pending writes under the account file lock, while the existing
public state reader still exposes previous bytes for recovery. The old behavior
is reproduced in pending-before.log and the new fault paths pass. If a received
Lock cannot persist its timestamp, IPC stops and the vault remains unchanged;
the application must surface Storage, not claim the vault locked.

Forty driver cases and ten original WASM→production proxy/pipe/Noise/peer/driver→
Desktop/cache cases pass (60 owned processes). They include V1/V2/no-master,
TDE trust, master reprompt, inactive/local/setup routes, stale selection, cancel,
queue full, receiver close, duplicate UUIDs, persisted-lock rejection and real
timestamp IO failure through the encrypted pipeline. Root gates/hashes and the
source adapters are recorded in checks/shared-driver-result.json. The only new
direct dependency is the already-locked async-trait; pinned SDK bodies stay intact.

At the earlier driver checkpoint the next work was to consume the queue in GPUI and update selection/destinations/live config;
invalidate pending shared keys before manual Lock/account transitions, publish
manual events with actual session keys, handle suppression effects, and surface
fatal/storage errors. The driver is currently for the native single active vault;
simultaneous inactive-account unlock parity, first-login shared bootstrap,
browser registration/delivery and broader parity remain required. No permanent
tests, installed browser host or live account was used in this checkpoint.

Current account-context checkpoint: src/shared_unlock_account.rs records a
bounded, DPAPI-protected logged-in UUID, supported web-vault URL, decryption mode
and last-authenticated feature flag. The record binds canonical server/email and
this device; it includes no password, bearer or user/device key. Server captures
the whitelist from authenticated token/config data, binds UUID/email after full
Sync, then Desktop's common completion persists after cache commit. A cached
password restore does not mint or replace this context.

Account reads validate DPAPI/binding/filename and reload sharing settings, the
password-change barrier and actual TDE device proof. Lock keeps the record;
full account cleanup removes it before caches, with retry retained on failure.
Password-only invalidation preserves it. UUID rebinding and corrupt/future/
oversized/pending records fail without overwriting prior bytes. Five owned store
groups, a separate process restart and 24 Desktop HTTPS cases pass with legacy
and original SDK V2 keys, including no-master, TDE trust choices, disabled flag,
cache/Sync failure, visible context-save failure, cache-only restore and failed
logout/retry. Final root gates/hashes: checks/shared-account-result.json.

The last-authenticated feature flag still needs the source's live config updates.
The account checkpoint is metadata/preflight; the later driver checkpoint above
now covers received apply and durable callbacks separately. GPUI lifecycle/live
config/manual publication/bootstrap and browser registration remain required.
No permanent tests or installed browser/live account operation in this account
checkpoint. Full parity remains open.

Current IPC checkpoint: src/ipc.rs and the portable pinned native vendor workspace
now provide production Main/Renderer backends and separate Noise clients. The
source protocol bodies are preserved; all 1,050 prior lock packages/checksums
remain, with nine registry and three local additions. Connection-bound sources,
normal/forwarded wrappers and Main-only browser group resolution match executed
source services. Eleven actual pipe runtime groups include 14 source comparisons;
22 original TS vectors run separately. Ten original WASM interop cases traverse
the production backend/proxy/pipe/Noise with V1/V2, destination/account denial,
persisted-lock rejection, replay/tamper, 160 KB fragments and restart. Both local
encrypted RPC directions and canonical typed key encoding are checked on every
native launch. Host close releases the pipe and wakes old/new receivers even
when backend/client clones survive. Final root gates and hashes are recorded in
checks/ipc-backend-result.json. No permanent tests per CLAUDE.md.

The account context and received-action driver are implemented in the subsequent
checkpoints above. Bootstrap/GPUI lifecycle, manual events, live config and browser
registration/delivery remain required. The host factory is not started by GPUI
yet; fixture accounts do not prove a live application feature. Full desktop
parity is still in progress.

Shared-key cache staging/opening now passes 19 owned HTTPS flows, two approved-key
password-v2 cases, two SDK-signed version-ordering vectors and one historical v1
image. Password login writes v2; successful v1 restore preserves exact encrypted
bytes as legacy-v1 before upgrade. Shared-accounts/version 3 uses a distinct HMAC
domain, UUID-bound AAD and no raw user key. No-master accounts gain no password.
Both signed security versions are verified before timestamp selection, preventing
rollback across partial dual saves. Primary password reprompt and password-change
barriers stay in force. Success invalidation preserves the sidecar; logout/error
cleanup removes it. Details and five root gates: checks/shared-cache-result.json.
SDK/GPUI dispatch is still unwired; cache existence/settings alone are not an
authentication or trusted-device proof.

Shared-unlock disk state and TDE proceed hooks now pass five owned store groups,
four actual source TS choice vectors, 200 competing writes and 18 Desktop HTTPS
flows. src/shared_unlock_state.rs binds a bounded record to canonical server/
email/subject, reloads it on every read, and serializes atomic settings/timestamp
writes with an account lock. TDE JIT, device/admin approval and master-password
navigation persist !Remember; unchecked also clears allow-desktop. Native open,
restricted setup, required-password-change and expired-SSO logout clear only that
account's sharing state; DPAPI device proof remains. Root fmt/strict Clippy/29
existing tests/all-bin/rustdoc gates pass in checks/shared-state-result.json.
No peer event, cache format or user key changes. SDK-generated manual/received
lock timestamps, destinations and shared-key opening are not wired yet. No GPUI
or physical-input claim is made by these worker/store probes.

Production Windows native-messaging transport now has native_messaging framing/
announcement types, a current-user-only named-pipe listener and standalone
harbor-vault-proxy. Twenty owned runtime groups pass source announcement parity,
1 MiB native-endian framing, exclusive bind, actual protected DACL inspection,
connection IDs, targeted/broadcast replies, partial reads, malformed clients and
teardown with browser stdin open. Four original WASM↔pinned Rust cases traverse
the production proxy and Windows pipe with V1/V2 manual/received events, 160 KB
encrypted fragmentation and native restart/session invalidation/re-handshake.
The peer/account driver is still a fixture. No installed browser host/pipe,
registry, user account or trust store is operated. Remote rejection is configured;
other-user/remote-machine connection attempts are not part of this proof.

Final checks: current root fmt, strict all-target/all-feature Clippy, existing
tests, all-bin build and rustdoc, recorded in checks/native-pipe-result.json.
No permanent tests per CLAUDE.md. The account disk store now exists; its SDK driver
callbacks, cache/vault opening, host registration UI and GPUI wiring remain open.

Next: connect shared unlock to the native-messaging transport, account lifecycle,
remembered lock timestamps and settings. The isolated native adapter in
checks/shared-native-20261208 now compiles the pinned peer/Noise source and passes
12 Rust↔original WASM cases: V1/V2 keys, bidirectional events, destination/account/
origin boundaries, stale lock, replay/tamper, 160 KB fragmentation both ways and
session invalidation/re-handshake across a Rust process restart. The additional
pipe-probe now connects this adapter to the production Windows transport; it is
not wired to the production app account lifecycle, vault/cache or GPUI yet.

Earlier source research in
checks/shared-unlock-20261208 passes five real WASM peer cases over owned memory
backends, 37 actual TS settings/driver/peer-method vectors and five existing
upstream Rust timestamp tests. These do not prove native OS transport or vault
integration at that historical checkpoint. Production transport changes are
recorded separately in checks/native-pipe-result.json.

Use SDK VERSION 42c83915711d555a032d577a8f6b05f1efafde8a, matching the installed
0.2.0-main.1277 WASM. The Desktop native Cargo dependency's c5e53d3 revision is
older and lacks the peer-state and persisted-lock driver hooks. Do not use it
as the protocol source. The unpublished shared-unlock crate is available as
source; crates.io package 4.0.0 was not found. Preserve the pinned upstream
Noise/peer engine and licenses rather than inventing a replacement protocol.

Ordered shared-unlock implementation plan:

1. Native dependency adapter: isolated pinned bitwarden-ipc/shared-unlock source
   now runs against existing published SDK 4 types. Twelve interop cases pass
   with real Noise encryption and no plaintext test-support feature. Eleven
   source files have only native FFI-gating/export adaptations; encryption,
   fragmentation and peer bodies remain pinned. A tiny threading adapter adds
   the upstream tokio::spawn wrapper absent from the published threading crate.
   source-diff.json and scoped Cargo.lock record changes; root dependencies are
   unchanged. Preserve the adapter and fixture for the next integration proof.
2. Account-scoped settings/store is implemented with source false/false defaults,
   fresh timestamp reads, protected updates, TDE proceed writes and native logout
   cleanup. This store is not an authentication/device-trust proof. Connect SDK
   callbacks and live destinations next; untrusted TDE must still be denied by
   the real driver, and shared bootstrap must establish trust before continuing.
3. Native-messaging host/proxy: production Windows listener/proxy and owned
   encrypted pipe interop pass. Source wrappers/forwarded originalSource and
   connection classification are exercised in the adapter fixture. Move the
   backend/dependency adapter into the production account lifecycle next;
   registration/delivery artifacts remain pending. Never overwrite installed
   Bitwarden hosts or mutate browser trust during owned probes. Keep current-user
   pipe isolation: Noise NN does not authenticate an active MITM.
4. Desktop account driver: enumerate logged-in server subjects with their exact
   source web-vault URL; validate subject/server and current account again at
   key application. Shared Lock/Unlock must not reannounce manual events.
   Persist remote/manual Lock timestamp before calling Lock; a reloaded peer
   must reject older unlocks. Keep received user keys in zeroizing memory only.
5. Vault/cache boundary is implemented and verified separately. Connect the
   authorized account driver to Session::unlock_shared_cache next. Preserve
   validated subject/decryption context across Lock/relaunch, require trust for
   TDE, and do not infer authorization from the cache or its plaintext header.
   Legacy identity is absent until a valid authenticated profile binds it; never
   invent a UUID or bypass setup/policy barriers. Full key-rotation lifecycle and
   GPUI shared unlock remain separate proofs.
6. Peer lifecycle and UI: initialize destinations before start/announcement;
   feature flag and per-account settings update destinations live. Desktop
   shares only with Browser; the extension's desktop setting is opt-in. Wire
   manual/received events, logout removal, Lock/relaunch and timeout suppression
   without feedback loops. Include source browser-integration status/controls
   and TDE shared bootstrap; do not expose an inert sharing checkbox.
7. Verify original SDK interop, origin/account/permission boundaries, stale/
   equal timestamp lock preference, restart/nonces, vault item proof, manual
   and received Lock/Unlock, timeout policy and GPUI lifecycle on owned isolated
   peers. Final gate: fmt, strict Clippy, existing tests, all-bin build and
   rustdoc. Keep native/wire/driver/visual evidence distinct; add no permanent
   tests per CLAUDE.md. Broader platform/browser/visual parity remains active.

Fresh TDE JIT provisioning is now connected to the native app. In addition to
12 original SDK, 26 TS method-body and six Rust crypto/model contracts,
checks/tde-jit-20261208 passes 18 owned Desktop HTTPS cases and nine actual GPUI
executions. Typed Logged in!/Continue setup replaces the new-account approval
dead end. Existing-key approval/password/offboarding routes remain separate.

Implementation sequence (native setup completed; shared unlock still open):

1. src/sso.rs and src/sso/tde_registration.rs: DeviceApproval previously could
   strand a new no-password/no-admin account. Added typed new-account setup state,
   bound profile and auto-enroll organization lookup, with retryable loading.
   Preserve existing-key approval, forced password setup/offboarding, admin-reset
   and Key Connector precedence. Never use empty-key registration for an account
   that already has Key, PrivateKey or AccountKeys.
2. Setup crypto: reuse Client::crypto().make_user_tde_registration and the
   generated user_key.key_id(), verified against source field trees. It makes
   V2 account crypto, fresh device keys and recovery wrapping. No KDF or new
   master password belongs in this flow.
3. Send source request order: flag off POST accounts/keys (parse JSON response),
   PUT org/user reset-password-enrollment, then optional PUT device/keys. Flag on
   sends one sso-jit-provision-finish/trusted-device POST containing keys,
   organizationId, accountRecoveryKey, optional deviceKeys and invite=true for
   Desktop Noop invite. Device identifier selects the legacy device path; it
   is not an extra field in the combined source request.
4. trusted_device.rs and pending state: only after every SDK-equivalent write
   succeeds persist the returned protected device key, including when Remember
   is unchecked (source still returns/stores it). Verify profile crypto before
   Session/Sync exposure. Prevent duplicate trust PUT after registration. Treat
   accepted partial writes as requiring sign-in again rather than replacing
   accepted keys on retry; recheck subject/MP/empty keys after generation.
5. desktop.rs: public Continue worker and retry/loading transitions; auth-only
   checkpoint/online unlock for no-master accounts. The former connector_account
   field/accessor is now online_account in Desktop and GPUI for both paths.
   Reuse account-scoped cleanup,
   cancellation, commit Close/Escape guards and late-result handling. Never
   create an offline password cache without actual password wrapping.
6. gpui_sso.rs: source Logged in! title, remember-device subtitle/checkbox/hint
   and Continue; keep existing approval choices for existing users. Source
   shared-unlock preferences disable sharing when Remember is false; shared
   unlock itself remains a separate required subsystem, not a fake toggle.
7. Owned HTTPS plus actual GPUI cases: both flags/Remember choices, original
   item proof, scoped DPAPI key, partial failures/changed identity, retry,
   Lock/restart and busy Close/Escape. Reconcile existing docs/BDD; no permanent
   tests per CLAUDE.md. Final verification: owned matrix followed by root fmt,
   strict all-target/all-feature Clippy, existing test, all-bin build and rustdoc.

Risk: legacy registration has three separate writes and no cross-service
rollback. Source only publishes host V2/device/unlock state after all succeed.
Owned HTTPS/GPUI checks now exercise storage, routing, actual item decryption,
Remember on/off, load retry, partial writes, post-generation identity changes,
scoped DPAPI proof, Lock/restart, real logout modal and held Close/Escape.
No live organization/account, physical input, full visual/a11y or crash recovery
guarantee is claimed. Shared unlock, org/shared vaults, packaged callbacks and
other OS stores remain required by the broader reconstruction.

Initial-password implementation now replaces the SetMasterPassword placeholder.
New SSO JIT generates V2 crypto with registration_kdf; existing TDE recovery
permission and trusted offboarding wrap the verified original user key. Without
old-key proof, encrypted account metadata routes to a readonly warning and
confirmed Log out. Admin-reset precedence is preserved.

Completed implementation sequence:

1. Typed restricted setup state in src/sso/initial_password.rs; full Sync,
   bound profile/org/policy checks and retryable requirements loading.
2. SDK crypto in src/sso/initial_password/crypto.rs; source modern JIT and
   offboarding requests, legacy keys=null permission request. Explicit API KDF
   selection reuses registration.rs; no fresh keys for existing TDE.
3. Source write ordering: JIT org keys before password POST, optional separate
   recovery PUT before publishing host crypto. Permission updates MP metadata
   after password POST, then loads org key and enrolls recovery. Offboarding
   updates wrapping then signs out. Accepted partial writes require signing in
   again; retry cannot regenerate accepted crypto.
4. Desktop intercepts old-key Sessions before exposing/cache publication; GPUI
   has source titles, password/confirm/hint, strength/breach/policy, risk/logout
   modals and retry/readonly states. Close/Escape wait during key commit.
5. Profile subject, current MP status and crypto are rechecked after expensive
   key generation and before the write; old offline cache is barred before
   mutation. Successful setup verifies actual profile crypto before Session.

21 owned Desktop HTTPS cases and all five root gates pass with 29 existing
tests. Fourteen actual GPUI executions also pass; see VERIFICATION.md.
Source research retains 18 SDK, 35 TS class-body and seven Rust crypto cases.
No permanent tests, dependency upgrade or vault/cache format migration added.

Remaining: fresh TDE JIT provisioning, packaged callback, org/shared vaults,
other OS stores and full physical/visual/a11y/live interoperability. Password
creation and recovery are separate writes; no cross-service rollback or crash
recovery guarantee is claimed. The full reconstruction remains active.

Key Connector new-account checkpoint is verified: 23 Desktop HTTPS cases and
18 actual GPUI process executions, all with the root lock, including five retry
variants at each layer. The final fixture records 515 application requests with
three intentional transport resets. Source-style retry keeps confirmation on
failure, generates fresh keys only for a still-empty account, and stops without
another submission when the server already accepted account crypto.
All five ordinary root gates pass with 29 existing tests. The external image
lock was released; target/debug/harbor-vault.exe and all root binaries were
updated. Temporary helper sources/manifests were hashed and removed; evidence,
fixture data/certs/logs and compiled probes remain. No permanent tests added.
Consolidated evidence: checks/connector-enrollment-result.json.

Existing-master migration is now connected and verified: 30 Desktop HTTPS cases,
11 actual GPUI executions including real modal Escape/Enter, guarded WM_CLOSE
and Escape during key commit, cache barrier, old-item preservation and connector
Lock/reconnect. All five root gates pass with 29 existing tests. Evidence:
checks/connector-migration-result.json. No permanent tests or live actions.

Next required broader work: other JIT,
packaged callbacks, other OS stores, organization-vault behavior and remaining
original docs/design/BDD requirements. Migration source requires SSO plus a
managing Key Connector organization, excludes Admin/Owner/provider users, Syncs
before the remove-password page, preserves the original user key, and changes
local master-password/decryption metadata after success. Do not continue means
Leave organization only after a Leave now confirmation; never generate new
account crypto for an existing vault. Native SDK v4 has no high-level
migrate_to_key_connector method; the executed JS SDK contracts now define the
native orchestration. No live migration or organization action was run.

Historical source research before the now-implemented native route: 22 original JS SDK
cases preserve both V1/V2 encoded user keys and an existing encrypted item;
18 executed original TypeScript controller cases cover organization selection,
conversion ordering/errors and the leave confirmation. Evidence lives in
checks/connector-migration-20261207. The source-only checkpoint is retained as historical evidence.

Existing-master migration implementation plan (now implemented; details and limits in VERIFICATION.md):

1. `src/server.rs`, `src/sso.rs`: retain typed SSO provenance and validated
   organization migration metadata through the initial full Sync; current
   Session drops organization metadata and goes directly to normal vault use.
   Select the first enabled organization excluding Admin/Owner/provider users,
   and re-Sync/revalidate its ID, URL and account before confirmation/commit.
2. `src/key_connector.rs`: use SDK `KeyConnectorKey::make` and
   `encrypt_user_key` on the existing decoded user key, never new-account
   registration or `derive_key_connector` (which derives the old master key).
   Source migration GET must deserialize a valid key: valid body selects PUT;
   empty/malformed body, HTTP or transport error selects POST. Upload a fresh
   32-byte connector key, then POST only `keyConnectorKeyWrappedUserKey` to
   `/accounts/key-connector/enroll`. Preserve existing account keys/items.
3. `src/desktop.rs`, `src/sso/connector.rs`: retain authenticated grant and
   original unlocked session behind a restricted migration route. After vault
   success, clear master unlock/cache metadata and switch to connector options
   plus the existing online-only DPAPI checkpoint/Lock/reconnect path. A failed
   SDK migration triggers source logout; never claim atomic rollback or leave
   a password-unlock cache active after accepted migration. Retire any ordinary
   vault-open path that bypasses required conversion.
4. `src/gpui_sso.rs`, `src/gpui_preview.rs`: source remove-password page with
   organization, authenticated connector hostname/info, Continue with log in,
   and Do not continue -> Leave organization warning -> Leave now/Cancel.
   Confirmed leave POSTs `/organizations/{id}/leave` and forces Sync before
   returning; cancellation does not leave. Reuse worker commit/Close guards.
5. Extend owned fixtures for real HTTPS and original GPUI workers across
   eligibility, V1/V2 old-item preservation, source failure/logout, confirmed
   leave/Sync, cancellation, grant restart, and old password-cache cleanup.
   Reconcile existing BDD without adding permanent tests (CLAUDE.md).

Risk: connector upload and vault enrollment are separate irreversible server
operations; leave removes organization access. Implement explicit native user
actions, operate only owned fixtures, and keep precommit cancellation separate
from committed worker completion. No live account action, dependency upgrade,
vault key rotation, extra options or storage-format change is part of this step.
Final verification: ordinary root fmt/strict Clippy/test/all-bin build/rustdoc
plus the owned HTTPS/native matrix; source probes alone cannot pass this gate.

Key Connector new-account confirmation/enrollment plan:

1. Establish source/SDK wire contracts for domain confirmation, organization
   lookup, V1/V2 generation and legacy versus invite-aware finish endpoints.
   Source Desktop has no open organization invite state; retain its Noop
   acceptance behavior, without adding unrelated invitation handling.
2. Add a native confirmation view for no-master/no-wrapped-key accounts, with
   organization-name fallback, authenticated connector hostname, Continue with
   log in and Do not continue. Bind confirmation to account/subject/server/
   organization/URL and clear it on changed grants or cancellation.
3. Generate through installed SDK crypto and source V1 KDF rules; send only
   connector key to the connector and wrapped/account keys to the vault API,
   in source order after explicit native confirmation (V2 GET then PUT/POST;
   V1 POST). Use existing independent
   commit guard for cancellation/Close. Never replace an existing account's
   keys through the new-user path. Preserve error visibility and document
   non-atomic cross-service outcomes; no speculative durable secret journal.
4. Re-read and validate authenticated profile before Session/Sync. Reuse the
   enrolled connector checkpoint/Lock/reconnect/Sign out flow; keep generated
   plaintext only in memory. Existing-master migration and other JIT methods
   remain separate required broader-goal work.
5. Verify owned HTTPS, executed SDK wire oracle, independent crypto, V1/V2/
   feature flags/domain/source fallback/account changes/partial failures/
   cancellation/Close, native confirmation and existing enrolled/cached flows.
   Update BDD/docs without changing 141 AC keys/35 links, remove owned helper
   sources, then run fmt + strict Clippy + existing tests + all-bin build +
   rustdoc as the final verification command set.

Risk: accepted connector key upload cannot be rolled back by UI cancellation.
Only owned fixtures/oracles are operated; no live organization or account data
is migrated. New persistence format and cross-service crash recovery are not
part of this change. Full enrollment and migration remain in the active goal.

Enrolled Key Connector checkpoint: 28 Desktop cases, five native flows and
eight static source/SDK contracts pass. Final owned HTTPS proof records
228 requests across identity/API and a separate connector origin.
Legacy/V2, original data, refresh/retry/cancel, DPAPI grant Lock/restart/Sign out,
old encrypted-private metadata hydration, lost grant and cached-password fallback
are covered. Native input is programmatic on an isolated desktop. No live server
or full visual/a11y proof is claimed. Enrollment/JIT/master migration, shared
unlock/other OS and remaining full parity stay in the goal.
Final five gates pass with 29 existing tests. Twenty-six owned helpers were
hashed/removed and the fixture stopped. Original 141 AC keys/35 links remain.
Consolidated result: checks/key-connector-result.json.

Key Connector enrolled-account unlock plan:

1. Add a small bounded HTTPS/bearer user-keys client and use installed SDK
   KeyConnectorKey decryption, including source legacy wrapping. Reject unsafe
   URL schemes/credentials/query/fragment and redirects. Add only the already
   resolved v4 API model dependency; no dependency upgrade or data migration.
2. Give Session a distinct KeyConnector proof, retaining rejection in password
   and device approval paths. Check authenticated subject/email/profile crypto
   and connector status before original-key Sync; no offline password cache.
3. Follow source eligibility: keyConnectorOption + hasMasterPassword=false +
   wrapped Key. Automatically unlock after SSO/OTP/resume and expose retry.
   Refresh/profile guards and cancellation apply around connector IO. New-user
   confirmation/enrollment and existing-master migration remain separate required
   follow-up, never a fake successful unlock or an unintended bearer request.
4. Preserve the existing DPAPI authenticated-grant checkpoint for connector
   sessions before exposing the vault. Lock/restart can revalidate/refresh and
   fetch again online; Sign out removes the grant. Store neither connector nor
   user plaintext keys; do not change existing password/device cache formats.
5. Connect GPUI worker/retry/message paths, then verify owned HTTPS legacy/V2,
   binding/URL/error/refresh/cancel/restart/offline behavior and native flows.
   Update source BDD/docs, remove owned helpers and run fmt, strict Clippy,
   existing tests, all-bin build and rustdoc as the final command set.

Risk: the connector is a separate authenticated endpoint; its 401 must not be
mistaken for identity-server revocation. Cross-origin bearer delivery uses only
the validated URL from the authenticated grant, never a user-entered field.
JIT/enrollment/migration/shared unlock/other OS/full parity stay in the goal.

Admin approval checkpoint: 27 Desktop cases, six native worker/action flows,
seven static source contracts and 281 owned HTTPS requests pass. This includes
long-lived/pending/approved cross-process state, legacy/V2/no-master original
keys, protected identity bindings, actual Sign out retention, missing/denied
replacement, failed cleanup/trust retry and automatic SSO committed Close/Lock.
Admin private context is DPAPI-protected independently of auth-only grants.
Full visual/a11y, live IdP/admin/account, JIT/Key Connector/shared unlock and other
OS stores remain broader follow-up. Evidence: checks/admin-approval-20261207.
Final five gates pass with 29 existing tests. Twenty-nine owned helper files were
hashed/removed; fixture stopped. Consolidated result: checks/admin-approval-result.json.
Original ordered 141 AC keys and 35 local links remain intact.

Admin approval plan:

1. Add a bounded DPAPI store for one long-lived request per canonical
   account/server/subject/device. Retain it across Back/Cancel/Lock/logout; store
   only the request identity/creation and private key, never raw vault keys.
2. Extend the existing requester with authenticated type-2 admin POST, protected
   restore/local fingerprint, authenticated GET and missing/denied replacement.
   Keep standard type-0/code/15-minute behavior. Admin requests have no invented
   client TTL; transport remains bounded/cancelable without expiry.
3. Restore/check an existing admin request before trusted-device SSO unlock,
   without automatically creating a request. Approved original-key proof must
   pass profile/subject/crypto/Sync and existing trust commit guards. Clear the
   one-time request only after successful key validation; surface storage errors.
4. Wire capability-gated Request admin approval, source waiting text/fingerprint
   and Back without Resend into GPUI workers; preserve current choices/OTP/cache.
5. Verify owned HTTPS/WSS, restart/long-lived/missing/denied/foreign/protection/
   cancellation/storage paths, standard requester regression and native UI, then
   update existing BDD/docs without changing AC keys/links. Remove owned helpers
   and run fmt + strict Clippy + existing tests + all-bin build + rustdoc once.

Risk: persisted private request material must remain DPAPI-bound; invalid or
unwritable records must not be overwritten or treated as successful approval.
Existing formats and user settings remain readable. JIT/Key Connector/shared
unlock/other OS remain broader follow-up; this plan does not operate live admins.

SSO device approval/Windows trust checkpoint: 36 Desktop cases and seven actual
GPUI flows pass on owned HTTPS/WSS and isolated Windows desktops. Five original
source contracts were checked statically; independent WebCrypto/WASM verifies SDK
trust wrapping for legacy/V2 keys. Cross-process trusted SSO, opt-out, original
standard requester, scoped DPAPI, failed storage retry without duplicate PUT,
lost/invalid trust, Back/Resend/Cancel and committed-close/late-result guards have
runtime evidence. Setup flags are classified, not a completed setup workflow.
Admin/JIT/Key Connector/shared unlock/other OS and full visual/a11y remain open.
Thirty owned helper files were hashed/removed and the fixture stopped. All five
final gates pass with 29 existing tests; consolidated evidence is
`checks/sso-device-result.json`. The original 141 AC keys/35 links are preserved.

SSO device approval/trust plan:

1. Extract the existing type-0 RSA/fingerprint/anonymous SignalR requester into
   a shared controller; keep unauthenticated password-token continuation intact.
   Source Desktop uses type 0 even after SSO, but re-fetches with the existing
   bearer through /auth-requests/{id}; do not add a second token exchange or a
   known-device gate to the authenticated route. Approval lifetime stays fifteen
   minutes independently of the SSO bearer/locked-account lifetime.
2. Extend SSO's authenticated grant with source decryption-option capabilities,
   Remember this device (default true), waiting view and Back/Resend/Cancel.
   Refresh/revalidate before authenticated approval IO and before Session/Sync;
   retain the original profile subject/key binding and restricted-reset behavior.
3. Use installed SDK DeviceKey trust/decrypt APIs. Send only the three source
   wrapped-key fields to /devices/{identifier}/keys after a verified user key is
   available. Store a Windows DPAPI-protected device key only after server success,
   bound to canonical account/server/device/subject. Keep it across Lock/SignOut,
   matching source clearOn []; report storage/network failures without claiming
   trust. Persist the source trust choice and consume/reset it only on success.
4. On later authenticated SSO, use advertised trusted-device wrapping with the
   protected key, verify account crypto/profile before opening and retain normal
   refresh/expiry/cancellation guards. Lost or invalid local proof cannot bypass
   device approval; use source trust-loss handling. No arbitrary user-key write.
5. Connect native workers/timers/options/focus and source BDD. Verify real owned
   HTTPS/WSS and independent legacy/V2 key wrapping, existing standard requester,
   trust opt-in/out/restart/scoping/failed storage/cancel and native flows. Remove
   owned helper sources, preserve 141 AC keys/35 links, then run fmt, strict Clippy,
   existing tests, all-bin build and rustdoc as the final verification command set.

Admin-request persistence, JIT/Key Connector, shared unlock and other OS stores
remain required broader-goal follow-up. No live user request/account/device is
operated by verification. Existing v1/v2 cache formats remain readable; device
proof is separate from master-password offline cache and remembered 2FA.

Standard device requester checkpoint: 23 Desktop cases, eight native flows, nine
executed TS model/API cases plus actual Desktop Noop view-cache binding proof.
Independent WebCrypto legacy wrapping and pinned WASM V2 state cover original-key
Sync/offline cache v2, invalid state/account/key, cancellation, resend and
online-only behavior. Back discards context and reopening creates a new key/phrase
as the Desktop DI requires. Earlier cached-Back/suspended-expiry expectations are
superseded and excluded. Owned HTTPS/WSS fixtures handled 252 HTTP requests with
no assertion errors. Programmatic native input ran on isolated desktops; live
account, physical/full visual/a11y and real long-idle proof are not claimed.
Forty-eight owned helper sources were hashed/removed; fixtures stopped. Artifacts
are in `checks/device-login-20261207` and `checks/device-desktop-back-20261207`;
consolidated result: `checks/device-login-result.json`. Five final gates and
29 existing tests pass; original 141 AC keys/35 local links remain. Authenticated
SSO Unlock-only/admin requesters, trust enrollment/OS unlock and full parity remain
active.

Login-with-device implementation plan (standard AuthenticateAndUnlock flow):

1. Add cache v2 for sessions that receive an approved user key without a master
   password. Preserve v1 reader/writer bytes; v2 authenticates wrapping/KDF/
   identity metadata and derives the payload key from the supplied user key.
   Do not store the raw user key in v2 payload; offline master proof unwraps the
   existing server key before opening it. Existing old readers reject v2.
2. Share the authenticated Session construction/Sync/reset pipeline between
   master-password and approved-key proofs. Validate authenticated profile and
   existing signed/private-key state. Keep identity independent of persistence.
   Accounts without a usable master-password wrapping stay online-only until
   trusted-device setup exists; do not add a master-password prompt to device
   login or silently expose protected items without their verification method.
3. Port known-device gating, RSA-2048/SPKI/local fingerprint, 25-character access
   code and source type-0 POST with Device-Identifier. Use the actual anonymous
   WSS/SignalR MessagePack approval notification, not REST polling. Bound frames,
   nesting, timeouts and request lifetime; stop old transport on resend/cancel.
   Re-fetch matching request with its secret access code, then decapsulate the
   original user key using the installed SDK. Never use a server fingerprint.
4. Exchange the source password grant with accessCode as password and request ID
   as authRequest; keep supported OTP/new-device/email/remember continuations and
   original challenge deadline. No raw master password, private request key or
   access code on disk/logs; suppress secret query URLs in network errors.
5. Connect native known-device visibility, source fingerprint/wait/resend card,
   async notification/token/verification workers, Cancel/Escape and late-result
   guards. Resend after twelve seconds creates a new key/code/phrase and retires
   the old attempt. Return to normal Login on cancellation or terminal failure.
6. Verify actual source models/API/SignalR codec, old/new cache compatibility,
   independent RSA/key wrapping and real HTTPS/WSS Desktop/native flows using
   owned fixtures. Cover denial/expiry/stale IDs/keys/cancel/2FA/invalid crypto,
   no data before authenticated approval, original-key offline unlock where
   supported and explicit online-only behavior. Update docs/BDD; remove owned
   helper sources; run fmt, strict clippy, existing tests, all-bin build, rustdoc.

No live notification/approval or user account/window is operated by probes.
Authenticated SSO Unlock-only requests, admin requests, trust enrollment, device
OS unlock and the broader source parity goal remain required follow-up; this
standard requester path must not be reported as those flows.

SSO in-memory locked refresh checkpoint: 25 Desktop cases, seven actual GPUI
constructor/worker/action/WM_CLOSE flows and six extracted actual TS API-error
cases pass. Seventy-seven production-path fake HTTPS requests have no fixture
assertion errors. Legacy/V2 original-key/offline unlock, unchanged fresh deadline,
failed-profile retry/staleness, admin restriction, retained remembered proof,
storage failure using new memory tokens, scoped 401/403/invalid_grant cleanup and
synchronized cancellation pass. Deadlines are coherently injected in Instant/UTC
and the protected record; no real long-idle/sleep-resume proof is claimed. Native
input is programmatic; no live account/user window/system trust operated.
The existing per-base FileLock already prevents concurrent backend access;
packaged second-instance focus/URI delivery remains pending. All five gates pass
with 29 existing tests and current binaries; 21 owned helper sources were hashed/
removed and fixtures stopped. Consolidated: `checks/sso-wait-result.json`. Broader
goal remains active.

SSO in-memory locked refresh plan: keep the authenticated locked route visible
when only its access token expires; browser/OTP still expire after five minutes.
At Unlock, use the same protected token whitelist and refresh helper as restore,
retain original keys/options/features and memory-only remembered proof. Update
in-memory rotated credentials before profile IO and keep a profile-check flag
until all identity/key/reset guards pass; retries cannot skip failed profile
verification or reuse an old rotated refresh token. Extract the existing profile
guard once for both entry points. invalid_grant and authenticated profile 401/403
share scoped cache/auth-record/sign-out cleanup; GPUI returns to Credentials.
Verify original-key legacy/V2, wrong proof, profile retry/staleness/admin reset,
cancellation/rotation/storage failures and actual native wait→Unlock flows using
owned fixtures and throwaway probes, then docs/BDD and five gates. Packaged second-instance delivery, requester/trust, platform and remaining full parity stay open.

SSO restore refresh checkpoint: 26 cross-process Desktop cases, four actual
GPUI startup/worker/WM_CLOSE flows and 19 actual TS model/request/threshold cases
pass. Fifty-seven production-path fake HTTPS requests have no fixture errors.
V2/legacy original-key and offline unlock, optional response fields, rotation
before profile retry, invalid_grant scoped saved-cache/sign-out cleanup, storage
failure and synchronized cancellation before/after rotation are checked. No
user windows/accounts/system trust operated; physical/full-page/a11y remain open.
Twenty-three owned helper sources are hashed/removed; fixtures stopped. Final
five gates pass with 29 existing tests; current native binaries are built.
Consolidated: `checks/sso-refresh-result.json`. Long-running locked-
route refresh, packaged second-instance focus/URI delivery and broader goal remain active.

SSO restore refresh plan: allow a protected auth-only record with an expired
access token to reach the original refresh-token endpoint. Within five minutes
of expiry, POST only refresh_token/client_id/grant_type with source Device-Type;
validate a bounded Bearer response and replace only token/lifetime fields.
Retain encrypted key/KDF/options/features/subject and never import extra response
metadata. Persist rotated tokens before profile IO; current profile identity,
keys and reset guards still precede the locked route. invalid_grant uses shared scoped sign-out and saved-cache cleanup; transient errors retain it; cancellation removes late writes.
Missing expires_in uses JWT exp only for scheduling, never identity proof.
Keep the record schema/cache formats and already-unlocked Session path unchanged.
Verify actual source request/model against an owned HTTPS cross-process probe,
expiry/rotation/optional fields/failure/cancel cases and actual native startup,
then docs/BDD and final five gates. Long-running in-memory locked-route refresh,
packaged second-instance focus/URI delivery and the broader device/trust/platform
flows remain required follow-up; this restore step does not complete that scope.

SSO restart checkpoint: 21 cross-process cases and four actual native GPUI
constructor/discovery/worker/action flows pass, including original WM_CLOSE,
legacy/nested/V2 original-key unlock, offline cache, scoped cancellation,
tamper/binding/expiry/revocation/current profile checks and admin restriction.
The separate DPAPI auth-only store retains only validated encrypted-key grant
metadata and original deadline; master proof remains required. Old remembered
DPAPI compatibility passes both directions. Twenty production-path fake HTTPS
GETs, no fixture assertion errors; initial validated grants are synthetic seeds.
No physical-input/all-page/a11y/live IdP proof. Expired-grant refresh and the
broader requester/trust/Key Connector/JIT/platform/organization goal remain open.
Evidence: `checks/sso-restart-20261207`; all five final gates pass with 29 existing
tests, 22 owned helper sources hashed/removed and fixture stopped. Consolidated:
`checks/sso-restart-result.json`. Broader goal remains active.

SSO restart plan: extract the existing DPAPI implementation without changing
remembered-device ciphertext/binding, then add a separate authenticated-account
store. Persist only a validated grant, encrypted wrapping metadata, feature
snapshot, authenticated subject and original expiry; exclude code/verifier/OTP,
password/user key and remembered 2FA proof. Bind DPAPI entropy to account/server/
device. Native account discovery reads metadata only; selecting/restoring it
unseals in a worker, checks original expiry and revalidates authenticated profile
before showing the locked SSO route. Resume cannot read/cache vault items; normal
master proof/Sync/cache commit still applies. Cancel forgets the scoped grant;
window close retains it, successful cache commit cleans it up. Existing caches
and metadata formats stay unchanged. Verify isolated cross-process DPAPI/SSO
restart, wrong binding/tamper/expiry/revocation/cancel/failure and old remember
compatibility, then docs/BDD and final five gates. Refresh of expired auth-only
grants, requester/trust/JIT/Key Connector and other platforms remain open.

Native approval runtime checkpoint: nine actual GPUI worker/action flows pass on
owned Win32 desktops/profiles, including original WM_CLOSE hook, focus, duplicate
submit and Lock before/after PUT commit. Nineteen fake HTTPS API requests; no
user windows/accounts operated. Wrong file-operation text in cancellation/close
paths is corrected. Owned PNG before/after catches and verifies white primary
text; 22 shared action callers now use explicit primary_action instead of an ID
color whitelist. Primary contrast is 5.78:1; screenshot text-region white pixels
change 0→81. This one viewport/programmatic-action proof does not establish
physical input, all-page pixel or a11y parity. Evidence:
`checks/approval-native-20261207`; requester/push/trust and full goal remain open.
Final five Cargo gates pass with 29 existing tests and current native binary
builds. Seventeen owned helper sources were hashed/removed; fixture stopped and
no owned probe remains live. Consolidated: `checks/approval-native-result.json`.

Native login-approval verification plan: build an owned GPUI adapter with an
authenticated synthetic Session, fixture CA and isolated profile/Windows desktop.
Exercise the real Settings/load/answer workers and dialog action scope, busy
guard, empty/error states, Escape and Lock before/after PUT commit. Reuse the
actual native window-close hook and deliver WM_CLOSE only to the owned HWND.
Capture a rendered owned window if supported; distinguish action/runtime proof
from physical input or accessibility proof. Fix observed failures in production,
then re-run affected probes and the five Cargo gates; retain hashes/results,
remove owned helper sources and stop the fixture. Broader goal remains active.

Login-request answering checkpoint: 16 actual public Desktop flows pass from
owned authenticated Session seeds, plus five malformed vectors. Independent Bun
HKDF/EFF fingerprint and WebCrypto RSA decryption verify the source phrase and
unchanged legacy/V2-XAES keys. Valid replacement key/answered/expired/foreign
account, failed GET/uncertain PUT, consume-before-retry and synchronized cancel
during re-fetch all pass. Native Security button/dialog is implemented; runtime,
physical/pixel/a11y and live-account proof remain pending. Evidence:
`checks/login-approval-20261207`; broader requester/push/trust work remains open.
All five final Cargo gates pass with 29 existing tests and current native binary
builds. Nine owned helper sources were hashed/removed; fake HTTPS fixture stopped.
Final evidence: `checks/login-approval-result.json` (29 production API requests).

Login-request answering plan: source Desktop approval dialog → pending request
lookup/latest selection → locally derived fingerprint and device/location/time →
explicit Confirm access/Deny access → re-fetch validity → SDK unsigned user-key
encapsulation → source PUT response. Add typed immutable review in
`src/auth_requests.rs`; Session owns bearer/key/IO, Desktop owns reviewed state,
GPUI exposes the source dialog from server Security settings. Bind review to the
same account/environment and original public key; never accept a UI-supplied
replacement key. Reuse TransferControl to cancel before the PUT commit; Lock
clears review and discards late results. Verify SDK crypto and fake HTTPS
success/denial/expiry/changed/answered/cancel/error cases plus final five gates.
No unsolicited live approvals or messages. Requester-side key receipt,
auth-only persistence, push notifications and TDE trust enrollment remain part
of the broader goal; they are not replaced by this answering-side flow.

TDE continuation checkpoint: six actual source route/capability vectors, five
malformed payloads, expiry/Cancel/Key Connector guards and an authenticated-grant
seed through public Desktop choice → wrong/correct password → original-key HTTPS
Sync/cache/offline unlock pass. `checks/tde-choice-20261207` retains evidence.
GPUI choice is implemented; its runtime/input/visual verification remains pending.
All five final Cargo gates pass, including 29 existing tests and current native
binary builds. Eight owned helper sources were hashed/removed; the fake HTTPS
server stopped. Final checkpoint: `checks/tde-choice-result.json`.

TDE continuation plan: preserve the source SSO routing priority for trusted-device
accounts, including accounts that still have a master password. `src/sso.rs`
will retain the authenticated password capability and require an explicit choice
on Device approval before master-password proof; `src/desktop.rs` and the GPUI
SSO card will expose that choice through the existing cancellable worker. No key,
grant deadline, cache or authenticated identity changes during the choice. Reject
the action for passwordless, OTP/browser, Key Connector, canceled or expired
states. Verify source routing/capability vectors and actual transition code with
an owned throwaway probe, then the existing five Cargo gates. Update docs/BDD.
Device/admin approval, trust enrollment, JIT and Key Connector remain required
follow-up work; this step does not implement or claim those flows.

SSO checkpoint: source URL/token models and native development browser/PKCE/
localhost → OTP → existing master-password unlock are implemented. Thirty-one
public Desktop flows, two original remaining-lifetime cases, thirteen raw HTTP
cases plus port/expiry/preconnect and six source URL vectors pass. Eleven actual
GPUI worker/action flows pass on an owned isolated Windows desktop/profile.
Fixtures recorded 156 production-path HTTPS requests plus 41 URL-registration
helper requests with no assertion errors. Before-fix probes caught address-family
fallback and empty-preconnection abort; native reserves all resolved localhost
addresses per port and ignores incomplete/disconnected preconnections. No cache
or items before master proof, no reset of original token lifetime, and no late
unlocked route after Cancel. Source hashes and docs/BDD evidence are retained in
checks/sso-flow-20261207. Final five gates are tracked in gates.json.
All five final gates passed, including 29 existing tests; 22 owned helper sources
were hashed/removed and fake servers stopped. Built native binaries include this
path; no user's browser/window/vault or system trust was operated.
Next: source TDE/device approval, Key Connector/JIT, auth-only persistence and
startup/discovery/packaged delivery, organization vault and full native visual/
physical/a11y. Do not close the broader goal from this SSO checkpoint.

SSO implementation plan: port source Desktop development localhost callback,
64-character state/verifier and S256 PKCE, source web-vault URL and state suffix.
Bind only localhost ports 8065–8070; own one listener per attempt, bound request
size/time, validate state before accepting code, and close on cancel/expiry/drop.
Exchange authorization_code with the original redirect/verifier/device fields;
reuse supported OTP providers without applying password-login identity policy.
Keep bearer/grant memory-only until master-password proof unwraps the original
key, verifies V2 state and reaches normal Session/Sync/cache commit. Authenticate
the profile email before selecting unlock salt; do not use an entered email as
proof of the authenticated identity. GPUI must include Start/browser-wait/OTP/
master-unlock/Cancel, with fresh fields/entities on exit and late-result discard.
Classify TDE/Key Connector/new-user paths explicitly; their approval/enrollment
remains part of the full goal and must never be disguised as a master-password
success. Packaged OS protocol delivery remains pending; use actual source dev
loopback path for the current unpackaged build. Source differential + owned local
HTTP/HTTPS/native probes, docs/BDD and final five gates; no permanent tests.

Mandatory password-change checkpoint: source TS service/API/request/KDF/unlock
models and original SDK crypto generated 30 oracle fixtures. All 30 public
Desktop flows pass with 278 HTTPS requests and 160 SDK eligibility cases.
Direct/2FA/sticky/admin/V2, PM31088 on/off, BOM/NEL, token KDF drift/Argon2,
current/new/policy/warnings/cancel/HTTP/expiry/malformed grants, cache barrier
restart/account-scoped Logout and cleanup-without-resubmit are verified. New
passwords open unchanged items online/offline; old passwords reject. Independently
re-encrypted pre-discriminator cache retains legacy normalization; wrong password
and discriminator tamper/unknown reject. Six actual GPUI worker/controller flows
pass on an owned isolated Windows desktop/profile with 30 further HTTPS requests,
including actual Weak/Logout dialogs, No preserving fields/entities, wrong-current
correction, Updated cleanup, wiped credentials and replaced input entities.
Physical input/pixel/a11y/live account remain unverified. Evidence is retained in
checks/password-change-20261207; no permanent testcase. The temporary guard is
replaced by restricted native change flow; broader docs goal remains active.
All five final gates passed, including 29 existing tests; 20 owned helpers were
hashed/removed and fixtures stopped. Only visibility-assignment spacing changed
after native probes to satisfy strict clippy; final hashes record the delta.
Next priorities remain source SSO/organization access, other providers/platform
delivery and full visual/input/a11y verification; do not close the overall goal.

Completed implementation plan retained for reference: replace the temporary policy
error with a typed restricted grant after token/key verification. PendingChange
owns user key, bearer, original unlock proof and settings in memory only; it must
not expose vault data or create an account cache. Desktop/GPUI show source update
master password form (current/new/confirm/hint, source meter, breach checkbox,
warning/No and policy checks), including admin-recovery reason and Logout.
Preserve a single config snapshot: PM31088 controls stored unlock salt versus
email for new authentication/unlock, default false; PM27060 remains independent.
Obtain applicable source password policies from authenticated Sync without
decrypting/rendering its ciphers, using SDK-verified policy eligibility/merge.
POST /accounts/password sends current hash plus new authenticationData/unlockData/
hint; admin PUT /accounts/update-temp-password omits current hash. Derive with
published crypto/core models and preserve user key, signed state and item data.
Before send verify current-password decryption and policy, then prevent racing
Cancel; after HTTP success mark Updated before local cache cleanup, so cleanup
retry cannot submit again. Logout removes only this account's cache and clears
secrets/UI undo; do not rotate account keys or add a JS production runtime.
Verify actual source/SDK payload and key round trips, fake HTTPS direct/2FA/admin,
negative/current/policy/warnings/cancel/HTTP/cleanup flows, isolated native cards,
docs/BDD and final five gates. Broader goal remains active.

Password-policy prerequisite checkpoint: 47 actual source model/evaluator cases
match native; seven malformed policy cases reject. Thirteen public Desktop flows
passed with 49 fake HTTPS requests: only none/off/pass/new-device reach Sync and
offline cache unlock; direct/connect/2FA sticky/eased/final/cascade policy failures
do not, and existing admin/token guards retain precedence. Actual Desktop DI is
Noop for invites, so web invite acceptance is not a Desktop parity requirement.
Five final gates passed, including 29 existing tests; nine helpers removed,
fixture stopped, evidence retained in checks/password-policy-20261207.
Immediate next implementation is native /change-password, including source new
authentication/unlock payloads and logout; this guard is not its completion.
Source follow-up already located: libs/angular/src/auth/password-management/
change-password/default-change-password.service.ts verifies current password by
decryption, preserves userKey, and sends PasswordRequest with masterPasswordHash
(current auth hash), authenticationData (new), unlockData (new), masterPasswordHint
to POST /accounts/password. Admin recovery uses PUT /accounts/update-temp-password
with new auth/unlock/hint and no current-hash field. Component logs out after
success. Check source InputPassword kdf/salt loading before choosing new data
salts; auth and unlock may currently differ. Do not use the installed SDK's old
make_update_password hash/newKey response as the modern wire request, or generate
a new user key during password change. Preserve current API guards until the
restricted grant/form/service and successful logout/cache handling are verified.

Password-change salt audit found another required distinction: source login /
makeMasterPasswordAuthenticationData normalize with ECMAScript trim then derive
raw UTF-8 KDF material, while SDK master-password user-key wrapping/unwrapping
uses its own normalization. Reuse exact material derivation for auth and retain
the SDK unlock path. Existing cached master-key derivation must keep its original
normalization by default; new caches add an authenticated kdfSaltNormalization
metadata discriminator. No eager cache rewrite/backfill or silent fallback.

Desktop auth scope correction and password-policy prerequisite: actual Desktop
ServicesModule imports JslibServicesModule, whose invite binding is Noop and
registration finish binding is DefaultRegistrationFinishService. Desktop has no
override; that finish service omits all web invite fields. Preserve the native
unsupported-invite boundary rather than port web-only acceptance into Desktop.
The real Desktop gap is identity MasterPasswordPolicy during password Login.
Port its typed response/evaluator, capture a violated enforced policy on 2FA
(not new-device), retain the reason through subsequent challenges, and enforce
before Session decrypt/Sync/cache. Direct and controlled Login share this path.
This prerequisite closes a policy bypass; it does not complete /change-password.
Next stage must add the native policy-change form/service and admin-reset flow,
using the source auth/unlock models and logging out after password change.
Verify actual source evaluator/model against native cases and public fake HTTPS
direct/challenge/2FA flows with no Sync/cache on denial; retain guards/diagnostics.
No permanent tests per root CLAUDE; final five gates, docs/BDD and evidence.

Manual-link reset audit: actual GPUI/worker reproduced retained pasted link and
same input entity after CheckEmail → Back → edit email → CheckEmail. Start now
reuses clear_signup_inputs, replacing input/undo state before focusing Email.
After-fix Back clears the field and replaces the entity; warning No preserves
password/confirm/hint/verified context; Cancel clears fields and a late worker
proof is discarded. Evidence: `checks/signup-reset-20261207`. All five final
gates and 29 existing tests passed; eleven helpers removed and fixture stopped.
No permanent testcase. OS association and other full-goal gaps remain.

CLI handoff checkpoint: typed redacted SignupLaunch and VerificationLink now
flow from --server/--signup-link through native entry to Desktop and GPUI worker.
Twenty-nine parser cases and actual native valid/expired/foreign launches passed
with four fake HTTPS requests on an isolated desktop/profile. Empty password/
link fields and restore_pending=false were inspected from the actual callback.
No OS scheme/browser association was changed. Next remains packaging/platform
delivery, source invitations/policies and interaction/pixel/a11y checks; CLI
support does not complete those requirements or the full docs goal.
Five final gates and 29 existing tests passed; built entry binaries also reject
foreign/native-in-reference handoffs with redacted diagnostics. Eleven helpers
removed and fixture stopped; checks/signup-launch-20261207 retains evidence.
Manual CheckEmail → Go back → edit email reset is now checked separately in
checks/signup-reset-20261207; physical input/pixel/a11y remain unverified.

Next handoff change: source Desktop protocol dispatch currently handles SSO,
Duo and import callbacks; personal FinishSignUp is an HTTPS router entry, not
a bitwarden://signup handler. Add an explicit native CLI launch command with
--server plus --signup-link, validate them together before IO, carry the parsed
zeroizing VerificationLink into Desktop once, and select that environment in
GPUI before its account-restore poll. Preserve anonymous/locked guards, expired
state, worker cancellation and redacted diagnostics. Keep egui reference from
consuming native registration handoffs. Add GPUI URL callback delivery only
where the platform actually dispatches it; Windows gpui 0.2.2 stores the callback
but has no caller. Do not hijack Bitwarden's existing scheme or default HTTPS
browser. Verify CLI edge cases and native startup through isolated fake HTTPS,
then docs/BDD and the five gates. OS packaging/association and source SSO/Duo/
import protocols remain part of the full goal after this personal handoff work.

Flow/card checkpoint: `src/signup.rs` owns the personal state; Desktop and GPUI
are connected, including source warnings and Created-before-Login protection.
Public Desktop checks passed across 50 fake HTTPS requests: disabled gate,
bound email/expired proof, form rejection, weak/exposed/combined warnings,
cancel-before-assessment, direct V2 Login/Sync/offline cache, login failure with
no duplicate finish, existing 2FA and explicit retry after finish HTTP failure.
The source SDK opens keys from two native finishes and rejects wrong passwords
and modified state. Seven instrumented native card/modal stages launch/quit on
an isolated desktop; this does not certify input, pixel or accessibility parity.
Next: actual OS/CLI URL delivery and packaging, source invitation/policy flows,
then native interaction/visual checks. The broader docs goal remains active.
All five gates passed, including 29 existing tests; sixteen throwaway helper
files removed, fixture stopped, evidence retained in checks/signup-flow-20261207.

Flow/UI implementation plan: add a memory-only Signup controller owned by
DesktopVault (settings/start/check-email/password/risk/expired/created), with
zeroizing pending credentials and no serialization. Reuse the GPUI worker,
source-themed auth card/inputs/checkboxes, focus and single-line Enter handling.
Add source weak/exposed confirmation, Back/Cancel, bound verification link entry
and typed expired-link classification. Finish transitions to Created before
automatic controlled Login; a failed login must offer sign-in without another
registration request. Lock/late-result cancellation drops proof/password state.
Environment changes discard the old flow. Keep OS URL/protocol packaging and
organization invites explicitly pending until implemented and verified.
Verify public Desktop transitions through fake HTTPS/SDK, then isolated native
startup/layout/focus where available, docs/BDD and the five final gates.

Strength checkpoint: the public native registration meter now matches actual
source scores for 130 cases. The 122-unit cap mismatch, eight regex differences
and three zero-delta sequence differences are resolved in an opt-in vendored
entry point. UTF-16 indexing/ordinals, ECMAScript trim/date whitespace, JS line
terminators and source context order are preserved. Original SDK long-password,
eight regex cases and zero-delta behavior remain unchanged. Only two vendored
source files differ; 15 original package files (including formulas/dictionaries/
license) are byte-identical. Next is Signup state/cards/worker and warning flow;
the route remains disabled until that end-to-end implementation is ready.

Strength parity implementation: reuse the installed zxcvbn 3.1.1 algorithms and
dictionaries with a vendored API extension that scores up to 256 units;
retain its existing 100-character entry point unchanged for SDK callers. The
registration wrapper maps UTF-16 surrogate units injectively to private-use
scalars so Rust character indexing follows JavaScript code-unit indexing, caps
at the source's 256 units and builds the source ordered/deduplicated global plus
ASCII email-local inputs. The new matching mode also corrects repeat/date regex
and sequence null/zero semantics. Do not change passwords used for key derivation.
Files: Cargo manifest/lock + vendored library/API/license, registration strength
wrapper/reexport, source differential evidence and docs/BDD. Verify real source
scores, the known 122-unit mismatch, Unicode/surrogate boundaries, context inputs,
and unchanged SDK scoring before connecting Signup UI. No custom scoring formula,
production JavaScript runtime or replacement dictionary. These scoring/parity
steps are implemented; remaining work is the Signup flow and native UI.

Checkpoint: preflight implementation and source/HTTPS checks completed in
checks/signup-preflight-20261207. Nine actual config/model cases, nine source
password form cases, 4 accepted/8 rejected links, bound verification/expired
rejection and five breach lookups passed across 19 fake HTTPS requests.
The new form checks are used by Registration.finish before key generation;
Desktop exposes locked-state settings/link verification. All five gates and
29 existing tests passed; ten authored helpers removed, fixture stopped.
Strength mismatch is now observed, not assumed: one 122-UTF-16-unit source case
scores 4, while installed SDK scores 1 due to its 100-character truncation.
Next: source-compatible 256-unit estimator, then owned Signup state and GPUI
cards/worker/URL/auto-login integration. Do not enable a partial Signup route.

Goal: source Start/CheckEmail/Finish/expired-link pages in GPUI, linked to native
registration and V2 authentication. The service is present; no Signup action is
exposed yet. Source form includes email/name/environment, region-specific
marketing defaults (US true, EU/Gov/self-hosted false; hidden on self-hosted),
disabled-registration gate, password/confirm/hint, default-on breach lookup and
weak/exposed confirmation. Email verification proof must stay memory-only and
bound to the selected environment. Source Finish logs in after account creation.

1. registration/preflight.rs: bounded config settings/defaults and validation;
   source-form password/confirm/hint checks; trusted verification-link parser;
   padded SHA-1-prefix-only breach lookup with explicit HTTP/parse failures.
   Reuse Session client, base-response spelling and existing registration service.
2. Native strength needs parity work: Angular uses legacy zxcvbn with 256 UTF-16
   units; installed official core SDK wraps zxcvbn with a 100-character cap. Do
   not silently substitute that different truncation rule or invent an estimator.
3. Desktop in-memory Signup state + GPUI worker/cards/focus/Enter/Cancel/expiry,
   legal links and source warning dialogs. Finish must not resend registration
   if account creation succeeded but auto-login fails. URL/launch delivery and
   packaging protocol registration need separate end-to-end checks.
4. Actual source model/form/link and fake HTTPS differential; registration finish
   payload opened by pinned SDK, auto Login/Sync/cache; isolated native UI check.
   Update docs/BDD and run fmt, strict Clippy, existing tests, build and rustdoc.

Risk: wrong-server verification, silently missing required policy/consent checks,
plaintext password or proof persistence, account creation repeated on retries.
No live account/email/HIBP traffic or OS protocol registration during checks.
Do not call the full Signup route complete from preflight-only evidence.

# V2 personal-vault integration — implemented and checked

Completed: verified V2 Login/Sync, eight-kind encrypted read/editor projection,
blob-only create/edit/clone, personal export, AEAD cache/restart/reprompt and
signed-state revalidation. Source SDK accepted 12 writes across 44 fake HTTPS
requests, including stable User-key fallback attachments and a legacy cipher
upgraded inside a V2 account. Nine edited/cloned blobs retained unknown content.
All five final gates and 29 existing tests passed; seven authored helper files
removed and fixture stopped. Evidence: checks/v2-integration-20261207.
Full goal remains active: Signup UI, org/PAM/key rotation, V2-specific 2FA edge
checks, source metadata edge differential, live/native visual and other docs gaps.

Before this change: Session token completion rejected verified V2. Sync, editor,
search/custom fields/history/exports and clone consume field-cipher records;
folders and key wrapping use a legacy-only helper. Cache snapshots require a
64-byte key. No V2 session may be accepted until all these boundaries agree.

1. server.rs / v2_crypto.rs: add SDK type-7 field encryption and typed item-key
   wrap/unwrap, retain existing type-2 contract; verified account-key ID for writes.
2. server_blob.rs: authenticated blob ↔ encrypted internal field projection;
   preserve original blob/unknown content, known numeric passkey conversions and
   source wire shape. Strip all obsolete fields on writes. Reuse item keys for
   attachment/local-data safety; clone gets a fresh key and removes credentials.
3. Session/server_cache.rs: verified modern state in memory and optional AEAD
   snapshot metadata; reverify on local unlock. Hydrate before shared read/editor
   paths; finish all write/export/caller paths before lifting login rejection.
   Partial/PAM data remains denied, organizations retain the existing skipped scope.
4. Fake HTTPS public Desktop login/Sync/edit/create/clone/export/Lock/unlock,
   cache restart/reprompt and tamper checks against pinned SDK; old cache/session
   behavior unchanged. Update BDD/status and run five gates once complete.

Risk: silently treating a blob as empty fields, leaking internal projection onto
the wire, losing unknown content or changing an attachment wrapping key. Keep
the original encrypted data, verify signed state, and preserve key bindings.
No live account, account-key rotation, organizational integration or Signup UI
in this step; those remain full-goal requirements. Final verification: owned
source differential/HTTPS probes then fmt, Clippy, existing tests, build and doc.

# V2 signed account state and sealed-blob codec — codec checked, metadata edges pending

Checkpoint 2026-12-07: native signed-state verifier and eight-type codec compile;
actual pinned SDK generated eight source blobs (including Login passkey), native
opened all eight, SDK opened 16 fresh/reused native seals, and unknown-field native
roundtrips passed eight kinds. Four signed/wrapped metadata mutations, missing
signing metadata, future payload, other namespace and 24 malformed blob cases
were rejected. Optional signed-public-key and unsigned claimed-version behavior
match SDK. Parsed schema strings now zeroize on drop and validation avoids a raw
JSON clone. Authored probes removed, evidence retained in checks/v2-crypto-20261207.
Source model edge differential and fake-HTTP no-Sync/cache checks still remain;
do not close this stage or full goal from codec results alone.

Goal: verify V2 account keys/security state with installed Bitwarden core/crypto
and port the pinned source sealed CipherBlobV1 codec for all eight item types.
Published vault 4.0 is unavailable (only 1.0 is in the registry); do not substitute
an old vault crate or implement new cryptographic primitives. Native personal
Sync/cache/view/write integration is now checked above; Signup UI remains open.

1. v2_crypto.rs: paired AccountKeys/signing/security mapping, strict key parsing,
   SDK synchronous state/signature verification and signed security version.
   SDK DataEnvelope/VaultItem namespace and key wrapping; format_version=1 and
   version="1" payload; fresh single-use CEK, source item-key creation/reuse.
   Zeroizing/redacted plaintext; unsupported version/namespace/tampering fail.
2. v2_crypto/schema.rs: source eight-type/date/FIDO2/custom-field/history and enum
   validation. Preserve authenticated unknown content on codec edit/reseal. This
   is blob content, not a CipherView, attachment or authorization projection.
3. password_prelogin.rs/server.rs/lib.rs: shared response spelling helper and V2
   token verification before the existing unsupported-V2 session boundary.
   Legacy metadata remains optional; inconsistent V2 never falls back to V1.
   Codec-stage rejection was retained until the personal pipeline above was integrated.
4. Actual source model and pinned SDK oracle; SDK blobs decoded by Rust and native
   seals/reseals decoded by SDK across eight kinds. Tamper/key/namespace/version,
   optional signed-public-key, unknown retention and no-Sync/cache login checks.
   Update docs/BDD/porting; remove authored probes. Final gate: fmt, strict Clippy,
   existing tests, build-bins and rustdoc. No permanent tests or live account.

Risk: accepting a key without signed state or treating blob data as empty legacy
fields loses security/data. Keep the V2 session boundary closed in this codec
stage. SDK clients are in-memory; no cache schema change or migration rewrite.

# Modern password prelogin and independent unlock derivation — implemented and checked

Goal: replace native's flat API-only prelogin with the source identity password
prelogin, select its salt under one configuration-flag snapshot, honor nested
master-password unlock parameters independently, and reopen authenticated caches
using the same authentication derivation. Full V2 signed-state/blob/Sync/write
support and Signup UI remain required follow-up work, not complete in this stage.

1. password_prelogin.rs/lib.rs: bounded unauthenticated /api/config and identity
   /accounts/prelogin/password. Source flag defaults false; API path ignores
   server salt, SDK path uses verbatim salt with missing/null email fallback.
   Match API BaseResponse case precedence and SDK typed response semantics.
   Validate source prelogin KDF minimums plus existing native upper limits.
   Config transport/HTTP/JSON failure uses a logged source-default fallback;
   malformed selected flag is rejected. Only 404/405 on the modern endpoint may
   use the existing flat /api/accounts/prelogin for old-server compatibility.
2. login_challenge.rs/server.rs: fetch once per attempt, retain the selected
   proof/settings across challenge retries, preserve cancellation/commit gates.
   Keep password only in zeroizing memory until token/key completion, as source
   requires for an independent unlock KDF. Nested MasterPasswordUnlock is
   authoritative when supplied; malformed nested data never falls back to Key.
   Continue rejecting unsupported V2 keys until signed-state/blob support is
   complete. No token/cache commit for unsupported or invalid cryptography.
3. server_cache.rs: optional non-secret kdfSalt inside existing header.kdf only
   when different from email. Old email-derived headers remain byte-compatible;
   authenticated metadata and key verification cover the added value. Cache
   open/reprompt use that salt. Do not rewrite old caches or weaken authentication;
   old binaries cannot unlock entries needing a different key from email
   derivation and must retain their bytes.
4. Actual-source/SDK model/flag/salt oracle, fake HTTPS direct/challenge and
   independent-unlock/cache/reprompt probes; invalid KDF/metadata/downgrade/error
   and old-server compatibility checks. Update BDD/docs/porting, remove authored
   helpers, then one fmt/strict-Clippy/existing-tests/build-bins/rustdoc gate.

Risk: an incorrect salt can strand cache unlock or send a wrong authentication
proof. The same derivation metadata must travel from fetch to proof/cache; no
shared email-only prelogin cache, real account traffic or migration writes.

Evidence: password-prelogin-result.json records 24 curated inputs (23 actual
source service/model/pinned-SDK executions plus a separately observed SDK panic),
12 pinned-SDK master vectors, 5 actual source salt-normalization cases, 9 native
HTTPS direct/challenge/cache/reprompt flows and 111 recorded requests. The proof
and flag snapshot survive four token requests without refetching; independent
unlock works with a missing top-level Key, malformed nested data cannot fall back,
custom/empty-salt cache reopen and reprompt work, and wrong password/five salt
tamper variants retain bytes. Cancel while config is held prevents prelogin/proof;
unsupported V2 keys produce no Sync/cache. All 29 existing tests and five final
gates passed. Authored probes were removed; no real account or user's running app
was touched. This stage did not repeat GPUI visual/a11y checks.

Source findings: LegacyCompatKeyService/SDK normalizes salt at derive time, so
metadata remains verbatim while server::derive canonicalizes it. Pinned SDK
panics for Argon2 parallelism zero; native rejects it. Modern unlock also requires
the SDK's two-iteration Argon2 minimum; the old flat compatibility path keeps its
existing contract. Typed serde errors are redacted to avoid leaking server strings.
Next: verify/initialize V2 signed account state, then integrate modern key/field/
sealed-blob decoding and writes with Sync/cache before connecting Signup UI.
The full registration/native-port goal remains active and incomplete.

# Registration service and V2 key creation — implemented and checked

Goal: port the source unauthenticated registration service to native Rust, with
the source SDK's V2 keys, KDF, authentication/unlock models and identity routes.
This is the service stage of full Signup/Finish signup. The UI, deep-link
dispatch and modern-account Login/Sync remain required follow-up work; do not
expose a Create account button until that complete round trip works.

1. Cargo: use the published Bitwarden core/crypto/API 4.0 SDK for cryptographic key
   generation and typed API conversion. Keep its default memory hardening. No
   JavaScript runtime, custom ML-DSA/RSA/COSE implementation or legacy fallback.
2. registration.rs/lib.rs: typed start result (email sent or in-memory finish
   context), source email/name/marketing payload, verification-click endpoint,
   and finish POST using SDK models. Bind email/token/environment in one owned
   context; redact Debug and zeroize proof/JSON; HTTPS/no redirects/bounded
   response/error redaction. Never authenticate, cache or modify a local vault.
3. Desktop: locked/no-pending-login guarded service entry points. Preserve the
   existing sign-in/local-create API and UI until the modern auth stage is ready.
4. Throwaway native HTTPS fixture plus pinned source/SDK oracle: request shapes,
   empty/null/string start replies, errors/unsafe input, modern key/KDF models,
   cryptographic unlock and no profile writes. No live account/email. Update
   porting/verification/docs with exact service-only coverage; remove authored
   probe sources. Final gate: fmt, strict Clippy, existing tests, bins and rustdoc.

Risk: registration creates a remote account, so verification uses owned fake HTTPS
only. New accounts must retain modern keys and source security version; the old
legacy-only login must not be represented as supporting these new accounts.
No storage migration or rewrite of existing account data is part of this stage.

Evidence: registration-service-result.json records 17 actual Angular email cases,
11 pinned-SDK host/KDF cases, source service mapping, owned HTTPS service/guards,
8 native-generated key payloads unlocked by the pinned WASM SDK, wrong-password
and signature/security-state tamper rejection, exact source authentication hash,
29 existing tests and all five gates. Actual newly built GPUI opened/stayed alive
and closed normally on an isolated desktop/profile; the user's old app remained
untouched. Authored probes were removed; fake records/logs/binaries were retained.

Compatibility finding: pinned WASM uses PBKDF2/600000 for self-hosted/Gov while
published Rust core 4.0 chooses Argon2id for nongovernment environments. Native
registration preserves the pinned SDK selection using SDK public state/key/derive
helpers, with no custom crypto or legacy account-key fallback. Crypto state is
dropped before network IO. Full Signup remains incomplete: next implement modern
password prelogin/token/key/security-state/Sync/cache support, then connect the
native Start/CheckEmail/Finish/deep-link/password-policy/auto-login UI. Do not mark
registration or the full goal complete based on service-only verification.

# Password hint and 2FA recovery handoff — implemented and checked

Goal: native source PasswordHint route and API request/success/Cancel flow,
plus the source 2FA recovery browser handoff using the selected environment.
Registration Start/Finish, SSO and other missing auth remain full-goal work;
do not replace the source native registration workflow with a browser shortcut.

1. auth_help.rs: validate hint email at the boundary, reuse secure Endpoints and
   Session client; POST /api/accounts/password-hint with email only/no bearer or
   master proof, accept successful empty responses and report HTTP/transport
   errors. Build canonical recovery web URL from US/EU/self-hosted root, preserving
   base paths and rejecting unsafe addresses. No signup, vault/cache writes or
   new dependency.
2. desktop.rs: locked-only hint request through existing worker ownership; no
   authentication or changes to cached/remembered account data. Legacy APIs stay.
3. GPUI: source 496px hint card (account email, Request hint, Cancel), selected
   environment controls, Enter submit, success returns Login with source message;
   Cancel/Lock wipes passwords and rejects stale result. Add source recovery-code
   action on 2FA (not new-device), using system browser to /#/recover-2fa without
   credentials/query. Retire the initial native optional Authenticator field now
   that the actual challenge routes exist; retain legacy backend/egui optional OTP.
4. Actual-source validation/request/cancel/recovery URL oracle; owned HTTPS fake
   email endpoint and isolated native request/error/Cancel/mode/environment flows,
   external-launch collector only (no live email/browser navigation). Update
   FR/BR/BDD/design/porting/evidence, remove authored probes, then final
   fmt/strict Clippy/existing tests/build-bins/rustdoc gate.

Risk: requesting a hint sends email on real deployments, so probes use fake HTTPS
only. Cancel cannot undo an already-sent email, but cannot authenticate or accept
a stale success route. Self-hosted web root derives from the same base as API;
custom separate service endpoints remain a separate unsupported setting.

# Remember two-step login on Windows — implemented and checked

Goal: source 30-day checkbox for Authenticator/Email/YubiKey, provider-5 reuse,
replacement on token reply and clearing on a 2FA challenge. Keep remember proof
after Sign out, independently from authenticated cache. Server governs expiry;
this grants no vault access without password/token/key/Sync and commit gates.

1. remember_device.rs + existing windows-sys feature: bounded, user-bound Windows
   DPAPI token storage with UI forbidden and account/server/device-bound entropy;
   atomic encrypted writes, no plaintext preference/cache field, strict parsing,
   zeroizing secret/native buffers, reported IO errors. Reuse account-path hash.
   Other-OS secure storage remains full-goal work; native isolates environments
   deliberately instead of copying the source email-only global record.
2. login_challenge.rs: native Store context with source precedence explicit
   initial OTP > remembered provider 5 > empty; clear remembered proof on nonempty
   400 provider challenge before classification; maintain it through new-device
   OTP; real factor submissions carry explicit RememberChoice (default No).
   Returned TwoFactorToken casing matches BaseResponse; no file write until full
   authenticated completion. Legacy methods keep existing contracts.
3. server.rs/desktop.rs: carry uncommitted remember state with the successful
   Session, save after cache commit; report remember-write failure as a separate
   preference notice without hiding authenticated success. Remember-load failure
   is reported and continues online verification. Sign out removes session cache
   only. No snapshot schema change or session unlocked from remembered proof.
4. gpui_preview.rs: unchecked source checkbox on real 2FA only; worker uses the
   choice; API retry retains, method switch and Lock/mode/account reset clear it.
   Busy disabled; non-Windows adapter unavailable. Source/DPAPI/HTTPS/native probes,
   docs/BDD/porting, remove authored helpers, then final fmt/strict Clippy/existing
   tests/build-bins/rustdoc gate. No permanent tests, live email/account or changes
   to the user's running app/profile.

Risk: token survives logout by design but is DPAPI-protected for this Windows user;
it is not portable vault data. Corrupt reads retain bytes until a server challenge
invalidates the scoped record; clear failures surface as sign-in errors. New
format is separate/optional, so old builds ignore it without migration or rewrite.

# YubiKey OTP sign-in — implemented and checked

Goal: support the source Yubikey provider 3 with a masked focused code field,
Enter/Continue submission and the existing advertised-method selection flow.
Keep new-device/Authenticator/Email/direct and cached Unlock behavior. Duo,
WebAuthn/passkey, remember-device/recovery/SSO and real hardware verification
remain part of the full goal; no raw USB/NFC adapter is needed for keyboard OTP.

1. login_challenge.rs: accept provider 3; source priority YubiKey > Authenticator >
   Email among native-supported methods, chooser order Email/Authenticator/YubiKey;
   preserve explicit selection, send trimmed code with provider 3, retain API
   retry and fixed deadline. Reuse pending proof and cache/cancel gates unchanged.
2. server.rs legacy login: specific continuation error for YubiKey; no silent
   reinterpretation of the optional initial Authenticator code as YubiKey.
3. gpui_preview.rs: source YubiKey instruction/label in card and chooser; replace
   code entity with password masking on YubiKey and restore plain input on other
   verification methods, always clearing code/undo on method changes. Existing
   InputEvent Enter path submits once; no Resend on YubiKey. Busy/Lock/timeout and
   stale-result rules stay shared.
4. Actual-source provider priority/order and token form oracle, HTTPS fixture
   KDF/key/Sync/cache and isolated native mask/switch/Enter/retry/cancel flows;
   update requirements/design/BDD/porting/evidence, remove authored throwaway
   sources, then final fmt/strict Clippy/existing tests/build-bins/rustdoc gate.

Risk: OTP/proof stays zeroizing memory-only; only token/key/Sync/commit opens a
vault. No schema/dependency changes, permanent tests, live account or hardware
traffic; all probes use owned loopback identities and an isolated desktop.

# Email 2FA and native method selection — implemented and checked

Goal: source Email two-step login, automatic first email, Resend and switching
between the advertised Authenticator/Email methods complete password sign-in.
Keep the existing new-device chain, legacy direct/TOTP and cached Unlock paths.
Other providers, remember-device persistence, recovery/SSO and modern crypto
remain full-goal work; this change does not claim those routes are complete.

1. login_challenge.rs: add Email route and memory-only advertised method metadata;
   source Authenticator priority over Email, preserve an explicitly selected
   method on repeated challenge, reject unavailable choices, clear prior code on
   switch. Email uses provider 1 and trimmed code. POST send-email-login with
   source password/device proof fields and no bearer, once automatically and on
   explicit resend; delivery failure retains the challenge for retry. No deadline
   extension, serialized proof, authenticated cache or new production dependency.
2. desktop.rs: expose methods/hint/selection and run automatic email after storing
   pending state, including new-device→Email; keep failed sends retryable without
   making credential/token failures retryable. Existing cancellation/commit gate
   remains the only publication path.
3. gpui_preview.rs: Email description/Resend and source Select another method
   modal using existing native dialog controls; worker selection, busy/required
   guards, reset code/focus on method change. Lock/timeout closes modal and drops
   pending; direct/NewDevice/Authenticator use the same existing routes.
4. Actual-source provider/default/form/email-send oracle; owned HTTPS fake API
   with real KDF/envelope/cache and isolated GPUI workers/dialog lifecycle. Retain
   evidence, remove authored throwaway probe sources, update FR/BR/BDD/design and
   porting limits. Final fmt/strict Clippy/existing tests/build-bins/rustdoc gate.

Risk: automatic email is a real external action on live accounts; verification
uses owned fake loopback identities only. Pending metadata and derived proof are
memory-only. No user app/window/profile or live account is used by probes.

# New-device verification and authenticator continuation — implemented and checked

Goal: password sign-in can reach the vault through the source new-device OTP,
resend and subsequent Authenticator challenge. Other 2FA providers, email-2FA
(distinct from new-device email), SSO and modern account crypto remain full-goal
work. Legacy Session::login/DesktopVault::connect success contracts stay intact.

1. login_challenge.rs + server.rs: bounded source reply classification (200 token,
   400 nonempty TwoFactorProviders2 precedence, exact ErrorModel new-device marker),
   zeroizing memory-only pending master key/hash/codes with source five-minute TTL;
   accepted token ends TTL before Sync; mandatory reset/Key Connector/non-Bearer
   tokens fail closed; retry retains API rejection but clears transport/client/crypto errors; resend
   uses email/masterPasswordHash with no bearer. Refactor shared token completion
   so no duplicated KDF/decryption/cache logic. Pending has redacted Debug.
2. desktop.rs: add explicit start/complete/resend/cancel/expire APIs and own pending
   state; legacy calls unchanged; publish/save session only after token decryption,
   full Sync and cache write. Lock/account/mode changes drop pending. No partial
   cached authentication or source credential stored in preference files.
3. GPUI: source verification card/code/Continue/Resend/Back route, required and busy
   guards, Authenticator continuation, five-minute timeout; Cancel/Lock/close and
   stale workers cannot open an abandoned session. Source style across existing
   native auth surface; preserve original direct sign-in/cached Unlock behavior.
4. Source virtual-clock/form/classifier probes, owned HTTPS fake identity/API with
   real KDF/envelope/full-sync/cache, native method/render challenge flows, docs/
   BDD and final fmt/strict Clippy/existing tests/build-bins/rustdoc once. No
   permanent tests or real email/account traffic; remove authored probe sources.

Risk: challenge never grants vault access; master/hash/codes never serialized to
disk before authentication. Source paste auto-submit/provider selection and full
original runtime/physical/a11y require their own evidence; no false parity claim.

# Background personal server sync — implemented and checked

Follow MessagingMain's five-minute check and AppComponent's six-hour last-sync
threshold, then DefaultSyncService.needsSyncing revision comparison. Keep manual
Sync forced. No push notifications, offline write queue, modern crypto migration
or live account traffic in verification; these remain part of the full goal.

1. background_sync.rs + server/cache: pure due/revision decisions; authenticated
   optional last_sync milliseconds with legacy None; full Sync records its start
   time. Background checks skip unchanged revisions and advance last_sync; failed reads
   retain prior snapshot/time. Cache-save errors retain previous last_sync and
   report failure; successfully decoded memory may already be newer, matching
   manual Sync. Deleted-account result follows scoped sign-out.
2. desktop.rs: expose readiness and background operation for the active server
   session; no locked/local network. Preserve cache/preferences/account isolation.
3. gpui_preview.rs: existing timer polls only unlocked remote safe states, defers
   drafts/dialogs/other workers, and uses the existing worker/Lock cancellation
   path. Background work must not reset user idle, show a Working toast or clear
   user status on success. No overlapping requests or late unlocked result.
4. Source virtual-clock/revision oracle, public cache/loopback and owned native
   driver for scheduling, unchanged/changed/failure/Lock/sign-out paths. Update
   FR/BR/BDD/design/porting/evidence, remove authored throwaway drivers, then one
   final cargo fmt/strict Clippy/test/build-bins/rustdoc gate run.

Risk: automatic IO must preserve idle Lock and unsaved edits; failed reads must
not claim an updated snapshot. New readers accept old cache without rewriting;
account deletion removes only the active fake cache in probes. User app remains
untouched, all network verification uses owned fixtures/loopback.

# Window position across launches — implemented and checked

Goal: reopen on the last monitor at the saved x/y/w/h, including different build
directories. Vault/account files stay beside their executable; only non-secret
window placement moves to LOCALAPPDATA/Harbor Vault.

1. window_state.rs: shared placement path; migrate an existing executable-local
   record only when the shared record is absent; retain legacy data and reject
   malformed/pending records. Skip identical writes.
2. gpui_preview.rs: both restore and close use the shared path; observe native
   move/resize and save after 400 ms of inactivity, retaining final close save.
3. Verify owned native windows on an isolated desktop: move to display 2, observe
   save before close, close/reopen, then launch from another executable directory
   with the same isolated LOCALAPPDATA. Check negative y, size and monitor identity.
   Narrow native probe plus cargo check/build/test/fmt; strict Clippy is included
   again with the completed server-export integration. No vault migration or forced
   monitor selection, no changes to the user's running window.

# Personal server export — implemented and checked

Connect the existing JSON/CSV/password-protected Export vault flow to authenticated
personal server snapshots. Source requires export/ownership/restricted-type policy
evaluation, excludes organization/trash/gated rows, and exports complete decrypted
content rather than the redacted UI snapshot. Keep remote Import disabled.

1. export_policy.rs + server/cache: mirror DefaultSync/Organization/Policy service
   normalization and pinned SDK filter semantics for policy types 5/10/15, including
   accepted/confirmed membership, owner/admin/provider exemptions (restricted types
   have no role exemption), missing contexts, policiesNew fallback and orgsNew.
   Persist evaluated rules in authenticated cache with default Unknown for legacy
   bodies; reads do not rewrite. Parse failures retain an unavailable reason.
2. Server export codec: fresh cache-bound master verification, source projection of
   all eight supported personal kinds/fields/URIs/FIDO2/history/dates with per-item
   keys; retain real item/folder IDs. No UI grant mutation or network/write. Skip
   trash/org/gated/restricted rows with truthful excluded counts; fail unsupported
   personal inventory or malformed/inaccessible data before file creation.
3. Shared Desktop writer + GPUI: allow server Export only through policy/auth gates,
   preserve existing local APIs/counts/cancel/no-overwrite. Protected export uses
   the account's authenticated KDF settings. Display policy/omission notices; keep
   server Import disabled. Recheck policy in backend, not only button state.
4. Pinned SDK/source policy matrix and eight-kind export projections, cached-account/
   loopback/no-network auth/cache/failure checks, owned native export/Lock flows,
   docs/BDD and final fmt/Clippy/existing tests/bins/rustdoc. No permanent tests.

Risk: policy ignorance or redacted UI values must never create a misleading backup;
all secret-bearing snapshots zeroizing and temporary plaintext files absent. New
cache field is read-optional; old snapshots remain unavailable for export until a
complete Sync evaluates policy. No key rotation, remote mutation or cache migration
on read. Full original runtime/live account, account-restricted and ZIP remain work.

# Password-protected JSON transfer — implemented and checked

Implement password-protected personal JSON through the existing local transfer
flow, preserving JSON/CSV APIs and atomic commit/no-overwrite/cancellation gates.
Source: BaseVaultExportService.buildPasswordExport, DefaultKeyGenerationService,
BitwardenPasswordProtectedImporter and password-protected-kdf-config. Use pinned
SDK 0.2.0-main.1277 as an independent crypto oracle (verification only).

1. protected_transfer.rs/lib.rs/server.rs: bounded typed envelope, source import
   KDF bounds (PBKDF2 5000..2000000; Argon2id t=2..10,m=16..1024 MiB,p=1..16),
   literal UTF-8 salt, HKDF-expand enc/mac, authenticated type-2 CBC. Reuse existing
   server encrypt/decrypt/stretch. Export with local PBKDF2 600000 and fresh salt,
   validation UUID and IVs. No plaintext temporary file or native vault migration.
2. vault_transfer.rs/desktop.rs: PasswordProtectedJson format, explicit file-password
   APIs, decrypt then existing staged parser/merge, authenticate master before
   protected export and use the existing writer/counts. Preserve old API behavior.
3. GPUI: protected format, masked file password/confirmation plus visibility,
   matching/required checks, encrypted-file notice and filename. Snapshot passwords
   in zeroizing owned worker/picker captures; discard fields/undo on submit/format/
   Cancel/Lock. Existing master verification remains inline.
4. Actual TS envelope/KDF-bound logic plus pinned SDK encrypt/decrypt fixtures for
   PBKDF2/Argon2id; public crypto/backend tamper/wrong-password/bounds/pending/
   cancel/no-overwrite/reopen, native method/render flow and final Rust gates.
   Update source/FR/BR/BDD/design/port evidence and remove authored probes.

Risks: export password must never enter preferences/logs; ciphertext envelope size
is still capped at 32 MiB, so large plaintext can exceed the protected-file cap.
Account-restricted encryption, remote/org destination, ZIP/attachments, original
verification modal and export password Generate/Copy/strength widgets remain full
goal work. No new production dependency. Upper Argon2 bound is validated without
allocating the maximum during probes. Original runtime/pixels/a11y remain unproven.

Result: all five SDK/source fixtures read by Rust; 23 out-of-bounds/type cases
rejected. Pinned SDK/source password methods read three native files (including
GPUI) with exact payloads and distinct salt/IV/UUID values. Public backend wrong
credentials/tamper/pending/cancel/no-overwrite/repeated import/reopen and old APIs
passed. Isolated native process 133784 rendered protected controls 34 times and
exercised actual Unlock/export/Argon2 import workers, visibility, required/mismatch,
frozen passwords, cleared input states, Cancel/Lock and Unlock of 13 rows. It exited
0. Final fmt/all-target-all-feature Clippy/29 existing tests/bins/rustdoc passed.
Authored probes removed; pinned SDK package/fake profiles/artifacts retained.
Ten docs/35 relative links/five protected BDD scenarios and a workflow checked.
Doc audit and full evidence: checks/protected-transfer-result.json / VERIFICATION.md.

# Bitwarden CSV import — implemented and checked

Connect source personal Bitwarden CSV to the existing atomic additive local import.
Read source BaseImporter/BitwardenCsvImporter and specs first: newline/JS trim,
Papa delimiter guessing (comma/tab/pipe/semicolon/record/unit separators), header
keys, fallback names/login aliases, favorite, last ': ' field split, URI trim/http
prefix/1000 UTF-16 units, normalized nested folders/parents and archive dates.

1. csv_import.rs/lib.rs: bounded pure parser with zeroizing field buffers, quote
   escapes/quoted whitespace/newlines and the source ten-row delimiter scoring.
   Reuse search::whitespace. A new dependency was considered; keep the small
   parser here so its plaintext field buffers have an explicit zeroizing owner.
2. vault_transfer.rs/desktop.rs: stage CSV through existing typed JSON-item
   validation/metadata, fresh IDs and one merge/commit gate; preserve JSON APIs.
   Share a file-format enum while retaining the existing ExportFormat name.
3. GPUI: share format Select for Import/Export, generic CSV/JSON picker text,
   freeze selection before import worker; changing import format clears old path.
4. Source fixture/actual methods + PapaParse comparison, public backend
   rollback/reimport/reopen and owned native CSV worker/Lock checks; docs/BDD and
   final fmt/Clippy/existing tests/bins/rustdoc, then remove temporary probe sources.

Risk: no partial imports or secret-bearing parser errors. Fail malformed quote/
row-width, invalid archive timestamp or unsupported local reprompt atomically;
source logs some malformed CSV warnings and accepts JS Date formats more broadly,
so these input/error cases remain explicit parity gaps. Normal source CSV exports
are the first verification target; CSV does not recover omitted original metadata.
No remote/org destinations, new dependency, schema migration or permanent tests.

Result: ten source/PapaParse fixtures matched 13 imported item/folder/metadata
projections, including all six delimiter candidates. Actual backend locked/cancel,
bad quote/width/UTF-8/date/reprompt, pending rollback, repeated fresh IDs, retained
original/archive, JSON compatibility and Lock/reopen passed. Native process 129416
rendered CSV import 18 times and ran actual Unlock/import workers with synthetic
picker results: format confirmation clears path, stale-format result rejected,
worker format frozen, malformed file retains vault/dialog, Lock cancels picker,
Unlock reads eight retained/imported rows. It exited 0 on an isolated desktop.
Physical keyboard/Tab/pixels/a11y and OS picker interaction remain unverified.
Final fmt/all-target-all-feature Clippy/29 existing tests/bins/rustdoc passed;
ten docs/35 relative links/five new BDD scenarios checked. Authored source probes
removed. Aggregate: checks/csv-import-result.json / VERIFICATION.md.

# Bitwarden CSV export — implemented and checked

Port the personal CSV export through the existing native Export vault flow.
Keep JSON behavior/API intact; CSV imports, account-restricted/ZIP formats, remote exports
and organization policy remain separate work. Source CSV includes only Login and
Secure note, CRLF rows with PapaParse quoting, ordered source columns, folder,
favorite, archive date, joined URIs and text-only flattened custom fields. It omits
history/FIDO2/attachment data and original field types; tell the user in the form.

1. vault_transfer.rs: typed export format and pure bounded zeroizing CSV writer,
   reusing export_item validation/metadata and source Login/Note filtering.
2. desktop.rs: existing JSON APIs delegate to shared format-aware export; reuse
   password verification, single-use cancellation gate and create_new no-overwrite
   writer. Report the number of rows actually exported for CSV.
3. gpui_preview.rs: native file-format choice, CSV loss notice and extension;
   freeze selected format across picker/worker and reject changes while busy.
4. Execute actual source CSV helpers with disposable views and pinned PapaParse;
   compare native bytes, subset/counts/empty/escaping, password/cancel/no-overwrite
   and restart. Check native method/render routing with an owned isolated app.
   Update FR/BR/BDD/design/port notes and remove throwaway sources. Final gate:
   cargo fmt; cargo clippy --all-targets --all-features -- -D warnings;
   cargo test; cargo build --bins; cargo doc --no-deps; cargo fmt --check.

Risk: intentional source CSV information loss must be visible before export;
no credentials in logs/preferences, plaintext buffers zeroizing, no new dependency
or vault migration. Failed writes retain the existing explicit partial-file error.

Result: five actual-source fixture cases matched byte-for-byte; local public API
authentication/cancel/no-overwrite/reopen and unchanged JSON/vault passed. Native
GPUI driver rendered CSV twelve times and exercised actual workers with a synthetic
picker continuation, frozen format, counts/Cancel/empty password/Lock. Owned process
135760 exited 0. fmt, all-target/all-feature Clippy, 29 existing tests, bins and
rustdoc passed. Ten docs/35 relative links/five CSV BDD scenarios checked. Authored
temporary sources removed; aggregate: checks/csv-export-result.json. Native save
dialog interaction, physical keyboard/Tab, pixels/locale/a11y and full original
runtime remain unverified; CSV import is implemented above; server/account-restricted/ZIP/org policy stay pending.

# Encrypted generator history — implemented and checked

Port LocalGeneratorHistoryService and the history dialog: insertion order newest
first, deduplicate by exact value across categories without changing date/order,
retain 200, support take and confirmed Clear. Lock withholds history; logout removes
only the active account. Empty generated values may be stored but are hidden by
the source history view. Record only when Generator or its draft UI is active.

1. generator_history.rs/lib.rs: zeroizing typed entries and bounded account-scoped
   authenticated encrypted storage, purpose/account-derived keys, 2048-byte padded
   plaintext frames, atomic pending writes, no-write duplicate/missing operations.
2. desktop.rs/server.rs: derive history encryption from the unlocked local/account
   key inside the backend, never expose raw key material to UI; list/track/clear
   require an open session. Preserve history on Lock, scoped cleanup after logout
   with truthful cleanup errors. No vault/cache format migration or network calls.
3. gpui_preview.rs: track successful generations independently of settings errors,
   including automatic active-view generations; open history from Generator and
   its draft, Copy with account/stale-row checks, confirmed Clear, empty/scroll/
   focus/error behavior. Use close_all_dialogs on Lock for nested overlays.
4. Execute source methods with fake state and fixed dates, then disposable crypto/
   isolation/tamper/pending/clear and native nested lifecycle checks. Update docs/
   BDD and run fmt/Clippy/existing tests/bins/doc. No permanent new tests.

Risk: generated credentials intentionally persist encrypted. Keep keys, plaintext
buffers and records zeroizing and Debug redacted; never write outputs to public
preferences/logs. Invalid/wrong-key/pending data must be retained. UI clear requires
confirmation. Existing key rotation and original history migration remain separate
features; no imported Bitwarden history file is rewritten by this native format.

Verification: source five cases, core authenticated storage/local/cached-server
lifecycle, native nested Escape/Enter/focus/Lock and fresh-process reopen passed.
fmt, all-target/all-feature Clippy, existing tests, bins and docs passed. BDD/source/
design/index and port notes reconciled. Physical keyboard/Tab, successful OS
clipboard write, pixel/locale/a11y, original SDK/runtime history migration and key
rotation remain unverified or unfinished; full parity goal remains active.

# Username generator preferences

Match source public account settings: remember Username navigation/type, EFF word
flags, Plus address email and Catch-all domain/type; retain Password/Passphrase
selection independently. Source classifies these configurations as plaintext and
excludes transient website context. Generator history is implemented separately
above; forwarders and policy remain unfinished.

1. generator_preferences.rs: typed Username settings and selected generator type;
   read legacy v1 using defaults, write v2 only on a successful mutation. Scope by
   canonical account/region, keep atomic bounded writes and logout cleanup. Apply
   source account-email/domain defaults in memory without rewriting on read.
2. gpui_preview.rs: restore all Username controls on Unlock, save only the active
   algorithm's configuration, keep Password/Passphrase kind when using Username,
   and preserve existing failure/Lock/draft guards. Never save output or website.
3. Execute source default/constraint methods and disposable migration/isolation/
   pending/corrupt/logout checks plus isolated native lifecycle checks. Update
   docs/BDD and run final fmt/Clippy/existing tests/bins/doc gate.

Risk: legacy binaries reject v2 instead of silently dropping Username options;
v1 is never rewritten by loading. Existing pending/corrupt files remain intact.
No vault data format/key changes, no external alias request or new dependency.

Current status: all three implementation steps and scoped checks passed. Five
cases executed actual source default adjusters. Core migration, no-write reads,
account/region isolation, logout, pending recovery and malformed-file preservation
passed. A native driver used actual Unlock/poll/control/regenerate/Lock paths,
retained all three Username algorithms and Password/Passphrase kind, and verified
transient draft context/root-navigation separation. A second process restored the
same controls with settings and vault hashes unchanged. Final fmt/Clippy/29 existing
tests/all-bin build/rustdoc passed. Helpers removed, fake evidence retained.
Physical keyboard/pixel/a11y and server org policy remain unverified; forwarders
remain unfinished. Generator history is implemented above. Full goal stays active.

# Item password history

Port cipher.service.updateModelfromExistingCipher/adjustPasswordHistoryLength and
the password-history dialog: prepend a nonempty previous Login password when it
changes, then prepend each changed/deleted named nonempty Hidden field in source
order; retain the newest five. Preserve the old passwordRevisionDate unless a
nonempty Login password changes. No generator history or organization expansion.

1. password_history.rs/lib.rs: shared typed, zeroizing entries and pure change
   detection; metadata readers validate nullable values/dates at their boundary.
2. vault_transfer.rs/desktop.rs: local history in encrypted v4 metadata, retaining
   opaque imported properties; shared prepare_update handles both native callers.
   Existing v1–v4 files remain readable and unchanged until a successful save.
3. server.rs: decode history only through sensitive-access checks; add encrypted
   history rows during actual edits, preserving existing ciphertext/unknown fields
   and clone rekey behavior. No plaintext history in general display/agent copies.
4. gpui_preview.rs: source-style Password history dialog, colored values, date and
   Copy/Close, scroll and keyboard focus; recheck permission at Copy, discard on
   Lock, and respect dirty/dialog/worker guards.
5. Disposable source/core/native probes, docs/BDD and final fmt/Clippy/existing
   tests/bins/doc gate. Do not claim keyboard/visual acceptance without evidence.

Risk: history intentionally retains old secrets. Keep it encrypted at rest and
zeroizing in memory, out of logs/Debug/display snapshots; failed saves must retain
previous history. Use the existing v4 format; no destructive migration or new
dependency. Source-based checks precede implementation; no permanent tests.

Current status: steps 1–4 implemented; two actual TypeScript methods matched five
cases. Local public APIs and private server helpers passed encryption, ordering,
cap, revision date, permissions/reprompt, save rollback, Lock/reopen, export and
redaction checks. Native GPUI driver verified five rendered rows, open/close focus,
dialog guards, stale Copy rejection and Lock cleanup. Final fmt/Clippy/29 existing
tests/all-bin build/rustdoc passed. Disposable sources removed; artifacts retained.
Successful OS clipboard write, physical keyboard, pixel/icon/locale/a11y parity
and live server saves remain unverified. Full goal remains active.

# Bitwarden JSON transfer

Lock integration check: an isolated GPUI driver exercised queued picker results,
pending import/export cancellation, late completed/failed results and native
WM_CLOSE rejection after commit. All remained locked. A suspected stale Cancel
render was refuted once the isolated window was actually shown: the existing
dialog rendered committed state while its worker result remained held. Hidden
window runs were invalid rendering evidence. No production fix was retained.

Native integration: add Import data / Export vault dialogs to the existing tools
navigation, using the platform open/save picker. Preserve the underlying page,
dirty guards, source light dialog styling, password visibility/reset and keyboard
Cancel. Limit this flow to the implemented local plaintext JSON destination.
Extend worker results with transfer counts; scope picker callbacks to a dialog
generation. Cancel/Lock revoke pending operations at an atomic commit gate; once
writing starts, Cancel is disabled and window close waits for the worker. Keep
late results locked and report completed/failed writes truthfully. Verify picker
cancel/error, valid import/export, bad input/password, existing files, Lock and
restart with disposable backend checks plus owned native windows; then full gates.

Implement personal Bitwarden JSON transfer while preserving source metadata that
native forms do not expose (FIDO2 credentials, history, dates and unknown fields).
The current turn starts the storage/backend foundation; native file-picker/form
integration and runtime checks are required before claiming the flow is complete.
Account-restricted/ZIP/browser import and organization destinations remain later work; CSV/password-protected JSON are implemented above.

1. `vault.rs`: optional zeroizing transfer metadata, authenticated local v4 while
   preserving v1/v2/v3 reads, and current-session master-password verification.
2. `vault_transfer.rs`: bounded personal plaintext JSON parser/exporter; fresh IDs,
   folder relationships, eight cipher types, custom fields and multiple URIs;
   preserve unedited metadata and reject unsupported security policies atomically.
3. `desktop.rs`: local-only import staging/commit and authenticated export; archive
   transitions record their actual time in encrypted metadata. Keep server routes
   explicit until their permission/policy/export model is implemented.
4. GPUI: native Import/Export forms, format/plaintext warning, file-picker cancel,
   password confirmation, worker/Lock/account guards and explicit success/counts.
5. Disposable source round trips, v1–v4/downgrade/failure checks and isolated native
   flows; update docs/BDD with actual completion and remaining limits.

Risk: source metadata contains private credentials; it must stay encrypted at rest,
be zeroized in memory and never appear in logging/debug output. Imports stage fully
before one atomic vault commit; export failures never report success or overwrite
an existing file. No server mutation, migration rewrite on read or permanent tests.
Final gate: fmt, all-target/all-feature Clippy, existing tests, bins and rustdoc.

Current status: storage/conversion/local backend foundation and core checks passed.
Twelve source views (eight kinds + four nullable variants) matched 13 actual source
toView methods and cleanup using minimal view adapters. Twelve staged rejection
cases, real encrypted v1–v4 read-back, downgrade failures, pending rollback,
edit/reorder metadata rebase, clone and archive compatibility passed. Found and
fixed first-URI loss in the new parser; retained before/after evidence.
Final fmt/Clippy/29 existing tests/all-bin build/rustdoc passed. Native Import/Export
dialogs and file pickers are connected, including password reset, worker counts,
cancellation and Lock guards. A hidden-desktop probe identified actual button
bounds; the final production binary then imported/exported fake records, retained
records across restart, rejected bad JSON/password, cancelled Save and preserved
an existing file after OS replacement confirmation. Disposable helper sources
removed; fake artifacts retained. An instrumented native driver also verified
queued-picker Lock, pending import/export cancellation, completed/failed late
results and committed native-close rejection. Physical keyboard/OS-lock delivery
and GPUI visual/a11y acceptance remain before all of steps 4–5 are complete.
See VERIFICATION.md and checks/vault-transfer-result.json. Full goal remains active.

# Password / passphrase preferences — 2026-12-06

This earlier slice persisted personal Password/Passphrase options and last password
type per canonical account, restoring after unlock/restart. Username settings are
now covered by the v2 extension above; generator history and organization policies
remain outside both slices, and generated credentials are never options.

1. `generator.rs`: reuse typed options with strict serialization and shared
   passphrase validation; generation behavior stays unchanged.
2. `generator_preferences.rs`: bounded versioned account settings, canonical
   identity validation and atomic writes preserving corrupt/pending files.
3. `gpui_preview.rs`: restore before input subscriptions, persist valid changed
   options only, retain the other mode's last valid options, report IO failures,
   clear generated values and in-memory settings at Lock.
4. Check round trips/account isolation/invalid inputs/write failure with disposable
   assertions, then native Lock/reopen. Update docs/BDD with exact evidence/limits.

Final gate: fmt, clippy all targets/features, existing tests, build bins and rustdoc.
No vault format migration, external mutation or permanent test is needed.

Status: typed storage/source defaults/account isolation/invalid/pending and cached logout
checks passed. GPUI persisted-options restore inspected. A separate non-input Windows
desktop now proves native edit/invalid/Lock/unlock/restart (both modes), pending-save
failure and recovery through control events and durable-file assertions: 31 observations,
three process exits 0, stderr empty, vault unchanged. See generator-isolated-result.json.
Non-input desktop PrintWindow is black: lifecycle pixels, warning text, output wipe and
full a11y remain unverified. Earlier user-interacted process 122400 was left untouched;
all three isolated apps closed. No implementation changed after the prior full gates.
The full docs goal remains active; remaining work is listed below and in docs.

# Login passkey subtitle fallback — current source-parity work

Source LoginView.subTitle returns the normal username unless null/empty, otherwise
the first FIDO2 credential userName only. Advanced search already decodes this;
basic search/table currently use Item.username directly and omit the fallback.
1. server.rs: extract first-FIDO2-username decoding once and reuse it in advanced
   projection plus a guarded Login subtitle accessor. Keep normal/whitespace
   username precedence, first-only/empty/null behavior, validate metadata and
   propagate decrypt errors; never load passkey key material. Desktop delegates
   for remote records and preserves local username behavior. No Item/schema change.
2. GPUI/reference: reuse the guarded backend fallback only for Login with an empty
   username; keep lazy basic subtitle loading and existing gate/error behavior.
   Bank/table and SSH paths remain unchanged in this slice.
3. Disposable source getter/basic matcher comparison and encrypted metadata/proof/
   malformed/lazy cases, native basic query/table/proof in isolated profiles, then
   final fmt/Clippy/29 existing tests/build/doc. Update current docs/BDD.
Full passkey providers, other locales, original/live server and other docs work remain open.
Verification also reproduced a pre-existing display redaction bug: clearing primary
uri left the multi-URI vector searchable before/after proof (true/true/true). Clear
and zeroize that vector in the shared Session.display_contents path, extend the
existing reprompt test's public uri_rows assertions, and rerun the 0/1/0 probe.
No authoritative record/URI ciphertext is modified; this affects display copies only.
Implemented/verified: 45 getter cases and 468 source query pairs over three proof
phases; previous 126 advanced queries and local/type/closed boundaries pass.
URI probe changed true/true/true → false/true/false, with the existing reprompt test
extended. Final native fallback/Unicode/error recovery and both FIDO-name/URI proof
0/1/0/reopen0 passed. Snapshots unchanged, final gates/29 existing tests pass.
No Item/schema change or private-key reads; original/live runtime, full passkey
providers, remaining locales and overall docs work remain open.

# Advanced index cache — source-parity work

Source retains per-account/org Lunr indexes, keyed by count/latest revision. Native
currently rebuilds per render; migrate to a bounded in-memory cache while keeping
proof/Lock/data invalidation exact. No disk index or vault-format migration.
1. advanced_search::Cache: two ordered-ID scopes (table and folder context), each
   holding a zeroizing index and its latest successful normalized query/results.
   Reuse across renders/query changes; evict LRU scope on a third input subset.
   Refactor the existing normalization/parser route once; retain the uncached API
   for comparison/one-shot callers. Errors never publish/cache partial results.
2. Desktop local cache clears before commit and on Lock; server Session owns its
   cache and clears on proof changes, request/sync and before background transfer.
   Restrict Session.data to crate visibility and provide a read-only accessor so
   external callers cannot mutate underneath cached indexes; update reference reads.
   Reference local cache clears on commit/Lock; remote search uses Session cache.
3. Switch GPUI table/count/selection and reference search to backend-owned caches.
   Verify loader reuse, changed query, ordered/subset scopes/LRU, error recovery,
   same-count edits, proof 0/1/0, Lock/account change and worker invalidation with
   disposable probes; measure cold/warm performance on a synthetic vault. Native
   results/permission checks in isolated profiles, final fmt/Clippy/tests/build/doc.
The full docs goal, original/live-server runtime and basic FIDO2 remain open.
Implemented/source-checked: loader reuse/error/scopes/LRU/clear matrix, 126 cached
source-oracle queries, same-count edits, same-ID account switching and Session Send.
Debug synthetic 1,000-record probe: 45.407ms uncached, 36.217ms cold cache, 6.603ms
total/100 warm calls with projection forbidden. Native proof 0/1/0 and reopen 0
passed, unchanged snapshot/clean exit. Final gates/29 existing tests passed.
Source count/revision heuristic deliberately differs: complete ordered-ID scopes
and explicit backend clears preserve the uncached current-scope ranking contract.
Broad cold-remote/very-large-vault and egui/live/original runtime remain uncertified;
current cache status supersedes older ephemeral/cache-pending notes below.

# Search debounce — source-parity work

Source Desktop vault searchText$ uses debounceTime(100) then distinctUntilChanged.
GPUI currently searches/reconciles selection on every InputEvent::Change; egui
searches its editable string immediately. Keep raw text visible while applying
only the settled query. No vault/index format or caching change in this slice.
1. GPUI: replace the pending Task on each input, wait 100ms, apply only a changed
   current query while the session is open; parse/reconcile/clear reveal then.
   Ordinary category/page navigation retains the current search as before; the
   callback never changes the current page. Compare against the current input too.
   Lock and explicit folder navigation cancel pending tasks and zeroize the applied
   string; subscription events while closed must not schedule old searches.
2. Reference: separate applied text/deadline from editor text, request repaint at
   the remaining 100ms deadline; clear pending/applied/raw query on Lock.
3. Verify source operator order and cancellation (superseded query/Lock/navigation),
   native settled search/recovery/Lock in isolated profiles without touching PID
   104112 or forcing window coordinates; final fmt/Clippy/tests/build/doc.
Source index caching/large-vault performance and basic FIDO2 remain separate open work.
Implemented and checked: native seven old rows with new raw text before the 100ms
deadline, three settled rows; 68ms replacement cancels older query before it can
publish empty results, latest Visa-only result follows. Lock within 36ms of input
then reopen clears pending/applied/raw state. Both explicit reset paths and source
operator order checked with Bun strict assertions. Final gates/29 tests passed;
egui runtime, native folder-reset timing and duplicate-query reveal E2E remain
uncertified. Later status here supersedes historical debounce-pending notes below.

# Whole-row hover — user steering

Latest steering: monitor-2 reopen diagnosis. Isolated normal and maximized
close/reopen tests preserve exact monitor/x/y/w/h; no placement-code defect
reproduced. Retired the disposable native harness that forced screen (140,180)
every invocation, overriding user drags. Leave PID 104112 alone: user interaction
and a possible draft are present. See VERIFICATION.md and window-reopen evidence.
Advanced integration below is enabled and checked (21 projected rows/126 ranked
queries source-matched, native flows and final gates passed); source cache/performance
parity, basic FIDO2 fallback and original runtime/live-server checks remain open.

Move item hover from the ghost Name button to the entire 56px row, using the
source brand-softer fill (#eef6ff). Keep the Name button transparent in hover/press
and retain its focus/click behavior. Verify native Select/Name/Type/My folder hover,
leave, adjacent row, selection and keyboard; final fmt/build. Advanced search remains active below.
Native hover/click/checkbox/Escape and 7,400 scanline pixels passed at normal/minimum
widths, plus fmt/build. Synthetic keyboard-focus attempt was inconclusive; no new
keyboard certification. Evidence: row-hover-result.json / VERIFICATION.md.

# Advanced search / Lunr 2.3.9

Full requested behavior: route `>` queries to a native source-compatible Lunr index,
including field restrictions, presence, wildcard/fuzzy/boost, weighted ranking,
permitted custom Text fields/field names, attachments/organization metadata, and
index invalidation on data/account/proof changes. No JS runtime or plaintext disk index.
1. advanced_search.rs + lib.rs: typed parser for all eleven source index fields,
   exact lexer/parser/defaults/errors and UTF-16 spans; retain Lunr MIT license.
   Compare with locked source Lunr 2.3.9 AST/errors, including escaped separators,
   malformed modifiers, Unicode and numeric extremes. Parser alone does not enable UI.
2. Native tokenizer/index/scoring: source field extraction/boosts/pipeline, wildcard
   and fuzzy expansion, required/prohibited sets, score ordering and invalidation.
3. Backend metadata projection for fields/attachments/org IDs through existing
   guards; switch GPUI/reference `>` routing, error/empty states and folder/selection
   callers, retire literal basic treatment; native comparison and final gates.
Work remains active until all stages and original runtime/permission checks pass.
Stage 1 final check: disposable exact-source AST/error oracle plus fmt/test/Clippy/build/doc.
Stage 1 implemented: 6,326 inputs match source clauses/defaults or exact error/spans,
including 3,479 accepted and 2,847 rejected; field order, redacted Debug and zeroize
checked. Final gates passed. Later stages are implemented as described below.
Stage 2 core implemented in advanced_search/index.rs: extracted Text/Array fields,
source boosts/BM25 vectors, UTF-16 wildcard/fuzzy token sets, presence and stable
ranking. 1,092 queries across eight corpora match locked Lunr result order/scores.
Index/token buffers zeroize; no cache or disk serialization. Fuzzy construction
and intersection stop with explicit SearchError after 1,000,000 work steps (also
reject nonfinite/greater-than-limit distance), unlike source's unbounded work.
Stage 2 field extraction and stage 3 routing are now implemented below.

Next integration sequence: projection.rs projects all eleven fields from Item plus
currently permitted server metadata (name/Text custom fields, attachment filenames,
organization ID, source SSH fingerprint and Login FIDO2 fallback). Reuse encrypted
item-key decoding; never decrypt Hidden/Boolean/Linked values for indexing. Preserve
source URI hostname/port/processed-path/regex behavior, joined attachment extension
stripping and Card subtitle star removal. No storage-format change.
Then add one fallible ranked-row path per UI operation, scoped by category/folders,
route normalized `>` before basic matching, and use it for table/folder counts and
selection. Build/drop an ephemeral index per operation so no private search tokens
survive a proof change, Lock, account switch or data mutation. Source index caching
is deferred until native invalidation can preserve these guarantees; no JS runtime.
Final verification: source projection/ranking oracle, encrypted backend permission
and mutation probes, native advanced queries/errors/selection/Lock, then fmt,
all-target/all-feature Clippy, existing tests, all-bin build and rustdoc.
Integration verified: 21 projected documents/126 queries match source extractors
and Lunr in before/verified/revoked phases. Local same-count name/Text edits and
Lock/reopen preserve only new search tokens. Native ranking/boost, URI port,
attachment stem, FIDO2 fallback, Hidden exclusion, fuzzy required/prohibited,
syntax error/recovery, retained details, folder counts and Lock passed in isolated
profiles. Final gates/29 existing tests passed. Explicit parser errors are shown
in the native results rather than source's silently empty catch path. Native index
cache/debounce/performance, basic FIDO2 fallback, egui runtime, org sync and original
runtime/live-server behavior still require work; the overall goal remains active.

# Basic-search structured subtitles

Source basic search uses CipherViewLikeUtils.subtitle, not a generic username.
Reuse the existing source-mapped Item::table_subtitle and current reveal/proof gate.
Bank is intentionally different: basic search has no i18n service and uses raw
BankAccountView.subTitle (bankName); the table's localized type/suffix stays unchanged.
1. search.rs: replace username target with a lazy fallible subtitle loader; only
   load when name/notes/host/id targets have unmatched terms. Zeroize raw/normalized
   subtitle, propagate malformed SSH formatting errors. No persistent index/cache.
2. GPUI: Result filters for table, selection reconciliation and folder counts;
   show search errors without clearing selection or presenting partial results.
   Load subtitle only after can_reveal. Reference list shares the same Result path.
3. Retire Filter::matches string wrapper; sidebar counts use category predicate.
   Update five existing category tests to call that predicate, preserving assertions.
4. Disposable source/permission/lazy-error probes; native card/identity/document/
   bank/SSH search and restricted/protected metadata, docs/BDD, final gates.
No vault format changes. FIDO2 username fallback (metadata not yet ported), debounce,
other app locales and advanced Lunr remain open.
Implemented/source checked: 279 rows × 34 queries in permitted/withheld modes,
independent SSH fingerprint, lazy/error probes; native typed queries and proof
0/1/0 passed. Fixed the native-discovered error-toolbar regression and verified
query recovery, folder error and retained selection on final source. See
VERIFICATION.md and search-subtitle-result.json; full app goal remains active.

# Basic-search hostname and minimum query length

Source: Bitwarden SearchService + Utils.getHostname and locked tldts/core 7.6.0.
1. search_hostname.rs: port extraction/validation, permissive host/port, Unicode,
   IPv4/IPv6, percent decoding and frozen Unicode IP mappings; retain MIT license.
   Compare directly with the exact package; no network in app search.
2. search.rs: replace full URI/folder targets with parsed Login URI hostnames,
   skip regex mode 4; English minimum 2 UTF-16 units except any Han/Hiragana/
   Katakana/Hangul. App language is currently fixed English; no unused locale knob.
   Keep name/notes/current username; structured subtitle and Lunr remain pending.
3. GPUI placeholder Search vault, update source/BDD expectations, disposable oracle
   and native positive/negative/short/CJK cases; final fmt/tests/Clippy/build/doc.
No vault/schema migration. Host/path search changes deliberately match the source;
folder scope continues through the existing folder selector. Debounce, other actual
app locales, structured subtitle and advanced Lunr are not certified in this slice.
Implemented: exact tldts comparison 5,728 cases, 24 source search queries and native
hostname/path/query/secondary/regex/folder/short/CJK/category behavior passed. Both
native processes exited 0 with unchanged encrypted fixture; see VERIFICATION.md.

# Basic vault search terms and normalization

Source SearchService basic path: normalize lowercase with NFD, remove only
U+0300–036F, split ECMAScript whitespace, AND terms across targets; notes and
8-character-or-longer ID prefixes are searchable, passwords/custom fields are not.
1. search.rs/lib.rs/Cargo: parsed zeroizing query and normalized metadata targets;
   use the already locked ICU 2.4.0 dependency for NFD, no stored data migration.
2. desktop Filter and GPUI: separate category matching, parse once on input, clear
   parsed state on Lock/folder navigation; preserve folder/URI native extensions
   until the hostname-only source path is ported and switched. Existing matches
   wrapper remains for sidebar counts/tests. Reference list uses the same query.
3. Disposable source comparisons and category/privacy probes, native search with
   multiple terms/accents/notes/no-results; BDD/docs, final fmt/tests/Clippy/build/doc.
Single-character locale rules, advanced Lunr, hostname extraction/subtitle parity
and debounce remain explicitly open; this slice does not certify full search parity.
Implemented and source/native checked: 81 query/item pairs, 11 normalization cases,
category/privacy probes and native counts 1/1/1/0/1/0/3. Fixture bytes unchanged,
clean process exit and stderr. Evidence and remaining source differences are in
VERIFICATION.md / checks/basic-search-result.json.

# Hidden custom-field character count

Source: cipher-view/custom-fields-v2 and components/color-password. Count is a
detail-view toggle available only for revealed, permitted Hidden fields. It renders
one cell per Unicode code point (Array.from), alternating backgrounds, ASCII digits
in primary, non-word symbols in danger, letters/underscore and source emoji in main.
Count preference survives hide/reveal but is cleared on native item/account/lock
transitions alongside reveal state. No editor length warning exists in this source.
1. password_display.rs + lib.rs: source character classification with frozen emoji
   ranges; disposable comparison against the original JavaScript across Unicode.
2. gpui_preview.rs: scoped count toggle and wrapping 28px numbered cells, using the
   authoritative permission-filtered fields. Copy continues through the existing
   field action, never including the count labels. No persistence/schema change.
3. Native local and restricted cache checks, docs/BDD; final fmt/tests/Clippy/build/doc.
Organization events and full screen-reader/selection-copy parity remain separate gaps.
Implemented: classifier matches all Unicode scalars; native reveal/count/hide,
33-code-point Unicode wrapping, count off, item reset, Lock and restricted cache
passed. Local original/cache bytes unchanged. Final light palette follows source
theme tokens; see password-display-result.json and VERIFICATION.md for hash/scope.

# Custom-field dialog hints

Scope: source English type hints in Add, plus the Linked label hint only in Add.
gpui_preview.rs: render source strings and retain a Select confirmation subscription
to refresh the deferred dialog body. No vault/schema changes; edit-label behavior
stays unchanged. Source-string comparison, fmt, Clippy and build are the final
checks. Native normal four-type switching, minimum Linked/Text wrapping, edit-label
hint omission and clean Cancel passed on the final binary; full accessibility remains
unverified. Encrypted fixture bytes stayed unchanged; evidence: custom-hints-result.json.

# Sidebar scrollbar and overlay details

Implemented and verified: final-source normal/minimum native captures, wheel/track/
drag, fixed header/account controls, occlusion, close/reopen, dirty/nested dialogs,
focus/Escape (including after Save), Lock and 85,200 equal visible table-header
pixels passed. Final fmt, 29 tests, all-feature Clippy, bins, docs and pipe passed.
Full Desktop parity remains active; no animation/pixel/a11y completion claim.

User steering: visible scrollbar for left navigation; keep right details hidden
until selecting/creating/editing an item, then float it over the main panel without
shrinking the table. This extends the in-progress custom-field work, not replacing it.
1. gpui_preview.rs: persistent left/right scroll handles and visible vertical
   scrollbars; fixed navigation header/account controls remain reachable.
2. Replace the in-row 380px split pane with an absolute right panel above the main
   content, sticky Close header, bounded scroll body, occlusion and dialog layering.
   Preserve dirty/proof/Lock rules, Escape and focus return; reset scroll on selection.
3. Native normal/minimum: scrollbar wheel/track/drag, table columns stay at the same
   coordinates before/after opening; close/reopen, edit/dirty, nested dialogs, Lock.
   Update design/BDD and run the final gates together with custom-field changes.

# Custom-field editing and persistence

Editing/storage foundation implemented: source linked order/defaults, payload/
source/revision/permission/clone probes, v1/v2/v3 and actual old-reader rejection,
native CRUD/Save/exact four-field decrypt, dirty/Cancel/Lock/reopen, cached policies
and multiline-editor regression passed. 119 BDD headings / 35 links checked.
Reference editor, source events, full a11y and live API remain pending.
Extend the existing read path with source Text/Hidden/Checkbox/Linked
add-label dialog, label edit/delete, value/linked edits and move up/down. Preserve
unknown/raw properties, forbidden Hidden values, revision checks, dirty/Cancel,
clone rekeying and all-or-nothing Save. Source: cipher-form/custom-fields plus its
add-edit dialog/spec, field enums and linked option decorators. No organization
policy/events/autofill or count coloring in this slice; full port stays active.

1. custom_fields.rs / vault.rs: serializable zeroizing fields, source row identity,
   ordered linked choices/validation; additive optional Item fields; local envelope
   v3 with authenticated AAD when fields are present, read v1/v2 unchanged. Older
   binaries must reject v3 instead of silently dropping fields.
2. server.rs / desktop.rs: populate an explicit editable draft, revision check,
   encrypt only edited fields, keep unknown properties and immutable unsupported/
   forbidden rows, enforce source identity/type and add/delete policy at Save.
   None continues to preserve unloaded ciphertext for old metadata callers.
3. GPUI editor: typed controls and add/edit-label dialog, source choices, per-row
   hidden eye, add/edit/delete/move actions, dirty/required guards and focus cleanup.
   Wire shared data into reference UI and local detail reads.
4. Disposable source/core/local encryption/payload/permission/clone checks and
   actual native create/edit/reorder/delete/Cancel/Lock/reopen. Update BDD/docs.
   Final verification: fmt, existing tests, all-feature Clippy, bins, docs and pipe.
Risk: lossy old readers, stale row identity, deleting forbidden/unknown ciphertext,
   hidden values in labels/dirty state, cloned keys and partial writes.

# Read existing server custom fields

Read-only path implemented and verified: 270 original-source linked-label cases,
encrypted policy/preservation/clone/cache probes, GPUI normal/minimum/Copy/proof/
Lock/reopen, exact final executable smoke and unchanged cache hashes passed.
Final fmt, 29 existing tests, all-feature Clippy, all-bin build, docs and Windows
diagnostic passed; 117 BDD headings / 35 local links. Full custom-field CRUD and
other Desktop parity work remain active.
Expose existing personal-server Text, Hidden, Checkbox and Linked
fields in both native detail drawers, without changing encrypted records or the
local vault format at that read-only stage. Editing/local v3 are handled by the
follow-up above; organization events and autofill remain.

1. custom_fields.rs / lib.rs: typed zeroizing presentation and source linked labels.
2. server.rs / desktop.rs: policy-checked reads from raw encrypted records; deny
   reprompt, omit Hidden values without viewPassword, report corrupt known fields,
   retain unsupported records without decoding or rewriting them.
3. gpui_preview.rs / egui_reference.rs: ordered detail cards, independent reveal,
   read-only checkboxes, linked labels and copy via current clipboard handling.
   Clear reveal state on item/session changes; recheck access on each action.
4. Disposable source-label/checkbox comparisons and private encrypted/policy/cache
   probes, native drawer checks and metadata-write preservation. Update BDD/docs.
   Final verification: cargo fmt --check; cargo test; cargo clippy --all-targets
   --all-features -- -D warnings; cargo build --bins; cargo doc --no-deps.
Risk: revealing a Hidden value after permissions change, linked-password leakage,
   interpreting unknown types as Text, decrypt errors hidden by empty output or
   preserving reveal state across items. No data migration or new dependency.

# Passport and driver's license

Implemented foundation and verified: 1,540 original-source calendar groups plus
parse/display/subtitle/field comparisons, both encrypted personal payloads/clone/
permissions, native create/edit/invalid Save/Lock/reopen and final identifier/date/
protected/hidden checks passed. Final fmt, 29 existing tests, all-feature Clippy,
build, rustdoc and Windows diagnostic passed; 116 BDD headings / 35 links. Complete
blur/touched/pixel/a11y/live-server parity remains pending.
Port personal Passport (type 8, 13 fields) and DriversLicense (type 7,
11 fields) through shared encrypted records and both native forms. Source dates
are month/day/year groups, not free-text date fields. No organization, event-log,
locale or original-runtime parity claim; no new dependencies/permanent tests.

1. document_date.rs / lib.rs – source parse/combine/numeric/calendar rules and
   transient drafts preserving untouched imported strings; all-or-nothing Save,
   four-character year, month/day validity, source 0–99 year behavior and date display.
2. structured.rs / vault.rs – zeroizing records in source form/view order, source
   sensitive/Copy flags and table subtitles; empty values encode absent, old enum
   readers reject new kinds. Add date labels without changing existing field records.
3. server.rs – decode/encrypt personal types 7/8 via shared structured paths; retain
   raw keys/unknown fields/clone rekeying and hidden/read-only/reprompt guards.
4. gpui_preview.rs / egui_reference.rs – category/create entries, shared three-part
   date controls, bounded numeric edits and Save validation; partial date edits count
   as dirty and never reach storage/network; clear transient date state on close/Lock.
5. Disposable original-source date/subtitle/field comparisons, encrypted round-trip/
   payload/permission probes and native create/edit/invalid-date/reopen/minimum checks.
   Update source/design/BDD. Final gate: fmt, existing tests, all-feature Clippy,
   build, rustdoc, Windows diagnostic and final executable/cache evidence.
Risk: wrong wire type, unmasked identifiers, clearing partial/untouched dates, losing
   unknown fields, weakening hidden ciphertext or missing dirty state for partial dates.

# Source table subtitles

Implemented and verified: 275 original-source comparisons, native 501-item normal/
minimum/keyboard/scroll and cached permission/proof checks; final executable smoke
repeated with PIDs 122536/114788. Reference cell headless constraints passed at three
widths. Final fmt, 29 existing tests, all-feature Clippy, build, rustdoc and Windows
diagnostic passed; 114 BDD headings / 35 links. No full Desktop parity claim.
Single-line native item names → source secondary text in GPUI and
egui. Source table calls CipherViewLikeUtils.subtitle with i18n, so BankAccount
uses localized account type and masked suffix, not BankAccountView.bankName.
No storage format/dependency changes; source login FIDO fallback and unsupported
SSH key formats remain dependent on their broader ports.

1. structured.rs / vault.rs – pure source subtitle formatting for Card, Identity,
   BankAccount; Login/native Passkey username, empty Note, derived supported SSH
   fingerprint with visible errors. Preserve JS UTF-16 suffix boundaries and source
   short-number rules. Keep model summary/search behavior unchanged.
2. gpui_preview.rs / egui_reference.rs – name plus muted truncated subtitle within
   existing rows, guarded by can_reveal before formatting; one item button/focus stop.
   Preserve selection, dirty navigation, 56px GPUI virtualization and name tooltip.
3. Disposable differential source cases and native mixed-item/minimum/keyboard/
   truncation evidence; update misleading bank table notes and BDD. Final gate:
   fmt, existing tests, all-feature Clippy, build, rustdoc and Windows diagnostic.
Risk: exposing restricted values or full card/account numbers, wrong short/Unicode
suffixes, extra focus stops, wrapping rows and breaking virtualization assumptions.

# Bank account cipher and native form

Implemented foundation; final fmt, 29 existing tests, all-feature Clippy, all-bin
build, rustdoc and Windows named-pipe diagnostic passed. Disposable encryption/permissions and
native create/edit/choice/PIN/Save/Lock/reopen/minimum/Clone-Cancel passed. Table
subtitle rendering is implemented by the follow-up above; full view/event/a11y/live-server parity remains pending.
Port the source BankAccount cipher (type 6) and its ten encrypted
fields, bank-name subtitle, seven account types plus empty selection, four masked
values and ASCII-digit PIN input. Reuse structured forms, permission guards and
raw clone rekeying. Passport/driver's license and organization support remain
separate pending work; no new dependencies or permanent test cases.

1. vault.rs / structured.rs – add BankAccount kind and zeroizing typed record;
   preserve source field order, sensitive flags, choice labels and bank subtitle.
   Existing encrypted envelope stays compatible; older enum readers reject this
   new kind rather than silently rewriting an incomplete record.
2. server.rs – skipped type 6 → personal bank sync/create/update through the existing
   structured encoder, preserving unknown raw fields, item key and hidden ciphertext.
3. gpui_preview.rs / egui_reference.rs – add category/create entry, reuse structured
   editor/detail views, filter PIN edits and retain visibility/reprompt/dirty guards.
4. Disposable source/model/encrypted round-trip/server probes, native form evidence,
   source/design/BDD notes. Final gate: fmt, existing tests, all-feature Clippy,
   build, rustdoc and Windows self-check; report runtime/live-server limits exactly.
Risk: wrong wire type, exposing account numbers, losing unknown fields, corrupting
hidden values, or normalizing imported data outside an explicit editor interaction.

# Master-password reprompt dialog

Implemented and verified: deferred source dialog, autofocus/eye/required handling,
wrong/correct proof and Cancel/Escape with late-grant revocation. Native regression
exposed Input PressEnter from a focused suffix; exact input-focus filtering now
preserves eye Enter/Space without submitting. Final executable passed native keyboard,
minimum, cross-item, in-flight cancellation and hidden/read-only checks; encrypted
cache unchanged. Final fmt, 29 existing tests, Clippy, build, rustdoc and Windows
diagnostic passed; 112 BDD headings / 35 links. Dirty-draft re-verification, Lock while
the modal is active and pending SSH were inspected, not runtime-certified here.
Full Desktop parity remains in progress. See VERIFICATION.md for exact evidence.

1. gpui_preview.rs – inline protected-item form → deferred native 520px dialog,
   source title/description, autofocus, named eye suffix, Enter/OK and Escape/Cancel.
   Keep the underlying item/draft hidden until existing backend verification allows it.
2. Reprompt lifecycle – empty required validation, busy input/OK/eye guard, retained
   stable keyboard focus while worker runs; replace credential entities/reset mask on
   submit/selection/Cancel/Lock. Cancel marks pending verification cancelled so late
   grants are revoked. Dirty protected drafts retain existing discard/keep guard.
3. Integrate dialog notification, navigation/Settings/SSH deferral and Lock cleanup;
   close after successful proof or target removal. No account/cache schema change,
   no local policy bypass, no unsupported SSO proof. Batch/delete dialogs stay separate.
4. Disposable encrypted protected/hidden/read-only cache fixture, native normal/minimum
   mouse/keyboard/required/wrong/correct/cross-item/Cancel/Lock checks, unchanged cache
   hash and source/BDD notes. Final gate: fmt, existing tests, Clippy all targets/
   features, all-bin build, rustdoc, Windows diagnostic and strict Bun evidence.
Risk: modal stacking, revealing underlay, lost Escape focus during async proof, stale
grant after cancellation, dropping a hidden dirty draft or retaining credential undo.

# Remember Windows window geometry

Implemented and verified against the user's latest instruction: forced monitor 2
removed from both renderers; GPUI remembers monitor/relative normal bounds/maximized.
Native exact primary/secondary restart, minimized/maximized and pending-failure
checks passed, with 49 stable samples over 12 seconds on each monitor. Two earlier
uncontrolled late captures remain unattributed in VERIFICATION.md. Final fmt,
29 existing tests, Clippy, build, rustdoc and Windows diagnostic passed; 111 BDD
headings / 35 links. Full Desktop parity and egui geometry persistence remain pending.

1. window_state.rs / lib.rs – no geometry record → bounded versioned atomic file
   harbor.window-settings with monitor identity/work origin, normal screen x/y/w/h
   and maximized state; reject
   malformed/overflowing records, retain old/pending files, no read-time writes.
2. window_placement.rs – remove forced DISPLAY2 code and its egui caller; restore
   saved monitor/relative geometry. First launch keeps the OS default. Missing
   monitor or unreachable titlebar fits/centers on primary. Capture normal bounds
   while minimized/maximized, avoiding minimized sentinel coordinates.
3. gpui_preview.rs – apply saved state before rendering; accepted close captures and
   saves it. Dirty-draft close refusal does not save or discard. Geometry errors are
   reported; settings never contain credentials. Native reopen tests with moved/
   resized/minimized/maximized windows plus malformed/offscreen/pending probes.
4. Finish editor-visibility runtime evidence and docs together with this feature;
   remove owned disposable sources, then fmt/tests/Clippy/build/rustdoc and Windows
   diagnostic, exact final executable restart proof and strict Bun evidence.
Risk: offscreen restore, DPI/work-area coordinate differences, retaining minimized
sentinels, breaking close guards or overwriting invalid data. Scope is main GPUI
window on Windows (including compatibility binary); egui reference stays separate.

# Item editor secret visibility

Implemented and verified: source-style Password/TOTP/Card/Identity suffix controls,
shared auth/field helpers, runtime new/edit/clone/Lock/reset and unchanged six secret
values. Native keyboard/minimum/Save/Close evidence and final combined gates passed.
Live restricted-server behavior and reprompt/batch/delete eye controls remain pending.

1. gpui_preview.rs / shared field rendering – duplicate auth suffix layout and
   editor Password/TOTP/structured Show buttons → shared 32px native eye suffix,
   stable named tooltip and retained label focus. Existing auth uses same helper.
2. Editor secret targets – use existing revealed_fields for independent Password,
   TOTP and sensitive Card/Identity values. Recheck unlocked/busy/source permission
   at click; preserve old missing-TOTP restriction. Resolve clone permission from
   its source. Toggle only mask state; no draft value/persistence changes.
3. Verify with disposable native Login/Card/Identity and clone/cancel/save/reopen/
   Lock checks on monitor 2, normal/minimum/keyboard, source/BDD updates. Final gate:
   fmt, 29 existing tests, Clippy all targets/features, all-bin build, rustdoc,
   Windows diagnostic and strict Bun artifact checks.
Risk: revealing a restricted field, mutating a draft on toggle or stale reveal after
reopen. Keep source identities, backend enforcement and per-editor reveal reset.
Reprompt/batch/delete fields and unsupported item types remain separate pending work.

# Authentication password visibility

Implemented and verified: independent source-style eye controls, stable tooltip,
credential reset and busy guard. Native create/validation/mode reset/Lock/Unlock,
Tab/Space/Enter, minimum layout and final tooltip repro passed on monitor 2.
Final fmt, 29 existing tests, Clippy, build, rustdoc and Windows diagnostic passed;
109 BDD headings / 35 links. Full Desktop parity remains in progress.

1. gpui_preview.rs / auth fields – permanently masked master/confirmation inputs
   → source-style suffix eye buttons, independent click/keyboard toggles, preserving
   values/caret and validation. All local/server/saved-account auth routes share it.
2. design.rs – four embedded icons → add eye/eye-off assets using the existing
   native asset provider, stable Toggle visibility tooltip. Credential reset masks
   both fields and clears reveal state;
   busy controls cannot reveal an in-flight credential. No credential persistence.
3. Source/design/BDD notes; disposable native monitor-2 keyboard/mouse, independent
   confirmation, mode-reset, submit/error-reset and minimum-size checks. Final gate:
   cargo fmt --check, cargo test, Clippy all targets/features, build and rustdoc,
   followed by Windows diagnostic and strict Bun evidence.
Risk: stale visibility after switching accounts, exposing busy credentials, changing
input text/undo state or losing keyboard focus. Existing clear_passwords replaces
credential entities and must remain the common reset path. Item/batch reveal controls
and unsupported authentication methods are separate pending work.

# Numeric session timeout foundation

Implemented and verified: local numeric presets and Custom, atomic per-account
persistence, focus-aware timer, invalid-value retention and save-failure rollback.
Native monitor-2 restart/minimum/failure checks and synthetic focus notifications
passed. Final fmt, 29 existing tests, Clippy, all-bin build, rustdoc and Windows
diagnostic passed; 108 unique BDD headings / 35 local links. See VERIFICATION.md.
Full Desktop parity remains in progress, including remote policy and OS modes.

1. session_timeout.rs / lib.rs – fixed five minutes → validated numeric minutes,
   source presets 0/1/5/15/30/60/240 and Custom hours/minutes; separate bounded atomic
   per-account session-settings file. Default five minutes; invalid files retained.
2. gpui_preview.rs – source Security select/custom inputs for local vault, immediate
   valid saves/error rollback, accepted-value timer and no auto-lock while focused.
   Remote stays five minutes with controls unavailable until org-policy evaluation;
   OS-event/Never/logout modes remain pending, not substituted with fake behavior.
3. Disposable parse/expiry/focus/storage probes, native monitor-2 preset/custom/
   invalid/reopen and one-minute inactive lock checks; source/design/BDD notes.
   Final fmt/tests/Clippy/all-bin build/rustdoc/Windows diagnostic + strict evidence.
Risk: locking during active use, saving partial invalid custom values, changing
remote policy semantics, read-time rewrites or unbounded/overflowing durations.
Full policy-aware remote and OS timeout actions remain required for Desktop parity.

# Minimize when copying

Implemented and verified: default-off account option, atomic persistence/legacy APIs,
source checkbox/hint, Window threaded through all GPUI Copy paths. Native Generator
and Login minimize, restore/restart, keyboard off, minimum layout and expiry while
minimized passed. Native save failure exposed stale success feedback; shared error
path now clears it, and the final executable passed the exact repro and retained-off
Copy check. Final fmt, 29 existing tests, Clippy, all-bin build, rustdoc and Windows
diagnostic passed; 107 BDD headings / 35 links. See VERIFICATION.md for runtime scope.
Full Desktop and other Settings features remain in progress.

1. clipboard.rs – delay-only account settings → default-off minimizeOnCopy flag,
   read old files unchanged and omit false on write. Keep delay load/save API;
   options load/save shares validation/atomic write and preserves other flags.
2. gpui_preview.rs – Account preferences checkbox with source label/hint; load/save
   per current account and retain old state on error. Thread Window through every
   Copy caller; shared copy helper writes/owns value first, then minimizes only when
   enabled. Clearing/Lock do not trigger minimize. Preserve expiry and permissions.
3. Disposable model/legacy/account/failure probes, native monitor-2 checkbox/Copy/
   restore/off/restart checks and BDD/source/design notes. Final fmt/test/Clippy/
   all-bin build/rustdoc/Windows diagnostic and strict evidence; no permanent tests.
Risk: minimizing on failed/blocked Copy, changing another account, dropping delay,
old writers removing the new flag or losing ownership timeout while minimized.
Tray/background behavior and other Settings controls remain separate work.

# Desktop Settings dialog and tabs

Implemented and verified: deferred three-tab dialog, underlying route/item retained,
keyboard tabs and select, immediate clipboard save and SSH status refresh, Close/
Escape/reopen and actual idle Lock cleanup. Owned monitor-2 normal/minimum passed.
Final fmt, 29 existing tests, Clippy, all-bin build, rustdoc and Windows diagnostic
passed; 106 BDD headings / 35 local links. See VERIFICATION.md for native guard/a11y
coverage limits and remaining full Desktop/Settings implementations.

1. gpui_preview.rs – flat Settings route → source-style deferred Settings dialog
   with Security / Account preferences / App preferences tabs. Move session/storage,
   clipboard and SSH content into their respective tabs; retain unsupported limits.
2. Preserve underlying route/selection, dirty-draft guards and immediate clipboard
   save; add tab focus/arrows/Home/End, Escape/Close and Lock cleanup. Notify deferred
   body on preference/SSH/job changes; do not replace other pending dialogs.
3. Update source/design/BDD, owned native monitor-2 normal/minimum tab/keyboard/
   clipboard/close/Lock checks. Final fmt/tests/Clippy/all-bin build/rustdoc/Windows
   diagnostic and strict artifact assertions. No permanent tests per CLAUDE.md.
Risk: root dialog reentrancy, stale body after Lock, select Enter closing Settings,
hidden failure feedback or losing current vault/editor context. Remaining settings
implementations (PIN/biometrics/theme/autotype) remain separate work, not fake toggles.

# Desktop Clear clipboard preferences

Implemented: typed per-account local preference, ownership deadline, every GPUI Copy
caller and Settings select. Source/core storage/expiry checks and native 10-second,
external replacement and recopy checks passed. Final fmt, 29 existing tests, Clippy,
all-bin build, rustdoc and Windows diagnostic passed; 105 BDD headings / 35 links.
Follow-up native Never selection/Lock/exit, restart persistence and failed-save
rollback passed without application changes; see VERIFICATION.md.
Full Desktop Settings/design/OS integration remain in progress.

1. clipboard.rs / account_state.rs / desktop.rs – no timed copy policy → typed
   source seven delays (default five minutes), per-account bounded/validated atomic
   settings file separate from startup preferences and vault; pure owned-copy expiry.
2. gpui_preview.rs – route every copy through one ownership/deadline helper; timer
   clears only an expired still-owned value. Copy replacement resets its deadline;
   Lock/exit keeps existing ownership clearing. Settings Account preferences select
   persists immediately; error restores prior selection, session open loads its
   account setting. URI Default label resolves to Base domain (Desktop source).
3. Source/BDD/design notes, disposable deterministic model/storage/error checks,
   native monitor-2 Settings persistence and timed-copy/replacement checks; final
   fmt/tests/Clippy/all-bin build/rustdoc/Windows diagnostic and strict evidence.
Risk: clearing another app's clipboard, old timer clearing a newer copy, wrong
account settings or corrupt preferences overwritten. Browser default-URI controls,
OS integration and other Desktop settings are outside this slice. No permanent tests.

# Login URI match detection

Implemented and verified: row Show/Hide + source-ordered strategy select; advanced
Warning/Continue/Cancel/help, rollback/focus and pending Lock cleanup. Native mouse,
keyboard, standard/minimum monitor-2 flows and exact persisted-data comparison
passed. Final fmt, 29 existing tests, Clippy, all-bin build, rustdoc and Windows
diagnostic passed; 104 BDD headings / 35 doc links. See VERIFICATION.md for coverage
limits. Global defaults, app pairing and full Desktop parity remain in progress.

1. gpui_preview.rs – read-only match labels → per-row Show/Hide match detection,
   source-ordered Default/Base domain/Host/Exact/Never/Starts with/Regular expression
   select. Preserve unknown values and provenance; no account-default inference.
2. Advanced selection → Warning/Continue/Cancel with source risk text and help link;
   unchanged advanced selection does not warn. Commit to draft only on Continue;
   Cancel/Escape restores prior selection, Lock closes and clears pending state.
   Bind callbacks to row entity identity and recheck current editor permissions.
3. Update design/BDD/port notes, disposable source/model checks and native monitor-2
   normal/minimum select/confirmation/cancel/Save/reopen flows. Final verification:
   cargo fmt --check; cargo test; cargo clippy --all-targets --all-features -- -D warnings;
   cargo build; cargo doc --no-deps; Windows self diagnostic and strict evidence.
Risk: wrong row after reorder, provisional unsafe value saved, stale confirmation,
unknown match coercion or false dirty state. Browser autofill/app pairing and global
match defaults remain separate work. No permanent tests per CLAUDE.md.

# Login multiple URLs

Implemented and verified: ordered URL editing, full-list search/details and first
non-desktop Generator context; server metadata/checksum/revision/cache/clone probes;
authenticated local v2, old-reader rejection and oversized-save atomic rollback.
Native monitor-2 Add/Move/Remove/Save/Cancel/minimum flows and persistence passed.
Final fmt, 29 existing tests, all-target/all-feature Clippy, all-bin build, rustdoc
and Windows diagnostic passed. 103 BDD headings / 35 local doc links checked.
See VERIFICATION.md for exact runtime scope. Full Desktop port remains in progress.

1. vault.rs / desktop.rs / egui_reference.rs – optional typed LoginUri list with
   legacy primary URI retained; absent list reads old files unchanged, UI baseline
   does not dirty/migrate untouched legacy values. Search all URLs and preserve
   extra rows when the reference UI changes only primary. Read v1 without rewriting;
   typed-URI saves use authenticated v2 so pre-feature writers reject the new data.
2. server.rs – decrypt all URI rows, retain numeric match and stable source indexes;
   upgrade old cached rows from authenticated raw data in memory. Encode ordered
   full-list edits preserving per-row unknown metadata by origin, rejecting duplicate/
   stale origins and refreshing encrypted base64 SHA256 URI checksum. Legacy None
   retains raw extra rows. Clone rekey/hidden-password safety must continue working.
3. gpui_preview.rs – Login URL row editor with Add/Remove/Move up/down, min one row,
   target focus and current edit/clone permission guards; match values preserved.
   Details/search/Generator use the full ordered list, first non-desktopapp context.
   Match-setting UI, autotype app pairing and browser autofill remain separate work.
4. Disposable legacy/local/remote encode/cache/clone/error probes and owned native
   monitor-2 add/reorder/remove/Cancel/Save/reopen/Generator first-non-desktop flows;
   source/BDD/design notes. Final fmt/tests/clippy/build/docs/Windows diagnostic.
Risk: dropping hidden URI metadata, applying it to another row after reorder,
stale checksums, false dirty state on old files, unknown match coercion, or changing
private fields while editing metadata. No permanent tests per CLAUDE.md.

# Website-name Catch-all Generator

Implemented and verified: WebsiteCatchall/hostname/raw fallback, source Random/
Website name radios with native keyboard focus, primary Login URL snapshot/desktop
URI exclusion and standalone empty guard. Pinned tldts 119 cases, no-random probe,
native monitor-2 standard/minimum/keyboard/context/Save/Lock and persistence passed.
Final 29 tests, fmt/clippy/build/docs/Windows diagnostic passed; 102 BDD headings.
See VERIFICATION.md. Full Desktop/history/prefs/forwarders/additional URIs remain.

1. generator.rs – add typed website catch-all; use the source hostname/full raw
   fallback and EmailCalculator concatenation (strip one leading @ on domain).
   Characterize current Utils.getHostname specs against pinned tldts 7.6.0 before
   finalizing extraction, retaining Unicode, subdomains, ports/userinfo, IP literals
   and source malformed fallback. No network in generation and no random draw.
2. gpui_preview.rs – source Random/Website name radios for Catch-all; pass current
   Login draft URL snapshot, exclude desktopapp:// and clear context on closing/
   Lock/account switch. Standalone/missing URL gives empty Website output/disabled
   Copy/Use; Random remains available. Keep existing target/permission/Save guards.
3. Disposable pinned-source differential cases plus owned monitor-2 dialog standard/
   minimum, mode changes/Copy/Use/Cancel/Lock, no writes before Save and persisted
   username match. Source/design/BDD notes; no permanent tests per CLAUDE.md.
4. Final fmt, existing tests, all-target/all-feature clippy, build/docs and Windows
   diagnostic, strict evidence and temporary text cleanup.
Risk: URL credentials/path leaking into generated email, silently changing source raw
fallback, stale context from another item/account, or confusing string generation
with mailbox provisioning. Additional-URI editing/history/prefs/forwarders remain.

# Login draft Generator dialog

Implemented and verified: scoped Login Generator modal, Use/Cancel/Escape/Lock,
current field/clone permissions and draft identity, masked target-only patch and
separate Save. Native monitor-2 Edit persistence/Copy reopened, minimum invalid/empty
guards, final New/Clone/Lock and unchanged-before-Save passed. 29 tests, fmt/clippy/
build/docs/Windows diagnostic passed; 101 BDD headings. See VERIFICATION.md for exact
runtime scope and remaining full Desktop/history/policy/website-context work.

1. gpui_preview.rs – add Generate username/password entry points only for editable
   Login drafts; open source-style modal reusing current Generator controls, scoped
   Username or Password/Passphrase choices and dynamic Use this value/Cancel footer.
   Keep the editor and its other fields, check current permissions/draft identity
   again before applying, mask generated password and focus the destination field.
2. Integrate modal notify/focus/Escape/Lock/account switch and zeroizing output;
   preserve generator session settings. Cancel/empty/invalid must not patch the draft
   or write data; Apply updates only its target input, ordinary Save persists it.
   History, durable settings, website-context and forwarders remain separate work.
3. Native owned fixture on monitor 2: Cancel/Apply username and password/passphrase,
   invalid guard, minimum window, Lock/reopen and explicit Save/reopen. Inspect
   encrypted persisted values with a disposable probe without logging private data;
   compare unchanged bytes before Save. Update source/BDD/design/limits.
4. Final fmt, existing tests, clippy all targets/features, build/docs and Windows
   diagnostic; strict disposable evidence checks, no permanent tests or live account.
Risk: stale draft/permission, overwritten unrelated fields, cancellation saving data,
modal focus/reentrancy or generated secrets surviving Lock. No storage migration.

# Native Username Generator

Implemented and native-verified: Random word/Plus addressed email/random Catch-all,
Type select, word flags, Copy/empty guard and Lock/reset. Differential source parser
23 cases, catch-all seven cases and 100 word properties passed. Monitor-2 standard/
minimum, keyboard Type confirmation, clipboard and byte-identical vault passed.
Final gates/results are recorded in VERIFICATION.md. Full Desktop goal remains open.

1. generator.rs / Cargo.toml – add typed Random word, Plus addressed email and
   random Catch-all requests. Reuse EFF and OS RNG; source four-digit username
   suffix, eight-character ASCII email suffix, existing-plus extension and malformed
   email passthrough. Reuse installed regex crate for the source parser, including
   its unanchored matching; preserve leading-@ catch-all quirk. No vault writes.
2. gpui_preview.rs – third Username category and labeled Type select, source word
   checkboxes/email/domain inputs; regenerate/Copy/empty guard, shared clipboard
   ownership and session reset. Do not truncate email/domain on Blur. Forwarders,
   website-context mode, history/account defaults/persistence/editor integration
   remain separate goal work; no live alias-service calls in this slice.
3. Disposable source-regex differential/property checks, native monitor-2 standard
   and minimum window, Copy/Lock/reset and unchanged vault; BDD/source/design docs.
4. Final verification: fmt, existing tests, clippy all targets/features, build/doc,
   primary Windows diagnostic and strict evidence. No permanent tests.
Risk: stale copied values, cross-account settings, treating local generation as
mailbox/alias provisioning, or silently changing source edge behavior. No migration.

# Native password / passphrase Generator

Implemented and verified: GPUI password/passphrase options, source defaults/classes/
minimums/numeric bounds, EFF list, live regeneration/Copy and session clearing. A
270-password/12-passphrase deterministic probe and native monitor-2 standard/minimum
flows passed, including clipboard properties, invalid edit, numeric commit, class
fallback and Lock/unlock defaults. Final 29 tests, fmt/clippy/build/docs and Windows
diagnostic passed; BDD 99 headings. See VERIFICATION.md for limits. Username/history,
durable account settings, policy/editor integration and full Desktop remain goal work.
1. generator.rs / EFF asset / lib.rs – typed validated options, source ASCII sets,
   required-class minimums/length expansion, unbiased OS-random draws/shuffle; EFF
   7776-word passphrases, 3–20 words, empty/single separator, capitalization/one digit.
   Bundle official EFF list with attribution; strict disposable source-list comparison.
2. gpui_preview.rs – Password/Passphrase controls, source defaults and bounds,
   auto-regeneration on valid settings, invalid-output/Copy guard, wrapping/scrolling
   result; existing owned clipboard cleanup and zeroizing generated value. Reset
   settings/output on Lock/account switch, no vault-item creation or disk secret history.
3. Disposable deterministic boundary/property checks + native monitor-2 standard/
   minimum, option changes, invalid input, clipboard match/Lock and unchanged vault;
   BDD/source/design/limits. Username/history/settings persistence/org policy remain
   full goal work; no speculative placeholder UI for these missing flows.
4. Final fmt, existing tests, clippy all targets/features, build/doc and primary
   Windows diagnostic; strict evidence check, remove disposable code, no permanent tests.
Risk: no biased sampling, fallback entropy, empty alphabet, stale copied output or
cross-account generated secrets. Avoid logging/printing generated private values.

# Personal selected items: Add to folder

Implemented and verified: source bulkMoveToFolder reprompt → folder selector → Save,
using shared selection/modal and FolderChoice IDs, including archived/read-only
personal items. Local/rollback/500 cap, protected loopback/cache/duplicate folder IDs,
HTTP/incomplete sync errors and native monitor-2 standard/minimum/No folder/Cancel/
fresh reopening passed. Final 29 tests, fmt/clippy/build/docs and Windows diagnostic
passed; 98 BDD headings. See VERIFICATION.md; full Desktop goal remains incomplete.
1. server.rs / desktop.rs – max-500 unique known personal/full/non-Trash targets,
   fresh proof and explicit Existing/Unfiled destination; reject Keep/stale IDs.
   One PUT /ciphers/move {ids,folderId}, sync/cache/all-target check; local one atomic
   commit/rollback. Preserve private/raw/archived state and unselected membership.
2. gpui_preview.rs – Add to folder footer; optional fresh proof before searchable
   existing folder selector (duplicate ID labels)/No folder/Save. Freeze IDs; use
   current focus/Cancel/Lock/busy/error handling; no per-item save loop.
3. Disposable local/loopback/cache/preflight/rollback/cap and owned native monitor-2
   hidden selection, selector/No folder, cancel/minimum/protected/Lock checks; BDD/docs.
4. Final fmt, existing tests, clippy all targets/features, build/docs and primary
   Windows diagnostic; disposable strict evidence check, no permanent tests.
Risk: duplicate folder names must never select a different ID, stale destinations
must fail before IO, and incomplete sync must not report success. Organization
membership/collections and other remaining Desktop parity stay in the full goal.

# Personal item batch Trash / Restore / Delete

Implemented and verified: source personal selected Trash/Restore/Delete, shared
typed modal, fresh proof and named confirmation/direct Restore. Local rollback,
500/501, SSH lifecycle, loopback/cache/failure/incomplete sync and native monitor-2
standard/minimum flows passed. Fixed/reproduced post-proof Enter/Escape focus;
native reopen confirmed only the selected item was permanently removed. Final 29
tests, fmt/clippy/build/docs and Windows diagnostic passed; BDD 97 headings. Full
Desktop parity remains incomplete; see VERIFICATION.md for limits.
1. server.rs / desktop.rs – typed lifecycle operation; unique max-500 personal/full
   target/state/permission preflight, fresh password without drawer grants, one bulk
   request and sync verification or one transactional local commit. Keep single-item
   and whole-Trash APIs/scopes unchanged; archive flags/private fields must survive.
2. gpui_preview.rs – extend the existing batch modal to typed actions: fresh reprompt
   before Trash/permanent-delete confirmation, Restore direct after optional reprompt.
   Freeze selected IDs including search-hidden rows; clear only on success, retain
   selection/error on failure, zeroize/drop secrets on Cancel/Lock; refresh SSH agent.
3. Disposable core/loopback/cache/rollback checks and owned native monitor-2 selection,
   hidden scope, Cancel, trash→restore and selected permanent delete. BDD/source/docs.
4. Final fmt, 29 existing tests, clippy all targets/features, build/doc and Windows
   diagnostic; strict evidence check. No permanent tests, migrations, new dependencies.
Risk: permanent delete must target only confirmed selected trashed IDs, never the
whole Trash; no per-item writes/replay or success on incomplete sync. Other bulk
folder/org commands and remaining full Desktop parity stay in the goal.

# Virtualized vault rows

Implemented: installed GPUI virtual viewport with source 56px rows, full-model
filtering/selection/actions and retained route-reset scroll. Owned 501-row native
range instrumentation, last item, cap/filter/drawer/dirty/minimum/Cancel and Lock
checks passed; final existing tests (29), fmt/clippy/build/docs, native alignment
smoke and Windows diagnostic passed. Strict evidence checks passed with identical
encrypted fixture bytes and 96 BDD headings. Disposable instrumentation/scripts
removed; see VERIFICATION.md for limits. Full Desktop goal remains incomplete.
1. Record a native baseline on the owned 501-row fixture. Separate message handling
   timings and screenshot observations from actual painted-row counts; do not infer
   general latency from SendKeys alone.
2. src/gpui_preview.rs – extract the existing row renderer, switch eager children to
   installed GPUI uniform_list with a retained scroll handle and filtered row-index
   mapping. Fixed 56px rows and clipped/tooltip cells keep measurement deterministic.
   Full filtered counts/header selection/batch IDs must remain independent of the
   viewport. Reset route scroll, preserve guards and empty/no-result states.
3. Disposable native render-range instrumentation (no names/secrets), scroll to last
   item, selection across viewport/filter, drawer/dirty/Lock and batch regression.
   Compare owned fixture bytes and baseline handling timings; remove instrumentation.
4. Update BDD/docs and final fmt, existing tests, clippy all targets/features,
   build/docs and Windows named-pipe diagnostic. No permanent tests/schema/API changes.
Risk: filtered indices must map to current IDs, empty lists must not be measured,
last rows/footer must remain reachable and row reuse must not retain a stale click.
Full source roving/range/a11y, locale ordering and other bulk commands remain goal work.

# Vault row selection and batch Archive/Unarchive

Implemented and verified: item ID selection/500 cap, source archive verification→
confirmation and direct unarchive flow, fresh preflight and atomic/bulk persistence.
Core/loopback/cache/rollback/expired-premium/SSH exclusion and native monitor-2
standard/minimum/501-row fixtures passed. Final 29 tests, fmt/clippy/build/docs and
Windows diagnostic passed; BDD has 95 headings. See VERIFICATION.md for large-input
and other parity limits. Full Desktop goal remains active and incomplete.

Completed scope:
1. src/server.rs / src/desktop.rs – batch availability and fresh password preflight
   over unique IDs; reuse every single-item archive gate, clear temporary grants on
   all exits, send one PUT {ids}, sync/cache and verify all states. Local uses one
   transactional save; keep existing single APIs and agent/passkey exclusions.
2. src/gpui_preview.rs – item row/visible-header selection separate from drawer and
   folder selection. Keep search-hidden rows, prune missing IDs, clear on scope/Lock
   and success. Footer actions reflect the whole selection. Archive uses reprompt
   then named/count confirmation; Unarchive uses reprompt only. Snapshot IDs stay
   frozen; secrets are zeroized on Cancel/Lock and rechecked at actual write.
3. Disposable local/rollback and server preflight/HTTP/cache checks, native selection,
   filtered scope, confirmation/Cancel, Archive/Unarchive and Lock; update BDD/docs.
Final gates: fmt, 29 existing tests, clippy all targets/features, build/docs and
primary Windows diagnostic; native monitor-2 standard/minimum checks.
Risk: no per-item partial writes, no drawer grant reused for a protected batch,
unknown policies/stale IDs/Trash/mixed lifecycle fail before IO. Remote uncertainty
requires sync; never automatically replay. No permanent tests/schema changes.
Bulk move/trash/restore/delete, org actions and complete table a11y remain goal work.

# Responsive child-folder cards

Implemented and verified: measured 1–3 columns/three-row cutoff, same-grid overflow,
focus/resize/section collapse/page scrolling and new draft Cancel/Discard regression.
Original computed-body comparison passed 1,668 cases. Native monitor-2 standard/
minimum/drawer checks retained identical vault bytes. Final 29 tests, fmt/clippy/
build/docs and Windows diagnostic passed; BDD has 93 headings. See VERIFICATION.md.
Full Desktop parity remains active and incomplete.

Completed scope:
1. src/folders.rs – pure source column rule: 240px floor, 12px gap, maximum three;
   zero/unmeasured width defaults to three. No folder data/model changes.
2. src/gpui_preview.rs – measure actual grid width, equal tracks, white bordered
   cards/icon/name/subtitle/trailing item count/chevron; append overflow in the same
   grid, preserve expansion across resize and reset when ordered child IDs change.
   Expansion focuses/scrolls to the first newly revealed card; collapsing restores
   trigger focus. Keep existing route/dirty guards. Replace fixed 210px scrolling
   region with page scrolling and a usable minimum table height.
   src/design.rs supplies folder/right-chevron SVG assets to installed Icon controls.
   Native regression found stale draft IDs after new-item Cancel/Discard; reconcile
   selection and clear obsolete draft errors while retaining existing item selection.
3. Disposable source formula comparison and native monitor-2 checks at standard,
   minimum and wide sizes, drawer-induced width, Show all/less, focus, collapse,
   child navigation and draft guard. Verify identical vault bytes. Update BDD/docs.
Final gate: fmt, 29 existing tests, clippy all targets/features, build/docs, primary
Windows diagnostic. No permanent tests, storage/HTTP/account changes.
Risk: width must come from grid bounds, not window or card count; avoid render-loop
notifications and stale measurement after navigation. Hidden cards must leave Tab
order, while a removed focused card returns focus to a visible trigger.
Shared/org sources and platform a11y mappings remain pending goal work.

# Folder management selection and parent search

Implemented and verified: source root selection/filter semantics, frozen confirmation,
single/bulk endpoints, atomic local save and parent search. Core/loopback/cache,
local rollback, monitor-2 native standard/minimum-size and Tab/Space checks passed.
Final 29 tests, fmt/clippy/build/docs and Windows diagnostic passed. BDD has 92
headings. See VERIFICATION.md; full Desktop parity remains active and incomplete.

Completed scope:
1. src/gpui_preview.rs – parent Vec delegate → installed SearchableVec; root row
   selection, visible select/clear, selected-count footer, named single/plural delete
   confirmation. Keep hidden selections through search, reconcile by root ID after
   snapshots and clear on leaving management/Lock. No descendant auto-selection.
2. src/desktop.rs / src/server.rs – retain single API through a shared batch path;
   validate all ID/name pairs and duplicates before any mutation. Local unfiles exact
   memberships in one transactional commit. Remote uses bodyless single DELETE or
   DELETE /folders {ids} for multiple, then sync/cache and verify every ID absent.
3. Disposable core/loopback/native checks of selection/search, Cancel, bulk delete,
   retained nested folders/lifecycles, stale rejection and local rollback. Update BDD.
Final gate: fmt, existing tests, clippy all targets/features, build/docs, primary
Windows diagnostic and native monitor-2 run. No permanent tests/schema changes.
Risk: confirmation freezes IDs/names across filtering; stale snapshot fails before
write. Ambiguous remote outcome requires sync; never replay individual DELETEs.
Skipped: item bulk actions, card overflow and full tree a11y remain later goal work.

# Item editor folder identity

Implemented and verified: exact folder ID/null selection, route defaults and
edit/clone membership, duplicate-ID dirty guard and searchable native control.
Core/loopback/cache and native monitor-2 checks passed; final 29 existing tests,
fmt/clippy/build/docs and Windows diagnostic passed. BDD now has 91 headings.
See VERIFICATION.md. Full Desktop parity remains active and incomplete.

Completed scope:
1. src/folders.rs – expose exact membership and a typed folder assignment.
2. src/server.rs / src/desktop.rs – validate selected IDs against the open account,
   persist explicit ID/null, retain legacy name callers and untouched orphan IDs.
3. src/gpui_preview.rs – searchable labeled folder selector, duplicate-name ID
   labels, route default only for new items, exact edit/clone default and ID dirty guard.
4. Disposable checks of duplicate IDs, unfiled/orphan/clone/permissions and local
   native selection/persistence; update BDD/docs. No schema migration or permanent tests.
Final verification: fmt, existing tests, clippy all targets/features, build, docs,
Windows named-pipe diagnostic and owned native monitor-2 smoke.
Risk: never resolve a selected server folder through an ambiguous name; reject stale
choices before a request and keep the draft on errors. Legacy egui/name APIs remain
for compatibility. Organization assignment and bulk item moves remain out of scope.

# Nested folder filter chip

Implemented and verified: nested expand/collapse, subtree toggle, partial state,
option search and context counts. Original controller/count comparisons passed 720
cases/756 visible rows plus 720 management-count regressions. Native mouse/Tab-Space,
Clear/search/Archive/Trash/exact-route/Lock checks passed with identical vault bytes.
Final 29 tests, fmt/clippy/build/docs and Windows diagnostic passed; BDD now has 90
headings. See VERIFICATION.md. Full Desktop parity remains active and incomplete.

1. src/folders.rs – expose iterative visible chip rows from the existing tree:
   No folder first, collapsed defaults, own node labels, search matches plus ancestors,
   subtree counts from caller-filtered items and Off/On/Mixed selection. Parent toggle
   adds/removes its entire subtree, preserving unrelated selections and source order.
2. src/gpui_preview.rs – replace flat checkbox list with expandable nested rows,
   tri-state indicator, own option-search and counts. Keep selection separate from
   expansion, retain menu on Clear, reset option state on route/Lock. Other table
   filters apply to counts while folder selections themselves are ignored.
3. Disposable source toggle/state/search/count comparisons and native nested select,
   expand/collapse, partial selection, Clear/search/Archive/Trash and Lock checks.
4. Update BDD/docs and run final fmt, existing tests, clippy/build/docs and Windows
   pipe diagnostic. No schema/HTTP changes or permanent tests.
Risk: a parent click now selects descendant IDs as the source does; direct membership
predicate remains exact OR and scoped routes stay exact. Do not silently broaden
stale selected IDs. No real server data or credential integrations change.
Full source roving Arrow/Home/End tree keyboard semantics, virtualization and platform
accessibility mappings remain separate from native button focus/keyboard activation.

# Folder tree, totals and drill-in

Implemented and verified: source path rules, rolled-up active counts, own-item folder
routes, child cards, breadcrumbs and lifecycle routing. Original function comparisons
matched 96 root/count cases, 264 trails and 256 card sets; 10,000-segment native path
passed without recursion. Native navigation/draft guards, local rename/delete,
orphan/Lock and minimum-window checks passed. Final 29 tests, fmt/clippy/build/docs
and Windows diagnostic passed. See VERIFICATION.md; full Desktop parity remains active.

1. src/folders.rs – replace flat management rows with source path-tree insertion:
   missing parents collapse into joined node names; duplicate names stay distinct
   IDs and children attach to the first matching sibling. Build iteratively to avoid
   call-stack exhaustion. Derive top-level rows, subtree active counts and breadcrumbs.
2. src/gpui_preview.rs – My folders root rows show direct child count/subtree totals;
   folder links open an exact folder route with breadcrumbs, immediate child cards,
   own item table and Edit/Delete/Add-folder controls. Source direct table filtering
   stays exact, not subtree filtering. Keep chip selection independent.
3. Reset route/search on navigation and Lock; follow local name-ID rename, return
   to My folders after deleting the folder in view; missing routes show unavailable
   rather than broadening to All. Prefill new child-folder parent from current route.
4. Disposable original tree/row/trail/card comparisons and native root/drill/crumb/
   rename/delete/Lock checks; update docs/BDD. No storage or HTTP changes.
Final gate: fmt, existing tests, clippy/build/docs, captured Windows pipe diagnostic
and strict evidence assertions. Collapsible chip tree, responsive card overflow,
locale collator parity, bulk folders and organization scopes remain pending.
Risk: aggregate counts exclude Archive/Trash but item scope must remain exact; no
new credential access or vault writes from navigation. Preserve dirty/busy guards.

# Folder management

Implemented and verified: personal create/rename/delete, native My folders page and
encrypted local empty-folder catalog. Local/core/loopback requests/cache and ten
original name-parser comparisons passed. Native create/nesting/rename/delete,
failure rollback, Cancel/Escape/Lock and process reopen passed; six items retained.
Found/fixed a modal render reentrant-borrow panic and reran native flows. Final
29 existing tests, fmt/clippy/build/docs and captured Windows pipe diagnostic passed.
See VERIFICATION.md. Tree/rollup/drill-in, bulk folders and org scopes remain pending.
1. src/vault.rs/callers – additive default empty-folder catalog; retain older item
   folder names and current local name identities. Agent exports omit the catalog.
2. src/folders.rs – source parse/compose rules, trimmed leaf-name validation and
   parent choices excluding the edited path/descendants; keep missing parent paths.
3. src/server.rs – encrypted name-only POST/PUT /folders, DELETE /folders/{id};
   recheck existing identity/name, sync/cache and verify expected state. Delete
   unfiles items; never delete ciphers or rename descendants implicitly.
4. src/desktop.rs – local catalog plus item-name union, unique local names, atomic
   one-save rename/unfile with rollback; delegate server operations by exact ID.
5. src/gpui_preview.rs – My folders page/search/count/row actions, Add/Edit name and
   parent dialog, named Delete confirmation, inline failures, busy/draft/Lock guards.
6. Disposable source/core/loopback/cache/native probes, docs/BDD and final checks.
Final gate: fmt, existing tests, clippy, build/docs and Windows diagnostic. No new
permanent tests. Bulk folder deletion, org scopes and nested tree remain separate.
Risk: preserve items/keys/unknown ciphertext; ambiguous remote outcomes require sync;
local failure must retain prior bytes and catalog. Older writers can drop the new
catalog (empty folders only); current-version readers accept older files unchanged.

# My folders filter

Implemented: source multi-select folder predicate and native chip. 54 original
predicate comparisons, local/server cache probes and native local/duplicate-ID/empty
folder checks passed. Runtime popover focus exposed another Ctrl+L gap; fixed with
focus restoration and an exact window-scoped pre-dispatch Lock interceptor. Details
and remaining scope are in VERIFICATION.md. No folder CRUD/tree or org scope yet.
1. src/desktop.rs – expose an immutable folder snapshot: local names as identity,
   server raw folder IDs as identity; retain empty folders and duplicate labels.
2. src/server.rs – construct the snapshot from authenticated folders/raw metadata;
   missing folder references must not become No folder. No storage migration.
3. src/gpui_preview.rs – native My folders menu with OR selection, No folder first,
   clear, search/category intersection and selection reconciliation. Preserve dirty
   draft/busy guards, retain stale selected IDs until explicit clear, reset on Lock.
   Restore Search focus after menu close; intercept the exact Lock chord in this
   window before dispatch, including an open popover; stop duplicate dispatch.
4. Disposable source differential and native UI probes; update BDD and limitations.
Final verification: fmt, existing all-feature tests, clippy, build/doc and disposable
strict Bun evidence checks. No permanent tests, folder CRUD or organization scopes.
Risk: duplicate labels must not leak rows between IDs; folder filtering must never
change encrypted data, credential permissions, agent visibility or Empty trash scope.

# Archive lifecycle, filtering and credential exclusion

Implemented and verified: native named Archive/Cancel, Unarchive, Clone draft,
local rollback/reopen, archived Trash restore, cached expired-account UI and form
save semantics. 96 outputs matched the original filter predicate with controlled
metadata adapters. Protocol/cache/permissions and SSH/passkey archive guards passed.
Found/fixed unresolved Ctrl+L without focus and verified no-focus/input/dialog Lock.
Final 29 tests, fmt/clippy/build/docs and named-pipe self-check passed. See VERIFICATION.md.

1. Item::archived: additive serde-default flag; map authenticated server archive
   metadata on sync and old-cache unlock. All/favorites/types exclude it; Archive
   excludes Trash, Trash retains either archived state. Reference renderer matches.
2. Server archive/unarchive: source PUT /ciphers/archive or /ciphers/unarchive {ids};
   item access/personal supported-state checks, premium only for archive, independent
   of edit/viewPassword. Keep unknown raw fields and sync/cache before success.
   Metadata save retains archive for premium; expired premium uses archivedDate=null
   on normal save, matching Unarchive and save. Archived personal Clone starts active.
3. Desktop local state uses one encrypted save/rollback. GPUI Archive sidebar,
   badge/actions, named Archive confirmation with Cancel/Lock invalidation; Unarchive
   direct. Update empty states, save label and worker status/reconciliation.
4. Exclude archived SSH in shared export, list/sign and pending-signature checks;
   deny archived passkey assertion. Keep inspection/copy available under current gates.
5. Disposable source filters/cache/permissions/request/rollback/clone/agent probes,
   actual native archive/cancel/reopen/unarchive/trash behavior, docs and BDD.
6. Runtime discovered Ctrl+L was unresolved without a focused node (action=false,
   contexts=0, focused=false). Add only a window-scoped unresolved/no-focus fallback;
   retain focused input/dialog dispatch. Native before/after and data invariance.

No organization/premium-from-organization/lease support, archive bulk selection or
OS provider integration. No permanent tests or envelope/dependency migration.
Final gate: disposable assertions, fmt, all-features tests, clippy, build, docs and
primary --self-test --self-test-pipe; full Desktop parity remains active.

# Confirmed Empty trash with scoped batch verification

Implemented and verified: exact-snapshot batch, fresh multi-item reprompt proof,
single-save local rollback and one bulk server request with sync/cache reconciliation.
Native search-hidden targets, Cancel/Escape/Lock, failed save, successful local batch,
wrong password, denied item and existing single-item confirmation were exercised on
monitor 2. Existing 29 tests, fmt/clippy/build/docs and pipe diagnostic passed.
Full Desktop parity remains active; scope and evidence are in VERIFICATION.md.

1. server.rs: reuse per-item preflight and lifecycle flags; validate every unique ID
   before one DELETE /ciphers {ids}. Reprompt items share one fresh password check,
   with only transient per-item grants, cleared on success or error. Sync/cache and
   check all confirmed IDs disappeared before reporting success.
2. desktop.rs: snapshot all personal Trash IDs independent of search; reject stale,
   duplicate/empty/active/denied targets before IO. Local deletion is one atomic
   encrypted save with existing rollback, not a series of partial item deletions.
3. GPUI: reuse deletion confirmation with typed item/batch target; Empty trash names
   count and whole-Trash scope, optionally masked master password. Recheck snapshot,
   Cancel/Escape/Lock clear confirmation, clear clipboard before worker, explain errors.
4. Disposable batch/reprompt/rollback/HTTP probes, actual native filtered-view
   confirmation, Cancel/Lock/failure/success and reopened data; docs + BDD.

No purge endpoint, organization/admin deletion, archive or automatic expiry. Existing
single-item delete stays available. No schema/dependency change or permanent tests.
Final gate: disposable assertions; cargo fmt --all -- --check; cargo test --all-features;
cargo clippy --all-targets --all-features -- -D warnings; cargo build;
cargo doc --no-deps --all-features; primary --self-test --self-test-pipe.

# Trash lifecycle permissions and confirmed permanent deletion

Port the personal-item Delete/Restore permissions and irreversible Trash item action
from CipherAuthorizationService, VaultItemDialog and ApiService.deleteCipher.
Implemented and verified with disposable permission/HTTP/cache/local rollback probes,
native Cancel/Escape/Lock/failed-save/confirmed-delete checks and encrypted reopen.
Empty Trash and search no-results were checked in the rebuilt native UI. Existing
legacy read-only error compatibility was restored without changing its test.
Final 29 tests, fmt, clippy, build, docs and named-pipe self-check passed.

1. server.rs: current edit gate → distinct typed lifecycle permission checks;
   explicit delete/restore flags override legacy edit fallback. Reject unsupported
   partial/organization/verification states. Prepare a validated trashed-item DELETE
   path before IO, then use the existing request/sync/cache pipeline.
2. desktop.rs: expose lifecycle availability to native callers; reject deletion of
   active/missing/locked items and persist local removal atomically with rollback.
3. GPUI: Trash drawer gets Delete permanently and a native warning/Cancel dialog;
   recheck target/access on confirmation and in the worker. Lock cancels dialog;
   confirmation clears owned clipboard, disables agent approvals and uses the normal
   worker lifecycle. Do not report deletion success before persistence/sync succeeds.
4. Disposable local rollback/reopen and server request/permission probes, native
   cancel/Escape/Lock/confirmed-delete checks on owned fixtures; docs and BDD.

Bulk Empty trash, archive, organization policy and live server mutation remain in
the full parity backlog. No vault schema/dependency change or permanent tests.
Final verification: disposable assertions + fmt/tests/clippy/build/docs/self-check.

# Login authenticator field and verification-code drawer

Implemented the Login TOTP form/read flow using the original login-details and
login-credentials sections, TotpCountdown formatting and SDK algorithm behavior.
41 disposable code vectors, encrypted/cache/permission probes and native local/server
code, seed edit, period rollover and clipboard cleanup passed. Existing 29 tests,
fmt, clippy, build, docs and named-pipe self-check passed. See VERIFICATION.md.

1. vault::Item: optional zeroizing seed with serde default; old files remain readable.
   server sync/save/clone and redaction: decrypt/encrypt login.totp, retain unknown
   legacy cache values during metadata edits and preserve hidden ciphertext.
2. totp.rs: caller-supplied time, Base32/otpauth/Steam and existing ring HMAC;
   DesktopVault authorizes current item, reprompt and personal premium entitlement.
3. GPUI: masked authenticator edit field; grouped current code, countdown and Copy
   that recomputes at click time. Existing Lock/clipboard/session cleanup applies.
4. Disposable source/RFC vectors, encrypted reopen, cache/permission/clone probes;
   real native form/save/relaunch/countdown/copy/Lock; docs and BDD.

No QR capture, organization entitlement, online account mutation or permanent tests.
Invalid seeds remain storable like source; display gives a sanitized error. Existing
seed/ciphertext must survive unrelated edits; failures must not expose it.
Final gate: fmt + existing tests + clippy + build + docs + native/self-check evidence.

# Remember active account and resolve startup/Sign out routes

Implemented: identity-only preferences, nonfatal persistence notices and locked
startup/next-account resolution. Native relaunch remembered Beta rather than the
first catalog account; Sign out selected Alpha, then local after the last server
account was removed. Missing-target fallback and local relaunch passed. Parser
probing found Serde's unit-variant unknown-field gap; empty struct Local now rejects
unknown fields without changing valid JSON. Final gates/limits are in VERIFICATION.md.

1. account_state.rs: bounded, versioned metadata-only preference with atomic pending
   write; validate identity and preserve corrupt/unsupported files on write failure.
   Resolve a valid saved/local route, or the next known account when a target is gone.
2. DesktopVault: remember actual successfully opened identity; Sign out chooses a
   remaining account/local route. Preference errors are notices, not auth failures.
3. GPUI: restore a locked route from background discovery once; never override user
   typing/explicit choices, never auto-authenticate. Sign out resolves the next route
   after the latest catalog scan. Display preference notices without losing vault use.
4. Disposable strict metadata/atomic-failure/backend probes and native relaunch,
   failed unlock, local/server switching and Sign out tests; update docs/BDD.

No credential/token persistence outside encrypted caches, auto-login, simultaneous
unlocked sessions or permanent tests. Full parity goal remains active.
Final verification: fmt/tests/clippy/build/docs/diagnostic plus disposable assertions.

# Saved personal accounts and safe native switching

Implemented: typed bounded metadata discovery, background picker/refresh, saved
local-unlock mode, active sidebar identity and guarded Switch accounts. Native
US/EU/self-hosted unlock, same-email wrong-password rejection, clipboard cleanup,
dirty draft guard and single-account Sign out/catalog refresh were verified with
disposable caches. Final checks and source parity limits are in VERIFICATION.md.

1. server_cache.rs/server.rs: no discovery API → typed email/server catalog from
   bounded cache metadata, canonical filename/endpoint/version validation, visible
   errors per bad entry and deterministic order. Never decrypt payloads to list.
2. GPUI: background discovery with refresh coalescing; saved-account choices prefill
   readonly identity/environment and route the primary action to local cache unlock.
   Explicit online sign-in remains separate. Switch accounts uses existing dirty
   guard and Lock cleanup before showing the picker; active caches remain intact.
3. Verify US/EU/self-hosted isolation, invalid/missing/mismatched entries, catalog
   refresh, two actual cached account unlocks/switch/Sign out and secret/SSH cleanup
   with disposable fixtures. Update docs/BDD; no automatic online login fallback.

No cache format/storage migration, active-account preference, simultaneous decrypted
sessions or permanent tests. Full source multi-account/policy parity remains active.
Final gate: strict disposable assertions/native captures plus fmt/tests/clippy/build/docs.

# SSH key form/read parity and portable generated keys

Implemented: standard generated private keys and GPUI type-specific SSH fields,
new-draft generation, validated import, private reveal and per-field Copy. Native
generated/imported save/read/Lock and actual ssh-keygen interoperability are recorded
in VERIFICATION.md; remaining source/algorithm/policy/platform gaps stay active.

1. agent.rs: generated internal seed string → standard unencrypted Ed25519
   OpenSSH private key; keep legacy seed loading. Share parse-once public metadata.
2. desktop.rs: existing authorized public-key accessor → metadata accessor plus
   compatible public-key wrapper, with fingerprint and existing permission gates.
3. GPUI: new SSH draft auto-generates like source; readonly masked private key,
   reveal, validated clipboard import, public key/fingerprint and per-field Copy.
   Remove empty Login controls, retain legacy metadata. Preserve dirty/Lock/SSH gates.
4. Verify source mappings, generated/imported keys with actual ssh-keygen, native
   create/import/reveal/copy/cancel/Lock and existing signing checks. Update BDD/docs.
   Final gate: fmt/tests/clippy/build/docs plus disposable strict Bun/Rust assertions.

No storage migration/new dependencies or permanent tests. Existing legacy seeds
stay unchanged; encrypted/RSA/ECDSA imports and full source/platform parity remain
separate gaps. No real SSH/network/account mutation. Full goal remains active.

# Clone personal vault items

Implemented and native-verified: prefilled clone drawer, independent Save, guarded
Cancel and Lock without persistence. Five local types and five pure server payload
types passed disposable assertions, including fresh key and full-field rekey.
Original source clone-mode block was executed for login/non-login exclusions.
Final gates and remaining runtime/account/policy limits are in VERIFICATION.md.

1. desktop.rs: authorized source → independent new-ID draft, excluding provider
   credentials; save rechecks source access/type/trash and never overwrites it.
2. server.rs: factor existing body encoding without changing normal save behavior;
   clone full raw personal cipher with fresh wrapped key, reencrypt encrypted fields,
   exclude attachments/FIDO2 and server identity/revision metadata, preserve opaque
   fields/custom fields/extra URIs. Reject unsupported encryption before HTTP.
3. GPUI: Clone opens a normal editable draft with source provenance and source
   reprompt checks; Save uses clone operation; Cancel/Lock keep existing guards.
4. Source/differential disposable probes and native clone/save/cancel/Lock checks,
   then docs/BDD and final fmt/tests/clippy/build/docs. No real server mutation.

Organization policies, archived items and OS passkey-provider flows remain separate
source gaps; personal source scope matches the currently supported account backend.
No permanent test files; full goal remains active. Final verification is the Cargo
gate plus strict Bun/Rust disposable assertions and native capture checks.

# Secure note form and read-view parity

Implemented and native-verified: type-specific note fields, fixed multiline area,
exact multiline Copy, selection changes, Lock cleanup and discard without writes.
Disposable encrypted round trip preserved legacy note fields. Final Cargo gates
are recorded in VERIFICATION.md; full source/route/visual parity remains active.

1. GPUI/egui editors: generic login fields on every note → Name, Notes and Folder;
   retain nonempty legacy username/secret/URI controls explicitly, without migration.
2. GPUI/egui readers: empty login credential placeholders on notes → omit them;
   preserve access/reprompt gates and label nonempty legacy values honestly.
3. GPUI notes: readonly text without Copy → Copy notes using the current selection,
   authorization and clipboard ownership rules, matching source additional-options.
4. docs/BDD/PORTING: source-map note sections, distinguish legacy compatibility
   from source parity. Verify actual create/edit/copy/Lock and multiline round trip
   in a disposable native profile, plus existing tests and final Cargo gates.

No storage changes, account mutations, new dependencies or permanent test files.
Final verification: fmt, all-feature tests/clippy/build/docs, native UI and strict
Bun assertions over the disposable runtime artifacts. Full goal remains active.

# GPUI default launch and compatible diagnostics

Implemented: native default and compatible aliases, one OS-argument boundary,
typed diagnostics and retained in-process reference previews. Actual default
startup/create/save/Lock/unlock and alias reopen passed on DISPLAY2. Runtime CLI
checks and parser matrix passed; final Cargo gates are recorded in VERIFICATION.md.
The remaining full Bitwarden design/route/BDD objective is still active.

1. Enable the existing GPUI feature by default. Normal harbor-vault and the old
   harbor-vault-gpui alias share the native entry; retain harbor-vault-egui explicitly.
2. Move egui code to egui_reference.rs. Preserve --demo/--screenshot reference
   previews in-process, so compatibility needs no separate installed executable.
3. Parse OS arguments once before vault IO. Retain typed self-test/pipe diagnostics;
   reject unknown, incomplete or conflicting arguments and add --help.
4. Update callers/README/source mappings/BDD. Preserve file locks, encrypted filenames,
   preview isolation and monitor 2. No storage migration or new dependencies.
5. Verify Cargo defaults, actual plain native startup/create/unlock/Lock, old aliases,
   self-test callers, preview/screenshot compatibility, invalid args and headless core.
   Use throwaway parser assertions; finish fmt/test/clippy/build/docs once finalized.

No persistent tests for this entry refactor; use the existing source-port suite and
a throwaway Bun/Rust CLI matrix. The complete objective remains active.

# Bitwarden read-view composition and auth-mode status

Implemented and verified: source composition/grouping, raw copy, empty fields and
auth-mode status clearing. 92 original-source differential cases and disposable
GPUI runtime passed; all 29 tests and final build/lint/self-check passed. Full
Bitwarden feature/route/runtime parity remains in the active plan below.

1. `structured.rs` and existing `tests/structured.rs`: port source fullName,
   addressFields (not the unused fullAddressForCopy), combined expiration and
   CreditCardNumberPipe spacing. Keep raw copy values distinct from display values.
   Table-drive the original pipe cases to follow the user's anti-sprawl harness.
2. GPUI and egui: replace individual read fields with source group order, omit empty
   sections, show brand heading, grouped number, Name and multiline Address. Preserve
   per-field reveal, raw copy, hidden/reprompt/read-only gates and all editor fields.
3. GPUI auth: reproduced stale server-lock message when selecting Local vault;
   clear mode-specific status only when the selection actually changes, after the
   existing worker guard. Do not change cache/login authorization or worker behavior.
4. Verify actual GPUI read/reveal/copy/Lock and mode switching on disposable data,
   including narrow layouts and multiline addresses. Verify both binary callers,
   original-source differential cases, existing tests and docs/BDD once finalized.

No storage migration, new dependencies, account mutation or editor data conversion.
Final gate: fmt, all-feature tests/clippy/build, docs, native self-check and strict
Bun assertions against original source and saved runtime artifacts.

Launch audit completed above: GPUI is now the normal launch path. Remaining work
continues from the source-mapped feature/route gaps; a default change does not
establish full visual, keyboard/accessibility or original-runtime parity.

# Structured Card and Identity fields

Implemented: typed records, source form fields, local persistence, server payload
preparation and permission gates. Final 26 tests and disposable GPUI runtime checks
passed; see VERIFICATION.md. Full source read-view composition remains next below.

1. `structured.rs`/`vault.rs`: typed, zeroizing Card/Identity details with optional
   serde-default Item field; old vaults/caches keep their legacy private string.
   No implicit conversion of ambiguous legacy text. Characterize source field
   mappings, card-brand detection and expiry-year normalization first.
2. `server.rs`: decrypt each structured field into typed details; redact them with
   existing permission gates; encrypt known fields on save while preserving raw
   unknown fields, per-item keys and hidden details. Extend protocol characterization.
3. GPUI and egui: expose Card/Identity creation, grouped labeled fields, native
   choices for brand/month/title, masked sensitive fields and copy/reveal. Retain
   dirty/error/cancel guards and display legacy values without destructive conversion.
4. Update source mappings/design inventory/BDD and current gaps. Verify disposable
   local save/lock/reopen and native forms/details, cached redaction and pure server
   request preparation. No real account mutation without nonprod credentials.
5. Final gate: fmt, all-feature test/clippy/build, docs, native self-check and Bun
   assertions on rendered-test artifacts/doc links. Keep the complete goal active.

No import/export, new folder/org policy or remote account changes in this slice.
The added field is backward-readable; encrypted envelope version stays unchanged.

Source read-view composition and stale auth-mode messaging were completed in the
subsequent section above. Full pixel/accessibility/original-runtime parity is not
certified by these source and disposable native checks.

# GPUI SSH agent and native approval

Implemented and verified on Windows: 19 core/integration tests, actual standard
OpenSSH list/sign/verify and native Approve/Decline/timeout/Lock/close. See
VERIFICATION.md for evidence and the remaining source-parity gaps.

1. `desktop.rs`: expose only valid active Ed25519 keys eligible for unprompted
   private-value use, plus a public-key export that never returns private data.
   Characterize local closed/open/trash filtering and cached permission isolation.
2. `gpui_preview.rs`: reuse agent::spawn/State and bounded approval channel; add
   Settings toggle/status/endpoint, Ed25519 generation and public-key copy. Use
   gpui-component's native dialog with Approve once/Decline and expiry checks.
3. Invalidate shared keys and queued approvals at worker start, Lock, disable and
   close; refresh only from the returned backend. Never reuse an item-view grant
   for agent signing. The core generation check remains authoritative after reply.
4. Verify on disposable local data with the actual standard Windows OpenSSH pipe:
   ssh-add listing, approve/decline signing, Lock race, disable and shutdown. Do not
   change the ssh-agent service or send any remote SSH request.
5. Update README/PORTING/docs/BDD and verification. Final checks: fmt, clippy,
   affected tests plus the existing suite, self-check and both binary builds.

No storage migration or new dependencies. Keep unsupported forwarding, key
algorithms, remembered approval, process attribution and SSH-triggered unlock open.
egui stays available while remaining UI/tool parity is still incomplete.

# Item reprompt and server permissions

1. Port the observable desktop password-reprompt behavior: correct master password
   grants one item's open drawer; wrong/cancelled/unknown reprompt does not. A grant
   is cleared by selection changes, sync, Lock and cached-session restore.
2. `server_cache.rs` / `server.rs`: verify a password against the in-memory cache
   key, expose typed item access and redacted display contents, and authorize every
   existing-item mutation before HTTP (including trash). Preserve ciphertext for
   password-hidden partial edits. No new on-disk fields or cached grants.
3. `desktop.rs`, GPUI and egui: use the same display/permission gates, masked reprompt
   form with worker KDF, explicit cancel, disabled reveal/copy for hidden passwords,
   editable metadata only when permitted, and no protected SSH keys in the agent.
4. Update docs/BDD/source mappings. Verify pure protocol preparation, cached grant
   isolation and native reprompt using disposable data; then fmt, clippy, existing
   tests, native self-check, doc and both builds once the changes are complete.

No server/account mutation during verification; live policy tests still require an
authorized nonprod account. SSO/no-master-password bypass is not enabled because
those authentication methods are not implemented yet.

# Encrypted server cache and explicit local unlock

1. `server_cache.rs`: characterize encrypted round-trip, wrong-password/tamper,
   environment/account isolation and interrupted-write behavior; add a versioned
   authenticated envelope derived from the actual account KDF with a separate key
   purpose. Bound reads/KDF costs and write encrypted pending files atomically.
2. `server.rs`: prepare cache material only after successful password/challenge
   authentication and sync; persist tokens/key/data inside the encrypted envelope.
   Restore without network; refresh tokens before subsequent online operations.
3. `desktop.rs`, both native entry points: attach account-scoped cache after Login,
   expose explicit Unlock saved vault, retain cache on Lock and forget on Sign out.
   Do not silently fall back to an old cache after a failed online Login.
4. README/PORTING/docs/BDD: explain local unlock, offline staleness, sync failures,
   challenge gate and logout semantics; preserve remaining full-parity requirements.
5. Final checks: fmt, cache/core tests, clippy, native self-check and both builds;
   disposable fixtures only. Live account compatibility remains separately unverified.

No change to harbor.vault or existing server files. New accounts are isolated by
normalized endpoint/email hash under harbor.accounts. Cache write errors are shown;
failed/pending writes are retained rather than overwritten. PIN, biometrics,
automatic account selection and offline write queues remain subsequent work.

# Bitwarden native design alignment

1. `src/design.rs`, `assets/fonts`: separate palettes → source-backed light tokens
   and embedded Inter shared by both native renderers; preserve vault formats.
2. `src/gpui_preview.rs`: list/cards → search/table/right drawer; style authentication,
   editor, loading/errors and tool pages; replace clickable divs with native buttons.
3. `src/main.rs`: align the retained egui integration application with the same
   typography, navy navigation, account card, table/drawer and dialog styles.
4. `docs`, `BDD.md`: trace official/source design, inventory every existing screen,
   add visual/keyboard/state acceptance criteria without claiming pending routes work.
5. Verify native screenshots and keyboard behavior with disposable data on monitor 2;
   final checks: fmt, clippy, existing tests, doc and all-feature binary build.

No backend/cache/schema changes in this design change. Keep Harbor branding and
egui while broader UI/tool parity is incomplete; original routes not ported remain pending.

# Active native implementation plan

Goal: implement and verify the full requirements in docs/ using the supplied
Bitwarden Desktop source as the behavior reference. The earlier partial-port
boundaries below describe historical rounds, not a reduction of the active goal.

1. Startup placement: add one Windows monitor-selection/placement helper; call it
   from both UI entry points before rendering. Prefer device DISPLAY2, fall back
   to primary, use physical working-area coordinates and preserve window size.
   Verify both executable windows against the actual Windows monitor inventory.
2. Session/authentication: server Locked/Unlocked state and encrypted cache,
   challenge completion, unlock methods, account isolation and switching.
3. Vault: actual reprompt, permissions/drafts, structured fields, folders and
   organization scopes, clone and lifecycle actions.
4. Sync/tools: refresh/offline/background sync, generator, import/export and Send.
5. Integrations: native SSH approval/transport, OS passkey, browser/autotype and
   desktop settings; validate against installed original/platform providers.
6. Reconcile every FR/AC with implementation and runtime evidence. Keep live
   account, original-runtime, OS packaging and GitHub requirements open until
   their actual acceptance evidence is available.

Startup files: Cargo.toml/Cargo.lock and src/lib.rs expose the shared helper;
src/main.rs and src/gpui_preview.rs change OS-chosen placement to monitor 2;
README/docs/verification record the behavior and evidence. No vault format or
user data changes. No new persistent test cases for this placement-only feature;
check pure geometry through a throwaway Bun assertion and inspect both windows.
Final startup checks: fmt, clippy, existing tests, both builds and monitor checks.

# GPUI personal-vault port (previous round)

Goal: use E:/bitwarden-clients/apps/desktop and its shared libraries as the behavior
reference while connecting GPUI to the existing real Rust vault and server core.

1. tests/desktop.rs: translate five original filter tests first; characterize local
   create/save/lock/reopen, wrong password, failed-save rollback and file isolation.
2. src/lib.rs / main.rs: share existing modules between the two binaries; keep
   diagnostics inside the core so their crate-private SSH checks still work.
3. src/desktop.rs / server.rs: add a personal-vault controller, original trash and
   favorite filters, real persistence, permission/reprompt gates and shared file lock.
4. src/gpui_preview.rs: replace sample state with native credential/item forms,
   background IO, search, mutations, draft guards, clipboard cleanup and session lock.
5. README / PORTING / docs: document the implemented slice, mappings and gaps.
6. Final verification: fmt, all-feature tests, clippy, both binaries, existing
   self-check and Windows startup/UI checks using a disposable vault directory.

Remaining: SSO/new-device flows, account switching, organizations, OS passkeys,
import/export and full visual parity. Cached server unlock and GPUI SSH transport
have since been implemented. GPUI now owns the default launch; egui is an explicit
reference target and the compatibility renderer for demo/screenshot CLI flags.
No storage-format migration; preserve harbor.vault, harbor.pending and backups.

# GPUI native preview (previous round)

Goal: evaluate GPUI on Windows with an interactive Harbor Vault sample window.

1. Cargo.toml: add optional gpui-preview feature and harbor-vault-gpui binary;
   preserve harbor-vault as the default executable.
2. src/gpui_preview.rs: add native sidebar, item list, details, filters, favorites,
   reveal/hide and lock/reopen interactions using memory-only sample data.
3. README.md: document the preview command and its scope.
4. Verify formatting, clippy, existing tests, build and Windows window startup;
   record results in VERIFICATION.md.

Skipped: full UI migration, real vault access, server accounts and OS integrations.
The egui entry point remains responsible for existing functional paths. No data
format changes or migration are needed; remove the preview files/feature to undo.

# Original business flows before native changes

1. Completed source inspection of desktop startup, auth, unlock, vault, sync, tools, SSH/passkeys and session completion; see docs/0-index.md.
2. Wrote 23 source-mapped capabilities and 53 BDD scenarios in docs/ before changing native source. Runtime parity, live accounts and OS provider validation remain open.
3. main.rs: clarify existing server session clearing through End server session, a reauthentication notice and completion status; preserve local Lock vault behavior and storage formats.
4. Final verification: offline fmt/clippy/test/build, existing --self-test and rebuild_check; record actual results in VERIFICATION.md.

Skipped: new account cache, remote mutations and implementing all parity gaps in this documentation-first round. See docs/7-assumptions-risks.md for the remaining order.

# Native server compatibility (previous implementation)

Goal: retain the native UI and local vault while adding direct Bitwarden US/EU and self-hosted Vaultwarden account access.

1. Cargo.toml / server.rs: add native HTTPS, account KDF, authenticated cipher decryption, login + TOTP, token refresh and sync. Validate URLs and resource limits; never send master passwords.
2. main.rs: add account selection/login and background server operations; keep local data separate, clear sessions on lock, preserve edits on failures.
3. Server item editing: preserve unknown encrypted properties and revision dates; refuse unsupported organization/item formats rather than overwriting them.
4. README / verification: document supported account paths and remaining gaps.

No server migrations, account creation, or deletion of existing local data. OS passkey adapters and original-runtime parity remain separate incomplete work.
Final verification: cargo fmt, clippy, test, native self-check, build, rebuild_check.

Completed: native personal account implementation, UI routing, bounded crypto checks, build and rebuild_check. Live account validation and full original feature parity remain unverified; see VERIFICATION.md.

