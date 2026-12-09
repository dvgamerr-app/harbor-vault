# ต้นแบบ Bitwarden Desktop และแผนพัฒนา Harbor Vault

| อัปเดต 2026-12-09 | สถานะ |
|---|---|
| Native Send | Text/File forms และ core workers ผ่าน 16 จุด/10 loopback requests; รายละเอียด [ดีไซน์](9-design.md) และ [BDD](6-acceptance-criteria.md#native-send-ui) |
| Scope ผู้ใช้ | ตัด Item Share/Share via link ของรายการ user/pass ออก; ห้ามนำกลับจาก backlog ต้นแบบ |
| จอ 2 | ระบุ executable จริงแล้วและ X/Y/W/H ที่บันทึกตรงกับหน้าต่าง; ยังรอผลปิดแล้วเปิดใหม่ |
| ยังไม่ครบ | ทุก policy/error path, physical/pixels/a11y/live และ full parity ภายใน scope ผู้ใช้; Item Share ถูกตัดออก |

Clone ใช้ Manage ของ source collection, key ใหม่ และปลายทางที่เลือกชัดเจน; NoPrivateData กับ RestrictedItemTypes policy ตรวจอีกครั้งตอน Save. Cache marker 7 เก็บ restriction facts; cache เก่าที่ไม่มี facts ยังอ่านได้แต่ต้อง Sync ก่อน create/clone. ข้อจำกัดชนิดรายการใน view/read อื่นยังไม่ครบ

Organization blob edit แปลงเป็น fields ตาม SDK แล้ว: คง wrapped item key, สร้าง AES key ใหม่เมื่อใช้ parent fallback และ rewrap attachment key; typed conversion ตัด unknown blob content ตามต้นแบบ ส่วน personal blob ยังรักษา unknown content. ผ่าน owned HTTPS/Sync/cache และ SDK 64 กรณี รายละเอียดใน VERIFICATION.md

Org Sync เปิดอ่านรายการ field/blob และแก้รายการเดิมผ่าน Org key แล้ว พร้อม GPUI All vaults/My vault/องค์กร/collections, global Trash/Archive และ cache ที่คง cipher failure views; Delete/Restore/TOTP ใช้ server flags ส่วน สร้างและ Clone รายการพร้อม Owner/Collections ผ่าน owned HTTPS/GPUI แล้ว; move/archive destinations และ live-server acceptance ยังไม่ครบ จึงยังไม่ผ่าน AC ทั้งข้อ

My folders filter มี roving keyboard และ scroll แล้ว: native 5 กลุ่ม/5 process เทียบ original key handler 25 vectors รวม Clear/query/Lock; ยังไม่รับรอง sidebar/global keyboard หรือ OS a11y

แก้ window startup แล้ว: metadata เสีย/เกินขนาด/overflow/pending หรือ path ใช้ไม่ได้ไม่ปิด process ก่อน UI; แสดง placement notice แยกจาก auth และคงไฟล์เดิม โดย capture setting อ่านแยกจาก geometry; ผลก่อน/หลังและขอบเขตดู VERIFICATION.md

หลักฐานก่อนรอบนี้: ระหว่าง session วันที่ 2026-12-08 พบว่า checks/ และ target/ หายจาก workspace โดยไม่ทราบสาเหตุ; จำนวนผลผ่านเก่าด้านล่างเป็นบันทึกย้อนหลัง และไฟล์อ้างอิงบางส่วนไม่มีอยู่แล้ว; หลักฐานที่สร้างใหม่ระบุแยกใน VERIFICATION.md

Windows App preferences มี Allow screenshots ตาม source แล้ว: default อนุญาต, ยืนยัน protection ภายใน 10 วินาที, ยกเลิก/timeout/Lock คืนค่า และจำค่าที่ OK ร่วมทุกบัญชี; ตรวจ native affinity readback ไม่ใช่รับรองทุก capture tool

GPUI virtual table ใช้ Arrow/Home/End cursor, Enter ผ่าน drawer/reprompt และ Space ผ่าน permission/500 cap แล้ว โดย 10 keyboard cases, 10 guard regressions, tests เดิม 29 ข้อและ 5 gates ผ่าน ดู checks/item-keyboard-result.json; generic runtime recovery, tree/global keyboard, auth/modal อื่นและภาพ/a11yทุกหน้ายังไม่ครบ

Timer ของ GPUI ใช้ expiry capability แยกจาก worker แล้ว: หมดเวลาเฉพาะ inactive account และประกาศ Lock แยกบัญชีโดยไม่เปลี่ยน foreground/config; original WASM ผ่าน 10 expiry cases ทั้ง legacy/V2 รวม suppression/paused/held request/storage failure พร้อม 8 single-account regressions และ isolated GPUI 2 flows รวม 38 processes; GUI fixture ตั้ง retained binding/age เพื่อทดสอบ timer ไม่ใช่ proof ว่า switcher หลายบัญชีครบ ดู checks/inactive-timeout-result.json

Runtime แยก gate/generation/config ต่อบัญชี และ Desktop รับ Locked→Unlock ของบัญชีเบื้องหลังผ่าน cache/SSO grant ของบัญชีนั้นแล้ว โดยคงข้อมูล/reprompt/startup identity และ pending SSO อีกบัญชี; original WASM/proxy จริงผ่าน 8 background cases ทั้ง legacy/V2 รวม no-master Connector และ stale Sync พร้อม 8 single-account regressions รวม 32 processes; GPUI ยังไม่เปิดเก็บ session หลายบัญชี และ restart/timeout/status/limit ยังต้องทำต่อ ดู checks/background-unlock-result.json

Native sign-in: new-device OTP → Authenticator/Email/YubiKey OTP → Sync/cache; มี Email Resend
และ modal เลือกวิธี; source provider/form/email methods + HTTPS/native ดู VERIFICATION.md
Windows จำ 2FA ด้วย DPAPI หลัง Sign out และใช้ provider 5; source/DPAPI/HTTPS/native restart ผ่าน
Password hint เป็น native และ recovery 2FA ใช้ browser handoff ตาม environment; source/HTTPS/native ผ่าน
personal V2 Login/Sync/edit/create/clone/export/cache เชื่อมและตรวจด้วย HTTPS/SDK แล้ว
Signup มี native cards/state/warnings และ auto Login/Sync/cache ผ่าน HTTPS จำลอง/SDK; OS link delivery และ visual/a11y ยังขาด
SSO แบบ dev localhost มี browser/PKCE/OTP → master-password unlock; Windows เก็บ auth-only grant ด้วย DPAPI; restore refresh เมื่อเหลือ <5 นาทีหรือ access token หมดอายุ แล้วตรวจ profile ก่อน locked route; invalid_grant sign out/cache cleanup เฉพาะบัญชี; ค้างหน้า locked ก็ refresh เมื่อกด Unlock ได้ โดยต้องผ่าน profile และ master proof; 25 Desktop/7 native flows ผ่านด้วย injected deadlines ไม่ใช่ long idle/sleep-resume proof
TDE ที่ยังมี master password เลือกทางปลดล็อกจาก Device approval ได้; ฝั่ง vault ที่ unlock แล้วมี Review login requests/Confirm access/Deny access พร้อม fingerprint และ wrapped key; answering native 9 flows และภาพหนึ่งขนาดผ่าน
Standard Login with device มี known-device gate → RSA/fingerprint → anonymous SignalR MessagePack push → refetch → accessCode token/OTP → original-key Sync; cache v2 สำหรับ offline master unlock; ไม่มี wrapping จะไม่มี password cache แต่มี shared snapshot ที่เชื่อม peer/GPUI แล้วบน Windows
Authenticated SSO device approval ใช้ type 0 เช่น source แต่ refetch ด้วย bearer โดยไม่ขอ token ใหม่; Windows Remember this device enroll SDK wrapping และเก็บ DPAPI proof ข้าม Lock/logout; 36 Desktop/7 native flows กับ 5 static source contracts ผ่าน; admin requester type 2 มี DPAPI private request key แยกและคงข้าม Back/Cancel/logout; SSO ใหม่ตรวจคำขอก่อน device trust; 27 Desktop/6 native flows และ 7 static source contracts ผ่าน; JIT, shared unlock, OS อื่นและ physical/full visual/a11y ยังขาด
provider อื่น/shared unlock/packaged callback/org-PAM/key rotation และ secure store บน OS อื่นยังขาด
existing-master Key Connector migration เชื่อม native แล้ว: 30 Desktop HTTPS cases/11 GPUI executions พร้อม modal Escape/Enter, commit guard, old-cache barrier และ original V1/V2 item; root gates ทั้งห้าและ tests เดิม 29 ผ่าน; live/physical/full visual/a11y ยังไม่รับรอง
initial-password มี native form/HTTPS worker แล้ว: JIT สร้าง V2 ใหม่, TDE recovery/offboarding ห่อ key เดิมหลังตรวจ proof และ untrusted เป็น warning/confirmed Log out; 21 Desktop HTTPS cases/14 GPUI executions ผ่าน พร้อม source 18 SDK/35 TS/7 Rust crypto contracts
fresh TDE JIT เชื่อม Logged in!/Remember/Continue แล้ว: 18 Desktop HTTPS cases/9 GPUI executions พร้อม DPAPI key, post-generation profile guard, partial-write barrier, Lock/restart และ modal/Close/Escape; source SDK 12/TS 26/Rust crypto-model 6 cases; shared unlock, source success toasts และ physical/full visual/a11y ยังขาด
shared unlock ตรวจ source SDK revision ตรง VERSION แล้ว: actual WASM peer 5 cases/TS method 37 vectors/Rust tests เดิม 5 ผ่าน; native dependency revision เก่าใช้แทนไม่ได้; native host registration ยังขาด; peer/GPUI lifecycle เชื่อมใน checkpoint ล่าสุดตาม PLAN.md
native IPC/shared-unlock adapter compile และ Rust↔WASM ผ่าน 12 cases/13 process: V1/V2, account/origin/destination, stale lock, replay/tamper, 160 KB ทั้งสองทาง และ restart/re-handshake ใน historical stdio checkpoint
production Windows pipe server/proxy เพิ่มแล้ว: 20 runtime groups รวม DACL เฉพาะ current user, framing/routing/partial-read/teardown; original WASM↔Rust ผ่าน proxy/pipe จริงอีก 4 cases ด้วย fake driver
SDK adapter ย้ายเข้า vendor และ production IPC backend แล้ว: Main/Renderer Noise clients แยกกัน, 11 pipe groups/14 comparisons กับ source TS, source เดิม 22 vectors และ WASM ผ่าน production backend 10 cases; renderer ไม่ resolve browser group; account driver/GPUI startup เชื่อมใน checkpoint ล่าสุด; registration ยังขาด
native Login/Sync/cache สำเร็จแล้วเก็บ DPAPI account context แยก UUID/server/device พร้อม URL/mode/flag โดยไม่มี key/token; Lock คงไว้ Logout ล้าง และ cache-only ไม่สร้าง identity; store 5 groups/restart และ Desktop HTTPS 24 cases ผ่าน; TDE อ่าน proof จริงทุกครั้ง แต่ live flag/account driver/GPUI dispatch เชื่อมใน checkpoint ล่าสุด
Windows browser host เพิ่มตัวสร้าง Chrome/Firefox manifests และ registration worker แล้ว: source generator/map 3 methods ตรง allowlist/6 targets, core 6 groups และ actual GPUI 6 flows ผ่าน; manifest เปิด proxy จริงแล้ว original WASM Discover Main/Renderer ผ่าน 4 RPCs; ใช้ registry จำลองทั้งหมด ไม่ได้แตะ registry จริง/เบราว์เซอร์ที่ติดตั้ง; dev extension/Appx/OS อื่นและ installed-browser delivery ยังขาด
Connector/TDE shared bootstrap ฝั่ง backend ผ่านแล้ว: WASM/runtime/Desktop 12 cases และ direct TDE denial อีก 4 cases สำหรับ legacy/V2/no-master; ไม่มี master password ไม่สร้าง password cache; GPUI master-password route อีก 2 flows จับและแก้บั๊กที่บังคับออนไลน์ทั้งที่มี cache ได้; fixture ข้าม automatic Connector/device unlock เพื่อแยกเส้นทาง จึงยังไม่ใช่ proof ว่า composition กับ automatic UI ครบ
first shared unlock รองรับ authenticated SSO โดยไม่ต้องมี snapshot เดิมแล้ว: เก็บ identity หลังตรวจ profile แต่ key ยังต้องผ่าน grant/profile/account crypto และ full Sync; 16 runtime/WASM cases กับ 2 isolated GPUI lifecycles ผ่าน; fake auth-only grant seed ไม่ใช่ live IdP proof; connector/TDE bootstrap, browser registration และ inactive-account parity ยังต้องตรวจต่อ
GPUI runtime เชื่อมแล้ว: original WASM ผ่าน runtime จริง 8 cases และ actual GPUI บน isolated desktop อีก 2 cases สำหรับ V1/V2; รับ Unlock/Lock, ล้าง dialog/ข้อมูล sensitive, saved-password worker/manual events, config error/recovery, account changes และ close/rebind ผ่าน; ไม่ใช่ physical/live/browser-installed proof; registration, first-login bootstrap และ inactive-account parity ยังขาด
SDK driver เชื่อม production Desktop/cache แล้ว: 40 driver cases/10 original WASM encrypted cases ผ่าน รวม V1/V2/no-master, reprompt, selected-account generation/cancel/queue/IO fault; timestamp อ่าน pending ไม่ได้และ fatal Storage หยุด pipe โดยไม่อ้างว่า Lock สำเร็จ; GPUI consumer/live config/manual events เชื่อมใน checkpoint ล่าสุด; registration/bootstrap/inactive-account parity ยังขาด
sharing disk store ผูก server/email/subject และ reload timestamp ทุกครั้งแล้ว: source TS choice 4 vectors, store 5 groups/200 competing writes และ Desktop HTTPS 18 flows ผ่าน; TDE Continue/device/admin/master proceed และ native logout เชื่อม metadata แล้ว แต่ SDK callbacks/peer driver/GPUI เชื่อมใน checkpoint ล่าสุด; browser registration ยังขาด
shared-key cache backend ผ่าน 19 HTTPS flows/2 approved-key cases, SDK-signed ordering 2 vectors และ old v1 image: v1 อัปเกรดหลังตรวจ password/data พร้อม exact backup; shared snapshot แยก UUID-bound AEAD รองรับไม่มี master password; signed security version มาก่อน Sync time; ยังไม่ใช่ peer permission/GPUI proof
Identity password policy ส่งเข้า native /change-password พร้อม restricted grant; เปลี่ยน wrapping ของ user key เดิมแล้ว logout
ตรวจ Desktop DI แล้ว: invite acceptance เป็น web-only และ Desktop ใช้ Noop; org vault/SSO ยังต้องทำต่อ

เอกสาร BDD จาก source ที่อ่านวันที่ 2026-12-05–07 ครอบคลุมวงจร Desktop และความต่างของ Rust native
เป็นข้อกำหนดสำหรับพัฒนาต่อ ไม่ใช่ผลรับรองว่าทุก Scenario ผ่านบนแอปจริง

| สถานะ | MVP | อัปเดต | แหล่งข้อมูล |
|---|---|---|---|
| Background personal Sync | Native server vault | 2026-12-07 | check 5 นาที/threshold 6 ชั่วโมง/revision, encrypted last_sync และ quiet worker; source 19 cases + HTTPS loopback/native lifecycle ดู VERIFICATION.md; push notification/offline queue/live account ยังขาด |
| Password-protected JSON | Native local vault และ personal server export | 2026-12-07 | แยก file/master password; SDK ↔ Rust crypto และ native worker/Lock ผ่าน; server export ใช้ account KDF; account-restricted/remote import/ZIP/Generate-Copy-strength/OS picker/physical keyboard/a11y ยังขาดหรือไม่รับรอง ดู VERIFICATION.md |
| Bitwarden CSV import | Native local vault | 2026-12-07 | personal Login/Note, aliases, nested folders, fields และ URI normalization; source/core 10 cases และ native worker/Lock/final gates ผ่าน ดู VERIFICATION.md; malformed CSV/JS Date บางรูปแบบยังต่างจากต้นแบบ |
| Bitwarden CSV export | Native local vault | 2026-12-07 | Login/Note ตาม source พร้อม archive date และ flattened fields; source byte-for-byte 5 cases/core/native worker ผ่าน; CSV import มีแล้วแยกใน FR-import-csv; OS picker interaction/physical keyboard/visual/a11y ยังไม่รับรอง ดู VERIFICATION.md |
| Generator history | Native personal accounts | 2026-12-06 | เก็บล่าสุด 200 ค่าที่สร้างในไฟล์เข้ารหัสแยกบัญชี; source/core/native nested-dialog/process restart ผ่าน; OS clipboard write/physical keyboard/visual/a11y และ SDK history migration ยังไม่ยืนยัน ดู VERIFICATION.md |
| Item password history | Local + personal server + GPUI | 2026-12-06 | เพิ่มค่าเก่าของ Login/Hidden ล่าสุด 5 รายการ; source 5 cases/core และ native dialog driver ผ่าน; keyboard/visual/a11y กับ successful OS clipboard write ยังไม่ยืนยัน ดู VERIFICATION.md |
| Bitwarden JSON transfer | Local vault + native dialogs | 2026-12-06 | personal plaintext JSON 8 ชนิดพร้อม metadata ใน local v4; native import/export/cancel/restart และ Lock driver ผ่าน; keyboard/visual/a11y ยังไม่ยืนยัน ดู VERIFICATION.md |
| Generator preferences | Native GPUI personal accounts | 2026-12-06 | จำ Password/Passphrase กับ Username options แยกบัญชี/region; อ่าน v1 และเขียน v2 เมื่อแก้; source defaults/core migration/isolation/failure และ native edit/Lock/process restart ผ่าน; keyboard/visual/a11y ยังไม่รับรอง ดู VERIFICATION.md |
| Basic search terms / accents / hostname / subtitle | Native GPUI + shared matcher | 2026-12-06 | AND/NFD/notes/ID, hostname-only, English threshold/CJK, typed subtitle/Bank name ผ่าน gate และ recoverable errors; FIDO2 fallback basic/table ตาม first credential ผ่าน gate แล้ว; protected uri/uris redaction แก้แล้ว; locale อื่นยังขาด; debounce 100 ms + distinct query แล้ว; Lunr > เชื่อม GPUI/reference แล้ว; source projection/ranking/proof และ native flows ผ่าน; cache สอง ordered-ID scopes + latest query แล้ว; ล้างก่อน data/proof/worker/Lock; scope/account/proof checks และ benchmark 1,000 rows ผ่าน; broad performance/source runtime ยังไม่รับรอง ดู VERIFICATION.md |
| Sidebar scrollbar / overlay details | Native GPUI | 2026-12-06 | ตามคำสั่งผู้ใช้: main ไม่ยุบ, Close ติดบน, scroll แยก; AC-native-overlay-navigation และ VERIFICATION.md |
| Custom-field editor / local v3 | Native GPUI / encrypted draft | 2026-12-06 | add/edit/delete/reorder, policy/raw/revision/clone และ v1/v2/v3; AC-custom-fields-edit; live API/full a11y ยังไม่รับรอง |
| Custom-field detail view | Native personal server vault | 2026-12-06 | Text/Hidden/Checkbox/Linked; raw ciphertext ไม่เปลี่ยน; ดูผลแยก source/core/native ใน VERIFICATION.md และ AC-custom-fields-view; GPUI editor/local v3 เพิ่มแล้ว; reference editor/count/org events และ live API ยังค้าง |
| GPUI Login URL list, match detection และ Generator context | Native vault/tools | 2026-12-06 | S-login-uris, N-login-uris และผล core/native ใน VERIFICATION.md; BDD 104 หัวข้อเป็นเกณฑ์ ไม่ใช่จำนวน E2E ที่ผ่าน |
| GPUI Clear clipboard preferences | Native Settings | 2026-12-06 | ค่าแยกบัญชี, ownership/deadline; follow-up Never/restart/save failure ผ่านใน VERIFICATION.md; BDD รวม 105 หัวข้อเป็นเกณฑ์ ไม่ใช่จำนวน E2E ที่ผ่าน |
| GPUI Settings dialog / tabs | Native Settings | 2026-12-06 | เปลี่ยนหน้าแบนเป็น dialog 3 แท็บ, keyboard/Close และ scope ใน VERIFICATION.md; BDD รวม 106 หัวข้อเป็นเกณฑ์ ไม่ใช่จำนวน E2E ที่ผ่าน |
| Minimize when copying | Native Account preferences | 2026-12-06 | flag แยกบัญชีและ shared Copy helper; ผล model/native ใน VERIFICATION.md; BDD รวม 107 หัวข้อเป็นเกณฑ์ ไม่ใช่จำนวน E2E ที่ผ่าน |
| Numeric session timeout foundation | Native Security / local vault | 2026-12-06 | source presets/custom + focus rule; remote policy และ OS modes ยังขาด; BDD รวม 108 หัวข้อเป็นเกณฑ์ ไม่ใช่จำนวน E2E ที่ผ่าน |

Personal server export: policy/master gates และ JSON/CSV/protected จาก raw snapshot;
970 SDK policy cases, source 8 ชนิด และ owned native workers ผ่าน ดู VERIFICATION.md

Key Connector ของบัญชีที่ enroll แล้วเปิดด้วย SDK original-key proof; Lock/restart เชื่อมออนไลน์ด้วย protected grant โดยไม่ถาม master password; 28 Desktop/5 GPUI flows และ 8 static source/SDK contracts ผ่าน ดู VERIFICATION.md

## สารบัญ

Passport / License: typed records, encrypted personal types 8/7 และ date groups;
BDD รวม 116 หัวข้อเป็นเกณฑ์ ไม่ใช่จำนวน E2E ที่ผ่าน ดู VERIFICATION.md

Table subtitles: secondary text ตาม formatter ของต้นแบบและ permission guard;
BDD รวม 114 หัวข้อเป็นเกณฑ์ ไม่ใช่จำนวน E2E ที่ผ่าน ดู VERIFICATION.md

Bank account: typed cipher type 6, ฟอร์ม 10 ช่อง, account type และ sensitive masks;
BDD รวม 113 หัวข้อเป็นเกณฑ์ ไม่ใช่จำนวน E2E ที่ผ่าน ดู core/native limits ใน VERIFICATION.md

Master-password reprompt: source dialog/eye/keyboard และ late-proof cancellation;
BDD รวม 112 หัวข้อเป็นเกณฑ์ ไม่ใช่จำนวน E2E ที่ผ่าน ดูผลใน VERIFICATION.md

Windows geometry: จำจอ/x/y/w/h หลังหยุดย้าย 400 ms และตอนปิด; shared LOCALAPPDATA ข้าม build;
BDD รวม 111 หัวข้อเป็นเกณฑ์ ไม่ใช่จำนวน E2E ที่ผ่าน ดูผลใน VERIFICATION.md

Item editor visibility: shared eye suffix สำหรับ Password/TOTP/Card/Identity;
BDD รวม 110 หัวข้อเป็นเกณฑ์ ไม่ใช่จำนวน E2E ที่ผ่าน ดูผลใน VERIFICATION.md

Authentication visibility: suffix eye/eye-off สำหรับ master และ confirmation;
BDD รวม 109 หัวข้อเป็นเกณฑ์ ไม่ใช่จำนวน E2E ที่ผ่าน ดูผลใน VERIFICATION.md

| หน้า | เนื้อหา |
|---|---|
| [ลำดับการทำงาน](1-workflow.md) | จุดเริ่ม ทางแยก จุดจบ และวงจรกลับมาใช้งาน |
| [โครงสร้างและหลักฐาน](2-architecture.md) | ขอบเขตระบบและ source ที่ตรวจ |
| [ความสามารถและช่องว่าง](3-functional-requirements.md) | FR และสถานะเทียบ Rust |
| [กติกาธุรกิจ](4-business-rules.md) | สิทธิ์ การยืนยัน และการเก็บข้อมูล |
| [คุณภาพระบบ](5-non-functional-requirements.md) | เกณฑ์ตรวจที่วัดผลได้ |
| [BDD แบบละเอียด](6-acceptance-criteria.md) | Given/When/Then สำหรับทดสอบรับงาน |
| [สมมติฐานและความเสี่ยง](7-assumptions-risks.md) | ข้อจำกัดและลำดับพัฒนาต่อ |
| [คำถามที่ยังไม่ทราบ](8-open-questions.md) | สิ่งที่ source อย่างเดียวตอบไม่ได้ |
| [ดีไซน์ native](9-design.md) | Bitwarden reference, token และหน้าที่ต้องใช้ร่วมกัน |

## ผู้ใช้และขอบเขต

| ผู้เกี่ยวข้อง | เป้าหมาย |
|---|---|
| เจ้าของบัญชี | เข้าใช้คลัง ค้นหา เก็บและใช้ความลับ จบ session อย่างเข้าใจผล |
| สมาชิกองค์กร | ใช้รายการและ shared folders/collections ตามสิทธิ์และ policy |
| โปรแกรม SSH / OS / browser | ขอใช้ credential โดยผ่านการตรวจและการอนุญาต |
| เซิร์ฟเวอร์บัญชี | ยืนยันตัวตนและเก็บข้อมูลเข้ารหัสเพื่อ sync |

| อยู่ในงานรอบนี้ | ยังไม่ทำในรอบนี้ |
|---|---|
| ใช้ Bitwarden design กับหน้าที่มีอยู่และปรับ BDD; เป้าหมาย parity ทั้งหมดยังอยู่ในแผน | บัญชีจริง OS provider และ route ที่ยังไม่พอร์ตต้องมีหลักฐานเพิ่ม |
| เอกสารใน ./docs และ native UI | ไม่มีการย้ายข้อมูลหรือเผยแพร่ในงานดีไซน์ |

ไม่มีหน้า Database เพราะ Desktop client ไม่ได้เป็นเจ้าของ schema ฐานข้อมูลของเซิร์ฟเวอร์

## คำถาม Open

| OQ | ขาดอะไร | Owner | ต้องการภายใน |
|---|---|---|---|
| [OQ-runtime-original-build](8-open-questions.md#oq-runtime-original-build) | ตัวต้นแบบที่รันได้และ feature flags | ผู้ดูแลต้นแบบ | ก่อนรับรอง parity |
| [OQ-server-nonprod-account](8-open-questions.md#oq-server-nonprod-account) | บัญชีทดสอบ nonprod และกรณี 2FA | ผู้ดูแลบัญชี | ก่อนทดสอบ remote |
| [OQ-platform-provider-validation](8-open-questions.md#oq-platform-provider-validation) | OS passkey package/เครื่อง และ remote SSH/Unix transport | ผู้ดูแลเครื่อง | ก่อนรับรอง SSH/passkey |

## อัปเดตล่าสุด

| วันที่ | Source | MVP | สรุป |
|---|---|---|---|
| 2026-12-05 | Desktop readonly card/identity views | GPUI personal vault และ SSH | รวม Name/Address/Expiration และจัดกลุ่มเลขสำหรับ display โดยเก็บ raw copy; source differential และ local UI ผ่าน; ดู [ผลตรวจ](../VERIFICATION.md); ยังไม่รับรองทุก route หรือบัญชีจริง |
| 2026-12-05 | Desktop routes, main, auth, vault, tools, OS services | MVP1 | บันทึก flow และ BDD ก่อนปรับข้อความจบ session ของ native |

Key Connector บัญชีใหม่ยืนยันองค์กร/โดเมนแล้ว enroll V1/V2 และ retry ตาม source ได้; 23 Desktop HTTPS cases/18 GPUI executions ด้วย root lock ผ่าน รวม Close/Escape/restart/Lock/cached fallback; root gates ทั้งห้าผ่านและ exe ปกติอัปเดตแล้ว ดู VERIFICATION.md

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
