[← กลับ index](0-index.md)

| Login request | กฎ | หลักฐาน |
|---|---|---|
| BR-login-approval-snapshot | คำขอผูกบัญชี/environment/public key ที่แสดง fingerprint; refetch เช็กยังไม่ answered/หมดอายุ 15 นาทีและ key ไม่เปลี่ยน; ห้ามแทน key ใต้ fingerprint เก่า | S-login-approval / N-login-approval |
| BR-login-approval-commit | ต้องกด Confirm access หรือ Deny access; SDK ห่อ user key เดิม ไม่มี plaintext/hash ใน request; consume review ก่อนตอบ; Cancel/Lock ก่อน PUT commit ไม่ส่ง และผล PUT ไม่แน่นอนต้องโหลดตรวจใหม่ | TransferControl; source Deny ก็ส่ง wrapped key พร้อม requestApproved=false |

# กติกาธุรกิจ

| SSO native | กติกา | ขอบเขต |
| BR-key-connector | unwrap เฉพาะ authenticated connector option + hasMasterPassword=false + wrapped Key; HTTPS URL ไม่มี credentials/query/fragment/redirect; SDK ตรวจ wrapping แล้วตรวจ subject/profile/account crypto ก่อน Sync | connector 401 ไม่ถือเป็น identity revocation; ไม่มี plaintext key/offline password cache; grant DPAPI อยู่ข้าม Lock แต่ Sign out ล้าง; new-account enrollment และ existing-master SSO migration เชื่อมแล้ว; migration ใช้ fresh connector key ห่อ user key เดิมและ logout เมื่อผิดพลาด; JIT อื่นยังขาด |
| BR-sso-device-trust | SSO device approval เป็น type 0 แต่ใช้ bearer refetch ไม่มี token exchange รอบสอง; default จำอุปกรณ์และส่งเฉพาะสาม wrapped keys หลังตรวจ original user key; DPAPI device key คงข้าม Lock/logout | subject/account/server/device ต้องตรง; trust ไม่ใช่ offline password proof; admin requester type 2 เก็บ private request key ด้วย DPAPI แยก; JIT/shared unlock ยังขาด |
|---|---|---|
| BR-sso-proof | state/verifier 64 alphanumeric, SHA256 URL-base64 challenge; browser ไม่ได้ verifier/master password; callback ตรวจ state prefix ก่อน _identifier= และ URI/host/ขนาด; code รับครั้งเดียว | S-sso / N-sso; dev callback 5 นาที จองทุก localhost address ของพอร์ตเดียวกัน; connection ว่างไม่ถือเป็น callback |
| BR-sso-unlock | token/2FA สำเร็จยังไม่เปิด vault; ยืนยัน email ด้วย authenticated profile แล้วตรวจ master-password decryption/key/V2 state ก่อน Session/cache; policy สำหรับ password Login ไม่ตัดสิน SSO แต่ admin reset ยังเข้าหน้าเปลี่ยนรหัส | TDE/Key Connector/new-user จำแนกชัดเจนและไม่เปิด vault แทนขั้นที่ยังขาด |
| BR-sso-lifetime | OTP/resend ไม่ต่อเวลา browser attempt; grant ใช้ expiry เดิม และส่งเฉพาะเวลาที่เหลือตอนสร้าง Session; browser/OTP ไม่ persist; close คง validated DPAPI grant, Cancel/Lock ลบ scoped grant; master proof/Sync/cache commit แล้วลบ auth-only record; remembered 2FA token save หลัง cache commit เท่านั้น | ไม่ต่ออายุเองเมื่อ restart/proof; เฉพาะ refresh response ที่สำเร็จให้ deadline ใหม่; Windows stores ผูก authenticated email/server/device |
| BR-sso-restart | metadata discovery ไม่ unseal; worker ตรวจ DPAPI binding/expiry และ GET profile subject/email/advertised keys/reset/connector ก่อน locked route; wrong password ไม่เปิด/cache items | record ≤256 KiB, protected snapshot ≤128 KiB; no callback/OTP/password/decrypted user key/remembered proof; profile 401/403 ใช้ shared scoped cache/auth-record/sign-out cleanup; expired access token เข้า refresh ก่อน profile; invalid refresh grant จึง sign out |
| BR-sso-refresh | restore หรือ Unlock เมื่อเหลือ <300 วินาทีส่งเฉพาะ refresh_token/client_id/grant_type; update เฉพาะ bearer/refresh/deadline ไม่ import extra Key/KDF/reset; ขาด refresh ใหม่ใช้ค่าเดิม; ขาด expires_in ใช้ JWT exp เฉพาะ timer | profile identity/key/reset ตรวจเหมือนเดิม; เก็บ rotated tokens ก่อน profile; invalid_grant ลบ scoped cache/auth record และใช้ shared sign-out preferences cleanup; network/parse/other HTTP ไม่อ้างว่าสำเร็จ; Cancel ลบ late checkpoint |
| BR-sso-memory-locked | bearer หมดอายุไม่ซ่อน locked route; browser/OTP ยัง timeout ห้านาที; ก่อน Unlock refresh/revalidate แล้วจึง master proof; rotated auth fields update ใน memory ก่อน profile แม้ disk save fail; failed profile flag ต้องคงจนผ่าน | shared whitelist ไม่ persist remembered proof; refresh response ไม่เปลี่ยน key/KDF/options/factor; extra TwoFactorToken ไม่แทน proof เดิม; ไม่มี local expiry reset ตอนลองรหัส |

| Key | กฎ native authentication | หลักฐาน |
|---|---|---|
| BR-native-password-policy | EnforceOnLogin จึงตรวจ identity policy; minComplexity ใช้ source strength, minLength เป็น UTF-16, case ใช้ Unicode และ number/special ใช้ ASCII 0–9 / !@#$%^&* เท่านั้น | N-password-policy; malformed types ปฏิเสธแทน source JS coercion |
| BR-native-password-policy-continuation | ตรวจ policy บน 2FA response และคงผลที่ละเมิดจน final grant แม้ policy หายหรือ EnforceOnLogin=false; new-device response ไม่ตรวจ; final token/key validation ทำก่อน restricted Sync; ไม่ hydrate/cache vault | AC-auth-password-policy; source evaluator และ public Desktop HTTPS |
| BR-native-password-change | current proof ต้องผ่าน, new ต่างจาก current, >=12 UTF-16, confirm ตรง, hint <=50; warning ก่อน policy, No คง form; ใช้ token KDF กับ PM31088 salt จาก config snapshot เดิม | S-password-change / N-password-change; admin PUT ไม่มี current hash, policy POST มี current hash; ทั้งคู่เก็บ key เดิม |
| BR-native-password-change-commit | ก่อนส่งให้ยกเลิกได้; HTTP success เปลี่ยนเป็น Updated แล้ว wipe secrets ก่อน cleanup; retry cleanup ห้ามส่ง update ซ้ำ; marker กัน saved-cache unlock จน online grant ปกติหรือ logout | checks/password-change-20261207/core-result.json / requests.json |
| BR-native-invite-boundary | Desktop source ใช้ NoopOrganizationInviteService; ไม่รับ direct/open invite state หรือส่ง web invite fields จาก native personal Signup | S-desktop-auth-binding; native parser ปฏิเสธ unsupported invite parameters ก่อน IO |
| BR-native-signup-reset | กลับ Start ต้องสร้าง master/confirm/hint/link input ใหม่เพื่อตัด undo เดิม; warning No กลับ Password จึงคง form และ verified context; Cancel ทิ้ง flow รวม late worker result | checks/signup-reset-20261207; ไม่ส่ง finish หรือ proof ระหว่างการตรวจ reset |
| BR-native-signup-launch | CLI ต้องมี --server และ --signup-link คู่กันโดยห้ามผสม Help/Preview/SelfTest; ตรวจ route/origin/path/proof ก่อน IO และย้าย parsed proof เข้า worker ครั้งเดียว | N-registration-launch; ไม่อนุมาน server จาก untrusted link และไม่แสดง proof ใน Debug/error |
| BR-native-signup-created | เปลี่ยนเป็น Created หลัง finish สำเร็จก่อน auto Login; Login ล้มเหลวต้องไป sign-in โดยห้าม finish/submit/back สร้างบัญชีซ้ำ | src/signup.rs, src/desktop.rs; checks/signup-flow-20261207 |
| BR-native-signup-proof | proof และ assessed password/hint อยู่ใน memory แบบ Zeroizing; warning No ทิ้ง assessed form แต่คง verified context, Lock/Cancel/เปลี่ยน auth path ทิ้ง Signup | src/signup.rs, src/desktop.rs, src/gpui_signup.rs |
| BR-native-signup-warning | weak score ต่ำกว่า 3 และ exposed count มากกว่า 0 แยกสามคำเตือน; ปิด breach check ได้และ default เปิด; lookup error ต้องหยุดโดยไม่สร้างบัญชี | AC-native-signup-flow; N-registration-flow |
| BR-native-login-challenge | HTTP 400 TwoFactorProviders2 ที่ไม่ว่างมาก่อน exact ErrorModel.Message new-device marker; รองรับ provider 0/1/3; default YubiKey ก่อน Authenticator ก่อน Email, method list เรียง Email/Authenticator/YubiKey; HTTP 200 ยังต้องผ่าน token/key/Sync และ unsupported-reset/connector guards | src/login_challenge.rs, src/server.rs; source classifier/provider และ HTTPS probes ใน VERIFICATION.md |
| BR-native-login-proof | password/master/hash/code เป็น Zeroizing memory-only; password จำเป็นต่อ unlock KDF ที่แยกจาก auth และไม่ serialize/log/Debug; API rejection เก็บ retry, transport/client/crypto failure ล้าง; resend error คง proof; 5 นาทีจาก challenge แรก ไม่ต่ออายุ retry/resend/เปลี่ยนขั้น; token reply ที่รับทันเวลาหยุด verification timer ก่อน Sync | HTTPS/core/native evidence ใน VERIFICATION.md |
| BR-native-password-salt | อ่าน pm-27060-password-prelogin-from-sdk ครั้งเดียวต่อ attempt; default false/API path ไม่อ่าน server salt; SDK path เก็บ salt เดิม และ missing/null fallback email แต่ empty string คงค่า; derive trim/lowercase salt โดยไม่แก้ password | S-password-prelogin, N-password-prelogin |
| BR-native-password-unlock | ถ้า token ให้ MasterPasswordUnlock ต้องใช้ Salt/Kdf/MasterKeyEncryptedUserKey ของชุดนั้น ไม่ใช้ auth master หรือ fallback ไป Key เมื่อชุด nested ผิด; source modern minimum PBKDF2 5000 / Argon2 2,16MiB,1 พร้อม native upper bounds เดิม | S-password-prelogin, N-password-prelogin |
| BR-native-prelogin-compat | modern endpoint 404/405 จึง fallback ไป flat API prelogin; 500/invalid JSON/missing KdfSettings ไม่ fallback; config fetch failure log และใช้ source default email salt ส่วน selected flag ผิด type ปฏิเสธ | N-password-prelogin |
| BR-native-cache-salt | header.kdf เพิ่ม kdfSalt เฉพาะเมื่อค่าต่างจาก email และอยู่ใน authenticated metadata; open/reprompt ใช้ค่าเดิม; old email-derived header คงรูปแบบ; wrong password/tampered salt ไม่เขียนทับ bytes | N-password-prelogin; ไม่มี migration rewrite หรือ online-login fallback เข้า cache |
| BR-native-login-email | ส่ง Email 2FA ครั้งแรกอัตโนมัติผ่าน /two-factor/send-email-login ด้วย password/device proof และ no bearer; เลือกกลับไม่ส่งซ้ำ, Resend ส่งได้อีก; delivery error คง pending, token failure ใช้กฎเดิม; code trim และส่ง provider 1 | source Email component/API/request; HTTPS/native evidence |
| BR-native-login-yubikey | provider 3 รับ OTP แบบ keyboard input; ช่อง masked/autofocus, trim รอบ code แต่ไม่เปลี่ยน case/เนื้อหา; Enter ส่งครั้งเดียว; ไม่มี Resend; ใช้ retry/deadline/cancel/cache gate เดิม | S-yubikey-login, N-yubikey-login; source/HTTPS/native ใน VERIFICATION.md |
| BR-native-login-method | เลือกได้เฉพาะ supported methods ที่ server แจ้ง; ล้าง code เมื่อเปลี่ยน, รักษา selected method เมื่อ server ขอ 2FA ซ้ำ; ไม่ต่ออายุ deadline; timeout/Lock ปิด modal | src/login_challenge.rs, desktop.rs, gpui_preview.rs |
| BR-native-remember | checkbox default No; ไม่แสดงบน new-device; busy disabled, API retry คง choice, เปลี่ยน method/Lock/account/mode ล้าง; remembered provider 5 ใช้ remember=0 และ explicit initial OTP มาก่อน | S-remember-device, N-remember-device |
| BR-native-remember-storage | DPAPI ผูก Windows user และ account/server/device entropy; file แยก session cache; คงหลัง Sign out; TwoFactorToken จาก server เก็บหลัง key/Sync/cache commit เท่านั้น; nonempty 400 providers ล้าง proof เดิมแม้ provider ยังไม่รองรับ | N-remember-device; source/DPAPI/HTTPS/native evidence |
| BR-native-password-hint | ส่ง email ตามที่กรอกโดยไม่มี bearer/password proof; success ไม่ parse response body และไม่เปิด session; error คง form; Cancel/Lock เปลี่ยน route และทิ้ง late result แต่ยกเลิก email ที่ส่งแล้วไม่ได้ | S-password-hint, N-auth-help |
| BR-native-registration-service | email ตาม Angular 21.2.17 required/email; name ว่าง → null, ค่าอื่นไม่ trim; token ผูก email/server ใน zeroizing memory และ Debug ไม่แสดง proof; Start null/204 → CheckEmail หรือ token → Finish context; clicked สำเร็จก่อน Finish จาก email link; typed V2 keys/JSON reply; ไม่มี local authentication/cache mutation | S-registration, N-registration |
| BR-native-registration-kdf | ตาม pinned SDK: host bitwarden.com/eu รวม subdomain ใช้ Argon2id 6/32MiB/4; self-hosted/Gov ใช้ PBKDF2 600000; ปฏิเสธ domain suffix ปลอม; request email คง case แต่ salt trim/lowercase; ใช้ SDK derive helpers พร้อม source KDF แทน Rust SDK default ที่ต่าง | S-registration, N-registration |
| BR-native-auth-enter | Single-line auth Enter ให้ PressEnter submit ครั้งเดียวและ consume action ก่อน IME ไม่ให้แทรก newline; unlocked editor behavior คงเดิม | Native email และ Authenticator key dispatch regression |
| BR-native-recovery | URL เป็น US/EU หรือ HTTPS self-hosted base รวม path + /#/recover-2fa; ไม่มี email/token/query; launcher ไม่เปลี่ยน pending proof/deadline | S-auth-recovery, N-auth-help |
| BR-native-login-cancel | Back/Escape/Lock/account/mode/close ล้าง UI/proof และ cancel shared gate; cancellation ก่อน commit ไม่เขียน cache; commit ที่เริ่มแล้วอาจจบ cache โดย UI ไม่เปิดกลับ | src/desktop.rs, src/gpui_preview.rs |


| BR | กติกา | หลักฐาน |
|---|---|---|
| BR-transfer-file-password | File password แยกจาก master; export ต้อง nonempty และ confirm ตรงกันก่อน picker; import ปฏิเสธ JavaScript whitespace-only ตาม source | S-transfer-protected, N-transfer-protected |
| BR-transfer-protected-kdf | PBKDF2 import iterations 5000–2000000; Argon2id t=2–10/m=16–1024 MiB/p=1–16; ต้องเป็น integer และตรวจ bounds ก่อน derive; salt ใช้ข้อความ UTF-8 ไม่ decode Base64 | S-transfer-protected, N-transfer-protected |
| BR-transfer-protected-secrets | Local export ใช้ PBKDF2 600000, random salt 16 bytes/validation UUIDv4/IVs; HMAC ตรวจ validation และ data ก่อน parse; password/key/plaintext ไม่อยู่ใน prefs/logs หรือ temp file | N-transfer-protected |
| BR-transfer-protected-limit | จำกัด encoded/decrypted 32 MiB และ metadata validation เดิม; base64 overhead อาจทำให้ plaintext ที่เล็กกว่า 32 MiB ส่งออกไม่ได้; format/secret snapshot ไม่รับค่าใหม่จาก UI ระหว่างรอ | N-transfer-protected |
| BR-transfer-protected-source-quirk | Source export required อนุญาตรหัสไฟล์ whitespace-only แต่ import ปฏิเสธ; native คง asymmetry นี้ และยังไม่รับรองการใช้งานรหัสกลุ่มนี้ | S-transfer-protected, N-transfer-protected |
| BR-import-csv | normalize CRLF/CR เป็น LF และใช้ JavaScript whitespace; sniff 10 rows ตาม consistency/mean field count; duplicate known header ใช้ตัวแรก; missing name เป็น --, unknown type เป็น Login, favorite nonblank ที่ไม่ใช่ 0 เป็น true; คอลัมน์นอกรูปแบบ Bitwarden ที่มีข้อมูลทำให้ปฏิเสธทั้งไฟล์ | S-import-csv, N-import-csv |
| BR-import-csv-fields | custom field แยก newline และ delimiter : ตัวสุดท้ายที่ตามด้วย space เป็น Text; URI ใช้ legacy fallback เมื่อ primary เป็น empty string, trim/prefix http ถ้ามี dot และไม่มี ://, truncate 1000 UTF-16 units; normalize folder backslash/leading slash และเพิ่ม parents | S-import-csv, N-import-csv |
| BR-import-csv-atomic | จำกัด 32 MiB/4096 columns/100000 items; reject quote/width/UTF-8 ผิด, timestamp ที่ไม่ใช่ ISO, surrogate ที่ถูกตัดครึ่ง และ unsupported local reprompt ก่อน commit; error ไม่แสดงค่าที่นำเข้า | N-import-csv; source ยอม malformed/JS Date บางกรณีได้กว้างกว่า |
| BR-export-csv | CSV ส่งออกเฉพาะ Login/Note ที่ไม่อยู่ Trash; favorite true เป็น 1 และ false ว่าง; fields เป็น name: value คั่น newline, URI array join comma, archive date เป็น ISO UTC milliseconds; empty export เป็นไฟล์ว่างไม่มี header | S-export-csv, N-export-csv |
| BR-export-csv-loss | ไม่เก็บ field types/URI match/password history/FIDO2/attachments หรือชนิดอื่นใน CSV; แจ้งก่อนส่งออกและแนะนำ JSON สำหรับข้อมูลที่ครบกว่า; formula strings คง source โดยไม่เติม apostrophe | S-export-csv, N-export-csv |
| BR-transfer-json-atomic | personal plaintext JSON ต้องผ่านทั้งไฟล์ก่อนเพิ่มใน local vault; IDs ใหม่ไม่แทนที่รายการเดิม; invalid/oversize/unsupported policy หรือ pending save ไม่เปลี่ยนคลัง; duplicate folder names ที่ local แยกไม่ได้ต้อง error; account-restricted encrypted/org/browser/remote formats ยังไม่รองรับ; password-protected JSON ใช้ BR-transfer-protected-kdf | S-transfer-json, N-transfer-json |
| BR-transfer-json-secrets | metadata ของ cipher/URI/custom fields อยู่ใน encrypted local v4; v1–v3 ยังอ่านได้โดยไม่ rewrite; downgrade v4 ต้อง fail authentication; export ยืนยันรหัส unlocked session และสร้างไฟล์ใหม่; write failure อาจเหลือ partial plaintext ต้องแจ้ง; GPUI display/agent snapshots ไม่รับ opaque metadata | S-transfer-json, N-transfer-json |
| BR-transfer-json-edit | metadata สะท้อนค่าปัจจุบันและรักษา unknown attributes ตาม row identity; rebase indexes หลัง reorder และ update revision date; Clone ล้าง FIDO2/attachments ใช้วันที่ใหม่; archive เก็บเวลาจริง; history ตาม BR-item-password-history | S-transfer-json, N-transfer-json |
| BR-item-password-history | Login เดิมที่ไม่ว่างและ changed/deleted Hidden ที่ชื่อและค่าเดิมไม่ว่างเพิ่มล่าสุดก่อนโดยใช้ Hidden ชื่อแรกใน draft มาเทียบ; เก็บ 5 รายการ; passwordRevisionDate เปลี่ยนเมื่อ Login เดิมที่ไม่ว่างเปลี่ยนเท่านั้น | S-item-password-history, N-item-password-history |
| BR-transfer-session-lock | Lock ล้าง dialog/รหัสผ่านและรักษาสถานะ locked เมื่อผลกลับ; ยกเลิกงานก่อนเริ่มเขียนได้ แต่หลังเริ่มเขียนต้องรายงานผลจริงและรอก่อนปิดหน้าต่าง | N-transfer-json; transfer-lock-result.json |
| BR-login-passkey-subtitle | Login ใช้ username เดิมก่อนเสมอ รวม whitespace; ว่างจึงใช้ userName ของ FIDO2 ตัวแรกเท่านั้น; null/empty ไม่ข้ามไปตัวถัดไป; basic/table/advanced อ่านผ่าน gate ไม่อ่าน private key และ metadata เสียต้องแสดง error | S-login-subtitle, login-fido-source-result.json |
| BR-protected-display-uri | display copy ที่ยังไม่ผ่าน proof หรือ policy ไม่รองรับต้องล้างทั้ง uri และ uris; ยืนยันแล้วอ่านได้เฉพาะช่วง proof ใช้ได้; ไม่แก้ record/ciphertext ต้นฉบับ | Session.display_contents, protected-uri-before/result.json และ test reprompt เดิม |
| BR-custom-fields-edit | None รักษา raw ที่ยังไม่โหลด; Some(empty) หมายถึงล้างรายการ; ตรวจ source index ซ้ำ/หาย ชนิดเดิม และ fingerprint ของ revision+fields; เก็บ unknown properties และ Hidden ที่ไม่มีสิทธิ์; clone เข้ารหัสด้วย key ใหม่ | `encode_custom_fields`, `validate_custom_revision`; custom-edit core probe |
| BR-custom-fields-local | มี custom_fields ใช้ envelope v3/AAD v3; ยังอ่าน v1/v2; ห้าม downgrade header แล้วถอดรหัสผ่าน; metadata/Cancel ไม่ทำฟิลด์หาย | `src/vault.rs`; AC-custom-fields-edit |
| BR-custom-fields-read | Checkbox เลือกเฉพาะ string `true`; Linked เป็น label ตามชนิดรายการ ไม่ใช่ค่าจริง; ตรวจ master-password proof ก่อนอ่าน และไม่ถอดรหัส Hidden เมื่อ viewPassword=false; unknown เก็บ raw, known ciphertext เสียต้องแสดง error | original custom-fields-v2 component; `src/custom_fields.rs`, `src/server.rs`; AC-custom-fields-view |
| BR-document-cipher | Passport type 8 / DriversLicense type 7; ทุกฟิลด์รวมวันที่เข้ารหัส; empty → null ใน server payload; เก็บ unknown/raw/item key และ clone เปลี่ยน key; hidden/read-only/reprompt ใช้ guard เดิม | S-document-items, N-server, N-structured |
| BR-document-date | เดือนมี empty + January–December; วัน/ปีกรองเลข ASCII และจำกัด 2/4 ตัว; ว่างทั้งหมดได้; เมื่อแก้ต้องครบ 3 ช่อง ปี 4 ตัว และวันถูกตามเดือน/ปี; คง JS year 0–99 mapping; วันที่นำเข้ายังไม่แก้คง raw; input init ไม่ทำ draft dirty; แก้แล้วกลับค่าเดิมยังถือว่าเคยแก้และ canonicalize | S-document-date, N-document-date |

| BR | กติกา | หลักฐาน |
|---|---|---|
| BR-bank-account | personal cipher type 6; ทั้ง 10 ฟิลด์เข้ารหัส รวม accountType; เก็บ unknown fields และ ciphertext เมื่อสิทธิ์ซ่อนค่า; read-only/reprompt ใช้ guard เดิม; bankName เป็น model summary; PIN กรองเฉพาะการเปิด/แก้ฟอร์ม ไม่ rewrite ตอน sync | S-bank-account, N-structured, N-server |
| BR-table-subtitle | bankName เป็น model summary; ตารางใช้ประเภทที่รู้จักและเลขท้าย 4 UTF-16 units เมื่อยาวเกิน 4, ความยาว 2–4 ซ่อนตัวแรก, 0–1 ไม่แสดงเลข; unknown accountType ไม่แสดงชื่อประเภท; Card ยาวอย่างน้อย 4 แสดงท้าย 4 หรือท้าย 5 เมื่อขึ้น 34/37 และยาวอย่างน้อย 5; ไม่ trim Identity; ไม่ format รายการที่ can_reveal=false | S-table-subtitle, N-table-subtitle |

Feature: ความปลอดภัยและความเป็นเจ้าของ · MVP: ต้นแบบ · Latest: New

| Key | กฎ | เงื่อนไข/ข้อยกเว้น | หลักฐาน |
|---|---|---|---|
| BR-reprompt-dialog | item ที่ต้องใช้ master-password proof เปิด dialog และไม่แสดง private underlay ก่อนผ่าน | empty ไม่เริ่ม worker; eye Enter/Space toggle ไม่ submit; Escape/Cancel ล้าง input/undo และ revoke ผล proof ที่มาช้า; dirty draft ต้องเลือก discard หรือ keep โดยยังซ่อนข้อมูล; ไม่ override hidden/read-only | S-reprompt, N-reprompt-dialog |
| BR-background-sync | unlocked remote ตรวจทุก 5 นาที; last successful Sync ห่าง 6 ชั่วโมงจึงเช็ก revision; manual Sync forced; legacy timestamp ไม่มี/0 ใช้ full Sync; unchanged เลื่อน timestamp โดยไม่ล้าง grant | failure ไม่เลื่อน last_sync; cache write fail คง timestamp เดิมและแจ้ง error; draft/dialog/worker defer; ไม่ reset idle/status; accountDeleted Sign out เฉพาะ active account และ Lock แม้ cleanup fail; late result ไม่เปิด session | S-background-sync, N-background-sync |
| BR-server-export | ตรวจ export/ownership/restricted policy จาก authenticated Sync และเก็บใน encrypted cache; Unknown/Invalid ห้าม export; master verification ใหม่จาก account KDF | ตัด org/Trash/gated/restricted; CSV เฉพาะ Login/Note; JSON ครบ supported personal inventory; ไม่ใช้ UI redaction values/grants; IDs จริง; no-overwrite/cancel gate; protected ใช้ account KDF; unsupported sealed format ไม่สร้างไฟล์ | S-server-export, N-server-export |
| BR-window-geometry | หยุดย้าย/resize 400 ms และ accepted close เก็บ normal screen bounds/maximized แยกจาก vault ใน LOCALAPPDATA/Harbor Vault; ทุก build ใช้ monitor/relative position เดิม; migrate legacy เมื่อ shared ไม่มี | dirty close refusal คง draft แต่ geometry ที่ย้ายยังจำได้; ค่าซ้ำไม่เขียน; minimized ไม่เก็บ sentinel; disconnected/offscreen titlebar คืน primary; invalid/pending คงไฟล์และแจ้ง error; scope Windows GPUI | ผู้ใช้ 2026-12-07, N-window-geometry |
| BR-editor-visibility | eye เปลี่ยนเฉพาะ mask ของแต่ละช่อง Password/TOTP/sensitive Card/Identity/Bank/Passport/License; ไม่แก้ค่าและไม่ทำ draft dirty | busy/locked/restricted ปิดและตรวจซ้ำตอน click; Clone ใช้ source permission; TOTP server รุ่นเก่าที่ไม่โหลด key คง disabled; เปิด editor ใหม่กลับ masked | S-editor-visibility, N-editor-visibility |
| BR-auth-visibility | master และ confirmation เริ่ม masked; click/keyboard eye toggle เฉพาะช่องโดยไม่เปลี่ยนค่า | busy ปิดทั้ง input/toggle; credential reset เปลี่ยน entity ใหม่ ล้าง undo/visibility เมื่อ mode/account/submit/Lock | S-auth-visibility, N-auth-visibility |
| BR-generator-personal-options | Password เลือกอย่างน้อยหนึ่งชุด, minimums ขยาย length; ปิดทุกชุดคืน upper/lower; passphrase ใช้ EFF wordlist กับ separator/case/one digit | core ปฏิเสธ invalid; UI intermediate invalid ล้าง output/Copy และ commit numeric เข้า bounds; Lock ล้าง output/clipboard/in-memory options; Unlock โหลด Password/Passphrase preferences ของบัญชี; ไม่สร้าง vault item หรือ item password history; generated credential เก็บตาม BR-generator-history | S-generator-options, N-desktop |
| BR-generator-history | บันทึกเมื่อ UI Generator สร้างค่าสำเร็จ รวม draft แม้ภายหลัง Cancel; duplicate exact value ข้าม category ไม่เพิ่ม/เปลี่ยนวันที่หรือลำดับ; จำกัดล่าสุด 200 | ค่าว่างเก็บได้แต่ไม่แสดงแถว; Clear เปิดเมื่อ raw history ไม่ว่างและต้องยืนยัน; Lock ปิด nested dialogs/ห้ามอ่านและคง disk, Sign out ลบเฉพาะบัญชีพร้อมแจ้ง cleanup failure | S-generator-history, N-generator-history |
| BR-generator-preferences | Password/Passphrase และ Username configuration เป็น public options ตาม source; email/domain เป็น configuration แต่ generated credential/website/API token ไม่อยู่ในไฟล์นี้ | อ่าน v1 โดยไม่ rewrite; เปลี่ยนสำเร็จจึงเขียน v2 แบบ bounded/atomic แยกบัญชี/region; numeric invalid ไม่ save; อีก algorithm คงค่าที่ save สำเร็จ; Lock เก็บ disk options และ Sign out ลบเฉพาะบัญชีนั้น | S-generator-preferences, S-username-preferences, N-generator-preferences |
| BR-username-defaults | email/domain ที่ว่างตาม JavaScript trim ใช้ค่า account email/domain โดยไม่ trim ค่าที่ตั้งเอง | ใช้ defaults ใน memory ไม่ rewrite ตอนอ่าน; draft อาจจำ algorithm แต่ไม่เปลี่ยน root tab และทิ้ง website เมื่อปิด/Lock; Password/Passphrase kind คงแยกจาก Username | S-username-preferences, N-generator-preferences |
| BR-generator-username | Random word ใช้หนึ่งคำ EFF และ optional capitalize/4 digits; Plus ขยาย tag ตาม unanchored source parser; Catch-all random 8 chars | malformed plus input คืนเดิม, empty catch-all ปิด Copy, leading-@ คง double-@ quirk; Blur ไม่ตัด email/domain; Lock reset; ไม่ provision alias/mailbox หรือแก้ vault | S-generator-username, N-desktop |
| BR-generator-editor | Generate Login เป็น modal ตาม target; ใช้เฉพาะ nonempty/no-error และตรวจสิทธิ์/draft ซ้ำ | Cancel/Escape ไม่ patch; Use เปลี่ยนช่องเดียวและ mask password; Save เป็นขั้นแยก; Lock ทิ้ง modal/draft/output; username ไม่ต้องมีสิทธิ์ reveal password แต่ password generation ต้องมี | S-generator-editor, N-desktop |
| BR-generator-website | Website Catch-all ใช้ hostname หรือ raw fallback แล้ว concatenate กับ domain ที่ตัด @ หน้าหนึ่งตัว | ไม่มี randomness/network; ใช้ URL แรกตามลำดับที่ไม่ใช่ desktopapp://; context ว่างปิด Copy/Use; mode reset/ทิ้ง context ตอน Lock; ไม่ provision mailbox | S-generator-website, N-desktop |
| BR-login-url-list | URL rows คงลำดับและ match/unknown metadata ตามแถว; UI มีอย่างน้อยหนึ่ง input | Add default match; Remove/Move ไม่แตะ private fields; stale revision/origin ปฏิเสธ; server checksum refresh และ clone rekey | S-login-uris, N-login-uris |
| BR-login-uri-match | null/0/1/3/5/2/4 = Default/Base domain/Host/Exact/Never/Starts with/Regular expression | advanced ที่ต่างจากค่าเดิมต้องยืนยัน; Cancel/Escape คืนค่าเดิม, Continue แก้ draft, Save แยก; Lock ล้าง pending; unknown integer คงเดิม | S-login-uris, N-login-uris |
| BR-local-uri-format | อ่าน legacy v1 ได้; ไม่มี URI list ไม่แปลงไฟล์เอง | typed-URI save ใช้ v2 (หรือ v3 เมื่อมี custom fields) + authenticated version เพื่อให้ writer เก่าปฏิเสธ; เปลี่ยนเลข version ย้อนหลังต้องเปิดไม่ได้ | N-login-uris |
| BR-auth-environment-isolate | บัญชีผูกกับ environment ที่เลือก | เปลี่ยน region ต้องล้าง prelogin cache ที่อาจอ้างอีเมลเดิม | S-login |
| BR-auth-challenge-gate | Login ยังไม่จบหากมี challenge หรือยังไม่มีกุญแจถอดรหัส | TDE, 2FA, new-device และ policy อาจพาไปหน้าอื่น | S-login, S-redirect |
| BR-session-lock-distinct | Lock ล้าง memory แต่เก็บ encrypted cache; manual Sign out ยืนยันก่อนลบ cache บัญชี active; background revision ลบเฉพาะบัญชีที่ server แจ้ง accountDeleted | remembered route ไม่ใช่ unlock; PIN/biometrics/full route parity ยังไม่พร้อม | S-app, S-unlock, N-main, N-cache, N-account-state |
| BR-startup-identity-only | Startup settings เก็บ identity เท่านั้นและไม่ทำ authentication | validate version/fields/size; invalid settings ไม่ถูก overwrite และ write failure ไม่ทำให้ auth ที่สำเร็จล้มเหลว | N-account-state, N-gpui |
| BR-vault-account-scope | ทุก action ใช้ active account และสิทธิ์ของรายการ | org/shared folders และ collection มี policy เพิ่ม | S-vault, S-app |
| BR-vault-restricted-view | กฎชนิด/องค์กรกรอง successful list/search/count รวม Trash/Archive; failure views ยังแสดง | type filter ซ่อนเมื่อไม่มี org อนุญาต; คง open editor ระหว่าง Sync; ไม่แทน item authorization ด้วย presentation snapshot | S-restricted-view, N-server, N-gpui |
| BR-vault-folder-filter | เลือกหลาย folder แบบ OR แล้ว AND กับ Search/category; ไม่เลือกหมายถึงไม่กรอง | server แยกด้วย ID; local แยกด้วยชื่อเต็ม; No folder เฉพาะไม่มี ID; stale selection ไม่ขยายผลอัตโนมัติ; Lock ล้าง selection | S-filter-folder, N-gpui |
| BR-vault-folder-lifecycle | ลบเฉพาะ folder; items ย้ายไป No folder โดย secret/Archive/Trash เดิมไม่เปลี่ยน | rename ไม่เปลี่ยน descendant paths; local full names ต้องไม่ซ้ำและบันทึก catalog แบบ atomic; server recheck ID/name และ sync ก่อนรายงานสำเร็จ | S-folder-manage, N-server |
| BR-vault-folder-tree | row/card count รวม active subtree แต่ตารางใน folder ใช้ exact ID เท่านั้น | missing parents รวมชื่อ node; ชื่อซ้ำผูกลูกกับ first matching sibling; breadcrumb ไม่มี ancestor ปลอม; unknown route ไม่เป็น All | S-folder-tree, N-gpui |
| BR-vault-folder-chip | parent toggle เพิ่ม/ลบ own ID และ descendants ทั้งหมด; partial คลิกแล้วเลือกครบ | expander ไม่เปลี่ยน selection; counts ใช้ other filters โดย clear chip ตัวเอง; option search เก็บ matching ancestors แต่ไม่เลือกแค่ผลที่เห็น | S-folder-chip, N-gpui |
| BR-vault-archive-state | Archive เป็น user field แยกจาก Trash และ edit/private permissions | native full personal/org ต้อง current key/access; archive ใช้ effective personal/org premium แต่ unarchive ไม่ต้อง; fresh reprompt เดิม; PAM/leases ยังขาด | S-archive-service, N-server |
| BR-vault-archive-save | metadata form save ของ expired-premium archived item ต้อง unarchive พร้อม save | favorite/lifecycle action ไม่ทำ implicit unarchive; local ไม่มี subscription gate | S-archive-form, N-server |
| BR-vault-archive-credentials | archived credentials ไม่ใช้ในการลงชื่ออัตโนมัติ | SSH export/list/sign/pending race และ passkey assertion ต้องตรวจ flag; อ่าน/copy ภายใต้สิทธิ์เดิมยังทำได้ | S-ssh-archive, N-desktop, N-agent |
| BR-vault-permanent-delete | native ลบถาวรได้เฉพาะ Trash item ที่มี delete permission หลังยืนยันชื่อและผลถาวร | Cancel/Escape/Lock ยกเลิก proof; worker ตรวจ target และสิทธิ์อีกครั้ง; local persist fail rollback; remote ack ที่ตามด้วย sync fail ไม่ใช่ rollback บน server | S-delete-dialog, S-delete-api, N-desktop, N-server |
| BR-vault-lifecycle-permissions | Delete และ Restore ใช้ boolean flags ของตนเองและ current item access | permissions object ที่ไม่รู้จัก/ไม่มี flag ปฏิเสธ; legacy ไม่มี object ใช้ edit fallback; hidden value ไม่เท่ากับไม่มี delete permission | S-lifecycle-permissions, N-server |
| BR-vault-batch-snapshot | Empty trash ใช้ unique IDs ของ loaded personal Trash ที่ยืนยันทั้งหมด ไม่ใช้ search เป็นขอบเขต | snapshot ที่เปลี่ยนหรือ target ที่ไม่มีสิทธิ์ทำให้ไม่เริ่ม IO; local ใช้ save เดียว; server ส่ง ids เดียวแล้ว sync/cache และตรวจ target หายครบ | S-bulk-delete-api, N-desktop, N-server |
| BR-vault-selected-folder-move | Add to folder ใช้ unique selected personal IDs ไม่เกิน 500 ที่ไม่อยู่ Trash รวม archived | fresh reprompt ก่อน selector; Existing ID ต้องยังอยู่หรือเลือก No folder; Keep ปฏิเสธ; ไม่อาศัย edit/private flags และคง unselected membership/raw fields | S-item-batch-move, N-server, N-desktop |
| BR-vault-batch-proof | batch ที่มี reprompt ตรวจ master password สดครั้งเดียวและตรวจทุก target | grant ชั่วคราวผูกกับ preflight ไม่คงหลัง error/success; unknown policy/partial item ยังปฏิเสธ; server อาจไม่ atomic จึงไม่อ้าง rollback remote | N-server |
| BR-vault-selected-lifecycle | selected Trash/Restore/Delete ใช้ snapshot unique IDs ไม่เกิน 500 รวมรายการที่ Search ซ่อน | Delete ถาวรเฉพาะ selected Trash; ไม่รวม unselected Trash; Restore คง archived flag และไม่ถาม confirmation เพิ่ม; Trash/Delete reprompt ก่อนยืนยัน | S-item-batch-lifecycle, N-server, N-desktop |
| BR-vault-password-reprompt | การเปิดรายการที่ reprompt=1 ต้องยืนยัน master password; grant ผูกกับรายการเดียว | เปลี่ยนรายการ/sync/Lock/cache restore ล้าง grant; unknown policy ปฏิเสธ; cancel ไม่รับผล worker ที่มาช้า | S-vault, S-reprompt, N-server, N-cache |
| BR-vault-hidden-password | viewPassword=false ห้าม reveal/copy/private-value edit | แก้ metadata ได้เมื่อ edit=true โดยรักษา ciphertext เดิม; proof ไม่ override server permission | S-reprompt, N-server |
| BR-vault-edit-before-request | ทุก mutation ของรายการเดิมตรวจ verification และ edit ก่อนส่ง HTTP | รวม Trash/Restore; edit ที่ไม่ใช่ boolean หรือ null ไม่ถือว่าอนุญาต | N-server |
| BR-ssh-reprompt-separate | SSH agent ไม่รับ grant จาก drawer | ส่งให้ agent เฉพาะ key ที่ใช้ private value ได้โดยไม่ต้อง reprompt | N-main, N-server, N-gpui |
| BR-vault-edit-preserve | ยกเลิกการเปลี่ยนรายการเมื่อยังมี draft ต้องจัดการ unsaved edits | ต้นแบบมี dialog guard; GPUI บล็อกเปลี่ยนรายการ/ปิดหน้าต่างและยืนยันก่อนทิ้ง draft; egui ยังขาด | S-vault, S-send |
| BR-send-policy-gate | Send ขึ้นกับ policy และชนิดที่เปิดใช้ | ต้อง confirm ก่อน delete หรือ remove auth | S-send |
| BR-ssh-active-key | ไม่ sign ด้วย key ที่ไม่มีใน active vault | เคลียร์ remembered authorization เมื่อ lock หรือสลับบัญชี | S-ssh |
| BR-ssh-approval-scope | remembered authorization แยก forwarded/local และ host | ต้นแบบอาจเก็บ public identity ขณะล็อก แต่ต้อง unlock ก่อน sign; คำขอขณะล็อกบน Windows แจ้งที่ tray ครั้งเดียวต่อการล็อก ไม่เปิดหน้าต่างเอง; GPUI เก็บเฉพาะ public key ไม่เก็บชื่อ และลบเมื่อ sign out สลับไปบัญชีที่ล็อก หรือปิด agent | S-ssh |
| BR-passkey-user-verification | ต้องเคารพ reprompt และ userVerification | การปลดล็อกคลังนับเป็นการยืนยันตัวผู้ใช้; รายการที่ตั้ง reprompt ต้องผ่าน Windows Hello; cancellation/unknown reprompt ห้ามถือว่ายืนยันแล้ว | S-fido |
| BR-passkey-save-confirm | บันทึก credential ก่อนแจ้ง OS ว่าสำเร็จ | create/update ใช้ server; abort ไม่ควรทิ้งรายการใหม่ | S-fido |
| BR-session-clipboard-clear | ต้นแบบขอ clearPendingClipboard เมื่อ lock/logout | ก่อน quit ล้างเฉพาะค่าที่แอปเคยเขียนและยังตรงกัน | S-app, S-clipboard |
| BR-clipboard-delay | Copy จับ snapshot delay; copy ใหม่แทน deadline เดิม; default 5 นาที | expiry ล้างเฉพาะ exact text match แล้วทิ้ง ownership; Never ไม่ตั้ง deadline แต่ Lock/exit ยังล้างค่าของตน; setting ใหม่มีผลกับ Copy ถัดไป | S-clipboard-delay, N-clipboard-delay |
| BR-session-numeric-timeout | ใช้ค่าที่บันทึกสำเร็จ ไม่ใช้ draft ที่ invalid; focused view ไม่ auto-lock | Custom ชั่วโมงเต็ม ≥0, นาทีเต็ม 0–59, รวม ≥1; overflow ปฏิเสธ; Immediate=0 เมื่อ inactive; remote ไม่ใช้ค่า local | S-session-timeout, N-session-timeout |
| BR-minimize-copy | minimizeOnCopy เริ่ม false และจำแยกบัญชีในเครื่อง | Copy ผ่าน permission/validation ก่อนเขียน clipboard แล้วค่อย minimize; timer ยังล้าง owned text ตอน minimized; save delay API เดิมต้องไม่ทิ้ง flag | S-minimize-copy, N-clipboard-delay |
| BR-native-storage-separate | server cache อยู่ใต้ harbor.accounts โดยไม่เขียนทับ local harbor.vault | tokens/key/data อยู่ใน authenticated ciphertext; header มี endpoint/email/KDF | N-main, N-server, N-cache |
| BR-native-cache-challenge-gate | สร้าง cache key หลัง Login/challenge และ sync สำเร็จเท่านั้น | ไม่มี fallback อัตโนมัติจาก Login ที่ผิดไปเปิด cache เก่า | N-server, N-cache |
| BR-native-cache-offline-scope | local unlock แสดงสำเนาล่าสุด; แก้ไข/sync ต้องออนไลน์ | token หมดอายุหรือ server ปฏิเสธต้องแจ้ง error โดยไม่อ้างว่าส่งงานสำเร็จ | N-server, N-cache |
| BR-native-session-local-only | การล้าง session ในเครื่องไม่ใช่ revoke จาก server | worker ที่เริ่มแล้วอาจส่ง request ไปแล้ว | N-main |
| BR-native-design-honest | ใช้ธีม Bitwarden โดยคงชื่อ Harbor Vault และสถานะความสามารถจริง | ห้ามเพิ่มปุ่มที่แกล้งทำสำเร็จสำหรับ route ที่ยังไม่พอร์ต | S-design-refresh, N-design |
| BR-native-totp-access | local สร้างรหัสได้; server ต้องมี profile.premium=true และ current item access | reprompt, viewPassword และ trash gate ครอบการสร้าง/Copy; entitlement เก่าที่ไม่ทราบต้อง sync; เก็บ seed ไม่ต้อง premium | S-totp-view, N-totp |
| BR-native-totp-preserve | totp=None ใน cache เก่าหมายถึงยังไม่โหลด typed seed | metadata edit คง raw ciphertext; Some("") คือการล้างโดยชัดเจน; hidden partial edit ไม่แก้ seed | N-totp, N-server |
| BR-native-folder-assignment | GPUI บันทึก folder ด้วย ID ที่มีในบัญชีปัจจุบัน หรือ null สำหรับ No folder | ชื่อซ้ำไม่ resolve ด้วยชื่อ; edit/clone คง orphan ID หากไม่เปลี่ยน; ตรวจ permission/reprompt และ stale ID ก่อน HTTP | S-folder-assignment, N-server, N-gpui |
| BR-native-folder-batch | snapshot IDs/names ของ root rows ที่ยืนยันรวมแถวที่ search ซ่อน; ไม่เลือก descendants อัตโนมัติ | preflight ทุก ID ก่อน local save เดียวหรือ remote DELETE ids ครั้งเดียว; sync ต้องยืนยัน unfile ครบ; Cancel ไม่เขียน | S-folder-selection, N-server, N-gpui |
| BR-native-folder-grid | วัด grid จริงเพื่อแสดง 1–3 คอลัมน์และเริ่มต้นสามแถว | Show all ย้าย focus ไปการ์ดแรกที่เปิด; resize เก็บ expansion; ordered child IDs เปลี่ยนต้อง reset; ไม่เปลี่ยนข้อมูล vault | S-folder-card-grid, N-gpui |
| BR-native-archive-batch | unique selected IDs ไม่เกิน 500; ตรวจทุก ID และ fresh batch reprompt โดยไม่ใช้ drawer grant | local save เดียวหรือ remote PUT ids เดียวแล้ว sync/cache ตรวจครบ; ไม่มี partial per-item replay; Unarchive ไม่ต้อง premium | S-item-batch, N-server, N-gpui |
| BR-org-transfer-identity | personal → enabled Confirmed org ที่มี current keys/collections; recheck fresh reprompt ก่อน HTTP | คง ID/existing item-key material/attachments/FIDO; typed fields พร้อม revision/encryptedFor/encryptedByKeyId; keyless parent fallback ใช้ AES-64; attachment ที่ไม่มี key ของตัวเองต้อง migrate file ก่อนและยังถูกปฏิเสธ | S-collection-assignment, N-collection-assignment |
| BR-org-collection-assignment | unique IDs ≤500, source ไม่เกินหนึ่ง org, ไม่ใช่ Archive/Trash; required current collection choices และ edit-all ตาม batch | existing org เปลี่ยน owner ไม่ได้; view-only active membership ต้องคงไว้; single replace หรือ bulk add แล้ว remove active; null cipher ล้าง cache ก่อนและหลัง Sync แม้ Sync ตอบเก่า; HTTP failure ไม่ rollback งานที่สำเร็จ | S-collection-assignment, N-collection-assignment |
| BR-attachment-fix | file/API URLs ใช้ HTTPS; ไม่ส่ง bearer ไป file host และไม่ตาม redirect; read bounded 500 MiB + authenticated overhead | current item proof/access ก่อน IO; fresh file key; upload ใหม่ก่อน delete old; cleanup เฉพาะ validated new slot; Sync ต้องยืนยัน old ID หาย/new metadata ตรง; error ไม่ auto replay หรืออ้าง rollback | S-attachment-fix, N-attachment-fix |
| BR-attachment-download | require current item/attachment access; old file ต้อง Fix ก่อน; current URL และ 404-only cached fallback | HTTPS/no redirects/no bearer to file host; HTTP 200; authenticate all bytes ก่อน create_new; target path ต้อง absolute และไม่ทับของเดิมแม้เกิด race; chooser เปลี่ยน account/item/job/Lock/close แล้วผลเก่าถูกทิ้ง | S-attachment-download, N-attachment-download |
| BR-attachment-delete | current item proof และ explicit edit + permissions.delete; ไม่ใช้ admin override; viewPassword ไม่ใช่สิทธิ์ลบ | metadata error ต่อไฟล์ยังลบได้; ยืนยัน account/item/file/generation ก่อน one-shot DELETE; Sync ยืนยัน target absent; missing/partial/wrong-ID response ล้าง full item ก่อน/หลัง stale Sync; ไม่ auto replay | S-attachment-delete, N-attachment-delete; owned backend/native verified |
| BR-attachment-upload-storage | current proof + explicit edit; personal ใช้ Premium จากทุกแหล่ง ส่วน org ใช้ maxStorageGb ขององค์กรตาม Confirmed/provider mapping | ไม่ใช้ viewPassword/delete เป็นสิทธิ์ Upload; fresh missing/null/zero storage คือไม่มีพื้นที่, legacy cached unknown ต้อง Sync; optional attachment_storage ใช้ payload 9 และไม่แก้ marker 8 ขณะอ่าน | owned source 18/backend 156/cache 12 combinations; transfer/UI pending |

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
