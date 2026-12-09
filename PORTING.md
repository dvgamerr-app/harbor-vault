# Bitwarden Desktop → Harbor Vault / GPUI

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


Per-file Fix encryption now connects server/attachments.rs, Desktop and GPUI.
Owned HTTPS verifies 72 cases and 20 prototype file decrypts/cache reopens;
three GPUI processes cover fresh item proof, close/Lock commit boundaries, normal
success and stale-ID rejection. General attachment management/enforced migration,
modern-parent legacy files, org/PAM-specific acceptance and expired SAS renewal
remain unfinished. See the latest VERIFICATION section.


Legacy attachment guard now covers wrapped item keys too, matching all 12 SDK
preflight contexts. SDK upgrade discovery executes 40 legacy-parent cases and
168 intercepted requests across Direct/Azure and cleanup/partial failures. Native
per-file Fix now has owned HTTPS/GPUI proof; automatic migration and general
attachment management remain pending. See VERIFICATION.md for exact contracts.


Ownership transfer and collection assignment now connect Session/Desktop/GPUI.
Personal sources use PUT /ciphers/share; existing-org single replacement uses
shared-folders_v2; bulk assignment uses POST bulk-shared-folders add/remove.
Current choices/keys/access and fresh reprompt are rechecked before HTTP. Unlike
Clone, transfer preserves ID, item-key material, attachment keys and FIDO. Typed
field/blob conversion supports authenticated parent fallback with a fresh AES-64
item key; a legacy attachment without its own key still needs file migration and
is explicitly rejected before writes. Cached sessions recover encryptedFor from
authenticated organization-key identity when the online subject is unavailable.
Known lost-access responses evict cached views before and after Sync; separate
operations can partially succeed and errors never promise rollback.
Verified 96 native transfers, 96 pinned-WASM decrypts, 100 password-cache reopens,
111 PUT / 12 POST / 115 Sync GET requests and 125 actual GPUI render frames. See
checks/organization-transfer-result.json and the latest VERIFICATION section.
Full PAM/lease, legacy keyless file migration, hierarchy/filter memory and live
acceptance remain pending; no cache format or dependency change in this phase.

organizations.rs ports the individual-vault Organization/CollectionView policy
subset used by collection controls. organizationsNew overrides organizations even
when empty; provider overlap marks provider membership without replacing direct
metadata. Sync collections are assigned, names decrypt with Org keys, failures
remain visible, and default-user email overrides names without losing the
nonempty-email canEditName restriction. Default collection edit/delete guards,
org mismatch checks, external IDs and PAM-access-rule flags are retained. Unknown
collection kinds and malformed native permission flags fail closed.

The optional directory is encrypted inside the existing cache, using payload
marker 4 so record-only readers reject it. Absent/2/3 snapshots remain readable.
Directory changes invalidate affected organization views before projection, while
unrelated organizations remain. Production Sync now projects supported full org
ciphers and excludes missing keys only when the org-key context is Ready. An
Unavailable context instead produces non-usable failure views.
Source per-cipher delete/restore flags now cover single/batch lifecycle without
requiring edit or granting the personal null-permission fallback. Org TOTP uses
organizationUseTotp plus existing sensitive/reprompt guards. Effective premium
uses the new personal/organization flags, falling back to legacy premium only
when both new flags are absent/null. GPUI now navigates All vaults/My vault,
organizations and direct collections. Trash/Archive span every vault, matching
cipherInScope. Organization creation now flows through typed Personal/Organization
destinations in Session/Desktop/GPUI, with searchable Owner and collection popover.
Direct membership is derived from the Sync list, not raw isMember; enabled Confirmed
members are owner options. Editable assigned collections are required, with source
sole/prefill/default selection. Policy 5 and live keys/permissions are rechecked at
Save. Clone now supports personal/organization sources and personal/same-org/
cross-org destinations, with source collection Manage and current destination
checks. Source owner/collections prefill the clone form; shared-only sources cannot
enter default collections. Name gains the source Clone suffix, item keys are fresh
and attachments/FIDO/source permission metadata are omitted. Personal V2 clones
start from a fresh projection instead of resealing the old blob with a new key.
Entitled server clones retain source archivedDate; source data remains unchanged.
Ownership facts/order use marker 6 and restriction facts use marker 7. Old caches
remain readable, but missing restriction facts require Sync before create/clone.
Cryptographic roles 1/2/3 are unchanged; older readers reject new payloads.
RestrictedItemTypes policy 15 globally blocks create/clone kinds, including Owner/
Admin, with the source Card default and provider exemptions. Per-kind allowed-org
view rules now filter successful GPUI list/search/count candidates, including
Trash/Archive. Confirmed/provider organizations supply view choices; disabled
Confirmed orgs remain choices, Accepted policy contexts do not. The first effective
policy per organization determines view allowance, while all policies contribute
to the restricted-kind union. Failed views remain visible. A kind filter stays
when any organization allows that kind. Policy hiding removes batch/cursor targets
but preserves an already-open detail/editor and its dirty draft like the source;
item authorization and direct service actions keep their separate guards.

Policy Sync uses nonempty policiesNew, otherwise policies, clears when both are
missing, and deduplicates policy IDs with the last value preserving insertion order.
Authenticated marker 8 stages view facts; roles 1/2/3 remain unchanged. Old 6/7
caches retain previous reads with a refresh notice until Sync, without eager writes.
New unavailable view facts hide normal rows with a visible error notice; failure
views remain. Source/native policy vectors, encrypted cache lifecycle and owned
HTTPS/GPUI proof are in checks/restricted-view-result.json.
Fresh 64-byte AES item keys wrap under User/Org; new organization fields match the
pinned SDK even for XAES parents. The existing transitive bitwarden-api-api 4.0.0
is promoted to an exact direct dependency for PolicyType; no crate version changed.
Owned HTTPS, SDK interoperability and GPUI evidence is in VERIFICATION.md.
No live-server write acceptance is claimed. Full org Archive/Unarchive and My folder
moves now use the existing per-user endpoints and shared guards, preserving
ciphertext/owner/collections even for readOnly/hidden rows. Fresh reprompt, current
keys, Trash/state, premium and unique max-500 guards remain. Ownership transfer and
PAM-restricted-row flows still need implementation; no lease shortcut is introduced.

server_org::EncryptedKeys now captures bounded token account/private-key wrappers
and UUID-bound Sync provider/organization maps. Provider entries overwrite direct
entries for the same ID; null wrapped keys remain metadata, not usable keys. This
metadata stage now feeds fresh SDK organization contexts for Sync and restore.
server_cache authenticates payload_version=2 for metadata-only snapshots and 3
when usable raw org records are present. Usable org records require encrypted key
metadata; failed org records may retain ciphertext without it under marker 5.
Existing cryptographic cache roles 1/2/3 remain; absent metadata/personal records
omit the marker. New readers open old records without rewriting; prior metadata-only
readers reject org-record marker 3. Removing all org records permits marker 2 on
the next normal write; there is no automatic rewrite when an old cache is opened.
The existing pending-file and legacy-v1 backup safeguards remain in use.

KeyContext reconstructs the existing SDK V1/V2 user state on a new Client for
each Sync/restore, decrypts all provider keys, unwraps provider organizations and
rewraps them for the user public key. Direct wrappers reach the SDK parsing stage
unchanged. Conversion failures become explicitly Unavailable and log a bounded
reason; missing private state is Unavailable without an error. Ready(empty) is
distinct. SDK parsing/initialization failures return before publishing metadata.
Successful or unavailable snapshots replace the old context, prune org views
without usable keys and persist changed metadata/pruned views before cipher
projection; unchanged metadata skips the extra early write. The fresh
context prevents empty-input retention/partial-batch mutation from leaking into
the published store. Session item-key/access helpers now use the organization
slot and never fall back to User for an organization. The shared Scope codec now
projects/reseals both owners with actual parent-key IDs. encryptedFor stays the
user UUID, including org ciphers. Existing org field-format records stay fields;
organization blob edits now convert to fields through the source typed content
schema. Wrapped item-key material stays stable; parent fallback creates a fresh
64-byte AES item key and rewraps attachment keys while preserving their plaintext
key material. URI checksums are regenerated and passkeys remain. Like the SDK,
this typed conversion drops unknown blob content; personal blob resealing still
preserves unknown content and parent-fallback key material. Attachment requests
use attachments2 without the obsolete attachments map, matching CipherRequestModel.
Cache restore still dispatches by the stored format, with no eager rewrite or
cache schema change. Owner changes remain separate. Org edit defaults false while
personal legacy compatibility remains. New creation uses the characterized SDK format.
Existing org ciphers now reach scoped projection and GPUI. The scope directory is
non-authorizing: every action still checks live keys and cipher permissions.
Manual scope selection clears row/batch selection; Lock/account reset clears
labels and membership. Removed collections return to their organization and
removed organizations to All. Scope/filter memory and full collection hierarchy
parity remain pending.

Organization preparation executes the original KeyService conversion/persistence
and CipherService missing-key methods with owned service stubs, plus actual SDK
RSA/provider/organization/item crypto matrices. Missing/null keys are distinguished
from a ready empty membership map. The installed SDK neither clears on empty input
nor rolls back a failed batch; no vendor patch is applied. This is preparation for
the full organization/cache/collection/permissions path, not shipping support.

The folder-filter renderer now lives in gpui_folder_filter.rs. Its shared row
projection preserves existing folder counts/subtree selection and feeds native
roving focus, scroll and tree key handlers. A per-open Entity owns focus handles
and subscriptions, follows ID/position fallback, and releases on close/Lock. Clear
is a footer action and restores focus after the selected row/footer disappears.

Window-position startup no longer propagates non-secret metadata/path failures
before GPUI opens. window_state::application_path only resolves/creates the shared
location; explicit migrate_legacy runs within the window restore boundary. A
persistent window_notice survives auth/Lock operations, pending reads/no-op saves
are rejected, and capture preferences resolve their location independently.
Version-1 geometry, monitor restoration, close guards and vault data stay intact.

Windows Allow screenshots now maps the source Settings checkbox/global
preventScreenshots preference to an own-window Windows affinity. Default capture
is allowed. A ten-second OK-only visible-window confirmation supports Enter/Escape
and timeout/Lock/Settings-close rollback; protection is persisted only after OK.
The versioned non-secret sidecar is shared across accounts/builds, preserves
invalid/pending writes and reports native/storage failures. Six native groups
(12 processes including storage), four source vectors, 29 existing tests and five
root gates pass. Evidence: checks/screen-capture-result.json.

The retained SDK ledger has 79 source/license/manifest files plus one adaptation
record (80 verified hashes). Earlier check artifacts disappeared during the session;
old counts and references below are historical. New geometry proof preserves
DISPLAY2 across eight owned GPUI processes, but the user's actual executable path
is still needed before claiming their monitor-reopen issue is resolved.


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

Earlier checkpoint paragraphs below retain their historical scope; the Windows manifest implementation above supersedes their registration-code pending notes.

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

The bootstrap checkpoints below are historical; their unverified-mode notes are superseded by the backend evidence above.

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

The runtime checkpoint below is historical; its first-login-bootstrap pending note is superseded above.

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

Browser registration/delivery, authenticated first-login shared bootstrap,
simultaneous inactive-account unlock, full key rotation and other parity remain
required. The current received-unlock route uses a verified encrypted snapshot.

## Previous driver and storage checkpoints

The paragraphs below describe their checkpoint scope; the runtime additions above supersede their GPUI/live-config pending notes.

The production SDK driver is now in src/shared_unlock_driver.rs. It enumerates
DPAPI contexts and rejects duplicate UUIDs across environments rather than choosing
an ambiguous server. A selected account/generation and explicit live feature gate
authorize queued actions; metadata alone does not enable them. Root callbacks use
the protected URL and real settings/device proof. The application's command queue
is bounded to 32, dropped/closed callbacks cancel before commit, and selection/
driver-close serialize with the final memory mutation. Cache IO stays outside
that mutex. The source Desktop has no leader or peer-state consumer; these native
callbacks preserve those behaviors. Suppression returns an application effect.

Desktop's received unlock restores the authenticated shared snapshot, preserving
signed crypto checks, password-change barriers and master reprompt. Local, wrong
account/UUID and pending sign-in/setup routes are rejected. An already-open session
must have the same key; its verification state is retained. Received Lock drops
decrypted state without announcing another manual event. The SDK records the
remote timestamp first through the real store.

Native timestamp callbacks return no Result. On persistence/read failure, the
driver records a payload-free Storage reason and stops the actual IPC host before
the SDK can continue announcing state. The reason stays visible after Closed
callbacks. Pending timestamp writes are rejected by serialized protocol reads;
the public state reader's recovery behavior is unchanged. pending-before.log
reproduces the old stale-read behavior. A failed received Lock leaves the vault
unchanged and reports the failure; it is not presented as a successful Lock.

Forty driver cases and ten original WASM encrypted cases reach actual production
Desktop/cache methods (60 owned processes). No-master/approved variants use typed
fake grants; TLS trusts only the owned certificate. The SDK/Noise/peer bodies are
unchanged. async-trait becomes a direct dependency at its existing locked version.
See checks/shared-driver-result.json for hashes and final root gates.

The GPUI queue consumer and runtime owner are not wired yet. They must update
selection/destinations/live flags, invalidate pending work before manual Lock,
publish actual manual events, apply suppression effects and surface fatal errors.
Only the native single active vault is currently supported; inactive-account
unlock/first-login shared bootstrap, browser delivery and full parity remain open.

The native account-context boundary now uses src/shared_unlock_account.rs.
Authenticated token/config fields form a bounded whitelist; full Sync supplies
the validated UUID/email, and Desktop's common completion persists only after
cache commit. DPAPI protects the record under a distinct purpose and canonical
server/email/device binding. Its payload includes decryption mode, optional
master capability, exact web-vault URL for supported environments and the last
authenticated shared-unlock feature flag. It contains no bearer/password/key.
US/EU URLs match the source region definitions; a supported self-hosted address
remains the configured base URL. Independent endpoint overrides are not added.

The account catalog decrypts and validates contexts, never treating cache header
metadata as login proof. Each participation preflight rereads context/settings,
checks password-change barriers and, for TDE, requires the actual subject/device
proof plus remembered choice. The native driver now consumes this API; GPUI
runtime ownership is pending. The feature snapshot is not the source's live
subscription; the runtime must supply current config to the driver's explicit
gate and update its selected-account generation.

Lock preserves context. Full cache/account cleanup removes it before snapshots;
password-only invalidation keeps it. Failed logout retains the open session for
retry. Context-save errors after a committed login surface as preference notices;
pending/invalid records are unusable and retained. A fresh authentication cannot
silently replace an existing UUID. Old/cache-only unlock never mints context.

Five DPAPI store groups plus a separate restart and 24 owned HTTPS cases pass
with legacy/original SDK V2 keys. Approved/connector fixtures seed typed fake keys
before the unchanged Session/profile/Sync/Desktop completion path; they are not
end-to-end approval or connector-network proofs. No GPUI input or live account
is part of checks/shared-account-result.json.

src/ipc.rs now provides the production SDK backend over the current-user Windows
pipe. The native adapter is promoted to vendor/bitwarden-native-42c8391 with its
revision, source diff, original license and source hashes. All 1,050 previous lock
packages/checksums remain; nine registry and three local packages are added for
the pinned native engine. No plaintext test-support feature is enabled.

There is one Noise client per Main/Renderer endpoint. Main resolves browser groups
excluding CLI; Renderer has no group resolver, matching the source. Native sources
come from the connection announcement, never a payload's source/originalSource.
Unknown/autofill connections are browser background endpoints as in Desktop.
This classification is not browser identity attestation. Native transport does
not accept Web origins as sender identity; the account driver still needs exact
vault-origin and permission checks. Numeric IDs route independently of the
destination's declared CLI/browser role, preserving the source send behavior.

Fourteen live comparisons execute the original TS service methods over fake
Electron callbacks, while production raw routing uses real pipes. Strict byte/
topic/endpoint parsing rejects malformed data rather than JS byte coercion;
wrappers are bounded to 1 MiB during serialization. Unsupported targets are
recoverable errors, slow receivers report lag, and host shutdown wakes receivers
and releases the pipe even with surviving backend/client clones. Browser group
IDs are sorted; native source HashMap order is not specified.

Ten WASM cases use production Host/create_peer/Noise/pipe/proxy with a typed fake
driver. Both encrypted local RPC directions and exact typed key encodings are
verified. These do not start the host in GPUI, authenticate a real account, apply
a shared key to a live vault, register a browser host or prove full lock lifecycle.
See checks/ipc-backend-result.json and VERIFICATION.md for checkpoint evidence.

The cache boundary now supports shared user keys without changing server keys.
New password logins wrap their original user key into primary cache v2. An old
v1 cache upgrades only after password authentication and full snapshot/modern
restoration, preserving exact encrypted bytes as legacy-v1 before atomic replace.
A different existing backup or pending write stops migration and retains files.
Old header serialization omits the new optional subject field, preserving v1/v2
AAD. No eager startup migration or new password/account key is generated.

A separate shared-accounts directory uses header version 3, an HMAC domain distinct
from primary v2, and AEAD-bound server/email/UUID. Its encrypted snapshot omits the
raw user key. Validated Sync identity supplies the binding; missing legacy identity
does not invent a UUID. Passwordless accounts retain no primary password cache.
Session::unlock_shared_cache authenticates the sidecar and optional v2 primary,
checks password-change barriers and restores signed modern state. A primary v1
must first pass master-password upgrade. Password reprompt continues through the
authenticated v2 primary; passwordless sessions gain no password verification.

Both snapshots' signed security versions are verified before comparing them;
the higher verified version wins before Sync time. This prevents a newer timestamp
or unsigned claimed version from selecting older crypto state. Equal versions
choose the newer Sync, including a primary save followed by failed sidecar IO.
Password-cache invalidation on successful Key Connector migration preserves the
sidecar; logout/error cleanup removes primary, sidecar, pending files and v1 backup.

checks/shared-cache-20261208 passes 19 owned HTTPS cache flows, two approved-key
password-cache cases, two actual SDK-signed ordering vectors and a production
v1 image from the prior checkpoint. The old image remains untouched and its
copied backup is byte-identical. The initial ordering regression is retained in
security-before.log; security-after.log passes. Existing 29 tests/five root gates
are recorded in checks/shared-cache-result.json. Fixtures add only owned TLS and
typed fake-state/signing helpers; no permanent tests or live account were used.
This is the key/cache boundary, not peer authorization: feature/account/origin/
TDE-trust checks, durable SDK lock callbacks and GPUI dispatch remain required.

Earlier account-settings checkpoint:

Account sharing preferences now persist in src/shared_unlock_state.rs. The two
source booleans default false; the bounded record also stores lastManualLock,
bound to canonical server/email plus UUID subject. Each read reloads disk, while
an account file lock serializes atomic read-modify-write. TDE Continue and the
device/admin/master approval actions persist the current trust choice before
the downstream operation. Unchecked disables sharing and clears allow-desktop;
checked enables sharing without granting desktop permission. Lock retains the
record; native open/restricted/password-change/expired-SSO logout removes it and
its pending write without deleting the separate DPAPI device key.

Five store groups include four executed original TS proceed-method vectors and
200 competing updates. Eighteen owned Desktop HTTPS flows verify proceed order,
storage-failure barriers and all four logout routes, including retry after a
Windows sharing violation. Existing encrypted cache/device records seed the
cleanup/Lock probes. The fixture trusts only its own TLS certificate and appends
typed fake-state constructors; production method bodies stay unchanged. Source
uses two separate preference writes; the native record commits them together.
Native timestamps reject values outside JavaScript's safe integer range. These
preferences are not a device/authentication proof. No peer Lock/Unlock callback,
shared-key cache/vault opening, live destination update or GPUI input is proved.

Earlier transport checkpoint:

Production Windows transport is now in src/native_messaging.rs and its windows
module, with harbor-vault-proxy as a separate native-host executable. It retains
the source announcement mapping, native-endian 1 MiB framing, connection IDs,
targeted replies and connected/disconnected notifications. Pipe names are scoped
to Harbor Vault, with a protected current-user-only DACL, non-inheritable handles,
remote-client rejection and exclusive first-instance binding. Malformed clients
lose their registration without taking down the listener. Both directions keep
partial-frame state while replies flow; host shutdown does not wait for browser
stdin to close.

checks/native-pipe-20261208 verifies 20 runtime groups on owned Windows pipes,
including inspection of the actual DACL. Four additional original WASM↔pinned
Rust peer cases now traverse the production proxy and named pipe: V1/V2 manual
and received Lock/Unlock, 160 KB encrypted fragmentation both ways, and native
process loss followed by session invalidation and re-handshake. The native
account driver remains a fake fixture; no app account, vault/cache, browser host
registration or GPUI shared-unlock lifecycle is connected yet. Remote rejection
is configured but was not exercised from another machine/user.

Historical isolated adapter checkpoint:

The native shared-unlock/IPC compatibility adapter now compiles and interoperates
with the original SDK WASM in 12 cases. It remains isolated under
checks/shared-native-20261208; no production dependency, Rust or executable is
changed. Thirteen owned Rust processes exchange 126 Noise frames through a
stdio fixture bridge. Native user/account driver behavior is seeded; it does
not open an application vault or prove the native-messaging host.

| Adapter change | Why / verified boundary |
|---|---|
| Gate FFI export macros on native; export native transport/Noise types | Unpublished crates expose their custom backend only to WASM/test code; native reuse needs public transport traits without enabling plaintext test-support |
| Native threading shim | Published threading 4 lacks spawn; delegate its existing types and copy the pinned native tokio::spawn wrapper unchanged |
| Native manifests/scoped lock | Omit unused WASM bindings; preserve source SDK result_unit_err allowance for its Result<(), ()> callbacks; strict adapter Clippy passes |
| Source preservation | source-diff.json tracks 11 annotated/exported source files; cryptographic, fragmentation and peer method bodies remain unchanged |

Actual Rust/WASM checks include modern COSE and legacy keys, both manual/remote
Lock/Unlock, timestamp persistence callback before Lock, destination/user/origin
denial, replay rejection before the decrypted subscriber, tampered ciphertext
rejection without consuming the valid frame nonce, 160 KB reassembly both ways,
and CryptoInvalidated plus fresh handshake after native session loss. Generic
Web-origin cases use a native serving-peer role; this is not the Desktop
destination policy, which remains Browser-only. Fake keys enter the fixture
driver through a control channel and only encrypted peer frames are inspected.
Root Cargo.lock and existing cache formats were untouched at that checkpoint.
The production transport above supersedes its stdio-only transport limitation;
the real account store/driver/cache and GPUI integration remain required work.

Shared-unlock source research now uses the installed SDK VERSION
42c83915711d555a032d577a8f6b05f1efafde8a. The older native dependency revision
is not equivalent: it lacks on_peer_state and persisted-lock hooks. Pinned
source copies/manifests are in checks/shared-unlock-20261208/upstream-sdk;
the shared-unlock crate is unpublished, so native reuse still needs a scoped
dependency adapter and original WASM interoperability proof. No production
Rust or executable changed in this research.

| Original component | Native boundary still to implement |
|---|---|
| DefaultSharedUnlockSettingsService | Two per-account disk booleans, default false, clear on logout; separate from retained TDE device proof |
| DefaultSharedUnlockPeerService | Destinations initialized before announcement; live feature/settings updates; non-shared manual hooks only; unsubscribe removed users |
| JsSharedUnlockDriver | Bound server subject/web URL, shared-source Lock/Unlock, timeout suppression and persisted last lock across reload |
| SDK shared-unlock peer | Latest timestamp wins, equal dates prefer Lock, default zero does not lock an unobserved user; persist remote/manual Lock before invoking driver |
| SDK IPC / desktop native messaging | Noise NN encryption with replay-resistant nonce/session state; native-endian bounded framing and connection-bound source forwarding |

Five actual WASM peer cases use encrypted in-memory IPC, 37 original TS
method vectors exercise settings/destinations/lifecycle/driver boundaries,
and five existing upstream Rust message tests run against current SDK types.
These are not native pipe, origin-boundary, cache, physical or browser E2E
certification. Source Noise NN accepts active MITM as outside its guarantees;
the native transport must provide isolation. Account-origin checks must remain
on both incoming and outgoing paths. Existing cache v1 is master-derived and
v2 is user-key-derived, so a native shared-key path needs explicit compatible
cache handling rather than an online-only substitute.

Fresh TDE JIT now has a native route and enrollment worker in
src/sso/tde_registration.rs. Alongside the earlier 12 SDK, 26 TS method-body and
six crypto/model contracts, 18 owned Desktop HTTPS cases and nine GPUI executions
pass. Desktop/GPUI online_account replaces the connector-only field/accessor;
both connector and no-master TDE retain an auth-only grant for online Lock/unlock.

| Source | Native mapping / status |
|---|---|
| LoginDecryptionOptionsComponent NewUser | Typed TdeRegistration route: no master password/admin approval; native additionally rejects existing account crypto |
| initializeUserCryptoForJitProvisionedAccount | Native Continue fetches org keys, completes source SDK-equivalent writes, verifies profile crypto, persists DPAPI device proof and opens the verified Session; sharing subsystem/toast parity remains open |
| RegistrationClient.post_keys_for_tde_registration | Existing Rust make_user_tde_registration matches request trees and actual account/recovery/device proofs; user_key.key_id supplies source userKeyId |
| Invite flag off | POST accounts/keys requires JSON response; recovery PUT always, device PUT only when Remember=true |
| Invite flag on | One trusted-device finish POST; optional deviceKeys, acceptOrganizationInvite; Desktop always accepts through its Noop invite binding |

Preserved source details: Remember=false still returns/stores a generated
device key, but sends no deviceKeys. Recovery is mandatory for ordinary Desktop
TDE JIT, regardless of Remember. Open-invite accept=false omits accountRecoveryKey
in the combined SDK request; this is a source contract, not a Desktop branch.
Controller rejects unexpected V1 state. Legacy recovery/device failures can
follow accepted account keys; no host state is written until SDK success.
Native setup prevents accepted-key regeneration on retry. It rechecks profile
subject/master status/empty keys after crypto generation; accepted partial writes
stay readonly until sign-in again. Remember=false preserves its scoped choice
and returned DPAPI device key, but sends no device enrollment. No offline password
cache is created. Shared-unlock participation/preferences remain required work;
the sharing subsystem is not yet implemented. Source device-key
storage swallows storage errors; existing native DPAPI storage reports them.

Set-initial-password now has a native restricted form and HTTPS workers.
New JIT creates V2 keys; TDE permission/offboarding require proof of the existing
key first. Untrusted accounts remain readonly with confirmed Log out. 21 owned
Desktop HTTPS cases and 14 actual GPUI executions pass. Source
research below remains historical evidence, supplemented by native execution.
18 SDK, 35 actual TS class-body and seven native crypto/model probes establish
new SSO JIT versus existing TDE permission/offboarding/untrusted branches.
New JIT always creates V2 state and sends modern authentication/unlock/account
keys. Both invite-flag endpoints still use a separate optional recovery PUT.
The source writes host state only after both JIT requests succeed. Existing
TDE permission wraps the old key in the legacy set-password request with
keys=null; its host MP/options/KDF writes precede optional recovery. Offboarding
wraps the old key using modern authenticationData/unlockData then logs out.
An untrusted offboarding account cannot create replacement account crypto.

Native v4 JIT factory uses its modern default KDF, which mismatches the pinned
source WASM on self-hosted. The existing registration_kdf function, executed
directly by the probe, matches source US/EU/Gov/self-hosted and lookalike-host
selection. Typed SDK generation with that explicit KDF matches source request
trees/values and unlocks its generated key. This is a pure crypto/model proof,
not a live-server or visual certification. Source
org-info errors are toasted while initialization completes; a native policy
failure must not be interpreted as permission to skip policy checks.

Existing-master Key Connector migration now stages an SSO-unlocked Session behind
the native domain/organization confirmation before exposing vault data. Executed
source contracts now establish 22 SDK V1/V2 cases and 18 original TypeScript
controller cases in checks/connector-migration-20261207. Migration wraps the
exact original encoded user key with a fresh 32-byte connector key, uploads it,
then POSTs only keyConnectorKeyWrappedUserKey to /accounts/key-connector/enroll.
A valid decoded GET key selects PUT; a successful GET with empty/malformed JSON
still selects POST. This differs from the new-account SDK registration's
status-only existence check and must not silently share that branch.
Native core4 derive_key_connector validates a password and returns its existing
master key; it is not the source SDK's current migration algorithm. Original
controller metadata changes happen after SDK success; SDK failure logs out.
Do not continue requires a leave confirmation, then organization leave and full
Sync. The source probes are supplemented by 30 owned HTTPS Desktop cases and 11
actual GPUI executions. src/sso/migration.rs holds the restricted Session;
src/key_connector/migration.rs validates organization metadata and wraps the
existing key; Desktop and GPUI callers now enter this route before normal vault
commit. The source leave warning is a real native modal with tested Escape/Enter.
Before connector mutation the existing persistent online-unlock barrier blocks
old password-cache reads; accepted migration removes the old cache and retains
only the connector authenticated grant. SDK-style failure signs out and cleans
only that account. Accepted leave followed by failed Sync retains an in-memory
Sync-only retry, avoiding a duplicate leave POST; this is an explicit native
recovery improvement over the source service which re-POSTs on action retry.
No durable key journal, atomic cross-service rollback, live organization access,
physical input or full pixel/a11y certification is claimed.

Enrolled Key Connector SSO now uses bounded HTTPS bearer GET /user-keys and the
installed v4 SDK unwrap, followed by subject/profile/crypto verification and
original-key Sync. Eligibility matches source: connector option, no master
password and an existing wrapped Key. Connector errors leave a locked retry;
identity-server revocation still follows scoped sign-out. DPAPI retains the
authenticated grant before exposing the vault, allowing online Lock/relaunch
reconnect. Encrypted PrivateKey metadata is retained/hydrated from authenticated
profile for legacy proof verification; plaintext connector/user keys are never
checkpointed. Existing password/device cache formats are unchanged. New-user
confirmation/enrollment now has native UI code and V1/V2 HTTP orchestration.
Twenty-three owned Desktop HTTPS cases and 18 GPUI executions pass with the
root lock, including guarded Escape/Close, restart, socket reset, cached-password
fallback and source-style retry. Confirmation stays bound across failed V2
submission; accepted account crypto prevents another key upload. Existing-master
migration is covered above; full physical/visual/a11y proof remains follow-up.

Admin approval uses authenticated type 2 and a separate Windows DPAPI record for
the request private key. It has no client fifteen-minute TTL, survives Back/
Cancel/Lock/logout and is checked before device trust during a later SSO Login.
Approved original-key/profile checks precede Sync and one-time cleanup. Manual
missing/denied requests are replaced. Native trust commit guards also cover
SSO restore/browser completion/OTP; failed or canceled late work cannot open data.

Authenticated SSO now shares the type-0 requester with password Login. It keeps
the SSO bearer and fetches `/auth-requests/{id}` without an access-code query or
second token exchange. Source capability flags control the other-device option;
the waiting request expires independently after fifteen minutes. Back discards
its private context while retaining authentication. Profile/refresh/subject and
original-key crypto checks still precede vault access.

Windows TDE trust uses SDK DeviceKey wrapping and only the three source request
fields. After server acceptance, DPAPI protects the device key and choice bound
to account/server/subject/device. Device keys survive Lock/logout. A fresh SSO
grant plus advertised wrapping can unlock later; missing wrapping reports lost
trust and invalid local proof is removed. Storage retry retains the accepted
package in memory without reposting. Cancel/Lock cannot restore a late session,
and native Close waits for a committed trust update. Passwordless accounts still
have no offline master-password proof. Evidence: 36 Desktop cases, seven native
flows and five static source contracts under `checks/sso-device-20261207`.

Standard AuthenticateAndUnlock requests now use the source known-device gate,
RSA-2048 SPKI/local fingerprint, a 25-character random access code and type-0 POST.
Anonymous WSS uses the actual SignalR handshake and MessagePack framing, including
the source `AuthRequestResponseRecieved` event spelling. Matching type-16 push
only triggers an unauthenticated response fetch; immutable request/key/device/time
binding and authenticated profile/private-key checks precede Sync/cache commit.
The password grant carries accessCode as password plus authRequest ID. Supported
OTP, email resend and remembered proofs use the existing native verification UI.
Private request keys and access codes remain in memory; query-bearing transport
errors have URLs removed. Resend replaces the request after twelve seconds.
Returning to Login drops delivery, private request key and access code. Reopening
creates a new request/fingerprint. The actual Desktop imports JslibServicesModule,
which binds ViewCacheService to NoopViewCacheService; the shared component's
two-minute cache comment describes extension behavior and is not a Desktop
navigation contract. No abandoned request can expire/reset the current Login form.

Only approved-key sessions add server cache v2: authenticate typed password-wrap/
KDF/identity metadata, derive the payload key from the original user key and omit
a duplicate raw key from its encrypted snapshot. Offline password proof unwraps
the key before opening the payload. Existing v1 readers/writers remain intact;
older readers reject v2. No eager migration occurs. No usable password wrapper or
HasMasterPassword=false means online-only, with an explicit notice and no fake
password proof. Item verification remains enforced. Authenticated SSO device
approval, long-lived admin requests and Windows trust are implemented. Shared
unlock, JIT/Key Connector and other OS stores remain follow-up.

Authenticated-but-locked SSO has a separate Windows DPAPI store, following
the source login strategy's token/account-state separation from vault unlock.
Only a validated grant, encrypted wrapping metadata, feature snapshot, subject
and original expiry are retained. Account/server/device bind the record;
metadata-only discovery never unseals credentials. Resume revalidates profile
subject/email and advertised keys, connector/reset status before a locked route.
Master proof, V2 validation and Sync/cache commit still use the original key.
Window close retains this record; Cancel/Lock and successful cache commit remove
it. A revoked bearer is removed and requires a fresh sign-in. The extracted
shared DPAPI primitive remains compatible with existing remembered-2FA records.
The SSO checkpoint left cache/preferences formats unchanged. Restore and Unlock refresh below
five minutes, using the source refresh-token request and Device-Type. Only
access/refresh token and lifetime change; extra key/KDF/reset response fields are
ignored. Optional absent/empty/non-string refresh tokens retain the previous
token, as in RefreshTokenResponse + TokenService. Missing expires_in uses JWT exp
only for scheduling; profile authentication remains mandatory. Native rejects
empty/non-Bearer credentials and lifetimes outside 1–86400 seconds. Rotated tokens
are protected before profile IO; invalid_grant uses shared scoped sign-out/cache
cleanup. Transient errors retain state and cancellation removes late writes.
The locked account no longer expires with its bearer. A memory-only profile-check
flag survives refresh/profile errors until every existing identity/key/reset guard
passes. Retry cannot skip that guard or reuse an old rotated token. The original
remembered-device proof stays in memory through refresh and is saved only after
cache commit; the protected checkpoint uses the same whitelist as restore.
Authenticated profile 401/403 and refresh invalid_grant share scoped sign-out.
GPUI uses its existing clear_passwords helper to return to Credentials.

In-memory wait evidence: `checks/sso-wait-20261207` (25 Desktop cases, seven GPUI
flows, six extracted source API-error cases, 77 fake HTTPS requests). The probe
injects coherent Instant/UTC/sealed deadlines, without changing the system clock.
Per-base FileLock already prevents concurrent backend access; packaged second-
instance focus/URI delivery remains pending. Requester-side approval, TDE trust, Key Connector/JIT and OS secure stores remain
open. Restart evidence: `checks/sso-restart-20261207` (21 cross-process cases,
four GPUI flows, 20 fake HTTPS requests). Refresh evidence:
`checks/sso-refresh-20261207` (26 cross-process cases, four GPUI flows, 19 actual
source-method/model cases, 57 fake HTTPS requests). Initial validated grants are
synthetic seeds; neither checkpoint proves a live IdP or physical input.

Native approval runtime verification caught operation-name reuse in the shared
window-close/cancellation paths. Login responses now use their own text, password
updates retain password text, and file operations retain file text. The native
dialog also exposed the ID-whitelist primary-label workaround. Explicit
`primary_action` now owns white label content and primary variant at 22 callers;
`action` keeps secondary body text. Using only the pinned component's label API
still rendered black in the owned capture, so label color remains explicit.

Login-request answering follows LoginApprovalDialogComponent, AuthRequestService
and PasswordlessAuthRequest. Source Desktop hashes the SPKI with SHA-256 before
fingerprint HKDF expansion; calling the installed SDK fingerprint function with
raw SPKI would produce a different phrase. Native supplies the source hash to
the SDK phrase expansion. Source Deny still encapsulates the user key and sends
`requestApproved=false`; the native wire payload preserves that behavior and
omits `masterPasswordHash`. Reviews bind account/environment and original key;
refetch never substitutes a new key under a previously displayed fingerprint.
Native expiry parses RFC3339 directly in UTC; source's mixed local/UTC Date
getters have a timezone-boundary defect, not copied into the native expiry guard.
Review is consumed before an answer attempt, including uncertain PUT outcomes.
Requester-side approval receipt and push remain pending.

TDE routing follows the source SsoComponent and LoginDecryptionOptionsComponent:
a trusted-device option takes the approval route even when a master password
exists. Only authenticated `hasMasterPassword=true` exposes Use master password.
The explicit choice keeps the same grant/key/deadline, then uses existing native
master proof and Session/Sync/cache; it does not enroll device trust. Missing
legacy decryption options retain the existing master-password compatibility path.

SSO now uses the actual source development path: web-vault SSO URL, 64-character
state/verifier, S256 challenge and localhost ports 8065–8070. The listener owns
every resolved loopback address on its chosen port; an occupied family moves the
attempt to another port. Incomplete/abandoned preconnections are not callbacks.
Code/state validation precedes a single authorization_code exchange with the
original redirect/verifier/device fields, supported OTP and source email proof.
The browser never receives a master password or verifier.

Authenticated profile email is authoritative. A validated grant then requires
master-password key decryption/V2 validation before normal Session/Sync/cache
commit; original token lifetime is preserved. SSO skips password-login identity
policy evaluation while explicit admin reset enters the existing restricted
password-change route. Successful Windows remembered proof uses the authenticated
email/server/device binding. GPUI provides browser wait/reopen/Cancel, OTP/provider
selection/resend/remember and empty master unlock, with shared cancellation and
input entity replacement on exit. This completes the existing-master-password
development path; TDE/Key Connector/JIT, discovery,
packaged URI delivery and organization vaults remain part of the broader goal.

Identity/2FA policy and admin reset now enter the native restricted password-change
route. Token/key validation precedes a profile/policy-only Sync; no cipher
hydration or account cache is allowed. `password_change.rs` owns the ephemeral
grant; Desktop/GPUI handle current/new/confirm/hint, source strength/breach
warnings, No/Back, applicable policy and logout. Actual TS request/service/API
methods and SDK crypto match native POST password and admin PUT temporary-password
payloads; both rewrap the existing user key. A successful response enters Updated
before cleanup, so retry cannot send another update. A per-account non-secret
marker blocks old saved-cache unlock across restart until online normal login or
logout. Cancellation before commit sends no update.

PM27060 auth salt and PM31088 update salt use one config snapshot independently.
Auth material follows ECMAScript normalization; SDK unlock retains its own salt
normalization. New caches authenticate an `ecmascript` discriminator; old caches
keep their earlier derivation without eager rewrite or silent fallback. Thirty
public Desktop flows, 278 fake HTTPS requests and 160 actual SDK eligibility
cases pass, including V2/2FA/admin, changed KDF, BOM/NEL, source warnings,
transport/cleanup failures, old cache compatibility and new online/offline unlock.
Live-server, physical input, pixel and accessibility parity remain unverified.

Desktop invitation scope was checked against actual DI, not just shared code:
Desktop ServicesModule imports JslibServicesModule and has no invite override;
the binding is NoopOrganizationInviteService. DefaultRegistrationFinishService
omits web-only invite fields. Direct/open invite acceptance is web-only in this
source checkout. Native personal Signup keeps rejecting those parameters before
IO; organization vault, SSO and password-change behavior remain Desktop work.

Manual Signup Back now replaces password/confirmation/hint/link input entities
when returning to Start, so the previous pasted proof and its undo state cannot
reappear after editing email. The actual native callback reproduced the old
retained input before the one-line fix. After-fix native checks confirm reset,
warning No preserving the verified password form, and Cancel discarding a late
worker proof. This verifies programmatic GPUI/controller transitions, not
physical keyboard/pointer or visual/accessibility parity. Evidence is retained
in `checks/signup-reset-20261207`; no live account or finish request was used.

Native personal verification links now enter through `--server` plus
`--signup-link` as well as the existing masked field. `SignupLaunch` validates
the original HTTPS route against an explicitly selected environment before IO,
retains a redacted parsed `VerificationLink`, and moves it through native entry
to Desktop/GPUI worker without reparsing the proof. Initial account restoration
is suppressed for this launch. The retained egui binary rejects this command.
Twenty-nine parser cases and actual native valid/expired/foreign launches passed
on an isolated desktop with four fake HTTPS requests. CLI arguments themselves
remain visible to local process inspection; no argv confidentiality is claimed.
Source Desktop's `bitwarden://` dispatch is SSO/Duo/import, not a Signup route;
Windows GPUI 0.2.2 only stores its URL callback and has no dispatch caller.
No custom protocol, default HTTPS browser or Bitwarden association was changed.
OS packaging/association, actual platform URL delivery and other protocol flows
remain pending in the complete reconstruction goal.

Personal Signup now has memory-only state in `src/signup.rs`, Desktop entry
points and native GPUI cards in `src/gpui_signup.rs`. Start loads server settings;
CheckEmail accepts an environment-bound masked link; Password reuses source
validation/strength/breach checks. Three source warning dialogs capture the
assessed form until Yes/No. Expired links have a typed error and page. Created
is committed before automatic controlled Login, so a Login failure cannot
repeat registration. Existing 2FA, V2 Sync and authenticated offline cache are
reused. Lock/cancel clears proof, captured credentials and UI undo state.
Evidence: `checks/signup-flow-20261207`, 50 fake HTTPS requests, independent
source SDK key opening/rejection, and seven isolated native card/modal smoke
stages. Manual link entry is an interim handoff: OS protocol/URL delivery,
organization invites/policies, live accounts and pixel/keyboard/a11y checks
remain required. Older stage descriptions below retain their verification
limits; this section is the current personal Signup implementation state.

Signup preflight now maps ServerConfigResponse/ServerSettingsResponse and the
password input form to `registration::Settings` / `validate_password_form`.
Desktop exposes settings and environment-bound personal email-link verification.
The HIBP helper preserves the source prefix-only padded request, with explicit
HTTP/size/parse failures. Registration.finish reuses the form checks, including
hint-not-equal-to-password. GPUI Signup routes are connected through the memory-only Flow; OS callback delivery remains pending.
`registration::password_strength` resolves the source meter's 256 UTF-16-unit
semantics through an opt-in vendored zxcvbn entry point, ordered/deduplicated
source email context and JavaScript repeat/date/sequence matching. Scoring
formulas and dictionaries are reused. The SDK's original 100-character/native
entry point is preserved. Actual source zxcvbn 4.4.2 matches the new native API
on 130 cases, including Unicode and matching edge cases. Warning dialogs and Signup state/cards/worker are connected; no production JS runtime is introduced.

`v2_crypto` now ports the pinned SDK CipherBlobV1 sealed container for all eight
item types, using published core/crypto 4.0 for signed account-state verification,
XAES user-key wrapping and DataEnvelope cryptography. Source vault 4.0 is not a
published crate; the schema is a minimal local port from SDK commit
`42c83915711d555a032d577a8f6b05f1efafde8a`, checked against the actual
`@bitwarden/sdk-internal@0.2.0-main.1277` WASM artifact. Production has no JS sidecar.
Fresh item keys use source AES-CBC/HMAC, fresh CEKs and the VaultItem namespace;
existing item keys can be reused. The authenticated blob type is authoritative.
Plaintext containers and parsed schema secrets are cleared on drop and Debug is
redacted. Authenticated unknown fields are preserved by the generic blob resealer
and personal writes. Organization Save converts through the source typed schema
and drops unknown blob content as the original SDK does; it no longer calls that
resealer as its final write path.

The personal-vault pipeline now verifies V2 state before Login/Sync and rechecks
it on cache unlock. `server_blob` opens authenticated data into an encrypted-field
projection for the shared native read/search/custom-field/history/editor/export
paths. Writes reseal a blob, remove obsolete fields and supply encryptedFor and
the verified encryptedByKeyId. Existing item keys remain stable for attachments
and local data; clone uses a fresh key and strips attachments/passkeys. Legacy
field ciphers inside a V2 account upgrade on save; User-key fallback remains
valid without breaking attachments. Optional modern metadata lives inside the
existing authenticated cache envelope; legacy snapshots omit it and are not
rewritten. Older readers reject V2 snapshots rather than misreading modern keys.

Source golden/HTTPS checks cover all eight personal types, create/clone/export,
offline cache/restart, reprompt and hidden/read-only gates. No live account or
new GPUI pixel/a11y audit is certified. Organizations, restricted PAM projection,
key rotation, modern 2FA-specific differential and Signup UI remain incomplete.
Codec errors never fall back to empty legacy fields. Native metadata parsing uses
strict standard-base64 public-key validation; source atob tolerates more padding
and whitespace variants; the source metadata edge differential is still pending.
No real-account data was migrated.

Native password login now uses the source identity password-prelogin protocol.
`DefaultPasswordPreloginService` / its API/model classes map to
`password_prelogin::fetch`; the selected flag and salt travel with the derived
proof for one attempt, rather than rereading configuration during a challenge.
The source default `pm-27060-password-prelogin-from-sdk=false` ignores the server
salt. Its SDK path uses the supplied salt, falls back to normalized email for
null/missing salt, and preserves an empty salt. API BaseResponse spelling/null
precedence and SDK typed parsing are kept distinct. Salt metadata is preserved
verbatim; `server::derive` now trims/lowercases it at the derivation boundary,
matching LegacyCompatKeyService/SDK. Password bytes remain unchanged.

Nested UserDecryptionOptions.MasterPasswordUnlock supplies an independent KDF,
salt and encrypted user key. Malformed/tampered nested data cannot use a valid
top-level Key as fallback. PendingLogin therefore retains the password in a
Zeroizing memory-only field until completion/cancellation/expiry, matching the
source requirement; Debug redacts it and no password is serialized. Source
modern KDF minimums apply to prelogin/unlock, with existing native upper bounds.
The existing flat legacy compatibility path retains its old cost contract.

Authenticated cache header.kdf optionally retains kdfSalt when it differs from
email. Cache open and reprompt derive from that same authentication salt/KDF,
independently from the user-key unlock parameters. Existing email-derived headers
and schema version remain unchanged; there is no migration rewrite. Salt metadata
is authenticated even when a tampered spelling derives the same normalized key.
An old binary cannot unlock entries whose auth key differs from email derivation;
it must retain those bytes. No plaintext password or automatic cache fallback is
introduced.

Deliberate compatibility behavior: only modern-prelogin HTTP 404/405 uses the old
flat API endpoint. Config fetch/HTTP/JSON failure is logged and uses the source
default without a persisted config cache; malformed selected flag values fail.
Feature-flag overrides and the original config/RxJS cache lifetime are not ported.
The new bounded metadata limit is 1 MiB and salt is at most 1024 bytes. Pinned SDK
prelogin panics for Argon2 parallelism zero; native rejects that malformed input
before deriving/posting credentials. The original performance decorators were
removed only in the disposable source-method evaluator. No source repository was
changed. V2 signed-state/blob/Sync/write support and full Signup UI still remain
incomplete; a V2 account key is rejected before Sync or cache commit.

Evidence: checks/password-prelogin-result.json; 24 curated inputs (23 executed
source model/service/SDK cases plus one observed SDK panic), 12 pinned SDK master
vectors, 5 actual source normalization cases, and 9 fake-HTTPS direct/challenge/
cache/reprompt flows. These are native service probes, not a new GPUI visual audit
or live account verification.

Registration now has a native service stage. `AccountApiService` start/click map
to `registration::start` / `Registration::verify_email`; the source finish service
maps to `Registration::finish`, with locked/no-challenge Desktop guards. Empty
name becomes null; email/name remain verbatim; consent is explicit. Start accepts
null/204 or a bounded token, binding that token to its server/email in memory.
No source web-only invite fields or legacy key fields are substituted. Public
Bitwarden core/crypto/identity SDK 4.0 helpers create V2 XAES keys, RSA key pairs,
ML-DSA44 signatures, security version 2, and typed unlock/authentication models.
Crypto generation ends before the HTTP request; default SDK memory hardening is
retained. No JavaScript runtime or custom crypto is introduced in production.

The pinned WASM SDK (0.2.0-main.1277, commit 42c8391) chooses PBKDF2/600000 for
self-hosted/Gov and Argon2id 6/32MiB/4 for bitwarden.com/eu hosts/subdomains.
Published Rust SDK 4.0 instead defaults nongovernment accounts to Argon2id. The
native service preserves the observed source environment selection through the
public SDK state/key/derive helpers, rather than changing the source KDF or
pretending that a self-hosted server is a government deployment. Eleven host
cases cover this adapter, including spoofed suffix, port and path cases.

Native boundaries additionally cap name at 1024 bytes, password at 4096 bytes,
proof at 16 KiB and replies at 64 KiB, and reject control characters in proofs.
Password minimum/hint maximum use source UTF-16 lengths (12/50). HTTP errors do
not expose reply bodies; redirects are refused. The email regex matches Angular
21.2.17 on the disposable source cases. These service checks do not replace the
pending password strength/breach/policy UI checks.

The Signup UI, registration-disabled gate, region marketing defaults, deep-link
dispatch, source expired-link screen, modern-account Login/Sync, automatic login
and organization/invite workflows remain incomplete. Existing native Login is
still legacy-key oriented. Registration is not exposed as a working GPUI flow
until that complete round trip is implemented. Verification is recorded under
`checks/registration-service-20261207` and `checks/registration-service-result.json`;
all traffic used owned fake HTTPS, with no live account/email.

Native Password hint follows the source component/API: email-only unauthenticated
POST, source success text and Login route, Cancel and retained error form. Native
adds bounded/control-safe email input and keeps entered hint email in memory on
return; original full-router remembered-email rehydration remains unverified.
Two-step recovery uses the source system-browser handoff to the selected web vault
/#/recover-2fa without credentials; no desktop recovery API is substituted. The
first native Login no longer exposes the initial Authenticator field; legacy
backend/egui optional OTP remains. Single-line auth Enter is consumed after the
component PressEnter event to prevent IME newline insertion; unlocked input behavior
is preserved. Native registration UI/auto-login and org invite flows remain pending.

Password sign-in now continues through new-device email OTP, resend and Authenticator/Email/YubiKey OTP
with memory-only zeroizing proof and a fixed five-minute challenge deadline. The
accepted token ends that timer before full Sync; a separate cancellation/commit
gate prevents abandoned workers publishing a session. Token/key/Sync must finish
before account caching. Mandatory reset, Key Connector, unsupported providers/SSO
and non-Bearer token types are rejected; their user flows remain unimplemented.
Email 2FA auto-sends once per attempt, supports Resend, and retains delivery errors
for retry. Advertised Authenticator/Email/YubiKey methods use source priority (YubiKey,
Authenticator, Email) and chooser order (Email, Authenticator, YubiKey). Switching
clears code/undo without extending TTL. YubiKey provider 3 uses a masked native
input and trimmed case-preserving code; GPUI Enter dispatch submits once. Legacy
login gives a YubiKey continuation message when challenged and keeps its initial
optional code scoped to Authenticator. No raw USB/NFC/hardware parity is claimed.
Windows remember-device now follows explicit OTP > stored provider 5 > empty,
with the source unchecked 30-day choice and method-reset behavior. The server
governs expiry. Source token reply casing is preserved; nonempty 400 providers
clear remembered proof before routing. A separate bounded DPAPI file survives
logout, is bound to the Windows user/account/server/device, and is saved after
authenticated cache commit. Source stores an email-only global disk record; native
isolation is deliberate to preserve environment boundaries. No vault/cache schema
change. Read errors report and continue manual verification; save errors report
without discarding authenticated success. Other-OS secure stores, recovery and
other providers remain unsupported. Source provider/email
methods and request models supplement classifier/base/password models; HTTPS crypto/cache and isolated native
worker evidence are recorded in VERIFICATION.md. No live email/account or full
Angular/runtime/physical/pixel/a11y claim.

Periodic personal server sync follows the desktop's actual two-stage cadence:
MessagingMain schedules checks every five minutes; AppComponent permits a revision
check after six hours since last successful Sync. DefaultSyncService's numeric
revision comparison avoids full reads when unchanged and refreshes last_sync.
Manual Sync remains forced. last_sync is optional and authenticated inside the
account cache; legacy reads remain read-only and obtain a full read when eligible.

GPUI defers editors/dialogs/folder popovers/SSH approvals/other workers and reuses
the existing worker/Lock path. It preserves idle and user status, including the
common selection-reconciliation path. Failed reads retain snapshot/time; failed
cache saves restore in-memory last_sync and retain prior encrypted bytes, while a
successfully decoded memory snapshot can already be newer as with manual Sync.
Negative account revision triggers scoped sign-out; cleanup failure still locks.
No push notification transport, offline write queue, modern-crypto migration,
simultaneous unlocked sessions or live-account verification is claimed. Source
virtual-clock cases, trusted HTTPS loopback protocol and native evidence are in
VERIFICATION.md. Clock/CA adapters exist only in removed verification drivers;
production HTTPS validation and the user's running app remain unchanged.

Personal server export now uses cached authenticated policy evaluation and fresh
master verification for JSON, CSV and password-protected JSON. It reads full raw
fields with account/per-cipher keys, keeps real folder/item IDs and exports all
eight supported legacy personal kinds, custom fields, passkeys and history. UI
snapshots and item grants are not used as export authorization. Policy types
5/10 deny; type 15/gated rows are omitted with counts. Old caches default Unknown
until Sync verifies policy. Protected export follows the account KDF; local
PBKDF2 defaults remain 600000. Remote Import is still disabled.

Evidence: 970 actual pinned-SDK/source policy cases; actual SDK decrypt and source
view/export models plus JSON/CSV builders for eight-kind encrypted fixtures;
public cached-account auth/policy/rollback/no-cache-write checks; native GPUI
Unlock and three export workers on an isolated desktop. SDK also opens the native
protected outputs, including account Argon2id. Native save picker is synthetic;
physical keyboard, pixels/a11y, full original runtime/live Sync are unverified.
Native retains authenticated snapshot order instead of the original caller's
locale sort. Unsupported sealed/blob cipher decoding and account-restricted/ZIP/
organization export remain work; native errors before creating an incomplete
file when such unsupported personal content would be exported.

Username preferences: extended the typed generator account settings to v2 while
retaining read-only v1 compatibility. Persist only source public configuration:
algorithm/root selection, word flags, Plus email and Catch-all domain/type. Keep
Password/Passphrase selection independent. Account email/domain defaults follow
the actual source adjusters; transient draft website/output are excluded. Draft
generation does not change standalone navigation. Migration/core/native lifecycle
evidence and physical keyboard/visual/a11y gaps are in VERIFICATION.md. No forwarder
tokens or alias-service calls were added in that preferences change. Encrypted
generator-history storage is now implemented separately; see below.

Passport/DriversLicense: personal types 8/7 with all 13/11 encrypted string fields,
source form/view order, sensitive/Copy flags and name/location subtitles. Both
renderers use shared transient date parts/drafts: empty or complete, four-digit
year, source day/leap/year-0–99 rules, raw preservation until edit and canonical
padding after edit. Partial date state participates in GPUI dirty checks and is
validated before Save. Source writeValue does not range-validate untouched imported
dates; this behavior is preserved. Invalid display dates return visible field errors.
Controls bound numeric edits to source 2/4-character limits; an imported overlength
day/year is capped on its first edit. English display has chrono calendar bounds;
extreme imported dates and exact blur/touched/locale/event/a11y parity remain pending.
No cache/envelope migration, dependency or permanent test cases were added.

Table subtitle follow-up: native rows now consume the actual table formatter behavior,
not only each model's subTitle getter. The source table supplies i18n, which changes
BankAccount to translated type plus masked account suffix. Card brand/last four or
five and Identity first/last use the source UTF-16 and whitespace behavior. Both
renderers guard subtitles with existing can_reveal before formatting. GPUI retains
56px virtualization, per-line truncation and one item focus stop. Supported SSH keys
derive their fingerprint; errors remain visible. Login FIDO fallback metadata and
other SSH formats remain pending broader ports; no storage fields were added.

BankAccount port: cipher type 6, ten camelCase encrypted fields, bankName subtitle,
source order/labels/account types and ASCII numeric PIN in forms. The shared typed
record drives both native renderers; GPUI reuses independent masked editor eyes.
Personal sync/save/clone reuse authenticated cipher helpers and existing permission
guards. Unknown fields and hidden ciphertext are preserved. Existing envelope
versions remain unchanged; pre-BankAccount enum readers fail rather than drop it.
Source form/view/domain/enums are indexed as S-bank-account. No organization,
event-collection or live-server parity claim. Runtime evidence: VERIFICATION.md.

Protected-item master-password reprompt now uses the source confirmation dialog,
title/description, autofocus, eye suffix and OK/Cancel. Enter submits from the
password input only, so a focused eye button keeps its native Enter/Space action.
Escape uses stable dialog focus during the existing asynchronous proof. Empty input
is required locally; submit/failure/cancel/Lock replace credentials and reset masking.
Cancel still revokes a late proof, and dirty hidden drafts retain discard/keep guards.
Dialog opening is deferred and other navigation/Settings/SSH dialogs are blocked
while it is active. Existing core item isolation and hidden/read-only checks remain.
This covers master-password proof for personal server items; local policy controls,
SSO/no-master-password proof, batch/delete eye controls and full a11y remain pending.

The Windows GPUI window now remembers normal screen x/y/width/height and maximized
state plus monitor identity/work-area origin on an accepted close in harbor.window-
settings, separately from the vault. Subsequent launches restore that monitor and
relative geometry, including an intentionally chosen primary display. Forced monitor-2
placement was removed from GPUI and egui at the user's request; first launch keeps
the OS default. A disconnected display or unreachable titlebar falls back to a fitted
window on primary. Minimized
close captures normal bounds and does not relaunch minimized. Dirty-draft close
refusal does not save geometry. Invalid/pending records are retained and reported;
forced process termination is not an accepted close. This is the user's extension,
not a claim of exact original Desktop window-management parity. Egui has no new
geometry persistence; only its old forced-monitor call was removed.

Item editor Password, TOTP and sensitive Card/Identity fields now share the same
native 32px eye suffix as authentication, matching source login-details-section,
card-details-section and identity components. Typed targets resolve the actual
input; activation rechecks unlocked/busy/source permissions and clone eligibility.
Old unloaded server TOTP keys remain unavailable. Toggle changes only masking,
uses the existing per-editor reveal set and never changes the item draft. Opening
another editor resets all reveal state. Batch/delete eye controls and
full platform accessibility remain pending.

Authentication master-password and local confirmation fields now have independent
suffix eye buttons using the source click-to-toggle behavior (login component and
password-input-toggle.directive). They preserve input values while toggling and
use the normal focusable native Button, 32px targets and stable Toggle visibility
tooltips, matching the source directive's state-independent label. Busy
authentication disables both input and toggle. Existing credential reset replaces
the input entities and resets visibility, including mode/account changes, submit,
failure and Lock. This does not add unsupported login methods or item-field toggles;
native accessibility-platform parity remains unverified.

Security now exposes numeric session timeout for local vaults: source Immediately,
1/5/15/30 minutes, 1/4 hours and Custom whole hours/minutes. Valid changes persist
immediately in a bounded atomic harbor.session-settings file; invalid Custom input
retains the last accepted timeout. Missing settings keep the existing five-minute
native default without writing a file. Numeric expiry now follows the source
VaultTimeoutService focus rule: an active view does not auto-lock, and an inactive
view locks once its idle duration reaches the accepted timeout. Manual Lock remains.
Server controls stay unavailable at five minutes until organization policy handling
is implemented; no stored local setting is applied to a server account. Never,
OS lock/sleep/idle/restart modes, Logout and policy-aware remote configuration are
still required for full session-timeout parity. Source: key-management-ui/session-
timeout inputs/settings/service and common/key-management/vault-timeout service.

Account preferences now includes the source Minimize when copying to clipboard
checkbox (default off). settings-dialog.component.html/ts saves the per-user local
desktop setting; DesktopCopyListenerService sends minimizeOnCopy and messaging.main
minimizes the window only when enabled. Native clipboard::Options adds that flag
to the existing bounded account preferences, preserving Delay APIs and atomic writes.
Old entries read false without rewriting; false is omitted on write. Enabled entries
are rejected by old strict readers, protecting the flag from silent overwrite.
Every GPUI Copy entry point now passes its Window to the shared helper, which writes
and owns the clipboard value before minimizing. Clearing/expiry/Lock do not minimize.
Save failures keep both prior settings; this is window minimization, not tray hiding
or locking. Source/user-visible behavior and verification scope are in VERIFICATION.md.

Desktop Settings now opens as a deferred native dialog over the existing page and
selection, with Security / Account preferences / App preferences tabs matching
settings-dialog.component.html. Session/storage information lives under Security,
clipboard delay under Account preferences, SSH and window information under App
preferences. The installed TabBar uses an owned keyboard focus wrapper for arrows,
Home/End and Space/Enter; Escape closes a select first, then Settings. Close and Lock
drop dialog state without editing the underlying item. Preferences still save
immediately; result/error text is shown inside the dialog. A bounded panel scroll
keeps tabs and Close reachable at minimum size. Dirty drafts block Settings and
pending SSH requests wait until Settings closes. PIN/biometrics/theme/language/
background/autotype settings remain unimplemented; this is not full Settings parity.

Desktop settings-dialog Clear clipboard now maps to clipboard::Delay with the
source seven choices and five-minute default. GPUI Account preferences persists
the selection immediately into a bounded, validated, atomic harbor.clipboard-settings
file, separate from the vault and startup preferences. Identities use the existing
local or canonical server/email portable account keys; settings survive Lock/sign-out
like the source clearOn:[] value, and are not synchronized to another device.
All GPUI Copy paths (Login, structured fields, SSH, TOTP, notes and Generator) use
one OwnedCopy deadline. The existing 100 ms timer checks monotonic expiry, forgets
the old value and clears only an exact clipboard text match. A fresh Copy replaces
the previous deadline; setting changes affect future copies. Lock/exit retain
ownership-safe clearing. The source is settings-dialog.component.ts/html,
autofill-settings.service.ts and platform/services/system.service.ts. This is not
an OS clipboard-history purge or browser integration; egui remains a reference.
URI Default now displays Default (Base domain), matching Desktop's source fallback.
No Browser-only global URI settings control was added to the Desktop page.

Login URI arrays now map to optional vault::LoginUri rows plus the legacy primary
string. The GPUI form has numbered inputs, Add/Remove and Move up/down buttons in
a bounded row scroll area; Add/reorder/remove focuses and reveals the target. Match
values (including unknown integers) are preserved. Each row now has Show/Hide match
detection and the source-ordered seven choices; unknown values get a keep-current
choice. Starts with and Regular expression warn on a changed selection, with the
source risk text, Continue/Cancel and the help link. Cancel/Escape restores the
accepted draft value; Continue changes only that row's draft. Lock closes and clears
pending confirmation; Save remains separate. Selection callbacks use row entity
identity so reorder does not retarget changes. Global default setting display and
desktop app pairing remain pending. Read details and Search use
all rows. Generator uses the first non-desktopapp URL from the current ordered draft.
Untouched legacy inputs retain None and do not become dirty or migrate on read.
Updated reference UI and DesktopVault saves/clones keep primary edits in sync with
the first row without dropping others. Server/cache loads decrypt every row; old
cache arrays/revisions are rebuilt from authenticated raw data in memory. Full-list
encoding preserves unknown row metadata by source index, rejects duplicate/stale
origins and changed item revisions, and refreshes encrypted base64 SHA256 checksums
as in the [SDK LoginUriView](https://github.com/bitwarden/sdk-internal/blob/main/crates/bitwarden-vault/src/cipher/login.rs).
Cloning rekeys source metadata before encoding rows; hidden passwords are retained.
Legacy callers passing None still update only primary and retain raw extra rows.

Local v1 remains readable and legacy-only writes remain v1. Typed URI lists use v2
with the version-specific AES-GCM AAD, so pre-feature writers reject data they would
otherwise drop on save; header downgrade fails authentication. No read-time rewrite
or KDF change occurs. This URI feature supersedes older local-envelope notes below.
Prepared encrypted bodies/cache/clone/error probes, native edits/Generator/search/
Save/Discard and v1/v2 compatibility evidence are in VERIFICATION.md. Live remote
HTTP and full accessibility/source drag-and-drop parity were not verified.

EmailRandomizer.generate website-name / EmailCalculator.concatenate now map to
UsernameOptions::WebsiteCatchall. It extracts the full hostname from the current
Login URL-list snapshot, keeps source Unicode/subdomains/IP representation,
removes userinfo/port/path for recognized URLs and uses the original website input
when hostname extraction fails. Concatenation strips one leading @ from domain,
without trimming it; empty context/domain disables native Copy/Use. This is distinct
from Random Catch-all's preserved leading-@ double-@ behavior. No random draw or
network occurs in website generation. A disposable panic-on-random source passed.
The hostname helper follows Utils.getHostname and pinned tldts 7.6.0 behavior, with
119 differential cases covering source specs and edge examples; attribution is
assets/licenses/tldts.txt. It does not port tldts's performance fast paths or PSL
lookup. Exotic malformed URI equivalence beyond these cases is not certified.
Native catches desktopapp:// case-insensitively at the form boundary. Source can
select the first non-desktop URI from multiple entries, including current native
row edits. Random/Website name radios have owned roving focus,
Space/Enter/arrows/Home/End handlers because the installed Radio is mouse-only.
Closing/Lock drops the URL snapshot; Lock resets mode, and standalone never reuses
another draft's context. Native/context/Save evidence is in VERIFICATION.md.

DesktopCredentialGenerationService / CredentialGeneratorDialogComponent now map to
native Login Generate actions and a scoped modal using the shared Generator UI.
GeneratorDialogBody renders after the owner view, avoiding Root dialog-builder
reentrant borrowing. Password callers allow Password/Passphrase; username callers
allow only Username. Use requires a nonempty valid result and current field/draft
permission; existing draft IDs are checked again. Username generation needs edit
permission, password generation also needs sensitive access; clones retain clone
permission checks. Only the target InputState changes, generated passwords stay
masked and focus returns there. Cancel/Escape/overlay close do not patch the draft;
Lock closes the modal and drops draft/output. Use never saves; normal item Save
persists it. Settings persist per account and restore after Unlock. Native adds an
explicit Cancel button; global match defaults and policy remain pending. Generator
history is implemented separately below. Evidence maps source selected/canceled results and nonempty patch guards
to native Cancel/Use/invalid/Save/reopen flows in VERIFICATION.md; no permanent tests.

Username generation maps UsernameRandomizer.generate to generator::username with
typed RandomWord/PlusAddress/Catchall requests. RandomWord picks one bundled EFF
word, optionally capitalizes its initial and appends exactly four independently
drawn digits. EmailRandomizer's random modes append eight lowercase letters/digits
from the source alphabet. The existing regex dependency is now direct to preserve
SUBADDRESS_PARSER's unanchored matching, greedy existing-tag extension and JavaScript
dot line exclusions. Malformed plus-address input passes through unchanged; empty
catch-all becomes an empty native output/disabled Copy (source returns null).
The source catch-all leading-@ double-@ quirk is deliberately retained. No trimming,
mailbox validation or alias provisioning is added. Native Type/word flags/email/
domain regenerate and clear owned clipboard values; Blur preserves whole emails
and domains. Lock resets in-memory controls; Unlock restores saved account options.
Authenticated email/domain defaults and durable settings/history are implemented;
forwarded services remain pending. Primary-URL website
context and Login dialog integration are covered above. Disposable checks map the source email-randomizer
examples and regex to 23 plus/7 catch-all inputs and 100 word property cases;
native UI evidence and final gates are in VERIFICATION.md. No permanent tests.

GPUI Generator now has source Password/Passphrase settings instead of four length
presets. Defaults are 14 characters (upper/lower/digits, minimum one digit) or six
EFF words joined by a hyphen. Password classes use the source ASCII sets, minimum
digits/special 0–9, exclude ambiguous glyphs when selected, and expand length for
required classes. Turning off every class restores upper/lower as source constraints
do. Numeric commits normalize to source personal bounds; malformed intermediate
input clears output and disables Copy. Passphrase supports 3–20 words, empty/single
separator, initial capitalization and one digit on one randomly chosen word.
The installed rand OS RNG and unbiased gen_range/SliceRandom handle draws/shuffle;
typed core APIs reject invalid requests. All 7776 bundled EFF words match source in
order, with official EFF attribution. The native separator uses one Unicode scalar,
where source constraints count UTF-16 units; native also rejects control separators.
Changes regenerate in memory and clear owned clipboard values. Copy and Lock use the
existing ownership check; Lock/account switch reset controls/output. Public settings
and encrypted generator history are now implemented separately; no automatic vault
item or live service is introduced. The egui reference keeps its old generator.
Enterprise policy and original
runtime/colorized-password/accessibility comparisons remain full goal work.

Selected Add to folder follows reprompt → destination selector → Save.
It accepts known/full personal and organization non-Trash items, including archived/read-only items,
without treating personal folder membership as private-field editing. Selection is
frozen by IDs (maximum 500); missing/duplicate/restricted/Trash targets fail before IO.
The selector uses the current folder ID catalog with searchable full names and ID
suffixes for duplicates. It defaults to No folder, not Keep; stale destinations fail.
Local moves use one transactional save/rollback; server sends one PUT /ciphers/move
with ids/folderId, syncs/caches and verifies every membership. No per-item cipher save
or private-field re-encryption occurs. Failure/incomplete sync retains the selection
with an error and no automatic replay. Shared batch focus/Cancel/Lock and secret
lifetime handling apply. Owned HTTPS and GPUI now verify full org folder moves;
PAM rows, legacy keyless attachment migration, physical input and live-account acceptance remain pending.

Personal selection now also supports batch Trash, Restore and permanent Delete.
Typed lifecycle preflight checks unique max-500 existing targets, personal/full data,
known reprompt policy, lifecycle and the specific delete/restore permission. The
batch proof always starts fresh, even after a drawer grant; no temporary grant is
retained. Local changes use one rollback-capable commit. Server uses one bulk request
and sync/cache verification; HTTP errors or incomplete sync remain errors without
automatic per-item writes or replay. Archive flags and private payloads are retained.
The same modal now handles archive and lifecycle actions: Trash/Delete reprompt then
named confirmation; Restore/Unarchive optional reprompt then direct execution. Cancel
and Lock drop transient passwords. Enter/Escape are owned by the batch focus context,
which restores focus after password replacement and ignores actions while busy.
Native local Trash/Restore/Delete, hidden selection and minimum window were checked;
protected synthetic cached Trash verified wrong-password/Enter/Escape/fresh reopening.
No native remote mutation was performed. Original bulk Delete labels are expressed
as Move to Trash in the native UI; permanent deletion stays explicit. Full organization
and source table keyboard/accessibility parity remain pending.

The vault item viewport now uses installed GPUI uniform_list with source 56px rows.
Filtered indices resolve to the current snapshot; row controls keep item IDs, full
filtered counts and batch eligibility remain outside the viewport. Route/Lock reset
the retained scroll handle. Name overflow is clipped with a full-name tooltip, other
cells truncate, and row checkbox targets are 32px tall. Empty states remain separate.
Disposable instrumentation on an owned 501-note native vault recorded at most 11
rows per requested range, including reaching index 500 with the batch footer visible.
Selection/filter/drawer/dirty/Cancel and minimum-window checks passed on monitor 2.
This proves bounded row construction for this fixture, not general latency or full
keyboard/screen-reader parity. Native timing probes are not a controlled benchmark.

The GPUI item table now has ID-based row selection independent of its drawer and
folder chip. It follows source's 500-item cap and restricted-item gate, keeps hidden
selections during search, scopes header toggling to visible selectable rows and
clears the whole selection when the cap is spent. Category/folder route/Lock reset
selection; snapshots drop missing or no-longer-selectable IDs. The footer reserves
space beneath the scrolling rows and shows count/Clear plus eligible actions.

Personal bulk Archive requires an all-active non-Trash selection and known premium
for server accounts. Protected batches use fresh master-password verification,
followed by named/count Archive confirmation; actual save revalidates the password
and every target. Unarchive requires all archived non-Trash targets, works after
premium ends and uses reprompt without an additional confirmation. The native modal
changes body between verification/confirmation instead of opening a second source
dialog. Password input entities are replaced and the short-lived zeroizing batch
secret drops on Cancel/Lock or moves into the worker for the write. Drawer proofs
are not reused, and temporary server per-item grants clear on every preflight exit.

Local batches preflight unique IDs and commit once, rolling memory back on save
failure. Server batches preflight every existing single-item archive gate, then one
PUT /ciphers/archive or /ciphers/unarchive {ids}, one sync/cache and verification of
every target state. Metadata/private ciphertext is not re-encoded by the action.
HTTP failure/unconfirmed sync stays an error with selection retained and no replay.
Existing agent/passkey lifecycle gates remain; archived SSH keys leave the key list.

Owned native fixtures verified local archive/unarchive, hidden targets, Escape,
selection reset, Tab/Space, restricted rows and protected verification→confirmation→
Cancel/Lock on monitor 2. A 501-row fixture verified 500 selected, disabled last row,
cap-trigger clear of hidden rows and reselecting after clear. SendKeys screenshots
were stale during the large-input check; explicit WM_CHAR to the owned window was
used to settle/check that query. The subsequent bounded-viewport check is recorded
above; no general input-latency parity is claimed. Organization actions, source full table keyboard/accessibility and live HTTPS remain gaps.

Personal child-folder cards now use the source three-row responsive grid. Columns
are floor((gridWidth+12)/252), clamped to 1–3, with three before the first measurement.
Width is measured from the grid's actual bounds, including the effect of an open
drawer. Equal-width tracks show 3/6/9 cards initially; Show all appends the rest to
the same grid and Show less collapses them. Expansion survives resize and resets
when the ordered child IDs change. The section can still collapse independently.

Cards have a folder icon tile, own name, optional direct-child count, trailing subtree
active-item count and chevron. Names stay inside the track with a full-path tooltip.
Installed Button uses an intrinsic-width label container, so card content gets a
definite width derived from the measured track. An explicit 88px card height keeps
grid rows stable with clipped overflow. Folder/right-chevron SVGs are small native
assets, not external network resources. The page scrolls past overflow cards to a
minimum-height item table instead of a fixed 210px card scrollbar.

Native Button wrappers supply stable per-render focus targets for card/section/
overflow actions, while inner buttons leave the Tab order. Enter/Space activate;
expansion focuses the first newly revealed card during prepaint and requests its
visibility. Show less and section collapse return focus to their visible trigger;
shrinking a collapsed grid moves focus from a newly hidden card to overflow. Existing
route/dirty/worker guards remain. No browser-style modified-click/new-tab navigation
or platform link/expanded-state accessibility parity is claimed.

Native draft-guard checks exposed a pre-existing phantom selection: Cancel/Discard
of a new unsaved item closed its editor but left the draft ID selected, showing an
empty drawer. These exits now reconcile selection and clear obsolete draft errors.
Existing matching item selections remain open. Read-only checks kept identical
encrypted vault bytes. Original columns computed-body comparison passed 1,668
cases; native 1/2/3-column, overflow/focus/resize/page-scroll and draft regression
checks ran on monitor 2. This does not establish full source runtime/pixel parity.

My folders management now matches source multiple root-row selection and bulk
Delete. Selection is independent of the item filter chip and remains checked across
search. Select/Clear all covers the visible root rows, preserving hidden selections;
Clear selection clears the whole set. The footer reserves its own space below the
scrolling table, shows the total selected count and opens a frozen ID/name snapshot
with named single/plural confirmation. Root snapshot reconciliation retains only
current root IDs, and route changes/Lock clear selection. Selecting a parent row
never selects its children. Native header uses an All/Some button and row checkboxes;
full source table keyboard/range selection and accessibility parity are not claimed.

Local folder batches preflight all identities then unfile exact item memberships in
one transactional encrypted save, preserving items, secrets, Archive/Trash and
unselected child paths. The server uses source DELETE /folders {ids} for multiple
folders, retains bodyless DELETE /folders/{id} for one, then syncs/caches and checks
both folder metadata absence and cipher unfiling. Duplicate/stale/invalid IDs fail
before a request. An acknowledged request with failed/unconfirmed sync stays an error;
there is no automatic replay or fallback to individual deletes. Source folder
actions do not require cipher edit/reveal/reprompt grants; server authority remains.

Add/Edit folder parent search now uses installed SearchableVec as the item selector
does. Its clickable label focuses the select; self/descendant exclusions and retained
missing parent behavior are unchanged. Native search/Enter created an empty nested
folder; bulk deletion of its grandparent preserved both it and its parent. Verified
on monitor 2 at standard/minimum window sizes with disposable data, plus local
rollback and synthetic HTTP/sync/cache evidence. No schema or real-account writes.

Every GPUI personal item form now uses a labeled searchable Folder select whose
value is an account-scoped ID, matching the source folderId control. New items
inherit the exact folder route; edit and clone inherit source membership. No folder
is explicit null, including when moving out of an unavailable folder. Empty-name
folders remain selectable. Duplicate display names include their full ID as a native
clarity extension; the source labels only the name. A change between equal-name IDs
is dirty. An unchanged orphan ID is retained through Keep current (native extension).
Stale selections are rejected before a write; errors retain drafts. Local identities
remain exact full names and use the existing transactional encrypted save. No schema
or KDF change. Legacy egui/name-based APIs still require unique existing server names.

Installed gpui-component Vec delegates do not filter, even with searchable(true).
The item selector uses its existing SearchableVec delegate. Native search/Enter,
local route prefill/move/clone and duplicate-ID dirty guard were checked on monitor 2;
synthetic core/loopback/cache checks cover explicit IDs, orphan retention and access
gates. These do not establish live Bitwarden HTTPS interoperability or full UI parity.

The My folders chip now presents a collapsible path tree with option search and
subtree counts. A parent checkbox selects its own ID and all descendants; clicking
a fully selected parent clears that set, while a mixed parent selects the rest.
Unrelated values and source append order are retained. Expansion never changes
selection. Search keeps matches plus ancestors and forces visible branches open;
parent activation still uses the entire subtree, including search-hidden children.
No folder is pinned first; unnamed folders stay absent from the chip as in source.
The exact-ID OR predicate remains unchanged: cascading is done by adding IDs.

Option counts receive rows matching every other filter, including current exact
folder route, category and item search. They ignore this chip's own selection and
do not apply an extra active-only gate, so Archive/Trash counts work. The management
page reuses count propagation while retaining its separate active-only input.
Clear now keeps the menu open as in source; Escape restores table Search focus.
Expansion/query persist across closing and snapshot rebuilds on the same route,
and reset on route navigation or Lock. A stale selected ID remains removable as an
Unavailable folder row rather than silently broadening the table.

Native tree rows use focusable GPUI Buttons and drawn checkbox indicators for the
three states, with state tooltips. Installed Checkbox supports only a boolean.
Tab/Space activation is checked; source roving Arrow/Home/End/* tree navigation,
virtualization, native accessibility role/state mapping and full pixel parity are
not claimed. No schema, API or credential-access behavior changes.

My folders now uses the source path-tree insertion rules. Missing parents collapse
into a joined node name; duplicate names remain distinct identities and descendants
attach to the first matching sibling. Unnamed folders stay flat at the end. The
native implementation uses flat indices and iterative traversal rather than recursive
calls, including count propagation and ancestor resolution. Root rows and immediate
child cards count active items across their subtrees; the table in a folder matches
only its exact ID. Breadcrumb names use the source own-name rule, while an orphan's
root row retains its joined path. Unknown routes stay unavailable and never widen
to All items. Snapshot construction owns tree data; navigation does not write it.

Folder links open child cards and a direct-item table, with header Edit/Delete/Add
folder. Add folder preselects the folder in view as parent. Local name-ID rename
follows the new route name; successful deletion returns to My folders. Dirty drafts
guard cards/crumbs and Lock clears route/chip state. Cards have a collapse control
and responsive three-row overflow with Show all/less and page scrolling.
Chip options now use nested labels and exact OR membership after subtree expansion.
New-item folder prefill and exact duplicate-name assignment are implemented below.
Full locale collation remains pending; sorting is deterministic, not Intl.Collator.

GPUI My folders has a management page with search, subtree active-item counts,
Add/Edit name + parent, and named Delete confirmation. Local Contents adds an
optional default-empty folders catalog so empty folders survive reopen; existing
item full names remain valid identities and local duplicate names are rejected.
Older readers accept the new field, but an older writer can drop the empty-folder
catalog; populated folder names remain on items. Envelope/KDF versions are unchanged.
Rename updates exact local memberships; delete unfiles all matching items, including
Archive/Trash, without changing secrets/lifecycle. Descendant paths are untouched.
Both use one atomic save and existing rollback on failure. Agent exports omit catalog.

Server folder operations use source name-only encrypted POST /folders and PUT
/folders/{id}, or bodyless DELETE /folders/{id}. ID/current-name checks precede
requests; sync/cache and expected name/deletion/unfiling checks precede success.
No cipher update/delete is issued by folder operations. An acknowledged request
followed by failed sync remains uncertain and the UI asks to sync before retrying.
The UI retains failed folder drafts, blocks duplicate requests, and Lock drops the
dialog/session; it cannot undo an in-flight server request. Source VFO1 leaf/parent
rules are used, with missing parent paths retained for existing folders. The native
parent selector allows reselecting that retained path and now filters through the
installed SearchableVec delegate. Root folder bulk delete is implemented above. egui keeps its reference item editor but has no new folder CRUD UI.

The native table now includes the source My folders multi-select chip. Selected
IDs are ORed, then intersected with the existing category and metadata query.
No folder is pinned first and Clear selection removes the filter. Server options
come from authenticated folder metadata, including empty folders and duplicate
names; raw folderId determines membership, never the displayed name. An orphan
ID is not unfiled. Local folders use their exact full names as identities. The
snapshot stays available during workers; Lock clears it and selected IDs. Removed
selected folders remain unavailable until explicitly cleared, avoiding a silent
broader result. No encrypted schema changes or write operations are introduced.
The filter chip now uses the shared tree and other-filter-aware option counts.
Organization scopes remain pending.
egui remains a reference renderer and has no new folder chip.

Native runtime found Popover dismiss does not restore focus; a closed popover can
leave a focused handle outside the rendered dispatch tree. Closing My folders now
focuses Search. The vault-window keyboard subscription intercepts only exact Ctrl+L
(macOS Cmd+L) before dispatch and stops propagation after Lock, replacing the former
unresolved/no-focus fallback. Other keystrokes continue normally; action handlers
remain available. Windows popup/search/no-focus runtime is checked; macOS is not.

Personal Archive is now an additive serde-default Item::archived flag with a native
sidebar, badge, named confirmation and direct Unarchive. Active scopes hide archived
items; Archive hides Trash; restoring an archived Trash item returns it to Archive.
Local changes use existing encrypted save/rollback. Server uses the source's PUT
/ciphers/archive or /ciphers/unarchive with {ids}, then sync/cache and expected-state
verification. Archive requires known personal premium; Unarchive remains available
after it ends. Edit/viewPassword flags are separate user-field permissions; current
reprompt and supported personal-state gates remain. Partial/organization policy and
premium from organization are still gaps, rather than authorization bypasses.

Sync maps raw archivedDate/isArchived. Cached unlock hydrates that state from the
authenticated raw cipher before display/export, including older snapshots whose
typed Item had no archive flag. Encrypted envelope/KDF versions are unchanged.
Older applications can lose newly added Item metadata when rewriting a file; use
the updated application to preserve Archive. Personal archived Clone now starts
active and server cloning removes archive metadata under a fresh item key.

Normal metadata form saves retain archive while premium exists. After it ends, the
native form labels Unarchive and save and sends archivedDate=null with metadata;
favorite and other mutations retain archive. Both renderers use the explicit edit
backend path, while the egui reference only adds Archive filtering/read behavior,
not new Archive/Unarchive action UI. Archived SSH keys are excluded in export,
agent list/sign and final pending-sign validation; passkey assertions are denied.
This does not certify OS provider, autotype or event-log parity.

GPUI's Empty trash header action confirms the exact loaded personal Trash snapshot,
including items hidden by search. It uses the source bulk-delete count/Cancel flow
and [SDK bulk endpoint](https://raw.githubusercontent.com/bitwarden/sdk-internal/main/crates/bitwarden-api-api/src/apis/ciphers_api.rs):
one DELETE /ciphers with {ids}, no organizationId or purge endpoint. Local deletion
uses one encrypted save, preserving every item on failed persistence. Snapshot
membership and unique IDs are checked again at the backend boundary. Every target
must pass lifecycle permission/path/Trash checks before any network IO.

For multiple reprompt items, a fresh masked master password is checked once against
the account cache, then scoped per-item proofs are used only during batch preflight.
All proofs are cleared on error or success before the request; they do not become
drawer/agent grants. Wrong password or a denied item stops the entire request.
After an acknowledged request the existing sync/cache path runs, and any confirmed
ID still present causes an error instead of success. Remote partial mutation or an
acknowledged deletion cannot be undone by UI cancellation or a failed follow-up sync.
Newly trashed server items not in the snapshot are never silently added to the request.

This native shortcut does not yet implement source row-checkbox multi-selection,
bulk actions in other scopes, organization/admin deletion or distributed revision
leases. Unsupported/unloaded items remain outside this loaded personal scope.
The egui reference retains single-item lifecycle actions only.

Personal Trash items now have Delete permanently with a native confirmation naming
the item and explaining it cannot be restored. Cancel/Escape do not start a worker;
Lock closes the dialog and clears its target. Confirmation rechecks current target
and availability, clears owned clipboard and uses the existing background/session
pipeline. The backend rechecks Trash/access/delete permission before IO. Local
removal uses encrypted save with in-memory rollback on failure. Server uses DELETE
/ciphers/{id}, accepts a 204 without requiring Content-Length, then syncs and persists
the refreshed cache before reporting success. A failed sync after server acknowledgement
does not undo deletion on the server; the error retains the sync-before-retry advice.

Delete and Restore now honor their explicit boolean permission flags independently
of Edit. Unknown/missing flags in a present permissions object deny that action;
legacy personal ciphers without that object retain the existing edit fallback.
Unsupported partial/organization and unverified/unknown reprompt states are denied.
Hidden private values do not deny an otherwise permitted lifecycle action. Both
native renderers use the corresponding restore/trash gate; only GPUI adds the
permanent-delete dialog. Empty Trash uses its own state rather than an add-item
instruction; search no-results remains separate. Local automatic 30-day purge,
personal batch row selection/archive actions are implemented above; organization policy and live-server validation remain gaps.

Login TOTP now has a masked native authenticator field with Show/Hide and a read
drawer with grouped current code, seconds remaining and Copy. Copy recomputes at
click time with current access; Lock uses the existing owned-clipboard cleanup.
Server use requires profile.premium=true from sync plus current sensitive access;
unknown/old-cache entitlement is denied until sync. Local vaults have no subscription
gate. Organization-derived entitlements, QR capture and automatic copy are not ported.

The optional zeroizing Item::totp defaults to None for old files/caches. None leaves
existing raw server seed ciphertext unchanged on metadata edits; a loaded empty
string explicitly clears it. Hidden fields remain absent and partial edits preserve
their ciphertext. Sync/save/clone use the actual item key. Cache premium defaults to
false; the encrypted envelope version and KDF are unchanged. Older application
versions that reject unknown snapshot fields cannot read newly written snapshots.

The independent ring-HMAC implementation follows the SDK's Base32 character
filtering, case-insensitive URI parsing, last duplicate parameter, fallback algorithm,
period clamp and digits clamp, plus SHA1/SHA256/SHA512 and Steam. Zero complete
decoded bytes and oversized keys produce sanitized errors instead of generating a
code with an empty key. Ten-digit arithmetic uses u64 to avoid the source's u32
power overflow; zero digits retain the source's single zero output. The countdown
uses the same integer second as generation instead of rounding milliseconds forward.
These are explicit boundary differences; no seed is rewritten or normalized in storage.
Reference: [SDK TOTP source](https://sdk-api-docs.bitwarden.com/src/bitwarden_vault/totp.rs.html)
and the local S-totp-form/view/countdown files in docs/2-architecture.md.

GPUI discovers saved personal accounts in the background from bounded cache
metadata, showing email with the US/EU/self-hosted server. Discovery streams past
encrypted payloads without decoding or authenticating them; actual Unlock still
checks the account-scoped password and AEAD. Invalid metadata is reported while
valid entries remain usable. Selecting an account prefills readonly identity and
routes the primary action to local Unlock; online sign-in requires its separate
action. Switch accounts honors dirty drafts, then uses Lock to clear the previous
session, approvals and owned clipboard. Sign out removes only the active cache and
refreshes the catalog. Startup identity is stored in harbor.preferences only after
a successful open, or after Sign out resolves a remaining known account/local vault.
The 8 KiB, versioned metadata file contains no credentials. Writes use a pending
file and preserve invalid/unsupported settings; failures are notices and do not
turn a successful unlock into authentication failure. Relaunch restores a locked
route, never a decrypted session. Keyboard/input-change subscriptions and explicit
choices cancel startup restoration; stale discovery results cannot resolve the route.
The fallback order is the catalog's email/server order, not source sorted-user order.
Simultaneous unlocked sessions, source account-limit/avatar/order behavior and full
startup/SSO/TDE parity remain gaps. A completed authentication worker may already have
saved identity/cache metadata when its UI session is subsequently cancelled; it is
still locked by the existing cancellation path.

SSH drawers now follow the source private/public/fingerprint field order, readonly
private display with reveal, clipboard import and per-field Copy. New native SSH
drafts auto-generate Ed25519; only validated unencrypted OpenSSH Ed25519 clipboard
imports replace the draft. Invalid/unsupported/encrypted import keeps the previous
key and reports an error. Imported private material is never logged.
New keys are standard OpenSSH private keys following
[PROTOCOL.key](https://github.com/openssh/openssh-portable/blob/master/PROTOCOL.key),
verified by the installed ssh-keygen. Existing ed25519:seed strings remain readable
and unchanged, with the existing raw Copy behavior; no automatic migration occurs.
Public comments still use the item name, preserving Harbor's earlier convention.
Encrypted/RSA/ECDSA import, original SDK normalization and exact pixel parity remain
unimplemented. The retained egui editor keeps its earlier paste workflow.

GPUI personal Clone opens a source-authorized, independent draft; opening/canceling
does not write. Save rechecks source access/type/lifecycle, creates a new item and
leaves the original unchanged. Server cloning rekeys the full raw cipher with a
fresh account-wrapped item key, preserving extra URIs, TOTP, custom and unknown
fields; numeric-version cipher strings that cannot be authenticated/rekeyed cause
an explicit error before HTTP. Attachments, FIDO2 credentials and server identity/
revision metadata are excluded. Opaque non-cipher values remain unchanged.
Reprompt remains bound to the source and is checked while rendering the draft.
Personal read-only items can be cloned when readable, matching source authorization;
hidden/restricted/explicitly clone-denied items cannot. Org policy and OS
provider cloning remain outside the supported personal backend; egui reference has
no Clone action. Actual server mutation and release-client interoperability still
require a nonproduction account.

Secure notes follow the source's common item details and additional-options Notes,
without empty Login credential controls or a fabricated password placeholder.
GPUI notes use a five-row multiline input and Copy notes with current item access
and owned-clipboard cleanup. The shared input helper no longer overrides multiline
height with 40px. Nonempty username/private/URI values on older local notes remain
explicit Legacy controls; this compatibility extension performs no conversion or
deletion. Server secureNote type/notes encryption and unknown raw fields are unchanged.

Source reference: `E:/bitwarden-clients/apps/desktop`, plus the shared auth/vault
libraries it calls. This slice connects real personal-vault flows to GPUI; it does
not port all of Bitwarden Desktop. Source headers and licensing remain authoritative
in the original repository. No original brand assets or Electron/Angular code are bundled.

Visual reference: the official Bitwarden design update and local shared component
tokens, layout, authentication card and vault table. Both renderers now share
`src/design.rs` and embedded Inter (SIL OFL). GPUI tools include password generation,
settings information, About and SSH approval. See
[screen inventory and deliberate layout differences](docs/9-design.md).

## API mapping

| Original source / behavior | Rust equivalent |
|---|---|
| LoginDetails authenticator field, LoginCredentials verification code and TotpCountdown | Item::totp; server apply_sync/encode_item; DesktopVault::verification_code; GPUI totp_editor/totp_details |
| SDK generate_totp / Totp::from_str and derive_otp | totp::generate with ring HMAC, explicit caller timestamp and documented boundary differences |
| app-routing.module.ts + shared redirect.guard.ts: Login / Lock / Vault | VaultUi::auth, unlock, poll and lock; vault opens only after successful core authentication |
| shared login.component.ts: environment/password/challenge gate | DesktopVault start/complete/select/resend/cancel → PendingLogin → shared Session completion (US/EU/HTTPS self-hosted, new-device OTP and Authenticator/Email/YubiKey); legacy connect/login success preserved |
| vault-v3/vault.component.ts + shared models/filter-function.ts | desktop::Filter::matches; favorites/type/trash subset, original order retained |
| VaultComponent addCipher/editCipher and form result | VaultUi::begin_edit / Editor / DesktopVault::save_item |
| VaultComponent dirtyInput/wantsToSaveChanges/openDialog | Editor::dirty; block navigation/close, Save or explicit Cancel → Discard/Keep editing |
| VaultComponent passwordReprompt/copyPassword + permission flags | Session::permits_unprompted_access / permits_edit; protected values withheld and access blocked |
| VaultComponent item actions | DesktopVault::toggle_favorite / toggle_trash |
| app.component.ts syncVault | DesktopVault::sync through existing server backend in a background worker |
| app.component.ts lockVault/logOut + clipboard.main.ts before-quit | VaultUi::lock / clear_clipboard; clear only the explicitly copied value if clipboard still matches |
| autofill/services/ssh-agent.service.ts + approve-ssh-request.ts/html | VaultUi::poll_ssh / answer_approval and native Dialog; existing agent transport, Ed25519 generation and public-key export |
| libs/vault/src/cipher-form/components/card-details-section and identity; cipher-view card/identity sections | structured::{Card,Identity,Details}; grouped native editors and field-level reveal/copy |
| CardView::getCardBrandByPatterns and normalizeExpiryYearFormat | Card::brand_for and normalize_year(input,current_year); UI supplies chrono local year |
| CardView::expiration and CreditCardNumberPipe::transform | Card::expiration / format_number; Details::display_value preserves separate raw copy |
| IdentityView::fullName / fullAddressPart2 and ViewIdentitySections::addressFields | Identity::full_name / address_fields; read-only metadata in Details::view_fields |
| Native local-file extension (no original standalone local-file mode) | DesktopVault::open_local / vault::{create,load,save}; existing format and file lock preserved |

The core is shared through src/lib.rs. egui uses the same existing modules; the GPUI
sample-only path has been replaced. No new protocol implementation or crypto scheme.

Normal `harbor-vault` startup and the `harbor-vault-gpui` compatibility alias now
dispatch to GPUI through native_entry.rs. Cargo enables the existing GPUI feature
by default. The former main implementation is preserved in egui_reference.rs and
available explicitly as harbor-vault-egui. Legacy demo/screenshot flags retain
their isolated reference behavior in-process; diagnostic flags run before vault IO.
OS arguments are parsed once in launch.rs and the pipe diagnostic receives a typed
PipeCheck. Incomplete/unknown/conflicting flags now fail instead of being ignored.

## Test mapping

Original: `libs/vault/src/models/filter-function.spec.ts`. Five cases translated
one-to-one into tests/desktop.rs before the controller implementation:

| Original case | Rust test |
|---|---|
| generic cipher: true when no filter applied | create_filter_should_return_true_when_no_filter_is_applied |
| favorite cipher: true for favorites | favorite_cipher_should_return_true_when_filtering_for_favorites |
| favorite cipher: false for trash | favorite_cipher_should_return_false_when_filtering_for_trash |
| deleted cipher: true for trash | deleted_cipher_should_return_true_when_filtering_for_trash |
| deleted cipher: false when type not specified | deleted_cipher_should_return_false_when_type_is_not_specified |

Three characterization tests cover the native storage extension: persisted CRUD
and lock/reopen including wrong password; invalid/failed save rollback with retained
pending data; password confirmation and refusal to overwrite an existing vault or
open a second writer. A ninth case checks eligible SSH keys and public-only export;
the cached-session test also excludes hidden/reprompt keys after a drawer grant.
The original eight tests are retained because five map to original cases
and three cover actual encrypted persistence; all live in one integration test file.
Existing server diagnostics also check missing/unknown reprompt and visibility/edit
permissions. No real account or production mutation is used for verification.

## Deliberate differences and preserved behavior

- Structured values use an optional serde-default Item::details. Existing encrypted
  envelope versions stay unchanged, and missing details remain legacy private
  strings; ambiguous colon/newline text is never auto-parsed or discarded. Current
  server sync builds typed fields. An old cached item's raw cipher remains intact
  during metadata edits; sync before editing its structured values.
- Six card and eighteen identity fields match the source keys. Native forms use
  brand/month/title choices and grouped personal/identification/contact fields.
  Source brand matching order, Mastercard formatting requirement and expiry-year
  normalization are retained. The year is normalized on Save; the Angular source
  normalizes on valueChanges. Event-log collection is not ported.
- Read drawers now follow Identity fullName/addressFields, Card expiration and the
  original credit-card-number pipe. Grouped numbers are display-only; copying still
  uses the raw number. Address copy uses the current component's newline-based
  addressFields, not the separate fullAddressForCopy getter. Empty identity groups
  are omitted; the card brand heading remains even for an empty card.
- The ten original credit-card-number pipe cases share one table-driven Rust test
  in tests/structured.rs, following the user's test-sprawl rule. Additional cases
  characterize full-name/address composition, missing city/postal dashes and expiry
  placeholders. A throwaway probe compared 92 outputs directly with the original
  TypeScript pipe/getters, rather than a reimplemented JavaScript approximation.
- Native typed fields canonicalize absent optional strings as empty. A blank month
  is treated as absent (as the source SDK serializes empty strings), so a year-only
  card shows __ / year. JavaScript-only undefined/empty distinctions and exotic BOM
  whitespace are not modeled separately. Source oddities such as three spaces for
  an all-nonnumeric formatted card number are retained; an absent raw number is hidden.
- Typed fields are zeroizing; the existing conservative private-value gate redacts
  all structured values on denied viewPassword or unverified reprompt. Partial edits
  preserve raw ciphertext, unknown fields and per-item keys. This does not certify
  organization-derived permissions against a live account.
- tests/structured.rs characterizes source brand/expiry behavior and typed multiline
  round-trip. tests/desktop.rs adds legacy-plus-typed encrypted reopen. Two server
  tests exercise per-field encryption/per-item keys, unknown-field retention and
  hidden/reprompt partial edits. No additional test files duplicate these units.

- Native GPUI replaces Angular/Electron routing, services and IPC. Existing Rust
  crypto, HTTPS and portable-file code is reused. Native form controls come from
  gpui-component 0.5.1, compatible with GPUI 0.2.2; optional WebView is disabled.
- The user's startup requirement overrides OS-selected placement: both native
  Windows entry points center on DISPLAY2's physical working area, independent of
  enumeration order, with primary-monitor fallback when that device is absent.
- Server Lock clears memory and retains an authenticated encrypted snapshot;
  explicit Unlock saved vault uses the same endpoint/email and master password
  without network. Sign out confirms removal of that account's cache/pending file;
  it does not revoke a server token. A fresh online Login must complete challenges
  and sync before creating cache material. No automatic failed-Login fallback.
- Cache files use Harbor's own versioned AES-GCM envelope, not Bitwarden's storage
  schema. Account KDF settings are retained, metadata is authenticated and the key
  is purpose-separated. This adds files without changing existing harbor.vault.
- Desktop `shouldReprompt`/`passwordReprompt` and PasswordRepromptComponent's
  proof-of-decryption map to a worker KDF check against the in-memory cache key.
  A grant belongs to one item's drawer; selection, sync, Lock and cache restore
  clear it. Cancel discards even a late worker grant. Unknown policies remain
  blocked; no-master-password/SSO bypass is not enabled for unsupported auth types.
- Both UIs consume Session::display_contents. Password-hidden items expose their
  allowed metadata, disable private-value controls and preserve the original
  ciphertext during partial edits. Session::prepare_save checks current access and
  edit or the corresponding delete/restore permission before IO. Archive is a user
  field with its own current-access/entitlement check. The SSH
  agent only receives items with unprompted private-value permission and never
  inherits a drawer grant; protected SSH signing remains a separate pending flow.
- Search is a trimmed, case-insensitive substring over name/username/URL/folder;
  Bitwarden's full search language, ranking and search policy are not ported.
- Favorites/active scopes exclude trash and archive. Trash contains only deleted
  items, including archived ones. Filtering retains source order. GPUI provides
  confirmed permanent deletion/Empty trash and Archive/Unarchive as described above.
- Failed local saves restore displayed data and retain encrypted .pending data;
  drafts remain open on failure. Existing files are loaded, never recreated over.
- The 5-minute timeout is Harbor Vault's existing setting, not a claim of matching
  every original timeout policy. Ctrl/Cmd+L locks immediately. Password/OTP input
  entities are replaced after submission/lock so their undo history is not reused.
  GPUI has a window-scoped no-focus shortcut fallback because its view action
  dispatcher cannot resolve bindings without a focused node. Focused controls and
  dialogs keep the existing action handler; the fallback only handles unresolved
  lock chords when no node is focused. macOS Cmd+L remains runtime-unverified.
- IO runs outside the UI thread. Lock/cancel immediately hides UI data and discards
  late results; a request already sent can still finish. Sync before retrying an
  ambiguous remote write. Clipboard cleanup preserves content the user changed.
- GPUI starts the shared SSH transport only after an explicit Settings toggle.
  Its native dialog shows key name/fingerprint, payload digest and host binding;
  it focuses the window and offers Approve once/Decline. Bounded requests expire
  after 60 seconds. Worker transitions, Lock, disable and close clear shared keys
  and reject pending requests; core generation checks still run before signing.
  The toggle is session-only. Forwarding, process identity, remembered approvals,
  other key algorithms and SSH-triggered unlock remain unsupported.
- GPUI does not start OS passkey providers, SSO, organization scopes,
  import/export or background sync. Saved-account selection/switching now uses a
  single unlocked personal session. GPUI is the default; egui remains
  an explicit reference/preview entry point.
- UI strings/text shaping and allocator/OS copies are not a promise of forensic
  memory erasure. Existing Item/Contents and worker credentials retain zeroize use.

## Verification

Current commands and observed results are recorded in VERIFICATION.md. Build success
does not establish original-runtime parity, accessibility or live-server compatibility.
The five original filter tests and three persistence tests pass. A temporary Bun
assertion probe matched 160 filter results against the original TypeScript body.
Native Windows UI checks also exercised disposable create/save/lock/reopen,
draft preservation, favorites and trash/restore; screenshots are in shots/gpui-port-*.
# Existing custom-field detail view

Source: `libs/vault/src/cipher-view/custom-fields/custom-fields-v2.component.ts/html`,
`libs/common/src/vault/enums/field-type.enum.ts`, `linked-id-type.enum.ts`,
`models/domain/field.ts`, Login/Card/Identity `linkedFieldOption` decorators and
Desktop English locale. `src/custom_fields.rs` maps wire types 0/1/2/3 to
Text/Hidden/Boolean/Linked. Only exact `"true"` checks a Boolean. Linked view uses
the translated property label (27 mappings), never its value; unknown/wrong-kind
IDs display empty. Unknown types remain in raw encrypted records with a notice.

`Session::custom_fields` decrypts on read after item proof; password-restricted
Hidden values never reach the view, while Text/Boolean remain available. Missing
values are not copyable; malformed known ciphertext is an explicit error. No
local schema change: editing/local custom fields remain pending. Native buttons
replace the web suffix icons; org event collection,
full a11y and exact pixel/runtime parity are not yet ported. GPUI uses its owned
clipboard/delay/minimize path; egui retains its existing direct clipboard path.

# Advanced query parser foundation

Ported the locked Lunr 2.3.9 default query grammar into typed Rust clauses for the
eleven source fields, with UTF-16 error spans and source defaults/escaping/presence/
wildcard/fuzzy/boost behavior. Service-level lowercase/NFD remains outside this
parser. Exact oracle comparison passed 6,326 inputs; error Debug is redacted and
query/error buffers zeroize. MIT license is retained in licenses/lunr.txt. This is
the grammar stage of the full port. The native index core now accepts extracted
Text/Array fields, uses source field boosts/BM25 precision, UTF-16 wildcard/fuzzy
token sets (including transpositions), presence and stable ranked results.
1,092 queries in eight corpora matched locked Lunr result order and scores.
Text/graph/vector storage zeroizes; there is no serialized index; backend caches are described below.
Deliberate resource difference: fuzzy construction/intersection returns SearchError
after 1,000,000 work steps, and rejects nonfinite/greater-than-limit edit distance;
source work is unbounded. The limit is explicit rather than a truncated result.
GPUI/reference now route normalized `>` expressions to this index. Category/exact
folder/selected-folder scope precedes ranking; table, folder counts and selection
use one fallible row path per operation. Current authoritative local/server records
provide permitted custom names/Text values, attachment filenames and raw organization
ID. Hidden/Boolean/Linked values are never decrypted for search. Server SSH subtitle
uses encrypted keyFingerprint and Login fallback uses the first FIDO2 userName;
neither requires porting its secret key material into the index. Basic FIDO2 fallback
is still pending. Advanced URI extraction adds hostname, host:port, port and processed
path; regex preserves original text, unlike basic hostname-only search.

Backend-owned zeroizing indexes now serve two ordered-ID scopes with LRU eviction
and the latest normalized query/results, avoiding rebuild/search on every render.
Local commit/Lock and server proof/request/sync clear indexes; UI workers clear
before transfer, and account/session drop wipes caches. Reference local/remote
routes use the same ownership rules. Session.data is read-only outside the crate
through data(), with both reference readers migrated. Busy remote data is not
treated as a local indexing source. The 100ms debounce is ported as described
below. Native syntax/projection/resource errors keep the search
controls/selection and show an error; source catches parser errors as empty results.
21 projections and 126 queries matched the source extractor/Lunr oracle across three
proof phases. Same-count local edits, Lock/reopen, seven native cases and final
gates passed; no new permanent tests. EgUI runtime, live-server/original-app runtime,
full organization sync, large-vault performance and full keyboard/a11y are not certified.
Cache validation additionally passes reuse/loader-count/LRU/ordered/equal-count
subset/error/zeroize cases, the 126-query source oracle, same-count edits and same-ID
account switches. Native proof 0/1/0 and Lock/reopen 0 pass. Synthetic debug 1,000
record measurements: 45.407ms uncached, 36.217ms cold cache, 6.603ms total for 100
warm calls with no projection. These exclude server decryption/native rendering.
Deliberate difference: source account/org count/latest-revision heuristic is replaced
with ordered input IDs and explicit invalidation, so a new equal-count subset does
not inherit another scope's index/ranking. See VERIFICATION.md for evidence/limits.

# Basic-search term foundation

Ported the basic SearchService AND-term pipeline: lowercase/NFD then strip only
U+0300–036F, ECMAScript whitespace (including BOM and excluding NEL), notes and
ID prefix >=8 UTF-16 units. Reuses locked ICU normalizer 2.4.0; query/normalized
targets zeroize. GPUI retains a parsed query per input change; Lock/folder route
clear it. Filter categories precede matching, and folder scopes still follow it.
The egui reference list shares the matcher but has not been run for this slice.

The follow-up replaces full-URL/folder targets with source Login hostname targets,
skips regex mode 4 and uses the English source threshold of two UTF-16 units or any
Han/Hiragana/Katakana/Hangul. App language is currently English only; no inactive
locale setting was added. Folder filtering stays in the existing scope selector.
`search_hostname.rs` ports tldts-core 7.6.0 extraction/validation and its frozen
Unicode IP mappings; MIT attribution is in `licenses/tldts-core.txt`. No IDNA/IPv4
canonicalization is applied to the returned name, matching tldts. URI userinfo,
path/query and regex strings are excluded. Typed subtitle targets now load lazily
through `Query::matches`' fallible loader after the renderer's existing reveal/proof
gate. Card/Identity/Passport/License/SSH reuse mapped subtitles; Bank uses its raw
bankName getter, as the basic search utility has no i18n service. Generic structured
username and legacy Note label are retired from search. Formatting errors propagate
with item context; table/folder counts show a recoverable error without partial
results, preserve selection and retain the search controls. The reference list
shares this Result path, compile checked only. Retired Filter::matches wrapper;
sidebar counts and five unchanged category assertions now use matches_category.
Basic/table FIDO2 username fallback is now implemented as described below; other real app locales remain open. Advanced Lunr
is enabled as described above; native index caching/performance still differs.
No full-search parity claim.

# Login FIDO2 subtitle fallback and protected URI display copies

Source LoginView.subTitle uses username unless null/empty, otherwise only the first
FIDO2 credential userName. A shared server decoder now serves advanced projection
and guarded login_subtitle(), with Desktop/GPUI/reference basic search and table
adapters. Normal/whitespace usernames win, later credentials are ignored, missing/
null names are empty, malformed metadata/decrypt failures propagate. Only userName
is decrypted; private keys/handles are not read. No Item/schema/URI ciphertext change.
45 getter cases and 468 source basic query pairs pass over three proof phases,
with all 126 prior advanced queries unchanged. Local/type/closed/lazy boundaries pass.

Verification also found protected display copies retained uris after clearing uri,
so basic hostname search matched before proof and after revocation. Redaction now
zeroizes/clears the URI vector in Session.display_contents; before/verified/revoked
changes true/true/true → false/true/false. The existing reprompt test covers URI rows.
Native FIDO-name and hostname queries both pass 0/1/0/0 through proof/close/reopen;
Unicode and metadata-error/name-recovery paths pass with unchanged snapshots.
Full providers, egui runtime, original/live app and remaining locales stay open.

# Search debounce

Desktop source debounceTime(100) then distinctUntilChanged now maps to an owned
GPUI Task replaced per input. Editable text updates immediately, applied/parsed
query and selection update only after settling. A current-input/open-session guard
prevents stale completion; Lock/folder reset cancels the task and zeroizes the
applied query, while ordinary category navigation preserves search. Reference egui
uses applied text/deadline and requests repaint at the remaining interval; Lock
clears both text states and deadline. No new dependency or persisted setting.
Native before/after deadline, superseded query and Lock/reopen passed with strict
pixel/timing assertions and unchanged encrypted fixture. All final gates passed.
See VERIFICATION.md; egui runtime, native folder-reset timing and duplicate-query
reveal E2E are not certified in this slice.

# Custom-field editing / overlay navigation follow-up

The earlier read-only section records its original verification scope; GPUI now
also ports `cipher-form/components/custom-fields/custom-fields.component.*` and
`add-edit-custom-field-dialog/*`. `Field::new` maps source Boolean false/default
first linked option; `linked_options` follows decorator sortPosition (27 IDs),
not numeric order. Text/Hidden/Checkbox/Linked value controls, label dialog,
delete, move up/down, dirty/Cancel, required labels and per-field eyes use an
explicit draft. New Hidden is unavailable without viewPassword; unsupported and
restricted source rows remain immutable. Known raw properties and unchanged
ciphertext are retained using unique source indices. The private draft revision
is a SHA-256 fingerprint over revisionDate plus raw fields, including old caches
without revisionDate. Clone rekeys all existing custom fields before draft edits.

Local format migration: absence of custom_fields keeps the previous v1/v2 choice.
Presence (including an explicit empty list) writes envelope v3 with v3 AAD. The
new decoder accepts v1/v2/v3; changing v3's header to v2 fails authentication.
No in-place startup migration; only an explicit Save writes. Readers that only
accept v1/v2 must reject v3. Server drafts remain optional to avoid rewriting raw
fields in existing metadata-only callers. The reference UI reads local fields
and preserves them during metadata edits; its custom-field editor is pending.

Deliberate native differences: move buttons replace web drag handles; Add field
is available inline, and empty/unsupported linked choices are retained. Untouched
imported Boolean strings are preserved until toggled rather than normalized
merely by opening the form. Label/aggregate-size bounds follow native item limits.
Source English Add/type and Linked-label hints now follow the dialog template;
native normal/minimum switching and Edit-label hint omission are verified.
Hidden detail fields now offer source count/coloring after permitted reveal;
the frozen source emoji ranges and ASCII classification match all 1,112,064 Rust
Unicode scalars. Numbered cells use `chars()` like source `Array.from`, not bytes,
UTF-16 units or grapheme clusters. Native hide/reshow, count off, item reset,
normal/minimum wrapping, Lock and restricted cache were checked. Count/reveal
state clears together on native navigation/account/Lock transitions. Copy uses
the original field action; text selection and screen-reader parity remain open.
Live announcements, event collection, exact
validation timing/pixel/a11y and live-server parity remain incomplete.

User override to layout: replace the fixed split pane with a 460px absolute right
overlay above the main panel, fixed Close header and independent scrollbar. Left
navigation gets a persistent scroll handle and always-visible-when-needed native
scrollbar; app/account sections remain fixed. Scrollbar elements require an
absolute inset wrapper in gpui-component 0.5.1. Button internally replaces its
focus handle, so the overlay container owns focus; Escape honors nested dialogs
and unsaved drafts, including after Save. No forced-monitor code was added.

Multiline imported custom text: HTML Text/Password inputs strip CR/LF for display
([HTML Standard](https://html.spec.whatwg.org/multipage/input.html#text-(type=text)-state-and-search-state-(type=search))).
GPUI's single-line shaping asserts on LF. `single_line` sanitizes Text/Hidden and
label input initialization/edits, while per-input edit history keeps untouched
raw strings (including null) and notices edit-back canonicalization. This fixes
the reproduced cached-editor panic without rewriting encrypted cache records.

# Item password history — 2026-12-06

Ported cipher.service's updateModelfromExistingCipher and history-length adjustment
to shared Rust change detection. Nonempty old Login passwords and named nonempty
Hidden values intentionally survive as encrypted history, latest first and capped
at five. Duplicate Hidden names use the first new Hidden match, including source
whitespace behavior. None custom-field patches retain unloaded rows; explicit
Some(empty) deletes them under the existing native patch API.

Local records use encrypted v4 metadata without rewriting on read. Server history
uses each item's encryption key and preserves retained row attributes/ciphertext.
The GPUI dialog reads through sensitive-access gates, rechecks on Copy and is
discarded on Lock. Generator history is implemented separately below.
Source/core/native-driver evidence and remaining keyboard/visual/clipboard/live
server limitations are recorded in VERIFICATION.md; no pixel parity claim.


## Encrypted Generator history

The native backend stores the newest 200 unique generated values, with category,
date and optional algorithm. Exact duplicates across categories keep their original
date/order. Automatic active Generator/draft generation records history; Unlock on
Vault alone does not. Canceling a draft preserves generated history without saving
a vault item. Empty records remain clearable but are hidden by the history view.

Values and dates use account/purpose-bound AES-GCM with 2048-byte padded frames in
a separate account-scoped file. Keys remain inside the unlocked backend. This is a
native format derived from the local/account key, not the SDK SecretState format;
legacy SDK history import and key-rotation migration remain unfinished. Lock keeps
encrypted disk data and closes nested dialogs; logout removes only current-account
history and reports cleanup failure after locking. Corrupt/key/pending failures
preserve data; history-save failure does not invalidate usable generated output.

The GPUI history/Copy/Clear-confirmation flow supports nested draft dialogs and
rejects stale account/epoch/row callbacks. Source/core/cached-server/no-network,
posted Win32 Escape/Enter, Lock/Unlock and separate-process reopen checks passed.
Physical keyboard/Tab, successful OS clipboard write, pixels, locale/a11y and full
original SDK/runtime parity remain unverified; see VERIFICATION.md.

## Personal CSV export

Export vault now offers Bitwarden JSON and CSV; reopening defaults to JSON. CSV
uses only non-Trash Login and Secure note rows, matching source column order,
CRLF/PapaParse quoting, favorite empty/1, folder, ISO UTC millisecond archive date,
comma-joined URIs and newline-separated name: value fields. Linked missing values
remain empty. Empty or omitted-only vaults create zero bytes without a header.
Original field types, URI matching, histories, FIDO2 and attachments are omitted;
the native form explains the loss and recommends JSON for more data. Formula-like
strings retain source behavior without an added apostrophe.

The pure bounded writer reuses validated export_item metadata. Existing JSON APIs
delegate to a shared format-aware backend writer: confirm the unlocked session
password, honor the existing atomic cancel/commit gate, create_new and sync the
new file, report possible partial plaintext on write failure. CSV summaries count
only exported rows and their nonempty folders; standalone empty folders are absent.
Format is captured before the save picker and carried into its worker.

Actual TS methods plus PapaParse 5.7.0 matched native bytes in five fixture cases.
Local backend authentication/cancel/no-overwrite/reopen and unchanged JSON/vault
checks passed. An isolated GPUI method/render driver exercised real Unlock/export
workers, twelve CSV render frames, synthetic picker continuation with a frozen
format, actual counts, Cancel, empty-password guard and Lock. The driver did not
interact with the native save dialog or physical keyboard; pixels/locale/a11y,
live server exports and account-restricted/ZIP formats remain unfinished or unverified.
CSV import is now implemented separately below. See checks/csv-export-result.json and VERIFICATION.md.

## Personal CSV import

Import data shares the JSON/CSV format Select with Export vault, resets to JSON
on open and clears a prior file on format confirmation. Picker text follows the
chosen format; a late result for another format is rejected. The worker captures
format before execution. JSON import APIs and the public ExportFormat name remain
compatible; the shared enum is TransferFormat.

Source BaseImporter and BitwardenCsvImporter map personal CSV into Login/Note,
legacy aliases, default -- names, source favorite/type behavior, Text custom fields
(last ': ' per line), URI trim/http prefix/1000 UTF-16-unit truncation, normalized
folder slashes/parents and ISO archive dates. CSV line endings normalize even in
quoted fields; JS whitespace and PapaParse's six-candidate ten-row delimiter score
are preserved. Duplicate known headers use the first column. Imported records pass
the existing typed JSON item/metadata validator, gain fresh IDs and merge once.

The parser owns zeroizing field buffers and bounds bytes/columns/rows. Malformed
quotes/unequal row widths/UTF-8, unsupported local reprompt, invalid/non-ISO archive
dates and a URI truncation splitting a surrogate pair fail the full import. Source
logs some CSV errors and accepts more JS Date inputs, so malformed/Date behavior
is an explicit parity gap; this port does not claim full PapaParse equivalence.
CSV cannot recover original field types/URI matching/history/FIDO2/attachments.

Ten actual-source/PapaParse fixtures matched native item/folder/metadata projections.
Public backend cancel/locked/malformed/pending rollback, additive repeated import,
fresh IDs, retained original item/archive, JSON compatibility and Lock/reopen passed.
The initial probe incorrectly assumed Work//Bad was rejected; source and the
existing native folder contract permit it, so the fixture was corrected without
changing production behavior. Final evidence/native limits are in VERIFICATION.md
and checks/csv-import-result.json. No remote destination or new dependency added.

## Password-protected JSON transfer

The local Import/Export dialog adds password-protected JSON with separate file
password and export confirmation; master verification remains independent. File
visibility toggles both file fields without changing master visibility. Submit,
format confirmation, Cancel and Lock replace input states to discard input/undo;
picker and worker captures own zeroizing password snapshots. The protected filename
uses bitwarden_encrypted_export and the notice describes encryption and attachment
exclusion. No file password enters preferences or a plaintext temporary file.

The envelope matches BaseVaultExportService: encrypted/passwordProtected, literal
UTF-8 salt, bounded KDF parameters, encKeyValidation_DO_NOT_EDIT and data. Reuse
the existing type-2 AES-CBC/HMAC writer/reader and HKDF-expand enc/mac; local exports
use PBKDF2 600000 with fresh 16-byte salt, validation UUIDv4 and IVs. Imports accept
source PBKDF2 5000..2000000 or Argon2id t=2..10,m=16..1024 MiB,p=1..16, validating
cost before derivation/allocation. Keys/plaintext/captured passwords are zeroizing.
Primary algorithm reference: [Bitwarden SDK KDF source](https://sdk-api-docs.bitwarden.com/src/bitwarden_crypto/keys/kdf.rs.html);
the actual oracle is the source-pinned SDK 0.2.0-main.1277, commit
42c83915711d555a032d577a8f6b05f1efafde8a, installed only under checks.

Decrypt both authenticated strings before existing staged JSON item/metadata
validation and one merge/commit. Protected export verifies the active local master
first, uses the shared create_new/sync writer and leaves vault bytes unchanged.
JSON/CSV APIs keep their existing behavior; the new explicit file-password methods
are required for protected format. Encoded and decrypted files retain the 32 MiB
cap, including Base64 overhead; no native vault migration or production dependency.

SDK/source generated five fixtures (PBKDF2/Argon2id/Unicode/literal salt), all read
by Rust. Pinned SDK and the actual source importer password/envelope methods read
three native outputs including GPUI, matching plaintext bytes. Source/native reject
23 bad KDF settings; maximum accepted costs were validated by source, not allocated
in probes. Native authentication/tamper/pending/cancel/no-overwrite/reopen and the
owned GPUI method driver passed; see checks/protected-transfer-result.json.

Limits: original full app, real OS picker/physical keyboard/Tab/pixels/locale/a11y,
remote/org destinations, account-restricted encryption and ZIP remain unfinished or
unverified. The source import password callback is represented inline natively.
Source export Generate/Copy/strength and the original verification
modal remain unported. Salt is bounded to 1024 UTF-8 bytes natively. Source/native
export nonempty and import non-whitespace password checks retain the original
whitespace-only asymmetry; that password class was inspected, not runtime-tested.
Native accepts generated authenticated type-2 envelopes; this is not a claim of
every historical/malformed EncString being compatible. Full goal remains active.
