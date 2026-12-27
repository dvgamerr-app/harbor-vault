[← กลับ index](0-index.md)

| App-wide UX | Current behavior |
|---|---|
| Create | Add follows the selected item type; other types use the adjacent menu. Policies and stale-context checks still apply. |
| Edit | One typed title, independently scrolling fields, pinned Save/Cancel; Close/Escape asks before discarding changes. |
| Authentication | Native keyboard-capable buttons for mode/region/links, compact connected host row, tracked scrollbars for long forms. |
| Send | Bounded names/tooltips, wrapping toolbar, contextual empty/error states, Edit/Copy directly and secondary actions under More. |
| Feedback | Status/error appears in the active drawer/dialog once; browser integration remains in App preferences. |
| Generator / Settings | Compact generator actions and one heading; settings show available controls without future-feature lists. |
| Verification | 84 native cases at minimum size, 11 at normal size; 29 existing tests and strict build/Clippy gates. See VERIFICATION.md for limits. |

# ดีไซน์ Bitwarden สำหรับ native

| ระบบระยะและตัวอักษร | ค่ากลางใน `src/design.rs` |
|---|---|
| Spacing | 4 / 8 / 12 / 16 / 24 / 32 logical px; label ถึงช่อง 8px, ช่องในฟอร์ม 16px |
| Input / Search / Select | สูงอย่างน้อย 40px, padding แนวนอน 12px, แนวตั้ง 8px, radius 8px; ช่องหลายบรรทัดขยายได้ |
| Typography | Inter; caption 12px, label 13px medium, body/input 14px, section 16px, subheading 20px, heading 24px, title 28px |
| ครอบคลุม | GPUI ทุกหน้าและ dialog รวม auth/SSO/Signup, editor/date/custom fields, Generator, Send, folders, transfer และ Settings; reference ใช้ขนาดกลางเดียวกัน |
| Browser integration | แสดงสถานะเฉพาะ Settings → App preferences; ไม่แสดงซ้ำในข้อความทุกหน้า |

| Item details / บัญชี | UX ปัจจุบัน |
|---|---|
| คำสั่งหลัก | Favorite / Clone / Archive / Collections / Edit อยู่บนหัวรายละเอียดที่ไม่เลื่อน; Move to Trash, Restore และ Delete permanently อยู่ท้ายรายละเอียด; ทุกปุ่มใช้การตรวจสิทธิ์/ยืนยันเดิม |
| ค่าที่ใช้บ่อย | Username / Password รวมเป็นกลุ่ม; Copy และ Show/Hide อยู่ในแถวเดียวกับค่า; TOTP รวมรหัส เวลาคงเหลือ และ Copy; Website เปิดได้จากปุ่มในแถวผ่าน URI allowlist |
| ลดข้อมูลซ้ำ | ชนิด, Folder, องค์กร และ Collections เป็นป้ายใต้ชื่อ; ไม่ตั้ง Working ซ้ำเป็น global status |
| แนบไฟล์ | Upload file → เลือกไฟล์ → ตรวจขนาด/สิทธิ์แล้วส่งทันที; failed upload คงไฟล์ให้ Retry/Change/Cancel; ระหว่างงานมี progress/Cancel; ไม่มีสิทธิ์แสดงเหตุผลโดยไม่เปิดฟอร์มว่าง |
| Sidebar | แถว avatar/email/server เปิดรายชื่อบัญชีโดยตรง; Lock เป็นปุ่มแยกคลิกเดียวบนแถบบน; Sign out อยู่ในเมนูและต้องยืนยันก่อนลบ saved vault |
| ป้องกัน callback เก่า | Copy/Reveal/Edit/URI ตรวจ selected ID/account/generation และสิทธิ์ปัจจุบัน; picker ตรวจ context/account/generation เดิมก่อน auto-submit |


ตัวเลือก US/EU/Self-hosted ใน Login, Signup และ Password hint ใช้ปุ่ม GPUI
แบบ segmented ร่วมกัน: มี Tab focus, Enter/Space ใช้ click handler เดียวกับเมาส์
และ disabled ระหว่าง worker หรือ saved-account mode. การคืน region/address ใน
Add account และการเลือก server ต้องแจ้ง read error ของ sign-in settings ด้วย.
ตรวจ native pixels ของ auth แล้วใน app-wide audit; physical keyboard/screen reader ยังไม่รับรอง.

| Scope ผู้ใช้ | ข้อกำหนด |
|---|---|
| ไม่มี Item Share | ไม่ทำ Share via link ของรายการ user/pass ใน vault; override หน้าต้นแบบส่วนนี้ |

| Native Send | พฤติกรรมปัจจุบัน |
|---|---|
| รายการ | sidebar All/Text/File/Item, search, Name/Deletion date/Options และ hover ทั้ง row ตาม Desktop source |
| Drawer | ลอยทางขวากว้าง 520px เหนือ main panel; Details/Edit/New Text/File, date/auth/count/notes และสถานะ upload |
| ป้องกัน draft | Close เปิด Keep editing/Discard; Delete/remove auth ต้องยืนยัน; Lock ล้างฟอร์มและ callback เก่าส่งงานไม่ได้ |
| ผลตรวจ | rendered Button callbacks และ worker ผ่าน 16 จุด/10 HTTPS requests/1 file upload; typed field/select/file hooks และ clipboard จำลอง |
| ยังไม่รับรอง | physical input, OS picker/clipboard, locale sorting, full visual/a11y และทุก policy/error path |

Vault scopes ใช้ sidebar เดิมที่มี scrollbar: All vaults/My vault ตามด้วยองค์กรที่
canAccess และ collections ขององค์กรที่เลือก ใช้ Button สูง 36px, สี NAV/NAV_SELECTED,
ชื่อที่ truncate พร้อม tooltip และตัวนับ active items ของ scope นั้น ชื่อ collection
ยังรักษา default-user email/error label ตามต้นแบบ; ไม่อ้าง visual hierarchy ครบทุกกรณี
การเลือก scope ล้าง row/batch selection และใช้ handler เดียวกับ native fixture
Trash/Archive รวมทุก vault ส่วน Add ใช้ Owner ที่ค้นหาได้ และ Collections แบบ
popover มี checkbox/scroll; เปลี่ยน Owner แล้วปิด popover และคำนวณตัวเลือกใหม่
เลือกจาก org/collection scope จะ prefill ปลายทางเดิมและไม่เปลี่ยนเป็น personal โดยเงียบ
องค์กรต้องเลือกอย่างน้อยหนึ่ง collection; มีตัวเลือกเดียวเลือกให้อัตโนมัติ
policy 5 ที่มีผลซ่อน My vault และใช้ default collection ตามต้นแบบ
Owner/Collections เป็นส่วนหนึ่งของ unsaved guard และ Save ตรวจสิทธิ์/key ปัจจุบันใหม่
Native driver ตรวจจริง 27 frames พร้อม HTTPS Save/Sync และ Lock ล้าง draft แล้ว
แต่ยังไม่รับรอง pixels, physical input หรือ OS accessibility

| Standard Login with device | พฤติกรรม |
|---|---|
| Visibility / wait | แสดงปุ่มเฉพาะ known device ของ email/environment ปัจจุบัน; card 496px/token/Inter เดิม แสดง notification, fingerprint ที่ derive ในเครื่อง, Manage your devices, Resend notification และ View all log in options |
| Lifecycle | ซ่อน Resend จนพ้น 12 วินาทีตาม source แล้วกดเพื่อเปลี่ยน key/code/phrase; Back หยุด push และทิ้ง private context; กลับมาสร้าง request/fingerprint ใหม่ตาม Desktop Noop cache; request เก่าไม่ทำให้ Login form หมดเวลา; Cancel/Escape/Lock ยกเลิกและ late result ไม่เปิดข้อมูล |
| Verification | ใช้ native OTP/provider/resend/remember เดิม; ไม่ถาม master password เพื่อเปิด vault หลังอนุมัติ; ไม่มี wrapping แจ้ง online-only; physical/pixel/a11y และ shared unlock ยังไม่รับรอง; admin approval มีหลักฐานแยก; SSO device approval/Windows trust มีหลักฐานแยก |

| Login request | พฤติกรรม |
|---|---|
| Review | server Security → Review login requests; modal Login request 496px แสดง account, fingerprint, device, location และ time; Confirm access/Deny access ตาม source |
| Lifecycle | focus scope HarborLoginApproval; Escape/Close ทิ้ง review และยกเลิกก่อน PUT; busy ปิดปุ่มตอบ, Lock ปิด dialog; 9 native worker/action flows และ WM_CLOSE บน owned desktop ผ่าน; physical/full pixel/a11y ยังต้องตรวจ |
| Primary text | primary_action ให้ตัวหนังสือขาวตามหน้าที่ของปุ่ม แทน ID whitelist; action ปกติใช้ body color; ย้าย 22 จุดใน auth/vault/dialog แล้ว; ภาพ Login request ตรวจ white text/blue background ผ่าน ไม่ใช่ภาพรับรองทุกหน้า |

| SSO native | พฤติกรรม |
|---|---|
| Browser / verification / unlock | ใช้ card 496px/token/Inter เดิม; Use single sign-on จากหน้า Login, Open browser again และ Cancel; OTP/เลือกวิธี/Resend/remember; master-password field เริ่มว่างหลัง browser authentication และมี eye control |
| Focus / cancellation | scope HarborSso มี focus ตั้งแต่เริ่ม worker; Escape/Cancel ใช้ shared cancellation control; เปลี่ยนขั้นล้าง input entities ที่ไม่ต้องใช้; late result ไม่เปิด route คืน |
| TDE password alternative | trustedDeviceOption เข้าหน้า Device approval แม้มี master password; แสดง Use master password เฉพาะ authenticated hasMasterPassword=true; กดแล้วเปลี่ยนขั้น สร้างช่องรหัส/undo ใหม่และ focus รหัส; busy disabled; สำเร็จแล้ว enroll ตาม Remember this device |
| TDE device approval | Device approval required → Approve from another device เมื่อ capability อนุญาต → Log in with device/fingerprint; Remember this device default true; Resend หลัง 12 วินาที; View all options ทิ้ง request เดิมแต่คง SSO grant; retry local storage ไม่ส่ง PUT ที่สำเร็จแล้วซ้ำ |
| Admin approval | Request admin approval ตาม capability → Admin approval requested; ข้อความ You will be notified once the request is approved, Fingerprint phrase และ View all log in options; ไม่มี Resend; Back คงคำขอเดิม; trust commit guard ครอบคลุม restore/browser completion/OTP ด้วย |
| Windows device trust | จำ SDK device key ด้วย DPAPI ผูก account/server/subject/device; SSO ครั้งถัดไปตรวจ profile และ advertised wrapping ก่อนเปิด; ไม่มี wrapping หรือ proof ผิดกลับ options; close ระหว่าง trust commit ให้รอ ส่วน Lock ล้างข้อมูลและไม่รับผลเปิด vault ภายหลัง |
| Key Connector | enrolled unlock อัตโนมัติจาก SSO/OTP/resume; ระหว่าง restore แสดง progress card ที่มี Cancel/Escape context; error มี Continue unlocking; Lock แสดง Unlock ออนไลน์โดยไม่มี master-password input; Use another account ล้าง input/undo; cached account ที่ไม่มี SSO grant ยังกลับ cached master-password route |
| Key Connector บัญชีใหม่ | Verify your organization/domain to log in; ชื่อองค์กร fallback ได้, Domain/hostname/คำอธิบาย, Continue with log in และ Do not continue; worker V1/V2, native render/action/Escape/Close/Lock/restart ผ่าน 18 ครั้งด้วย root lock; เพิ่ม info icon สำหรับ tooltip; V2 error คง domain confirmation ให้ retry หลังตรวจว่า account ยังไม่มี keys และ physical/pixel/a11y ยังไม่รับรอง |
| Key Connector migration | card ชื่อองค์กร/hostname/info และ Continue with log in ก่อนเปิด vault; Do not continue เปิด modal Leave organization/Leave now/Cancel; modal Escape/Enter และ original worker/commit guard ผ่านด้วย GPUI จริง; leave ที่ server รับแล้วแต่ Sync fail ให้ Finish syncing โดยไม่ POST ซ้ำ |
| Initial password JIT/TDE | Native card: Join organization สำหรับบัญชี JIT ใหม่, Set master password สำหรับ TDE ที่พิสูจน์ key เดิมแล้ว, Unable to complete log in พร้อม trusted-device/admin warning และ Log out แบบถามยืนยันสำหรับ untrusted; password/confirm/hint/strength/breach/policy, weak/exposed modal และ Retry เมื่อโหลด policy ไม่ผ่าน; partial write ให้ Sign in again โดยไม่สร้าง keys ทับ |
| Fresh TDE JIT | Native Logged in! และ Remember this device to make future logins seamless พร้อม Remember this device/public-device hint และ Continue; สร้าง V2/recovery/device keys แทนฟอร์ม master password; Remember=false ไม่ส่ง deviceKeys แต่ยังเก็บ DPAPI device key ที่คืนมาตาม source; partial write ให้ Log out/Sign in again, loading มี Retry และ Escape/Log out ถามยืนยัน; 9 GPUI executions ผ่าน แต่ shared unlock/success toasts/full visual/a11y ยังขาด |
| Shared unlock | native control/transport และ GPUI worker เชื่อมแล้ว โดย live feature flag/settings/trust ต้องผ่านก่อน announcement และ Desktop แชร์กับ Browser เท่านั้น; toggle UI, installed-browser flow และ full-runtime recovery ยังไม่ครบ |
| Other unlock methods | JIT/set-master-password requirement ยังไม่ถือว่าเปิด vault; physical/pixel/a11y ยังไม่รับรอง |

| Native auth | Design/behavior |
|---|---|
| Required password change | card 496px, Update master password, current/new/confirm แยก eye, strength/policy/hint counter และ breach checkbox เปิด default; weak/exposed dialogs Yes/No; secondary Log out ยืนยัน; admin reason แยกข้อความ; Updated cleanup แสดง Finish signing out และ wipe input/undo |
| Signup Back/No/Cancel | Go back ไป Start ล้างลิงก์/password/hint พร้อม input undo และ focus Email; No ใน warning คง form แล้ว focus Master password; Cancel ล้าง form/context และไม่เปิด Signup คืนจาก late result |
| Signup CLI handoff | เลือก environment จาก --server ก่อน render/restore; --signup-link ส่ง typed proof เข้า worker โดยไม่ใส่ URL ลง input/history; ยืนยันผ่าน focus Master password และ expired แสดงหน้าเดิม; OS associations ยังขาด |
| Password hint | 496px card/token/Inter, Request password hint และคำอธิบายตาม source; environment, Account email, Request hint, Cancel; Enter submit/Escape cancel; wipe password/undo เมื่อเข้า/ออก |
| Signup / Finish signup | GPUI card 496px ใช้ token/Inter เดิม; Start/CheckEmail/Password/Expired/Created, worker, source strength และสาม warning dialogs; email-link entry แบบ masked ผูก environment; auto Login/2FA/Sync/cache เชื่อมแล้ว; OS link delivery และ pixel/a11y ยังขาด |
| Credentials | เอา optional Authenticator input หน้าแรกออก; กรอก code ใน challenge route เท่านั้น; legacy backend/egui ยังรับ initial TOTP |
| Recovery | secondary Use your recovery code เฉพาะ 2FA, busy disabled; เปิด system browser ไม่ใช่ embedded web UI |
| Verification card | 496px, landing-card/token/Inter เดิม; Verify your device หรือ Two-step login, Verification code, Continue logging in, Back และ inline error |
| Email | แสดง masked destination จาก server; auto-send ครั้งแรกและ Resend; แยก new-device กับ Email 2FA |
| YubiKey OTP | instruction “Press your YubiKey to authenticate”, Verification code แบบ password masked/autofocus; ไม่มี Resend; Enter/Continue ใช้ worker เดิม |
| Select another method | secondary button เปิด modal 496px, Email / Authenticator app / Yubico OTP security key ตามลำดับ; แสดงเฉพาะวิธีที่รองรับและ server แจ้ง; Escape/Close ปิด modal โดยคง login |
| Busy/required | input/submit/resend/เลือกวิธี disabled ระหว่าง worker; Continue ปิดเมื่อว่าง; Back ยังยกเลิกได้ |
| Reset | เปลี่ยนวิธีล้าง code/undo/focus ใหม่และตั้ง mask เฉพาะ YubiKey OTP; timeout/Lock ปิด modal และล้าง proof/UI; Escape หน้า challenge ยกเลิก login |
| Remember device | source checkbox “Don't ask again on this device for 30 days”, unchecked, minimum 32px target; แสดงเฉพาะ 2FA, busy disabled; non-Windows disabled พร้อมเหตุผล; retry คง choice, method/Lock reset |
| Limits | ไม่มี paste auto-submit, provider อื่น หรือ native recovery form; recovery ใช้ handoff ตาม source; physical hardware/keyboard/pixel/a11y ยังไม่รับรอง |


ตามคำสั่งผู้ใช้: เมนูซ้ายมี vertical scrollbar ที่เห็นเมื่อเนื้อหายาวเกินพื้นที่
โดยปุ่มบัญชีอยู่กับที่ หน้า Vault แบ่งเป็น 3 คอลัมน์ในหน้าต่างเดียว:

| ส่วน | พฤติกรรม |
|---|---|
| Sidebar 260px | All items/Favorites → Categories → Folders (จัดการ/เพิ่ม, No folder) → Vaults เมื่อมีองค์กร → Stored (Archive/Trash) → Tools; ตัวนับชิดขวา |
| แถบบน | ชื่อหน้าและจำนวนรายการ, Sync (บัญชี server), Lock, Add; หน้าโฟลเดอร์แสดง breadcrumb กับปุ่มจัดการแทนชื่อ |
| รายการ 380px (`LIST_WIDTH`) | ค้นหา, กรองโฟลเดอร์, เปิดโหมดเลือกหลายรายการ; แถวมีไอคอน ชื่อ ชื่อผู้ใช้ และดาว; ปุ่มลัดของแถวแสดงเมื่อชี้เมาส์ และคลิกขวาได้เหมือนเดิม |
| หน้า Lock | `src/gpui_quick_unlock.rs` `unlock_card`: ถามเฉพาะบัญชีที่ใช้อยู่ ด้วยช่อง PIN, Windows Hello หรือ master password; Windows Hello เปิดเองหนึ่งครั้งต่อการล็อกเมื่อหน้าต่าง active และเพิ่งมี input ยกเว้นเมื่อผู้ใช้สั่ง Lock เอง; ไม่มีฟอร์มเพิ่มบัญชี (อยู่ใน More options → Use another account); บัญชีอื่นในเครื่องอยู่ใต้ "or switch to" |
| โหมดเลือกหลายรายการ | แถบใต้ช่องค้นหามี checkbox เลือกทั้งหมด จำนวนที่เลือก และ Done (หรือ Escape) เพื่อออก; คลิกที่ใดก็ได้ในแถวเพื่อเลือก แถวที่เลือกเป็นพื้นฟ้าอ่อน และปุ่มลัดของแถวซ่อน; แถบล่างเป็นปุ่มไอคอนพร้อมชื่อแถวเดียว กว้างเท่ากัน แสดงเฉพาะคำสั่งที่ทำได้กับทุกรายการที่เลือก; หน้า My folders ใช้ checkbox จำนวน และ Done แบบเดียวกัน แต่วาง Delete ไว้ในแถบหัวตาราง |
| รายละเอียด | แสดงข้างรายการตลอด ไม่ใช่ overlay; ยังไม่เลือกแสดงคำแนะนำ; เนื้อหากว้างไม่เกิน 900px (`DETAILS_MAX_WIDTH`) ยกเว้น Secure note ที่เต็มพื้นที่; ฟอร์มสร้าง/แก้ใช้พื้นที่เดียวกัน |

Escape ยกเลิกการเลือกเมื่อไม่มี dialog ซ้อน; dirty draft ยังคงปิดไม่ได้ และ Lock ล้างพื้นที่นี้
นี่เป็น layout ตามผู้ใช้ที่แทนแผง overlay เดิม ไม่ใช่คำอ้าง pixel parity กับต้นฉบับ

Passport / License ใช้ section Passport details / License details และลำดับฟิลด์จาก
S-document-items. เลข Passport, national ID และเลข License ใช้ masked input แบบ
monospace พร้อม eye แยกช่อง. วันที่ 3 ชุดใช้เดือน/วัน/ปีเรียงในแถวเดียว มี label
Birth/Issue/Expiration month/day/year; เดือนใช้ชื่อเต็มและ -- Select -- ตามต้นแบบ.
วันที่ใน detail ใช้ English long date; ไม่เพิ่ม Copy ให้วันที่หรือฟิลด์ที่ต้นแบบไม่มี.
subtitle Passport เป็น first/last + issuing country; License เป็น first/last + issuing
state โดยไม่รวม middle name. ใช้ drawer/scroll/token เดิม; blur error timing, locale,
event collection, pixel และ platform a11y parity ยังไม่รับรอง.

ตารางรายการเพิ่ม secondary text สี muted ใต้ชื่อในปุ่มเดิม ไม่เพิ่ม focus stop;
GPUI truncate แยกบรรทัดและคงแถว 56px. Bank account ใช้ formatter จาก
CipherViewLikeUtils ที่รับ i18n เช่น Savings, *6789; bankName ยังเป็น model summary
สำหรับค้นหาและรายละเอียด. Card ใช้ brand/เลขท้าย, Identity ใช้ first/last,
Login ใช้ username, Secure note ไม่มีบรรทัดรอง. ต้องผ่าน can_reveal ก่อน format;
ชื่อรายการยังเป็น tooltip เดิมและไม่เพิ่ม tooltip เผย subtitle ที่ถูกซ่อน.

Bank account ใช้หัวข้อ Bank account details และลำดับ 10 ช่องจาก S-bank-account:
Bank name, Name on account, Account type, Account number, Routing number,
Branch/institution number, PIN, SWIFT code, IBAN, Bank contact phone.
Account type ใช้ select พร้อม empty choice; เลขบัญชี/PIN/SWIFT/IBAN ใช้ eye suffix
ใน editor และ mask แยกกัน; detail view แสดงชื่อ account type และ Copy เฉพาะช่องตามต้นแบบ
โดยไม่เพิ่ม Copy ให้ bank name/account type/phone. ใช้ token/drawer/scroll เดิม;
pixel parity, accessibility และ event-collection parity ยังต้องตรวจเพิ่ม.

Feature: หน้าจอ native · MVP: หน้าที่มีอยู่ · Latest: Updated

| หลักฐาน | ตำแหน่ง | ใช้อ้างอิง |
|---|---|---|
| S-design-refresh | [ประกาศ Bitwarden design update](https://bitwarden.com/blog/2026-design-update/) | โครงหน้าและภาพ Desktop ทางการ |
| S-design-tokens | E:/bitwarden-clients/libs/components/src/tw-theme.css | สี primitive และ semantic ของ refreshed light theme |
| S-design-type | E:/bitwarden-clients/libs/components/src/theme.css | Inter และลำดับตัวอักษร |
| S-design-layout | E:/bitwarden-clients/apps/desktop/src/app/layout/desktop-layout.component.html | sidebar, header, tools และ manage |
| S-design-table | E:/bitwarden-clients/apps/desktop/src/vault/app/vault-v3/vault.component.html | toolbar, search และตารางคลัง |
| S-design-auth | E:/bitwarden-clients/libs/components/src/landing-card/landing-card.component.html | card กลางจอ ขอบมนและ padding |
| N-design | ../src/design.rs | token และฟอนต์ร่วมของ GPUI/egui |

| Token | ค่า | ใช้กับ |
|---|---|---|
| Heading / Body / Muted | #0f172b / #45556c / #62748e | หัวข้อ เนื้อหา และคำอธิบาย |
| Brand / Brand soft | #175ddc / #eef6ff | ปุ่มหลัก ลิงก์ และ selection |
| Navigation / Active | #162455 / #0d43af | sidebar และหน้าที่เลือก |
| Background / Border | #f7f9fa / #d5dde8 | landing, drawer และขอบ |
| Typography | Inter 14px; heading 24px | ฝังฟอนต์ใน binary ทั้งสองตัว |
| Shape | card 12–16px; control ≥36px | ฟอร์ม ปุ่ม และตาราง |
| Sidebar | 260px สำหรับ native | ลดจากต้นแบบ 296px เพื่อให้ drawer ใช้ได้ในหน้าต่างขั้นต่ำ |

Item row hover: พื้นหลัง #f1f5f9; รายการที่เปิดอยู่ใช้ #dbeafe กับตัวอักษรสีเข้ม
Copy และ More options ลอยบนแผ่นขาวทางขวา คลิกตรงนั้นไม่เปิดรายการ; ปุ่มเรียบ hover #e8eef6

Scrollbar: #8a99ae โปร่งแสง 45% (hover 80%) ใช้ได้ทั้งบนเมนูสีเข้มและพื้นขาว

Toast: แสดงเฉพาะสำเร็จ ไม่สำเร็จ และคำเตือน; งานที่กำลังทำแสดงที่หัวหน้า Vault; คำแนะนำหรือการยกเลิกเองไม่ขึ้น toast; หน้า sign-in ใช้ toast เดียวกันทั้ง error และคำเตือน

## หน้าที่ต้องใช้ชุดเดียวกัน

Search vault: ใช้คำค้นแบบ AND ข้ามชื่อ subtitle ตามชนิด notes hostname ของ Login และ ID prefix >=8
normalize ด้วย lowercase + NFD และลบเฉพาะ U+0300–036F; GPUI parse เมื่อ input เปลี่ยน
และล้าง parsed query เมื่อ Lock/เปิด folder ใหม่ ไม่ค้น password/TOTP/custom fields
ไม่นำ path/query/userinfo หรือ regex URI มาค้น และใช้ My folders สำหรับกรอง folder
UI ภาษาอังกฤษเริ่มค้นที่ 2 UTF-16 units ยกเว้น Han/Hiragana/Katakana/Hangul ค้น 1 ตัวได้
อ่าน subtitle หลัง gate เดิม; Bank ใช้ชื่อธนาคารตาม raw getter ต่างจาก subtitle ในตาราง
ถ้าอ่าน subtitle ไม่ได้ แสดง error ในผลลัพธ์พร้อมคง Search/My folders และ selection ไว้
Login ที่ username ว่างใช้ userName จาก passkey ตัวแรกใน basic/table/advanced ผ่าน gate
username เดิมรวม whitespace ชนะ fallback; ไม่ข้ามไป passkey ตัวถัดไปหรืออ่าน private key
metadata เสียแสดง error และค้นด้วยชื่อสาธารณะต่อได้; locale อื่นเมื่อมี UI ภาษาอื่นยังไม่ครบ
protected display copy ล้างทั้ง URI หลักและ URI หลายแถวก่อนยืนยัน/หลังถอน proof
ช่องค้นหาแสดง raw text ทันที; GPUI/reference รอ 100 ms จาก input ล่าสุดแล้ว apply
เฉพาะข้อความที่เปลี่ยน; Lock/folder reset ยกเลิกงานรอและล้าง applied query
ordinary category/page navigation คงคำค้น; egui runtime ยังไม่รับรอง

Advanced search `>` เปิดใช้ใน GPUI/reference แล้ว: field, wildcard, fuzzy, boost,
ชื่อ custom + Text, attachment และ SSH/FIDO2 subtitle ผ่าน gate จาก backend จริง
ตาราง ตัวนับ My folders และ selection ใช้ ranked rows; syntax ผิดแสดง error และค้นต่อได้
backend เก็บ zeroizing index/result cache สอง ordered-ID scopes ตาม table/folder context
ล้างก่อน data/proof/request/sync/worker/Lock; ไม่ใช้จำนวน/revision อย่างเดียวเมื่อ scope เปลี่ยน
benchmark synthetic 1,000 records และ native proof 0/1/0 ผ่าน; broad performance ยังไม่รับรอง
query ที่ขยายเกิน 1,000,000 work steps คืน error; egui runtime/live server ยังไม่รับรอง

| หน้า/สถานะ | GPUI | egui | องค์ประกอบ |
|---|---|---|---|
| สร้าง local / unlock | มี | มี | card กลางจอ, masked inputs, ปุ่มสีน้ำเงิน |
| Authentication visibility | suffix eye/eye-off แยก master และ confirmation ทุก auth route | ยังไม่มี toggle ใหม่ | 32px native Button, tooltip Toggle visibility พร้อมชื่อช่อง, keyboard focus, busy disabled; เปลี่ยนบัญชี/mode/submit/Lock กลับ masked และล้างค่า; platform a11y ยังไม่รับรอง |
| Item editor visibility | shared eye/eye-off suffix ของ Password/TOTP/Card/Identity | reference controls เดิม | label focus, 32px keyboard target, independent mask, stable named tooltip; source/clone/busy guards; editor ใหม่ reset; toggle ไม่แก้ draft |
| Background Sync | ไม่เปิด Working toast หรือรีเซ็ต idle; defer ขณะ editor/dialog/folder popover/SSH approval/worker เปิด | รักษาหน้าปัจจุบันและ status เมื่อสำเร็จ | failure แสดง inline และ retry รอบถัดไป; Lock ล้าง private view และไม่รับ unlocked reply; server accountDeleted กลับ locked/signed-out route |
| Server Export vault | เปิดเมนูและ form สำหรับ server; scope My vault · Server account; disabled submit พร้อม policy/Sync reason และจำนวน excluded | ใช้ Bitwarden form/format/master/file password เดิม | CSV omitted-data notice, protected encryption notice; restricted count ก่อน/หลัง; remote Import ยังปิด; no organization/ZIP/attachments |
| Windows window | จำ monitor/ตำแหน่ง/ขนาดหลังหยุดย้าย/resize 400 ms และ accepted close; LOCALAPPDATA/Harbor Vault ร่วมทุก build | เอา forced monitor 2 ออก | รับ legacy ข้าง exe เมื่อ shared ยังไม่มี; normal bounds ขณะ minimized/maximized; relative position เมื่อ work area ย้าย; disconnected/offscreen คืน primary; first launch OS default; metadata/path error เปิด UI พร้อม persistent notice แยกจาก auth และเก็บไฟล์เดิม |
| Server US / EU / self-hosted / TOTP / cached unlock | มี พร้อม new-device OTP/Resend/Authenticator continuation | direct/TOTP/cached เดิม | environment selector, native verification card, inline error และ Cancel/timeout |
| Saved account picker / Switch accounts | native popover แสดง email/server/Locked/Unlocked, MRU และ max-five | กรอก identity เดิม | Switch/Add เก็บ session/idle เดิมโดยไม่ Lock; confirmation/dirty/Settings/password hint guards คงบัญชีเดิม และ cancel navigation ล็อก target จริง |
| เปิดบัญชีล่าสุด / next account | กลับหน้า Unlock ของ identity ที่จำไว้; Sign out ไปบัญชีที่เหลือหรือ local | reference เดิม | password ว่างเสมอ; ไม่ auto-auth ยกเว้น Windows Hello ที่เปิดไว้; settings failure เป็นข้อความแยกจาก auth failure |
| All items / favorites / item types / trash | มี | มี | navy sidebar, search, ตาราง, empty และ no results |
| Item selection / batch bar | 56px virtual rows, native checkboxes, select all, 500 cap, count/Done, Add to folder/Archive/Unarchive/Trash/Restore/Delete footer | ไม่มี batch UI ใหม่ | list focus มี Arrow/Home/End cursor และ scroll ตามผลค้นหา, Enter ใช้ drawer/reprompt เดิม, Space ใช้ live permission/500 cap; Tab/Enter/Space ของ row controls คงเดิม ส่วน full tree/platform a11y ยังขาด |
| Item batch dialog | shared verify→named confirmation สำหรับ Archive/Trash/Delete; Add to folder ใช้ searchable selector/No folder/Save; Restore/Unarchive direct หลัง optional verify | flow เดิม | 520px, danger สำหรับ Trash/Delete, focus context คืนหลังเปลี่ยน password input; Enter/Escape ผ่าน native regression |
| Archive | sidebar/count, Archived badge, named confirm/Cancel, Unarchive และ empty state | filter/read และ archived form save; ไม่มี action Archive ใหม่ | active scopes ซ่อน archived; Trash แสดง archived ที่ถูกลบ; expired account แสดง Unarchive and save |
| My folders | chip ข้าง Search, option-search, nested rows/chevrons/partial, subtree counts, No folder ก่อน | ไม่มี chip ใหม่ | parent เลือกทั้ง subtree; roving Tab เดียว, Arrow/Home/End + Left/Right/Enter/Space/*, focus ring และ scroll ตามแถว; Clear footer คืน row/search focus; ปิดเมนูล้าง option-search, Escape คืน Search; OS ARIA/a11y ยังไม่รับรอง |
| จัดการ My folders | root table/active subtree count/direct children, Search/Add/Edit/Delete, row selection/bulk bar และ searchable parent dialog | ไม่มีหน้า CRUD ใหม่; อ่าน catalog local เดิมได้ | parent ที่ขาดรวมเป็น node; locale collation ยังต่างจาก source |
| Folder drill-in | breadcrumbs, measured 1–3 columns/3 rows, icon/name/subtitle/trailing count, Show all/less/focus, Collapse และ exact own-item table | ไม่มี drill-in ใหม่ | page scroll ถึง table; resize เก็บ expansion และ child IDs เปลี่ยน reset; platform link/expanded-state a11y ยังไม่เทียบ |
| Trash permanent delete | Delete permanently + native warning/Cancel dialog | ยังไม่มี permanent-delete UI | ชื่อรายการและคำเตือน Restore ไม่ได้; Cancel/Escape/Lock ไม่ลบ; save error คง target; empty Trash แยก search no-results |
| Empty trash | ปุ่มบน Trash header + count/irreversible warning; masked password เมื่อมี protected items | ยังไม่มี | scope คือ loaded personal Trash ทั้งหมดแม้ search ซ่อน; ยกเลิกไม่ลบ; failure ไม่รายงาน success |
| รายละเอียด / reveal / copy | มี | มี | drawer ด้านขวาและช่องค่ามี label |
| Login authenticator | masked key + Show/Hide; grouped code/countdown/Copy | เก็บค่าที่มีอยู่; ยังไม่มี TOTP UI | แสดงรหัสเมื่อมีสิทธิ์; server ต้องมี premium จาก sync; ไม่แสดง seed ใน read drawer |
| Master-password reprompt | native dialog 520px ก่อนรายละเอียด/editor | form ก่อนรายละเอียด/editor | source title/description, autofocus, masked input + 32px eye suffix, OK/Cancel, scoped Enter และ Escape; inline error, busy guard, late-proof cancellation; dirty draft คง discard/keep guard; underlay ไม่มีค่าที่ถูก gate |
| เพิ่ม / แก้ไข / save error / cancel | drawer | dialog | แบบฟอร์มสีเดียวกัน; GPUI ยืนยันก่อนทิ้ง draft |
| Folder ในฟอร์มทุกชนิด | searchable Select พร้อม No folder และชื่อเต็ม | reference text input | ค่าเป็น ID; ชื่อซ้ำมี ID กำกับ; new รับ folder route, edit/clone รับ source membership; orphan มี Keep current |
| Clone personal/org item | prefilled Clone drawer พร้อม Owner/Collections | ยังไม่มี | ชื่อต้นฉบับตามด้วย - Clone; prefill source owner/collections, เปลี่ยนปลายทางได้, shared-only source ไม่เลือก default collection; Save แยก ID/key และ Cancel/Lock ไม่บันทึก; ไม่รวม attachments/passkeys |
| Card / Identity | grouped fields ใน drawer | grouped fields ใน dialog | Card 6 ช่อง, Identity 18 ช่อง, native brand/month/title choices และ reveal/copy ค่าที่มีสิทธิ์ |
| Secure note | Name, Folder และ multiline Notes | Name, Folder และ multiline Notes | ไม่แสดง Login fields ที่ว่าง; ค่าที่มีจากรุ่นเก่าใช้ Legacy label และเก็บเดิม; read view มี Copy notes |
| SSH key | readonly masked private, import, public/fingerprint และ Copy แยกช่อง | reference เดิม | new draft สร้าง OpenSSH Ed25519; ไม่มี Login controls ที่ว่าง; error ไม่ทับ key ที่ถูกต้องใน draft |
| Generator | Password/Passphrase/Username toggle, wrapping output/length, Regenerate/Copy, labeled numeric/options/checkboxes และ Username Type select/email/domain | reference generator เดิม | password classes/minimums/ambiguous; EFF phrases/random word; plus/catch-all random email; empty output ไม่ Copy; native standard/minimum/keyboard Type ตรวจแล้ว; full colorized/ARIA parity ยังขาด |
| Login form Generator | Generate username/password → modal เดิม scoped ตามช่อง; sticky Use/Cancel ใต้ scrollable options; คืน focus ช่องเป้าหมาย | ไม่มี dialog integration | nonempty Use patch เฉพาะ draft input, password masked; Cancel/Escape ไม่ patch; Save แยกจาก Use; native monitor-2 standard/minimum |
| Catch-all options | Random/Website name radios ตาม source, Domain name, missing-context helper; focus ring และ keyboard radio navigation | random catch-all อย่างเดียว | ใช้ first non-desktop URL ใน ordered draft; source hostname/Unicode/raw fallback; modal scroll options แยกจาก Use/Cancel |
| Login websites | Autofill options, numbered Website (URI) inputs, Add website/Move up/Move down/Remove; Show/Hide match detection และ 7 choices | primary URL input เดียว | native bounded 180px row scroll; target focus หลัง Add/Move/Remove; advanced Warning/Continue/Cancel, Escape คืนค่าเดิม, help link; Lock ล้าง pending; global default/app pairing UI ยังขาด |
| Settings / Integrations | source Settings dialog: Security / Account preferences / App preferences | Integrations | native deferred dialog ทับหน้าปัจจุบัน, underline tabs + focus/arrows/Home/End, bounded panel scroll + Close, Escape/Lock cleanup; clipboard/SSH/Windows Allow screenshots อยู่แท็บตรงต้นฉบับ; PIN/biometrics/theme/other preferences ยังขาด |
| Allow screenshots | App preferences checkbox และ Can you still see this window? | ไม่มี | default checked; uncheck ใช้ protection ทันทีและ OK-only modal 10 วินาที, Enter ยืนยัน/Escape คืนค่า; timeout/Lock/Settings close คืนค่า; shared ทุกบัญชีและ persist เมื่อ OK; OS affinity ไม่รับรอง capture tool ทุกชนิด |
| Minimize on Copy | Account preferences checkbox และ hint ตาม source | ไม่มี | named checkbox target 32px, immediate per-account save, error rollback; window minimize หลัง Copy และ restore ผ่าน OS; ไม่ hide-to-tray หรือ Lock |
| Session timeout | Security → Session timeout select, Custom Hours/Minutes และ action | fixed 5 minutes | local numeric presets/custom + validation, accepted-value timer, no lock while focused; remote selector disabled พร้อมข้อจำกัด policy; Never/OS/Logout controls ยังขาด |
| SSH approval | native modal | มี | ชื่อ key, fingerprint, host binding, payload digest, Approve once/Decline และหมดอายุ 60 วินาที |
| About | มี | มี | ชื่อ Harbor Vault, attribution และช่องว่างการรองรับ |
| Loading / error / locked / Sign out confirmation | มี | มี | ไม่เผย secret หลัง lock; manual Sign out ต้องยืนยัน; accountDeleted จาก server Sign out เฉพาะบัญชีนั้น |

## ขอบเขตการเทียบ

| ประเด็น | กติกา |
|---|---|
| ชื่อผลิตภัณฑ์ | ใช้ Harbor Vault; ไม่แสดงว่าเป็นแอป Bitwarden ทางการ |
| ทางเปิดปกติ | cargo run และ harbor-vault เปิด GPUI; demo/screenshot CLI เดิมเป็น reference egui และไม่ใช่ภาพ GPUI |
| ฟีเจอร์ที่ยังไม่มี | SSO, Send, shared vault และ OS provider ยังไม่พร้อม; import/export รองรับ local plaintext JSON โดยรูปแบบอื่นยังขาด |
| การตรวจ | จับภาพ native จริง; Playwright/axe ใช้กับ GPUI/egui ไม่ได้เพราะไม่มี DOM |
| การรับรอง | screenshot ของหน้าที่มีอยู่ไม่ใช่หลักฐาน pixel parity ทุก route ของต้นแบบ |
| Card / Identity read drawer | รวม Name / Address และ Expiration ตาม source; จัดกลุ่มเลขบัตรเฉพาะ display และ Copy ค่าเดิม |
## Custom-field detail cards

ต้นแบบ: `libs/vault/src/cipher-view/custom-fields/custom-fields-v2.component.*`
แสดง Text หลายบรรทัด, Hidden แบบ monospace พร้อม Show/Hide/Copy แยกฟิลด์,
Checkbox อ่านอย่างเดียว และ Linked เป็นชื่อ property; ไม่แสดงค่าที่ linked อ้างอิง
เมื่อเปลี่ยนรายการ/บัญชี/Lock ต้องล้าง reveal state ค่า Hidden ที่ไม่มีสิทธิ์ต้อง
ไม่ถูกถอดรหัส GPUI editor มี Add field/Edit field dialog, Field type/Field label,
Text/Hidden/Checkbox/Linked controls, Edit label/Delete field และ Move up/down
Hidden ที่เปิดเผยและมีสิทธิ์มี Show/Hide character count: ช่องกว้าง 28px ตัดแถวได้
เลขลำดับเริ่ม 1 ตาม Unicode code point, สีตัวเลข primary/สัญลักษณ์ danger ตามต้นฉบับ
ซ่อนค่าแล้วซ่อนตัวนับด้วย; เปิดกลับในรายการเดิมจำ toggle จนเปลี่ยนรายการ/บัญชี/Lock
ส่วน reference editor, org events และ full a11y ยังอยู่ใน backlog

## Item password history

| องค์ประกอบ | ต้นแบบและ GPUI |
|---|---|
| ทางเปิด | Password history ใน details เมื่อมีประวัติและมีสิทธิ์ดูค่า |
| Dialog | ชื่อ Password history; เนื้อหาเลื่อนแยก, monospace สีตัวเลข/สัญลักษณ์, วันที่เวลาท้องถิ่น, Copy password ต่อแถว และ Close |
| Focus | โฟกัสเข้า dialog เมื่อเปิดและคืน details เมื่อปิด; Escape มี action เฉพาะ dialog |
| สิทธิ์ | ตรวจซ้ำที่ Copy; Lock ปิด dialog และล้าง item identity; ไม่ฝังประวัติใน display/agent snapshot |
| ผลตรวจ | native driver ตรวจ render/focus/guard/Lock แล้ว; pixel parity, icon-copy parity, physical keyboard และ a11y ยังไม่รับรอง |


## Generator history

| ส่วน | Native contract | สถานะ |
|---|---|---|
| เปิดดู | เมนูและปุ่ม Generator history; ซ้อนบน Login generator โดยคง draft | Native driver ผ่าน |
| แถว | colored monospace credential, วันที่ และ Copy label ตาม algorithm/category; body scroll | render driver ผ่าน; pixel/locale/a11y ยังไม่รับรอง |
| ไม่มีรายการ | Nothing to show / Nothing generated recently; ซ่อน empty-value rows | core/native ผ่าน |
| Clear history | disabled เมื่อ raw history ว่าง; warning confirmation; Escape ยกเลิก/Enter ยืนยัน | posted Win32 messages ผ่าน; physical keyboard/Tab ยังไม่รับรอง |
| Focus / Lock | ปิด history คืน focus ให้ draft; Lock ปิดทุกชั้นและล้าง private view | native nested-dialog driver ผ่าน |
| Clipboard | ตรวจ account/epoch/row และใช้ shared owned-clipboard helper | stale-copy rejection ผ่าน; successful OS write ยังไม่ตรวจรอบนี้ |

## Export vault — CSV

| ส่วน | Native contract | สถานะ |
|---|---|---|
| File format | Select ระหว่าง Bitwarden (.json) กับ Bitwarden (.csv); default JSON ทุกครั้งที่เปิด | native method/render driver ผ่าน |
| CSV notice | Login/Note เท่านั้น, history/passkeys/ชนิดอื่นไม่ส่งออก, fields เป็น text และไม่เก็บ URI match | ข้อความมีใน production; pixel/a11y ยังไม่รับรอง |
| ความลับ | ใช้ plaintext warning, master-password eye และ no-overwrite notice เดิม | shared backend guards ผ่าน |
| เลือกไฟล์/worker | csv extension, format snapshot, disabled controls ระหว่าง busy | native continuation/worker ผ่านด้วย synthetic picker result; OS dialog interaction ยังไม่ตรวจรอบนี้ |
| Cancel / Lock | กลับหน้าหลักเดิมและปิด transfer dialog โดยไม่เปลี่ยน vault | native driver ผ่าน; physical keyboard ยังไม่รับรอง |

## Import data — CSV

| ส่วน | Native contract | สถานะ |
|---|---|---|
| File format | shared Select: JSON/CSV; default JSON; ยืนยัน format ล้างไฟล์เก่า | production/native driver ดู VERIFICATION.md |
| CSV notice | Login/Note, fields เป็น text; แนะนำ JSON และระบุ malformed/protected rejection | มีในฟอร์ม; pixel/a11y ยังไม่รับรอง |
| Choose file | ข้อความตาม format, แสดงเฉพาะ filename; stale format result ถูกปฏิเสธ | synthetic continuation ตรวจแยกจาก OS dialog interaction |
| Working / errors | disabled controls, atomic worker, error คง dialog เพื่อแก้/retry | core/native evidence ดู VERIFICATION.md |
| Lock / reopen | ปิด dialog/cancel pending picker; Unlock อ่าน imported rows | native driver ดู VERIFICATION.md |

## Password-protected JSON

| ส่วน | Native contract | สถานะ |
|---|---|---|
| File format | เพิ่ม Bitwarden (.json) — password protected ใน shared Select; default ยังเป็น JSON | native driver ผ่าน |
| Import | File password masked และ eye; wrong password คง dialog/path แต่ล้าง input เพื่อ retry | native Argon2 wrong/correct worker ผ่าน |
| Export | File password/confirmation ใช้ visibility ร่วม, master แยก, required/mismatch ก่อน picker | native method/render ผ่าน; physical keyboard/a11y ยังไม่รับรอง |
| Notice | แจ้งว่า encrypt ด้วย file password และไม่รวม attachments; ไม่แสดง plaintext-export warning เมื่อเลือก protected | 34 protected render frames; pixels/locale ยังไม่ตรวจ |
| Lifecycle | format confirmation/submit/Cancel/Lock แทน input states เพื่อล้าง undo; worker/picker เก็บเฉพาะ zeroizing snapshot | native frozen-credentials/late-picker/Lock ผ่าน |
| Source gaps | account-restricted radio, User verification dialog, file-password Generate/Copy/strength | ยังไม่พอร์ต; ไม่ใช้ placeholder ที่อ้างว่าทำงานแล้ว |

## Restricted item list visibility

| ส่วน | Native contract | หลักฐาน |
|---|---|---|
| List/search/count | กฎชนิด/องค์กรก่อน search; รวม Trash/Archive; failure views ยังคงอยู่ | source/native 252 vectors, HTTPS 19 Sync, GPUI 25 frames |
| Type filter | ซ่อนเฉพาะชนิดที่ไม่มีองค์กรอนุญาต; ไม่ใช้ global create restriction แทน view rule | original restriction map/type-filter caller |
| Sync/Lock | ตัด hidden batch/cursor; คง open dirty form; Lock ล้าง account view state | actual GPUI handlers; pixels/a11y ยังไม่รับรอง |
| Cache | marker 8; 6/7 อ่านแบบเดิมพร้อม refresh notice; unavailable rules แจ้ง error | encrypted cache roles 1/2/3; old reader/downgrade rejected |

## Organization user fields

| ส่วน | Native contract | หลักฐาน |
|---|---|---|
| Archive | confirmation และ fresh reprompt เดิม; full org ไม่ต้อง edit/viewPassword; effective premium | 4 crypto matrices; HTTP failures/unconfirmed state rejected |
| Unarchive | ไม่ต้อง premium; reprompt ตามรายการ | same handlers/guard ของ full personal/org |
| Add to folder | searchable personal folder catalog; No folder; mixed personal/org IDs | ciphertext/owner/collections ไม่เปลี่ยน; cache reopen |
| Lifecycle | Cancel ไม่เขียน; error คง selection; Lock ล้าง batch/password | actual GPUI 115 frames; pixels/a11y ยังไม่รับรอง |
| Pending | PAM-restricted rows และ legacy keyless attachment file migration | ยังไม่ถือว่าผ่าน full AC |

## Organization ownership transfer and Collections

| ส่วน | Native contract | หลักฐาน |
|---|---|---|
| Personal destination | searchable Organization Select; เปลี่ยน owner ล้าง collection choices; ไม่เลือก sole collection อัตโนมัติ | actual Select Confirm handler; source defaults |
| Existing org | fixed organization ไม่แสดง selector; single assigned prefill และ batch active prefill | source/native choice vectors |
| Required choices | collection checkbox scroll list; view-only active ที่เอาออกไม่ได้ disabled และคง selected | current key/permission checks ใหม่ก่อน HTTP |
| Confirmation | personal แสดง ownership warning และ Transfer and add; existing org ใช้ Add | fresh reprompt retry, empty selection blocked |
| Lifecycle | Cancel ไม่ส่ง mutation; Lock ล้าง dialog/password; เสียสิทธิ์ล้าง visible/cached item; partial error ไม่อ้าง rollback | 125 actual GPUI frames, 3 PUT/3 Sync; no pixels/physical-input/a11y certification |
| Limits | legacy attachments ไม่มี file key ต้อง migrate ก่อน ทั้ง wrapped item key และ parent fallback; native Fix/file transport และ PAM rows/leases ยังไม่พอร์ต | SDK/native rejection 12 contexts; upgrade source 40 legacy-parent cases; full AC ยังไม่ผ่าน |

## Attachment Fix encryption

| ส่วน | Native contract | หลักฐาน |
|---|---|---|
| Item details | ชื่อ/ขนาด attachment ภายใต้ current proof/access; old file แสดง Fix encryption | actual metadata and Fix handler; wrong/correct reprompt |
| Worker | Working ระหว่างดาวน์โหลด/อัปโหลด; สำเร็จ refresh row และแจ้ง Attachment encryption updated | native normal completion; SSO callback คงผลของ operation |
| Lock/close | Lock ซ่อนทันที; ก่อน commit ยกเลิก, หลัง commit รอแล้ว lock; close ถูกปฏิเสธระหว่าง mutation | 3 private-desktop processes/102 frames; real WM_CLOSE callback |
| Failure | แสดง error และ partial result; stale old ID ไม่ส่งคำขอเพิ่ม | TLS/cache tests; cleanup เฉพาะ new slot |
| Limits | general upload/admin/emergency/PAM UI, automatic transfer migration และ broad pixels/a11y/live ยังไม่ครบ | ไม่ถือว่าผ่าน full attachment acceptance |

Upload มี native chooser/selected-file form, Submit/Cancel และ consumed-byte progress แล้ว:
แสดง form แม้ยังไม่มีไฟล์; กดเลือกไม่ส่งเอง; Enter ยืนยันและ Escape ยกเลิกใน focus context
เก็บ selection เมื่อ retry/VerifyItem; ล้างเมื่อเปลี่ยนหน้า/บัญชี/Lock/close และทิ้ง late generation
GPUI owned 10 processes/503 frames ผ่าน; physical picker/pixels/a11y/live ยังไม่รับรอง
Server/Desktop transfer:
195 cases/170 prototype binary decrypts/588 HTTPS requests; Direct encrypted filename,
Azure renewal/cleanup/Sync และ typed AES-64 key wrapping ผ่าน owned probes.
Backend แยก personal Premium จาก org storage; legacy unknown ต้อง Sync. ห้ามแสดงว่า
Upload ใช้งานได้ครบจนกว่าจะต่อและตรวจ native flow; storage 156 cases/cache 12 modes ผ่าน.

## Attachment Download

Attachment Delete เพิ่มใน details และผ่าน owned native acceptance:
ปุ่ม Delete แยกจาก Download/Fix และต้องมี edit/delete permission; filename/key เสีย
แสดง error ต่อไฟล์พร้อม Delete เมื่อมีสิทธิ์. Confirmation เตือน permanent deletion
และผูก account/item/file/generation; source/backend ผ่าน 170/480 cases ตามลำดับ.
Native Enter/Escape/stale handler/account switch/Lock/real close ผ่าน 8 processes/
433 frames; physical/pixel/a11y/live และ admin/emergency/PAM ยังต้องตรวจต่อ.

| ส่วน | Native contract | หลักฐาน |
|---|---|---|
| Keyed file | Download ต่อไฟล์; old file ยังคง Fix encryption | actual handler/render/reprompt |
| Save picker | basename ปลอดภัย/Windows device names; new absolute destination; Cancel/error แยกจาก success | 5 name cases และ owned picker receiver; actual native dialog ยังไม่ตรวจ |
| Context | เปลี่ยน item/account/job/Lock/close แล้วทิ้งผลเก่า; backend ตรวจสิทธิ์อีกครั้ง | 4 private-desktop processes/170 frames; real WM_CLOSE |
| Saved file | authentication ก่อน create_new; bytes ตรงทุก byte; ไม่ทับไฟล์เดิมแม้เกิด race | 72 files/prototype decrypts และ blocked race |
| Limits | no overwrite/auto-rename/remembered folder; ordinary upload, admin/emergency/PAM และ broad a11y/live ยังไม่ครบ | full attachment acceptance ยังไม่ผ่าน |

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
