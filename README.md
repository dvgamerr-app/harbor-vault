# Harbor Vault — native desktop work in progress

สถานะ 2026-12-23: บันทึก checkpoint ด้านล่างเป็นประวัติ ณ วันที่ระบุ. ความสามารถที่เพิ่ม
ภายหลังและข้อจำกัดการตรวจดู [VERIFICATION.md](VERIFICATION.md#desktop-parity-follow-up--2026-12-23);
งานที่รอเจ้าของดู [PLAN.md](PLAN.md#สถานะ-2026-12-23).

## Windows installer

ต้องมี Windows SDK และ NSIS 3:

```powershell
powershell -ExecutionPolicy Bypass -File installer/build.ps1
```

ได้ `target/release/harbor-vault-<version>-setup.exe` แบบไม่ลงนาม (Windows อาจเตือน) ติดตั้งเฉพาะผู้ใช้ปัจจุบันที่
`%LOCALAPPDATA%\Programs\Harbor Vault`. คลังเก็บข้างไฟล์แอป จึงไม่รวมกับคลังของ build ใน `target/`
และการอัปเกรดหรือถอนการติดตั้งไม่ลบไฟล์คลัง.

### ออกรุ่นใหม่และ updater

1. แก้ `version` ใน `Cargo.toml` และรัน `cargo check` เพื่อปรับ `Cargo.lock` แล้ว commit
2. push tag ชื่อเดียวกัน เช่น `v0.2.0`; [release.yml](.github/workflows/release.yml) จะ test, build, ลงนาม และเผยแพร่ installer ใน GitHub Releases

แอปที่ติดตั้งจาก Release ตรวจรุ่นใหม่ตอนเปิด และติดตั้งได้จากหน้า About. แอปรับเฉพาะ installer ที่ลายเซ็น Ed25519
ตรงกับ public key ที่ฝังตอน build; build ในเครื่องไม่มี updater. repo ต้องเป็น public และมี secret
`UPDATE_SIGNING_KEY` (private key แบบ PEM). ถ้าเปลี่ยน key แอปรุ่นเก่าจะอัปเดตเองไม่ได้ ต้องติดตั้งใหม่ด้วยมือ.
ลายเซ็นนี้ไม่ใช่ code signing ของ Windows จึงยังมีคำเตือน SmartScreen ตอนติดตั้งครั้งแรก.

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
physical/pixels/a11y/full parity remain open. The user-launched executable is identified; close/reopen acceptance remains pending.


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


Native Upload now has a file chooser, selected-file form, explicit Submit/Cancel
and consumed-byte progress. Owned checks cover 10 GPUI processes/503 frames and
6 prototype file decrypts, including retry, stale actions, account switches and
Lock/close. Server checks cover 195 cases/24 crypto contexts, 170 prototype decrypts
and 588 API/storage HTTPS requests. Success requires authoritative Sync.
Storage uses personal Premium or organization quota, with backward-readable caches.

Ordinary full server items now support per-file Delete with explicit edit/delete
permissions and a permanent-deletion confirmation. Owned checks cover 480 backend
cases and eight GPUI processes, including Cancel, stale confirmations, account
switches and Lock/close. Download/Fix remain separately authorized; corrupt file
metadata can still be deleted with permission. Physical/pixel/a11y/live acceptance
and admin/emergency/PAM remain unfinished.

Keyed attachments now have Download with a native save picker, authenticated
file bytes, current item proof and create-new destination protection. Owned
checks cover 504 cases/72 prototype file decrypts and four GPUI flows, including
late picker, Lock/close and no-overwrite races. Admin/emergency/PAM flows and full visual/live acceptance remain unfinished.


Item details now offers Fix encryption for supported legacy attachments. It
uploads fresh encrypted bytes before deleting the original and confirms the
result after Sync. Owned checks cover 72 cases and 20 prototype file decrypts;
general attachment management and automatic migration remain unfinished.


Legacy attachments without a file key are rejected before transfer regardless
of whether the cipher has a wrapped item key. SDK upgrade source characterization
covers 40 legacy-parent cases; native per-file Fix now has owned HTTPS/GPUI proof.
Automatic migration and general attachment management remain unfinished.


Organization Sync and scoped field/blob reads/edits now use real Org keys, with
encrypted directory/cache restore and All vaults/My vault/organization/collection
navigation. New items have Owner/Collections controls, current policy/key/permission
checks and fresh item keys matching the pinned SDK. Old caches remain readable;
missing creation/restriction facts require Sync. Ownership facts use marker 6;
global creation restriction facts use marker 7; per-kind/organization list visibility
uses authenticated marker 8 with unchanged cache roles. Policy filters run before
search/counts, including Trash/Archive; failed views stay visible and already-open
editors survive Sync. Old 6/7 caches remain readable with a refresh notice. Owned
checks cover 252 source/native vectors, three encrypted cache roles, 19 HTTPS
Syncs and 25 GPUI frames; live-account and all-page visual/a11y checks remain.
Owned HTTPS verification created 37 items and performed 38 Sync requests; the
prototype SDK decrypted 36 native ciphertexts across four crypto matrices. GPUI
verified ownership, selection, Save/Sync, policy refresh and Lock in 27 frames.
Clone now supports personal and organization sources with explicit destinations,
source Manage checks, fresh keys, no attachments/FIDO, current policies and
Owner/Collections defaults. Archived server clones retain the source archive
state when entitled. Full organization Archive and My folder writes now preserve ciphertext/ownership
through the existing native flows, including readOnly/hidden items and fresh
reprompt. Owned checks cover 43 PUTs, 42 Syncs, 36 cache reopens and 115 GPUI
frames. Ownership transfer/collection assignment now connect Session/Desktop/GPUI,
preserving ID/item-key material/attachments/FIDO with current permission and fresh
reprompt checks. Owned checks cover 96 native transfers and prototype decrypts,
100 cache reopens and 238 HTTPS requests. Known lost access clears cached views;
partial failure retains completed server writes. Legacy keyless attachment file
migration, PAM rows, complete hierarchy/filter memory and real-server acceptance
remain unfinished. Organization blob edits now convert to fields like
the source SDK: wrapped item-key material remains stable, while parent fallback
gets a fresh AES item key and attachment keys are rewrapped. This typed conversion
drops unknown blob content as the source does; personal blob writes retain it.

My folders now has a single tree Tab stop, Arrow/Home/End movement, Left/Right
parent/child expansion, Enter/Space selection and sibling expansion with *. Native
focus follows stable IDs and scrolling; Clear restores row/search focus and menu
close clears its query. Five GPUI cases execute 25 original key-handler vectors.
Flat-sidebar/global keyboard and platform accessibility remain unfinished.

Invalid window-position metadata now reports a persistent notice while the app
remains usable. Shared-path resolution, legacy migration and capture preferences
are independent; corrupt/oversized/overflow/pending files are retained. Before-fix
native probes reproduced two startup exits. Current failure/migration and monitor
reopen checks are recorded in VERIFICATION.md.

หลักฐานก่อนรอบนี้: ระหว่าง session วันที่ 2026-12-08 พบว่า checks/ และ target/ หายจาก workspace โดยไม่ทราบสาเหตุ; จำนวนผลผ่านเก่าด้านล่างเป็นบันทึกย้อนหลัง และไฟล์อ้างอิงบางส่วนไม่มีอยู่แล้ว; หลักฐานที่สร้างใหม่ระบุแยกใน VERIFICATION.md

Windows Allow screenshots is available in App preferences with a ten-second visible-window confirmation, timeout/cancel/Lock rollback, and a shared confirmed preference across accounts/builds. Native affinity readback and failure/restart checks pass; capture-tool pixels and all-page visual/accessibility parity remain unverified.

The virtual vault table now has Arrow/Home/End navigation, a visible item cursor,
Enter through the existing drawer/reprompt flow, and Space selection with the same
permissions and 500-item cap as row checkboxes. Native row Tab/Enter/Space remain
separate from list activation; search, Lock and account changes reconcile/reset
the cursor. Ten keyboard cases and ten guard regressions pass with actual GPUI
scene/key dispatch, plus 29 existing tests and five root gates. Evidence:
checks/item-keyboard-result.json. Whole-page visuals/screen-reader parity remain.

Account Switch/Add now stays on the current account while Delete or Archive
confirmation is open. Ten native legacy/V2 cases also preserve unsaved edits,
Settings and password-hint state; fourteen manual-switch regression cases pass.
Before-fix native probes reproduce the two confirmation failures. All 29 existing
tests and five root gates pass. Evidence: checks/account-guards-result.json.

GPUI now retires sharing on its worker before explicit/server-triggered account
logout, keeps other account peers and reuses existing unlocked saved sessions
without a fresh Unlock event. Cleanup failure hides the session and reports the
error. Actual legacy/V2 GPUI/WASM/proxy cases cover logout, held Lock, failed file
deletion, stopped sharing, cancelled navigation and expiry under a borrowed backend.
Twelve GUI cases and ten core regressions pass (44 processes), with 29 existing
tests and five root gates. Evidence: checks/gpui-retirement-result.json.

Manual Switch/Add account now retains sessions and activity, routes from the actual
selected identity, and performs full Sync for an unlocked server target. A native
account popover shows email/server and Locked/Unlocked status, persists MRU order,
and enforces five server accounts. Fourteen actual GPUI/WASM cases pass, including
held Lock, cancellation, Sync failure, corrupt order metadata and local-vault use;
the twelve earlier GUI and ten core regressions also pass. Current evidence:
checks/manual-switch-result.json. All 29 existing tests and five root gates pass.
Generic full-runtime recovery, automatic SSO composition, profile avatars and full
visual/a11y parity remain in progress. Historical checkpoints retain their scope.

Windows startup now generates source-compatible Chrome/Firefox native-host
manifests for the sibling harbor-vault-proxy.exe and registers six browser targets.
It checks current-user/machine and 32/64-bit views, preserves foreign hosts and
modified/pending files, and reports incomplete setup separately from sharing.
Registration runs on a worker; a missing proxy fails before registry IO.

Six core groups, three executed upstream generator/map methods and six actual
isolated GPUI lifecycles pass. Chrome and Firefox paths read from the generated
manifests launch the real proxy; original SDK WASM completes four encrypted
Discover calls to Main/Renderer over the production pipe. The registry boundary
is fake throughout these checks. Actual OS registration, installed browser lookup
and extension permissions remain unproved; no existing registration was touched.
Root gates/source/dependency/docs evidence: checks/browser-host-result.json.

This checkpoint adds no key/cache/IPC format changes or permanent tests. Dev
extension profile discovery, Appx packaging, other OS registration, inactive
accounts and the remaining parity requirements are still open.

Connector and trusted TDE accounts without a master password now have dedicated
first shared-unlock verification. Twelve original WASM→production runtime/driver/
Desktop cases cover original legacy/V2 keys, wrong keys, changed Connector
capability, cache reopen without profile/Sync and the password-backed Lock route.
Four direct driver cases enable the live gate but deny TDE without its protected
device key or remembered choice. No-master accounts gain no password cache.

The fixtures seed fake protected grants/device proof and skip automatic Connector/
device unlock only to isolate the shared route; they do not prove its complete
automatic UI flow. Two actual isolated GPUI master-password lifecycles verify the
Lock-route regression: an SSO grant used to force online unlock even when a valid
password cache existed. Desktop now derives that choice from the actual Session
cache. The failing pre-fix run is retained in password-before.json.

No SDK, dependency, crypto or cache-format changes. Final root gates and source/
docs hashes: checks/shared-bootstrap-modes-result.json. Browser registration/
delivery, simultaneous inactive accounts and broader parity remain open.

Authenticated SSO accounts can now receive their first shared unlock without
a previous encrypted snapshot. The protected identity is saved after authenticated
profile validation; the user key still has to pass fresh grant/profile/account
crypto checks and full Sync. Existing approved/connector proof constructors are
reused. New-key setup and required password updates cannot be bypassed.

Sixteen original WASM→real runtime/driver/Desktop cases pass with legacy/V2 keys:
first unlock, wrong key, changed profile/Sync subject, failed Sync, forced-password
policy, cancellation during held Sync and a corrupt offline snapshot. Rejected
cases leave the vault closed and create no snapshot; corrupt offline bytes remain
unchanged without profile/Sync fallback. Two actual isolated GPUI lifecycles also
pass from auth-only state through first shared unlock, Lock and saved-password
reopen/manual events. Fake protected SSO grants seed the fixtures before actual
resume/profile/Sync; this is not live IdP or physical-input proof.

Windows GPUI enables sharing on eligible authenticated SSO locked routes; browser,
OTP, migration and new-key setup stay disabled. Selection/trust/cancellation checks
remain around IO and the final memory commit. No cache format or dependency changes.
Browser host registration/delivery, simultaneous inactive accounts and broader
parity remain open. Evidence: checks/shared-bootstrap-result.json.

GPUI now owns the Windows shared-unlock runtime and consumes its bounded driver
queue on the existing worker. Account/job transitions suspend pending shared
actions; actual local unlocks publish the Session key, while received actions
produce no manual echo. Received Lock uses the full UI/session reset even with a
dialog open. Live config is fetched off the UI thread every 30 seconds, sharing
settings/destinations refresh every second, and timeout suppression has a UI
deadline. Dedicated notices preserve vault-operation errors.

Eight original WASM→production runtime/driver/Desktop/cache cases and two actual
GPUI lifecycles pass for legacy/V2 keys. The GPUI fixtures run on isolated Windows
desktops with programmatic input, fake accounts/TLS and the SSH listener disabled.
They verify received unlock/lock, sensitive/dialog cleanup, real saved-password
unlock/manual event publication, config errors/recovery, account changes and the
original close callback followed by same-scope pipe rebind. No installed browser
host, physical input or live account was used. See checks/shared-runtime-result.json.

Browser registration/delivery, simultaneous inactive-account unlock, full key
rotation and other parity remain required. Received unlock now supports a verified
snapshot or the authenticated SSO bootstrap described above.

Windows native messaging now has a production pipe server, harbor-vault-proxy
and a pinned SDK backend with separate Main/Renderer Noise clients. Eleven owned
runtime groups include comparisons against the original TypeScript services;
ten original SDK WASM↔Rust encrypted cases pass through the production backend,
proxy and real Windows pipe. Account sharing preferences and
lock timestamps now have a disk store; TDE proceed and native logout hooks are
connected. Five store groups and 18 Desktop HTTPS flows pass. Shared-key cache
opening now validates account/UUID, AEAD, signed crypto state and password-change
barriers. Nineteen cache flows, two approved-password-cache cases, two signed-version
ordering vectors and an old v1 image pass. Live feature updates and GPUI lifecycle are connected as described above;
no browser host is registered.

Native login saves separate DPAPI-protected account context after Sync/cache
commit; SSO also saves identity after authenticated profile validation, before key unlock. It binds the authenticated UUID, server and device, with no
vault key or token. Lock retains it and Sign out removes it; cache-only unlock
does not invent this identity. Five store groups and 24 owned Desktop HTTPS
cases pass. The native driver consumes this context; live feature updates and
GPUI shared-key dispatch are connected as described above.

The SDK account driver now opens and locks actual Desktop snapshots through
guarded commands. Forty driver cases and ten original SDK WASM encrypted cases
pass with V1/V2/no-master keys, master reprompt and storage-failure handling.
GPUI queue consumption, live feature/destination updates and manual event hooks
are connected; browser registration and the remaining routes above are unfinished.

SSO initial-password setup now has native Join organization and Set master
password forms. New accounts create V2 keys; existing trusted TDE accounts keep
their original keys. Untrusted offboarding shows a readonly warning and confirmed
Log out. Recovery enrollment failures after an accepted password require signing
in again, preventing replacement keys on retry. Fresh TDE JIT now uses a native
**Logged in! → Remember this device → Continue** flow. It creates V2 keys and
recovery/device wrapping, then opens the verified vault. Remembered devices can
unlock online after Lock/relaunch; an untrusted device requires approval.
Owned HTTPS verification is recorded in VERIFICATION.md; live and full visual
interoperability remain unverified.

Unlocked server accounts can review and answer login requests from **Settings →
Security → Review login requests**, with a fingerprint and device details before
sharing the encrypted key. Known devices can now choose **Log in with device**:
native RSA/fingerprint → anonymous SignalR MessagePack push → approval re-fetch →
access-code token/OTP → original-key Sync. Resend creates a new request. Back drops
the old request context; reopening creates a new fingerprint, matching Desktop's
Noop view-cache binding. Supported master-password accounts receive
cache v2 for offline master-password unlock. Accounts without password wrapping
have no offline password cache; their separate encrypted shared snapshot can be
opened by the authorized-key backend, whose peer/GPUI snapshot dispatch is now connected on Windows.
Device trust still requires authenticated SSO. New password logins write v2;
successful v1 unlock upgrades after full restoration and preserves its exact
encrypted bytes in a legacy-v1 backup. Earlier binaries without v2 reject it.
Authenticated SSO device approval now reuses the existing bearer and original
user key. Remember this device enrolls SDK wrapped keys and protects the device
key with Windows DPAPI; later authenticated SSO can unlock with it. Long-lived
admin requests use authenticated type 2 and a separate protected private request
key. Back, Cancel and logout retain the pending request; later SSO checks it
before device trust and consumes it after validated approval. Other JIT routes,
shared unlock and other OS stores remain pending.
Nine isolated answering-side native worker/action flows and one rendered
dialog capture are verified; physical input, full visual parity and a11y remain pending.

Enrolled Key Connector accounts now unlock automatically after authenticated SSO
using the SDK key unwrap and verified original account crypto. Lock shows an
online Unlock action without a master-password field. A protected grant permits
reconnect after Lock/relaunch; Sign out removes it. No connector key, plaintext
user key or offline password cache is written. New-account domain confirmation
and V1/V2 enrollment pass 23 Desktop HTTPS cases and 18 GPUI process executions
under the root lock, including source-style retry, guarded Escape/Close, restart,
Lock/reconnect and cached fallback. Existing-master SSO accounts now enter a
restricted organization/domain confirmation before vault access. Migration
preserves existing V1/V2 keys/items, removes the old password cache and switches
to online connector unlock. Do not continue opens a separate Leave organization
modal; confirmed leave Syncs before returning. 30 Desktop HTTPS cases and 11
GPUI executions pass, including real modal Escape/Enter and guarded key commit.
Physical input, live organization actions and full visual/a11y remain unverified.

**Use single sign-on** now opens the selected server's browser SSO flow, then
returns through the source development localhost callback with PKCE. Supported
OTP verification leads to a separate native master-password unlock; authentication
alone cannot open or cache vault items. The existing user key and personal items
are preserved, including V2 accounts and offline cache after successful unlock.
Windows remembered-device proofs are saved after cache or retained authenticated-grant commit and bind to
the authenticated account. On Windows, a validated SSO grant can survive closing
the app before master-password unlock. A separate DPAPI-protected record retains
its server expiry; relaunch refreshes near-expiry or expired access tokens and
checks the authenticated profile before returning to an empty password field. Cancel removes that record; successful vault cache
commit removes it too, except for enrolled Key Connector sessions that retain only the protected authenticated grant. Callback/OTP proofs, passwords and decrypted user keys
are never saved in this record. Rotated tokens survive later profile/network
errors. A rejected refresh grant signs out that account and removes its saved
cache; transient errors retain the record for retry. The locked SSO view also
stays available after access-token expiry while the app remains open. Unlock
refreshes when needed, revalidates the profile and then verifies the password.
A failed profile check must pass on retry before any vault access; rotated tokens
remain in memory even if checkpoint saving fails. Authenticated profile 401/403
also signs out only that account. Browser/OTP attempts still expire after five
minutes.
Packaged protocol callbacks, shared unlock,
automatic SSO discovery, organization vaults and live IdP/visual/a11y verification
remain pending. See [verification](VERIFICATION.md) for checked scope.

For TDE accounts that still have a master password, Device approval now offers
**Use master password** as an explicit alternative. Eligible accounts also offer
**Approve from another device** and **Remember this device**. Trust survives Lock
and Sign out; it requires a fresh authenticated SSO grant and server wrapping.
It does not create an offline master-password proof for passwordless accounts.

Existing personal-server custom fields now appear in both native detail drawers:
Text, Hidden, Checkbox and Linked. Hidden values follow item verification and
password permissions; metadata saves retain the original encrypted fields.
GPUI also edits labels/values, adds/deletes/reorders fields, and persists local
fields in authenticated envelope v3 (v1/v2 remain readable; older binaries reject
v3). Personal-server draft/payload checks preserve restricted and unknown rows;
live-server verification and the egui custom-field editor remain pending.

Left navigation has a visible vertical scrollbar when needed. Item details and
editing open in a floating right panel above the main table; the table keeps its
width. The panel has a fixed Close header and its own scrollbar. Unsaved drafts
continue to block closing until saved or cancelled.

Passport and License now have source-order structured fields, masked identifiers,
personal server types 8/7 and shared month/day/year forms. Untouched imported date
strings are preserved; invalid edited dates cannot be saved. See
[verification](VERIFICATION.md) for source/core/native evidence and remaining limits.

Native item rows now include source-style secondary text, including masked card
and bank-account suffixes, guarded by existing reveal permissions. Full Desktop
table, accessibility and external credential integration parity remain in progress.

Bank account now has ten structured encrypted fields, source account-type choices,
masked account/PIN/SWIFT/IBAN values and personal server cipher type 6 support.
See [verification](VERIFICATION.md) for separate core/native evidence and limits;
live-server compatibility and complete Desktop parity remain unverified.

Read the [original business flows and BDD](docs/0-index.md) before extending the native app. It separates parity gaps from implemented paths and does not claim every scenario passed at runtime. Lock clears memory and retains encrypted local/server vault files; Sign out removes the active server account's saved cache after confirmation.

Both native interfaces use the [Bitwarden refreshed design](docs/9-design.md):
embedded Inter, navy navigation, blue primary actions, centered authentication,
vault tables and right-hand item details. GPUI also has Generator, Settings and
About. Existing feature gaps remain; visual alignment does not implement missing
Bitwarden routes. [Design BDD](docs/6-acceptance-criteria.md#ac-native-design-pages)
lists the screens and states to verify.

Build: `cargo build` (Rust 1.95+). Run: `cargo run`, or `target/debug/harbor-vault.exe`
on Windows. Both open the native GPUI desktop by default. The Cargo project is
directly in this folder.

Native personal Signup supports the in-app verification-link field or an explicit
CLI handoff: `harbor-vault --server "Bitwarden US" --signup-link "<HTTPS email link>"`.
Use `Bitwarden EU` or a self-hosted HTTPS base URL for that environment; a link
from another origin/deployment is rejected before network access. The CLI opens
Password or Expired through the native worker and suppresses saved-account
startup restoration for this launch. CLI arguments can be visible to local
process inspection; the masked in-app field avoids that exposure. Identity policy
is checked before vault access, including a required-change result retained through
2FA. Native mandatory password change preserves the existing user key, updates
authentication/unlock data, then signs out. Admin recovery uses its separate
update endpoint. Source/SDK and fake HTTPS checks cover new-password online and
offline unlock, warnings, wrong current password, policy, cancellation and
cleanup retry without duplicate update. Live account, OS protocol registration and full visual/a11y parity
remain pending. This Desktop source uses a no-op invite service; invitation
acceptance is web-only in the source checkout.

GPUI remembers the active identity in `harbor.preferences`; relaunch returns to
its locked route and still requires the master password. An SSO-only identity
also requires online token refresh when needed and profile revalidation.
Authentication has independent Show/Hide eye buttons for master and confirmation
passwords; changing mode/account, submitting or locking clears credentials and
resets visibility. Busy authentication disables the buttons.
Protected server items use a native master-password confirmation dialog with an
eye control, input Enter, Escape/Cancel and asynchronous proof; cancellation never
accepts a late verification grant.

On Windows, GPUI remembers its position, size and maximized state in
`%LOCALAPPDATA%\Harbor Vault\harbor.window-settings`, shared across executable
directories. Moves/resizes save after 400ms and normal close saves immediately;
the next launch restores those bounds. First launch uses
the OS default without forcing a monitor. Saved monitor identity keeps the position
relative to that display if its work area moves. If that display is disconnected
or the saved titlebar is unreachable, it returns to a fitted window on primary. Closing
while minimized preserves the normal bounds; an unsaved-draft close refusal does
not write geometry. The egui reference also no longer forces monitor 2.

The earlier `cargo run --features gpui-preview --bin harbor-vault-gpui` command
remains a compatible alias for the same native application.
It now opens the real encrypted local vault or connects to a personal server
account through the shared Rust core. Create/unlock, add/edit logins, notes,
choose saved accounts by email/server and switch after locking the previous session,
cards and identities with grouped fields,
independent eye buttons for Password, TOTP and sensitive Card/Identity/Bank/Passport/License editor fields,
clone personal items into an independent draft,
use SSH private/public/fingerprint fields with clipboard import and per-field Copy,
generate/import an Ed25519 SSH key, search, favorite, trash/restore,
copy/reveal and manual server sync are available. Lock with the sidebar button or
Ctrl+L (Cmd+L on macOS); inactivity locks after five minutes. Unsaved edits block
navigation/closing until saved or explicitly discarded. Failed saves retain drafts.
GPUI and egui share the same portable vault lock and cannot open it concurrently.
Enable SSH in GPUI Settings (egui: Integrations). The native dialog asks before
each signature and expires after 60 seconds. Lock, worker operations, disable and
close invalidate pending requests. GPUI does not provide OS passkeys. Both UIs ask for the
master password before opening a reprompt-protected server item. Verification
applies to that item until selection changes, sync or Lock; it is not saved in
cache. Hidden passwords cannot be revealed/copied, and partial edits preserve
their ciphertext. Read-only items cannot be edited or trashed. Unknown policies
remain blocked. No WebView is enabled.
The `gpui-preview` feature name is retained for compatibility and is enabled by
default; this is the real-vault application. The retained reference UI is explicit:
`cargo run --bin harbor-vault-egui`. See [porting notes](PORTING.md)
for source/test mappings and deliberate differences; live server compatibility
and full Bitwarden parity remain unverified.

On macOS/Linux the binary has no .exe suffix; runtime verification is currently Windows only. The native Rust app supports direct Bitwarden US/EU and self-hosted Vaultwarden account connections, alongside the separate local vault. It is still not a full replacement for the original desktop app.

Server accounts: choose Server account, select Bitwarden US/EU or Self-hosted, enter the full HTTPS base URL (including any reverse-proxy path), email and master password. Enter an authenticator TOTP code if enabled. The master password is used locally for PBKDF2 or Argon2id and is never sent; login sends the protocol authentication hash. Only HTTPS with a trusted certificate is accepted; redirects, credentials in URLs and query/fragment URLs are refused. The portable harbor.device file contains only the non-secret device UUID.

After a successful online sign-in, challenge completion and sync, both apps save
an AES-256-GCM account snapshot under `harbor.accounts/` beside the executable.
Tokens, account keys, item data and permissions are inside the encrypted payload;
the version, endpoints, email and bounded account KDF settings are authenticated
metadata. Account filenames hash the normalized endpoints/email. The cache key
is purpose-separated from the account master key and uses the account's own KDF.

After Lock or restart, select the same server/email, enter the master password and
choose **Unlock saved vault**. This action is explicitly local and shows the last
saved data; it does not silently replace a failed online Login. Sync and changes
need a connection and refresh the server token first. There is no offline write
queue; remote password/policy/revocation changes cannot update a disconnected
snapshot until the next online operation. GPUI lists saved accounts and remembers
the last successfully opened identity. PIN and biometric unlock are not implemented. Lock retains the
cache; confirmed **Sign out** removes only the active account's cache/pending file
and clears memory, without revoking sessions on the server. Cache write errors
are shown; an interrupted `.pending` file is preserved for recovery and prevents
overwriting it. A request or encrypted write already in progress cannot be undone
by cancelling its UI session. Keep backups of portable encrypted files.

Personal server vaults: sync/read/create/edit login, secure note, card, identity, bank account, license, passport and Ed25519 SSH items; favorite, soft-trash and restore. Card and identity values are encrypted field by field. GPUI Login items have a masked authenticator key field and a current verification code/countdown/Copy; Base32, otpauth and Steam forms work offline. Server code generation requires premium confirmed by sync and current item access. Older caches must sync before editing unloaded authenticator fields. Existing custom fields, extra URIs, passkey payloads, attachments metadata, per-item keys, unknown structured fields and revision dates are preserved on edits, but have no dedicated UI. GPUI Folder selectors use exact server IDs, support duplicate names and default new items to the open folder; legacy egui folder edits require a unique existing name. Server operations run in a worker and retain the displayed vault on failure. On an ambiguous network failure, sync before retrying a save. Server data is never saved into the local harbor.vault file.

GPUI selected-item actions now include Add to folder, Move to Trash, Restore and Permanently delete. Add to folder asks for any fresh password verification before a searchable existing-folder selector; No folder clears membership. It includes selected archived personal items and preserves private values. Trash/delete require confirmation after any fresh password verification; Restore runs directly after verification. Only selected IDs are affected, including search-hidden selections. Other Trash items stay intact.

GPUI Generator has Password, Passphrase and Username modes. Password supports 5–128 characters, character classes, minimum counts and avoiding ambiguous characters. Passphrase uses the bundled EFF Long Wordlist with 3–20 words, separator, capitalization and an optional digit. Username offers Random word (optional initial capital/four digits), Plus addressed email and Catch-all email. Catch-all supports Random or Website name from the first non-desktop-app URL in a Login draft; Website name needs that context, while Random also works in the standalone Generator. These generate strings locally; they do not provision mailboxes or aliases. Copy uses the generated value, and Lock clears it and resets these session settings. Forwarded email, account defaults, persistent settings/history and organization generator policies remain pending.

Login drafts have Generate username/password buttons. The dialog uses the same generator options, with Username or Password/Passphrase choices for that field. Use fills only the target field; Cancel/Escape preserves the draft. Generated passwords stay masked, and saving the item is a separate step. Lock closes the dialog and discards the draft.

Login URL lists support Add website, Remove and Move up/down. Search and read details include every URL. Each row has match detection choices; Starts with and Regular expression require a warning confirmation, and Cancel restores the prior value. Changes stay in the draft until Save. Typed URL lists save in authenticated local format v2, or v3 when custom fields are present, so older builds reject unsupported formats instead of losing data. Existing v1 files still open without automatic rewriting, and legacy-only saves remain v1.

The GPUI item table renders a viewport of fixed 56px rows. Counts and batch selection use the full filtered list, including rows outside the viewport. Large-table keyboard/screen-reader parity and general input latency still need validation.

GPUI **My folders** filters the table with nested selections, No folder and Clear selection. Expand branches or search folder options; selecting a parent selects its entire subtree, and a partial selection shows a dash. Counts follow the other filters while ignoring this chip's own selection. Clear keeps the menu open; Escape returns to table Search. It combines with Search, item types, Archive and Trash. Server folders use IDs, so duplicate names stay separate; local folders use exact names. Lock clears selection, expansion and option search. The filter does not write vault data or change the whole-Trash deletion scope.

GPUI **My folders** also has Search, Add, Edit, row selection and confirmed single/bulk Delete. Search-hidden selections stay in the count and confirmation; Select all targets visible roots. Parent dropdown search filters actual options. Child cards use 1–3 columns based on the measured grid width, three initial rows and Show all/less with keyboard focus. Its root rows and child cards total active items across nested folders; opening a folder shows breadcrumbs and only that folder's own items. Use a leaf name and Nest folder under for nested paths. Deleting a folder moves its items to No folder; it preserves secrets, Archive/Trash status and nested folders. Local empty folders persist in the encrypted vault, and local full names must be unique. Older applications can drop the new empty-folder catalog when rewriting a file. Server folder names are encrypted, then the result is checked with sync/cache before success.

Organization Sync now supports existing field/blob reads and edits, permission-gated lifecycle/TOTP, encrypted cache restore and GPUI vault/collection navigation. Organization creation is wired through policy-checked Owner/Collections; Clone supports personal/org/cross-org destinations with current Manage/policy/key checks; Archive/My folder user fields and ownership transfer/collection assignment support full items; legacy keyless attachment migration, PAM rows and complete source hierarchy/filter-memory parity remain incomplete. Ready contexts exclude missing organization keys; unavailable contexts retain failure views without secrets. Unsupported and restricted items remain counted. KDF bounds: PBKDF2 5,000–2,000,000 iterations; Argon2id 1–10 iterations, 16–256 MiB, 1–16 parallelism. Older unauthenticated cipher formats are rejected. Live server acceptance has not been verified in this environment.

GPUI Trash items offer **Delete permanently** with an explicit confirmation. Cancel, Escape or Lock before confirmation leaves the item unchanged. Delete and Restore use their own server permission flags; legacy personal records without a permission object use the earlier edit fallback. A local save failure keeps the item and previous encrypted file. A server delete acknowledged before a failed sync cannot be undone by closing or locking the UI; sync before retrying. GPUI Empty trash confirms all loaded personal Trash items, including search-hidden entries. Protected batches require a fresh master password; all IDs are checked before one local save or bulk request. Personal Archive/Unarchive is available in GPUI; archived items leave active filters and SSH/passkey use. Server archive requires known personal premium; unarchive stays available after it ends. Expired-premium archived form edits use Unarchive and save. GPUI supports selected-item personal Archive/Unarchive in batches up to 500, with fresh reprompt before Archive confirmation or direct Unarchive. Organization/admin operations and local automatic expiry are not implemented.

Local vault: choose Local vault and create a vault with a 12+ character master password. There is no recovery. The portable encrypted harbor.vault file lives beside the executable; preserve it and its backups when replacing a build. Do not store the master password in this folder. A failed save retains an encrypted harbor.pending file for manual recovery; do not delete it without checking whether it contains the latest data.

Items: add/edit logins, notes, cards, identities, bank accounts, licenses, passports and Ed25519 SSH keys. Card has six dedicated editor fields; Identity has eighteen grouped fields. Read drawers combine Name/Address and Expiration as in the source. Card numbers are grouped for display; Copy keeps their raw stored value. Sensitive fields have individual reveal/copy controls. Card number changes detect the source-supported brands; saving normalizes expiry years using the current century. Old local private strings remain readable and editable without an automatic conversion. Old saved server values remain readable; sync before editing their structured values. Search, favorite and trash/restore are supported. GPUI supports confirmed single-item deletion, Empty trash and selected-item permanent deletion.

SSH: unlock the vault, add/generate an Ed25519 key, then enable the agent under Integrations. Copy its public key to the target account's authorized_keys through your usual process. The private key remains in the encrypted vault; SSH asks the running app to sign after you approve. Windows uses the standard OpenSSH named pipe and reports a conflict if an existing agent owns it. macOS/Linux use the endpoint shown in the app: set SSH_AUTH_SOCK to that socket in your terminal. Disabling releases the listener; locking removes signing keys. This version supports neither forwarded connections nor RSA/ECDSA user keys, encrypted key import, process identification or remembered approvals. Host certificates and P-521 host keys are not supported.

Passkeys: ES256 credential and assertion logic exists and is checked diagnostically, but website registration/sign-in is unavailable until the Windows packaged provider and macOS signed extension are implemented. The UI reports this directly. No fake provider registration or biometric success is displayed.

Diagnostics:
- cargo fmt --check
- cargo clippy --all-targets --all-features -- -D warnings
- cargo test
- target/debug/harbor-vault --self-test
- target/debug/harbor-vault --screenshot shots/welcome.png
- target/debug/harbor-vault --demo --screenshot shots/library.png

For compatibility, `--demo` and `--screenshot` deliberately run the retained egui
reference preview in-process, including from the main executable. They do not
capture GPUI. Screenshot mode opens without focus, uses the lowest window level
on Windows, continues drawing and exits after capture. No SSH endpoint is exposed.
`--demo` uses labelled sample data in memory and never saves it. Run `--help` for
options; invalid or conflicting arguments exit before opening a vault. Self-test
also runs before vault startup. For a core/reference build without GPUI, use
`cargo build --no-default-features --lib --bin harbor-vault-egui`.

GPUI Settings opens over the current page with Security, Account preferences and App preferences tabs. Clear clipboard under Account preferences supports Never, 10/20/30 seconds and 1/2/5 minutes (default 5 minutes), saved per account on this device. Minimize when copying is off by default and remembers each account's choice. Each copy starts a new deadline; expiry clears only a value that still matches the app's last copy, including while minimized. Changes apply to future copies; Lock and exit also clear still-owned values. The egui reference does not have these settings.

Security supports numeric timeout presets and Custom hours/minutes for local vaults (default 5 minutes). Automatic timeout waits until the app is no longer focused; command-L locks immediately. Server timeout controls remain unavailable at 5 minutes until organization policy support is implemented. Never, Logout and OS-event timeout modes remain pending.

Security limitations: early independent implementation, no independent audit, no OS-locked memory or OS screen-lock event integration yet. Private strings are zeroized when dropped but clones and OS/compiler behavior prevent a claim of forensic memory erasure. Use disposable data while the remaining compatibility work is being completed.


Windows transport verification: actual OpenSSH `ssh-add -L` and `ssh-keygen -Y sign/verify` passed through GPUI on the standard named pipe using a disposable key. Decline, Lock and disabled-listener checks passed. Remote SSH authentication remains unverified. See VERIFICATION.md; the isolated diagnostic is retained as --self-test --self-test-pipe.

The eight RustCrypto dependencies under vendor/ are unmodified upstream crate sources with their original licenses, downloaded because Cargo TLS/network fetch failed in this environment. Other dependencies resolve from the existing Cargo cache.
