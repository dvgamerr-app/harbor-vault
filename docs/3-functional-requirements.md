[← กลับ index](0-index.md)

# ความสามารถและช่องว่าง

| FR | ผู้ใช้ | การทำงาน | หลักฐาน / สถานะ |
|---|---|---|---|
| FR-native-login-approval | เจ้าของ server vault ที่ unlock แล้ว | Security → Review login requests → fingerprint/device/location/time → Confirm access หรือ Deny access | S-login-approval / N-login-approval; refetch และตรวจบัญชี/key/expiry ก่อน authenticated PUT; ไม่ส่ง plaintext key/hash |
| FR-native-device-login | เจ้าของบัญชีบน known device | Login with device → fingerprint/wait → push/refetch → token/OTP → vault; Resend หลัง 12 วินาที; Back ทิ้ง context และกลับมาสร้าง request/fingerprint ใหม่ตาม Desktop Noop cache | S-device-login / N-device-login; legacy/V2 original-key HTTPS/WSS และ GPUI มีหลักฐานใน VERIFICATION.md; ไม่มี password wrapping เป็น online-only; authenticated SSO ใช้ type 0 เช่นกันแต่ refetch ด้วย bearer โดยไม่ขอ token ใหม่; admin requester type 2 เชื่อมแล้วพร้อม protected restart และ one-time cleanup |

| FR | ผู้ใช้ | การทำงาน | หลักฐาน / สถานะ |
|---|---|---|---|
| FR-native-password-policy | บัญชีที่องค์กรกำหนด master password policy หรือ admin reset | ประเมิน identity/2FA policy แล้วเข้า native change-password; current/new/confirm/hint, warnings, applicable org policy, update wrapping ของ key เดิมแล้ว logout | N-password-policy / N-password-change; evaluator 47 cases, SDK eligibility 160 cases และ public Desktop HTTPS 30 flows; live/visual/a11y ยังไม่รับรอง |
| FR-native-signup-flow | ผู้สมัครบัญชี server | Start/CheckEmail/Password/คำเตือน/Expired/Created ใน GPUI พร้อม worker และ auto Login/2FA/Sync/cache | N-registration-flow; AC-native-signup-flow; 50 fake HTTPS requests และ SDK เปิด keys ผ่าน; manual email-link entry มีแล้ว ส่วน OS link delivery, live account และ pixel/a11y ยังไม่รับรอง |
| FR-native-signup-preflight | ผู้สมัครบัญชี server | อ่าน registration gate/consent defaults ตรวจ password/confirm/hint ผูก email link กับ selected origin/path และตรวจ exposed password แบบ prefix-only | N-registration-preflight; AC-native-signup-preflight; source models/forms และ 19 fake HTTPS requests ผ่าน; strength parity ตรวจ source 130 cases แล้ว; preflight evidence แยกจาก AC-native-signup-flow |
| FR-native-v2-vault | เจ้าของ personal server vault | signed V2 Login/Sync/read/edit/create/clone/export/cache ผ่าน native backend; ตรวจ state ซ้ำตอน unlock และรักษา item key/attachments | N-v2-vault; AC-native-v2-blob-codec; 8 ชนิด/12 SDK-verified writes/44 fake HTTPS requests; org/PAM/key rotation, V2-specific 2FA และ live/native visual ยังไม่รับรอง |
| FR-native-panel-overlay | ผู้ใช้ native | navigation มี scrollbar; รายละเอียดและฟอร์มขวาซ่อนจนเปิดใช้งาน แล้วลอยเหนือ main โดยไม่บีบตาราง; Close อยู่กับที่และ body เลื่อนแยก | คำสั่งผู้ใช้; `VaultUi::sidebar/floating_details/render`; AC-native-overlay-navigation |
| FR-custom-fields-edit | เจ้าของคลัง | GPUI เพิ่มชนิด/ชื่อ แก้ชื่อและค่า ลบ เรียงด้วย Move up/down; local v3 และ personal server payload | source cipher-form/custom-fields; `src/custom_fields.rs`, vault/server/desktop/GPUI; AC-custom-fields-edit; reference editor และ live API ยังไม่รับรอง |
| FR-custom-fields-view | เจ้าของ personal server vault | อ่าน Text/Hidden/Checkbox/Linked ตามลำดับเดิม; Hidden มี Show/Hide และ Copy ตามสิทธิ์; Linked แสดงชื่อ property | source `libs/vault/src/cipher-view/custom-fields/*`; `src/custom_fields.rs`, `Session::custom_fields`, native drawers; GPUI editor/local v3 เพิ่มแล้ว; reference editor/org events ยังไม่พอร์ต |
| FR-passport | เจ้าของคลัง | สร้าง/ดู/แก้/clone Passport 13 ฟิลด์; ซ่อน passport number และ national identification number | S-document-items, N-structured, N-server; personal type 8; core/native evidence ใน VERIFICATION.md; ไม่รับรอง live server |
| FR-drivers-license | เจ้าของคลัง | สร้าง/ดู/แก้/clone License 11 ฟิลด์; ซ่อน license number และรักษาศูนย์นำหน้า | S-document-items, N-structured, N-server; personal type 7; core/native evidence ใน VERIFICATION.md |
| FR-document-date | ผู้ใช้ | วันที่เกิด/ออก/หมดอายุแยกเดือน วัน ปี; ว่างทั้งหมดได้ แต่ไม่ครบหรือผิดปฏิทินต้องไม่บันทึก | S-document-date, N-document-date; คง raw ที่ยังไม่แก้; dirty guard ต้องเห็น partial draft; blur/a11y parity ยังไม่ครบ |

| FR | ผู้ใช้ | การทำงาน | หลักฐาน / สถานะ |
|---|---|---|---|
| FR-bank-account | เจ้าของคลัง | สร้าง/ดู/แก้/clone Bank account; 10 ฟิลด์ตามต้นแบบ, account type 7 ค่า, PIN เป็นเลข ASCII, sensitive 4 ช่อง masked | S-bank-account, N-structured, N-server, N-gpui; core encrypted round-trip/permissions ผ่าน; native และ live-server status ดู VERIFICATION.md |
| FR-table-subtitle | ผู้ใช้ | แสดง secondary text ตามชนิดรายการใต้ชื่อ; Bank account ใช้ประเภทและเลขท้ายแทน bankName; guard เดิมต้องอนุญาตก่อน format | S-table-subtitle, N-table-subtitle; source comparison/native status ใน VERIFICATION.md |

FR ระบุขอบเขตต้นแบบและงาน native; สถานะ implementation แยกไว้ในแต่ละแถว
Feature: วงจร Desktop · MVP: ต้นแบบ / MVP1 ตามแถว · Latest: New

| Key | Actor | เงื่อนไข/Trigger | ผลลัพธ์ | Error/ข้อยกเว้น | หลักฐาน | สถานะ Rust |
|---|---|---|---|---|---|---|
| FR-native-session-timeout | เจ้าของ local vault หรือบัญชี server | Security → Session timeout | numeric presets, Custom ชั่วโมง/นาที, idle/sleep/system lock/restart/Never; action Lock หรือ Log out (server); ตัวเลขนับเมื่อไม่ focus | invalid/custom 0/overflow ไม่เปลี่ยนค่าที่ใช้; failure คืนค่าก่อนหน้า; organization maximum-timeout policy จำกัดตัวเลือก | S-session-timeout, N-session-timeout | default On system idle (Windows, ไม่มี input 5 นาที) ใช้กับบัญชีที่ยังไม่เคยเลือก; ระบบอื่นหรืออ่านค่าไม่ได้ใช้ 5 นาที; OS events เฉพาะ Windows; ยังไม่ได้ตรวจ sleep/lock จริง และ policy ตรวจด้วยการ inject เท่านั้น |
| FR-settings-minimize-copy | เจ้าของบัญชี | Account preferences → Minimize when copying to clipboard | Copy ที่อนุญาตคัดลอกค่าก่อน minimize เมื่อเปิด; ปิดแล้วไม่ minimize | Copy ที่ถูกปฏิเสธ/clear ไม่ย่อ; save fail คงค่าเดิม; delay ไม่หาย | S-minimize-copy, N-clipboard-delay, N-gpui | checkbox + shared Copy helper ทุกชนิด; ค่าแยกบัญชี default off และ legacy read ไม่มี rewrite; ดูผล native ใน VERIFICATION.md |
| FR-native-settings-dialog | ผู้ใช้ที่ unlock แล้ว | เปิด Settings โดยไม่มี dirty draft/operation/dialog อื่น | dialog 3 แท็บตาม Desktop; Close/Escape กลับหน้าและรายการเดิม | Lock ปิด dialog; save preference fail แสดงใน dialog; ไม่เปิด SSH approval ทับ | S-settings, N-gpui | Security/session, Account/clipboard, App/SSH/Windows Allow screenshots และ tab keyboard มี; capture default อนุญาต, preview 10 วินาทีและ persist เมื่อ OK ร่วมทุกบัญชี; PIN/biometrics/theme/background/autotype ยังขาด |
| FR-settings-clipboard-delay | เจ้าของบัญชี | GPUI Settings → Account preferences → Clear clipboard | เลือก Never/10/20/30 วินาที/1/2/5 นาที; default 5 นาที; จำแยกบัญชีในเครื่อง | save fail คงค่าเดิม; corrupt settings ไม่เขียนทับ; expiry ไม่ล้างข้อความที่ถูกแทนแล้ว | S-clipboard-delay, N-clipboard-delay | core 7 delays/account isolation/failure ผ่าน; native 10 วินาที/replacement/Never/Lock/exit/restart/save-failure rollback ผ่าน; live account ยังไม่ตรวจ |
| FR-native-design-align | ผู้ใช้ | เปิดหน้าที่มีอยู่ใน GPUI/egui | ใช้ Bitwarden light token, Inter, navy navigation, table/drawer และ auth card | route ที่ยังไม่พอร์ตไม่แสดงว่าทำงานแล้ว | S-design-refresh, S-design-tokens, S-design-layout, S-note-form, S-note-view; [รายละเอียด](9-design.md) | ปรับหน้าที่มีอยู่; Secure note ไม่มี Login fields ที่ว่างและมี Copy notes; ไม่ใช่ full route/pixel parity |
| FR-desktop-start-route | ผู้ใช้ | เปิดแอปตามสถานะ active account | หน้า Login / Unlock / Vault / TDE | migration ล้มเหลวไม่ถือว่าเปิดสำเร็จ | S-entry, S-main, S-redirect, N-entry, N-launch, N-account-state | GPUI คืน locked route ของ local/saved identity ที่จำไว้; auth-only SSO refresh เมื่อจำเป็นและ revalidate profile ก่อน locked route; trusted SSO เปิดได้เมื่อ device proof และ server wrapping ผ่านเท่านั้น; missing account ไป known account/local; diagnostics/reference preview แยกก่อน vault IO; SSO/TDE/full route parity ยังไม่ครบ; Windows GPUI คืน monitor/position/size ที่จำไว้; ไม่มี forced monitor 2 |
| FR-auth-environment-select | เจ้าของบัญชี | เลือก region หรือ self-hosted ก่อน Login | ใช้บัญชีกับ environment ที่เลือก | เปลี่ยน region ต้องไม่ใช้ prelogin เก่า | S-login, S-routes | มี US/EU/self-hosted HTTPS; ไม่มีหน้าตั้ง endpoint แยกรายบริการ |
| FR-auth-password-login | เจ้าของบัญชี | อีเมลและรหัสผ่านตามบัญชี | challenge หรือคลังตาม auth result | ผิดหรือ network error ต้องแสดง error | S-login | มี password → new-device OTP → Authenticator/Email/YubiKey OTP และ cached Unlock; HTTPS fixture/native และ live Vaultwarden 1.38.0 local ผ่าน; ยังไม่ทดสอบ Bitwarden cloud |
| FR-auth-challenge-complete | เจ้าของบัญชี | server แจ้ง 2FA หรือ new-device verification | ไปขั้นตอนยืนยันก่อนคลัง | ห้ามข้าม challenge | S-login, S-routes | มี new-device OTP → Authenticator/Email/YubiKey OTP, Email auto-send/Resend และ modal เลือกวิธีที่ server แจ้ง; SSO รองรับ OTP สามวิธีเดียวกัน; memory-only proof 5 นาที, retry/Cancel/Lock; provider อื่นยังขาด; recovery/remember ดู FR ที่เกี่ยวข้อง; ForcePasswordReset เข้า restricted native change-password; Key Connector ที่ enroll แล้วเปิดด้วย SSO original-key proof; บัญชีใหม่ผ่าน domain confirmation/V1/V2 enrollment/retry แล้ว existing-master SSO ผ่าน restricted organization/domain migration แล้วและรักษา user key เดิม |
| FR-auth-remember-device | เจ้าของบัญชี Windows | เลือก Don't ask again บน Authenticator/Email/YubiKey | ส่ง remember=1 และจำ token จาก server ด้วย DPAPI; Login ใหม่ใช้ provider 5 โดยยังต้องมี password/token/key/Sync | 2FA response ล้าง scoped proof; load fail รายงานแล้วใช้ online verification, save fail แจ้งแยกแต่คง authenticated success; Cancel ก่อน commit ไม่บันทึก | S-remember-device, N-remember-device | มี Windows DPAPI, 2 native processes และ HTTPS fixture; server ตัดสิน 30 วัน; OS อื่น/live account/physical/a11y ยังไม่รับรอง |
| FR-native-browser-host | ผู้ใช้ desktop | เปิดแอปแล้วเตรียม native browser discovery | Chrome/Firefox manifests + worker และ source Windows browser keys | คง owner เดิมและไฟล์ modified/pending; ไม่มี key/token ใน manifest | NativeMessagingMain; src/browser_host.rs; VERIFICATION.md | source/core 6 groups + GPUI 6 flows และ manifest-launched encrypted Discover 4 RPCs ผ่านบน fake registry; native registry IO/installed browser/dev IDs/Appx/OS อื่นยังไม่รับรอง |
| FR-auth-alternative-login | เจ้าของบัญชี | บัญชีและ platform รองรับ | browser/callback → SSO token/OTP → native master-password unlock สำหรับบัญชีที่มี master password | callback หรือ proof ไม่ผ่านไม่เปิด/cache vault; authentication ยังไม่ใช่ decryption | S-sso, N-sso, S-login, S-routes | มี native dev localhost/PKCE, supported OTP/remember Windows และ master proof; Windows auth-only DPAPI/restart/refresh <5 นาทีหรือหมดอายุ → profile revalidation → locked route; ค้างหน้าก่อน Unlock ใช้ refresh/profile guard เดิมและเก็บ failed check จนผ่าน; TDE ที่มี master password เข้าหน้า Device approval และเลือก Use master password ได้; device approval/Windows trust enrollment เชื่อมแล้วและจำข้าม Lock/logout; admin requester type 2 จำคำขอและตรวจ approved proof ก่อน device trust แล้ว; Key Connector enrolled unlock/Lock/restart เชื่อมแล้ว; new-account confirmation และ V1/V2 enrollment ผ่าน 23 Desktop HTTPS cases/18 native executions ด้วย root lock รวม source-style V2 retry และกันเขียนซ้ำเมื่อ server รับ keys แล้ว; existing-master migration ผ่าน 30 HTTPS cases/11 native executions พร้อม modal ออกจากองค์กรและล้าง old password cache; JIT, shared unlock, automatic SSO discovery และ packaged protocol callback ยังไม่ครบ |
| FR-auth-account-onboarding | เจ้าของบัญชี | เลือก SignUp / FinishSignUp / PasswordHint | ไป flow ของบัญชีตาม route | คำใบ้ไม่ใช่ plaintext vault recovery | S-routes, S-registration, N-registration | มี native Password hint/Signup cards/CLI handoff/auto Login/challenges/Sync/cache ตามหลักฐานก่อนหน้า; OS link delivery ยังขาด; invite acceptance เป็น web-only และ Desktop ใช้ Noop |
| FR-native-registration-service | เจ้าของบัญชีที่ยังไม่ sign-in | Start / verification-email-clicked / Finish | identity HTTPS, null/204 → CheckEmail หรือ token → context ผูก email/server; SDK V2 keys + authentication/unlock request | ไม่มี raw password/bearer/cookie ใน registration request; ไม่เปิด/cache vault ก่อน Login/proof; active vault/challenge/SSO ปฏิเสธ | S-registration, N-registration | service และ native Signup end-to-end มี source/SDK/fake HTTPS/native controller evidence ใน VERIFICATION.md; live account/OS link/pixel/a11y ยังไม่รับรอง |
| FR-native-password-prelogin | เจ้าของบัญชี server | เริ่ม password Login | GET config ครั้งเดียวแล้ว POST identity/accounts/prelogin/password; flag false ใช้ email salt, true ใช้ server salt และ null/missing fallback email; nested unlock KDF/salt แยกจาก auth | normalize salt ตอน derive; malformed nested data ไม่ fallback Key; unsafe KDF ไม่ส่ง token proof; unsupported modern endpoint 404/405 เท่านั้นใช้ API เดิม | S-password-prelogin, N-password-prelogin | source 24 inputs/12 master vectors/5 normalization และ HTTPS direct/challenge/cache 9 flows; personal V2 state/blob/Sync/write/cache เชื่อมและตรวจใน N-v2-vault แล้ว; OS Signup link delivery/org-PAM/key rotation ยังขาด |
| FR-auth-password-hint | ผู้ใช้ที่หน้า sign-in | เปิด Get master password hint ของ server ที่เลือก | native email/Request hint/Cancel; HTTP success กลับ Login พร้อมข้อความตาม source; ไม่เปิดคลัง | required/contains @, native bounds/control guard; HTTP/transport error คง form; Cancel ไม่รับ late success และไม่ undo email ที่ส่งแล้ว | S-password-hint, N-auth-help | source 7 cases + HTTPS/no bearer/email-only และ native Enter/error/retry/Escape/Cancel ผ่าน; ไม่ส่งอีเมลจริง |
| FR-auth-recovery-handoff | ผู้ใช้ที่ pending 2FA | เลือก Use your recovery code บน Authenticator/Email/YubiKey | เปิด /#/recover-2fa ของ web vault environment เดิมด้วย system browser โดยไม่แนบ credentials | busy/new-device/unlocked ปิด; unsafe URL ปฏิเสธ; challenge/deadline คงเดิม | S-auth-recovery, N-auth-help | source environment/URL 6 cases + native launch collector ผ่าน; ไม่มี recovery API ภายใน desktop และยังไม่รับรอง browser/account recovery จริง |
| FR-session-vault-unlock | เจ้าของบัญชี | บัญชี Locked และมีวิธี unlock ที่ใช้ได้ | เข้าคลังหลังตรวจสำเร็จ | PIN/biometrics ที่ไม่พร้อมต้องไม่อ้างว่าสำเร็จ | S-unlock, S-routes, S-account-switcher | local และ saved server cache ใช้ master password; GPUI เลือก email/server จาก saved-account picker ได้; บัญชี server ที่บันทึกไว้ใช้ PIN หรือ Windows Hello ได้ (FR-native-quick-unlock); local vault ไม่รองรับ |
| FR-session-account-switch | เจ้าของหลายบัญชี | เลือกอีกบัญชี | route และ sync ตามสถานะบัญชีเป้าหมาย | ไม่แสดงความลับหรือใช้ approval ของบัญชีเดิม | S-app, S-ssh, S-account-switcher, N-account-state | GPUI จำ MRU/status/max-five และเก็บ keys/idle/suppression เดิม; guard ห้าม Switch/Add ขณะ Delete/Archive/dirty edit/Settings/password hint ผ่าน 10 native cases พร้อม 14 manual regressions โดย Sync failure คง target และ cancel ล็อก target จริง; generic runtime recovery, auth/modal อื่นและภาพ/a11yทุกหน้ายังไม่ครบ |
| FR-vault-sync-refresh | เจ้าของบัญชี | manual sync / notification / ตามรอบ | สะท้อนข้อมูลของบัญชี active | แจ้ง sync failure | S-app | manual และ background Sync มี; push จาก server เป็นตัวกระตุ้น Sync (ผ่าน live local Vaultwarden); check ทุก 5 นาที/threshold 6 ชั่วโมง/revision-aware, old cache ไม่มี last_sync ต้อง full Sync เมื่อถึงรอบ; cached Unlock ไม่ใช้ networkทันที; defer draft/dialog, worker ไม่รีเซ็ต idle และ Lock ปฏิเสธ late unlocked result; source/core/native evidence ใน VERIFICATION.md; offline write queue ไม่มีในต้นแบบจึงไม่ทำ |
| FR-vault-search-filter | เจ้าของ / สมาชิก | คลังปลดล็อก | ผลตามข้อความ ชนิด favorites trash archive และ scope | empty และ no results ต้องแยกกัน | S-vault, S-login-subtitle, S-vault-advanced, S-filter-folder, S-folder-chip | GPUI Search แบบ AND หลายคำ, lowercase/NFD, notes/ID prefix; Login hostname-only/ข้าม regex และ English threshold/CJK; folder ใช้ selector; typed subtitle/Bank name ผ่าน gate และ recoverable errors; FIDO2 fallback basic/table ตาม first credential ผ่าน gate แล้ว; protected uri/uris redaction แก้แล้ว; locale อื่นยังขาด; debounce 100 ms + distinct query แล้ว; Lock/folder reset ยกเลิก pending query; Lunr > เชื่อม GPUI/reference แล้ว: field/wildcard/fuzzy/boost, ชื่อ custom + Text, attachment, SSH fingerprint/FIDO2 fallback (advanced); source/proof/native checks ผ่าน; cache สอง ordered-ID scopes + latest query; ล้างก่อน data/proof/worker/Lock และ session drop; same-count edit/same-ID account/source/native proof checks ผ่าน; broad performance/source runtime ยังไม่รับรอง; nested chip/subtree selection/partial/counts OR แล้ว AND กับ Search/category/exact folder route; virtual rows 56px ใช้ filtered model เดียวสำหรับ cursor/count/selection พร้อม Arrow/Home/End, Enter/reprompt และ Space/500 cap ที่ผ่าน 10 native keyboard cases; folder-filter tree มี roving focus/Arrow/Home/End/Left/Right/Enter/Space/* และ Clear focus แล้ว; sidebar/global keyboard, platform a11y, locale และ org ยังขาด |
| FR-vault-folder-manage | เจ้าของ | ปลดล็อก personal vault | My folders root/search/create/edit/delete และ child cards/breadcrumbs | delete ย้าย items ไป No folder; failed local save rollback; ambiguous server ให้ sync ก่อน retry | S-folder-manage, S-folder-tree | GPUI folder CRUD/tree/cards และ selected Add to folder มีแล้ว; searchable ID/duplicate labels/No folder หลัง fresh proof, one commit/request พร้อมตรวจผล; live account/org ยังขาด |
| FR-vault-credential-read | ผู้มีสิทธิ์ | เลือกรายการและผ่าน reprompt ที่กำหนด | ดูรายละเอียด copy username/password/TOTP หรือ URI ตามสิทธิ์ | decrypt failure และไม่มีสิทธิ์ไม่เผยค่า | S-vault, S-structured-view, S-card-number-pipe | รวม Name/Address และ Expiration พร้อม grouped number สำหรับ display; Copy ใช้ค่าเดิม; reprompt/hidden/read-only ยังครอบ typed values; GPUI มี TOTP edit/grouped code/countdown/Copy สำหรับ local และ server ที่มี profile.premium; QR capture/organization entitlement ยังไม่มี |
| FR-vault-credential-save | ผู้มีสิทธิ์ | แบบฟอร์มตามชนิดและ policy | รายการที่บันทึกแล้ว | ยกเลิกหรือ save fail ไม่แจ้งว่าสำเร็จ | S-vault, S-cipher, S-clone, S-login-uris, N-login-uris | local/server typed records และ clone; GPUI URL Add/Remove/Move, match select + advanced confirm/cancel; unknown preserved; checksum/origin/revision/cache/clone probes ผ่าน; local v2 ป้องกัน writer เก่าทิ้ง URL; live server ยังไม่รับรอง |
| FR-vault-attachment-upload | เจ้าของ full individual server item | current proof และ explicit edit; personal Premium หรือพื้นที่องค์กร | เลือกไฟล์ไม่เกิน 500 MiB และไม่ซ้ำชื่อ แล้วสร้าง slot/upload/Sync | cache เก่าไม่มีข้อมูลพื้นที่ต้อง Sync; fresh org storage ไม่ขึ้นกับ Premium ผู้ใช้; viewPassword/delete ไม่ใช่สิทธิ์ Upload | S-attachment-upload, N-attachment-upload-storage | server transfer ผ่าน 195 cases/24 crypto contexts/170 prototype decrypts/588 HTTPS requests; storage source 18/backend 156/cache 12 combinations และ 6 root gates ผ่าน; GPUI chooser/selected-file/Submit/Cancel/progress ผ่าน 10 processes/503 frames; retry/late actions/account/Lock/close และ current-source Download/Fix/Delete regressions ผ่าน; physical/pixels/a11y/live ยังไม่รับรอง |
| FR-vault-attachment-delete | เจ้าของ full individual server item | current item proof และ explicit edit/delete permission | ยืนยันลบไฟล์เดียวและ Sync ก่อนแจ้งสำเร็จ | Cancel/context change ไม่ลบ; malformed/partial/wrong-ID response ไม่คง full item เก่า; metadata error และ hidden password ไม่ยกเลิกสิทธิ์ Delete | S-attachment-delete, N-attachment-delete | ผ่าน backend/cache 480 cases, HTTPS 624 requests และ native 8 processes/433 frames; physical/pixel/a11y/live และ admin/emergency/PAM ยังไม่ครบ |
| FR-vault-attachment-download | เจ้าของ full individual server item | current item proof/view-password access และ per-file key | เลือกปลายทางใหม่แล้วได้ authenticated plaintext bytes | MAC/URL/access/cancel failure ไม่สร้างไฟล์; path เดิมและชื่อชนระหว่าง download ไม่ถูกทับ; late picker ไม่เขียนหลัง Lock/close | S-attachment-download, N-attachment-download | ผ่าน 24 crypto contexts/504 cases, 72 prototype decrypts/byte comparisons/cache reopens, HTTPS 511 GETs และ GPUI 4 processes; admin/emergency/PAM, overwrite/auto-rename, remembered folder และ physical/visual/live ยังไม่ครบ |
| FR-vault-attachment-fix | เจ้าของ full server item | item reprompt และ current attachment access | Fix encryption อัปโหลด ciphertext/key ใหม่ก่อนลบไฟล์เดิม แล้ว Sync ยืนยัน | error/cleanup/Sync failure ไม่อ้างสำเร็จ; Lock ซ่อนข้อมูลและ close รอเมื่อ commit แล้ว | S-attachment-fix, N-attachment-fix | ผ่าน owned legacy-parent 72 cases/20 prototype decrypts/cache reopens, HTTPS 346 requests, GPUI 3 processes; general attachment management/automatic org migration, modern-parent legacy files และ org/PAM-specific acceptance ยังไม่ครบ |
| FR-vault-folder-share | สมาชิกองค์กร | สิทธิ์เจ้าของและ shared folder/collection | รายการอยู่ใน scope ตามสิทธิ์ | ไม่มีสิทธิ์ห้ามย้ายหรือแก้ไข | S-vault, S-routes | Org Sync + GPUI All/My vault/องค์กร/collections, scoped read/edit/cache และ Delete/Restore/TOTP พร้อมผ่าน owned probes; สร้างรายการองค์กรผ่าน Owner/Collections, policy/key recheck และ owned HTTPS/GPUI แล้ว; org blob edit แปลง fields ตาม source พร้อม key/attachment migration ผ่าน 64 cases; Clone personal/org/cross-org พร้อม source Manage, fresh key และ policy guards ผ่าน owned HTTPS/SDK/GPUI แล้ว; full org Archive/My folder ผ่าน owned integration แล้ว; ownership transfer/Collections ผ่าน 96 native/SDK cases และ HTTPS/cache/GPUI แล้ว; legacy keyless attachment file migration, PAM rows และ live server ยังไม่ครบ |
| FR-vault-restricted-view | สมาชิกองค์กร | Sync มี policy type 15 | list/search/count กรองตามชนิดและ allowed orgs; รวม Trash/Archive | คง failed views และ open editor; item authorization ใช้ guard เดิม | S-restricted-view, N-server, N-gpui | source/native 252 vectors, cache roles 1/2/3, HTTPS 19 Sync และ GPUI 25 frames; marker 8 เก็บ view facts; cache 6/7 อ่านเดิมพร้อม refresh notice; full pixels/a11y และ live account ยังไม่รับรอง |
| FR-vault-lifecycle-change | ผู้มีสิทธิ์ | เลือก action ของรายการ | รายการเปลี่ยนสถานะตาม action | ลบถาวรต้องยืนยันชื่อ/ผลถาวรและตรวจสิทธิ์อีกครั้ง; remote failure ไม่อ้างว่า rollback server | S-vault | favorite/soft trash/restore และ GPUI confirmed permanent delete; แยก delete/restore permission; GPUI Empty trash ใช้ loaded snapshot และ batch proof; Archive/Unarchive และ selected Trash/Restore/permanent Delete personal มีแล้ว; คง unselected Trash และ archive flags; organization/live server ยังไม่ยืนยัน |
| FR-tools-credential-generate | เจ้าของบัญชี | เปิด Generator หรือ Generate ใน Login draft | Copy หรือ Use ใส่ช่องเป้าหมายแล้ว Save รายการแยกขั้น | Cancel ไม่ patch; Use ไม่สร้าง/บันทึก item เอง | S-generator-options/username/editor/website, S-login-uris | GPUI Password/Passphrase/Username และ Website-name Catch-all มี; options/defaults จำแยกบัญชีแล้ว ดู FR-generator-preferences; Generator history ดู FR-generator-history; forwarder/org policy ดู FR-native-email-forwarders |
| FR-generator-history | เจ้าของ personal vault | สร้าง credential ใน Generator หรือ Login draft | เปิด history พร้อมวันที่และ Copy; ล่าสุด 200 ค่า; Clear ต้องยืนยัน; Lock คง encrypted disk และ Sign out ลบเฉพาะบัญชี | บันทึก history ไม่สำเร็จยังใช้ generated output ได้พร้อม error; wrong key/corrupt/pending ไม่ overwrite | S-generator-history, N-generator-history | source/core/local/cached-server64-key/native nested lifecycle และ process reopen ผ่าน; ไม่ import SDK history และยังไม่รับรอง OS clipboard/physical keyboard/visual/a11y |
| FR-generator-preferences | เจ้าของ personal vault | เปลี่ยนตัวเลือก Generator แล้ว Unlock บัญชีเดิม | จำ Password/Passphrase kind กับ Username word flags/Plus email/Catch-all domain/type แยกบัญชี/region; draft ไม่เปลี่ยน root tab; Sign out ลบเฉพาะบัญชีนั้น | numeric invalid ไม่ทับค่าล่าสุด; corrupt/pending ไม่ overwrite; load/save/logout cleanup failure แจ้งชัด | S-generator-preferences, S-username-preferences, N-generator-preferences | อ่าน v1/เขียน v2 และ core isolation/defaults/failure ผ่าน; native Username driver ผ่าน edit/Lock/restart; ไม่เก็บ generated output หรือ website; keyboard/visual/a11y และ egui runtime ยังไม่รวม; history แยกใน FR-generator-history |
| FR-tools-vault-import | เจ้าของบัญชี | เลือกชนิดแหล่งและปลายทางที่มีสิทธิ์ | นำเข้าหรือ error ที่ตรวจสอบได้ | ปฏิเสธ browser access ต้องไม่อ้างว่านำเข้าสำเร็จ | S-import, S-routes, N-transfer-json | personal plaintext JSON/CSV และ password-protected JSON → local backend และ GPUI dialog/file picker เชื่อมแล้ว; local native import/export/cancel/restart ผ่าน; Lock integration ผ่านด้วย driver; keyboard/visual/a11y ยังไม่ยืนยัน; import เข้าบัญชี server เชื่อมแล้ว (ยังไม่ตรวจกับ official clients); browser source ยังไม่เชื่อม |
| FR-tools-vault-export | เจ้าของบัญชี | เปิด export และยืนยันตาม form | ผลส่งออกพร้อมข้อจำกัด attachments | ยกเลิกไม่เท่ากับส่งออกสำเร็จ | S-export, N-transfer-json | local plaintext JSON + master-password + GPUI dialog/file picker เชื่อมแล้ว; local native import/export/cancel/restart ผ่าน; Lock integration ผ่านด้วย driver; keyboard/visual/a11y ยังไม่ยืนยัน; CSV export เพิ่มใน FR-export-csv; password-protected JSON เพิ่มใน FR-transfer-protected; personal server export เชื่อมใน FR-server-export แล้ว; account-restricted และ ZIP พร้อม attachments เชื่อมแล้วสำหรับบัญชี server |
| FR-server-export | เจ้าของ personal server vault | Unlock และ Export vault พร้อม master proof ใหม่ทุกครั้ง | JSON/CSV/protected จาก raw authenticated snapshot ครบ 8 ชนิด; IDs จริง, file KDF ตามบัญชี และ notice/count ของ restricted/gated | policy 5/10 ปฏิเสธ; type 15 ตัดรายการ; cache เก่า Unknown ต้อง Sync; hidden/unknown reprompt/corrupt/unsupported blob/incomplete inventory ไม่สร้าง JSON; ไม่เปลี่ยน UI grant/cache | S-server-export, N-server-export | SDK policy 970 cases, source 8-type JSON/CSV, core และ native worker ผ่าน; remote import, account-restricted และ ZIP เพิ่มแล้วแต่ยังไม่ตรวจกับ official clients; source locale order/full original runtime ยังไม่รับรอง |
| FR-transfer-protected | เจ้าของ local vault | เลือก password-protected JSON และรหัสไฟล์; export ยืนยัน master และ confirm file password | export encrypted validation/data ด้วย salt/IV/UUID ใหม่; import decrypt แล้ว stage ทุก record/IDs ใหม่ก่อน commit | wrong password/MAC/flags/KDF/bounds/unsupported data ไม่เปลี่ยนคลัง; cancel/no-overwrite ใช้ gate เดิม | S-transfer-protected, N-transfer-protected | pinned SDK 0.2.0-main.1277 ↔ Rust, source 5 crypto/23 invalid-KDF และ native worker ผ่าน; personal server protected export ใช้ account KDF แล้วใน FR-server-export; original verification dialog และ export Generate/Copy/strength ยังขาด; OS picker/physical/a11y ยังไม่รับรอง |
| FR-import-csv | เจ้าของ local vault | เลือก Bitwarden (.csv) และไฟล์ใน Import data | stage ทุกแถวก่อนเพิ่มด้วย IDs ใหม่/one commit; nested folders/parents, aliases, text fields, URI และ archive date ตาม contract | malformed quote/row width/UTF-8/date/unsupported local reprompt หรือ pending save ไม่เพิ่มบางส่วน | S-import-csv, N-import-csv | source 10 cases/core ผ่าน; GPUI ใช้ shared picker/worker และ guard format; native/gates ใน VERIFICATION.md; JS Date ที่ไม่ใช่ ISO และ malformed-source leniency ยังต่าง |
| FR-export-csv | เจ้าของ local vault | เลือก Bitwarden (.csv) ใน Export vault และกรอก master password | สร้าง personal Login/Note CSV ใหม่ตาม source; แจ้ง omitted types/history/passkeys และ text-only fields ก่อนส่งออก | locked/password ผิด/cancel ก่อน commit ไม่สร้างไฟล์; ไม่ทับไฟล์เดิม; partial write แจ้งชัด | S-export-csv, N-export-csv | source 5 cases byte-for-byte/core และ native worker/format snapshot ผ่าน; CSV import เพิ่มใน FR-import-csv; personal server export เชื่อมใน FR-server-export แล้ว; OS picker interaction/physical keyboard/visual/a11y ยังไม่รับรอง |
| FR-transfer-json-core | เจ้าของ local vault | backend รับ personal Bitwarden JSON ที่ไม่เข้ารหัส | stage ครบก่อน atomic commit; IDs ใหม่และ folder relationships; export 8 ชนิด ไม่รวม Trash | encrypted/org/reprompt/unsupported key/duplicate folder names/malformed data ไม่เขียนบางส่วน; export ไม่ทับไฟล์เดิม | S-transfer-json, N-transfer-json | core/source และ native tool flows ดู VERIFICATION.md; history เพิ่มใน FR-item-password-history; provider use, keyboard/visual/a11y ยังไม่ครบ |
| FR-item-password-history | เจ้าของรายการที่เปิดดูรหัสได้ | เปลี่ยน Login password หรือ named Hidden field ที่มีค่าเดิม | เก็บค่าเดิมล่าสุดก่อนสูงสุด 5; เปิด Password history เพื่อดูวันที่/Copy/Close | viewPassword/reprompt/Lock ต้องไม่ข้ามสิทธิ์; save ล้มเหลวไม่เปลี่ยนประวัติ | S-item-password-history, N-item-password-history | local และ server backend พร้อม GPUI dialog เชื่อมแล้ว; source 5 cases/core checks ผ่าน; native/keyboard/visual/clipboard acceptance ดู VERIFICATION.md |
| FR-send-link-share | เจ้าของบัญชี | กรอก Text/File เอง | Send เดิมสำหรับ Text/File | ไม่รับรายการใน vault เป็นเนื้อหาแชร์; Item Send เดิมเป็น delete-only | S-send, N-send-ui | Item Share ถูกตัดออกตามคำสั่งผู้ใช้ |
| FR-ssh-request-authorize | SSH client และผู้ใช้ | เปิด agent; key อยู่ใน active vault | list keys หรือ sign หลัง unlock/authorization | ปฏิเสธ timeout หรือ key คนละบัญชีไม่ sign | S-ssh, S-ssh-approval, S-ssh-form, S-ssh-view, N-agent, N-gpui | GPUI private/public/fingerprint และ clipboard import มี; key ใหม่เป็น OpenSSH Ed25519 และตรวจด้วย ssh-keygen; Windows sign/verify รอบก่อนผ่านด้วยข้อมูลทิ้ง; RSA/ECDSA และ passphrase import เพิ่มแล้ว (src/ssh_keys.rs); legacy PEM ไม่รองรับ; forwarding ถูกปฏิเสธ; SSH ขณะล็อกได้รายชื่อ public key ของ vault ที่เปิดล่าสุดโดยไม่เปิดหน้าต่าง และจะเปิดหน้าปลดล็อกและรอ 60 วินาทีเฉพาะเมื่อขอเซ็นด้วย key ในรายชื่อนั้น; login ด้วย Windows ssh.exe กับ server บน localhost ผ่าน; จำการอนุมัติต่อ key และ host key จนกว่าจะล็อก; server ภายนอกยังไม่รับรอง |
| FR-passkey-ceremony-complete | OS และผู้ใช้ | provider พร้อมและบัญชีมีสิทธิ์ | credential ถูกบันทึกหรือ assertion ถูกส่งกลับ | cancel/abort/timeout ไม่สร้าง credential ค้าง | S-fido, S-settings | Windows ผ่านแพ็กเกจทดสอบ (local และ server account); local vault ผ่านครบรอบกับเว็บไซต์จริงแล้ว, macOS ยังไม่มี |
| FR-desktop-integration-settings | ผู้ใช้ | platform flag และสิทธิ์รองรับ | ตั้ง integration และ shortcut ตาม policy | ไม่โฆษณาว่าพร้อมเมื่อ platform ไม่รองรับ | S-settings, S-main | SSH toggle, browser bridge, tray และ Windows Hello มีแล้ว (Hello ยังไม่ตรวจกับอุปกรณ์จริง); autotype ยังไม่มี |
| FR-session-end-safely | ผู้ใช้ / ระบบ | manual หรือ timeout ตาม setting | Locked / LoggedOut / background ตาม action | ปิดหน้าต่างไม่เท่ากับ Logout | S-app, S-settings, S-power, S-window, S-session-timeout | Lock ล้าง memory และเก็บไฟล์; Sign out ลบ active server cache หลังยืนยัน; numeric local timeout และ focus guard มี; บัญชี server ใช้ timeout/policy/Log out และ OS events ตาม FR-native-session-timeout |
| FR-native-session-explain | เจ้าของบัญชี | กำลัง Sign in หรือใช้ server vault | แยกผล Lock, Unlock saved vault และ confirmed Sign out | ไม่อ้างว่า revoke session บน server | N-main, N-gpui | ข้อความตรง encrypted cache; เปลี่ยน Local/Server mode ล้างสถานะและ credential input ที่ค้างโดยไม่ลบไฟล์ |
| FR-native-auth-visibility | ผู้ใช้ | local create/unlock หรือ server sign-in/cached unlock | กด eye เพื่อ Show/Hide master password; confirmation แยกกัน | ไม่เปลี่ยนค่า input; busy ห้าม toggle; เปลี่ยนบัญชี/mode, submit และ Lock ล้างค่าและกลับ masked | S-auth-visibility, N-auth-visibility | native focusable suffix buttons 32px; ไม่รวม item/batch controls และ OS screen-reader parity |
| FR-native-editor-visibility | ผู้ใช้ | New/Edit/Clone ที่มีสิทธิ์ | eye suffix แยก Password/TOTP และ sensitive Card/Identity/Bank/Passport/License | ไม่เปลี่ยนค่า/dirty; busy/unlocked/source/clone guard และ reset เมื่อเปิดใหม่ | S-editor-visibility, N-editor-visibility | shared native 32px controls; reprompt อยู่ FR-native-reprompt-dialog; batch/delete eye และ platform a11y parity ยังขาด |
| FR-native-window-geometry | ผู้ใช้ | Windows GPUI ย้าย/resize หยุด 400 ms และ accepted close | จำ monitor/work-area origin, normal x/y/w/h และ maximized ใน LOCALAPPDATA/Harbor Vault ร่วมทุก build แล้ว restore ครั้งหน้า | migrate ไฟล์ข้าง exe เมื่อ shared ยังไม่มี; missing ใช้ OS default; disconnected/offscreen คืน primary; invalid/pending/path อ่านไม่ได้แสดง notice โดยยังเปิดหน้าต่างและใช้งาน vault ได้ตาม auth เดิม; ไม่ overwrite metadata เสีย; close guard ไม่ทิ้ง draft | ผู้ใช้ 2026-12-07, N-window-geometry | ไม่รวม egui reference; forced termination ก่อน debounce อาจไม่ได้ค่าล่าสุด |
| FR-native-reprompt-dialog | ผู้ใช้ที่เปิด personal server vault | เลือก protected item หรือ draft ที่ต้อง verify ใหม่ | source dialog + autofocus/eye/OK/Cancel; successful proof เปิดเฉพาะ target | empty validation; busy/required/wrong/cancel/late-proof/Lock/dirty guard; proof ไม่ override policy | S-reprompt, N-reprompt-dialog | รองรับ master-password proof ของ core เดิม; batch/delete prompts แยก, local reprompt setting/SSO proof และ platform a11y parity ยังไม่ครบ |

สถานะ “มี” หมายถึงพบ implementation; ผลทดสอบจริงดู [VERIFICATION](../VERIFICATION.md)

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

Historical row Copy checkpoint — 2026-12-09

| ประเด็น | ผลปัจจุบัน |
|---|---|
| แถวรายการ | ช่องเดียว Copy ตรง, หลายช่องเปิดเมนู; SSH เมนูเสมอ, Secure note ปุ่มตรง; Trash/Archive ซ่อน |
| อำนาจข้อมูล | backend อ่านค่าปัจจุบันซ้ำ; ค่าว่างไม่ Copy; ช่อง public ไม่ถามรหัสผ่าน; protected ใช้ pending action ผูกบัญชี/ID/generation |
| Proof และ event | ยืนยันสำเร็จค่อย Copy และล้าง grant; ไม่เปิด drawer/ไม่เพิ่ม Viewed; event failure คงค่าที่ Copy พร้อม error และ retry คิวเดิม |
| หลักฐาน | source 243; native 6 processes/126 Button callbacks/125 copies/14 proofs/1167 frames; local 30; gates 6/6, tests เดิม 29 |
| งานที่ยังเหลือ | quick-copy preference, options-column/icon ให้ตรงต้นแบบ, More options, physical/system clipboard/pixels/a11y/live และ parity ทั้งระบบ |

อ้างอิง checks/row-copy-result.json; ตรวจซ้ำด้วย bun checks/row-copy-verify.js.
หลักฐาน callback ใช้ clipboard จำลองและ private desktop; checkpoint เก่าใช้ source เวอร์ชันเดิม.

Quick-copy checkpoint — 2026-12-09

| ประเด็น | ผลปัจจุบัน |
|---|---|
| Settings | Show quick copy actions in vault เป็นค่ารวมของแอป; default combined; เปิดใหม่/Lock/เปลี่ยนบัญชีคงค่า |
| ปุ่มและคอลัมน์ | Login 3 icons, Card 2 icons; empty/ไม่มีสิทธิ์ disabled; ซ่อน password เมื่อ viewPassword=false; คอลัมน์ 160/224 px |
| ข้อมูลและภาพ | appearance-settings แยกจาก vault/account clipboard; failed save คงโหมดเดิม; SVG 5 แบบจาก material-icons ต้นแบบ |
| หลักฐาน | source 5, store 5 groups, asset loads 5; native 8 processes/169 Button callbacks/168 copies/14 proofs/1539 frames; gates 6/6, tests เดิม 29 |
| งานที่ยังเหลือ | More options/launch, physical hit testing/system clipboard/pixels/a11y/live และ full parity |

อ้างอิง checks/quick-copy-result.json; ตรวจด้วย bun checks/quick-copy-verify.js.
Checkbox/Popover/Button callbacks มาจาก component จริงผ่าน owned adapters และใช้ clipboard จำลอง.

Row Launch checkpoint — 2026-12-09

| ประเด็น | ผลปัจจุบัน |
|---|---|
| แถว Login | Launch website icon 40 px ใช้ URI แรกที่เปิดได้จาก backend ปัจจุบัน; มีใน Trash/Archive; ไม่เปิด drawer/ถาม proof/Copy/เพิ่ม Viewed |
| URI | protocol allowlist และการเติม http ให้ bare domain ตามต้นแบบ; regex ไม่เปิด; คง string/case; suffix rules 11257 จาก tldts 7.6.0 ที่ source lock ไว้ |
| Session | Sync ใช้ URI ใหม่; callback เก่าระหว่าง worker/หลัง Lock/เปลี่ยนบัญชีไม่ dispatch |
| หลักฐาน | source 22736; native 9 processes/11 Button callbacks/8 outbound URIs/137 frames; Note Copy regression ผ่าน; gates 6/6, tests เดิม 29 |
| ขอบเขตที่ยังไม่ครบ | OS handler/browser จริง, physical/pixels/a11y/live, More options และ VFO1 restricted-list/access request; native legacy ยังข้าม partialData |

ตรวจด้วย bun checks/row-launch-verify.js; handler ขาออกถูกดักไว้ ไม่เปิดโปรแกรมภายนอกจริง.

Favorite metadata checkpoint — 2026-12-09

| ประเด็น | พฤติกรรม/หลักฐาน |
|---|---|
| สิทธิ์และ route | read-only ใช้ partial update เฉพาะ favorite/folder; editable ใช้ encrypted full update + revision; ไม่ผูกกับ viewPassword หรือ item proof |
| Native details | Favorite ใช้สิทธิ์แยกจาก Edit; callback ผูกบัญชี/ID/generation และไม่ทำงานระหว่าง worker; whole-item proof ตอนเปิด details ยังคงเดิม |
| สถานะ | Trash และ Archive ที่มี Premium ใช้ได้; Archive หมด Premium/reprompt ไม่รู้จัก/metadata ผิดรูปแบบไม่เขียน |
| ผลบันทึก | failed write ไม่อ้างสำเร็จ; write สำเร็จแต่ Sync ล้มเหลวบอกผลตามจริงและให้ Sync ก่อนลองใหม่; refreshed flag ไม่ตรงก็รายงาน error |
| ข้อมูล | SDK เทียบกุญแจ/ข้อมูลครบ 8 ชนิด × 12 matrices; SSH metadata/attachment/folder/history คงเดิม; URI checksum ที่สร้างใหม่ต้องถูกต้อง |
| ตรวจแล้ว | source 269; native 15 processes/27 Button callbacks/195 backend-direct calls/215 HTTPS writes; local 5; gates 6/6; tests เดิม 29 |
| ยังไม่ครบ | row More options, VFO1/access request, Send, physical/pixels/a11y/live/full parity; ระบุ executable และ current persistence แล้ว แต่ยังรอ close/reopen acceptance |

ตรวจด้วย bun checks/favorite-verify.js; backend-direct worker กับ rendered detail callbacks แยกหลักฐานกัน และไม่แตะบัญชี/clipboard จริง.

Single-item assignment selection checkpoint — 2026-12-09

| ประเด็น | ผลปัจจุบัน |
|---|---|
| รายการเดียว | Origin::Item หลัง Assign สำเร็จคง checkbox selection ของรายการอื่น และคงเป้าหมายเมื่อยังมีสิทธิ์ |
| Bulk | Origin::Selection หลังสำเร็จยังล้าง selection ตามต้นแบบ |
| Access เปลี่ยน | response ไม่มี full cipher/มี restricted data ยัง evict เป้าหมายและ prune selection ตามสิทธิ์; ไม่ล้างรายการอื่น |
| ยกเลิก/ล้มเหลว | Cancel, wrong proof และ failed write คง selection; retry ใช้ origin เดิม |
| หลักฐาน | source 7; before 1 process; after 8 processes/21 Button callbacks/8 HTTPS mutations; SDK data 8 ชนิด; gates 6/6; tests เดิม 29 |
| ขอบเขต | selection/collection callbacks ใช้ typed fixture hooks; ไม่ใช่ physical checkbox input; row More options/Send/VFO1 และ full parity ยังค้าง |

ตรวจซ้ำด้วย bun checks/row-assignment-verify.js; ไม่แตะบัญชีจริงหรือ system clipboard.

Row More options checkpoint — 2026-12-09

| ประเด็น | พฤติกรรมที่ตรวจแล้ว |
|---|---|
| เมนู | More options ใช้ ID/account/generation และตรวจสิทธิ์ใหม่ก่อน dispatch |
| คำสั่ง | Favorite, Edit, Attachments, Clone, Assign, Archive/Unarchive, Restore และ Delete ตามสิทธิ์/สถานะ |
| Password | Edit/Clone/Attachments ต่อหลัง proof โดยไม่สร้าง Viewed; Enter ยืนยันและ Escape ยกเลิกได้ตั้งแต่ dialog ใหม่ |
| Attachments | dialog จับ ID ของตัวเอง; personal Premium/organization storage ตัดสินก่อนเปิด; ข้อมูลสิทธิ์เก่าต้อง Sync |
| Selection | คำสั่งจากรายการเดียวคง checkbox ของรายการอื่น; bulk ยังล้างหลังสำเร็จ; prune ตามสิทธิ์เดิม |
| Picker จาก modal | เลือกไฟล์/Cancel/error/late-close/Lock/account 6 processes ผ่าน; เปลี่ยนบัญชีขณะ dialog เปิดถูกบล็อก; audit: bun checks/row-picker-verify.js; หลักฐาน checks/row-picker-result.json |
| Modal transfers | Upload progress/Cancel ระหว่าง worker แสดงแล้ว; upload/download 14 processes, SDK 124 checks, 28 HTTPS mutations; audit: bun checks/row-modal-transfer-verify.js; legacy Fix ตรวจแยกด้านล่าง; physical/Azure/live ยังไม่รับรอง |
| Legacy Fix จาก modal | 9 native processes/77 SDK checks ผ่านทั้ง proof/personal blob/failure/Lock; เก็บไฟล์เก่าจน upload ใหม่สำเร็จ; audit: bun checks/row-modal-fix-verify.js |
| Share source | source 32768 visibility/4 reveal/8 kinds stripping/4 proof/1 desktop presenter ผ่าน; Item Send ใช้ email auth และ Premium/feature flag/policy; native ยังไม่ implement; audit: bun checks/send-source.js |
| Send policy backend | Session/Desktop API และ encrypted cache marker 13 พร้อม; source/SDK/native 555, invalid 5, cache 8, gates 6/6; crypto core ตรวจแยกแล้ว; Send writes/native core UI ตรวจแยกแล้ว; Item Share อยู่นอก scope ตามคำสั่งผู้ใช้; audit: bun checks/send-policy-verify.js |
| Send crypto core | Native ↔ SDK 78, invalid 84, file decrypt 12, password proof 26 และ preserve auth 78 ผ่าน; crypto รองรับ Item 8 ชนิด แต่สิทธิ์ Share ต้องตรวจแยก; audit: bun checks/send-crypto-verify.js |
| Send inventory | Sync/cache/read APIs พร้อม; marker 14 เปิด marker 13 เดิมโดยไม่ rewrite; healthy 80/failure 40, Sync 14/cache 20/Desktop 36/identity 14, gates 6/6/tests 29 ใน inventory checkpoint; mutations ตรวจแยกด้านล่าง; audit: bun checks/send-inventory-verify.js |
| Send mutation backend | Text create/Edit existing/confirmed Delete/remove auth พร้อม; HTTPS 114/66 mutations, SDK 34/source 69/guards 76/cache 8, gates 6/6/tests 29; File upload/retry ตรวจแยกแล้ว; native Send core UI ตรวจแยกแล้ว; Item Share ถูกตัดออกตามคำสั่งผู้ใช้; live ยังไม่รับรอง; audit: bun checks/send-mutation-verify.js |
| Send deletion retry | confirmed attempted failures เก็บใน encrypted marker 15; full Sync retry success/404 clear, failure คงคิวและรายงาน; 27 scenarios/33 processes/DELETE 14, regression 122, gates 6/6/tests 29; audit: bun checks/send-delete-retry-verify.js |
| File Send upload | Desktop/Session create + Direct/Azure, rollback/queue, key/URL guards และ accepted notices พร้อม; 93 scenarios/SDK file decrypt 49, regression 122+27, gates 6/6/tests 29; native Send core UI ตรวจแยกแล้ว; Item Share ถูกตัดออกตามคำสั่งผู้ใช้; live/Azure >256 MiB ยังไม่รับรอง; audit: bun checks/send-file-upload-verify.js |
| Corrupt | แสดงเฉพาะ lifecycle ที่ metadata อนุญาตโดยไม่ให้สิทธิ์อ่าน secret |
| Stale menu | ระหว่าง Sync/หลัง Lock/เปลี่ยนบัญชี callback เก่าไม่ส่ง write |
| หลักฐาน | source 283; native 20; menu 50/Button 47; HTTPS writes 21; local 24; gates 6/6 และ tests เดิม 29 |
| ข้อที่ยังค้าง | Share/Send, billing flags, VFO1/access request, physical transfers, personal partial-edit, performance และ physical/right-click/pixels/a11y/live/full parity |
| จอ/ตำแหน่ง | ระบุ target/debug/harbor-vault.exe และยืนยัน X/Y/W/H ที่บันทึกตรงกับหน้าต่างจริงบน DISPLAY2; ยังรอผลปิดแล้วเปิดใหม่ |

ตรวจด้วย bun checks/row-menu-verify.js; clipboard/HTTPS ใช้ fixture แยกจากบัญชีจริง.

| Requirement เพิ่มจากผู้ใช้ | Actor | เงื่อนไข | ผลลัพธ์ | Error/ข้อยกเว้น | หลักฐาน | สถานะ |
|---|---|---|---|---|---|---|
| FR-native-no-item-sharing | เจ้าของ vault | ใช้รายการที่มี user/pass | ไม่มี Share via link หรือ API สร้าง Item Send จาก vault | Copy/Edit/remove-auth ของ Item Send ถูกปฏิเสธ; ลบของเดิมได้ | ผู้ใช้ 2026-12-09 | override ต้นแบบ Item Share |

| FR เพิ่ม 2026-12-23 | ผู้ใช้ | การทำงาน | หลักฐาน / สถานะ |
|---|---|---|---|
| FR-native-two-step-webauthn | เจ้าของบัญชี server | security key ผ่าน Windows dialog ใน password, SSO และ device login | src/webauthn_login.rs; ตรวจด้วย software key เท่านั้น; Duo ไม่รองรับและแจ้งเหตุผล |
| FR-native-quick-unlock | เจ้าของบัญชี server ที่บันทึกไว้ | PIN (อย่างน้อย 4 ตัว, ผิดได้ 5 ครั้ง) หรือ Windows Hello; เลือกให้ต้องใช้ master password หลัง restart ได้ | src/pin_unlock.rs, src/biometric_unlock.rs; PIN ผ่าน live; Hello ยังไม่เคยแสดง prompt; organization policy ห้าม PIN ได้; local vault ไม่รองรับ |
| FR-native-email-forwarders | เจ้าของบัญชี | Generator สร้าง alias จาก 6 services และใช้ organization generator policy | src/forwarders.rs; mock server เท่านั้น |

ขอบเขตการตรวจดู [VERIFICATION.md](../VERIFICATION.md#desktop-parity-follow-up--2026-12-23).
PAM/access request และ manual key rotation อยู่นอก scope เพราะ desktop ต้นแบบไม่มี;
V1 → V2 auto-upgrade เลื่อนไว้ (ต้นแบบปิด flag เป็นค่าเริ่มต้น).
