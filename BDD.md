# BDD อยู่ที่นี่

Ownership migration — backend checkpoint

Source 36 cases และ SDK policy 80 cases ผ่าน; Session/Desktop metadata/cache
380 cases และ 12 cache modes ผ่านโดยไม่ส่ง HTTP. Cache 8/9 เปิดโดยไม่ rewrite
และต้อง Sync ก่อนตัดสิน migration; facts ใหม่ใช้ marker 10. Native confirmation,
Native confirmation/Leave UI ต่อแล้ว ผ่าน 9 processes/248 frames, prototype
12 items และ HTTPS 17 requests; initial unlock/Sync, dirty draft/Settings defer,
stale generation, proof, retry, Lock/close ผ่าน. ยังไม่รับรอง physical/pixels/a11y/live
ส่วน acceptance event queue ต่อแล้วตาม checkpoint ล่าสุดด้านล่าง; full enforcement ยังไม่รับรอง.
Leave backend ผ่าน Session/Desktop 96 cases/88 HTTPS requests; revoke สำเร็จล้าง
org views/key metadata/runtime keys แม้ Sync failed/stale และเปิด cache ใหม่
โดยคง personal items และข้อมูล/คีย์ขององค์กรอื่น. Event source ผ่าน 19 cases.
Backend upgrade-all-files/transfer ผ่าน 172 cases ผ่าน Session และ Desktop,
prototype เปิด 84 items/24 files; HTTPS 448 requests. Fix เดิม 72 cases/20 decrypts ผ่าน.


Upload server/Desktop และ GPUI chooser/form/progress เชื่อมแล้ว:
backend 195 cases/24 crypto contexts ผ่าน, prototype ถอดรหัส 170 ไฟล์ตรงทุก byte
และใช้ AES-64 file keys ไม่ซ้ำ 170 ชุด; HTTPS 588 requests. Fix ผ่านซ้ำ 72 cases/
3 native processes; storage 156 cases/12 cache modes และ 6 root gates ผ่าน.
GPUI Upload ผ่าน 10 processes/503 frames รวม retry/late actions/account/Lock/close;
Download 504 cases/4 processes, Fix 72/3 และ Delete 480/8 ผ่านกับ source ปัจจุบัน.

```gherkin
Scenario: ตรวจพื้นที่ตามเจ้าของ vault ก่อน Upload
  Given รายการผ่าน current proof และมี explicit edit แต่ viewPassword/delete เป็น false
  When ตรวจ Upload access
  Then personal ใช้ Premium จาก personal หรือ organization entitlement
  And org item ใช้พื้นที่ขององค์กร ไม่ใช้ Premium ของผู้ใช้แทน
Scenario: เปิด cache เก่าที่ไม่มีข้อมูลพื้นที่
  Given cached organization ของ payload 8 ไม่มี attachment_storage
  When Unlock และตรวจ Upload access
  Then เปิด vault เดิมได้โดยไม่ rewrite และ Upload ต้อง Sync ข้อมูลพื้นที่ก่อน
  And ข้อมูลพื้นที่ใหม่ใช้ marker 9 ที่ predecessor ปฏิเสธโดยไม่แก้ไฟล์
```

Attachment Delete ผ่าน owned Session/Desktop/GPUI แล้ว: source 6 component cases +
24 permission cases + 140 SDK calls; backend/cache 480 cases และ HTTPS 624 requests.
Native 8 processes/433 frames/12 HTTPS requests ผ่าน Enter/Escape, error/retry,
stale item/generation, actual account switch และ Lock/real close ก่อน/หลัง commit.
Late actions ใช้ production handler; physical/pixel/a11y/live และ upload/admin/PAM ยังไม่ครบ.

```gherkin
Scenario: ลบไฟล์เดียวโดยคงไฟล์ข้างเคียงและเนื้อหารายการ
  Given รายการปัจจุบันผ่าน reprompt และมี edit กับ permissions.delete
  When ยืนยัน Delete attachment และ Sync ยืนยันว่าไฟล์นั้นหายไป
  Then แจ้ง Attachment deleted และคง cipher ID/key/เนื้อหาและไฟล์อื่น
Scenario: ยกเลิกหรือ context เปลี่ยนระหว่างกล่องยืนยัน
  Given กล่องยืนยันผูกกับ account รายการ ไฟล์ และ generation ปัจจุบัน
  When Cancel หรือผลยืนยันเก่ากลับหลังเปลี่ยนรายการ บัญชี หรือ Lock
  Then ไม่ส่ง DELETE จากผลยืนยันเก่า
Scenario: ไม่มีสิทธิ์ดูรหัสผ่านแต่มีสิทธิ์ลบไฟล์
  Given viewPassword เป็น false แต่ edit และ permissions.delete เป็น true
  When เปิดรายการที่ผ่าน reprompt
  Then แสดง metadata และ Delete โดยไม่อนุญาต Download หรือ Fix
Scenario: คำตอบลบไม่ครบหรืออ้าง cipher ผิดตัว
  Given DELETE ได้ missing หรือ partial cipher หรือ cipher ID ไม่ตรง
  When Sync ยังคืนข้อมูลรายการเก่า
  Then ล้าง full item และ cache ของรายการนั้น และแจ้งว่ายังยืนยันผลไม่ได้
```

Attachment Download เชื่อมแล้ว: source component 11 cases/SDK URL 100 calls,
backend 504 cases, saved bytes/prototype decrypt/cache reopen 72 ครั้ง, HTTPS
511 GETs และ GPUI 4 processes/170 frames. ตรวจ MAC ก่อนสร้างไฟล์, ไม่ส่ง bearer
ไป file host, ไม่ทับไฟล์เดิม และยกเลิกผล picker ที่กลับมาหลังเปลี่ยน context/Lock/close.
Native OS picker/physical/pixels/a11y/live และ broader attachment flows ยังไม่ครบ.


Fix encryption ต่อไฟล์เชื่อม Session/Desktop/GPUI แล้วสำหรับ authenticated legacy
files: 72 cases, 20 prototype decrypts/cache reopens, HTTPS 346 requests และ GPUI
3 processes/102 frames. คง old file จน upload สำเร็จ, ไม่ส่ง API bearer ไป file URL,
Sync ยืนยันผล, Lock ซ่อนข้อมูลทันที และ close รอ commit. General attachment UI,
auto-migration, modern-parent legacy files/org/PAM-specific acceptance ยังไม่ครบ.


Legacy attachment ไม่มี file key ถูกปฏิเสธก่อน transfer ทั้ง wrapped item key และ parent fallback แล้ว (12 SDK/native contexts). source upgrade ผ่าน 40 legacy-parent cases/168 intercepted requests; native per-file Fix ผ่าน HTTPS/GPUI แล้วตาม checkpoint ด้านบน ส่วน automatic migration/general management ยังไม่ครบ.


Ownership transfer/Collections เชื่อม Session/Desktop/GPUI สำหรับ full ciphers แล้ว:
96 transfers/96 prototype decrypts, 100 cache reopens, HTTPS 111 PUT/12 POST/115 Sync,
GPUI 125 frames. คง ID/key/attachments/FIDO, fresh reprompt, required choices,
Cancel/Lock และล้าง cache เมื่อเสียสิทธิ์. legacy keyless attachment migration,
PAM/lease, live-account และ full visual/a11y ยังไม่ครบ จึงยังไม่ผ่าน full AC.


Full org Archive/Unarchive และ Add to folder ใช้ shared guards แล้ว รวม readOnly/hidden และ mixed personal/org batch โดยคง fresh reprompt/premium/500 cap; ciphertext/owner/collections ไม่เปลี่ยน. ผ่าน HTTPS 43 PUT/42 Sync, cache reopen 36 ครั้ง และ GPUI 115 frames. PAM-restricted rows, legacy keyless attachment migration และ live account ยังไม่ครบ

RestrictedItemTypes ใช้กฎต่อชนิดและองค์กรกับ list/search/count, Trash/Archive และตัวกรองชนิดแล้ว; failure views ยังแสดง และฟอร์มที่เปิดอยู่คง draft ระหว่าง Sync ตามต้นแบบ. Marker 8 เก็บ view facts; cache รุ่น 6/7 ยังอ่านได้พร้อมแจ้งให้ Sync โดยไม่เขียนทับ. ผ่าน source/native 252 vectors, encrypted cache สาม roles, HTTPS 19 Sync และ GPUI 25 frames; ยังไม่รับรอง live account หรือ pixels/a11y ทุกหน้า

Clone ใช้ Manage ของ source collection, key ใหม่ และปลายทางที่เลือกชัดเจน; NoPrivateData กับ RestrictedItemTypes policy ตรวจอีกครั้งตอน Save. Cache ที่ไม่มี creation/restriction facts ต้อง Sync ก่อน create/clone.

Organization blob edit แปลงเป็น fields ตาม SDK แล้ว: คง wrapped item key, สร้าง AES key ใหม่เมื่อใช้ parent fallback และ rewrap attachment key; typed conversion ตัด unknown blob content ตามต้นแบบ ส่วน personal blob ยังรักษา unknown content. ผ่าน owned HTTPS/Sync/cache และ SDK 64 กรณี รายละเอียดใน VERIFICATION.md

AC-vault-organization-keys เปิด Org Sync และ GPUI scopes สำหรับ All vaults/My vault/องค์กร/collections แล้ว โดยคง role/collection policy และ name/default-email guards; Delete/Restore/TOTP เชื่อม server flags ส่วน สร้างและ Clone รายการพร้อม Owner/Collections ผ่าน owned HTTPS/GPUI แล้ว; full org Archive/My folder ผ่าน owned integration แล้ว; ownership transfer/Collections ผ่าน owned integration แล้ว; legacy keyless attachment migration, PAM rows และ live-server acceptance ยังไม่ครบ จึงยังไม่ผ่าน AC ทั้งข้อ

My folders เพิ่ม BDD สำหรับ roving Tab, Arrow/Home/End, Left/Right, Enter/Space/*, stable-ID/search fallback, scroll, Clear footer และ close/Lock cleanup; ตรวจ native 5 กลุ่มกับ source key handler 25 vectors แล้ว โดยยังไม่ใช่ full Angular/OS a11y parity

เพิ่ม window failure BDD: shared/legacy geometry เสีย, เกินขนาด, overflow, pending และ LOCALAPPDATA ใช้ไม่ได้ ต้องเปิด UI ได้พร้อม notice แยกจาก auth โดยเก็บ metadata เดิม; Lock ไม่ล้าง notice และ capture preference อ่านแยกจาก geometry

หลักฐานก่อนรอบนี้: ระหว่าง session วันที่ 2026-12-08 พบว่า checks/ และ target/ หายจาก workspace โดยไม่ทราบสาเหตุ; จำนวนผลผ่านเก่าด้านล่างเป็นบันทึกย้อนหลัง และไฟล์อ้างอิงบางส่วนไม่มีอยู่แล้ว; หลักฐานที่สร้างใหม่ระบุแยกใน VERIFICATION.md

Windows App preferences มี Allow screenshots พร้อม confirmation 10 วินาที, timeout/cancel/Lock คืนค่า และจำค่าที่ OK ร่วมทุกบัญชี/build; native affinity readback กับ failure/restart ผ่าน โดยยังไม่รับรอง capture pixels หรือภาพ/a11yทุกหน้า

อ่าน [BDD แบบละเอียด Given / When / Then](docs/6-acceptance-criteria.md) ครอบคลุมวงจร Desktop, SSH, passkey และ [ดีไซน์ Bitwarden สำหรับ native](docs/9-design.md)

- [สารบัญเอกสารทั้งหมด](docs/0-index.md)
- [ลำดับการทำงานตั้งแต่ต้นจนจบ](docs/1-workflow.md)
- [หลักฐานจาก source ต้นแบบ](docs/2-architecture.md)
- [ฟีเจอร์ที่มีแล้วและส่วนที่ยังขาดใน native](docs/3-functional-requirements.md)
- [ผลตรวจและข้อจำกัดการทดสอบ](VERIFICATION.md)

สถานการณ์เหล่านี้เป็นข้อกำหนดพฤติกรรมสำหรับตรวจรับ; สถานะผ่านจริงดูจากหลักฐานใน VERIFICATION.md

Sync เพิ่มกรณี cipher เสียปะปนกับรายการดี: แสดง error view โดยไม่มี secret เก่า,
คง ciphertext ใน encrypted cache, ปิด action/agent access และคืนสถานะปกติเมื่อ
Sync รอบถัดไปถอดรหัสได้; cache failure view ใช้ authenticated payload marker 5
เพื่อให้ reader เก่าปฏิเสธ ดู AC-vault-sync-failure

ตาราง vault เพิ่ม Arrow/Home/End cursor, Enter ผ่าน drawer/reprompt และ Space ผ่าน permission/500 cap เดิม พร้อมรักษา Tab/Enter/Space ของแต่ละ row control; ผล native key/scene verification ดู VERIFICATION.md โดยยังไม่อ้าง platform a11y ทุกหน้า

Manual Switch/Add account ผ่าน 14 กรณี GPUI/WASM ทั้ง legacy/V2 รวม retained keys, Locked/Unlocked, MRU หลังเปิดใหม่, จำกัด 5 บัญชี, ยกเลิก, Sync ล้มเหลว และ local vault; ภาพ/a11yทุกหน้าและ generic runtime restart ยังไม่ผ่านการรับรอง

Guard สำหรับ Delete/Archive/unsaved edit/Settings/password hint ผ่าน 10 กรณี GPUI ทั้ง legacy/V2: Switch และ Add คงบัญชีเดิมจนยกเลิกงานค้าง โดยมีหลักฐานก่อนแก้ที่ Delete/Archive เปลี่ยนบัญชีได้ผิดพลาด

Ownership acceptance event queue — verified owned checkpoint

96 backend cases/12 cache modes/80 HTTPS และ 9 native processes/278 frames/21 HTTPS
ผ่านพร้อม 6 root gates/29 existing tests; audit: bun checks/ownership-events-verify.js.

```gherkin
Feature: เก็บและส่ง event ยอมรับการโอนข้อมูล
  Scenario: ส่งสำเร็จเฉพาะรายการที่ server ยืนยัน
    Given บัญชีที่ Unlock มี useEvents และคิวเข้ารหัส 250 รายการ
    When ชุดแรก 100 รายการได้ HTTP 200 และชุดที่สองได้ 503
    Then เปิด cache ใหม่ต้องยังมี 150 รายการที่ล้มเหลวหรือยังไม่ส่ง
    And HTTP 204 และ redirect ต้องไม่ถือว่าสำเร็จ
  Scenario: เลื่อนงานเบื้องหลังเมื่อมี dialog
    Given โอนข้อมูลสำเร็จแล้วมี acceptance event และเปิด Settings
    When ถึงรอบส่ง event
    Then ยังไม่ส่งจนปิด Settings
    And ส่งล้มเหลวแล้วยังมีคิว และลองใหม่สำเร็จจึงลบคิว
    And ข้อความสถานะและเวลาใช้งานล่าสุดไม่เปลี่ยนจากงาน event
  Scenario: Lock ระหว่างงานที่ commit แล้ว
    Given โอนข้อมูลผ่าน commit boundary แล้ว
    When ผู้ใช้ Lock ก่อนงานเสร็จ
    Then โอนข้อมูลให้เสร็จและคงสถานะ Locked โดยไม่สร้าง acceptance event
```

ยังไม่รับรอง physical input/pixels/a11y/live; broader events และ endpoint override UI ยังค้าง.

Current-source regression: transfer 172 cases/84 prototype items/24 files/448 HTTPS
และ Leave 96 cases/88 HTTPS ผ่าน; ดู checks/ownership-events-result.json.


Cipher view events — verified owned checkpoint

```gherkin
Feature: บันทึกการเปิดดูรายการองค์กร
  Scenario: เปิดและเปิดซ้ำโดยไม่ log จากการ render
    Given บัญชี Unlock มีรายการองค์กรและ useEvents
    When เปิดรายการเดิมครั้งแรก
    Then เก็บ event 1107 พร้อม cipherId และ organizationId ใน encrypted queue
    And render หรือเลือกซ้ำขณะเปิดอยู่ไม่เพิ่ม event
    And ปิดแล้วเปิดใหม่เพิ่ม event หนึ่งรายการ
  Scenario: ดู metadata ของรายการที่ต้องยืนยันรหัสผ่าน
    Given รายการองค์กรมี reprompt หรือ viewPassword เป็น false
    When เปิดดู metadata
    Then เก็บ view event ได้โดยไม่อนุญาตให้อ่านข้อมูลลับเพิ่ม
    And Cancel หรือ Lock ไม่ยืนยันรหัสผ่านให้รายการ
  Scenario: ไม่บันทึก draft ใหม่เป็นรายการบน server
    Given กำลังสร้างรายการใหม่ที่ยังไม่เคยบันทึก
    When เปิด editor
    Then ไม่สร้าง view event และไม่แสดง error ว่ารายการไม่มีอยู่
```

หลักฐาน: checks/vault-view-events-result.json; ไม่รับรอง physical/pixels/a11y/live.


Reprompt Escape — guarded native diagnosis

```gherkin
Feature: ยกเลิกการยืนยันรหัสผ่านด้วย Escape
  Scenario: ยกเลิกจากช่องที่มี focus และเปิดใหม่
    Given เปิดรายการที่มี reprompt ผ่าน guarded row navigation
    And ช่อง master password มี focus และมีข้อความทดลองที่ไม่ใช่ secret
    When dispatch Escape ผ่าน GPUI
    Then dialog ปิดและช่อง password ถูกล้าง
    And เปิดรายการใหม่ยังต้องยืนยันรหัสผ่านและ Escape ยกเลิกได้อีกครั้ง
  Scenario: ปิดกั้นการเปลี่ยนรายการระหว่างยืนยัน
    Given dialog ยืนยันรหัสผ่านเปิดอยู่
    When เรียกเส้นทางเปิดรายการอื่นผ่าน navigate
    Then รายการเดิมและ focus ไม่เปลี่ยน และไม่เพิ่ม view event
```

หลักฐาน checks/reprompt-escape-result.json: 1 process/85 frames; source/exe ไม่เปลี่ยน.
failure เดิมมาจาก fixture เรียก select_item ข้าม guard; forced control ทำซ้ำได้.
ยังไม่รับรอง physical input/pixels/a11y/live หรือ full application parity.


Copy/reveal event routing — owned checkpoint

```gherkin
Feature: ส่ง event ของการคัดลอกและแสดงข้อมูลลับ
  Scenario: route event ตามชนิดรายการและ field ของต้นแบบ
    Given บัญชี Unlock มี useEvents และผ่าน sensitive-access ของรายการ
    When route หลัง Copy หรือ Show จาก controller ของ field ที่ต้นแบบมี event
    Then queue เก็บ source event type พร้อม cipherId และ organizationId ที่ตรงกัน
    And legacy Identity และ Copy card number, username, TOTP code, SSH ไม่มี event
  Scenario: ไม่ให้ metadata view ข้ามการยืนยันข้อมูลลับ
    Given รายการมี reprompt หรือไม่มี viewPassword
    When เรียก sensitive event routing
    Then ปฏิเสธและไม่เพิ่ม event แต่ metadata Viewed ใช้กติกาเดิม
  Scenario: ไม่บันทึก reveal ของ draft ใหม่หรือ clone
    Given เปิด new หรือ clone form จริง
    When เรียก editor post-reveal routing
    Then ไม่เพิ่ม reveal event ให้ source หรือ draft
  Scenario: งานสำเร็จแต่เก็บ event ไม่ผ่าน
    Given route หลัง action สำเร็จ และ owned pending file กั้นการเขียน cache
    When บันทึก event
    Then คงข้อความว่างาน action เสร็จแล้วและแจ้ง event persistence error
    And คง record ใน memory และ cache เดิมไม่ถูกแก้
    And เมื่อแก้ blocker แล้ว HTTP failure ยังเก็บคิวจน retry ได้ HTTP 200
```

หลักฐาน checks/vault-action-events-result.json: backend 392, routing native 3 processes.
ยังไม่ใช่ actual Copy/Show/Hide button acceptance; ไม่เรียก clipboard หรือ physical input.


Rendered button callback acceptance — owned memory clipboard

```gherkin
Feature: callback ปุ่ม Copy และ Show/Hide ที่ render จริง
  Scenario: กด Copy/Show/Hide ในรายการองค์กร
    Given native แสดงรายการองค์กรที่ผ่านสิทธิ์และ master proof
    When เรียก callback ที่ capture จาก Button หลัง render ใหม่
    Then Copy ให้ค่าที่ตรง field ลง memory clipboard และ event ตรง cipher/type
    And Show เพิ่ม reveal event แต่ Hide ไม่เพิ่ม event หรือเปลี่ยน clipboard
  Scenario: เคารพตัวกั้นและ lifecycle
    Given ปุ่ม disabled หรือรายการยังต้องยืนยันรหัสผ่าน
    When เรียก callback ของปุ่ม
    Then ไม่เขียน memory clipboard หรือสร้าง sensitive event
    And callback ที่เก็บไว้ก่อน Lock/เปลี่ยนบัญชีไม่ทำงานกับ session ใหม่
  Scenario: event persistence ผิดพลาดหลัง Copy จริง
    Given Copy callback ทำงานและ owned pending file กั้น cache
    When บันทึก event ไม่ผ่าน
    Then คงค่าที่ copy และข้อความสำเร็จ พร้อมแจ้ง event error
    And retry หลังแก้ blocker/HTTP failure ส่งคิวเดิมสำเร็จได้
```

หลักฐาน checks/vault-buttons-result.json: 197 callbacks/4 processes; memory clipboard
เท่านั้น ไม่รับรอง physical mouse/key input, hit testing, pixels/a11y หรือ live account.
Copy username ใน native details เพิ่มแล้วตาม checkpoint ใหม่ด้านล่าง; table/context-menu ยังอยู่ใน scope.


Login username Copy — native details acceptance

```gherkin
Feature: คัดลอก username จากรายละเอียด Login
  Scenario: คัดลอก metadata แม้ไม่อนุญาตเปิดเผยรหัสผ่าน
    Given รายการ Login ผ่าน item_access Allowed แต่ viewPassword เป็น false
    When เรียก callback ของปุ่ม Copy username ที่ render แล้ว
    Then คัดลอก username ตรงค่าและแสดงข้อความสำเร็จโดยไม่เพิ่ม client event
    And Copy password ยังคง disabled และไม่เขียน password
  Scenario: รักษาค่าและตัวกั้นของรายการ
    Given username เป็น Unicode พร้อมช่องว่างต้นท้าย
    When Copy username
    Then คงค่าทั้งหมดโดยไม่ trim หรือ normalize
    And username ว่างไม่แสดง row/button
    And รายการที่ต้องยืนยันรหัสผ่านยังไม่แสดงรายละเอียดจนผ่าน flow เดิม
  Scenario: ป้องกัน callback เก่า
    Given เก็บ callback ของ Copy username ก่อนเปลี่ยนสถานะ
    When เปลี่ยนรายการ, Lock, เปลี่ยนบัญชี หรือมี Sync worker ที่ยังไม่จบ
    Then callback ไม่เขียน memory clipboard
  Scenario: Copy metadata โดยไม่พึ่ง event storage
    Given owned pending file กั้นการเขียน event cache
    When Copy username
    Then คัดลอกสำเร็จโดยไม่เพิ่ม event หรือเปลี่ยน cache
    And Copy password ยังรายงาน event-save failure ตาม flow เดิม
```

หลักฐาน checks/login-username-result.json; ใช้ memory clipboard และ captured callbacks.
ไม่รับรอง system clipboard/physical/pixels/a11y/live; table/context-menu Copy ยังเป็นงานแยก.

Row Copy — retained source contract (native checkpoint below)

```gherkin
Feature: คัดลอกจากแถวโดยไม่เปิดรายละเอียด
  Scenario: เลือกปุ่มตรงหรือเมนูจากช่องที่มีค่าจริง
    Given รายการ active ในโหมด Copy ปกติ
    When มีช่องที่คัดลอกได้หนึ่งช่องหรือหลายช่อง
    Then หนึ่งช่องเป็นปุ่ม Copy ตรงและหลายช่องเป็นเมนู
    And SSH ใช้เมนูเสมอ ส่วน Secure note ใช้ปุ่มตรง
    And ไม่มีค่าปิดปุ่ม และ Trash/Archive ซ่อน Copy
  Scenario: ใช้ค่าปัจจุบันและสิทธิ์ของช่อง
    Given เมนูสร้างจาก metadata และค่าจริงอาจเปลี่ยนแล้ว
    When เลือก Copy
    Then อ่านค่าจากบัญชีและรายการปัจจุบันซ้ำก่อนคัดลอก
    And ค่าว่างไม่ถามรหัสผ่าน ไม่เขียน clipboard และไม่แจ้งสำเร็จ
    And username และช่อง public ตามต้นแบบไม่ถามรหัสผ่านซ้ำ
    And ช่อง protected ต้องผ่าน proof และ TOTP ต้องมีสิทธิ์พร้อมสร้าง code
  Scenario: การคัดลอกและ event เป็นคนละผลลัพธ์
    Given ช่องมี event และการบันทึก event ล้มเหลว
    When Copy สำเร็จแล้ว
    Then คงค่าที่คัดลอกและรายงาน event failure
    And การ Copy จากแถวไม่สร้าง Viewed เพียงเพื่อเปิดทางคัดลอก
```

หลักฐาน source-only: checks/row-copy-20261209/source-result.json — 243 กรณี,
8 ประเภท/28 slots/27 actions. รัน method ต้นแบบพร้อม owned service adapters;
ยังไม่พิสูจน์ native row Copy, Angular template runtime, system clipboard หรือบัญชีจริง.

Default row Copy — native callback acceptance

```gherkin
Feature: Copy จากแถวด้วยอำนาจของ field และ session ปัจจุบัน
  Scenario: ไม่เปิดรายละเอียดเมื่อ Copy
    Given native vault มีรายการทั้ง 8 ประเภทและ clipboard จำลอง
    When เรียก Popover mouse-down callback และ Button callback ที่ render จริง
    Then ค่าตรงกับ Bitwarden SDK โดยไม่เปิด drawer หรือเพิ่ม Viewed
    And username Unicode/ช่องว่างคงเดิมและค่าว่างไม่มี action
  Scenario: ทำงานต่อหลัง proof และยกเลิกอย่างถูกต้อง
    Given คำขอ Copy ช่อง protected ผูกบัญชี ID และ generation ปัจจุบัน
    When รหัสผ่านผิดหรือกด Escape
    Then ไม่เขียน clipboard และ Escape ล้างคำขอ
    When ยืนยันใหม่สำเร็จ
    Then Copy ค่าปัจจุบันและล้าง transient grant โดยไม่เปิด drawer
  Scenario: ป้องกัน callback เก่าและคงผลสำเร็จของ Copy
    Given เก็บ callback ไว้ก่อนเปลี่ยน selection, Sync worker, Lock หรือบัญชี
    Then callback ไม่เขียน clipboard หลังการเปลี่ยนสถานะ
    Given event cache เขียนไม่ได้หลัง Copy สำเร็จ
    Then คงค่าและข้อความ Copy พร้อมแจ้ง event error
    And retry หลังแก้ blocker และ HTTP failure ส่งคิวเดิมได้
```

หลักฐาน checks/row-copy-result.json: 126 Button callbacks/125 copies,
14 proof continuations/6 processes; local backend 30 กรณี.
Popover callback เรียกผ่าน owned adapter; ยังไม่รับรอง physical hit testing/system
clipboard/pixels/a11y/live. Quick-copy preference/columns/icons และ More options ยังเปิดอยู่.

Quick-copy — native checkbox acceptance

```gherkin
Feature: โหมด Copy รวมของแอป
  Scenario: คงค่าทั่วแอปและหลังเปิดใหม่
    Given ค่าเริ่มต้น combined และ Settings แสดง Show quick copy actions in vault
    When เรียก Checkbox callback เพื่อเปิด quick-copy
    Then Login แสดงสาม icons และ Card แสดงสอง icons พร้อมคอลัมน์ 224 px
    And Lock เปลี่ยนบัญชีและเปิด exe ใหม่จากคนละโฟลเดอร์ยังเป็น quick
  Scenario: คงโหมดเดิมเมื่อบันทึกไม่ได้
    Given quick เปิดอยู่และมี owned pending file กั้น appearance-settings
    When Checkbox callback พยายามปิด quick
    Then คง quick และไฟล์เดิมพร้อม error
    When เอา blocker ของชุดตรวจออกและลองใหม่
    Then เปลี่ยนเป็น combined กับคอลัมน์ 160 px ได้
  Scenario: ใช้สิทธิ์และ flow Copy เดิม
    Given username ว่างหรือ viewPassword เป็น false
    Then username icon ว่าง disabled และ password icon ที่ไม่มีสิทธิ์ไม่แสดง
    When Copy ช่อง protected แล้วรหัสผ่านผิดหรือ Escape
    Then ไม่เขียน clipboard
    And ยืนยันใหม่สำเร็จจึง Copy ค่าปัจจุบันโดยไม่เพิ่ม Viewed
```

หลักฐาน checks/quick-copy-result.json; native 8 processes, Button callbacks
169, copies 168, proofs 14; Checkbox และ Popover callbacks ผ่าน owned capture.
ยังไม่รับรอง physical/system clipboard/pixels/a11y/live. More options และ launch ยังเปิดอยู่.

Row Launch — captured native dispatch

```gherkin
Feature: เปิด URI จากแถว Login โดยไม่เปิดรายละเอียด
  Scenario: เลือก URI แรกที่ใช้ได้ตามต้นแบบ
    Given URI แรกเป็น scheme ที่ไม่อนุญาตและ URI ถัดไปเป็น regex
    When กด Launch website
    Then dispatch URI ที่ใช้ได้ถัดไปตรง string/case โดยไม่เพิ่ม Viewed หรือ Copy
    And URI แบบ Never match ยังเปิดได้ตามต้นแบบ
  Scenario: ใช้ metadata โดยไม่ต้องเปิดเผยรหัสผ่าน
    Given Login ต้องยืนยันรหัสผ่านหรือ viewPassword เป็น false
    When เรียกปุ่ม Launch ที่ render แล้ว
    Then dispatch ได้โดยไม่เปิด proof/drawer
    And Trash/Archive ยังแสดง Launch เมื่อมี URI ใช้ได้
  Scenario: ใช้ URI ใหม่และปฏิเสธ callback เก่า
    Given Sync เปลี่ยน URI ของ Login
    When callback เก่าถูกเรียกระหว่างหรือหลัง Sync
    Then ไม่ dispatch
    When กดปุ่มที่ render ใหม่
    Then dispatch URI หลัง Sync
    And callback เดิมหลัง Lock/เปลี่ยนบัญชีไม่ dispatch
  Scenario: แยก restricted-list ที่ยังไม่ได้ port
    Given partialData อยู่ใน Sync แต่ native ใช้ legacy list
    Then ไม่แสดงรายการหรือปุ่ม Launch ของรายการนั้น
    And VFO1 includingRestricted/access-request ยังเป็นงานค้าง
```

หลักฐาน checks/row-launch-result.json; 8 outbound URI captures/9 processes.
protocol projection เทียบต้นแบบ 22736 กรณี; ไม่เปิด browser/OS handler จริง.

Favorite metadata — implemented checkpoint, 2026-12-09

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



Feature: Favorite เป็น user metadata ตามต้นแบบ

```gherkin
Feature: Favorite metadata routes
  Scenario: รายการ read-only หรือซ่อน password ยัง Favorite ได้
    Given full item ที่อ่านได้และ edit เป็น false หรือ viewPassword เป็น false
    When เปลี่ยน Favorite ผ่าน backend
    Then read-only ส่ง partial request เฉพาะ favorite และ folder เดิม
    And editable ส่ง full encrypted item พร้อม revision เดิม
    And ไม่ขอ item-password proof ไม่เพิ่ม Viewed และไม่เขียน clipboard
  Scenario: รายการ protected เปลี่ยน metadata โดยไม่เปิด secrets
    Given item reprompt เป็น MasterPassword และยังไม่ได้เลือกเปิด details
    When เปลี่ยน Favorite ผ่าน backend worker
    Then favorite เปลี่ยนและข้อมูลหลังถอดรหัสครบทั้ง 8 ชนิดคงเดิม
    And ไม่เปิด reprompt dialog หรือให้ secret-access grant
    And การเปิด details ยังต้องผ่าน whole-item proof ตามเดิม
  Scenario: ตรวจ entitlement และ metadata ก่อนเขียน
    Given Trash หรือ Archive ที่ยังมี Premium
    Then Favorite ใช้ได้และไม่เปลี่ยน lifecycle
    Given Archive หมด Premium หรือ reprompt ไม่รู้จักหรือ edit ผิดรูปแบบ
    When ขอเปลี่ยน Favorite
    Then รายงาน error และไม่ส่ง mutation
  Scenario: รายงานผลเขียนกับผล Sync แยกตามจริง
    Given server ปฏิเสธ write
    Then คง favorite ใน snapshot และไม่แจ้งสำเร็จ
    Given write สำเร็จแต่ Sync ล้มเหลว
    Then แจ้งว่าอัปเดต server แล้วและต้อง Sync ก่อนลองใหม่
    And Sync ที่สำเร็จภายหลังแสดง favorite ล่าสุดจาก server
    Given Sync คืน favorite ไม่ตรงค่าที่ขอ
    Then รายงานว่ายืนยันผลไม่ได้
  Scenario: callback เก่าไม่เปลี่ยนรายการผิดตัว
    Given detail Favorite callback ที่เก็บจาก render ก่อนหน้า
    When worker เริ่ม หรือ Sync เสร็จ หรือเปลี่ยน selection หรือ Lock หรือเปลี่ยนบัญชี
    Then callback นั้นไม่ส่ง mutation
```

ขอบเขตนี้เป็น prerequisite ของ More options; row menu/Send/VFO1 ยังไม่เสร็จ.

Single-item assignment selection — implemented checkpoint, 2026-12-09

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



Feature: Assign รายการเดียวแยกจาก checkbox selection

```gherkin
Feature: Assignment selection origins
  Scenario: Assign จากรายละเอียดรายการเดียว
    Given checkbox เลือก Note และ Card ค้างไว้
    When เปิด Login และ Assign to Collections สำเร็จ
    Then request ใช้ ID ของ Login เพียงรายการเดียว
    And Note และ Card ยังถูกเลือกตามเดิม
    And ข้อมูลของรายการอื่นไม่เปลี่ยน
  Scenario: เป้าหมายถูกเลือกอยู่ด้วย
    Given checkbox เลือก Login และ Note และยังอ่าน Login ได้หลังบันทึก
    When Assign จากรายละเอียด Login สำเร็จ
    Then checkbox ทั้งสองรายการยังถูกเลือก
  Scenario: Server ไม่คืน full cipher
    Given checkbox เลือก Login และ Note
    When single-item assignment คืน cipher ที่เข้าถึงไม่ได้
    Then evict Login และล้างรายละเอียดของ Login ตาม access guard เดิม
    And prune Login จาก selection แต่ Note ยังคงถูกเลือก
  Scenario: Bulk assignment สำเร็จ
    Given checkbox เลือก Note และ Card
    When Assign to Collections จาก selection และบันทึกสำเร็จ
    Then request ใช้สอง ID ที่เลือก
    And collection เดิมยังคงอยู่เมื่อ bulk request เป็นการเพิ่ม
    And ล้าง checkbox selection หลังสำเร็จ
  Scenario: Cancel หรือ write ล้มเหลว
    Given single-item assignment dialog มี selection ของรายการอื่นค้างไว้
    When Cancel หรือ server ปฏิเสธ write
    Then ไม่ล้าง checkbox selection
    And retry ที่สำเร็จยังรักษา selection ตาม Item origin
  Scenario: ต้องยืนยันรหัสผ่าน
    Given item หรือ bulk selection ต้องยืนยัน master password
    When ยืนยันผิด
    Then ไม่ส่ง mutation และคง selection
    When ยืนยันถูกและบันทึกสำเร็จ
    Then Item origin คง selection ส่วน Selection origin ล้าง selection
```

หลักฐานเป็น prerequisite ของ More options; menu rendering/context menu/Send/VFO1 ยังไม่เสร็จ.

Row More options core — verified checkpoint, 2026-12-09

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
Copy and quick-copy regressions use an isolated memory clipboard.
No real account, registry, system clipboard or OS URL handler was used.

Still open: conditional Share via link/Send; complete billing pricing/checkout flags;
VFO1/restricted-list/access request; attachment picker regressions for this modal;
personal partial-edit parity; large-vault latency; physical right-click/pixels/a11y/live
and full application parity. Monitor-reopen executable identification is pending.


Feature: เมนูรายการ native และเป้าหมายอิสระ

```gherkin
Feature: Native row action continuations
  Scenario: เมนูจับรายการที่เปิด
    Given checkbox เลือก Note และ Card ค้างไว้
    When เปิด More options ของ Login และ Assign หรือ Archive สำเร็จ
    Then mutation ใช้ ID ของ Login และคง selection ของรายการอื่น
  Scenario Outline: Password proof จากเมนู
    Given รายการต้องยืนยัน master password และเปิด dialog ใหม่
    When เลือก <action> แล้วยืนยันรหัสผิดด้วย Enter
    Then ไม่ทำคำสั่งและแสดง error
    When ยืนยันถูกด้วย Enter
    Then ทำ <action> กับ ID เดิมโดยไม่สร้าง Viewed
    Examples:
      | action      |
      | Edit        |
      | Clone       |
      | Attachments |
  Scenario: ยกเลิก proof ใหม่
    Given dialog ยืนยันรหัสเพิ่งเปิดจากเมนูรายการ
    When กด Escape
    Then ยกเลิก continuation โดยไม่ส่ง mutation
  Scenario: Attachments มี target ของตัวเอง
    Given รายการมีสิทธิ์เปิด Attachments และผ่าน proof แล้ว
    When เปิด Attachments จาก More options
    Then dialog ใช้ ID ของรายการนั้นโดยไม่เปลี่ยน details selection
    And personal ไม่มี Premium หรือ organization ไม่มี storage แสดง upgrade prompt
  Scenario: Cipher เสีย
    Given decryption ล้มเหลวแต่ metadata อนุญาต Delete
    When เปิด More options
    Then มีเฉพาะ lifecycle ที่อนุญาตและไม่มี Edit Clone หรือ Copy secret
  Scenario: คำสั่งจากเมนูเก่า
    Given จับ callback ของรายการไว้ก่อน Sync
    When เรียก callback ระหว่าง Sync หรือหลัง Lock หรือหลังเปลี่ยนบัญชี
    Then ไม่ส่ง write จาก callback เก่า
  Scenario Outline: Copy หลังใช้เมนู
    Given เปิดและปิด More options แล้ว
    When ใช้ <control>
    Then clipboard ได้ค่าจากรายการที่เลือกเพียงหนึ่งครั้งโดยไม่สร้าง Viewed
    Examples:
      | control        |
      | Copy note      |
      | Quick username |
```

หลักฐานใช้ actual PopupMenu/Button handlers และ programmatic GPUI keyboard ใน private desktop; physical right-click และ OS clipboard ยังไม่รับรอง.


Feature: ผล file picker จาก Attachments dialog

```gherkin
Feature: Modal attachment picker lifetime
  Scenario: เลือกไฟล์จากเมนูรายการ
    Given เปิด Attachments จาก More options โดย details selection ว่าง
    When กด Choose file แล้วเลือก regular file
    Then ชื่อไฟล์แสดงและปุ่ม Upload เปิดใช้งาน
    And Cancel ล้างไฟล์โดย dialog ยังเปิดและไม่ส่ง mutation
  Scenario: Picker ถูกยกเลิกหรือเกิด error
    Given file picker กำลังรอผลใน Attachments dialog
    When picker คืน Cancel หรือ error
    Then ไม่เก็บไฟล์และแสดงสถานะ cancelled หรือ error ตามผลจริง
  Scenario: ผล picker หมดอายุ
    Given file picker กำลังรอผล
    When ปิด dialog หรือ Lock ก่อน picker ตอบ
    Then ทิ้งผลที่กลับมาทีหลังโดยไม่เก็บไฟล์
  Scenario: เปลี่ยนบัญชีระหว่างเลือกไฟล์
    Given Attachments dialog และ picker เปิดอยู่
    When สั่งเปลี่ยนบัญชี
    Then บัญชียังเป็นบัญชีเดิม
    When ปิด dialog แล้วเปลี่ยนบัญชีก่อน picker ตอบ
    Then เปลี่ยนบัญชีสำเร็จและทิ้งผล picker เก่า
```

Attachment picker จาก More options ตรวจเพิ่มแล้ว: 6 private-desktop processes,
6 menu/9 Button callbacks; เลือกไฟล์, Cancel, picker error และ late result หลังปิด dialog,
Lock หรือปิด dialog แล้วเปลี่ยนบัญชี ผ่านทั้งหมด; ขณะ dialog เปิดยังบล็อกการเปลี่ยนบัญชี.
หลักฐาน checks/row-picker-result.json; ตรวจด้วย bun checks/row-picker-verify.js.
ไม่เปลี่ยน production source; ยังไม่รับรอง physical picker หรือ upload/download transfer จาก modal.



Feature: Upload และ Download จาก Attachments modal

```gherkin
Feature: Independent modal attachment transfers
  Scenario: Progress ระหว่าง upload
    Given Attachments dialog จับ ID ของรายการที่ไม่ได้เปิด details
    When Upload ย้าย backend ไป worker
    Then dialog ยังแสดง upload form และ progress
    And Close กับ Cancel ถูก disable หลังเริ่ม commit
  Scenario: Upload และ SDK parity
    Given normal หรือ personal blob item ที่มีสิทธิ์และผ่าน proof แล้ว
    When เลือก regular file และ Upload สำเร็จ
    Then SDK ต้นแบบถอดรหัสชื่อและเนื้อไฟล์ได้ตรงทุก byte
    And ล้างไฟล์ที่เลือกและรักษาข้อมูลอื่นทุกชนิด
  Scenario: Upload ล้มเหลว
    Given Upload จาก dialog
    When slot หรือ file upload หรือ Sync ล้มเหลว
    Then แสดง error และคงไฟล์ที่เลือกเพื่อทบทวนก่อน retry
    And เมื่อ file upload ล้มเหลวร้องขอ cleanup เฉพาะ slot ใหม่
  Scenario: Lock หลัง commit
    Given server ได้รับคำขอสร้าง attachment และยังไม่ตอบ
    When Lock
    Then ซ่อน session และ dialog ทันที
    And เมื่อ worker จบยังคง locked โดยไม่เปิดข้อมูลกลับมา
  Scenario: Download ไปไฟล์ใหม่
    Given Upload จาก modal สำเร็จและ SDK รับรอง ciphertext แล้ว
    When Download และเลือกปลายทางใหม่
    Then ไฟล์ที่บันทึกตรงกับต้นฉบับทุก byte
  Scenario: Download ไม่เขียนข้อมูลที่ไม่ผ่านการตรวจ
    Given Download จาก modal
    When picker Cancel/error หรือปิด dialog/Lock ก่อน picker ตอบ
    Then ไม่สร้างไฟล์ปลายทาง
    When ciphertext ถูกแก้ไขหรือปลายทางมีไฟล์เดิมอยู่แล้ว
    Then รายงาน error และไม่สร้างหรือเขียนทับไฟล์เดิม
```

หลักฐาน checks/row-modal-transfer-result.json; actual menu/Button handlers และ file IO ใน private desktop; ไม่ใช่ physical picker หรือ live service acceptance.


Feature: Fix encryption จาก Attachments dialog

```gherkin
Feature: Modal legacy attachment repair
  Scenario: แก้ไฟล์เก่ากับ target ของ dialog
    Given เปิด Attachments จาก More options โดย details selection ว่าง
    And attachment แบบไม่มี file key และผ่าน proof ที่ต้องใช้แล้ว
    When กด Fix encryption และอัปโหลดสำเร็จ
    Then ลบไฟล์เดิมหลังอัปโหลดไฟล์ใหม่สำเร็จเท่านั้น
    And SDK ถอดรหัสไฟล์ใหม่ตรงทุก byte รวม byte ที่ไม่ใช่ UTF-8
    And คงข้อมูลอื่นของรายการทั้งแปดชนิด
  Scenario: Legacy file หรือ upload ล้มเหลว
    Given Fix encryption จาก dialog
    When legacy authentication หรือ slot creation หรือ file upload ล้มเหลว
    Then เก็บ attachment เดิมไว้และรายงาน error
    And เมื่อ upload ล้มเหลว cleanup เฉพาะ slot ใหม่
  Scenario: Lock ระหว่าง repair
    Given worker กำลังดาวน์โหลดไฟล์เก่าหรือรอ server หลัง commit
    When Lock
    Then ซ่อน session และ dialog ทันที
    And ก่อน commit ยกเลิกโดยไม่ส่ง mutation
    And หลัง commit รอผลโดยยังคง locked
  Scenario: Sync หลัง repair ล้มเหลว
    Given file upload และลบ attachment เดิมสำเร็จแล้ว
    When Sync ล้มเหลว
    Then รายงาน Sync error โดยไม่อ้างว่างานถูกย้อนคืน
```

Legacy Fix จาก Attachments modal ตรวจแล้ว: 9 private-desktop processes,
9 menu/16 Button callbacks, 77 SDK decrypt checks และ 19 HTTPS mutations.
ครอบคลุม success/proof/personal blob, slot/upload/Sync failure, corrupt legacy file,
Lock ก่อน commit และระหว่าง commit; เก็บไฟล์เดิมจน upload ไฟล์ใหม่สำเร็จ.
Audit: bun checks/row-modal-fix-verify.js; หลักฐาน checks/row-modal-fix-result.json.
Production source ไม่เปลี่ยน; source/executable ตรงกับ six gates/29 tests ที่ผ่านแล้ว.



Feature: Share via link source contract — native ยังไม่ implement

```gherkin
Feature: Source Item Send sharing contract
  Scenario: แสดง Share via link
    Given feature flag และ Premium เปิด และ Send Controls อนุญาต Item/email auth
    And item ไม่ archived/trash/SSH/restricted
    When ผู้ใช้มี org admin access หรือไม่มี collection หรือแก้ไขและอ่าน password ได้ในอย่างน้อยหนึ่ง collection
    Then ต้นแบบแสดง Share via link
  Scenario: เปิด Share จากเมนู
    Given รายการต้อง reprompt และยังไม่ผ่าน proof
    When ยืนยันไม่ผ่านหรือยกเลิก
    Then ไม่เรียก presenter
    When ยืนยันผ่าน
    Then Desktop presenter resolve full cipher แล้วเปิด sharing surface
  Scenario: ข้อมูลสำหรับ Item Send
    Given สำเนารายการสำหรับแชร์
    When สร้าง sharing view
    Then ตัด attachments passkeys passwordHistory และ item key
    And ตั้ง reprompt เป็น None และไม่แก้ต้นฉบับ
```

หลักฐาน source-only: checks/send-source-20261209/result.json; ใช้ method ต้นแบบจริงกับ Angular/RxJS boundary stubs; ไม่ใช่ native/crypto/network/live acceptance.


Feature: Native Send policy metadata และ cache

```gherkin
Feature: Account scoped Send policy metadata
  Scenario: รวม Send Controls ตามต้นแบบ
    Given Sync ให้ policy ขององค์กรที่ SDK บังคับใช้กับบัญชีนี้
    When อ่าน Send policy options
    Then allowed types มีเฉพาะชนิดที่ทุก policy ที่จำกัดชนิดอนุญาต และถ้าไม่มีชนิดร่วมให้ปิดการสร้าง Send
    And Item Share ตรวจทุก Send Controls แยกจากชนิดที่อนุญาต
    And auth/domain/deletion ใช้ policy แรกที่มีค่าตามต้นแบบ
  Scenario: policy ไม่พร้อม
    Given policy inventory หรือ type/auth/duration ผิดรูป
    When ขอ Send policy options
    Then คืน error ให้ Sync และไม่คืน permissive defaults
  Scenario: cache เก่า
    Given encrypted snapshot marker 10 ไม่มี Send facts
    When เปิด snapshot
    Then เปิด vault ได้โดยไม่ rewrite และ Send policy query ขอ Sync
    When Sync ได้ข้อมูลใหม่และบันทึก
    Then cache ใช้ marker 13 และข้อมูลบัญชีอื่นคงเดิม
  Scenario: ออกจากองค์กร
    Given มี Send policy metadata ที่จำไว้
    When ลบองค์กรออกจาก directory
    Then invalidate Send facts และต้อง Sync ก่อน query ใหม่
```

หลักฐาน checks/send-policy-result.json; ไม่ใช่ acceptance ของ Send mutation/crypto หรือหน้าจอ Send.


Feature: Native Send cryptographic core — server/UI ยังไม่ implement

```gherkin
Feature: Send content and key interoperability
  Scenario: เข้ารหัสและอ่านข้าม SDK
    Given draft Text File หรือ Item และบัญชี V1 หรือ V2 ที่ตรวจ key แล้ว
    When native สร้าง encrypted request ด้วย per-Send key
    Then SDK ถอดรหัสเนื้อหาได้ตรงกัน
    And เมื่อ SDK re-encrypt กับ key เดิม native ยังอ่านเนื้อหาได้ตรงกัน
  Scenario: Item content สำหรับ Share
    Given blob ของรายการที่ผ่านการตรวจ schema แล้ว
    When เข้ารหัสเป็น Item Send
    Then ตัด passwordHistory passkeys attachments item key และ unknown fields
    And เข้ารหัส folder/collection names แต่คง organizationName ตาม source wire format
  Scenario: Password authentication
    Given plaintext password และ Send secret 16 bytes
    When เตรียม request
    Then ส่ง PBKDF2-HMAC-SHA256 proof 100000 iterations แทน plaintext password
  Scenario: คง auth เดิมตอน Edit
    Given Send key และ auth type เดิม
    When เตรียม preserved-auth edit
    Then คง authType และไม่ส่ง password หรือ emails fields
    And ไม่เปลี่ยน Send key
  Scenario: File content
    Given binary หรือ empty file สำหรับ Send ใหม่
    When เข้ารหัส
    Then fileLength เท่ากับ ciphertext bytes จริงและ SDK receiver ถอดกลับได้
    And ciphertext เสียหรือ key ผิดถูกปฏิเสธ
    And ไม่ยอมรับ bytes ใหม่สำหรับไฟล์ที่มี server ID อยู่แล้ว
  Scenario: ข้อมูลผิดรูป
    Given wrapped key blob version UUID auth mode หรือ access count ไม่ถูกต้อง
    When native อ่านหรือเตรียม Send
    Then คืน error โดยไม่คืน plaintext ที่ยืนยันไม่ได้
```

Send crypto/model core เพิ่มแล้ว: Text/File/Item, 16-byte key, SDK derivation,
account-wrapped key, password proof, preserved-auth edits และ sealed Item metadata.
ตรวจ native ↔ SDK 78 cases, invalid 84, file decrypt 12, password proof 26,
preserve auth 78; Item codec 8 ชนิดไม่ใช่สิทธิ์แชร์ทั้ง 8 ชนิด.
Audit: bun checks/send-crypto-verify.js; หลักฐาน checks/send-crypto-result.json.
133 Rust sources และ six current gates/29 existing tests ผ่าน; dependency/cache marker ไม่เปลี่ยน.
Decoder คืน error สำหรับ record เสีย/UUID/count ผิด แทน SDK default/fallback หรือ integer casts.


หลักฐานเป็น pure crypto กับ owned V1/V2 accounts; ยังไม่รับรอง server mutation, file transport, cache ของ Sends, feature flag/Premium authority หรือหน้าจอ native Send/Share.

Feature: Native Send inventory — writes/UI ยังไม่ implement

```gherkin
Feature: Account-scoped Send Sync and cached reads
  Scenario: Full Sync replaces Send inventory
    Given an unlocked server account and a complete Sends array
    When Sync succeeds with duplicate canonical Send UUIDs
    Then the final record wins while the first position is preserved
    And unknown fields and encrypted payloads are retained unchanged
    And an explicit empty array clears the previous inventory
  Scenario: Read healthy and damaged Sends together
    Given Text File Item and damaged encrypted records in a complete inventory
    When the account reads Send rows
    Then healthy records decrypt with that account's user key
    And damaged unsupported or unidentified records appear as failure rows
    And no invalid UUID authorizes a single-record read
  Scenario: Missing Sends is incomplete metadata
    Given a previously complete encrypted inventory
    When Sync omits Sends or returns null
    Then retain the previous ciphertext with incomplete status
    And require a complete Sync before reading Sends
    And reject scalar inventory input without replacing the previous inventory
  Scenario: Restore old and new caches
    Given an owned encrypted account cache without Send inventory
    When opening the old cache
    Then do not rewrite it or infer an empty inventory
    When complete Sync is persisted through Session
    Then payload marker 14 retains encrypted inventory and permits matching offline reads
  Scenario: Account and lock boundaries
    Given an unlocked server account with Sends
    When Desktop is locked or opens a local vault
    Then reject Send rows and single-record reads
    And wrong user keys do not decrypt another account's content
    And cached metadata for a different known account UUID is rejected
  Scenario: Wire spelling and UUID aliases
    Given canonical Pascal lower or upper response field spellings
    When the server account reads Sends
    Then resolve fields using source BaseResponse precedence including present null
    And canonicalize UUID aliases for selection without changing stored ciphertext
```

Send inventory เชื่อม Sync → encrypted cache → Session/Desktop read APIs แล้ว.
เก็บ raw ciphertext/unknown fields พร้อม account UUID; ถอดรหัสเฉพาะตอนอ่าน.
Array ว่างแทนของเดิม; UUID ซ้ำใช้ค่าท้าย/ตำแหน่งแรก; normalize UUID case aliases.
ถ้า Sends หาย/null เก็บ ciphertext เดิมแต่ปิด read จนได้ complete Sync.
Record เสีย/ID ผิดยังเป็น failure row แทน SDK drop/default; ไม่ซ่อนแถวปกติ.
Cache marker 14 เป็น optional addition; marker 13 เดิมเปิดโดยไม่ rewrite และต้อง Sync.
ตรวจ owned V1/V2: healthy 80, unavailable 40, source 2, Sync 14, cache 20,
Desktop 36 และ identity/precedence 14; 135 Rust sources, gates 6/6, tests เดิม 29.
รวม actual Session persist/unlock, Desktop Lock/local guard และ Item content 8 ชนิด.
Audit: bun checks/send-inventory-verify.js; หลักฐาน checks/send-inventory-result.json.

หลักฐานนี้ไม่รับรอง server Send mutation, file transport หรือ native Send/Share UI.

Feature: Send mutation controller — File transport และ native UI ยังค้าง

```gherkin
Feature: Account-bound encrypted Send mutations
  Scenario: Create and edit without replacing the Send secret
    Given a complete server inventory and current policy/Premium metadata
    When Desktop submits a valid Text Send over HTTPS
    Then the request contains encrypted content and account-wrapped per-Send key
    And authenticated read-back is inserted in the account cache
    When editing Text File or Item content
    Then resolve the original key from the current account and retain it
    And Preserve omits password and emails while keeping the current auth type
  Scenario: Reject invalid form and policy input before commit
    Given invalid name count email domain authentication or deletion policy
    When a Send is submitted
    Then return an error without an HTTP mutation
    And Email auth requires personal or organization Premium
    And File edits cannot replace the file ID or omit its name
  Scenario: Confirm destructive actions and retain account boundaries
    Given a Send belonging to the unlocked server account
    When Delete or remove-auth has no confirmation or is cancelled
    Then do not send a mutation
    And locked and local vaults reject every Send mutation
    When a damaged Send has a valid current ID and confirmed Delete
    Then allow deletion even when policy prevents new Sends
  Scenario: Acceptance survives failed reconciliation
    Given the server accepted a create or edit
    When read-back fails returns a different UUID or has corrupt ciphertext
    Then return accepted with a notice and retain the accepted UUID when known
    And preserve previous ciphertext with incomplete inventory until Sync
    And never retry creation automatically or reuse the committed control
  Scenario: Authentication removal
    Given a password or email protected Send and policy permitting removal
    When confirmed remove-auth is accepted and read back
    Then preserve the Send key and remove recipient authentication
    And required-auth policy or a disabled Send prevents removal
  Scenario: Cache failures and ambiguous transport
    Given an accepted mutation whose account cache cannot be saved
    When returning the result
    Then show an accepted notice without repeating the remote mutation
    Given a refused or ambiguous request
    Then return an error and require Sync before further Send writes
```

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
136 Rust sources, gates 6/6, tests เดิม 29; schema marker 14/dependencies ไม่เปลี่ยน.
Audit: bun checks/send-mutation-verify.js; หลักฐาน checks/send-mutation-result.json.

Normalized email vectors are checked at the controller; the forthcoming form must
also enforce the source raw-input length cap. Successful cache persistence was
reopened for all four actions. File creation/transport, the source durable queue
for failed deletions, native forms, physical input/pixels/a11y/live acceptance and
full original parity remain open.

Feature: Durable confirmed Send deletion retry

```gherkin
Feature: Account-scoped confirmed deletion cleanup
  Scenario: Failed deletion survives restart
    Given a confirmed Send DELETE was attempted and failed
    When the account cache can be saved
    Then retain one canonical UUID in that account's encrypted retry queue
    And a separate process opens the queue without HTTP or cache rewrite
  Scenario: Successful full Sync retries the queue
    Given queued deletions and a successful full Sync
    When retrying each queued UUID
    Then success or 404 removes the corresponding row and queue entry
    And other failures remain queued with reported warnings without failing Sync
  Scenario: Preserve queue and account identity
    Given a queued UUID absent from the next empty or incomplete Sends response
    When that account completes Sync
    Then keep its previously confirmed deletion for retry
    And malformed Sync or a different account identity cannot trigger its DELETE
  Scenario: No new request was attempted
    Given no confirmation cancellation or a previously committed control
    When rejecting a deletion before starting its HTTP operation
    Then no DELETE or retry entry is created
  Scenario: Queue persistence fails
    Given an attempted DELETE fails and the account cache cannot be updated
    Then return the original failure with an explicit queue persistence error
    And do not claim the queue survived restart
    Given a retry DELETE succeeds but the resolved queue cannot be persisted
    Then report the cache failure without failing Sync
    And the retained durable entry resolves safely with 404 after restart
  Scenario: Backward compatible authenticated cache
    Given a marker 14 account snapshot without a queue
    Then open it without rewriting or adding a queue
    When a failed deletion is queued
    Then persist marker 15 and retain it even after the queue is empty
    And reject duplicate malformed noncanonical or foreign-account queue metadata
```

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
136 Rust sources, gates 6/6 และ tests เดิม 29; dependencies/vault format ไม่เปลี่ยน.
Audit: bun checks/send-delete-retry-verify.js; หลักฐาน checks/send-delete-retry-result.json.

Queue persistence follows enabled account-cache availability. Diagnostics use owned
encrypted caches and loopback HTTPS; no SDK runtime delete invocation, File Send
transport, native forms, physical input or live-account acceptance is claimed.

Feature: Native File Send backend upload — recipient และ UI ยังค้าง

```gherkin
Feature: Encrypted File Send creation and cleanup
  Scenario: Create and upload a File Send
    Given current policy and personal or organization Premium permit File Sends
    When submitting binary or empty file data within the source plaintext cap
    Then POST the actual encrypted length and account-wrapped Send key
    And Direct multipart includes encrypted filename with account bearer authentication
    And signed Azure PUT includes no bearer and may renew its URL once
    And SDK receiver decrypts transmitted ciphertext to the original file bytes
  Scenario: Validate response ownership and transport boundaries
    Given a File Send slot response from the server
    When its UUID or key cannot be verified as this new submission
    Then return an accepted notice and require Sync without uploading or deleting another Send
    And owned slots with malformed file metadata or unsafe URLs roll back
    And reject unsupported transport or redirects without following their targets
  Scenario: Source cancellation semantics
    Given a cancellable File Send operation
    When cancelled before creation then do not POST a slot
    When cancelled or locked during slot creation or upload
    Then finish the in-flight upload and roll back the owned slot
    When final upload commit already succeeded
    Then reject a late cancellation and retain the uploaded Send
  Scenario: Upload failure and durable cleanup
    Given a verified owned slot whose upload fails
    When rollback succeeds then remove that slot without touching existing Sends
    When rollback fails then retain its UUID in the account deletion queue
    And a separately reopened cache retries cleanup after successful Sync
  Scenario: Accepted upload survives failed reconciliation
    Given the upload succeeded and commit began
    When read-back returns corrupt data wrong UUID or an HTTP failure
    Then retain the known Send UUID and return an accepted notice
    And do not roll back or repeat the create
    And a final cache failure is also reported as an accepted notice
  Scenario: Preflight and cache failures
    Given a locked local non-Premium or policy-disallowed account
    Then no file creation request is sent
    And new file metadata cannot contain an existing file ID or omit its name
    And plaintext over 500 MiB is rejected before encryption and network IO
    Given slot persistence or cleanup queue persistence fails
    Then retain and report the original failure and cleanup/cache errors
```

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

Evidence uses owned loopback HTTPS and simulated TransferControl signals. Size cap
boundaries are checked without allocating a 500 MiB file. Native Send core forms
are checked below; Item Share, physical input/pixels/a11y/live and full parity remain open.

## Native Send UI

| ผลตรวจ | ขอบเขต |
|---|---|
| ผ่าน | rendered Button callbacks/worker 16 จุด, HTTPS 10 requests และ File upload 1 ครั้ง |
| วิธี | private native desktop, typed Input/Select/file hooks และ clipboard จำลอง |
| ยังไม่รับรอง | physical input, OS picker/clipboard, ทุก policy/error path, locale sorting, pixel/a11y/live และ Item Share |

```gherkin
@FR-send-link-share @AC-send-create-policy
Feature: หน้า Send native เชื่อมกับ vault ของบัญชีปัจจุบัน
  Scenario: สร้าง Text Send ที่มีรหัสป้องกัน
    Given บัญชีปลดล็อกและ policy อนุญาต Text Send
    When เปิด Send แล้วกรอกชื่อและข้อความ เลือก Password และกด Generate password
    And กด Save แล้ว Copy link จากรายละเอียด
    Then worker ส่งชื่อและข้อความที่เข้ารหัสพร้อม password proof
    And แสดงรายละเอียดที่ server ยืนยันกลับมา
    And ลิงก์ใช้ endpoint ของบัญชีและเก็บ secret ใน URL fragment

  Scenario: สร้าง File Send
    Given บัญชีมี Premium และ policy อนุญาต File Send
    When เลือกไฟล์ กรอกชื่อ และกด Save
    Then ส่ง fileLength ตาม ciphertext และ upload ไฟล์ที่เข้ารหัส
    And แสดงรายละเอียดเมื่อ server ยืนยันสำเร็จ

  Scenario: แก้ไขโดยเก็บรหัสเดิม
    Given Send เดิมมี password protection
    When กด Edit เปลี่ยนชื่อ แล้ว Save
    Then request ไม่ส่ง password ใหม่และ server เก็บ proof เดิม

  @AC-send-delete-cancel @AC-send-remove-auth
  Scenario Outline: ยืนยันก่อนเปลี่ยนการเข้าถึง
    Given เปิดรายละเอียด Send ของบัญชีปัจจุบัน
    When กด <action> แล้ว Cancel
    Then ไม่มีคำขอเปลี่ยนแปลงถูกส่ง
    When กด <action> อีกครั้งแล้ว Confirm
    Then worker ส่งคำขอและอัปเดตรายการจากผล server
    Examples:
      | action |
      | Remove authentication |
      | Delete |

  Scenario: เก็บหรือทิ้ง draft และป้องกัน callback เก่า
    Given กำลังแก้ไข Send ที่ยังไม่ Save
    When กด Close แล้ว Keep editing
    Then ฟอร์มคงค่าที่แก้ไว้
    When กด Close แล้ว Discard
    Then ปิดและล้างฟอร์ม และ callback Save ของฟอร์มเก่าส่งงานไม่ได้
    When เปิด draft ใหม่แล้ว Lock
    Then ล้างฟอร์มและ callback Save ที่เก็บไว้ส่งงานไม่ได้
```

## AC-native-no-item-sharing

Feature: vault ส่วนตัว · MVP: native · Latest: Updated

หลักฐาน: คำสั่งผู้ใช้ 2026-12-09; override ฟีเจอร์ Item Share ของต้นแบบ

```gherkin
@FR-native-no-item-sharing @AC-native-no-item-sharing
Feature: ไม่มีการแชร์รายการรหัสผ่านใน vault ให้บุคคลอื่น
  Scenario: ไม่เสนอหรือสร้างลิงก์แชร์ credential
    Given ปลดล็อก vault ที่มีรายการ Login
    When เปิดเมนูรายการ
    Then ไม่มี Share via link และไม่มี API สร้าง Item Send จากรายการ

  Scenario: ไม่ขยายการเข้าถึง Item Send เดิม
    Given server มี Item Send ที่สร้างไว้ก่อน
    When ขอ Copy link หรือ Edit หรือ Remove authentication
    Then ปฏิเสธก่อนส่งคำขอเครือข่าย
    And UI ไม่แสดงเนื้อหารายการและให้ลบ Item Send เดิมได้เท่านั้น
```

Sign-in preferences — 2026-12-09

```gherkin
Scenario: รายงาน sign-in settings เสียโดยไม่เขียนทับ
  Given sign-in preferences เสีย เกิน 4096 bytes อ่านไม่ได้ หรือมี login.pending
  When เปิดหน้า Login หรือบันทึกตัวเลือกใหม่
  Then แสดง notice และเก็บไฟล์เดิมกับ pending ไว้
  And แอปยังใช้งานได้โดยไม่คืนหรือเก็บ master password/OTP
```

สถานะ: cargo check ทุก target/feature ผ่าน; ยังไม่ได้ตรวจ runtime ของพฤติกรรมนี้

```gherkin
Scenario: เลือก environment ด้วยคีย์บอร์ด
  Given หน้า Login, Signup หรือ Password hint ว่างจาก worker
  When Tab ไปยัง US/EU/Self-hosted แล้วกด Enter หรือ Space
  Then เรียก handler เดียวกับการคลิกและคงรูปแบบ segmented
  And ปุ่ม disabled ระหว่าง worker หรือ saved-account mode

Scenario: คืน sign-in choice จาก Add account และตัวเลือก server
  Given sign-in settings อ่านไม่ได้หรือมี pending
  When Add account หรือเลือก server
  Then แสดง notice และยังให้ตั้ง environment ด้วยตนเอง
  And ไม่เขียนทับ settings เดิมหรือ pending
```

การเปลี่ยนปุ่มและ caller รอบนี้ผ่าน cargo check; ยังไม่ใช่ runtime/physical acceptance

## ความสามารถเพิ่ม 2026-12-23

```gherkin
Scenario: Lock ที่ค้างยังมีผลหลัง restart หรือ rebind
  Given บันทึก Lock ของบัญชีแล้วแต่ session ยังไม่ได้รับ
  When runtime เริ่มหรือ bind ใหม่
  Then สั่ง relock และยังไม่แชร์ unlock ของบัญชีนั้นจนกว่า Lock ถูกใช้

Scenario: Import SSH key ที่มี passphrase
  Given private key เป็น OpenSSH หรือ PKCS#8 PEM ชนิด Ed25519, RSA หรือ ECDSA
  When import โดย passphrase ขาดหรือผิด
  Then ขอ passphrase และไม่บันทึก key
  When passphrase ถูกต้อง
  Then เก็บเป็น OpenSSH private key ใน vault

Scenario: Timeout จาก event ของระบบและ organization policy
  Given บัญชีเลือก timeout on idle, on sleep หรือ on system lock บน Windows
  When ระบบแจ้ง event ที่ตรงกัน
  Then ทำ action Lock หรือ Log out ตามค่าที่มีผล
  And maximum-timeout policy จำกัดค่าที่เลือกได้

Scenario: Two-step ด้วย security key หรือ Duo
  Given server ขอ two-step
  When เลือก WebAuthn บน Windows แล้วยกเลิกหรือ authenticator ล้มเหลว
  Then ไม่เข้า vault และลองใหม่ได้
  When บัญชีต้องใช้ Duo
  Then แจ้งว่าไม่รองรับพร้อมเหตุผล

Scenario: Push เป็นเพียงตัวกระตุ้น
  Given บัญชี server ปลดล็อกและฟัง notification
  When server ส่ง notification
  Then ทำ Sync, Log out หรือแสดง login request ตามชนิด โดยไม่เชื่อเนื้อหาเป็นข้อมูล vault
  And Lock หรือ Sign out หยุด listener

Scenario: PIN unlock
  Given เปิด PIN ของบัญชี server ที่บันทึกไว้
  When ใส่ PIN ผิดครบ 5 ครั้ง
  Then ลบ PIN unlock และต้องใช้ master password
  And organization policy ที่ห้าม PIN ลบข้อมูล PIN และปิดตัวเลือก
  And local vault ใช้ PIN หรือ Windows Hello ไม่ได้

Scenario: Tray บน Windows
  Given เปิด Close to tray
  When ปิดหน้าต่าง
  Then หน้าต่างซ่อนโดย session timeout ยังทำงาน และ tray มี Show, Lock, Exit
  And เปิดแอปซ้ำแล้วแสดงหน้าต่างเดิม
  And Exit ขณะมี draft ที่ยังไม่บันทึกแสดงหน้าต่างและไม่ปิดแอป

Scenario: Email forwarder
  Given ตั้งค่า forwarding service ครบ
  When กด Generate
  Then ขอ alias ใหม่จาก service หรือแสดง error โดยไม่อ้างว่าสำเร็จ

Scenario: Import ZIP เข้าบัญชี server
  Given บัญชี server ปลดล็อก
  When ZIP มี entry ไม่ปลอดภัยหรือไม่ผูกกับรายการ
  Then ปฏิเสธก่อนเปลี่ยน vault
  And ความล้มเหลวภายหลังรายงานผลบางส่วน
```

ผลตรวจและข้อจำกัดดู [VERIFICATION.md](VERIFICATION.md#desktop-parity-follow-up--2026-12-23)
