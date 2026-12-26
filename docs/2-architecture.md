[← กลับ index](0-index.md)

# โครงสร้างและหลักฐาน

| Login request approval | แหล่งข้อมูล | พฤติกรรม |
|---|---|---|
| S-login-approval | libs/angular/src/auth/login-approval/login-approval-dialog.component.ts; libs/auth/src/common/services/auth-request/auth-request.service.ts; libs/common/src/auth/login-via-auth-request/default-auth-request-api.service.ts; libs/legacy-crypto/src/services/legacy-compat-key.service.ts | pending/latest, fingerprint ของ email + SHA-256 SPKI, refetch validity, SDK unsigned key encapsulation และ authenticated PUT; Deny ส่ง wrapped key ด้วยตาม source |
| N-login-approval | ../src/auth_requests.rs; ../src/server.rs; ../src/desktop.rs; ../src/gpui_auth_requests.rs | immutable review ผูกบัญชี/environment/public key; server Security settings เปิด dialog; explicit approve/deny, consume review ก่อนตอบ, cancellation gate ก่อน PUT; แยกจาก standard requester |
| S-device-login | libs/auth/src/angular/login-via-auth-request/login-via-auth-request.component.ts; libs/auth/src/common/login-strategies/auth-request-login.strategy.ts; libs/common/src/auth/services/anonymous-hub.service.ts; libs/common/src/auth/services/devices-api.service.implementation.ts | known device, type 0, accessCode/authRequest password grant และ anonymous SignalR MessagePack; Desktop DI ใช้ NoopViewCacheService ผ่าน JslibServicesModule จึงไม่คืน private context หลัง Back |
| N-device-login | ../src/device_login.rs; ../src/device_login/hub.rs; ../src/gpui_device_login.rs; ../src/server_cache.rs | private context ใน memory; bounded push mailbox ไม่ poll HTTP; refetch/crypto/profile ก่อน shared Session/Sync; cache v2 ใช้ user-key derived payload key, header wrapping/KDF ผูก AEAD; password/SSO ยังคง v1; SSO type 1/admin type 2/trust ยังขาด |

| Auth policy/binding | แหล่งข้อมูล | พฤติกรรม |
|---|---|---|
| S-desktop-auth-binding | apps/desktop/src/app/services/services.module.ts; libs/angular/src/services/jslib-services.module.ts; libs/common/src/auth/organization-invite/services/implementations/noop-organization-invite.service.ts | Desktop นำเข้า Jslib module และใช้ Noop invite; default finish ไม่ส่ง web invite fields; acceptance routes เป็น web-only ใน source นี้ |
| S-password-policy | libs/common/src/admin-console/services/policy/default-policy.service.ts; libs/common/src/auth/models/response/master-password-policy.response.ts; libs/auth/src/common/login-strategies/password-login.strategy.ts | identity policy, source UTF-16/case/ASCII evaluator, enforced 2FA result คงไว้จน Login สำเร็จ; new-device/SSO ไม่ประเมิน |
| N-password-policy | ../src/password_policy.rs; ../src/login_challenge.rs; ../src/server.rs | typed defaults/validation/evaluator และ policy ที่ละเมิดจาก 2FA คงใน memory; required grant ตรวจ key แล้วส่งเข้า N-password-change โดยไม่เปิด vault |
| S-password-change | libs/angular/src/auth/password-management/change-password/default-change-password.service.ts; libs/common/src/key-management/master-password/services/master-password.service.ts; libs/common/src/auth/services/master-password/master-password-api.service.implementation.ts | current proof, auth/unlock salt/KDF, request models และ logout; Desktop ไม่มี user-key rotation |
| N-password-change | ../src/password_change.rs; ../src/gpui_password_change.rs; ../src/server_cache.rs; ../src/desktop.rs | restricted grant อยู่ใน memory; authenticated Sync อ่าน profile/policies โดยไม่ hydrate ciphers; key เดิม, API สำเร็จก่อน cleanup, marker กัน offline bypass; cache เก่าคง normalization เดิม |

```mermaid
flowchart LR
  user[ผู้ใช้] --> renderer[Angular renderer ของต้นแบบ]
  renderer --> ipc[preload และ IPC]
  ipc --> main[Electron main]
  main --> os[OS และ native provider]
  renderer --> server[เซิร์ฟเวอร์บัญชี]
  user --> native[Rust native ของเรา]
  native --> local[คลังเข้ารหัสในเครื่อง]
  native --> server
  native --> os
```

| ระบบ | เทคโนโลยี | หน้าที่และขอบเขต |
|---|---|---|
| E:/bitwarden-clients/apps/desktop | Electron + Angular + native modules | source ต้นแบบ; ไม่ได้รันตัวติดตั้งจริง |
| E:/bitwarden-clients/libs | TypeScript / shared services | auth, vault และเครื่องมือที่ Desktop เรียกใช้ |
| โฟลเดอร์นี้ | Rust + GPUI / eframe/egui | binary native; local vault, personal server บางส่วน และ SSH approval |
| server ภายนอก | ไม่ได้เปลี่ยนในงานนี้ | auth, encrypted sync และ policy |
| เป้าหมาย build | Windows desktop ในสภาพแวดล้อมนี้ | macOS/Linux และ packaged provider ยังไม่ยืนยัน |

## แหล่งอ้างอิง

เส้นทาง S-* อ้างอิงใต้ E:/bitwarden-clients; symbol ใช้ค้นหาได้แม้เลขบรรทัดเปลี่ยน

| Source | ไฟล์ | จุดที่อ่าน |
|---|---|---|
| S-entry | apps/desktop/src/entry.ts | new Main, bootstrap และ proxy บน macOS |
| S-main | apps/desktop/src/main.ts | bootstrap, migration, single instance, tray, native messaging และ deep link |
| S-routes | apps/desktop/src/app/app-routing.module.ts | routes, auth/lock guards, signup, 2FA, vault, send และ import |
| S-redirect | libs/angular/src/auth/guards/redirect/redirect.guard.ts | LoggedOut, Unlocked, Locked และ TDE |
| S-login | libs/auth/src/angular/login/login.component.ts | continue, submit, handleAuthResult และเปลี่ยน environment |
| S-password-hint | libs/auth/src/angular/password-hint/password-hint.component.ts/html; libs/common/src/auth/models/request/password-hint.request.ts; libs/common/src/services/api.service.ts | email validation, unauthenticated request, toast/Login และ Cancel email effect |
| S-auth-recovery | libs/auth/src/angular/two-factor-auth/two-factor-auth.component.ts::use2faRecoveryCode; libs/common/src/platform/services/default-environment.service.ts | selected environment web vault + /#/recover-2fa system-browser handoff |
| N-auth-help | ../src/auth_help.rs; ../src/desktop.rs; ../src/gpui_preview.rs | native hint worker/route/Enter/error/Cancel และ bounded HTTPS recovery target; ไม่มี signup shortcut |
| S-registration | libs/common/src/auth/services/account-api.service.ts; libs/angular/src/auth/registration/registration-start/registration-start.component.ts; libs/angular/src/auth/registration/registration-finish/default-registration-finish.service.ts | identity start/click routes, name empty → null, consent, SDK registration request; native source omits web-only invite tokens |
| N-registration | ../src/registration.rs; ../src/desktop.rs; ../Cargo.toml | Rust service; Bitwarden core/crypto/API 4.0 creates XAES/RSA/ML-DSA/security-state and typed finish model; bounded zeroizing proof/JSON; source SDK self-hosted KDF compatibility; UI/controller is N-registration-flow |
| N-registration-flow | ../src/signup.rs; ../src/gpui_signup.rs; ../src/gpui_preview.rs; ../src/desktop.rs | memory-only state, native cards/worker/three warnings/expired link, Created before auto Login/2FA/Sync/cache; manual bound link entry; OS protocol delivery and visual/a11y pending |
| N-registration-launch | ../src/launch.rs; ../src/native_entry.rs; ../src/registration/preflight.rs; ../src/gpui_signup.rs | --server และ --signup-link ตรวจ bound HTTPS proof ก่อน IO; typed zeroizing handoff ไป worker และยกเลิก startup restore; egui ปฏิเสธคำสั่งนี้; OS association ยังไม่ติดตั้ง |
| N-registration-preflight | ../src/registration/preflight.rs; ../src/registration.rs; ../src/desktop.rs | selected-server config/default consent, source password/confirm/hint checks, environment-bound personal verification link, padded HIBP range lookup; explicit HTTP/parse/size failures; source-compatible 256 UTF-16-unit strength via ../src/registration/strength.rs and opt-in vendored zxcvbn; SDK original API retained; native controller/UI is N-registration-flow |
| S-password-prelogin | libs/common/src/auth/password-prelogin/default-password-prelogin.service.ts; password-prelogin-api.service.ts; password-prelogin.model.ts; password-prelogin.response.ts; libs/legacy-crypto/src/services/legacy-compat-key.service.ts; libs/common/src/key-management/master-password/models/response/master-password-unlock.response.ts | identity password prelogin, one feature-flag snapshot, API email salt / SDK server salt, KDF minimums, canonical derivation and independent token unlock model |
| N-password-prelogin | ../src/password_prelogin.rs; ../src/login_challenge.rs; ../src/server.rs; ../src/server_cache.rs | source metadata/salt selection, normalized derivation, zeroizing pending password, nested account-key unlock, optional authenticated header.kdf.kdfSalt; 404/405-only old-server fallback; V2 signed-state/blob pipeline is N-v2-vault |
| N-v2-vault | ../src/v2_crypto.rs; ../src/v2_crypto/schema.rs; ../src/server_blob.rs; ../src/server.rs; ../src/server_cache.rs; ../src/server_export.rs | signed state before Login/Sync and cache unlock; authenticated eight-type blob to encrypted internal projection; blob-only writes with key IDs; item-key/attachment preservation, legacy cipher upgrade; source SDK + fake HTTPS personal flow; org/PAM/key rotation and V2-specific 2FA still pending |
| S-yubikey-login | libs/common/src/auth/two-factor/services/default-two-factor.service.ts; libs/common/src/auth/two-factor/abstractions/two-factor.service.ts; libs/auth/src/angular/two-factor-auth/two-factor-auth.component.ts; libs/auth/src/angular/two-factor-auth/child-components/two-factor-auth-yubikey | provider priority/order, trimmed submission และ masked/autofocus OTP field |
| N-yubikey-login | ../src/login_challenge.rs; ../src/server.rs; ../src/gpui_preview.rs | provider 3 continuation, priority/chooser, masked OTP และ shared native worker/commit gate |
| S-remember-device | libs/auth/src/common/login-strategies/login.strategy.ts; libs/common/src/auth/services/token.service.ts; libs/common/src/auth/models/response/identity-token.response.ts; libs/auth/src/angular/two-factor-auth/two-factor-auth.component.ts/html | explicit/remember/empty precedence, clear on 2FA, token reply และ checkbox/reset |
| N-remember-device | ../src/remember_device.rs; ../src/login_challenge.rs; ../src/server.rs; ../src/desktop.rs; ../src/gpui_preview.rs | bounded DPAPI store, native worker/commit และ independent logout lifetime; ไม่เปลี่ยน cache schema |
| S-sso | apps/desktop/src/auth/login/desktop-login-component.service.ts; apps/desktop/src/auth/services/sso-localhost-callback.service.ts; libs/common/src/auth/sso-login/sso-url.service.ts; libs/common/src/auth/models/request/identity-token/sso-token.request.ts; libs/auth/src/common/login-strategies/sso-login.strategy.ts | browser/PKCE/state, dev localhost callback 8065–8070, authorization_code/2FA และแยก authentication จาก decryption |
| N-sso | ../src/sso.rs; ../src/sso/callback.rs; ../src/sso/migration.rs; ../src/key_connector/migration.rs; ../src/gpui_sso.rs; ../src/desktop.rs; ../src/login_challenge.rs; ../src/server.rs | browser/OTP อยู่ใน memory; validated grant มี Windows DPAPI checkpoint, จองทุก localhost address บนพอร์ตเดียวกัน, connection ว่างไม่ล้ม flow; authenticated profile email → master proof → Session/Sync/cache; TDE/new-user ต้องมี proof; Key Connector บัญชีใหม่ผ่าน domain confirmation → V1/V2 enrollment → verified Session/Sync; native enrollment 18 executions และ existing-master migration 11 executions ด้วย root lock ผ่าน; migration พัก Session ก่อนเปิด vault, ห่อ key เดิม, modal leave/Sync และ old-cache barrier |
| S-authenticated-account | libs/auth/src/common/login-strategies/login.strategy.ts; libs/common/src/auth/services/token.service.ts; libs/common/src/models/response/profile.response.ts | token/account crypto state แยกจาก unlock; fresh profile มี subject/email/keys/reset/connector |
| N-authenticated-account | ../src/authenticated_account.rs; ../src/device_seal.rs; ../src/sso.rs; ../src/desktop.rs; ../src/gpui_preview.rs; ../src/gpui_sso.rs | separate DPAPI scoped grant + metadata-only catalog, original expiry/features; worker refresh near-expiry/expired bearer ก่อน revalidate profile/locked route; rotation persist ก่อน profile IO; shared sign-out เมื่อ invalid_grant; master proof/Sync/cache เดิม; close retain, Cancel/Lock/commit cleanup; ค้างหน้าแล้ว Unlock ใช้ refresh/profile guard เดียวกัน; failed profile ต้องตรวจใหม่ก่อน proof |
| S-sso-refresh | libs/common/src/services/api.service.ts; libs/common/src/auth/models/response/refresh-token.response.ts; libs/common/src/auth/services/token.service.ts | <5 นาที, refresh_token/client_id จาก Desktop token, Device-Type; auth fields only; invalid_grant → sessionExpired logout; authenticated API 401/403 → invalidAccessToken logout |
| N-sso-refresh | ../src/sso/refresh.rs; ../src/authenticated_account.rs; ../src/sso.rs; ../src/desktop.rs | protected expired record เข้า refresh ได้; bounded Bearer/lifetime, optional refresh fallback, preserve key/features/options, rotated checkpoint ก่อน profile IO, memory token update แม้ save error; pending profile-check flag บังคับ retry; missing expires_in ใช้ JWT exp เฉพาะ timer; master proof ยังจำเป็น |
| S-unlock | apps/desktop/src/key-management/lock/services/desktop-lock-component.service.ts | getAvailableUnlockOptions$ |
| S-app | apps/desktop/src/app/app.component.ts | messaging, switchAccount, syncVault, logOut, checkForSystemTimeout |
| S-vault | apps/desktop/src/vault/app/vault-v3/vault.component.ts | search, onVaultItemsEvent, reprompt และ unsaved changes |
| S-login-subtitle | libs/common/src/vault/models/view/login.view.ts; libs/common/src/vault/utils/cipher-view-like-utils.ts; libs/common/src/vault/services/search.service.ts | first FIDO2 userName fallback เมื่อ username ว่าง; Session/Desktop login_subtitle ผ่าน gate, shared decoder กับ advanced; GPUI/reference lazy basic/table adapters |
| S-vault-advanced | libs/common/src/vault/services/search.service.ts และ lunr-search.service.ts; locked Lunr 2.3.9 | native advanced_search.rs/projection.rs/index.rs: normalization/parser, 11 fields, boosts/ranking, URI/attachment/custom Text; DesktopVault/Session gates และ cache.rs สอง ordered-ID scopes + latest query; clear ก่อน data/proof/worker/Lock; Session.data() read-only; GPUI ranked rows/reference routing |
| S-filter-archive | libs/vault/src/models/filter-function.ts | archived แยกจาก All/favorites/types; Archive ไม่รวม Trash และ Trash ไม่กรอง archived |
| S-filter-folder | libs/vault/src/utils/vault-filter-predicates.ts; libs/vault/src/components/vault-items-table/vault-items-table.component.html | My folders multi-select OR ด้วย folder ID; No folder และ empty selection; native src/folders.rs ใช้ snapshot จาก sync/cache |
| S-folder-manage | libs/common/src/vault/services/folder/folder-api.service.ts; libs/common/src/vault/utils/folder-utils.ts; libs/vault/src/components/add-edit-folder-dialog; libs/vault/src/components/my-folders | encrypted name-only POST/PUT, DELETE ย้าย items ไป No folder; leaf name + parent; native single-folder CRUD |
| S-folder-tree | libs/common/src/vault/service-utils.ts; libs/vault/src/models/folder-table-row.ts; libs/vault/src/utils/my-folder-trail.ts; libs/vault/src/components/card-grid/card-grid-source.ts | root tree, subtree totals, own folder table, cards และ breadcrumbs; native iterative tree อยู่ใน src/folders.rs |
| S-folder-keyboard | libs/components/src/filter-menu/filter-tree.component.ts; filter-tree.component.html; filter-tree-row.directive.ts; filter-menu.component.ts | native gpui_folder_filter.rs ใช้ source keys, active ID/position fallback, single Tab stop, row focus/scroll และ Clear focus; ไม่ใช่ full Angular/ARIA proof |
| S-organization-keys | libs/key-management/src/key.service.ts; libs/common/src/admin-console/models/domain/encrypted-organization-key.ts; libs/common/src/vault/services/cipher.service.ts; libs/common/src/admin-console/models/domain/organization.ts; libs/common/src/admin-console/models/collections/collection.view.ts | fresh SDK context/scoped codec + directory marker 4 พร้อม source policies/default-email guard แต่ organization views ยังไม่เปิด |
| S-organization-permissions | libs/common/src/vault/models/response/cipher.response.ts; libs/common/src/vault/models/api/cipher-permissions.api.ts | source defaults: edit false, viewPassword true เมื่อ null/missing, delete/restore false เมื่อไม่มี permissions; full collection policy ยังต้อง port |
| S-folder-chip | libs/components/src/filter-menu/filter-menu.component.ts; libs/components/src/filter-menu/filter-tokens.ts; libs/components/src/table/v2/option-counts.ts | tree visibility/expanded state, subtree toggle/partial และ counts เมื่อ clear chip ตัวเอง; native src/folders.rs และ GPUI popover |
| S-folder-assignment | libs/vault/src/cipher-form/components/item-details/item-details-section.component.html; apps/desktop/src/vault/app/vault-v3/vault.component.ts | folderId select และ initialValues.folderId จาก scope; GPUI ใช้ typed ID/null โดยไม่เปลี่ยน schema |
| S-folder-selection | libs/vault/src/components/my-folders/my-folders.component.ts; libs/components/src/table/v2/table-selection-model.ts; libs/common/src/vault/models/request/folder-bulk-delete.request.ts | root row multi-selection, scoped toggleAll และ named single/plural confirm; DELETE /folders {ids} |
| S-folder-card-grid | libs/vault/src/components/card-grid/card-grid.component.ts; libs/vault/src/components/card-grid/card-grid.component.html; libs/vault/src/components/card-grid/card-grid.component.spec.ts | measured 1–3 columns, 3 rows, same-grid overflow, focus first revealed และ reset ตาม child IDs |
| S-item-batch | libs/vault/src/components/vault-items-table/vault-items-table.component.ts; libs/vault/src/services/vault-batch-bar.service.ts; libs/vault/src/components/vault-batch-bar/vault-batch-action.component.ts | max 500, restricted selection gate, visible toggle และ hidden selection; Archive reprompt/confirm และ Unarchive reprompt แล้วทำทันที |
| S-item-batch-lifecycle | libs/vault/src/services/vault-batch-bar.service.ts; libs/vault/src/services/bulk-delete.service.ts; apps/web/src/app/vault/individual-vault/bulk-action-dialogs/bulk-delete-dialog/ | Restore reprompt แล้ว execute; Delete reprompt ก่อน confirmation และ permanent เฉพาะ Trash; API routes ตรวจเทียบ [generated API](https://docs.rs/crate/bitwarden-api-api/4.0.0) |
| S-item-batch-move | libs/vault/src/services/vault-batch-bar.service.ts; libs/vault/src/components/bulk-action-dialogs/bulk-move-dialog/; libs/common/src/vault/services/cipher-sdk.service.ts | reprompt ก่อน selector แล้ว move_many ด้วย IDs และ optional folder ID; [generated API](https://docs.rs/crate/bitwarden-api-api/4.0.0) ระบุ PUT /ciphers/move |
| S-vault-table-sizing | libs/vault/src/components/vault-table-sizing.ts; libs/components/src/table/v2/table-v2.component.ts | แถว virtual สูง 56px และ viewport ที่สร้างเฉพาะช่วง; native ใช้ GPUI uniform_list โดย count/selection มาจาก model |
| S-archive-service | libs/common/src/vault/services/default-cipher-archive.service.ts; libs/vault/src/services/archive-cipher-utilities.service.ts | personal entitlement, PUT archive/unarchive {ids}, confirm และ reprompt |
| S-archive-form | libs/vault/src/cipher-form/components/cipher-form.component.ts; libs/vault/src/vault-item-dialog/vault-item-dialog.component.ts | premium หมด: archivedDate=null และ Unarchive and save; premium ยังมีให้เก็บ archive |
| S-ssh-archive | apps/desktop/src/autofill/services/ssh-agent.service.ts | ไม่ส่ง archived SSH keys เข้า agent keystore |
| S-delete-dialog | libs/vault/src/vault-item-dialog/vault-item-dialog.component.ts | warning confirm/Cancel; trashed item ใช้ deleteWithServer; error ไม่ปิดเป็น success |
| S-delete-api | libs/common/src/services/api.service.ts | deleteCipher ใช้ DELETE /ciphers/{id} ไม่มี request body |
| S-bulk-delete-dialog | apps/desktop/src/vault/app/vault-v3/bulk-action-dialogs/bulk-delete-dialog-desktop.adapter.ts; libs/vault/src/services/bulk-delete.service.ts | count, danger confirm/Cancel และ personal deleteManyWithServer |
| S-bulk-delete-api | [SDK delete client](https://sdk-api-docs.bitwarden.com/src/bitwarden_vault/cipher/cipher_client/delete.rs.html), [generated API](https://raw.githubusercontent.com/bitwarden/sdk-internal/main/crates/bitwarden-api-api/src/apis/ciphers_api.rs), [request model](https://raw.githubusercontent.com/bitwarden/sdk-internal/main/crates/bitwarden-api-api/src/models/cipher_bulk_delete_request_model.rs) | DELETE /ciphers; personal body ids และไม่ส่ง organizationId |
| S-lifecycle-permissions | libs/common/src/vault/services/cipher-authorization.service.ts | canDeleteCipher/canRestoreCipher แยก flags และ restricted-item gate |
| S-cipher | apps/desktop/src/vault/services/desktop-cipher.service.ts | ส่วนเชื่อมบริการ cipher ของ Desktop |
| S-clone | libs/vault/src/cipher-form/components/cipher-form.component.ts และ libs/common/src/vault/services/cipher-authorization.service.ts | clone mode สร้าง ID/key ใหม่, ไม่แนบ attachments/FIDO2, ตรวจ personal/org permission |
| S-clone-restricted | libs/common/src/vault/utils/restricted-cipher-policy.ts และ apps/desktop/src/vault/app/vault-v3/vault-items/vault-cipher-row.component.ts | restricted/revealed item clone gate และไม่ clone Trash; archive มี policy เพิ่ม |
| S-restricted-view | libs/common/src/vault/services/restricted-item-types.service.ts, platform/sync/default-sync.service.ts, admin-console/services/organization/default-organization.service.ts และ apps/desktop/src/vault/app/vault-v3 | policy selection/dedup, allowed orgs ต่อชนิด, filter ก่อน search/count, failed views และ open-editor Sync contract |
| S-attachment-upload | libs/vault/src/cipher-form/components/attachments/cipher-attachments.component.ts; libs/vault/src/services/cipher-action.service.ts; libs/common/src/admin-console/services/organization/default-organization.service.ts; cipher.service.ts; file-upload services และ pinned SDK | edit/proof, personal Premium/org storage, duplicate/500 MiB, fresh key, create slot, Direct/Azure/renew/cleanup |
| N-attachment-upload-storage | ../src/organizations.rs; ../src/server_cache.rs; ../src/server/attachments.rs; ../src/desktop.rs | optional storage facts, payload 9, backward-readable payload 8 และ current entitlement checks; server transfer เพิ่มใน N-attachment-upload-transfer, UI pending |
| N-attachment-upload-transfer | ../src/server/attachments.rs; ../src/server.rs; ../src/desktop.rs | bounded regular-file IO, typed file-key wrapping, create/upload/validated-slot cleanup/Sync, Direct encrypted filename, Azure SAS renewal and stale-view eviction; owned backend verified |
| S-attachment-delete | libs/vault/src/cipher-form/components/attachments/delete-attachment/delete-attachment.component.ts; cipher-attachments.component.html; libs/common/src/vault/services/cipher-authorization.service.ts และ pinned SDK | warning/Cancel/delete/error contracts; edit + permissions.delete, independent of viewPassword |
| N-attachment-delete | ../src/server/attachments.rs; ../src/desktop.rs; ../src/gpui_attachments.rs; ../src/gpui_preview.rs | one DELETE + Sync, wrong-ID/partial eviction, per-file errors and account/item/file/generation confirmation; owned backend/native acceptance |
| S-attachment-download | libs/vault/src/components/download-attachment/download-attachment.component.ts/.html; libs/common/src/vault/services/cipher.service.ts; apps/desktop/src/app/services/desktop-file-download.service.ts และ pinned SDK | current URL/404 cache fallback, HTTP 200, file-key decrypt และ browser save; source component/SDK contracts execute with owned inputs |
| N-attachment-download | ../src/server/attachments.rs; ../src/desktop.rs; ../src/gpui_attachments.rs; ../src/gpui_preview.rs | shared bounded file transport, authenticated bytes, create-new write/commit gate, per-context picker invalidation and source Filename suggestion safety |
| S-attachment-fix | libs/common/src/vault/services/cipher.service.ts; cipher-sdk.service.ts; libs/vault/src/cipher-form/components/attachments/cipher-attachments.component.ts/.html และ pinned SDK AttachmentsClient | per-file Fix action; upgrade slot/upload/delete/cleanup contracts; ordinary assignment rejects old files, enforced transfer upgrades first |
| N-attachment-fix | ../src/server/attachments.rs; ../src/desktop.rs; ../src/gpui_attachments.rs; ../src/gpui_preview.rs; ../src/gpui_sso.rs | bounded authenticated file repair, separate file/API requests, fresh AES file key, source multipart/Azure, Sync confirmation and shared worker/Lock/close lifecycle |
| N-collection-assignment | ../src/assignment.rs; ../src/organizations.rs; ../src/server/assignment.rs; ../src/server_blob.rs; ../src/gpui_assignment.rs; ../src/desktop.rs; ../src/gpui_preview.rs | typed choices ไม่ให้สิทธิ์เขียน; preflight/fresh reprompt, preserve ID/key/attachments/FIDO, source endpoints, partial-failure Sync และ persistent lost-access eviction |
| S-collection-assignment | libs/vault/src/components/assign-collections.component.ts, services/vault-batch-bar.service.ts, libs/common/src/vault/services/cipher-sdk.service.ts และ SDK ต้นแบบที่ pin ไว้ | transfer คง ID/item key/attachments/FIDO; bulk share, shared-folders_v2, bulk-shared-folders และ lost-access response; source characterization และ native HTTPS/cache/GPUI ผ่านสำหรับ full ciphers; legacy keyless attachment file migration/PAM ยังขาด |
| S-settings | apps/desktop/src/app/accounts/settings-dialog.component.ts | PIN, biometrics, clipboard, SSH, passkey, autotype, background และ Allow screenshots |
| S-capture-settings | apps/desktop/src/app/accounts/settings-dialog.component.ts; .html; apps/desktop/src/platform/services/desktop-settings.service.ts; apps/desktop/src/main/window.main.ts | global preventScreenshots default false, inverse checkbox, native content protection และ OK-only confirmation timeout 10000 ms |
| N-capture-settings | ../src/screen_capture.rs; ../src/gpui_screen_capture.rs; ../src/gpui_preview.rs | Windows affinity บน own HWND, shared bounded atomic preference, preview 10 วินาทีก่อน persist, cancel/Lock/failure rollback |
| S-session-timeout | libs/key-management-ui/src/session-timeout/components/session-timeout-input.component.ts/html, session-timeout-settings.component.ts/html และ services/session-timeout-settings-component.service.ts; libs/common/src/key-management/vault-timeout/services/vault-timeout.service.ts | numeric presets/Custom, policy filtering, focused view suppresses auto-lock, idle boundary และ Lock/Logout actions |
| N-session-timeout | ../src/session_timeout.rs; ../src/gpui_preview.rs | validated numeric minutes, local Security controls, accepted-value focus-aware timer, separate bounded/atomic account settings; remote policy/OS modes ยังขาด |
| S-generator-history | libs/tools/generator/extensions/history/src/local-generator-history.service.ts, generated-credential.ts, key-definitions.ts; components/src/credential-generator-history* และ empty-credential-history* | ล่าสุด 200 ค่า, duplicate ข้าม category ไม่เลื่อนลำดับ/วันที่, secret state clearOn logout และ Clear ต้องยืนยัน |
| N-generator-history | ../src/generator_history.rs; ../src/desktop.rs; ../src/server.rs; ../src/gpui_preview.rs | AES-GCM ด้วย purpose/account-derived key จาก unlocked backend, padding 2048 bytes, scoped atomic storage และ nested GPUI dialog; native format แยกจาก SDK เดิม |
| S-generator-options | libs/tools/generator/components/src/password-generator.component.html; password-settings/passphrase-settings components; core/src/data, engine/data.ts, engine/password-randomizer.ts และ policies | Password default 14/bounds 5–128; passphrase 6 words/bounds 3–20, separator/case/number; EFF list เทียบครบ 7776 คำ |
| S-generator-preferences | libs/tools/generator/core/src/metadata/password/random-password.ts, eff-word-list.ts; extensions/legacy/src/legacy-password-generation.service.ts::saveOptions/toStoredOptions | account profile, plain public settings, GENERATOR_DISK, clearOn logout; แยก Password/Passphrase และ navigation type; ไม่ใช่ history |
| S-username-preferences | libs/tools/generator/core/src/metadata/username/eff-word-list.ts, metadata/email/plus-address.ts, catchall.ts; policies/subaddress-constraints.ts, catchall-constraints.ts; extensions/legacy/src/legacy-username-generation.service.ts | public classifier เก็บ word flags/email/domain/type และตัด website; ค่า email/domain ว่างใช้ account defaults; draft จำ algorithm แต่ไม่เปลี่ยน root navigation |
| N-generator-preferences | ../src/generator_preferences.rs; ../src/generator.rs; ../src/gpui_preview.rs; ../src/desktop.rs | typed Password/Passphrase/Username, account/region และ source defaults; อ่าน v1 ไม่ rewrite/แก้สำเร็จจึงเขียน v2; restore/Lock/logout และ draft navigation แยกกัน; หลักฐานดู VERIFICATION.md |
| S-generator-username | libs/tools/generator/components/src/credential-generator.component.html; username/subaddress/catchall-settings components; core/src/engine/username-randomizer.ts, email-randomizer.ts, sdk-randomizer.ts, data.ts และ email-randomizer.spec.ts | Username Type, EFF word/capitalize/4 digits, random email 8 chars, existing-tag extension, malformed passthrough และ leading-@ catch-all quirk; website context ดู S-generator-website; forwarded ยังไม่พอร์ต |
| S-generator-editor | apps/desktop/src/services/desktop-cipher-form-generator.service.ts; vault/app/vault/credential-generator-dialog.component.ts/html; libs/vault/src/cipher-form/components/cipher-generator และ login-details-section component/spec | แยก target username/password, modal result selected/canceled, nonempty value เท่านั้น patch ช่อง; Save รายการเป็นอีกขั้น |
| S-generator-website | libs/tools/generator/core/src/engine/email-randomizer.ts, email-calculator.ts และ specs; libs/common/src/platform/misc/utils.ts/spec; cipher-form.component.ts; catchall-settings.component.html; package.json tldts 7.6.0 | Website name ใช้ hostname เต็มหรือ raw fallback, concatenate ตัด @ หน้า domain หนึ่งตัว; first non-desktopapp URI จากลำดับ URL ปัจจุบันใน draft |
| S-login-uris | libs/vault/src/cipher-form/components/autofill-options/autofill-options.component.ts/html, uri-option.component.ts/html และ advanced-uri-option-dialog.component.ts/html; libs/common/src/models/domain/domain-service.ts | ordered URL rows, min one input, numeric match strategy; native Move buttons, per-row select, advanced confirm/rollback และ row-entity callback identity; account default/app pairing ยังขาด |
| N-login-uris | ../src/vault.rs; ../src/server.rs; ../src/gpui_preview.rs | optional LoginUri list + legacy primary, raw source index/revision, encrypted URI checksum ตาม [SDK LoginUriView](https://github.com/bitwarden/sdk-internal/blob/main/crates/bitwarden-vault/src/cipher/login.rs); authenticated local v2 (หรือ v3 เมื่อมี custom fields) สำหรับ typed-URI saves, อ่าน v1 ได้โดยไม่เขียนกลับ |
| S-generator | apps/desktop/src/app/tools/generator/credential-generator.component.ts | GeneratorModule |
| S-import | apps/desktop/src/app/tools/import/import-desktop.component.ts | browser access, profiles, import และ dialog completion |
| S-export | apps/desktop/src/app/tools/export/export-desktop.component.ts | export completion และ skippedAttachmentCount |
| S-background-sync | apps/desktop/src/main/messaging.main.ts::scheduleNextSync; apps/desktop/src/app/app.component.ts::checkSyncVault; libs/common/src/platform/sync/default-sync.service.ts::needsSyncing/fullSync | 5-minute timer, 6-hour last-sync threshold, account revision check, unchanged timestamp update และ accountDeleted callback |
| N-background-sync | ../src/background_sync.rs; ../src/server.rs; ../src/server_cache.rs; ../src/desktop.rs; ../src/gpui_preview.rs | pure cadence/revision, persisted authenticated timestamp, forced manual/revision-aware background worker; defer draft/dialog/popover/other worker; preserve idle/status; scoped deletion sign-out and late Lock guard |
| S-server-export | libs/common/src/platform/sync/default-sync.service.ts; admin-console/services/policy/default-policy.service.ts; admin-console/models/domain/policy-sdk-mapper.ts; vault/services/restricted-item-types.service.ts; models/export/*; libs/tools/export-vault-core/src/services/individual-vault-export.service.ts | source org/policy normalization + pinned SDK filter, supported personal decrypted projections, real IDs และ account KDF |
| N-server-export | ../src/export_policy.rs; ../src/server_export.rs; ../src/server.rs; ../src/server_cache.rs; ../src/desktop.rs; ../src/protected_transfer.rs; ../src/gpui_preview.rs | authenticated cached policy with legacy Unknown, fresh master proof, raw-field/per-cipher-key decrypt, shared bounded writer/Cancel/Lock, policy/count notices; remote Import ปิด |
| S-transfer-protected | libs/tools/export-vault-core/src/services/base-vault-export.service.ts::buildPasswordExport; libs/legacy-crypto/src/services/default-key-generation.service.ts; libs/importer/src/importers/bitwarden/bitwarden-password-protected-importer.ts และ password-protected-kdf-config.ts; export-vault-ui/src/components/export.component.* | passwordProtected envelope, literal salt, source KDF bounds, stretched enc/mac keys, validation + data และ required/matching file password |
| N-transfer-protected | ../src/protected_transfer.rs; ../src/desktop.rs; ../src/vault_transfer.rs; ../src/server.rs; ../src/gpui_preview.rs | bounded CBC-HMAC type 2, zeroizing keys/plaintext/captured passwords, local PBKDF2 export600000, PBKDF2/Argon2id import, existing atomic/no-overwrite guards และ masked UI |
| S-import-csv | libs/importer/src/importers/bitwarden/bitwarden-csv-importer.ts และ specs; base-importer.ts::parseCsv/parseSingleRowCsv/makeUriArray/fixUri/processFolder/cleanupCipher; PapaParse 5.7.0 | Login/Note, legacy columns, missing names, favorite, text fields, nested folders/parents, URI prefix/truncate และ source delimiter scoring |
| N-import-csv | ../src/csv_import.rs; ../src/vault_transfer.rs::TransferFormat/parse_csv; ../src/desktop.rs::import_controlled; ../src/gpui_preview.rs | zeroizing CSV fields, existing item metadata validator/atomic merge/fresh IDs; shared format Select และ stale picker guard; ExportFormat alias คง export callers |
| S-export-csv | libs/tools/export-vault-core/src/services/individual-vault-export.service.ts::getDecryptedExport/buildCsvExport; base-vault-export.service.ts::buildCommonCipher; types/bitwarden-csv-export-type.ts; PapaParse 5.7.0 | personal Login/Note เท่านั้น, source column order/CRLF/quoting, flattened fields, joined URIs และ archivedDate ISO UTC |
| N-export-csv | ../src/vault_transfer.rs::ExportFormat/export_csv; ../src/desktop.rs::export_controlled; ../src/gpui_preview.rs | bounded zeroizing output, shared authenticated/no-overwrite writer และ format snapshot ผ่าน picker/worker; JSON APIs เดิมคงเดิม |
| S-transfer-json | libs/tools/export-vault-core/src/types/bitwarden-json-export-types.ts; services/individual-vault-export.service.ts::buildJsonExport; libs/importer/src/importers/bitwarden/bitwarden-json-importer.ts; base-importer.ts::cleanupCipher; libs/common/src/models/export/* | plaintext personal folders/items, 8 cipher types, fresh import IDs, history cap 5; source clone form clears FIDO2/attachments |
| N-transfer-json | ../src/vault_transfer.rs; ../src/vault.rs; ../src/desktop.rs; ../src/egui_reference.rs; ../src/server.rs | staged local import/authenticated export, encrypted optional metadata/v4 AAD, nullable/unknown values, shared metadata rebase on edits and real archive dates; GPUI display/agent snapshots exclude opaque data; server rejects local metadata; GPUI dialog/file picker เชื่อมแล้ว โดย Lock integration ผ่านด้วย driver; keyboard/visual/a11y ยังต้องตรวจ runtime |
| S-send | apps/desktop/src/app/tools/send/send.component.ts | add/edit, copy link, remove auth และ delete confirmation |
| S-item-password-history | libs/common/src/vault/services/cipher.service.ts::updateModelfromExistingCipher/adjustPasswordHistoryLength; libs/vault/src/components/password-history{,-view}/*; cipher-view/item-history/* | Login เก่าและ named Hidden ที่เปลี่ยนหรือลบ; ล่าสุดก่อน สูงสุด 5; passwordRevisionDate, color password, date และ Copy/Close |
| N-item-password-history | ../src/password_history.rs; ../src/vault_transfer.rs; ../src/desktop.rs; ../src/server.rs; ../src/gpui_preview.rs | local v4 metadata/server ciphertext; sensitive-access reader; GPUI dialog และ Copy recheck; source/core checks ดู VERIFICATION.md |
| S-ssh | apps/desktop/src/autofill/services/ssh-agent.service.ts | unlock wait, active-account check, approval scope และ remembered approval reset |
| S-account-switcher | libs/common/src/auth/account-switcher/default-account-switcher.service.ts และ account-switcher-entry.type.ts | รายการ known/not-logged-out accounts, email/server hostname, active/next-account resolution |
| S-fido | apps/desktop/src/autofill/services/desktop-fido2-user-interface.service.ts | pickCredential, confirmNewCredential, ensureUnlockedVault และ abort |
| S-clipboard | apps/desktop/src/platform/main/clipboard.main.ts | clipboard IPC และก่อน quit |
| S-clipboard-delay | apps/desktop/src/app/accounts/settings-dialog.component.ts/html; libs/common/src/autofill/services/autofill-settings.service.ts; libs/common/src/platform/services/system.service.ts | per-user local delay, default 5 นาที, 7 choices และ copy replacement/clear only exact match |
| S-minimize-copy | apps/desktop/src/app/accounts/settings-dialog.component.ts/html; apps/desktop/src/platform/services/desktop-settings.service.ts; apps/desktop/src/services/desktop-copy-listener.service.ts; apps/desktop/src/main/messaging.main.ts | per-user default false, copy listener ส่ง minimizeOnCopy แล้ว minimize เมื่อเปิด flag |
| N-clipboard-delay | ../src/clipboard.rs; ../src/gpui_preview.rs; ../src/desktop.rs | typed delay, canonical account settings แยกไฟล์, bounded/atomic save, owned monotonic deadline และ GPUI timer/copy helper |
| S-power | apps/desktop/src/main/power-monitor.main.ts | lock/suspend notifications |
| S-window | apps/desktop/src/main/window.main.ts | close/minimize/background |
| S-custom-fields | libs/vault/src/cipher-form/components/custom-fields/; libs/vault/src/cipher-view/custom-fields/; libs/common/src/vault/enums/field-type.enum.ts และ linked-id-type.enum.ts | Text/Hidden/Boolean/Linked, add/edit label, delete/reorder, viewPassword และ linked option order |
| N-custom-fields | ../src/custom_fields.rs; ../src/vault.rs; ../src/server.rs; ../src/desktop.rs; ../src/gpui_preview.rs | explicit drafts, source-row identity/fingerprint, preserve restricted/unknown ciphertext, encrypted local v3/read v1-v2, CR/LF display sanitation; reference editor/live API ยังขาด |
| N-overlay-navigation | ../src/gpui_preview.rs | left/right scroll handles + visible scrollbars; absolute overlay ไม่บีบ main; Close fixed, occlusion, dirty/dialog/Lock guards และ focus/Escape ตามคำสั่งผู้ใช้ |
| N-entry | ../src/main.rs และ ../src/native_entry.rs | default GPUI และ compatibility alias; แยก diagnostics/reference preview ก่อนเปิด vault |
| N-launch | ../src/launch.rs | parse OS arguments ครั้งเดียว; ปฏิเสธ unknown/conflict และรักษา preview CLI |
| N-account-state | ../src/account_state.rs | bounded versioned identity-only startup preference, atomic write และ known-account/local route resolution |
| N-totp | ../src/totp.rs; ../src/desktop.rs | offline code generation ด้วย caller time, permission และ premium gate |
| S-totp-form | libs/vault/src/cipher-form/components/login-details-section/login-details-section.component.html | masked authenticator field และ reveal |
| S-totp-view | libs/vault/src/cipher-view/login-credentials/login-credentials-view.component.html | verification code และ premium gate |
| S-totp-countdown | libs/vault/src/components/totp-countdown/totp-countdown.component.ts | display grouping, seconds และ low-time threshold |
| S-totp-sdk | [SDK source](https://sdk-api-docs.bitwarden.com/src/bitwarden_vault/totp.rs.html) | Base32/otpauth/Steam, algorithm/digits/period และ source vectors |
| N-main | ../src/egui_reference.rs | retained reference: welcome, server_login, lock, commit, library, integrations |
| N-server | ../src/server.rs | Endpoints, Session, sync และแก้ไข personal ciphers |
| N-desktop | ../src/desktop.rs | shared vault operations, lifecycle permissions และ atomic local delete/rollback |
| N-cache | ../src/server_cache.rs | versioned AES-GCM snapshot, account KDF, endpoint/email isolation, optional authenticated last_sync milliseconds (legacy None) และ atomic pending write |
| S-reprompt | libs/vault/src/services/password-reprompt.service.ts และ components/password-reprompt.component.ts/html; apps/desktop/src/locales/en/messages.json | protectedFields, proofOfDecryption, required field, autofocus, eye suffix, dialog title/description/OK/Cancel; desktop จำ cipherRepromptId |
| N-reprompt-dialog | ../src/gpui_preview.rs | deferred native dialog, scoped input Enter, stable Escape focus, credential entity reset/mask, late-proof cancellation, underlay gate และ dialog/SSH navigation guards |
| N-vault | ../src/vault.rs | local create/load/save, validation และ encryption |
| N-agent | ../src/agent.rs | key selection, approvals และ transport |
| S-ssh-form | libs/vault/src/cipher-form/components/sshkey-section/sshkey-section.component.ts และ .html | new draft สร้าง Ed25519, private readonly/reveal, clipboard import, public และ fingerprint |
| S-ssh-view | libs/vault/src/cipher-view/sshkey-sections/sshkey-view.component.html | private/public/fingerprint ตามลำดับและ Copy แยกช่อง |
| S-card-form | libs/vault/src/cipher-form/components/card-details-section/card-details-section.component.ts และ .html | Card 6 ฟิลด์, brand/month choices, pattern detection และ expiry year |
| S-identity-form | libs/vault/src/cipher-form/components/identity/identity.component.ts และ .html | Identity 18 ฟิลด์และ personal/identification/contact groups |
| N-structured | ../src/structured.rs | typed Card/Identity/BankAccount/Passport/DriversLicense, brand/year, source summaries, date display และ sensitive/Copy metadata |
| S-bank-account | libs/vault/src/cipher-form/components/bank-account-section/; libs/vault/src/cipher-view/bank-account-sections/; libs/common/src/vault/models/domain/bank-account.ts; libs/common/src/vault/enums/bank-account-type.ts | cipher type 6; ten encrypted fields; bank-name subtitle; source labels, four sensitive values and numeric PIN |
| S-table-subtitle | libs/common/src/vault/utils/cipher-view-like-utils.ts; libs/common/src/vault/models/view/card.view.ts; libs/common/src/vault/models/view/identity.view.ts; libs/vault/src/components/vault-items-table/vault-items-table.component.html | source secondary slot; localized BankAccount type + masked suffix overrides model bankName; Card brand/last digits; Identity first/last |
| N-table-subtitle | ../src/structured.rs; ../src/vault.rs; ../src/gpui_preview.rs; ../src/egui_reference.rs | shared table formatter; UI can_reveal guard before formatting; 56px GPUI rows and single item focus stop |
| S-document-items | libs/vault/src/cipher-form/components/passport-section/; libs/vault/src/cipher-form/components/drivers-license-section/; libs/vault/src/cipher-view/passport-sections/; libs/vault/src/cipher-view/drivers-license-sections/; libs/common/src/vault/models/domain/passport.ts; libs/common/src/vault/models/domain/drivers-license.ts | Passport 13 / License 11 encrypted fields, source order/labels/masks/Copy and name/location subtitles |
| S-document-date | libs/vault/src/cipher-form/components/date-field-group/ | month/day/year, numeric filters, all-or-nothing, four-digit year, day range, parse/combine and touched behavior |
| N-document-date | ../src/document_date.rs; ../src/gpui_preview.rs; ../src/egui_reference.rs | transient date drafts and three controls; untouched raw preservation; edited dates zero-pad; Save/dirty guards; touched timing and extreme imported dates not fully certified |
| S-structured-view | libs/vault/src/cipher-view/card-details/card-details-view.component.html และ view-identity-sections/view-identity-sections.component.ts | readonly field order, combined values, copy และ empty groups |
| S-card-number-pipe | libs/vault/src/pipes/credit-card-number.pipe.ts และ .spec.ts | แบ่งเลขตาม brand/length เฉพาะ display โดยไม่แก้ raw value |
| S-note-form | libs/vault/src/cipher-form/components/cipher-form.component.html และ components/additional-options/additional-options-section.component.html | Login section เฉพาะ Login; Secure note ใช้ shared item details และ Notes textarea 5 แถว |
| S-note-view | libs/vault/src/cipher-view/cipher-view.component.html และ additional-options/additional-options.component.html | ไม่มี Login credentials บน Secure note; Notes readonly และ Copy notes |
| S-ssh-approval | apps/desktop/src/autofill/components/approve-ssh-request.ts และ .html | ชื่อ key, process, Authorize/Deny และ focusWindow; native ยังระบุ process ไม่ได้ |
| N-check | ../src/self_check.rs | diagnostics ที่มีอยู่ |
| N-window | ../src/window_placement.rs | Windows restore monitor/relative geometry; จับคู่จอจากตำแหน่งก่อนชื่อ เพราะ Windows เปลี่ยนชื่อจอได้; unreachable titlebar ใช้จอหลัก; ไม่มี forced monitor 2 |
| N-gpui | ../src/gpui_preview.rs | native GPUI startup, ฟอร์มจริง, worker, draft guard และ SSH approval modal |
| N-send-ui | ../src/gpui_send.rs; ../src/gpui_send_form.rs | native Send list/filter/search และ drawer พร้อม Text/File workers, confirmation, draft/account/generation/Lock guards และ account-scoped link |
| S-item-share | apps/desktop/src/app/tools/share-item/desktop-share-item.presenter.ts; share-item-desktop.component.ts และ .html; libs/tools/share/src/services/share-link.service.ts; components/share-item-form/share-item-form.component.ts และ .html | entry/proof/Premium/Send Controls, email verification, 1h–30d, one-time, active links และลบลิงก์โดยตรง |
| S-auth-visibility | libs/auth/src/angular/login/login.component.html; libs/auth/src/angular/input-password/input-password.component.html; libs/components/src/form-field/password-input-toggle.directive.ts | suffix eye, click toggle, label และ initial masked state |
| S-editor-visibility | libs/vault/src/cipher-form/components/login-details-section/login-details-section.component.html; card-details-section/card-details-section.component.html; identity/identity.component.html | password/TOTP/card/identity sensitive inputs ใช้ password toggle suffix; viewHiddenFields จำกัด Login/TOTP |
| N-editor-visibility | ../src/gpui_preview.rs | typed secret targets, shared eye suffix/label focus; mask-only mutation, busy/unlocked/source/clone permission guards และ missing old TOTP guard |
| N-window-geometry | ../src/window_state.rs; ../src/window_placement.rs; ../src/gpui_preview.rs | Windows normal screen x/y/w/h + maximized persistence after move/resize debounce and accepted close; shared LOCALAPPDATA/Harbor Vault with executable-local legacy migration; restore saved monitor/relative geometry; primary recovery; bounded atomic non-secret file; path resolution แยก legacy migration และ capture preference, invalid/pending/path failure เป็น notice โดยไม่ block หน้าต่าง |
| N-auth-visibility | ../src/gpui_preview.rs; ../src/design.rs | independent master/confirmation eye buttons, disabled busy, shared credential reset กลับ masked; native a11y parity ยังไม่รับรอง |
| N-design | ../src/design.rs | Bitwarden light token และ Inter ที่ทั้งสอง renderer ใช้ร่วมกัน; [source design](9-design.md) |

## ระดับความมั่นใจ

| ประเภท | ความหมาย |
|---|---|
| พบใน source | พบ route/เงื่อนไข/call จริง; ยังไม่เท่ากับทดสอบ end-to-end |
| เกณฑ์รับงาน | BDD ระบุผลที่ต้องตรวจ; ไม่ได้เพิ่ม BDD runner |
| ยังไม่ทราบ | runtime flags, server version, สิทธิ์และ platform ต้องตรวจจริง |
| สถานะ Rust | อ่านจาก app/src ปัจจุบัน; remote และ OS compatibility ยังไม่รับรอง |

installer.nsh เป็น NSIS text ไม่ใช่ executable; หลักฐานเดิมอยู่ใน [MECHANICS](../MECHANICS.md)

Upload native checkpoint: gpui_attachment_upload.rs ใช้ picker generation ผูก account/item,
explicit Submit/Cancel และ worker เดิม; TransferControl ส่ง consumed-byte progress จาก Direct/Azure
retry/VerifyItem คงไฟล์ใน context เดิม; navigation/account/Lock/close ล้าง selection
Lock ก่อน commit ยกเลิก หลัง commit ซ่อนทันทีและจบ worker ก่อน lock; close หลัง commit ต้องรอ
Owned native 10 processes/503 frames ผ่าน; physical/pixels/a11y/live ยังไม่รับรอง.

Ownership migration metadata — checkpoint
Session/Desktop อ่าน candidate จาก Sync/cache: strict flag, SDK applicability,
earliest millisecond revision แบบ stable แล้วตรวจองค์กร Confirmed; นับ personal
รวม Trash/Archive และรายงาน missing default โดยไม่สร้าง collection.
Cache facts ใช้ marker 10; 8/9 เปิดโดยไม่ rewrite แต่ต้อง Sync ก่อนตัดสิน migration.
Owned metadata 380 cases/12 cache modes/0 HTTP ผ่าน. Backend transfer เพิ่มใน
server/ownership.rs และ Desktop: recheck account/target/proof, อัปเกรดทุกไฟล์เก่า
ก่อน share, commit ร่วมหลายไฟล์, Sync ยืนยัน และคง Trash/Archive. HTTP failure
ไม่ replay; unconfirmed echo ต้อง evict views ก่อน/หลัง Sync. ผ่าน 172 cases,
prototype 84 items/24 files, HTTPS 448 requests; Fix เดิม 72 cases/20 decrypts ผ่าน.
Leave backend เชื่อม Session/Desktop แล้ว: recheck account/context, PUT revoke-self
ครั้งเดียวแล้ว Sync; revoke สำเร็จล้าง org views/key metadata/runtime keys ก่อน/หลัง
Sync รวม failure/stale และ cache reopen โดยคง personal/other-org data. ไม่ต้องมี
คีย์ขององค์กรที่ออก. Owned 96 cases/88 HTTPS ผ่าน; transfer regression 172/84/24 ผ่าน.
Event source 19 cases ผ่าน. Native gpui_ownership.rs เปิด transfer/Leave dialogs
หลัง unlock/Sync และ defer dirty editor/Settings; action ผูก account/context/stage/
generation, proof เดิม, Sync-and-review หลัง committed error และ Lock/close guards.
ผ่าน owned 9 processes/248 frames/12 prototype items/17 HTTPS; direct production
handlers พร้อม real Escape/WM_CLOSE/account switch. Physical/pixels/a11y/live และ
acceptance queue/upload ต่อแล้วตาม checkpoint ล่าสุด; full enforcement parity ยังไม่รับรอง.
Snapshot ไม่ใช่สิทธิ์เขียน และไม่มีการเปลี่ยนสมาชิกองค์กรจริงใน probes.


Ownership acceptance events — checkpoint ล่าสุด

| ส่วน | พฤติกรรมและหลักฐาน |
|---|---|
| N-ownership-events | src/ownership_events.rs และ src/server/events.rs: event 1618 หลังโอนสำเร็จและยัง Unlock เมื่อ useEvents; queue ผูก account ใน encrypted payload 11; legacy 8–10 อ่านได้โดยไม่ rewrite และต้อง Sync ก่อน migration |
| BR-ownership-events | จำกัด 10,000 records; transfer ที่ต้องเก็บ event ตรวจ capacity ก่อนเขียน; upload ครั้งละ 100, HTTP 200 เท่านั้น, ไม่ตาม redirect, failed/unattempted คงใน cache; acknowledgement persistence ผิดพลาดคืน batch และแจ้งว่าอาจส่งซ้ำ |
| N-ownership-event-ui | รอบ 60 วินาทีขณะ Unlock; defer editor/dialog/picker; ไม่ต่อ idle time หรือแทน foreground status; explicit Lock ระหว่าง committed transfer ไม่สร้าง event |
| V-ownership-events | checks/ownership-events-result.json: 96 backend cases/12 cache modes/80 HTTPS; native 9 processes/278 frames/21 HTTPS; 6 gates/29 existing tests; audit: bun checks/ownership-events-verify.js |
| ขอบเขตค้าง | endpoint override UI, broader event kinds, physical input/pixels/a11y/live และ full enforcement/application parity ยังไม่รับรอง; รัน exhaustive transfer ซ้ำกับ source ชุดนี้ผ่าน 172 cases/84 prototype items/24 files/448 HTTPS และ Leave 96 cases/88 HTTPS |


Cipher view events — checkpoint ล่าสุด

| ส่วน | พฤติกรรม/หลักฐาน |
|---|---|
| N-cipher-view-event | Desktop/Session collect_cipher_event และ GPUI select_item: event 1107 เฉพาะรายการจริงที่เปิดใหม่, useEvents และบัญชี Unlock; ไม่ log จาก render/Sync/รายการเดิม/draft ใหม่; ปิดแล้วเปิดอีกครั้งนับใหม่ |
| BR-cipher-view-event | reprompt/restricted secret access ไม่เปลี่ยนจาก metadata view; personal, disabled organization และ Locked ไม่สร้าง event; cipher UUID ผ่าน validation; queue ผูก account และอยู่ใน encrypted cache |
| N-cipher-event-cache | payload 12 สำหรับ cipher metadata; acceptance payload 11 ยังเปิดได้; exact predecessor header/event reject format ใหม่ และ authenticated downgrade เป็น 11 ถูกปฏิเสธ |
| V-cipher-view-event | checks/vault-view-events-result.json: source 6, backend 184 รวม view 80; acceptance cache 12/view cache 24; HTTPS 88; native 9 processes/315 frames/23 HTTPS; prototype 12 items; 6 gates/29 tests; audit: bun checks/vault-view-events-verify.js |
| ขอบเขตค้าง | copy/reveal events และ custom endpoint UI; large-vault selection latency ของ synchronous cache persistence ยังไม่วัด; guarded native navigation + Escape ผ่านสองครั้งและล้าง password; failure เดิมเกิดจาก fixture ข้าม modal guard แล้วแทน input ที่มี focus; physical/pixels/a11y/live และ full application parity ยังไม่รับรอง |

| Reprompt Escape diagnosis | checks/reprompt-escape-result.json: production source/exe ไม่เปลี่ยน; 1 process/85 frames/2 prototype items/2 HTTPS; guarded Escape ยกเลิกสองครั้ง, ปิดกั้นการเปลี่ยนรายการระหว่าง dialog และล้าง password; forced direct-selection control ทำซ้ำปัญหาเดิมได้; ไม่รับรอง physical/pixels/a11y/live |


Copy/reveal events — checkpoint ล่าสุด

| ส่วน | พฤติกรรม/หลักฐาน |
|---|---|
| N-cipher-action-events | ownership_events.rs เพิ่ม 22 typed source kinds; server/events.rs ตรวจ sensitive-access เพิ่มจาก metadata view; gpui_events.rs route จาก Copy/Show และ existing edit; Hide/new/clone/generated values ไม่สร้าง event |
| BR-action-mapping | ไม่สร้าง Copy event ให้ card number, username, TOTP code, SSH keys และ legacy Identity fields; source copy เกิดก่อนเก็บ event จึงรายงาน persistence error โดยไม่ undo งาน clipboard |
| N-action-cache | encrypted queue ยังใช้ payload 12; exact previous Viewed-only enum ปฏิเสธ kind ใหม่; cache เปิดซ้ำไม่ rewrite และ source Viewed เดิมยังอ่านตรง |
| V-action-events | checks/vault-action-events-result.json: source 80 executed cases + 5 inspected callsites; backend 392 cases/24 action cache modes/96 HTTPS; native routing 3 processes/512 frames/2 HTTPS; 6 gates/29 existing tests; audit: bun checks/vault-action-events-verify.js |
| ขอบเขตตรวจ native | production post-action routing และ actual edit/new/clone forms, permission/Lock/account และ cache/HTTP failure; checkpoint เดิมยังไม่เรียก buttons; checkpoint ล่าสุดด้านล่างเรียก rendered callbacks พร้อม memory clipboard แล้ว โดยไม่ใช้ system clipboard |
| ขอบเขตค้าง | actual buttons/clipboard, physical/pixels/a11y/live, large-vault persistence latency, event kinds อื่น/custom endpoint UI และ full application parity |


Rendered button callbacks — checkpoint ล่าสุด

| ส่วน | หลักฐาน/ขอบเขต |
|---|---|
| V-native-buttons | checks/vault-buttons-result.json: 197 rendered callbacks/4 native processes/990 frames; eight detail/editor kinds ใน normal และ events-disabled; event kinds 22 + Viewed; 2 HTTPS failure/retry requests |
| V-button-guards | disabled/proof ไม่เขียน memory clipboard; Hide ไม่เพิ่ม event; new/clone ไม่ log edit reveal; callback เดิมหลัง Lock/เปลี่ยนบัญชีไม่ copy หรือ log; cache failure คง Copy value/status และ retryable queue |
| Harness | owned gpui-component 0.5.1: 210/211 files คงเดิม, callback และ disabled guard เดิมถูก capture; app clipboard read 2/write 2 จุดใช้ process memory; source 119 files/root dependencies/exe ไม่เปลี่ยน; six gates/29 tests เดิมยังตรง hash |
| Audit | bun checks/vault-buttons-verify.js; AC headings 142 และ ordered links 35 คงเดิม |
| ค้าง | Copy username ใน details และ TOTP-code callback มี checkpoint ใหม่ด้านล่าง; physical pointer/hit testing/pixels/a11y/live, large-vault latency และ remaining source parity ยังไม่ครบ; ไม่แตะ system clipboard |


Login username Copy — checkpoint ล่าสุด

| ส่วน | พฤติกรรม/หลักฐาน |
|---|---|
| N-login-username-copy | gpui_preview.rs เพิ่ม Username row/Copy username เฉพาะ Login ที่ username ไม่ว่าง; copy จาก current displayed metadata หลัง item_access Allowed โดยไม่พ่วง viewPassword; ใช้ clipboard lifetime/minimize เดิม และไม่สร้าง event |
| BR-username-copy | ไม่เปลี่ยน whole-item reprompt; stale selected ID, Lock, worker, non-Login หรือ empty value ห้าม copy; Unicode/ช่องว่างคงเดิม; ไม่แก้ backend/data format/dependencies |
| V-username-copy | checks/login-username-result.json: source directive/listener 3 cases; native 6 processes/1116 frames/212 callbacks รวม Copy username 5 และ TOTP code 4; normal/empty/proof/restricted/events-disabled/Unicode, held worker/selection/Lock/account และ cache retry ผ่าน; 6 current gates/29 tests |
| Audit | bun checks/login-username-verify.js; ย้อนเฉพาะ controller/username row แล้ว source byte ตรงก่อนแก้; AC headings 142 และ ordered links 35 คงเดิม |
| ค้าง | username ใน table/context menu, system clipboard/physical hit testing/pixels/a11y/live, large-vault latency และ full source parity ยังไม่ครบ |
