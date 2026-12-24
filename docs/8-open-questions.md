[← กลับ index](0-index.md)

# คำถามที่ยังไม่ทราบ

## Open

### OQ-runtime-original-build

Feature: การรับรองต้นแบบ · MVP: parity · Latest: New

| หัวข้อ | รายละเอียด |
|---|---|
| สถานะ | Open |
| ขาด | ตัวต้นแบบที่รันได้และ feature flags |
| ผลต่อการรับงาน | ยังตรวจหน้า การเรียงขั้นตอน และ policy บน runtime ไม่ได้ |
| Block | BDD ทุกส่วนที่อ้างต้นแบบ |
| ตอบขั้นต่ำ | รุ่นต้นแบบและชุด flags สำหรับทดสอบ |
| Owner | ผู้ดูแลต้นแบบ |
| ต้องการภายใน | ก่อนรับรอง parity |
| เปิดเมื่อ | 2026-12-05 |

### OQ-server-nonprod-account

Feature: การรับรองต้นแบบ · MVP: parity · Latest: New

| หัวข้อ | รายละเอียด |
|---|---|
| สถานะ | Open |
| ขาด | บัญชีทดสอบ Bitwarden cloud และ SSO |
| ผลต่อการรับงาน | login/sync/CRUD ผ่าน Vaultwarden 1.38.0 local แบบใช้แล้วทิ้ง (2026-12-23); ยังไม่มีผลจาก Bitwarden cloud และ SSO จริง |
| Block | FR-auth-password-login, FR-auth-challenge-complete, FR-vault-sync-refresh |
| ตอบขั้นต่ำ | ช่องทางจัดเตรียมบัญชีทดสอบและข้อมูล disposable โดยไม่ส่ง secret ในเอกสาร |
| Owner | ผู้ดูแลบัญชี |
| ต้องการภายใน | ก่อนทดสอบ remote |
| เปิดเมื่อ | 2026-12-05 |

### OQ-platform-provider-validation

Feature: การรับรองต้นแบบ · MVP: parity · Latest: New

| หัวข้อ | รายละเอียด |
|---|---|
| สถานะ | Open |
| ขาด | package/เครื่องทดสอบ OS passkey และหลักฐาน remote SSH/Unix transport |
| ผลต่อการรับงาน | Windows OpenSSH local sign/verify ผ่านแล้ว; OS passkey มี adapter บน Windows ผ่านแพ็กเกจทดสอบ แต่ยังไม่มีแพ็กเกจที่ลงนาม |
| Block | FR-ssh-request-authorize, FR-passkey-ceremony-complete |
| ตอบขั้นต่ำ | platform และวิธีทดสอบ native provider บนเครื่องที่ให้สิทธิ์แล้ว |
| Owner | ผู้ดูแลเครื่อง |
| ต้องการภายใน | ก่อนรับรอง SSH/passkey |
| เปิดเมื่อ | 2026-12-05 |

### OQ-owner-release-inputs

Feature: การส่งมอบ · MVP: parity · Latest: New

| หัวข้อ | รายละเอียด |
|---|---|
| สถานะ | Open |
| ขาด | signing certificate, ชื่อแอป, การลงทะเบียน `bitwarden://`, website passkey provider, การทดสอบ macOS |
| ผลต่อการรับงาน | มี NSIS installer แบบไม่ลงนาม และ updater ผ่าน GitHub Releases; ยังส่งมอบ package ที่ลงนามไม่ได้ และ Duo ใช้ไม่ได้ |
| Block | DEP-platform-packaging, FR-passkey-ceremony-complete |
| ตอบขั้นต่ำ | การตัดสินใจและสิทธิ์/ใบรับรองของแต่ละข้อ |
| Owner | เจ้าของโครงการ |
| ต้องการภายใน | ก่อน release |
| เปิดเมื่อ | 2026-12-23 |

## Resolved

### OQ-source-installer-kind

Feature: แหล่งต้นแบบ · MVP: MVP1 · Latest: New

| หัวข้อ | รายละเอียด |
|---|---|
| สถานะ | Resolved |
| คำถาม | installer.nsh ใช้เป็น executable เพื่อดู flow ได้หรือไม่ |
| คำตอบ | เป็น NSIS source text จึงใช้ Desktop/shared source วิเคราะห์และยังไม่อ้าง runtime parity |
| หลักฐาน | S-entry, S-routes และ ../MECHANICS.md |
| เปิดเมื่อ | 2026-12-05 |
| ปิดเมื่อ | 2026-12-05 |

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
