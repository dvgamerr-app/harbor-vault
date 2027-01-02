[← กลับ index](0-index.md)

# BDD แบบละเอียด

## AC-native-signup-flow

Feature: สมัครบัญชี personal ด้วย native GPUI · Latest: New

```gherkin
Feature: Native personal Signup
  Scenario: กลับไปแก้อีเมลโดยไม่ใช้ลิงก์เก่า
    Given CheckEmail มีลิงก์ยืนยันที่เคยวางไว้
    When Go back ไป Start แล้วแก้อีเมลและ Continue อีกครั้ง
    Then ช่องลิงก์ต้องว่างและเป็น input entity ใหม่ที่ไม่มี undo เดิม
    And ไม่ส่ง proof เก่าจากอีเมลก่อนหน้า
    And warning No กลับ Password โดยคง password confirmation hint และ verified context
    And Cancel ล้างข้อมูลและทิ้งผล worker ที่กลับมาภายหลัง
  Scenario: รับลิงก์ยืนยันจาก native CLI
    Given --server และ --signup-link ที่ระบุ environment คู่กับ HTTPS email link
    When เริ่ม native application
    Then ตรวจ route origin deployment และ parameters ก่อนส่ง request
    And parsed proof อยู่ใน Zeroizing memory และไม่ปรากฏใน Debug/error
    And เปิด Signup บน environment ที่ระบุโดยไม่ restore saved account ทับ
    And proof ที่ยืนยันผ่านไป Password ส่วน expired ไป Expired
    And foreign link ถูกปฏิเสธก่อน network และ egui ไม่รับ native handoff
  Scenario: เริ่มสมัครตาม server ที่เลือก
    Given locked server account route และ selected environment
    When เปิด Create account และกรอก email กับ optional name
    Then โหลด registration gate ก่อนส่ง start และไม่ส่งเมื่อ disabled
    And US default marketing เป็น true ส่วน EU และ self-hosted เป็น false
    And self-hosted ไม่แสดง marketing checkbox และส่ง consent false
  Scenario: ยืนยันอีเมลแล้วตั้งรหัสผ่าน
    Given start ส่งกลับ null หรือ proof
    When ไปต่อด้วย email link ที่ตรง environment หรือ proof ที่ได้รับ
    Then null ไป CheckEmail ส่วน verified proof ไป Password
    And ลิงก์หมดอายุไป Expired และเริ่มขออีเมลใหม่ได้
    And password confirmation hint strength และ breach checks ใช้กฎ preflight
  Scenario: ยืนยันคำเตือนก่อนสร้างบัญชี
    Given valid form ที่ weak exposed หรือทั้งสองอย่าง
    When submit form
    Then แสดง source warning ที่ตรงความเสี่ยงโดยยังไม่ส่ง finish
    And No กลับ Password โดยคง verified context และทิ้ง captured form
    And Yes ส่ง assessed form ผ่าน worker
    And breach lookup error คง Password และไม่ส่ง finish
  Scenario: สร้างบัญชีแล้วลงชื่อเข้าใช้
    Given finish สำเร็จและ verified V2 account keys
    When native เริ่ม controlled Login
    Then เปิด vault ผ่าน Sync/cache หรือไป challenge ที่ต้องใช้
    And ถ้า Login ล้มเหลวแสดง Created และ Go to login โดยห้าม finish ซ้ำ
    And ปลดล็อก cache ภายหลังได้โดยไม่สร้างบัญชีใหม่
  Scenario: ยกเลิกและป้องกันผลลัพธ์เก่า
    Given Signup มี proof หรือ pending worker
    When Cancel Escape Lock หรือเปลี่ยน auth path
    Then ล้าง proof password undo และ pending flow
    And late worker result ไม่เปิด session กลับเอง
```

| หลักฐาน | ขอบเขต |
|---|---|
| checks/signup-flow-20261207/native-result.json / requests.json | public Desktop flow ผ่าน 50 fake HTTPS requests รวม direct vault/cache, Login error, 2FA, retry, expired และ warnings |
| checks/signup-flow-20261207/sdk-result.json | SDK ต้นแบบเปิด native-generated keys และปฏิเสธ wrong password/modified state |
| checks/signup-launch-20261207/cli-result.json / native-result.json / requests.json | parser 29 cases และ actual native entry/worker บน desktop แยก; 4 fake HTTPS requests; valid/expired ไปหน้าถูกต้องและ foreign ไม่ส่ง network |
| checks/signup-reset-20261207/before-back.json / after-back.json / after-warning.json / after-cancel.json | actual GPUI/controller callbacks พบลิงก์ค้างก่อนแก้; หลังแก้ Back เปลี่ยน input และล้างลิงก์, No คง form/context, Cancel ทิ้ง late result; ไม่รับรอง physical keyboard/pointer |
| ยังไม่รับรอง | live account/email, OS URL delivery, invitation/policy flow และ native pixel/keyboard/a11y |

## AC-native-signup-preflight

Feature: เตรียม Signup ตาม server และตรวจ proof/password ก่อนสร้าง keys · Latest: New

```gherkin
Feature: Native signup preflight
  Scenario: อ่านสถานะรับสมัครและค่าเริ่มต้นของ region
    Given selected server และ config ที่ผ่าน bounded HTTPS
    When โหลด registration settings
    Then อ่าน DisableUserRegistration ตาม source spelling/null precedence
    And marketing default ของ US เป็น true ส่วน EU และ self-hosted เป็น false
    And malformed gate หรือ HTTP error ต้องรายงาน ไม่กลายเป็น success
  Scenario: ตรวจ password form โดยไม่เปลี่ยนข้อความ
    Given master password confirmation และ optional hint
    When ตรวจข้อมูลก่อนสร้าง account keys
    Then master ยาวอย่างน้อย 12 UTF-16 units และ confirmation ตรงกัน
    And hint ยาวไม่เกิน 50 UTF-16 units และไม่เท่ากับ password
    And ไม่ trim หรือเปลี่ยน case ของ password
  Scenario: ผูกอีเมลยืนยันกับ environment
    Given personal finish-signup email link ที่มี email token และ fromEmail=true
    When ส่งตรวจผ่าน native backend
    Then origin และ deployment path ต้องตรงกับ server ที่เลือก
    And foreign origin duplicate parameters invitation flow และ invalid route ถูกปฏิเสธก่อนส่ง proof
    And token ไม่อยู่ใน Debug หรือ authenticated cache
  Scenario: ประเมิน strength ด้วยกติกาของ source
    Given password และ email context สำหรับ Signup
    When native ประเมินคะแนน
    Then ใช้ prefix 256 UTF-16 units และ source global/email terms ที่ไม่ซ้ำตามลำดับ
    And คืนคะแนน 0–4 ตรง source รวม Unicode repeat date และ sequence cases
    And password ว่างไม่มีคะแนน โดยไม่เปลี่ยน password ที่ใช้สร้าง key
    And API เดิมของ SDK ยังคงขอบเขต 100 characters และ matching เดิม
  Scenario: ตรวจ exposed password แบบ prefix-only
    Given ผู้ใช้เลือกตรวจ breach ตอนตั้งรหัสผ่าน
    When เรียกตัวตรวจ native
    Then ส่งเพียง SHA-1 prefix 5 ตัวพร้อม Add-Padding โดยไม่มี bearer หรือ cookie
    And malformed oversized หรือ HTTP error ต้องรายงาน ไม่ถือว่าไม่ exposed
```

หลักฐาน `checks/signup-preflight-20261207`; ยังไม่ใช่ Signup UI/end-to-end
strength ตรวจ source differential แล้วใน `checks/signup-strength-20261207`;
warning flow และ Signup state/cards/auto-login ตรวจแยกใน AC-native-signup-flow

## AC-native-v2-blob-codec

Feature: ตรวจ signed account state และเปิด sealed vault blob · Latest: New

```gherkin
Feature: Native V2 cryptographic codec
  Scenario: ใช้ blob ร่วมกับ SDK ต้นฉบับทั้ง 8 ชนิด
    Given V2 user key และ signed account state ที่ SDK ตรวจลายเซ็นได้
    When Rust เปิด blob ของ SDK และ SDK เปิด blob ที่ Rust เข้ารหัสกลับ
    Then name notes typeData custom fields และ password history คงเดิม
    And สร้าง item key ใหม่หรือใช้ key เดิมได้ พร้อม CEK ใหม่ทุกครั้ง
    And unknown authenticated fields คงอยู่เมื่อ native เปิดและ reseal
  Scenario: ปฏิเสธข้อมูลที่ยืนยันไม่ได้
    Given wrapped private key signing key signed public key หรือ signed state ถูกแก้ไข
    When เริ่ม V2 account codec
    Then ปฏิเสธโดยไม่เผยข้อมูลลับใน Debug หรือ error
    And unsigned securityVersion เปลี่ยน verified security version ไม่ได้
    Given blob ใช้ format payload version namespace หรือ key ที่ไม่รองรับ
    When เปิด blob
    Then ปฏิเสธโดยไม่ fallback เป็น legacy item ว่าง
  Scenario: ใช้ personal V2 ผ่าน native session และ cache
    Given token มี V2 key และ signed state ที่ตรวจสอบได้
    When Login และ Sync รายการส่วนตัวทั้ง 8 ชนิด
    Then เปิดแก้ไข สร้าง clone และ export ผ่าน native backend ได้
    And wire มี blob กับ encryptedFor และ verified encryptedByKeyId โดยไม่มี obsolete sensitive fields
    And ล็อกแล้วเปิด cache ใหม่ได้โดยไม่เรียก server และตรวจ signed state ซ้ำ
    And reprompt กับ hidden/read-only gates ยังมีผล
  Scenario: ปฏิเสธ state หรือ blob ที่เสียก่อน commit
    Given signed state ใน token ถูกแก้ไข
    When Login
    Then ไม่เรียก Sync ไม่เปิด vault และไม่สร้าง authenticated cache
    Given state ถูกต้องแต่ blob ใน Sync เสีย
    When Login
    Then ไม่เปิด vault และไม่สร้าง authenticated cache
  Scenario: เก็บ key ของรายการเดิม
    Given legacy field cipher หรือ blob ที่ไม่มี item key อยู่ในบัญชี V2
    When แก้ไขและบันทึกผ่าน native
    Then ส่งกลับเป็น blob ที่ SDK เปิดได้
    And attachment เดิมยังเปิดชื่อได้ภายใต้ key เดิม
```

หลักฐาน codec ข้าม SDK ดู `checks/v2-crypto-20261207/roundtrip-result.json`;
session/HTTPS/SDK ดู `checks/v2-integration-20261207/source-flow-result.json`;
organizations/PAM, key rotation (สองข้อนี้อยู่นอก scope ตั้งแต่ 2026-12-23), V2-specific 2FA, Signup OS link delivery และ live/native visual audit ยังไม่ครบ

## AC-native-overlay-navigation

Feature: เมนูซ้ายมี scrollbar และรายละเอียดขวาลอยทับ main · Latest: New

```gherkin
Feature: Native vault panels
  Scenario: เมนูซ้ายเลื่อนถึงรายการที่ต่ำกว่าหน้าต่าง
    Given เมนูซ้ายยาวเกินพื้นที่ navigation
    Then มี vertical scrollbar ที่ใช้งานได้
    When เลื่อนด้วยล้อเมาส์ ลาก thumb หรือกด track
    Then เข้าถึง Generator Settings และ About ได้
    And ชื่อแอปและปุ่มบัญชีหรือ Lock ไม่เลื่อนหาย

  Scenario: เปิดรายละเอียดเป็นแผงลอยด้านขวา
    Given ยังไม่ได้เลือกรายการและไม่ได้เปิดฟอร์ม
    Then แผงด้านขวาถูกซ่อน
    When เลือกหรือสร้างหรือแก้ไขรายการ
    Then แผงเปิดจากด้านขวาและซ้อนเหนือ main panel
    And ความกว้างตารางและตำแหน่งคอลัมน์ไม่เปลี่ยน
    And คลิกในแผงไม่ทะลุไปกดรายการที่อยู่ข้างหลัง
    And ปุ่ม Close อยู่ด้านบนเสมอ ส่วนเนื้อหามี scrollbar แยก

  Scenario: ปิดแผงและใช้ dialog ภายใน
    When กด Close หรือ Escape โดยไม่มี dialog ซ้อน
    Then ปิดแผงเมื่อไม่มี draft ที่ยังไม่บันทึก และคืน focus ไป Search
    But ถ้า draft เปลี่ยนแล้วให้เก็บ draft และแจ้งให้ Save หรือ Cancel
    When เปิด dialog เพิ่ม custom field หรือยืนยัน master password
    Then dialog อยู่เหนือแผง และ Escape ของ dialog ไม่ปิดแผงข้างใต้
    When Lock หรือเปลี่ยนบัญชี
    Then ซ่อนแผงและล้างข้อมูลที่เปิดเผย
```

## AC-custom-fields-edit

Feature: แก้ custom fields · native GPUI / local และ personal server draft · Latest: New

```gherkin
Feature: Custom field editor
  Scenario: คำอธิบายชนิดฟิลด์ตรงกับ Bitwarden
    Given เปิด Add field ในหน้าต่างปกติหรือขนาดขั้นต่ำ
    When เปลี่ยนระหว่าง Text Hidden Checkbox และ Linked
    Then แสดงคำอธิบายของชนิดที่เลือก และแสดงคำแนะนำ HTML label เฉพาะ Linked
    And กลับไปเลือก Text แล้วคำแนะนำ HTML label หาย โดยไม่มีข้อมูลถูกบันทึก
    And Edit label ของ Linked ไม่แสดงคำอธิบายชนิดหรือ HTML label ตามต้นฉบับ
  Scenario: เปิดฟิลด์นำเข้าที่มีหลายบรรทัด
    Given Text หรือ Hidden เดิมมี CR หรือ LF
    When เปิดฟอร์มแก้ไข
    Then แสดงค่าบรรทัดเดียวตาม input ของต้นฉบับโดยแอปไม่ปิดตัว
    And เก็บ raw เดิมไว้เมื่อยังไม่แก้ช่องนั้น
    When แก้ค่าแล้วลบกลับจนตรงกับค่าที่แสดงครั้งแรก
    Then draft ยังถือว่าแก้แล้ว และใช้ค่าบรรทัดเดียวเมื่อ Save

  Scenario Outline: เพิ่มและบันทึกฟิลด์
    Given เปิดฟอร์มรายการชนิดที่รองรับ
    When เปิด Add field เลือก <type> และระบุ Field label
    Then เพิ่มฟิลด์ใน draft และ focus ควบคุมค่าใหม่
    When แก้ค่าและ Save item แล้ว Lock และเปิดใหม่
    Then เก็บชื่อ ชนิด ค่า และลำดับเดิมครบ
    Examples:
      | type     |
      | Text     |
      | Hidden   |
      | Checkbox |
      | Linked   |

  Scenario: แก้ชื่อ ลบ และเรียงฟิลด์
    When เปิด Edit label
    Then แก้ชื่อหรือลบฟิลด์ได้โดยไม่เปลี่ยนชนิดของฟิลด์เดิม
    And ชื่อว่างใช้ไม่ได้ แต่ whitespace คงพฤติกรรม required ของต้นฉบับ
    When เลื่อน Move up หรือ Move down
    Then เก็บค่าและชื่อของแต่ละฟิลด์ร่วมกันตามลำดับใหม่
    When Cancel draft
    Then ไฟล์ vault ไม่เปลี่ยนและไม่ส่ง server request

  Scenario: จำกัดสิทธิ์และรักษาข้อมูลที่ไม่รองรับ
    Given viewPassword=false
    Then Hidden เดิมแก้ชื่อ ค่า ลบ หรือย้ายด้วยตัวเองไม่ได้ และเพิ่ม Hidden ใหม่ไม่ได้
    And แก้ Text หรือ Checkbox ที่มีสิทธิ์ได้โดยเก็บ ciphertext ของ Hidden เดิม
    Given มีฟิลด์ที่ native ยังไม่รองรับ
    Then ต้องรักษาแถวและ properties ต้นทางไว้ครบ
    When source index ซ้ำหรือหาย หรือ revision เปลี่ยน
    Then ปฏิเสธการบันทึกโดยไม่เขียนทับข้อมูล

  Scenario: local vault format ป้องกันการทำฟิลด์หาย
    Given ไฟล์ v1 หรือ v2 ที่ไม่มี custom fields
    Then รุ่นใหม่ยังอ่านได้
    When บันทึก custom fields
    Then ใช้ envelope v3 ที่ authenticate version ผ่าน AAD
    And รุ่นเก่าที่ไม่รองรับ v3 ต้องปฏิเสธการเปิดแทนการทิ้งฟิลด์ตอน Save
```

## AC-custom-fields-view

Feature: อ่าน custom fields จาก personal server vault · MVP: native GPUI · Latest: New

ขอบเขตหัวข้อนี้: อ่านจาก encrypted raw record; ส่วนเพิ่ม/แก้/ลบ/reorder และ local v3
ดู AC-custom-fields-edit; reference editor และ organization event logs ยังค้าง

```gherkin
Feature: ดู custom fields เดิม
  Scenario: ดูลำดับตัวอักษรของ Hidden field
    Given เปิดเผย Hidden ที่มีสิทธิ์ดูค่า
    When กด Show character count
    Then แสดงหนึ่งช่องต่อ Unicode code point พร้อมเลขลำดับเริ่ม 1 และสีตามต้นฉบับ
    And ช่องตัดแถวได้ในหน้าต่างขั้นต่ำ
    When ซ่อนค่า
    Then ซ่อนช่องตัวนับและปุ่มนับ และเปิดกลับในรายการเดิมจำ toggle
    When เปลี่ยนรายการ บัญชี หรือ Lock
    Then ล้างสถานะเปิดเผยและตัวนับ
    And รายการที่ viewPassword เป็น false ไม่มีปุ่มนับหรือค่า Hidden ให้เปิดเผย
  Scenario: แสดงฟิลด์ตามลำดับและชนิดของต้นฉบับ
    Given personal vault มี Text หลายบรรทัด Hidden Checkbox Linked และฟิลด์ว่าง
    When ผู้ใช้เปิดรายการที่ผ่านเงื่อนไขยืนยันตัวตนแล้ว
    Then Text คงข้อความและบรรทัดเดิม ส่วน Checkbox ถูกเลือกเฉพาะค่า "true"
    And Linked แสดงชื่อฟิลด์ตามชนิดรายการ โดยไม่แสดงค่ารหัสผ่านที่เชื่อมไว้
    And Hidden เริ่มซ่อนค่าและแยกปุ่มดูของแต่ละฟิลด์
    And ไม่มีปุ่ม Copy สำหรับ Checkbox Linked หรือค่าที่ว่าง

  Scenario: บังคับสิทธิ์เมื่อดูและคัดลอก
    Given รายการต้องยืนยัน master password
    Then อ่าน custom fields ไม่ได้จนกว่าจะยืนยันสำหรับรายการนั้น
    When เปลี่ยนรายการ ล็อก หรือเปลี่ยนบัญชี
    Then ล้างสถานะเปิดเผยและตรวจสิทธิ์ใหม่ก่อนคัดลอก
    And ถ้า viewPassword เป็น false จะไม่ถอดรหัสค่า Hidden
    But Text และ Checkbox ที่อนุญาตยังแสดงได้

  Scenario: อ่านและแก้ metadata โดยไม่ทำข้อมูลเดิมหาย
    Given รายการมีชนิด custom field ที่ native ยังไม่รองรับหรือมี property เพิ่มเติม
    When เปิดดูหรือเตรียมบันทึกชื่อรายการ
    Then เก็บ ciphertext และ property เดิมทั้งหมด
    And แสดงข้อความแจ้งชนิดที่ยังไม่รองรับ
    And ciphertext เสียของฟิลด์ที่รองรับแสดงข้อผิดพลาด ไม่แทนด้วยค่าว่าง
```

## AC-document-items

Feature: Passport และ License · MVP: native personal vault · Latest: New

หลักฐาน: S-document-items, N-structured, N-server, N-document-date; source/core/native scope แยกใน VERIFICATION.md; ยังไม่ตรวจ live server

```gherkin
Feature: เอกสารส่วนตัวในคลัง
  Scenario Outline: แก้ไขและเปิดกลับด้วยฟิลด์ตรงต้นแบบ
    Given คลัง local มี <type> อยู่แล้ว (เมนูเพิ่มรายการไม่มีชนิดนี้ ดู AC-item-types)
    When แก้ไข <type> และบันทึก
    Then ฟอร์มมี <fields> ฟิลด์ตามลำดับต้นแบบ
    And <identifiers> เริ่ม masked และใช้ eye แยกช่อง
    And เลขเอกสารยังเป็น string และคงศูนย์นำหน้า
    And subtitle และ Copy availability ตรงต้นแบบ
    And Lock/เปิดกลับคืนค่าครบโดยไฟล์ไม่เก็บ plaintext
    Examples:
      | type | fields | identifiers |
      | Passport | 13 | passportNumber / nationalIdentificationNumber |
      | License | 11 | licenseNumber |

  Scenario: รักษาข้อมูลและสิทธิ์เมื่อแก้หรือ clone
    Given server ใช้ Passport type 8 หรือ License type 7 และมี unknown fields
    When เตรียม save หรือ clone
    Then ทั้งวันที่และฟิลด์อื่นเข้ารหัสครบและ unknown fields คงอยู่
    And clone ใช้ item key ใหม่
    And hidden metadata edit คง ciphertext เดิม
    And read-only หรือ reprompt ที่ยังไม่ผ่านต้องแก้ไม่ได้
    And corrupt encrypted field ไม่แทนที่ contents เดิม
```

## AC-document-date-groups

Feature: วันที่ของเอกสาร · MVP: native · Latest: New

หลักฐาน: S-document-date, N-document-date; 1,540 original-source calendar groups เป็น disposable comparison ไม่ใช่ permanent test cases

```gherkin
Feature: วันที่แบบเดือน วัน ปี
  Scenario: วันที่ไม่ครบหรือผิดปฏิทินไม่ถึง storage หรือ network
    Given เดือน วัน ปีว่างทั้งหมดและเป็น optional group
    When กรอกเพียงบางช่องหรือปีไม่ครบ 4 ตัว
    Then draft เป็น dirty แม้ combined value ยังว่าง
    And Save ต้องไม่เปลี่ยนข้อมูลเดิม
    And Close/Cancel ต้องใช้ unsaved-change guard
    When กรอก February 29, 2023
    Then แสดง invalid day และ Save ไม่เขียนไฟล์
    When แก้เป็น February 29, 2024
    Then Save ใช้ 2024-02-29 และเปิดกลับเป็น February 29, 2024

  Scenario: การเปิดฟอร์มไม่ rewrite วันที่นำเข้า
    Given stored date เป็น 2000-2-9
    When เปิดฟอร์มแล้วปิดโดยไม่แตะวันที่ หรือแก้ metadata ช่องอื่น
    Then raw date ยังเป็น 2000-2-9 และ init events ไม่ทำ dirty
    When แก้วันที่แล้วกลับเป็นวันเดิม
    Then date control ยังถือว่าเคยแก้และใช้ zero-padded form
    And hidden date controls ว่างและ disabled
    And Lock หรือปิด editor ล้าง transient date drafts
```

## AC-native-table-subtitles

Feature: รายการคลังสองบรรทัด · MVP: native · Latest: New

หลักฐาน: S-table-subtitle, N-table-subtitle; original-source differential และ native status แยกใน VERIFICATION.md

```gherkin
Feature: Subtitle ใต้ชื่อรายการ
  Scenario Outline: ใช้ข้อความประกอบตามชนิดโดยไม่แทนชื่อรายการ
    Given รายการเปิดดูได้ตาม guard เดิม
    When ตารางแสดงรายการ
    Then บรรทัดแรกคงชื่อและ favorite marker
    And บรรทัดรองเป็น <subtitle>
    And GPUI truncate แต่ละบรรทัดโดยไม่เพิ่มความสูงแถว 56px
    And ปุ่มรายการยังมี focus stop เดียวและ Enter เปิดรายละเอียดเดิม
    Examples:
      | type | subtitle |
      | Login | username |
      | Card | Visa, *1111 หรือ Amex พร้อมท้าย 5 ตาม source |
      | Identity | firstName และ lastName โดยไม่รวม title/middleName |
      | Bank account | Savings, *6789 ตาม accountType/number ไม่ใช้ bankName |
      | Secure note | ไม่มี subtitle แม้มี legacy username |
      | SSH key | fingerprint ของ key ที่รองรับ; parse ผิดต้องแสดง error |
      | Native Passkey | username ของ local credential |

  Scenario: ใช้ short-number และ permission rules ของ source
    Given Bank account มี accountNumber 1234 และ accountType ที่ไม่รู้จัก
    When เปิดตาราง
    Then subtitle เป็น *234
    And ไม่แสดงรหัส accountType ดิบหรือ bankName แทน
    And ถ้า guard ไม่อนุญาตให้ดูข้อมูลต้องไม่มี subtitle รวมถึง tooltip ของ subtitle
    And การ scroll คลัง 501 รายการและเปิด drawer ยังไม่ทำให้แถวซ้อนกัน
```

## AC-item-types

```gherkin
Feature: ประเภทรายการที่แสดง
  Scenario: แสดงเฉพาะประเภทเดียวกับ Bitwarden client
    Given เปิดบัญชี server หรือคลัง local
    When ดูตัวกรองประเภทหรือเมนูเพิ่มรายการ
    Then มีเฉพาะ Login, Card, Identity, Secure note และ SSH key
    And รายการประเภทอื่นที่มีอยู่แล้วยังอยู่ใน All items
```

## AC-bank-account

Feature: Bank account · MVP: native personal vault · Latest: New

หลักฐาน: S-bank-account, N-structured, N-server, N-gpui; ผล core/native แยกใน VERIFICATION.md; ยังไม่ตรวจ live server

```gherkin
Feature: Bank account ตามต้นแบบ Bitwarden
  Scenario: เพิ่มรายการและเปิดกลับจาก encrypted vault
    Given คลัง local มี Bank account อยู่แล้ว (เมนูเพิ่มรายการไม่มีชนิดนี้ ดู AC-item-types)
    When แก้ไข Bank account และกรอกครบ 10 ช่องตามลำดับต้นแบบ
    Then Account type มี empty choice และ Checking/Savings/Certificate of deposit/Line of credit/Investment/brokerage/Money market/Other
    And เลขบัญชี PIN SWIFT code และ IBAN เริ่ม masked และ toggle แยกกัน
    And PIN คงเฉพาะเลข ASCII รวม leading zero
    And Save และเปิดกลับคืนค่าทั้ง 10 ช่องโดยไม่เก็บ plaintext ใน vault file
    And Bank name เป็น model summary
    And ตารางใช้ประเภทบัญชีและเลขท้ายตาม AC-native-table-subtitles

  Scenario: รักษาข้อมูล server และสิทธิ์เดิม
    Given personal BankAccount ใช้ cipher type 6 และ item key ของตนเอง
    When sync แก้ไขหรือ clone ผ่าน guard เดิม
    Then ทุกฟิลด์รวม Account type เข้ารหัสและ unknown raw fields คงอยู่
    And clone ใช้ item key ใหม่โดยคงค่าเดิมครบ
    And hidden item ไม่เปิดรายละเอียดหรือ overwrite ciphertext เดิมขณะแก้ metadata
    And read-only และ reprompt ไม่ผ่านต้องแก้ไขไม่ได้
    And รายการที่ถอดรหัสผิดพลาดแสดง error view ที่ไม่มี secret เดิม โดยรายการอื่นยังโหลดได้และ ciphertext เดิมคงอยู่
```

Scenario เหล่านี้เป็นเกณฑ์พฤติกรรมจาก source และเกณฑ์รับงาน ไม่ใช่ automated test ที่รันผ่านแล้ว
แต่ละหัวข้อแยกเกณฑ์ที่ยังต้องพิสูจน์ออกจากหลักฐาน core/runtime ที่ตรวจแล้ว

| หมวด | FR | Scenario |
|---|---|---|
| เปิดและเลือกหน้า | FR-desktop-start-route | 6 |
| เลือกเซิร์ฟเวอร์ | FR-auth-environment-select | 1 |
| เข้าสู่ระบบด้วยรหัสผ่าน | FR-auth-password-login | 4 |
| ยืนยันเพิ่มเติม | FR-auth-challenge-complete | 14 |
| จำอุปกรณ์ Windows | FR-auth-remember-device | 4 |
| SSO และอุปกรณ์ที่เชื่อถือ | FR-auth-alternative-login | 2 |
| สมัครและคำใบ้ | FR-auth-account-onboarding | 1 |
| ขอคำใบ้ native | FR-auth-password-hint | 4 |
| Recovery handoff | FR-auth-recovery-handoff | 2 |
| ปลดล็อกคลัง | FR-session-vault-unlock | 1 |
| สลับบัญชี | FR-session-account-switch | 6 |
| sync คลัง | FR-vault-sync-refresh | 2 |
| ค้นหาและกรอง | FR-vault-search-filter | 1 |
| ดูและใช้รายการ | FR-vault-credential-read | 3 |
| เพิ่มแก้ไขและ clone | FR-vault-credential-save | 3 |
| โฟลเดอร์และองค์กร | FR-vault-folder-share | 2 |
| favorites trash restore archive | FR-vault-lifecycle-change | 2 |
| สร้างรหัสผ่านและ credential | FR-tools-credential-generate | 1 |
| นำเข้าคลัง | FR-tools-vault-import | 1 |
| ส่งออกคลัง | FR-tools-vault-export | 1 |
| แชร์ผ่าน Send | FR-send-link-share | 3 |
| SSH agent | FR-ssh-request-authorize | 8 Scenario / Outline |
| สร้างและใช้ passkey | FR-passkey-ceremony-complete | 4 |
| browser/autotype/OS settings | FR-desktop-integration-settings | 1 |
| ล็อกออกจากระบบและปิดแอป | FR-session-end-safely | 4 |
| อธิบายจบ session ใน native | FR-native-session-explain | 3 |
| ดีไซน์ Bitwarden ของหน้าที่มีอยู่ | FR-native-design-align | 8 Scenario / Outline |
| Encrypted server cache | FR-session-vault-unlock / FR-session-end-safely / FR-vault-sync-refresh | 5 Scenario |
| Native item verification | FR-vault-credential-read / FR-vault-credential-save | 3 Scenario / Outline |
| Native Card / Identity | FR-vault-credential-read / FR-vault-credential-save | 3 Scenario / Outline |
| Native readonly composition / auth mode | FR-vault-credential-read / FR-native-session-explain | 3 Scenario / Outline |
| Native default / CLI compatibility | FR-desktop-start-route | 2 Scenario / Outline |
| Native Secure note | FR-native-design-align / FR-vault-credential-read / FR-vault-credential-save | 1 Scenario Outline |
| Native SSH fields | FR-native-design-align / FR-ssh-request-authorize | 1 Scenario Outline |
| Native saved accounts | FR-session-account-switch / FR-session-vault-unlock | 1 Scenario Outline |
| SSO locked-account restart เพิ่มเติม | FR-auth-alternative-login / FR-desktop-start-route | 6 Scenario |
| SSO restore refresh เพิ่มเติม | FR-auth-alternative-login / FR-desktop-start-route | 4 Scenario / Outline |
| SSO ค้างหน้า Unlock เพิ่มเติม | FR-auth-alternative-login / FR-session-vault-unlock | 5 Scenario |
| Native startup identity | FR-desktop-start-route / FR-session-account-switch | 1 Scenario Outline |
| Native Login TOTP | FR-vault-credential-read / FR-vault-credential-save | 1 Scenario Outline |
| Native permanent delete | FR-vault-lifecycle-change | 1 Scenario Outline |
| Native Empty trash | FR-vault-lifecycle-change | 1 Scenario Outline |
| Native Archive | FR-vault-lifecycle-change / FR-vault-search-filter | 1 Scenario Outline |
| Native generator options | FR-tools-credential-generate | 3 Scenario |
| Native selected folder move | FR-vault-folder-manage | 2 Scenario |
| Native lifecycle batches | FR-vault-lifecycle-change | 3 Scenario |
| Native virtual item rows | FR-native-design-align / FR-vault-search-filter | 2 Scenario |

## AC-native-archive-lifecycle

Feature: Archive ของ personal item · MVP: native · Latest: New
หลักฐาน: S-archive-service, S-archive-form, S-filter-archive, S-ssh-archive, N-desktop, N-server

```gherkin
@AC-native-archive-lifecycle @FR-vault-lifecycle-change @FR-vault-search-filter
Feature: Archive แยกจาก Trash และไม่เปิดใช้ credential ที่ถูกเก็บ
  Scenario Outline: archive state ต้องตรงกันใน UI cache และ credential consumers
    Given มีรายการตาม <case>
    When ทำ <action>
    Then ต้องได้ <result>

    Examples:
      | case | action | result |
      | active personal item ที่มีสิทธิ์ | Archive | ยืนยันชื่อและผลว่าซ่อนจาก active lists ก่อนเริ่ม worker |
      | Archive dialog | Cancel Escape หรือ Lock | ไม่เปลี่ยน encrypted file และไม่ใช้ confirmation เดิม |
      | หน้ารายการไม่มี focus ช่องค้นหามี focus หรือ dialog เปิด | Ctrl+L | ล็อกหน้าต่าง vault ของตนเองและล้าง confirmation; ไม่มี focus ต้องไม่ทำให้ shortcut หาย |
      | local item | ยืนยัน Archive แล้ว reopen | archived=true; secret/metadata/รายการอื่นคงเดิม |
      | pending save conflict | ยืนยัน Archive | แสดง error; rollback flag และ encrypted bytes เดิม |
      | archived item | All Favorites หรือชนิดรายการ | ไม่แสดงรายการนั้น |
      | archived และไม่ใช่ Trash | เปิด Archive | แสดงรายการและ Archived badge |
      | archived และอยู่ Trash | เปิด Archive/Trash | อยู่ Trash เท่านั้น; Restore กลับ Archive โดยไม่ทำ active |
      | archived item | Unarchive | กลับ active หลัง persist/sync สำเร็จ |
      | server premium=false | Archive active item | ปฏิเสธ; Unarchive ของ archived item ยังใช้ได้ |
      | server edit=false หรือ viewPassword=false แต่มี premium | Archive | user field ไม่พึ่ง edit/private access; current reprompt และ supported-state gate ยังมี |
      | reprompt ยังไม่ผ่านหรือ grant ถูกล้าง | Archive/Unarchive | ปฏิเสธก่อน IO |
      | archived personal item | Clone | local draft ใหม่เป็น active; server ต้องมี archive entitlement และคง archivedDate ของต้นฉบับตาม source; Cancel ไม่เขียนและ Save ใช้ key ใหม่ |
      | server cache เก่าที่ typed flag ไม่มี/false แต่ raw archivedDate มี | unlock saved | hydrate archived=true ก่อน display/export โดยไม่ต้อง network |
      | server premium ยังมี | save metadata ของ archived item | เก็บ archive state และ unknown encrypted fields |
      | server premium หมด | Edit archived item | แสดง Unarchive and save; ส่ง archivedDate=null พร้อม metadata และคง unknown fields |
      | archived item และ premium หมด | toggle favorite โดยไม่ใช่ form save | ไม่ unarchive โดยเงียบ |
      | SSH key archived | list/sign หรืออนุมัติ request ที่ค้าง | ไม่ export/list/sign และ reject หลัง archive แม้ approval=true |
      | passkey archived | ขอ assertion | ปฏิเสธก่อนใช้ private key |
      | server 403, sync failure หรือ state ไม่ตรงหลัง sync | Archive/Unarchive | ไม่รายงาน success; แสดง error และตรวจ sync ก่อน retry เมื่อผลไม่แน่ชัด |
```

## AC-native-empty-trash

Feature: Bulk Trash lifecycle · MVP: personal vault · Latest: New
หลักฐาน: S-bulk-delete-dialog, S-bulk-delete-api, N-desktop, N-server, N-gpui

```gherkin
@AC-native-empty-trash @FR-vault-lifecycle-change
Feature: ยืนยัน Empty trash ของ loaded personal account
  Scenario Outline: bulk delete ต้องผูกกับ snapshot และสิทธิ์ครบทุก target
    Given มี Trash ตาม <case>
    When ทำ <action>
    Then ต้องได้ <result>

    Examples:
      | case | action | result |
      | มีสองรายการแต่ search แสดงหนึ่ง | Empty trash | dialog ระบุสองรายการและรวมที่ search ซ่อนไว้ |
      | dialog เปิด | Cancel Escape หรือ Lock | ไม่เปลี่ยน vault และไม่ใช้ confirmation เดิม |
      | target IDs ว่าง ซ้ำ ขาด หรือมีรายการเพิ่ม/restore หลัง snapshot | ขอ Empty trash | ปฏิเสธก่อน IO และให้ตรวจใหม่ |
      | local มีสอง trash กับหนึ่ง active | ยืนยัน | เขียน encrypted file ครั้งเดียวและเหลือ active item เดิม |
      | local save มี pending conflict | ยืนยัน | ทั้งสอง target และ encrypted file เดิมยังอยู่; ไม่ลบทีละรายการจนค้างครึ่งหนึ่ง |
      | หลายรายการมี reprompt=1 | ยืนยันด้วย master password ถูกต้อง | ตรวจ password ครั้งเดียวและ preflight ทุก ID; ไม่เก็บ per-item grant หลังจบ |
      | password ผิด หรือหนึ่งรายการไม่มี delete permission | ยืนยัน | ไม่ส่ง bulk DELETE และ cache เดิมไม่เปลี่ยน |
      | preflight ครบ | ส่ง request | DELETE /ciphers body มีเฉพาะ ids ที่ยืนยัน; ไม่ใช้ purge endpoint |
      | DELETE ได้ 204 แล้ว sync/cache สำเร็จ | เปิดซ้ำ | targets ทั้งหมดหายจาก data/raw/cache; active item ไม่เปลี่ยน |
      | DELETE ถูกปฏิเสธ หรือ sync ล้มเหลว หรือ target ยังอยู่หลัง sync | รอผล | ไม่รายงาน success และคงคำแนะนำตรวจ sync ก่อน retry เมื่อผลไม่แน่ชัด |
      | Trash ว่าง | เปิดหน้า Trash | Empty trash ใช้งานไม่ได้ |
```

## AC-native-trash-permanent-delete

Feature: Trash lifecycle ใน native · MVP: personal vault · Latest: New
หลักฐาน: S-delete-dialog, S-delete-api, S-lifecycle-permissions, N-desktop, N-server, N-gpui

```gherkin
@AC-native-trash-permanent-delete @FR-vault-lifecycle-change
Feature: ลบรายการใน Trash โดยยืนยันและตรวจสิทธิ์ปัจจุบัน
  Scenario Outline: การลบถาวรต้องไม่เกิดจากยกเลิกหรือ grant ที่หมดไป
    Given เลือก personal item ตาม <case>
    When ทำ <action>
    Then ต้องได้ <result>

    Examples:
      | case | action | result |
      | รายการ active หรือ missing | ขอ permanent delete จาก backend | ปฏิเสธก่อน IO |
      | รายการใน Trash มี delete permission | กด Delete permanently | dialog บอกชื่อและเตือนว่า Restore ไม่ได้ พร้อม Cancel |
      | dialog เปิด | Cancel หรือ Escape | ไม่เปลี่ยน memory หรือ encrypted file และไม่ส่ง DELETE |
      | dialog เปิด | Ctrl+L หรือ inactivity Lock | ปิด dialog และไม่ใช้ confirmation เดิมหลัง unlock |
      | รายการใน Trash | ยืนยันลบ | local persist สำเร็จก่อนรายงานผล; ลบเฉพาะ target และล้าง owned clipboard |
      | local มี pending-write conflict | ยืนยันลบ | แสดง error; target และ encrypted file เดิมยังอยู่ |
      | server item มี delete=true และ edit=false | ยืนยันลบ | ใช้ delete permission ไม่ปะปนกับ Edit |
      | server item มี restore=false | Restore | ปฏิเสธแม้ delete=true |
      | delete=false หรือ permissions object ไม่มี delete ที่เป็น boolean true | ยืนยันลบ | ปฏิเสธก่อนส่ง request |
      | ไม่มี permissions object แบบ legacy และ edit=false | ขอ lifecycle change | ปฏิเสธตาม legacy fallback |
      | hidden private value แต่มี delete=true | ยืนยันลบ | ลบได้ตาม lifecycle permission โดยไม่เผย private value |
      | reprompt required/unknown หรือ partial item | ขอ delete | ปฏิเสธจนมี proof ที่รองรับ; grant เดิมไม่ผ่านหลังเปลี่ยน selection |
      | server DELETE ได้ 204 | sync สำเร็จ | target หายจาก data/raw/cache หลัง reopen และรายการอื่นไม่เปลี่ยน |
      | server ปฏิเสธ DELETE หรือ sync หลัง ack ล้มเหลว | ยืนยันลบ | ไม่รายงาน success; แสดง error และคำแนะนำ sync ก่อน retry เมื่อผลไม่แน่ชัด |
      | Trash ว่างและไม่มี search | เปิด Trash | แสดง No items in Trash โดยไม่ชวนเพิ่มรายการลง Trash |
      | Trash ไม่มีผลและมี search | ค้นหา | แสดง No results found แยกจาก empty Trash |
```

## AC-native-login-authenticator

Feature: Authenticator ของ Login ใน native · MVP: personal vault · Latest: New
หลักฐาน: S-totp-form, S-totp-view, S-totp-countdown, S-totp-sdk, N-totp

```gherkin
@AC-native-login-authenticator
Feature: ใช้ authenticator จากรายการ Login ที่มีสิทธิ์
  Scenario Outline: แบบฟอร์ม รหัสปัจจุบัน และการเก็บ seed ต้องสอดคล้องกัน
    Given เปิด personal vault และมี Login ตาม <case>
    When ทำ <action>
    Then ต้องได้ <result>
    And ไม่บันทึก seed ลงไฟล์ preferences หรือ log

    Examples:
      | case | action | result |
      | local Login | ใส่ Base32 หรือ otpauth URI แล้ว Save และ reopen | seed ยังอยู่ใน encrypted vault และรหัสตรงเวลา |
      | Login form | เปิด Edit | ช่อง Authenticator key masked และ Show/Hide ไม่แก้ค่าเอง |
      | seed ที่สร้างรหัสได้ | ดู drawer แล้ว Copy code | display แบ่งครึ่งด้วยช่องว่าง; Copy ไม่มีช่องว่างและคำนวณจากเวลาขณะกด |
      | ใกล้ขอบ period | รอข้ามขอบเวลา | countdown และรหัสเปลี่ยนโดยไม่ต้องเปิดรายการใหม่ |
      | premium=false หรือไม่ทราบ entitlement ของ server | ดูรหัส | ไม่สร้างรหัส; เก็บและแก้ seed ได้ตาม edit permission |
      | viewPassword=false หรือยังไม่ผ่าน reprompt | ดูหรือขอ Copy | ไม่เผย seed และไม่สร้างรหัส; partial edit คง ciphertext เดิม |
      | cache รุ่นเก่าที่ไม่มี typed seed | แก้ metadata | ไม่ล้าง login.totp ใน raw cipher; ต้อง sync ก่อนแก้ seed |
      | seed ว่างหรือผิดรูปแบบ | ดู drawer | ไม่สร้างรหัสจาก secret ว่างและไม่พิมพ์ seed ใน error |
      | Clone Login | Save clone | เก็บ seed ในรายการใหม่; server ใช้ item key ใหม่ |
      | มีรหัสที่เพิ่ง Copy | Lock | ไม่แสดงรหัสและล้าง clipboard ที่แอปยังเป็นเจ้าของ |
      | Login มี seed | ล้างช่อง Authenticator key แล้ว Save | ไม่มีรหัสและ server request ส่ง null |
      | ไฟล์ local เก่าที่ไม่มี totp | เปิดแล้วบันทึก | อ่านได้โดยไม่ต้อง migration และไม่สร้าง seed ขึ้นเอง |
```

## AC-native-remembered-startup-account

Feature: จำ identity โดยไม่จำการปลดล็อก · MVP: GPUI · Latest: New

หลักฐาน: S-account-switcher, N-account-state, N-gpui; สถานะ: disposable persistence และ native relaunch/Sign out ผ่าน; source account ordering และ simultaneous unlocked ยังไม่ครบ

```gherkin
@FR-desktop-start-route @FR-session-account-switch @AC-native-remembered-startup-account
Feature: Startup route ไม่ใช่ authentication
  Scenario Outline: กลับหน้า Unlock จาก settings ที่ตรวจแล้ว
    Given มี local vault หรือ saved accounts บนเครื่อง
    When เกิด <event>
    Then ได้ <result>
    And settings มีเฉพาะ version และ local/saved identity ไม่เก็บ password/token/key
    And ไม่ถอดรหัสคลังหรือ Sign in ออนไลน์จาก remembered identity
    And input password/OTP และ verification grant ของ session เดิมไม่ถูกคืนมา
    And discovery ที่มาช้าไม่ทับการพิมพ์/paste หรือ explicit account choice

    Examples:
      | event | result |
      | เปิดแอปหลัง unlock สำเร็จครั้งก่อน | เปิดหน้า Unlock ของ identity นั้นโดยช่อง password ว่าง |
      | ใส่ master password ผิด | อยู่หน้า locked และไม่เปลี่ยน remembered identity |
      | Confirm Sign out โดยมีบัญชีอื่น | เลือก known account ถัดไปและจำ identity ใหม่โดยยัง locked |
      | บัญชีที่จำไว้หายและไม่มีบัญชี server เหลือ | ไป local Unlock ถ้ามีไฟล์; ไม่สร้างคลังใหม่อัตโนมัติ |
      | settings เสีย/unknown fields/version/เกินขนาด | แจ้งข้อผิดพลาดและไม่ overwrite ไฟล์เดิม |
      | เขียน settings ไม่ได้หลัง unlock | vault ยังเปิดได้และแจ้งว่าไม่สามารถจำ identity ได้ |

  Scenario Outline: จำตัวเลือกหน้า Login โดยไม่ทำลายไฟล์เดิม
    Given ไฟล์ sign-in preferences <condition>
    When เปิดหน้า Login หรือพยายามบันทึกตัวเลือกใหม่
    Then แสดง notice ว่าอ่านหรือบันทึกตัวเลือกไม่ได้ โดยแอปยังใช้งานได้
    And ไม่เขียนทับไฟล์เดิมหรือ pending ที่มีอยู่
    And ไม่บันทึก master password หรือ OTP ลง sign-in preferences

    Examples:
      | condition |
      | มี JSON เสียหรือ unknown fields |
      | ใหญ่กว่า 4096 bytes |
      | อ่านไม่ได้ |
      | มี login.pending ค้างอยู่ |
```

## AC-native-saved-account-picker

Feature: เลือก saved account และสลับ session · MVP: GPUI · Latest: New

หลักฐาน: S-account-switcher, N-cache, N-gpui; สถานะ: disposable cache และ native US/EU/self-hosted ผ่าน; simultaneous unlocked/active-account preference และ full source policy ยังไม่ครบ

```gherkin
@FR-session-account-switch @FR-session-vault-unlock @AC-native-saved-account-picker
Feature: saved account ต้องยืนยันแยกตาม server
  Scenario Outline: ใช้ metadata โดยไม่ข้าม authentication
    Given มี encrypted cache ของหลาย account บนเครื่อง
    When ทำ <action>
    Then ได้ <result>
    And การแสดงรายการไม่ถอดรหัส vault หรือใช้ token/network
    And เลือก saved account แล้ว identity/server เป็น readonly และ primary action คือ local Unlock
    And ไม่ Sign in ออนไลน์โดยอัตโนมัติเมื่อ local Unlock ล้มเหลว
    And cache header ต้องผ่าน version/endpoint/email/filename และขนาดที่รองรับ
    And bad entries แสดง error โดยไม่ซ่อนรายการดีที่เหลือ

    Examples:
      | action | result |
      | เลือก email เดียวกันบน US/EU | ใช้ cache และ master password ของ server ที่เลือกเท่านั้น |
      | Switch accounts หลังเปิดคลัง | Lock session เดิม ล้างข้อมูล/approval/owned clipboard ก่อนเลือกใหม่ |
      | Switch accounts ขณะมี dirty draft | คง draft และให้ Save หรือ Cancel ก่อนสลับ |
      | Confirm Sign out หนึ่งบัญชี | ลบ active cache และ refresh picker โดยบัญชีอื่นยังอยู่ |
      | Refresh metadata ที่มีไฟล์เสีย/เกินขนาด | ยังใช้รายการดีได้และแจ้งข้อผิดพลาด |
```

## AC-native-ssh-key-fields

Feature: SSH key form และรายละเอียด · MVP: GPUI · Latest: New

หลักฐาน: S-ssh-form, S-ssh-view, N-agent, N-gpui; สถานะ: ตรวจ native UI และ OpenSSH tools ในรอบนี้; RSA/ECDSA/encrypted import เพิ่มภายหลัง 2026-12-23 (ดู ../BDD.md); legacy PEM ไม่รองรับ

```gherkin
@FR-native-design-align @FR-ssh-request-authorize @AC-native-ssh-key-fields
Feature: SSH key ใช้ฟิลด์ตามชนิด
  Scenario Outline: สร้างหรือนำเข้า Ed25519 โดยไม่แก้ key ผิดตัว
    Given vault ปลดล็อกและมีสิทธิ์แก้ไขรายการ
    When ทำ <action> ใน SSH drawer
    Then ได้ <result>
    And private key masked และ readonly จนกด Show
    And Public key และ Fingerprint เป็น readonly และเปลี่ยนตาม key ใน draft
    And read view เรียง Private key, Public key และ Fingerprint พร้อม Copy แยกช่อง
    And Copy ตรวจสิทธิ์ของรายการปัจจุบันและ Lock ล้างค่าที่แอปยังเป็นเจ้าของ
    And Cancel/Discard ไม่บันทึก key หรือสร้างรายการค้าง

    Examples:
      | action | result |
      | New SSH key | สร้าง Ed25519 OpenSSH private key ใน draft โดยยังไม่บันทึก |
      | Import unencrypted Ed25519 OpenSSH จาก clipboard | แทนที่ key ใน draft หลังตรวจสำเร็จและกลับเป็น masked |
      | Import invalid/encrypted/unsupported key | แจ้ง error โดยเก็บ key ที่ถูกต้องก่อนหน้าและไม่ Save |
      | Save generated/imported key | เก็บ encrypted vault และ Copy private key ใช้กับ ssh-keygen ได้ |
```

## AC-native-secure-note-fields

Feature: Secure note ตามชนิดรายการ · MVP: native · Latest: New

หลักฐาน: S-note-form, S-note-view, N-gpui, N-main; สถานะ: ตรวจ native runtime และ encrypted round trip ในรอบนี้

```gherkin
@FR-native-design-align @FR-vault-credential-read @FR-vault-credential-save @AC-native-secure-note-fields
Feature: Secure note ไม่ใช้ฟอร์ม Login
  Scenario Outline: เพิ่มแก้ไขและอ่าน note โดยเก็บข้อมูลครบ
    Given vault ปลดล็อกและรายการ <state>
    And ผ่าน item verification และ edit permission ที่ต้องใช้
    When เปิด editor แล้ว Save หรือ Cancel
    Then แสดง <fields> และ Notes แบบ multiline ที่มีพื้นที่ตามจำนวนแถว
    And Save เก็บ newline เดิมและ Cancel ไม่เขียน draft
    And read view ไม่สร้าง masked password placeholder เมื่อไม่มี private value
    And Copy notes คัดลอกข้อความเดิมของรายการที่เลือกและมีสิทธิ์ในขณะกด
    And Lock ซ่อนค่าและล้าง clipboard เฉพาะค่าที่ยังเป็นของแอป

    Examples:
      | state | fields |
      | Secure note ใหม่ | Name, Folder, Notes โดยไม่มี username/password/URL |
      | Secure note ปกติ | Name, Folder, Notes พร้อมข้อความเดิม |
      | Secure note รุ่นเก่ามี credential fields | เพิ่มช่อง Legacy เฉพาะค่าที่มีและไม่ล้างข้อมูลเก่าโดยอัตโนมัติ |
```

## AC-native-default-launch

Feature: เปิด native ตามปกติ · MVP: GPUI · Latest: New

หลักฐาน: N-entry, N-launch, N-gpui, N-window; สถานะ: ตรวจ executable และ Cargo defaults ในรอบนี้

```gherkin
@FR-desktop-start-route @AC-native-default-launch
Feature: GPUI เป็นทางเปิดหลัก
  Scenario Outline: เปิดแอปโดยไม่ใส่ preview หรือ diagnostic flags
    Given build ด้วย Cargo default features
    When เปิด <entry>
    Then แสดง GPUI vault application บน monitor และ bounds ที่จำไว้ หรือ OS default เมื่อยังไม่มีค่า
    And ใช้ harbor.vault, harbor.accounts และ harbor.lock เดิมข้าง executable หรือใน ~/Library/Application Support/Harbor Vault ของ user บน macOS
    And ไม่เปิด egui reference หรือเริ่ม SSH listener โดยอัตโนมัติ

    Examples:
      | entry |
      | cargo run |
      | harbor-vault |
      | harbor-vault-gpui |
```

## AC-native-cli-compatibility

Feature: diagnostics และ reference preview · MVP: native · Latest: New

หลักฐาน: N-launch, N-check, N-main; สถานะ: ตรวจ parser/process และ preview isolation ในรอบนี้

```gherkin
@FR-desktop-start-route @AC-native-cli-compatibility
Feature: flags ไม่เปิด vault ผิดโหมด
  Scenario Outline: ประมวลผล command ก่อน vault startup
    Given executable อยู่ใน portable directory
    When เรียกด้วย <options>
    Then ได้ <result>
    And ไม่อ่านหรือเขียน private vault จาก preview หรือ invalid command

    Examples:
      | options | result |
      | --self-test | รัน core diagnostic โดยไม่เปิดหน้าต่าง vault |
      | --self-test --self-test-pipe | รัน isolated native pipe diagnostic บน Windows |
      | --demo --screenshot PNG-path | reference sample capture โดยไม่ save หรือเปิด SSH |
      | --screenshot PNG-path | reference welcome capture และ exit |
      | --unknown | exit error ก่อน vault IO |
      | --screenshot | แจ้ง path หายและไม่เปิดหน้าต่าง |
      | --self-test-pipe | แจ้งว่าต้องมี --self-test |
      | --self-test --demo | แจ้ง conflicting modes |
```

## AC-vault-structured-read-view

Feature: รายละเอียด Card / Identity · MVP: native · Latest: New

หลักฐาน: S-structured-view, S-card-number-pipe, N-structured; สถานะ: source differential และ native GPUI ผ่าน

```gherkin
@FR-vault-credential-read @AC-vault-structured-read-view
Feature: อ่านค่าที่ประกอบแล้วโดยไม่แก้ข้อมูล
  Address ที่ขาด city หรือ postal code ใช้ dash ตาม source
  Scenario Outline: เปิดรายละเอียดที่ผ่านสิทธิ์
    Given รายการชนิด <kind> มีข้อมูลตามฟอร์ม
    And ผ่าน reprompt และ view permission ที่กำหนด
    When เปิด read drawer
    Then แสดง <result>
    And field หรือ identity section ที่ไม่มีค่าจะไม่แสดง
    And Copy ไม่แก้ข้อมูลที่จัดเก็บและ Lock ล้าง clipboard เฉพาะค่าที่แอปยังเป็นเจ้าของ

    Examples:
      | kind | result |
      | Card | brand heading, เลขแบ่งกลุ่ม, Expiration รวม และ security code masked |
      | Identity | Name รวม title/first/middle/last และ Address รวมหลายบรรทัด |

  Scenario: Copy เลขบัตรที่มี separator เดิม
    Given เก็บเลขบัตรที่มี hyphen ไว้ใน typed record
    When read drawer จัดกลุ่มเลขด้วย space และกด Copy
    Then clipboard ได้ raw number ที่มี hyphen เดิม
```

## AC-native-auth-mode-message

Feature: เปลี่ยนโหมดเข้าใช้ · MVP: native · Latest: New

หลักฐาน: N-gpui, N-main; สถานะ: GPUI สองทิศทางผ่าน; egui caller คอมไพล์ผ่าน

```gherkin
@FR-native-session-explain @AC-native-auth-mode-message
Feature: ข้อความต้องตรงกับโหมดที่เลือก
  Scenario Outline: เปลี่ยน auth mode หลัง Lock
    Given อยู่ในโหมด <from> พร้อมข้อความ Lock ของโหมดนั้น
    When เลือกโหมด <to> ขณะที่ไม่มี worker กำลังทำงาน
    Then ข้อความสถานะของโหมดเดิมถูกล้าง
    And password/confirmation/OTP ที่ยังไม่ส่งถูกล้าง
    And cache และไฟล์ vault ไม่ถูกลบ

    Examples:
      | from | to |
      | Local vault | Server account |
      | Server account | Local vault |
```

## AC-vault-structured-form

Feature: ฟอร์ม Card / Identity · MVP: native · Latest: New

หลักฐาน: S-card-form, S-identity-form, N-structured, N-gpui; สถานะ: local GPUI ผ่าน; server request preparation ผ่านโดยไม่เรียกบัญชีจริง

```gherkin
@FR-vault-credential-save @FR-vault-credential-read @AC-vault-structured-form
Feature: บันทึกค่าตามชนิดรายการ
  Card ตรวจ brand เมื่อแก้ number และ normalize expiry year ตอน Save
  Scenario Outline: เพิ่มและเปิดกลับด้วยฟอร์มแยกช่อง
    Given เปิด vault และมีสิทธิ์แก้รายการชนิด <kind>
    When เปิดแบบฟอร์มและกรอกค่าผ่าน <fields> ช่องที่มี label
    Then แสดงกลุ่ม <groups> และ native choices ตามชนิด
    And ช่อง sensitive มี Show / Hide โดยไม่เปลี่ยนค่า
    When บันทึกสำเร็จแล้ว Lock และ unlock
    Then ค่าที่บันทึกยังตรงกันและเปิด copy ทีละช่องได้ตามสิทธิ์

    Examples:
      | kind | fields | groups |
      | Card | 6 | Card details |
      | Identity | 18 | Personal details / Identification / Contact information |
```

## AC-vault-structured-legacy

Feature: เก็บค่า legacy · MVP: native · Latest: New

หลักฐาน: N-vault, N-cache, N-structured; สถานะ: local reopen และ pure server payload preservation ผ่าน

```gherkin
@FR-vault-credential-save @AC-vault-structured-legacy
Feature: ไฟล์เดิมไม่สูญเสีย private value
  Scenario: เปิด Card หรือ Identity ที่ยังไม่มี typed details
    Given encrypted vault หรือ saved cache เดิมมี private string ที่รวม colon หรือ newline
    When เปิดรายการด้วย native รุ่นใหม่
    Then แสดงค่าเดิมผ่าน legacy view โดยไม่เดาแยกช่องและไม่แปลงอัตโนมัติ
    And การแก้ metadata ไม่ลบ private string หรือ raw server structured ciphertext
    And saved server item ต้อง sync ก่อนแก้ structured values
```

## AC-vault-structured-permission

Feature: สิทธิ์ของ typed fields · MVP: native · Latest: New

หลักฐาน: N-server, N-gpui, N-structured; สถานะ: core encryption/redaction ผ่าน; GPUI cached gates ผ่าน

```gherkin
@FR-vault-credential-read @FR-vault-credential-save @AC-vault-structured-permission
Feature: typed fields ไม่ข้าม policy
  server save เข้ารหัสแต่ละ known field โดยเก็บ unknown fields และ per-item key
  Scenario Outline: เปิด Card หรือ Identity ตามสิทธิ์
    Given รายการมี policy <policy>
    When เปิดรายละเอียดหรือ editor
    Then แสดง <result>

    Examples:
      | policy | result |
      | reprompt | ต้องยืนยัน master password ก่อนเห็น typed values |
      | hidden private value | typed values ถูก redact; แก้เฉพาะ metadata โดยรักษา ciphertext |
      | read only | ดูและ copy ได้ตาม view permission; mutation controls disabled |
```

## AC-native-design-pages

Feature: ดีไซน์ native · MVP: หน้าที่มีอยู่ · Latest: New

หลักฐาน: S-design-refresh, S-design-tokens, S-design-layout, N-design; สถานะ: เกณฑ์ตรวจภาพ native ตาม [รายการหน้า](9-design.md)

```gherkin
@FR-native-design-align @AC-native-design-pages
Feature: ใช้ดีไซน์เดียวกันทุกหน้าที่มีอยู่
  Scenario Outline: แสดงหน้าตาม Bitwarden refreshed light theme
    Given เปิด Harbor Vault แบบ native บน Windows
    When เปิดหน้า <page> ใน <renderer>
    Then ใช้ Inter และ token สีจาก src/design.rs
    And หน้า auth เป็น card กลางจอหรือหน้าหลัง unlock มี navy navigation
    And ชื่อผลิตภัณฑ์ยังเป็น Harbor Vault
    And ไม่แสดงปุ่มที่อ้างว่าฟีเจอร์ที่ยังไม่พอร์ตทำงานแล้ว

    Examples:
      | renderer | page |
      | GPUI | Local create / unlock |
      | GPUI | Server US / EU / self-hosted / TOTP |
      | GPUI | All items / Favorites / ทุก item type / Trash |
      | GPUI | Item details / reveal / copy |
      | GPUI | Add / edit / discard confirmation |
      | GPUI | Generator / Settings / About |
      | GPUI | SSH approval / decline / expired / locked |
      | egui | Local create / unlock |
      | egui | Server US / EU / self-hosted / TOTP |
      | egui | All items / Favorites / ทุก item type / Trash |
      | egui | Item details / reveal / copy |
      | egui | Add / edit |
      | egui | Generator / Integrations / About / SSH approval |
  Scenario: ปุ่ม primary มีสีข้อความตามหน้าที่
    Given GPUI ใช้ primary action บน Login Signup SSO เปลี่ยนรหัสผ่าน หรือ dialog
    When renderer วาดปุ่ม
    Then พื้นสีน้ำเงินใช้ตัวหนังสือขาวโดยไม่อาศัย whitelist ของ ID
    And secondary action ยังใช้ body text color
    And หลักฐานภาพ Login request เป็นตัวอย่างเดียว ไม่รับรองภาพทุกหน้า
```

## AC-native-design-vault-table

Feature: ตารางและ drawer · MVP: หน้าที่มีอยู่ · Latest: New

หลักฐาน: S-design-table, N-design; สถานะ: เกณฑ์ตรวจ native

```gherkin
@FR-native-design-align @AC-native-design-vault-table
Feature: ตารางคลัง
  Scenario: เปิดรายการจากตาราง
    Given คลังที่ปลดล็อกมีรายการทดสอบ
    When ค้นหาจากชื่อ username URL หรือ folder และเปิดรายการที่พบ
    Then เห็นคอลัมน์ Name Type My folder และรายละเอียดด้านขวา
    And secret ถูก mask จนกด Reveal ตามสิทธิ์เดิม
    And ปิดรายละเอียดแล้วตารางกลับมาใช้พื้นที่ได้
```

## AC-native-design-keyboard

Feature: คีย์บอร์ด · MVP: GPUI · Latest: New

หลักฐาน: N-design, ../src/gpui_preview.rs; สถานะ: item-list scene/key dispatch ผ่าน legacy/V2 10 cases แต่ keyboard/ภาพ/platform a11y ทุกหน้ายังไม่ครบ

```gherkin
@FR-native-design-align @AC-native-design-keyboard
Feature: ปุ่ม native ที่เข้าถึงได้
  Scenario: ใช้ปุ่มด้วยคีย์บอร์ด
    Given เปิดหน้า GPUI และไม่มีงานกำลังบันทึก
    When กด Tab ไปยัง navigation หรือ action แล้วกด Enter
    Then มี focus ที่เห็นได้และเกิด action เดียวกับการคลิก
    And คลิก label ของ input แล้วพิมพ์ลงในช่องนั้นได้

  Scenario: เลื่อนรายการที่ยังไม่อยู่ใน virtual viewport
    Given vault มีรายการเกินขนาด viewport และโฟกัสอยู่ที่ list
    When ใช้ Arrow หรือ Home หรือ End
    Then cursor ตามลำดับผลค้นหาปัจจุบันและเลื่อนรายการเป้าหมายให้เห็น
    And ไม่เปิด drawer จนกด Enter
    And ผลค้นหาว่างหรือผิดพลาดต้องไม่เปิดหรือเลือก hidden item
    And เปลี่ยนบัญชีหรือ Lock ล้าง cursor และ batch selection เดิม

  Scenario: เปิด protected item โดยยังใช้ row controls ได้
    Given แถว protected item ต้องยืนยัน master password
    When เปิดด้วย Enter
    Then ใช้ reprompt เดิมก่อนเปิดข้อมูลที่ถูกป้องกัน
    And Tab ไป checkbox แล้ว Space ใช้ checkbox นั้นแทน list cursor อีกแถว
    And Tab ไปชื่อรายการแล้ว Enter ใช้ปุ่มชื่อนั้นตามเดิม
```

## AC-native-design-states

Feature: สถานะหน้าจอ · MVP: หน้าที่มีอยู่ · Latest: New

หลักฐาน: N-design, N-gpui; สถานะ: เกณฑ์ตรวจ native

```gherkin
@FR-native-design-align @AC-native-design-states
Feature: สถานะที่ไม่ทำให้ผู้ใช้เข้าใจผิด
  Scenario Outline: แสดงผลตามสถานะจริง
    Given หน้าปัจจุบันอยู่ในสถานะ <state>
    When native renderer วาดหน้าจอ
    Then แสดง <result>

    Examples:
      | state | result |
      | empty vault | No items to display และปุ่มเพิ่มรายการ |
      | no search match | No results found โดยไม่แก้ข้อมูล |
      | worker running | Working และป้องกัน submit ซ้ำ |
      | save failure | error โดยเก็บ draft ให้แก้ไข |
      | dirty GPUI editor | ยืนยันก่อนทิ้ง draft หรือบล็อกการออก |
      | locked | ฟอร์มเข้าใช้โดยไม่มี secret รายการหรือ generator |
```

## AC-native-design-small-window

Feature: ขนาดหน้าต่าง · MVP: native · Latest: New

หลักฐาน: N-design, N-window; สถานะ: เกณฑ์ตรวจ native

```gherkin
@FR-native-design-align @AC-native-design-small-window
Feature: อ่านและใช้ฟอร์มในหน้าต่างขั้นต่ำ
  Scenario: เปิด drawer และเนื้อหายาว
    Given GPUI หรือ egui ขนาดขั้นต่ำ 1180x680
    When เปิดรายละเอียดหรือแบบฟอร์มที่ยาวกว่าหน้าต่าง
    Then เลื่อนถึงค่าทั้งหมดและ action ได้โดยไม่บัง navigation
    And GPUI คืน monitor/position/size ที่จำไว้ โดยไม่บังคับจอ 2
```

## AC-desktop-route-loggedout

Feature: เปิดและเลือกหน้า · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-redirect; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-desktop-start-route @AC-desktop-route-loggedout
Feature: เปิดและเลือกหน้า
  Scenario: เปิดแอปโดยยังไม่เข้าบัญชี
    Given บัญชี active มีสถานะ LoggedOut
    When เปิด root route
    Then แสดงหน้า /login
```

## AC-desktop-route-locked

Feature: เปิดและเลือกหน้า · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-redirect; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-desktop-start-route @AC-desktop-route-locked
Feature: เปิดและเลือกหน้า
  Scenario: กลับมาเมื่อคลังล็อก
    Given บัญชี active มีสถานะ Locked และเคยมีกุญแจถอดรหัส
    When เปิด root route
    Then แสดงหน้า /lock โดยไม่แสดงรายการลับ
```

## AC-desktop-route-unlocked

Feature: เปิดและเลือกหน้า · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-redirect; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-desktop-start-route @AC-desktop-route-unlocked
Feature: เปิดและเลือกหน้า
  Scenario: เปิดคลังที่ปลดล็อก
    Given บัญชี active มีสถานะ Unlocked
    When เปิด root route
    Then แสดงหน้า /vault ของบัญชีนั้น
```

## AC-desktop-route-tde

Feature: เปิดและเลือกหน้า · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-redirect; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-desktop-start-route @AC-desktop-route-tde
Feature: เปิดและเลือกหน้า
  Scenario: บัญชีต้องเตรียมกุญแจครั้งแรก
    Given บัญชี Locked รองรับ TDE และยังไม่เคยมี user key
    When เปิด root route
    Then แสดง /login-initiated เพื่อเลือกวิธีถอดรหัส
```

## AC-auth-environment-change

เกณฑ์ native เพิ่มเติม: Tab เข้าถึง US/EU/Self-hosted และ Enter/Space เรียก
handler เดียวกับการคลิก; ระหว่าง worker หรือ saved-account mode เปลี่ยนไม่ได้.
Add account/เลือก server ที่อ่าน sign-in settings ไม่ได้ต้องมี notice และไม่
เขียนทับไฟล์เสียหรือ pending; การเลือก environment ด้วยตนเองยังใช้งานได้.
รอบนี้ตรวจ compile เท่านั้น ยังไม่รับรอง physical keyboard หรือ pixels.

Feature: เลือกเซิร์ฟเวอร์ · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-login; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-auth-environment-select @AC-auth-environment-change
Feature: เลือกเซิร์ฟเวอร์
  Scenario: เปลี่ยน region หลังกรอกอีเมล
    Given อยู่ขั้นกรอก master password และมี prelogin ของ region เดิม
    When เปลี่ยน environment
    Then ล้าง prelogin cache และโหลดข้อมูลของ environment ใหม่
```

## AC-auth-password-required

Feature: เข้าสู่ระบบด้วยรหัสผ่าน · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-login submit; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-auth-password-login @AC-auth-password-required
Feature: เข้าสู่ระบบด้วยรหัสผ่าน
  Scenario: กรอกข้อมูลไม่ครบ
    Given ยังไม่ได้กรอกอีเมลหรือ master password ที่จำเป็น
    When กดเข้าสู่ระบบ
    Then คงอยู่ใน flow Login และไม่เปิดคลัง
```

## AC-auth-password-wrong

Feature: เข้าสู่ระบบด้วยรหัสผ่าน · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-login handleSubmitError; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-auth-password-login @AC-auth-password-wrong
Feature: เข้าสู่ระบบด้วยรหัสผ่าน
  Scenario: รหัสผ่านไม่ถูกต้อง
    Given server ปฏิเสธ credential ของ environment ที่เลือก
    When กดเข้าสู่ระบบ
    Then แสดงข้อผิดพลาดและไม่ถือว่าเข้าสู่คลังสำเร็จ
```

## AC-auth-password-success

Feature: เข้าสู่ระบบด้วยรหัสผ่าน · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-login handleAuthResult; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-auth-password-login @AC-auth-password-success
Feature: เข้าสู่ระบบด้วยรหัสผ่าน
  Scenario: เข้าบัญชีสำเร็จโดยไม่มี challenge
    Given credential ถูกต้องและไม่มี policy บังคับเปลี่ยนรหัส
    When server ยืนยันและ login success handler ทำงานครบ
    Then เปิด /vault
```

## AC-auth-twofactor-required

Feature: ยืนยันเพิ่มเติม · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-login handleAuthResult; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-auth-challenge-complete @AC-auth-twofactor-required
Feature: ยืนยันเพิ่มเติม
  Scenario: บัญชีต้องยืนยันสองขั้นตอน
    Given auth result แจ้ง requiresTwoFactor
    When ส่ง master password สำเร็จ
    Then แสดง /2fa ก่อนเข้าคลัง
```

## AC-auth-new-device-required

Feature: ยืนยันเพิ่มเติม · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-login handleAuthResult; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-auth-challenge-complete @AC-auth-new-device-required
Feature: ยืนยันเพิ่มเติม
  Scenario: อุปกรณ์ใหม่ต้องยืนยัน
    Given auth result แจ้ง new-device verification
    When ส่ง credential สำเร็จ
    Then แสดง /device-verification ก่อนเข้าคลัง
```

## AC-auth-password-policy

Feature: เข้าสู่ระบบด้วยรหัสผ่าน · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-login, S-password-policy, S-password-change, N-password-policy, N-password-change; source/SDK และ fake HTTPS ยืนยัน restricted form/service และ key เดิม; live account/pixel/a11y ยังไม่รับรอง

```gherkin
@FR-auth-password-login @AC-auth-password-policy
Feature: เข้าสู่ระบบด้วยรหัสผ่าน
  Scenario: องค์กรบังคับเปลี่ยนรหัส
    Given Login สำเร็จแต่ policy ระบุให้เปลี่ยน master password
    When ประเมิน policy หลัง login
    Then แสดง /change-password
  Scenario: คง policy จากรอบ 2FA
    Given identity 2FA response ระบุ enforced policy ที่ password ไม่ผ่าน
    When ตรวจรหัสสำเร็จแล้ว final grant ไม่ส่ง policy หรือปิด enforce
    Then ยังต้องเปลี่ยน master password ก่อนเปิด vault
    And native ตรวจ token/key แล้วโหลดเฉพาะ profile/policy โดยไม่ hydrate หรือ cache vault
  Scenario: เปลี่ยนรหัสโดยรักษาข้อมูลเดิม
    Given อยู่ใน /change-password ด้วย restricted grant และ key เดิมที่ตรวจแล้ว
    When current proof ถูกต้องและ new/confirm/hint ผ่าน validation warnings และ applicable policy
    Then POST /accounts/password มี current hash และ new authenticationData/unlockData/hint
    And unlockData ห่อ user key เดิมด้วย token KDF และ salt ตาม PM31088 snapshot เดิม
    And สำเร็จแล้ว logout และล้างช่องรหัสพร้อม undo state
    And รหัสใหม่เปิดรายการเดิมได้ทั้ง online และ offline แต่รหัสเก่าใช้ไม่ได้
  Scenario: admin recovery update
    Given admin บังคับเปลี่ยนรหัสและ current proof ถูกต้อง
    When ยืนยันรหัสใหม่ที่ผ่าน applicable policy
    Then PUT /accounts/update-temp-password ส่ง new authenticationData/unlockData/hint โดยไม่มี current hash
    And รักษา user key เดิมแล้ว logout
  Scenario: กลับจากคำเตือน
    Given รหัสใหม่ weak หรือ exposed และแสดง warning
    When เลือก No
    Then กลับ Form โดยคง current/new/confirm/hint ไว้
    And Yes ยังต้องตรวจ policy และ current proof ก่อนส่ง update
  Scenario: cleanup หลัง update ล้มเหลว
    Given server รับ update สำเร็จแล้วแต่ลบ saved cache ไม่สำเร็จ
    When เลือก Finish signing out อีกครั้ง
    Then ทำเฉพาะ cleanup โดยไม่ส่งคำขอเปลี่ยนรหัสซ้ำ
    And ก่อน cleanup สำเร็จ marker ยังป้องกัน saved vault unlock
  Scenario: ปิดแอปก่อนเปลี่ยนรหัส
    Given มี saved cache เดิมและ online Login แจ้งว่าต้องเปลี่ยนรหัส
    When Cancel หรือเปิดแอปใหม่แล้วพยายาม offline unlock
    Then marker บังคับ online login เพื่อเปลี่ยนรหัสก่อนเข้า vault
    And Log out ลบ cache และ marker เฉพาะบัญชีนั้น
  Scenario: new-device ไม่ตัดสิน policy ล่วงหน้า
    Given new-device response มี policy data
    When ตรวจอุปกรณ์ก่อนรับ final grant
    Then ข้าม policy ใน new-device response ตาม source และตรวจ final/2FA response ที่เกี่ยวข้อง
  Scenario: ประเมินกติกาของ source
    Given valid MasterPasswordPolicy fields และ strength score
    When ตรวจ master password
    Then ใช้ UTF-16 length และ Unicode case-change
    And number ต้องเป็น ASCII digit และ special ต้องอยู่ใน !@#$%^&*
    And absent null และ BaseResponse spelling precedence ตรง source
    And malformed policy ถูกปฏิเสธโดยไม่กลายเป็น success
```

| หลักฐาน | ขอบเขต |
|---|---|
| checks/password-policy-20261207/source-result.json / source-cases.json | actual BaseResponse/model/combine/merge/evaluator methods 47 cases; collector ไม่ใช่ full Angular runtime |
| checks/password-policy-20261207/native-result.json / requests.json | 47 native differential และ 7 malformed cases; 13 public Desktop flows/49 fake HTTPS requests; denied ไม่ถึง Sync/cache, allowed 4 flows เปิดและ offline unlock ได้ |
| checks/password-change-20261207/core-result.json / requests.json | 160 actual SDK policy eligibility cases; 30 public Desktop flows/278 fake HTTPS requests; direct/2FA/admin/V2, salts/KDF, warnings/cancel/current/policy/HTTP/cleanup, marker restart และ new online/offline key round trips |
| checks/password-change-20261207/cache-compat.json | cache ก่อนมี normalization discriminator เปิดได้; wrong password และ authenticated metadata tamper/unknown ปฏิเสธ; ไม่มี eager rewrite |
| checks/password-change-20261207/native-ui-result.json / requests-ui.json | GPUI จริง 6 worker/controller flows บน isolated Windows desktop/profile; Weak warning No คง form, Logout dialog, wrong-current correction, Updated cleanup retry, wipe และเปลี่ยน input entities; 30 HTTPS requests; ไม่ใช่ physical/pixel audit |
| ยังขาด | live account/server, cross-platform locale, physical keyboard/pointer, pixel และ accessibility audit; ไม่รับรองทั้ง Feature จาก controller checks เท่านั้น |

## AC-auth-sso-callback

Feature: SSO และอุปกรณ์ที่เชื่อถือ · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-sso / N-sso; native ใช้ dev localhost path และแยก authenticated grant จาก vault unlock; packaged protocol/TDE/Key Connector/JIT และ live IdP ยังไม่รับรองทั้ง Feature

```gherkin
@FR-auth-alternative-login @AC-auth-sso-callback
Feature: SSO และอุปกรณ์ที่เชื่อถือ
  Scenario: เปิดบัญชีที่ enroll Key Connector แล้ว
    Given authenticated token มี keyConnectorOption และ hasMasterPassword=false พร้อม wrapped Key
    When SSO หรือ OTP สำเร็จ หรือคืน protected authenticated account
    Then GET user-keys จาก HTTPS connector URL ที่อยู่ใน grant ด้วย bearer เดิมโดยไม่ redirect
    And SDK ถอด user key เดิมแล้วตรวจ subject email profile และ account crypto ก่อน Sync
    And ไม่ถาม master password ไม่แลก token ใหม่ และไม่สร้าง offline password cache
  Scenario: Lock และกลับมาเชื่อม Key Connector
    Given connector proof ผ่านและ authenticated grant เก็บด้วย DPAPI สำเร็จ
    When Lock หรือปิดแล้วเปิดแอปใหม่
    Then ใช้ grant เดิมผ่าน refresh/profile guard แล้วเชื่อมออนไลน์ได้
    And หน้า Lock มี Unlock โดยไม่มีช่อง master password และไม่เปิดเองหลัง Lock
    And Sign out ล้าง authenticated grant และกุญแจ plaintext อยู่เฉพาะใน memory
  Scenario: connector error และ Cancel
    Given connector ตอบ 401 503 key ผิด หรือ response เกินขนาด
    When รับคำตอบหรือ Cancel ระหว่าง worker คืนสถานะ
    Then ไม่เปิดข้อมูลและไม่มีผล worker ภายหลังเปิด route คืนหลัง Cancel
    And connector 401 ไม่ล้าง identity grant แบบ identity-server 401
    And หน้า restoring มี focus/Cancel context และ cached account เดิมยังปลดล็อกด้วย password cache ได้
  Scenario: restore legacy account metadata
    Given record เดิมไม่มี encrypted PrivateKey แต่ authenticated profile มีให้
    When คืนบัญชีหลังตรวจ subject email และ wrapped key เดิม
    Then hydrate เฉพาะ encrypted metadata และตรวจ SDK account proof ตามเดิม
    And ไม่บันทึก plaintext connector key หรือ user key ลง checkpoint
  Scenario: ยืนยันโดเมนก่อนลงทะเบียนบัญชี Key Connector ใหม่
    Given authenticated grant มี keyConnectorOption hasMasterPassword=false และไม่มี wrapped Key หรือ account crypto
    When คืนสถานะ SSO
    Then แสดง Verify your organization/domain to log in พร้อม hostname ที่ผูกกับ grant
    And ถ้า lookup ชื่อองค์กรล้มเหลวให้แสดง domain-only ตามต้นแบบ
    And ยังไม่ส่ง bearer ไป connector จนกด Continue with log in
    And Do not continue ยกเลิก scoped SSO โดยไม่สร้างหรือส่งกุญแจ
  Scenario: ส่งกุญแจบัญชีใหม่ตาม V1/V2 และ feature flags
    Given ผู้ใช้ยืนยัน domain และ profile ยังเป็นบัญชีใหม่เดิม
    When อ่าน organization ID สำเร็จแล้วเริ่ม enrollment
    Then V1 สร้าง random password ผ่าน email salt/KDF แล้ว POST connector key
    And V2 สร้าง SDK account crypto แล้ว GET connector ก่อนเลือก PUT หรือ POST
    And ส่งเฉพาะ connector key ไป connector และส่ง wrapped/account keys ไป vault API ภายหลัง
    And invite flag เลือก legacy หรือ sso-jit-provision-finish โดย Desktop acceptOrganizationInvite=true
    And ตรวจ current profile/account crypto แล้ว Sync ก่อนเปิด vault และจำ grant สำหรับ Lock/reconnect
  Scenario: enrollment ส่งได้บางบริการหรือถูกยกเลิก
    Given connector หรือ vault ปฏิเสธ enrollment หรือ subject เปลี่ยน
    When รับผล worker
    Then ไม่เปิด vault และไม่อ้างว่ากู้คืน cross-service transaction ได้
    And ถ้า V2 connector หรือ vault ล้มเหลว ให้คง domain confirmation สำหรับ retry ตามต้นแบบ
    And retry ต้องตรวจว่า profile เดิมยังไม่มี account keys ก่อนสร้าง package ใหม่และเลือก PUT/POST อีกครั้ง
    And ถ้า vault รับ account keys แล้ว ต้องไม่สร้างกุญแจใหม่ทับบัญชีและให้ sign in again
    And V1 connector upload failure logout ตามต้นแบบ
    And Cancel ก่อน commit ไม่ส่งกุญแจ ส่วน Escape/Close หลัง commit ให้รอจนเสร็จ
  Scenario: บัญชี Key Connector ยังมี master password
    Given Login ด้วย SSO และองค์กรเปิด Key Connector โดยผู้ใช้ไม่ใช่ Admin Owner หรือ provider user และยังไม่ได้ใช้ connector
    When full Sync ก่อนเปิดหน้าถอด master password
    Then แสดงชื่อองค์กรและ hostname ของ connector ที่ตรวจจากบัญชีปัจจุบัน พร้อม Continue with log in และ Do not continue
    And ไม่ใช้เพียง hasMasterPassword หรือ token option ตัดสินว่าต้อง migrate
  Scenario: ย้ายการปลดล็อกโดยเก็บกุญแจ vault เดิม
    Given ผู้ใช้ยืนยันองค์กรและโดเมนสำหรับ migration
    When สร้างกุญแจ connector ใหม่แล้วห่อ encoded user key เดิมทั้ง V1 และ V2
    Then GET user-keys ที่อ่าน key เดิมสำเร็จใช้ PUT ส่วนอ่าน body ไม่ได้ HTTP หรือ transport error ใช้ POST
    And ส่ง wrapped key ไป accounts/key-connector/enroll หลัง connector รับกุญแจแล้ว โดยไม่สร้าง account crypto หรือ user key ใหม่
    And ก่อนส่งกุญแจให้ persistent online-unlock barrier กัน old password cache และหลังสำเร็จจึงล้าง master unlock data กับเปลี่ยน hasMasterPassword=false และ connector option
    And รายการเดิมยังถอดรหัสได้ ส่วน migration error ต้อง logout ตามต้นแบบและไม่อ้าง atomic rollback
  Scenario: ไม่ยอมรับ migration ขององค์กร
    Given อยู่หน้าถอด master password หลังตรวจองค์กร
    When กด Do not continue
    Then ถาม Leave organization ด้วย Leave now และ Cancel
    And Cancel ไม่เรียก leave ส่วน Leave now ต้อง POST organizations/{id}/leave แล้ว full Sync ก่อนกลับหน้าหลัก
    And ถ้า leave ล้มเหลวให้แจ้ง error และเปิดให้ลองอีกครั้ง
    And ถ้า server รับ leave แล้วแต่ Sync ล้มเหลว ให้ Finish syncing โดยไม่ POST leave ซ้ำ
  Scenario: ขอ admin approval หลัง SSO
    Given trusted-device options อนุญาต HasAdminApproval
    When เลือก Request admin approval
    Then ส่ง type 2 ไป admin-request ด้วย bearer ของบัญชีเดิม
    And แสดง Admin approval requested พร้อม Fingerprint phrase และไม่มี Resend
    And private request key เก็บด้วย DPAPI ผูก account server subject และ device
  Scenario: กลับมาใช้คำขอ admin ระยะยาว
    Given คำขอเดิมยัง pending แม้ผ่านมา 40 วัน
    When Back แล้วเลือก admin อีกครั้ง หรือปิดแล้วเริ่ม SSO ใหม่
    Then refetch ด้วย bearer และ derive fingerprint จาก local private key เดิม
    And ไม่สร้าง request ใหม่เมื่อคำขอยัง pending
    And Cancel Lock หรือ logout ไม่ลบคำขอตาม source clearOn ว่าง
  Scenario: ใช้คำขอที่ admin อนุมัติแล้วในการ Login ครั้งถัดไป
    Given มี protected admin request จากโปรเซสก่อนหน้า
    When SSO authentication สำเร็จและ refetch พบ approved original key
    Then ตรวจ subject profile account crypto และ Sync ก่อนเปิด vault เดิม
    And ลอง admin proof ก่อน device trust และไม่แลก token ใหม่
    And authenticated standard-device approval สำเร็จก็ล้าง admin request เก่าของบัญชีเดียวกันตาม source
    And consume คำขอครั้งเดียว โดย automatic SSO ล้างหลัง trust สำเร็จ
    And trust failure หรือ cleanup failure ไม่อ้างว่าเปิด vault สำเร็จ
  Scenario: admin request หาย ถูกปฏิเสธ หรือข้อมูลถูกเปลี่ยน
    Given request ID public key device หรือ subject ไม่ตรงกับ local context
    When รับ push แล้ว refetch
    Then ไม่เปิด vault และไม่ consume proof ที่ยังไม่ผ่านการตรวจ
    And เมื่อผู้ใช้เปิดหน้ารอและพบ 404 หรือ denied ให้ล้างคำขอเก่าและสร้างคำขอใหม่
    And protected storage ที่เสียหรือเขียนไม่ได้ต้องแจ้ง error และไม่ถือว่าเปิดสำเร็จ
  Scenario: ปิดขณะ automatic admin approval กำลัง enroll trust
    Given คืนสถานะ SSO แล้วเริ่ม trust PUT จาก approved admin proof
    When Windows ส่ง Close ระหว่าง commit
    Then กันการปิดและแสดงให้รอ account encryption update
    And Lock ยังล้างข้อมูลและผล worker ภายหลังไม่เปิด vault หรือ route คืน
  Scenario: เข้าสู่ระบบ SSO บน Desktop
    Given บัญชีและ environment ใช้ SSO
    When เริ่ม SSO
    Then ใช้ browser/callback ตาม platform ก่อนให้ flow auth ประมวลผล
  Scenario: callback ของ native development
    Given มี state/verifier เฉพาะ attempt และ localhost listener อายุห้านาที
    When browser ส่ง code และ state ที่ถูกต้องกลับมาพอร์ต 8065–8070
    Then แลก authorization_code ด้วย verifier และ redirect URI เดิม
    And browser ไม่ได้รับ master password หรือ verifier
    And listener ปิดก่อนแลก token และไม่รับ code ซ้ำ
  Scenario: browser ทดลอง connection แล้วปิด
    Given listener จอง localhost address ครบทั้ง IPv4/IPv6 บนพอร์ตเดียวกัน
    When connection ว่าง request ที่ยังไม่ครบ หรือ request ที่ method/host/state ไม่ถูกต้องเข้ามาก่อน callback จริง
    Then ยังรอ callback เดิม โดยไม่ทิ้ง attempt หรือสร้าง token/cache
    And ถ้า address ใดของพอร์ตถูกใช้อยู่ ให้ลองพอร์ตถัดไป
  Scenario: ยืนยันตัวตนแล้วแต่ยังไม่ได้ปลดล็อก
    Given SSO token ถูกต้องและ profile ระบุบัญชีที่มี master password
    When ยังไม่กรอกรหัสหรือ proof ถอดรหัสไม่ผ่าน
    Then ไม่เปิดรายการใน vault และไม่เขียน account cache
    And ใช้ authenticated profile email แทนการเชื่อ email ที่กรอกก่อน SSO
  Scenario: ปลดล็อกบัญชีเดิมหลัง SSO
    Given master-password proof และ V2 state ที่มีอยู่ตรวจผ่าน
    When Session Sync และ cache commit สำเร็จ
    Then เปิดรายการเดิมได้และ cached unlock ใช้รหัสที่ถูกต้องได้
    And ไม่สร้าง user key ใหม่และไม่เริ่ม password-grant Login แทน SSO
    And เวลาหมดอายุของ grant ไม่เริ่มนับใหม่ตอนกรอกรหัส
  Scenario: SSO ต้องตรวจ OTP
    Given server แจ้ง Authenticator Email หรือ YubiKey OTP
    When ตรวจ code หรือเปลี่ยนวิธีที่ server อนุญาต
    Then ส่ง authorization_code เดิมพร้อม two-factor fields
    And Email ใช้ ssoEmail2FaSessionToken โดยไม่มี masterPasswordHash
    And challenge ซ้ำยังคงวิธีที่เลือกและไม่ส่ง Email ซ้ำโดยไม่จำเป็น
  Scenario: SSO ต้องใช้วิธีปลดล็อกอื่น
    Given token ระบุ device approval Key Connector ที่ยังไม่ enroll หรือยังต้องตั้ง master password
    When แสดงสถานะหลัง browser authentication
    Then แยก requirement ตามข้อมูลจริงและไม่แสดงว่าปลดล็อก vault แล้ว
  Scenario: บัญชี TDE ใหม่ยังไม่เคยสร้าง crypto
    Given authenticated SSO ไม่มี master password หรือ admin approval และไม่มี Key PrivateKey AccountKeys เดิม
    When โหลดองค์กร auto-enroll แล้วแสดง Logged in! พร้อม Remember this device และ Continue
    Then Continue สร้าง V2 keys, recovery wrapping และ device key โดยไม่ขอ master password
    And flag เดิมส่ง account keys แล้ว recovery PUT และ optional device PUT; flag ใหม่ใช้ trusted-device finish POST เดียว
    And Remember=false ไม่ส่ง deviceKeys แต่ source ยังเก็บ device key ที่ SDK คืนมา และปิด shared-unlock participation
    And เขียน host V2/device state และ Unlock หลังทุกคำขอสำเร็จเท่านั้น; partial write ต้องไม่สร้าง keys ทับบัญชีเดิม
  Scenario: Shared unlock เคารพบัญชีและการอนุญาต
    Given feature flag เปิดและ account destinations ถูกกำหนดก่อน peer announcement
    When แชร์สถานะผ่าน encrypted IPC
    Then Desktop ติดต่อ Browser เท่านั้น และ extension ต้องยินยอมก่อนแชร์กับ Desktop
    And ไม่รับหรือส่ง key ของบัญชีที่ไม่ได้ Login, source web URL ไม่ตรง หรือ TDE ที่ไม่จำอุปกรณ์
    And ใช้ source Noise protocol กับ V1/V2 user key, ทิ้ง replay/tampered frames ก่อนถึง shared-key driver และ re-handshake เมื่อ peer สูญเสีย session
    And แยก Main/Renderer SDK client; เฉพาะ Main resolve browser group โดยไม่รวม CLI และ source ของข้อความต้องมาจาก connection ไม่ใช่ payload/originalSource
    And malformed/oversized message และ subscriber lag ต้องรายงานแบบ recoverable; เมื่อปิด host ต้องปลุก receiver ที่ค้างและคืน pipe ได้แม้ยังถือ client clone
    And settings ของ sharing และ lastManualLock คงข้าม Lock/reload แต่ล้างเมื่อ Logout
    And Remember choice ถูกบันทึกเมื่อกด Continue/device approval/admin approval/master-password alternative; unchecked ปิด sharing และล้าง allow-desktop แต่ checked ไม่เพิ่ม allow-desktop
    And settings และ timestamp ผูก canonical server/email/subject; record เสียหรือมี pending write ต้องรายงานก่อนส่งคำขอ ไม่เขียนทับไฟล์เดิม
    And logout ล้างเฉพาะ sharing state ของบัญชีนั้นและคง DPAPI device key; ถ้าล้างไม่สำเร็จต้องเก็บ route สำหรับ retry
    And หากเปิดจาก encrypted snapshot ต้องตรวจ server/email/UUID และ AEAD พร้อม signed account crypto และ password-change barrier; first-login bootstrap ต้องใช้ authenticated grant/profile และตรวจ key/Sync/trust ก่อนเปิดข้อมูล
    And v1 อัปเกรดหลัง password proof และ restore สำเร็จเท่านั้น พร้อมเก็บ encrypted backup เดิม; backup ขัดกันหรือ pending write ต้องไม่ทำลายไฟล์เดิม
    And ไม่มี master password ต้องไม่สร้าง password/cache proof ใหม่ และเลือก snapshot จาก verified signed security version ก่อน Sync time
    And identity ของ SSO เก็บหลังตรวจ authenticated profile ได้ก่อนเปิด vault แต่ key ต้องตรวจ fresh profile/account crypto/full Sync และ policy ก่อนสร้าง snapshot หรือ commit
    And existing offline snapshot ที่เสียต้องรายงานและคง bytes เดิม ไม่เลือก network bootstrap เป็น fallback; authenticated SSO route ที่ยัง pending ใช้ grant สดโดยตรง
    And logged-in UUID/server/device และ web-vault URL ต้องมาจาก authenticated grant/profile หรือ protected context ที่เคยตรวจแล้ว ไม่ใช่ plaintext cache header; cached unlock ต้องไม่สร้าง identity ที่ไม่มีเดิม
    And participation อ่าน settings/password-change barrier/TDE proof จริงใหม่ทุกครั้ง; Lock คง context และ Logout ล้างเฉพาะบัญชี พร้อมเก็บ route สำหรับ retry เมื่อล้างไม่สำเร็จ
    And คำสั่งที่ค้างจาก account generation เดิมหรือถูกยกเลิกต้องไม่เปิดคลังหลังเปลี่ยนบัญชี และต้องตรวจ identity/permission ซ้ำก่อน commit
    And GPUI ต้อง suspend คำสั่งค้างก่อนเริ่ม Login/job/เปลี่ยนบัญชี และใช้ live config แทนการเปิดสิทธิ์จาก flag เก่าที่เก็บไว้เพียงอย่างเดียว
    And local Unlock ส่ง key จาก Session จริง; received Unlock/Lock ไม่ส่ง manual event ซ้ำ และ received Lock ล้าง sensitive UI/dialog แม้เปิดหน้าต่างย่อยอยู่
    And หลัง shared bootstrap บัญชีที่มี password cache ต้องยังมี offline unlock ส่วนบัญชีไม่มี master password ต้องไม่สร้าง password cache และใช้ authenticated online route ตามจริง
    And suppression มี deadline แยกจาก user activity; config/Storage failure แสดง sharing notice โดยไม่ทับ vault-operation error และปิด runtime แล้ว controller เก่าหรือ pipe ค้างต้องใช้ต่อไม่ได้
    And SDK callback ที่บันทึกหรืออ่าน timestamp ไม่สำเร็จต้องหยุดแชร์และรายงาน Storage; ไม่ใช้ timestamp เก่าจาก pending write หรือแสดงว่า Lock สำเร็จทั้งที่ยังไม่ได้ Lock
    And ข้อมูล sharing ที่เสียของบัญชีหนึ่ง หรือ UUID ที่ซ้ำกันหลาย server ต้องปิดแชร์เฉพาะบัญชีนั้นและแจ้งชื่อบัญชี; Lock ระหว่างนั้นยังต้องบันทึก timestamp
  Scenario: Shared unlock ไม่ทำให้สถานะเก่าปลดล็อกหลัง Reload
    Given peer มี unlocked state เก่ากว่า timestamp ของ Lock ที่บันทึกไว้
    When client เปิดใหม่หรือรับ peer state ที่ timestamp เท่ากัน
    Then สถานะเก่าต้องไม่เปิด vault และ timestamp เท่ากันเลือก Locked
    And ต้องเก็บ timestamp ก่อนเรียก Lock และไม่ส่ง manual event ซ้ำจาก shared Lock/Unlock
  Scenario: Native messaging แยก connection และปิดได้แม้ browser ยังเปิด stdin
    Given Windows pipe มี protected DACL เฉพาะ current user และ proxy ส่ง announcement ก่อนข้อมูล
    And host รับเฉพาะ client ที่รันจาก harbor-vault-proxy.exe ข้างตัวแอป; ไม่ใช่การป้องกันโปรแกรมอันตรายของผู้ใช้เดียวกัน ซึ่งเปิด proxy เองได้
    And startup worker สร้าง Chrome/Firefox stdio manifests จาก proxy ที่มีจริง พร้อม source host name และ release allowlists โดยไม่บล็อกหน้าจอ
    And ตรวจ user/machine และ 32/64 registry views ก่อนเผยแพร่; ถ้ามี owner อื่นต้องคง registration เดิม และไฟล์ที่เสีย/ถูกแก้/pending ต้องไม่ถูกทิ้ง
    And registration ล้มเหลวต้องรายงานผ่าน browser notice แยกจาก shared/vault errors พร้อมคง valid manifest เพื่อ retry; proxy หายต้องไม่เริ่ม registry IO
    When ส่ง frame ไม่เกิน 1 MiB หรือมี partial header/body ระหว่าง host ตอบกลับ
    Then ใช้ connection ID ที่ host กำหนดและคงข้อมูลที่อ่านค้างไว้จน frame ครบ
    And targeted reply ต้องไม่ถึง connection อื่น และ message body เปลี่ยน role หรือ sender ID ไม่ได้
    And malformed client ต้องไม่ทำให้ listener หยุด; ปิด host แล้ว proxy ส่ง disconnected และออกโดยไม่รอ browser ปิด stdin
  Scenario: ตั้งรหัสเริ่มต้นของบัญชี SSO JIT ใหม่
    Given SSO มี force reason เป็นบัญชี JIT ใหม่และยังไม่มี account keys เดิม
    When full Sync แล้วโหลดองค์กร auto-enroll และ master-password policy ก่อนรับฟอร์ม
    Then แสดง Join organization พร้อมรหัส ยืนยัน hint strength และ breach check ตามต้นแบบ
    And ใช้ SDK สร้าง V2 keys และ KDF ตาม API environment ไม่ใช้ helper default ของ Rust แทนต้นฉบับโดยไม่ตรวจ
    And invite flag เลือก accounts/set-password หรือ sso-jit-provision-finish/password โดยยังส่ง recovery PUT แยกเมื่อ auto-enroll เป็น true
    And หลังทั้งสองคำขอสำเร็จจึงเขียน V2 state master unlock KDF และเปิด Session ที่ตรวจ crypto แล้ว
    And ถ้า recovery ล้มหลัง server รับ password keys ต้องแจ้ง partial failure และไม่สร้าง keys ใหม่ทับเมื่อ retry
    And ตรวจ profile subject และสถานะ master password ซ้ำหลังสร้าง crypto ก่อนส่งคำขอ; หากเปลี่ยนต้องหยุดก่อนเขียน
  Scenario: บัญชี TDE เดิมต้องตั้งรหัสเพราะได้สิทธิ์ account recovery
    Given ไม่มี master password และ trusted-device options กำหนดให้ตั้งรหัสพร้อมมี user key เดิมที่ถอดได้
    When ผู้ใช้ส่งรหัสเริ่มต้นที่ผ่าน policy
    Then ห่อ user key เดิมและส่ง legacy set-password request ที่ keys=null
    And หลัง server รับแล้วจึงอัปเดต master unlock options และ KDF ก่อน optional recovery enrollment ตามลำดับต้นแบบ
    And ต้องพิสูจน์ user key เดิมผ่าน trusted device หรือ approval ก่อนเข้าฟอร์ม และโหลด organization public key หลัง password write ก่อน recovery PUT
    And ไม่เปลี่ยน user key หรือสร้าง key pair ใหม่แทนบัญชีเดิม
  Scenario: องค์กรปิด TDE บนอุปกรณ์ที่เชื่อถือ
    Given source reason เป็น TDE offboarding และเข้าถึง user key เดิมได้
    When โหลด policy ของบัญชีและตั้งรหัสใหม่
    Then ใช้ modern authenticationData unlockData และ hint ห่อ key เดิมผ่าน offboarding endpoint
    And สำเร็จแล้ว clear force reason และ logout ก่อนกลับหน้าเริ่มต้น
  Scenario: องค์กรปิด TDE บนอุปกรณ์ที่ไม่เชื่อถือ
    Given ไม่มี master password หรือ alternative unlock มี encrypted private key เดิม แต่ไม่มี decrypted user key
    When เปิด restricted initial-password route
    Then แสดง Unable to complete log in และให้ใช้อุปกรณ์ที่เชื่อถือหรือขอ admin กำหนดรหัส
    And มี Log out ที่ถามยืนยัน โดยไม่แสดงฟอร์มสร้างกุญแจหรือเปิด vault
  Scenario: บัญชี TDE มี master password เป็นทางเลือก
    Given authenticated token มี trustedDeviceOption และ hasMasterPassword เป็น true
    When แสดง Device approval
    Then มีปุ่ม Use master password ตามต้นแบบโดยไม่ข้ามไปถามรหัสทันที
    And กดปุ่มแล้วจึงแสดงช่องรหัสว่าง โดยยังไม่เปิดรายการหรือสร้าง cache
    And รหัสผิดแก้ไขได้โดยไม่ต่ออายุ grant และรหัสถูกต้องเปิด key และรายการเดิม
    And บัญชีไม่มีรหัสหรือ session ถูกยกเลิกเลือกทางนี้ไม่ได้
    And bearer หมดอายุอย่างเดียวยังเลือก master password ได้ โดย refresh/profile ก่อน Unlock
  Scenario: ยกเลิก SSO ก่อน commit
    Given worker กำลังเริ่ม SSO รอ callback หรือรับ token
    When เลือก Cancel หรือ Escape
    Then ล้างช่องรหัสและทิ้ง listener/grant ของ attempt นั้น
    And late result ไม่คืนหน้า SSO หรือเปิด vault
  Scenario: ปิดแล้วกลับมาบัญชี SSO ที่ยังล็อกบน Windows
    Given SSO grant ตรวจ identity แล้วแต่ยังไม่มี master-password proof
    When ปิดหน้าต่างตามปกติแล้วเปิด process ใหม่ภายใน expiry เดิม
    Then discover เฉพาะ metadata และ worker เปิด DPAPI record ที่ผูก account/server/device
    And ตรวจ authenticated profile อีกครั้งก่อนคืน locked route กับช่องรหัสว่างที่ focus
    And ไม่มีรายการ user key ที่ถอดแล้ว หรือ account cache ก่อนตรวจ master password
  Scenario: ข้อมูลที่เก็บเพื่อกลับมาหน้าปลดล็อก
    Given validated grant มี encrypted wrapping metadata และ feature snapshot
    When checkpoint สำเร็จ
    Then เก็บ deadline เดิมใน DPAPI ciphertext แยกจาก offline vault cache
    And ไม่ serialize callback code verifier OTP password raw user key หรือ remembered 2FA proof
    And old remembered-device DPAPI records ยังเปิดได้โดยไม่แปลงข้อมูล
  Scenario: ปฏิเสธ grant ที่ไม่ถูกต้องเมื่อกลับเข้าแอป
    Given record ถูกแก้ไข เกินขนาด version ผิด หรือ binding ไม่ตรง
    When พยายาม restore
    Then แจ้งข้อผิดพลาดโดยไม่เปิด vault หรือเปลี่ยน cache
    And profile subject email หรือ advertised keys ที่เปลี่ยนต้อง sign-in ใหม่
    And profile 401 หรือ 403 ลบเฉพาะ auth-only record ของบัญชีนั้น
  Scenario: ตรวจ reset ปัจจุบันก่อนเปิดคลัง
    Given persisted grant เดิมไม่มี admin reset แต่ profile ปัจจุบันแจ้ง reset
    When resume และ master-password proof ผ่าน
    Then เข้าหน้า restricted password change โดยไม่ hydrate หรือ cache items
    And logout ล้าง scoped auth-only record และ saved-vault barrier ตาม flow เดิม
  Scenario: แยก Cancel และการเปิด vault สำเร็จจากการปิดหน้าต่าง
    Given locked SSO grant มี checkpoint
    When Cancel Escape หรือ Lock ก่อน commit แม้ worker เพิ่งเขียน record
    Then ทิ้ง grant และลบ scoped checkpoint โดย late result ไม่คืน route
    When master proof Sync และ cache commit สำเร็จ
    Then เปิด key และรายการเดิม ลบ checkpoint และใช้ offline cache เดิมได้
  Scenario: เขียน checkpoint ไม่สำเร็จ
    Given storage ใช้งานไม่ได้
    When validated grant พยายาม checkpoint
    Then แจ้งการบันทึกล้มเหลวและเก็บไฟล์เดิม โดย pending file ที่ค้างอยู่ไม่ขวางการบันทึกครั้งต่อไป
    And grant ใน memory ยังต้องตรวจ master proof ไม่แสดงว่าเปิด vault แล้ว
  Scenario Outline: คืนบัญชี SSO หลัง access token ใกล้หมดหรือหมดอายุ
    Given DPAPI record ตรวจ binding แล้วและมี refresh token
    When เหลือเวลา <remaining> วินาทีตอน restore
    Then เรียก refresh <refresh> ก่อน authenticated profile
    And ยังไม่เปิดรายการก่อน master proof Sync และ cache commit

    Examples:
      | remaining | refresh |
      | 3600 | ไม่เรียกและไม่เปลี่ยน deadline เดิม |
      | 240 | เรียกด้วย refresh_token/client_id/grant_type และ Device-Type |
      | -20 | เรียกโดยไม่เริ่ม browser/password Login ใหม่ |
  Scenario: เก็บ rotated token ก่อน profile ล้มเหลว
    Given refresh สำเร็จและ server เปลี่ยน refresh token
    When profile request ได้ transient error แล้วเปิดบัญชีอีกครั้ง
    Then ใช้ DPAPI record ใหม่โดยไม่ส่ง refresh token เก่าซ้ำ
    And encrypted key KDF options features และ subject เดิมไม่เปลี่ยนตาม extra refresh fields
    And ถ้า response ไม่ให้ refresh token ใหม่ ให้คง token เดิม
    And missing expires_in ใช้ exp เฉพาะ timer ไม่ใช้ JWT claims เป็นหลักฐาน identity
  Scenario: แยก invalid grant จาก transient refresh failure
    Given มี auth-only record และ saved cache ของบัญชีเดียวกัน
    When refresh ได้ 400 invalid_grant
    Then sign out และลบ auth-only record กับ saved cache เฉพาะบัญชีนั้น
    And cached unlock ของบัญชีนั้นใช้ไม่ได้ โดยบัญชีอื่นและ remembered 2FA proof ยังอยู่
    When network JSON หรือ HTTP อื่นล้มเหลว
    Then แสดงข้อผิดพลาด เก็บ previous record และไม่เปิด vault
  Scenario: Cancel และ checkpoint failure ระหว่าง refresh
    Given refresh worker อาจรับ token หรือเขียน rotated checkpoint แล้ว
    When Cancel หรือ Lock ก่อนเปิด vault
    Then ลบ scoped checkpoint และไม่คืน route จาก late result
    When บันทึก rotated token ไม่สำเร็จ
    Then เก็บไฟล์เดิมและแจ้งว่าไม่สามารถจำ session ใหม่
    And ไม่อ้างว่า rotation ถูกย้อนกลับหรือรายการเปิดสำเร็จ
  Scenario: access token หมดอายุขณะค้างหน้าปลดล็อก
    Given authenticated locked account ยังมี refresh token แต่ bearer หมดอายุ
    When แสดงหน้าเดิมและกด Unlock
    Then หน้ายังคงอยู่และ worker refresh/profile ก่อน master proof
    And รหัสผิดแก้ไขได้โดยไม่ต่อ deadline เองหรือเปิดรายการก่อน proof
    And browser กับ OTP challenge ยังคงหมดอายุในห้านาที
  Scenario: failed profile ต้องตรวจซ้ำหลังหมุน token
    Given refresh สำเร็จแต่ profile ล้มเหลวหรือ subject/key ไม่ตรง
    When กด Unlock ซ้ำ
    Then ใช้ token ใหม่และเรียก profile ซ้ำ โดยไม่ใช้ refresh token เก่าซ้ำ
    And ถ้า profile ยังผิด ต้องไม่เรียก Sync หรือสร้าง cache
    And ล้าง pending check เฉพาะเมื่อ identity/key/reset guards ผ่านทั้งหมด
  Scenario: เขียน rotated checkpoint ไม่สำเร็จแต่ยังคง token ใน memory
    Given storage เขียนไม่ได้
    When refresh ได้ token ใหม่แต่ save ล้มเหลว
    Then รายงานข้อผิดพลาดและคง token ใหม่ใน memory กับ pending profile check
    And retry ใน process เดิมตรวจ profile และ master proof ด้วย token ใหม่ได้
    And ไม่อ้างว่า rotated token ถูกบันทึกสำเร็จสำหรับ close/restart
  Scenario: current profile ยกเลิกสิทธิ์ของบัญชี SSO
    Given restore หรือ Unlock กำลัง revalidate ด้วย bearer
    When profile ตอบ 401 หรือ 403
    Then ใช้ scoped sign-out cleanup เดียวกับ invalid_grant
    And ลบ saved cache กับ auth-only record เฉพาะบัญชีนี้โดยคงบัญชีอื่น
    And GPUI ใช้ clear_passwords กลับหน้า Credentials ด้วยช่องรหัสว่าง
  Scenario: refresh คง remembered-device proof ก่อน commit
    Given grant ใน memory มี proof จาก SSO response เดิม
    When refresh ตอบ extra TwoFactorToken หรือผู้ใช้ลองรหัสผิดก่อนแก้ถูก
    Then ไม่แทน proof เดิมและไม่ persist proof ลง auth-only checkpoint
    And บันทึก proof เดิมด้วย DPAPI หลัง master proof Sync และ cache commit เท่านั้น
```

| หลักฐาน SSO | ขอบเขต |
|---|---|
| checks/sso-flow-20261207/source-hashes.json / requests-final.json | actual TS SsoUrlService / TokenRequest / SsoTokenRequest; verifier hash/redirect/device/form เทียบใน HTTPS fixture; ไม่ใช่ full Angular/IdP runtime |
| checks/sso-flow-20261207/core-result.json / core-run.log | 31 public Desktop flows รวม legacy/V2/OTP/remembered scope, authenticated email, admin route, wrong proof, malformed/expired responses, cancellation และ new online/offline cache; remaining-lifetime method ผ่านสอง cases |
| checks/sso-flow-20261207/callback-result.json / bind-behavior.json / preconnect-before.json | callback parser/expiry/port ownership และ before-fix reproduction ของ address-family fallback กับ empty preconnection |
| checks/sso-flow-20261207/native-ui-result.json | native worker/controller/action checks บน owned isolated Windows desktop; programmatic action ไม่ใช่ physical keyboard/pointer หรือ pixel/a11y |
| checks/tde-choice-20261207/result.json | source route/capability vectors และ Desktop choice/proof/cache จาก owned authenticated-grant seed; ไม่ใช่ browser authentication หรือ native UI runtime evidence |
| checks/sso-restart-20261207/result.json / native-result.json | 21 cross-process cases และ 4 actual GPUI constructor/discovery/workers/WM_CLOSE flows; original grant seed; 20 fake HTTPS GETs; old DPAPI compatible; physical input/live IdP/pixel/a11y ยังไม่รับรอง |
| checks/sso-refresh-20261207/result.json / source-result.json | 26 cross-process cases รวม V2 และ actual TS request/model/threshold methods; rotated checkpoint, profile retry, invalid_grant scoped cache cleanup, storage failure และ synchronized Cancel; native proof แยกใน VERIFICATION.md |
| checks/sso-wait-20261207/result.json / native-result.json / source-result.json | 25 Desktop cases, 7 actual GPUI worker/action/WM_CLOSE flows และ 6 actual TS 401/403 cases; injected Instant/UTC/sealed deadlines; legacy/V2 original-key/cache, retained factor, failed profile retry, scoped cleanup และ Cancel; ไม่ใช่ real idle/live IdP/physical/pixel/a11y proof |
| ยังขาด | packaged OS protocol, TDE/Key Connector enrollment/migration, automatic discovery/RequireSso cache, org vault, live IdP/account, cross-platform และ visual/a11y |

## AC-auth-device-approval

Feature: SSO และอุปกรณ์ที่เชื่อถือ · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-login startAuthRequestLogin, S-routes; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-auth-alternative-login @AC-auth-device-approval
Feature: SSO และอุปกรณ์ที่เชื่อถือ
  Scenario: ขอ admin approval หลัง SSO
    Given trusted-device options อนุญาต HasAdminApproval
    When เลือก Request admin approval
    Then ส่ง type 2 ไป admin-request ด้วย bearer ของบัญชีเดิม
    And แสดง Admin approval requested พร้อม Fingerprint phrase และไม่มี Resend
    And private request key เก็บด้วย DPAPI ผูก account server subject และ device
  Scenario: กลับมาใช้คำขอ admin ระยะยาว
    Given คำขอเดิมยัง pending แม้ผ่านมา 40 วัน
    When Back แล้วเลือก admin อีกครั้ง หรือปิดแล้วเริ่ม SSO ใหม่
    Then refetch ด้วย bearer และ derive fingerprint จาก local private key เดิม
    And ไม่สร้าง request ใหม่เมื่อคำขอยัง pending
    And Cancel Lock หรือ logout ไม่ลบคำขอตาม source clearOn ว่าง
  Scenario: ใช้คำขอที่ admin อนุมัติแล้วในการ Login ครั้งถัดไป
    Given มี protected admin request จากโปรเซสก่อนหน้า
    When SSO authentication สำเร็จและ refetch พบ approved original key
    Then ตรวจ subject profile account crypto และ Sync ก่อนเปิด vault เดิม
    And ลอง admin proof ก่อน device trust และไม่แลก token ใหม่
    And consume คำขอครั้งเดียว โดย automatic SSO ล้างหลัง trust สำเร็จ
    And trust failure หรือ cleanup failure ไม่อ้างว่าเปิด vault สำเร็จ
  Scenario: admin request หาย ถูกปฏิเสธ หรือข้อมูลถูกเปลี่ยน
    Given request ID public key device หรือ subject ไม่ตรงกับ local context
    When รับ push แล้ว refetch
    Then ไม่เปิด vault และไม่ consume proof ที่ยังไม่ผ่านการตรวจ
    And เมื่อผู้ใช้เปิดหน้ารอและพบ 404 หรือ denied ให้ล้างคำขอเก่าและสร้างคำขอใหม่
    And protected storage ที่เสียหรือเขียนไม่ได้ต้องแจ้ง error และไม่ถือว่าเปิดสำเร็จ
  Scenario: ปิดขณะ automatic admin approval กำลัง enroll trust
    Given คืนสถานะ SSO แล้วเริ่ม trust PUT จาก approved admin proof
    When Windows ส่ง Close ระหว่าง commit
    Then กันการปิดและแสดงให้รอ device trust update
    And Lock ยังล้างข้อมูลและผล worker ภายหลังไม่เปิด vault หรือ route คืน
  Scenario: ขออนุมัติหลัง SSO authentication สำเร็จ
    Given authenticated decryption options อนุญาต approval จากอุปกรณ์อื่น
    When เลือก Approve from another device
    Then ส่ง standard type 0 เช่น source โดยไม่ใช้ known-device gate ของ password Login
    And push ที่ตรง ID ทำให้ GET auth-requests ด้วย bearer โดยไม่มี accessCode query
    And ตรวจ profile subject และ original user key ก่อนเปิดโดยไม่แลก login token ใหม่
    And Back ทิ้ง private context แต่คง SSO grant และกลับ Device approval required
  Scenario: จำอุปกรณ์ Windows หลังเปิด vault สำเร็จ
    Given Remember this device เริ่มเป็น true และ user key ผ่านการตรวจแล้ว
    When ส่ง SDK encryptedUserKey encryptedPublicKey encryptedPrivateKey สำเร็จ
    Then บันทึก device key ด้วย DPAPI ผูก canonical account server subject และ device
    And Lock และ Sign out ไม่ลบ device key ตาม source clearOn ว่าง
    And SSO ในโปรเซสใหม่ใช้ wrapping จาก server กับกุญแจนี้ก่อน Sync ข้อมูลเดิม
    And Not this device ไม่ enroll และไม่บันทึก user key แทน offline password proof
  Scenario: server รับ trust แต่บันทึกลงเครื่องไม่สำเร็จ
    Given trust PUT ผ่านแล้วแต่ local protected storage เขียนไม่ได้
    When Continue unlocking หลังแก้ storage
    Then เก็บ package เดิมใน memory และ retry storage โดยไม่ส่ง PUT ซ้ำ
    And ระหว่าง trust commit กัน Windows Close พร้อมข้อความให้รอ
    And Lock หรือ Cancel ไม่ให้ผล worker ภายหลังเปิดข้อมูลคืน
  Scenario: ข้อมูล device trust ใช้ไม่ได้
    Given local device key มีอยู่แต่ server ไม่ส่ง trusted wrapping
    When กลับเข้า authenticated SSO
    Then แจ้ง lost-trust และกลับ options โดยยังเก็บ device key เดิม
    When wrapping มีแต่ถอดด้วย local key ไม่ผ่าน
    Then ลบ local proof และกลับ options โดยไม่เปิด vault
    And offboarding หรือ required password setup ไม่ข้ามไปเปิดด้วย device approval
  Scenario: ขอ Login จากอุปกรณ์อื่น
    Given email และ environment ปัจจุบันผ่าน known-device gate
    And บัญชีเลือกวิธี Login with device
    When ส่งคำขออนุมัติ
    Then ส่ง standard type 0 พร้อม Device-Identifier และสร้าง RSA SPKI/accessCode ใน memory
    And แสดง fingerprint ที่ derive จาก public key เดิมกับ email เพื่อเทียบกับอีกอุปกรณ์
  Scenario: รับการอนุมัติและเปิด vault เดิม
    Given กำลังรอ anonymous SignalR MessagePack ของ request เดิม
    When ได้ AuthRequestResponseRecieved type 16 ที่ตรง request ID
    Then refetch response ด้วย secret accessCode โดยไม่มี bearer
    And ตรวจ request ID key device time แล้วใช้ SDK ถอด user key เดิม
    And password grant ส่ง accessCode กับ authRequest ID และทำ supported OTP เมื่อจำเป็น
    And ตรวจ authenticated profile กับ private-key state ก่อน Sync และ cache commit
  Scenario: เปลี่ยนคำขอหรือกลับหน้า Login
    Given มีคำขอที่ยังไม่หมดอายุ
    When กด Resend หลัง 12 วินาที
    Then เปลี่ยน request key accessCode และ fingerprint พร้อมหยุด transport เก่า
    When กลับ View all log in options แล้วกลับมาด้วยบัญชีและ environment เดิม
    Then หยุด transport และทิ้ง private key/accessCode เดิมเมื่อออกจากหน้ารอ
    And สร้าง request กับ fingerprint ใหม่ตาม Desktop NoopViewCacheService
    And คำขอที่ทิ้งแล้วไม่ทำให้ Login form ใหม่หมดเวลา
  Scenario: key ผิดหรือยกเลิก
    Given คำตอบมี foreign request key หรือ authenticated profile ไม่ตรง
    When พยายามเปิด vault หรือ Cancel ก่อน commit
    Then ไม่เปิดข้อมูลและไม่ทับ saved cache ด้วยคำตอบที่ไม่ผ่าน
    And late result ไม่คืนหน้ารอหรือเปิด vault
  Scenario: offline unlock หลัง device login
    Given approved key ผ่านการตรวจและ server มี master-password wrapping
    When บันทึก cache หลัง Sync สำเร็จแล้ว Lock
    Then cache v2 เปิดได้ด้วย master proof ที่ unwrap user key เดิมก่อนตรวจ payload
    And wrong password หรือ metadata ที่ถูกแก้ไขต้องไม่เปิด cache
    And v1 ยังอ่านได้โดยไม่มี eager migration และ reader เก่าปฏิเสธ v2
  Scenario: บัญชีไม่มี offline master proof
    Given approved key ผ่านการตรวจแต่ server ไม่มี password wrapping
    When เปิด vault ด้วย device login
    Then แจ้ง online-only และไม่สร้าง offline cache
  Scenario: อุปกรณ์ที่เปิด vault แล้วตรวจคำขอ
    Given มี server vault ที่ unlock และมี standard login request ที่ยังไม่หมดอายุ
    When เปิด Security และเลือก Review login requests
    Then แสดงคำขอล่าสุดและ fingerprint ที่ derive จาก public key ของ snapshot กับ email บัญชี
    And แสดง device location time พร้อม Confirm access และ Deny access
  Scenario: อนุมัติหรือปฏิเสธคำขอ
    Given เจ้าของบัญชีตรวจ fingerprint บนอุปกรณ์ที่ขอแล้ว
    When เลือก Confirm access หรือ Deny access
    Then refetch ตรวจ expiry และ answered status ก่อน PUT
    And public key บัญชีและ environment ต้องตรงกับ snapshot ที่ตรวจแล้ว
    And ใช้ SDK ห่อ user key เดิมและส่ง requestApproved ตามปุ่มโดยไม่มี plaintext key หรือ masterPasswordHash
    And consume review ก่อนตอบ กรณีผลลัพธ์ไม่แน่นอนต้องโหลดตรวจใหม่
  Scenario: ยกเลิกก่อนตอบคำขอ
    Given คำขอยังอยู่ระหว่างตรวจสถานะก่อน PUT
    When ปิด dialog หรือ Lock ก่อน commit
    Then ไม่ส่ง PUT และทิ้ง review โดย late result ไม่เปิด dialog คืน
    And สถานะระบุ Login request response แทน File operation
  Scenario: ปิดหน้าต่างหลังเริ่มส่งคำตอบ
    Given PUT เริ่ม commit แล้ว
    When Windows ส่ง close event ให้หน้าต่าง
    Then กันการปิดและแสดงให้รอ login request response
    And Lock ยังล้าง session และผลสำเร็จภายหลังไม่เปิด vault หรือ dialog คืน
```

ฝั่ง answering อ้างอิง S-login-approval / N-login-approval; standard requester
อ้างอิง S-device-login / N-device-login และหลักฐานใน VERIFICATION.md.
authenticated SSO device approval และ Windows trust มีหลักฐานแยก 36 Desktop cases,
7 GPUI flows และ 5 original-source static contracts ใน checks/sso-device-20261207;
admin requester มีหลักฐานแยกใน checks/admin-approval-20261207; new-account Key Connector enrollment และ existing-master migration มีหลักฐาน 23/30 Desktop cases และ 18/11 native executions แยกกัน; JIT อื่น, shared unlock และ OS อื่นยังต้องทำต่อ.
fixture ใช้ HTTPS/WSS ของงานนี้และ protected authenticated-grant seed;
ไม่ใช่ live IdP/account, physical input หรือ full pixel/a11y proof.

## AC-auth-hint-route

Feature: สมัครและคำใบ้ · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-password-hint, N-auth-help; native card/HTTPS fake/worker ผ่านใน VERIFICATION.md; ไม่รับรองการส่งอีเมลจริง

```gherkin
@FR-auth-account-onboarding @AC-auth-hint-route
Feature: สมัครและคำใบ้
  Scenario: ขอคำใบ้รหัสผ่าน
    Given ผู้ใช้ยังไม่ได้เข้าบัญชี
    When เลือก Password hint
    Then แสดง native Password hint card ตาม PasswordHintComponent โดยไม่เปิดคลัง
```

## AC-session-unlock-options

Feature: ปลดล็อกคลัง · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-unlock getAvailableUnlockOptions$; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-session-vault-unlock @AC-session-unlock-options
Feature: ปลดล็อกคลัง
  Scenario: แสดงวิธีปลดล็อกที่พร้อม
    Given บัญชีมี master password, PIN availability และ biometric status
    When โหลดหน้า Unlock
    Then เปิดใช้แต่ละตัวเลือกตามค่าที่ service รายงาน และปิด PRF
```

## AC-session-switch-locked

Feature: สลับบัญชี · MVP: ต้นแบบ · Latest: Updated

หลักฐาน: S-app switchAccount, S-account-switcher; สถานะ: native retained/MRU/limit ผ่าน 14 GPUI/WASM cases และ confirmation/edit/Settings/password hint guards ผ่านอีก 10 cases แต่ PIN/biometrics, auth/modal อื่นและภาพ/a11yยังไม่รับรอง

```gherkin
@FR-session-account-switch @AC-session-switch-locked
Feature: สลับบัญชี
  Scenario: สลับไปบัญชีที่ล็อก
    Given บัญชีแรกปลดล็อกและบัญชีเป้าหมาย Locked แบบปกติ
    When สลับ active account
    Then ไปหน้า /lock ของบัญชีเป้าหมาย
    And บัญชีเดิมยัง Unlocked อยู่เบื้องหลังโดยไม่ส่ง Unlock ใหม่

  Scenario: สลับไปบัญชีที่ปลดล็อกอยู่แล้ว
    Given มีบัญชี A และ B ที่ Unlocked และ A มี remote Lock ที่กำลังรอ
    When เลือก A แล้วเลือก B
    Then แต่ละบัญชีแสดงข้อมูลของตนและทำ full Sync เมื่อถูกเลือก
    And remote Lock ของ A ยังคงรอจนส่งถึง A โดยไม่ล็อก B

  Scenario: จำลำดับบัญชีที่ใช้ล่าสุด
    Given มีบัญชีที่รู้จัก A และ B
    When เลือก B แล้ว A จากนั้นปิดและเปิดแอปใหม่
    Then ลำดับบัญชีเป็น A ก่อน B โดยไม่มี credential ในข้อมูลลำดับ

  Scenario: จำกัดบัญชี server โดยยังเลือกบัญชีเดิมได้
    Given มีบัญชี server ที่ใช้ได้ครบ 5 บัญชี
    When พยายาม Add account ที่หก
    Then แจ้ง limit ก่อนเริ่ม password หรือ SSO หรือ device หรือ signup IO
    And ยังเลือกและปลดล็อกบัญชีเดิมได้โดย local vault ไม่ใช้โควตานี้

  Scenario Outline: ปิดงานค้างก่อนเปลี่ยนบัญชี
    Given บัญชี B อยู่ในสถานะ <state>
    When เรียก Switch ไป A หรือ Add account
    Then บัญชีและข้อมูล B คงเดิมโดยไม่มี navigation job
    And สถานะงานค้างยังอยู่จนผู้ใช้ยกเลิกหรือ discard อย่างชัดเจน
    And หลังยกเลิกจึงสลับไป A ได้

    Examples:
      | state |
      | ยืนยัน Delete |
      | ยืนยัน Archive |
      | มี unsaved item edit |
      | เปิด Settings |
      | เปิด password hint |
```

## AC-session-switch-logout

Feature: สลับบัญชี · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-app switchAccount; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-session-account-switch @AC-session-switch-logout
Feature: สลับบัญชี
  Scenario: สลับไปบัญชีที่ออกแล้ว
    Given บัญชีเป้าหมาย LoggedOut
    When สลับบัญชี
    Then ไป /login โดยไม่ sync หรือแสดง vault ของบัญชีเป้าหมาย
```

## AC-vault-sync-success

Feature: sync คลัง · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-app syncVault; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-vault-sync-refresh @AC-vault-sync-success
Feature: sync คลัง
  Scenario: sync ด้วยตนเองสำเร็จ
    Given บัญชีที่ใช้พร้อม sync
    When เลือก Sync vault และ fullSync สำเร็จ
    Then แสดง syncingComplete
```

## AC-vault-sync-failure

Feature: sync คลัง · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-app syncVault; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-vault-sync-refresh @AC-vault-sync-failure
Feature: sync คลัง
  Scenario: sync ด้วยตนเองล้มเหลว
    Given fullSync ตอบ error
    When เลือก Sync vault
    Then แสดง syncingFailed โดยไม่อ้างว่าข้อมูลล่าสุดแล้ว
  Scenario: Cipher หนึ่งรายการถอดรหัสไม่ได้
    Given Sync ตอบ cipher ที่ดีและ cipher ที่เสียใน batch เดียวกัน
    When ถอดรหัสรายการ
    Then รายการที่ดีแสดงข้อมูลใหม่ และรายการที่เสียแสดง [error: cannot decrypt] โดยไม่มี secret เดิม
    And คง ciphertext ของรายการเสียใน encrypted cache และปิด read/edit/agent access
    And cache ที่มี failure view ใช้ authenticated payload_version 5 หรือ 6 เมื่อมี creation facts เพื่อให้ reader เก่าปฏิเสธ
    When Sync รอบถัดไปตอบ cipher ที่ซ่อมแล้ว
    Then รายการกลับมาใช้งานได้ตาม permissions โดยไม่มี failure state ค้างอยู่
```

## AC-vault-search-empty

Feature: ค้นหาและกรอง · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-vault search/filter pipeline; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-vault-search-filter @AC-vault-search-empty
Feature: ค้นหาและกรอง
  Scenario: Login subtitle ใช้ชื่อจาก passkey เฉพาะเมื่อ username ว่าง
    Given Login มี passkey หลายตัวและยังไม่มี username ปกติ
    When ค้น userName ของ passkey ตัวแรกหรือแสดงรายการ
    Then ค้นพบและแสดงชื่อใต้รายการตามสิทธิ์ปัจจุบัน โดยไม่อ่าน private key
    And ไม่ใช้ชื่อจากตัวถัดไปแม้ชื่อแรกเป็น null หรือว่าง
    When มี username ปกติรวมถึงข้อความ whitespace
    Then ใช้ username เดิมและไม่อ่าน fallback ที่เสียหรือไม่จำเป็น
  Scenario: Protected URI ไม่ใช้เป็น search target ก่อนผ่าน proof
    Given Login ที่ต้องยืนยันรหัสมีหลาย URI รวม hostname protected.test
    When ยังไม่ยืนยันรหัสหรือถอน proof โดยปิดรายละเอียด
    Then ไม่พบจาก hostname และ display copy ไม่มีทั้ง URI หลักและ URI แถวอื่น
    When ยืนยันรหัสแล้วค้น hostname เดิม
    Then พบตามปกติโดย ciphertext ต้นฉบับไม่เปลี่ยน
    When Lock แล้วเปิดใหม่
    Then ไม่ค้นเจอ hostname หรือ passkey subtitle ที่ยังต้องยืนยันใหม่
  Scenario: Passkey metadata เสียยังค้นด้วยชื่อรายการได้
    Given มีรายการที่ passkey metadata ถอดไม่ได้และมีรายการอื่นที่ตรงคำค้น
    When คำค้นต้องอ่าน fallback subtitle
    Then แสดง Search failed และไม่คืนผลบางส่วน
    When ค้นให้ตรงชื่อสาธารณะของรายการที่เสีย
    Then แสดงรายการได้โดยไม่อ่าน subtitle ใน matcher และแสดง Subtitle unavailable ใต้ชื่อ
  Scenario: ค้นเมื่อหยุดพิมพ์ตาม source debounce
    Given ผลเดิมมีเจ็ดรายการ และช่องค้นหากำลังรับข้อความใหม่
    When พิมพ์ >name:alpha แล้วยังไม่ครบ 100 ms จากการพิมพ์ล่าสุด
    Then ข้อความใหม่แสดงทันที แต่ยังใช้ผลค้นหาเดิม
    When หยุดพิมพ์ครบ 100 ms
    Then ใช้คำค้นล่าสุดและไม่ประมวลผลซ้ำเมื่อข้อความที่ settle เท่าเดิม
    When แทน >name:vis ด้วย >name:visa ก่อนครบช่วงรอ
    Then คำค้นเก่าไม่ส่งผลลัพธ์มาทับคำค้นใหม่
  Scenario: Lock หรือเปิดโฟลเดอร์ใหม่ระหว่างรอค้น
    Given มีคำค้นที่กำลังรอ debounce
    When Lock vault หรือเปิดโฟลเดอร์ใหม่ที่ล้างคำค้น
    Then ยกเลิกงานค้นหาที่รออยู่และล้าง applied query
    And เปิด vault ใหม่แล้วไม่กลับมาใช้คำค้นจาก session เก่า
  # Advanced search: parser/index/projection ผ่าน source oracle และ GPUI flows ตาม VERIFICATION.md; ไม่ถือว่า BDD E2E ทั้งหมดผ่าน
  Scenario: Advanced search ตาม syntax ต้นฉบับ
    Given มีชื่อรายการ work และ notes personal ใน vault ที่ปลดล็อก
    When ใช้ >+name:work -notes:personal
    Then ต้องมี work ใน field name และไม่มี personal ใน field notes
    And wildcard fuzzy และ boost ใช้กติกา/อันดับผลจาก Lunr เวอร์ชันเดียวกับต้นฉบับ
    And syntax ผิดต้องจัดการได้โดยไม่แก้ข้อมูล vault
  Scenario: Advanced search ใช้ metadata ที่อนุญาตและไม่ค้นค่า Hidden
    Given มี Text และ Hidden custom fields รวม attachment tax.return.pdf และ Login ที่มี FIDO2 username fallback
    When ค้นชื่อ custom field, Text value, attachments_joined:tax.return หรือ subtitle:fallback*
    Then พบจาก metadata ตาม field ต้นฉบับและสิทธิ์ปัจจุบัน โดยไม่อ่านค่า Hidden Boolean Linked หรือ unknown
    When ต้องยืนยันรหัสก่อนอ่านรายการ แล้วถอน proof หรือ Lock
    Then การค้นหาครั้งถัดไปไม่มี token metadata ที่หมดสิทธิ์ และล้าง index เมื่อสิทธิ์เปลี่ยนหรือ Lock
    And แก้ชื่อหรือ Text โดยจำนวนรายการเท่าเดิมแล้ว คำเก่าต้องไม่ค้างหลัง Save หรือ Lock/reopen
  Scenario: Advanced cache ใช้ scope และบัญชีปัจจุบัน
    Given ตารางและตัวนับโฟลเดอร์มีชุด ID คนละชุดที่อาจมีจำนวนเท่ากัน
    When ใช้ advanced query เดิมซ้ำหรือสลับ scope และลำดับ ID
    Then ใช้ผลและอันดับตามชุด ID ปัจจุบัน โดยไม่โหลด projection ซ้ำถ้าดัชนียังใช้ได้
    And เก็บไม่เกินสอง scope และไม่ cache ผลบางส่วนเมื่ออ่าน metadata ไม่สำเร็จ
    When เปลี่ยนข้อมูล ถอน proof ส่ง backend เข้า worker หรือ Lock/เปลี่ยนบัญชี
    Then ล้าง cache ก่อนใช้งานในสถานะใหม่ แม้ item ID ซ้ำกันข้ามบัญชี
  Scenario: Advanced syntax error คงรายละเอียดและแก้กลับได้
    Given ค้น >name:alpha และเปิดรายละเอียด Alpha
    When ต่อคำค้นเป็น >name:alpha missing:secret
    Then แสดง Search failed โดยคงรายละเอียดและ Search/My folders ไว้ ไม่แสดงผลบางส่วน
    When ลบส่วน missing:secret ออก
    Then กลับมาแสดง ranked rows และรายละเอียดเดิม พร้อมตัวนับ No folder ตามผลค้นหา
    When กด Lock vault
    Then ล้างตารางและรายละเอียดและกลับหน้าปลดล็อก
  Scenario: ค้น subtitle ตามชนิดและสิทธิ์
    Given มี Card ที่ subtitle เป็น Visa, *4242 และ Passport ที่ subtitle มี Thailand
    When ค้น Visa 4242 หรือ Passport Thailand
    Then พบจากชื่อและ subtitle ตาม source โดยไม่ใช้ username รวมของ structured item
    And Bank account ค้นชื่อธนาคาร ไม่ใช้ account type หรือเลขท้ายที่แสดงในตาราง
    And ไม่ค้น subtitle ของรายการที่จำกัดสิทธิ์หรือยังไม่ได้ยืนยัน master password
    When ยืนยันรายการ protected แล้วค้น subtitle และเปลี่ยนไปเลือกรายการอื่น
    Then พบเฉพาะช่วงที่ proof ยังใช้ได้ และไม่พบหลัง proof ถูกถอน
  Scenario: subtitle เสียและแก้คำค้นกลับได้
    Given SSH เดิมอ่าน fingerprint ไม่ได้
    When คำค้นต้องอ่าน subtitle
    Then แสดง Search failed พร้อมชื่อรายการ ไม่แสดงผลบางส่วนหรือ No results found
    And ช่องค้นหาและ My folders ยังอยู่ และรายการที่เปิดไว้ไม่ถูกปิดจาก error
    When เปลี่ยนคำค้นให้ตรงชื่อรายการโดยไม่ต้องอ่าน subtitle
    Then กลับมาแสดงรายการและล้าง search error โดยเก็บคำเตือนของ key ที่อ่านไม่ได้
  Scenario: ค้นจาก hostname และคำค้นสั้นตามต้นฉบับ
    Given Login มี URL หลายแถว รวม hostname ปกติและ Regular expression
    When ค้นชื่อ hostname ของแถวที่สอง
    Then พบรายการ แต่ path query userinfo และ regex URI ไม่เป็นเป้าหมายของ basic search
    And ไม่ค้นชื่อ folder; ใช้ My folders เพื่อกรอง scope แทน
    When UI ภาษาอังกฤษมีคำค้น ASCII เพียง 1 ตัว
    Then คงรายการใน scope เดิม จนคำค้นมีอย่างน้อย 2 UTF-16 units
    But Han Hiragana Katakana หรือ Hangul เพียง 1 ตัวเริ่มค้นได้ทันที
  Scenario: คำค้นหลายคำและเครื่องหมายกำกับเสียง
    Given รายการชื่อ Café Work Login มี username alice และ notes Recovery phrase
    When ค้นหา cafe alice หรือ phrase work
    Then พบรายการเพราะแต่ละคำอยู่ในชื่อ username หรือ notes ได้
    When ค้นหา work missing
    Then ไม่พบเพราะต้องตรงครบทุกคำ
    And ค้นจาก ID prefix ต้องมีอย่างน้อย 8 UTF-16 units และเป็น prefix จริง
    And ไม่ค้นค่ารหัสผ่านหรือ TOTP
    And filters ของชนิด favorites trash archive และ folder ยังต้องผ่านร่วมกัน
  Scenario: ค้นหาไม่พบรายการ
    Given คลังมีข้อมูลแต่ไม่มีรายการตรงข้อความและ scope
    When ค้นหาและกรอง
    Then แสดงผลว่างของการค้นหาแทนรายการจาก scope อื่น
```

## AC-vault-reprompt-denied

Feature: ดูและใช้รายการ · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-vault, S-reprompt, N-server, N-gpui, N-main; สถานะ: core tests และ native reprompt; live policy ยังไม่ตรวจ

```gherkin
@FR-vault-credential-read @AC-vault-reprompt-denied
Feature: ดูและใช้รายการ
  Scenario: ปฏิเสธยืนยันก่อนดูความลับ
    Given รายการกำหนด master password reprompt
    When ยกเลิกหรือไม่ผ่าน password prompt
    Then ไม่เปิดดูหรือคัดลอกค่าที่ป้องกันไว้
```

## AC-vault-copy-permission

Feature: ดูและใช้รายการ · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-vault copyPassword; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-vault-credential-read @AC-vault-copy-permission
Feature: ดูและใช้รายการ
  Scenario: ไม่มีสิทธิ์ดู password
    Given รายการมี password แต่ viewPassword เป็น false
    When ใช้คำสั่ง copyPassword
    Then ไม่คัดลอกรหัสผ่านของรายการนั้น
```

## AC-vault-totp-permission

Feature: ดูและใช้รายการ · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-vault copyTotp; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-vault-credential-read @AC-vault-totp-permission
Feature: ดูและใช้รายการ
  Scenario: คัดลอก TOTP ตามสิทธิ์
    Given รายการมี TOTP และ organizationUseTotp หรือบัญชีมี premium
    When เลือก copyTotp
    Then คัดลอก code ที่ TotpService สร้างให้รายการนั้น
```

## AC-vault-create-types

Feature: เพิ่มแก้ไขและ clone · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-vault addCipher, S-app new*; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-vault-credential-save @AC-vault-create-types
Feature: เพิ่มแก้ไขและ clone
  Scenario: เริ่มสร้างแต่ละชนิดรายการ
    Given มีสิทธิ์สร้างชนิด login, note, card, identity หรือ SSH ตาม policy
    When เลือก New item ชนิดที่อนุญาต
    Then เปิด form config สำหรับชนิดนั้น
```

## AC-vault-draft-cancel

Feature: เพิ่มแก้ไขและ clone · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-vault openDialog, N-gpui; สถานะ: native dirty guard/Cancel/Discard ผ่าน fixture; ยังไม่เทียบทุก wantsToSaveChanges dialog ของต้นแบบ

```gherkin
@FR-vault-credential-save @AC-vault-draft-cancel
Feature: เพิ่มแก้ไขและ clone
  Scenario: ไม่ทิ้ง draft เมื่อเปลี่ยนรายการ
    Given มี drawer ที่แก้ไขค้างอยู่
    When เปิดอีกรายการแล้วไม่ยอมทิ้งการแก้ไข
    Then คง draft เดิมไว้ตามผล wantsToSaveChanges
  Scenario: ยกเลิกรายการใหม่โดยไม่เหลือ drawer ว่าง
    Given เปิด New item จาก folder route โดยยังไม่บันทึก
    When Cancel draft ที่ยังไม่เปลี่ยน หรือยืนยัน Discard changes หลังแก้ไข
    Then ปิด editor และเคลียร์ selected draft ID ที่ไม่มีใน vault
    And ไม่เหลือ drawer No items match this view หรือ error ที่เกิดจาก draft เดิม
    And หากเป็น Edit ของรายการเดิมที่ยังตรง scope ให้คงรายละเอียดรายการนั้น
    And ไม่เปลี่ยน encrypted vault bytes
```

## AC-vault-clone-start

Feature: เพิ่มแก้ไขและ clone · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-vault cloneCipher, S-clone, S-clone-restricted, N-gpui, N-server; สถานะ: local และ personal/org/cross-org clone เชื่อม backend/GPUI แล้ว พร้อม owned HTTPS/SDK/cache และ policy guards; live server และภาพ/a11y ทุกหน้ายังไม่รับรอง

```gherkin
@FR-vault-credential-save @AC-vault-clone-start
Feature: เพิ่มแก้ไขและ clone
  Scenario Outline: ทำสำเนา personal item โดยไม่แก้ต้นฉบับ
    Given รายการ <kind> ไม่อยู่ใน Trash และผ่าน reprompt/clone permission
    When เลือก Clone
    Then เปิด Clone drawer ตามชนิดโดยเติมค่าต้นฉบับและชื่อตามด้วย - Clone
    And การเปิด draft ยังไม่เขียน vault หรือส่ง HTTP
    And Save ตรวจ source permission อีกครั้งและสร้าง ID ใหม่โดยต้นฉบับไม่เปลี่ยน
    And server clone ใช้ key ใหม่และเก็บ custom fields, TOTP และ URI เพิ่มเติมครบ
    And ไม่คัดลอก attachments หรือ passkey credential
    And Cancel/confirmed Discard หรือ Lock ไม่สร้างรายการใหม่
    And ปฏิเสธ source ที่หาย/ถูกซ่อน/restricted/clone permission เป็น false หรือ encryption ที่ rekey ไม่ได้ก่อน HTTP
  Scenario: Clone ระหว่าง personal และองค์กร
    Given source ขององค์กรมี collection ที่ manage=true และผ่าน sensitive/reprompt guard
    When Clone แล้วเลือก Owner และ Collections ของบัญชีปัจจุบัน
    Then prefill source owner/collections โดยไม่เปลี่ยนเป็น personal โดยเงียบ
    And source ที่มีเฉพาะ shared collections ต้องไม่แสดงหรือยอมรับ default collection แม้เปลี่ยนองค์กรปลายทาง
    And NoPrivateData policy ของ personal source ต้องเลือก default owner/collection ตามต้นแบบ
    And Save ตรวจ source Manage, destination membership/key, readOnly/foreign/duplicate collections และ policy ใหม่
    And clone ใช้ User/Org parent ของปลายทางกับ fresh AES item key; personal V2 ใช้ blob และองค์กรใช้ fields
    And source ciphertext/เนื้อหาเดิมไม่เปลี่ยน; clone ไม่มี attachments/FIDO หรือ source permissions
    And archived server source ต้องมี entitlement และ clone คง archivedDate ตามต้นแบบ
  Scenario: Restricted Item Types และ cache เก่า
    Given policy type 15 ที่มีผลกับบัญชี รวม Owner/Admin แต่ยกเว้น provider ตาม SDK
    Then union ของชนิดที่ห้ามต้องปิด create/clone ของชนิดนั้นทุก owner; data ที่ขาดใช้ Card และ empty array ไม่ห้ามชนิดใด
    And malformed restriction data ต้องไม่ให้สิทธิ์โดยปริยาย
    When บันทึก restriction facts ใน cache
    Then ใช้ authenticated marker 7 กับ cryptographic roles เดิม 1/2/3; reader รุ่นเก่าและ authenticated downgrade ต้องปฏิเสธ
    And cache รุ่นเก่าที่ไม่มี restriction facts ยังอ่านข้อมูลได้ แต่ create/clone ต้อง Sync ก่อน ไม่เขียน cache ใหม่เพียงเพราะเปิดอ่าน
    When Sync เปลี่ยน policy ระหว่างเปิดแอป
    Then Clone/Add ของชนิดที่ถูกห้ามใช้ไม่ได้ และ Lock ล้าง draft/choices ของบัญชีเดิม

    Examples:
      | kind |
      | Login |
      | Secure note |
      | Card |
      | Identity |
      | Ed25519 SSH key |
```

## AC-vault-folder-create

Feature: โฟลเดอร์และองค์กร · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-vault addFolder, S-app addFolder; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-vault-folder-share @AC-vault-folder-create
Feature: โฟลเดอร์และองค์กร
  Scenario: สร้างโฟลเดอร์สำเร็จ
    Given ผู้ใช้เปิด Add folder
    When dialog ตอบผลสำเร็จ
    Then สั่ง sync เพื่ออัปเดตโฟลเดอร์
```

## AC-vault-share-reprompt

Feature: โฟลเดอร์และองค์กร · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-vault shareCipher; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-vault-folder-share @AC-vault-share-reprompt
Feature: โฟลเดอร์และองค์กร
  Scenario: หยุดแชร์เมื่อไม่ผ่าน reprompt
    Given รายการที่จะ assign collection ต้องยืนยันรหัส
    When ไม่ผ่าน passwordReprompt
    Then ไม่ส่งต่อไป dialog แชร์รายการ
```

## AC-vault-trash-restore

Feature: favorites trash restore archive · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-vault onVaultItemsEvent; สถานะ: source delegation; ผล server ต้องทดสอบ

```gherkin
@FR-vault-lifecycle-change @AC-vault-trash-restore
Feature: favorites trash restore archive
  Scenario: คืนรายการจาก Trash
    Given เลือกรายการที่อยู่ Trash และมีสิทธิ์
    When เลือก Restore
    Then เรียก restore action ของรายการที่เลือก
```

## AC-vault-archive-action

Feature: favorites trash restore archive · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-vault onVaultItemsEvent; สถานะ: source delegation; Rust ยังไม่มี

```gherkin
@FR-vault-lifecycle-change @AC-vault-archive-action
Feature: favorites trash restore archive
  Scenario: เก็บรายการเข้า Archive
    Given รายการและบัญชีมีสิทธิ์ archive
    When เลือก Archive
    Then เรียก archive action ของรายการที่เลือก
```

## AC-tools-generate-no-save

Feature: สร้างรหัสผ่านและ credential · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-generator, S-vault; สถานะ: เกณฑ์รับงานจากขอบเขตเครื่องมือ

```gherkin
@FR-tools-credential-generate @AC-tools-generate-no-save
Feature: สร้างรหัสผ่านและ credential
  Scenario: ปิด Generator
    Given เปิด generator แยกจากแบบฟอร์มรายการ
    When สร้างค่าแล้วปิดหน้าต่างโดยไม่บันทึกรายการ
    Then ไม่เพิ่ม vault item เพียงเพราะเปิด generator
```

## AC-transfer-json-core

Feature: พื้นฐาน personal Bitwarden JSON · MVP: Local backend · Latest: New

หลักฐาน: S-transfer-json, N-transfer-json; ไม่ใช่ผลรับรองหน้า Import/Export หรือ original runtime

```gherkin
@AC-transfer-json-core @FR-transfer-json-core
Feature: ย้ายข้อมูลโดยรักษา metadata และขอบเขตข้อมูลเดิม
  Scenario: personal plaintext round trip
    Given export ของ 8 ชนิดที่ backend รองรับ พร้อม folders, URI หลายแถว, custom fields, FIDO2 และ history
    When นำเข้า local vault แล้วส่งออกด้วย master password ของ session เดิม
    Then สร้างรายการด้วย IDs ใหม่ รักษา folder relationships และข้อมูลที่ไม่ได้แสดงในฟอร์ม
    And history เก็บ 5 รายการแรกตาม source importer และ Trash ไม่อยู่ใน export
    And metadata อยู่ใน encrypted local v4; v1–v3 ยังอ่านได้และ downgrade v4 ถูกปฏิเสธ
  Scenario: invalid input และ IO failure
    Given มีคลังและไฟล์เดิมอยู่แล้ว
    When import malformed/encrypted/org/unsupported policy หรือชนิดข้อมูลที่ destination แทนไม่ได้
    Then ไม่ import บางรายการและคลังเดิมไม่เปลี่ยน
    When save มี pending ค้าง หรือ export รหัสผิด/เลือกไฟล์ที่มีอยู่แล้ว
    Then ไม่อ้างสำเร็จ ไม่ทับคลังหรือไฟล์เดิม และ pending เดิมยังอยู่
  Scenario: แก้ไขและ clone หลังนำเข้า
    Given imported item มี metadata ที่ไม่ได้แสดงในฟอร์มและ unknown attributes ใน URI/custom fields
    When แก้ค่าหรือ reorder แล้วบันทึกหลายครั้ง
    Then export ใช้ค่าปัจจุบัน ไม่คงสำเนาค่า known fields เก่าใน metadata และ attributes ยังอยู่กับแถวเดิม
    When Clone แล้วบันทึก
    Then clone ไม่มี FIDO2/attachments ของต้นฉบับ และมี creation/revision date ใหม่
    And Lock/reopen ไม่ทำข้อมูลที่เก็บไว้สูญหาย
```

## AC-transfer-native-file-dialogs

Feature: personal JSON ผ่าน native dialog · MVP: Local vault · Latest: New

หลักฐาน: S-import, S-export, N-transfer-json; เป็นเกณฑ์รับงาน โดยผล runtime แยกบันทึกใน VERIFICATION.md

```gherkin
@AC-transfer-native-file-dialogs @FR-tools-vault-import @FR-tools-vault-export
Feature: นำเข้าและส่งออก local vault ผ่านเครื่องมือ native
  Scenario: ยกเลิกการเลือกไฟล์
    Given เปิด Import data หรือ Export vault ของ local vault
    When ยกเลิก native file picker
    Then dialog เดิมยังอยู่และไม่รายงานว่านำเข้าหรือส่งออกสำเร็จ
  Scenario: นำเข้าครบแล้วกลับหน้าหลักเดิม
    Given เลือก personal Bitwarden JSON ที่ backend รองรับ
    When กด Import data และเขียนคลังสำเร็จ
    Then ปิด dialog แสดงจำนวนที่นำเข้า และหน้าหลักเดิมมีรายการใหม่
  Scenario: ส่งออกด้วยรหัสผ่านและไฟล์ใหม่
    Given เปิด Export vault และกรอก master password ของ session
    When เลือกชื่อไฟล์ใหม่และส่งออกสำเร็จ
    Then ไฟล์เป็น plaintext JSON และแสดงจำนวนที่ส่งออก
    And รหัสผ่านในฟอร์มถูกล้างก่อนเปิด native Save picker
  Scenario: รักษาข้อมูลเดิมเมื่อปฏิเสธคำขอ
    Given มีคลังและไฟล์ปลายทางอยู่แล้ว
    When import ไม่ถูกต้อง หรือ export รหัสผิดหรือเลือกไฟล์เดิม
    Then แสดงข้อผิดพลาดและไม่เปลี่ยนคลังหรือทับไฟล์เดิม
  Scenario: Lock ขณะมีงาน transfer
    Given เปิด dialog หรือมีงาน transfer ที่ยังไม่จบ
    When Lock vault
    Then คงสถานะ locked เมื่อผล picker หรือ worker กลับมา
    And งานที่ยังไม่เริ่มเขียนถูกยกเลิก ส่วนงานที่เริ่มแล้วรายงานผลจริง
  Scenario: ปิดหน้าต่างหลังเริ่มเขียนไฟล์
    Given transfer ผ่าน commit gate แล้วแต่ worker ยังไม่ส่งผลกลับ
    When ผู้ใช้ปิดหน้าต่าง
    Then หน้าต่างยังอยู่และแจ้งให้รอ Import/Export จบก่อน
```

## AC-username-preferences

Feature: จำ Username generator configuration · MVP: Native GPUI personal accounts · Latest: New

หลักฐาน: S-username-preferences, N-generator-preferences; ผลตรวจและข้อจำกัดดู VERIFICATION.md

```gherkin
@AC-username-preferences @FR-generator-preferences
Feature: จำ Username options โดยไม่ปะปน output และบัญชี
  Scenario: อ่านไฟล์เดิมและอัปเกรดเมื่อแก้
    Given มี generator settings v1 ที่เลือก Passphrase
    When โหลดหลัง Unlock
    Then คง Passphrase และใช้ Username defaults โดยไฟล์เดิมไม่เปลี่ยน
    When เปลี่ยนตัวเลือกและบันทึกสำเร็จ
    Then เขียน v2 ที่คงค่าทั้ง Password/Passphrase และ Username
  Scenario: จำค่า Username หลังเปิดใหม่
    Given ตั้ง word flags, Plus email และ Catch-all domain/type แล้วเลือก Username
    When Lock/Unlock หรือปิดเปิด process ใหม่
    Then คืนค่า Username controls และคง Password/Passphrase kind เดิม
  Scenario: defaults และ account isolation
    Given email/domain ว่างหรือเป็น whitespace และมี account email
    When โหลดตัวเลือกของบัญชีนั้น
    Then ใช้ account email/domain ตาม source โดยไม่ rewrite และไม่ทับค่าที่ตั้งเอง
    And บัญชีหรือ region อื่นไม่รับตัวเลือกนั้น
  Scenario: รักษาไฟล์เมื่อบันทึกไม่ได้
    Given settings เสียหรือเขียนไม่ได้
    When เปลี่ยนตัวเลือกแล้ว save ล้มเหลว
    Then เก็บไฟล์เดิมไว้พร้อมแจ้งข้อผิดพลาด
  Scenario: แยก draft context จาก navigation และ storage
    Given หน้า Generator เลือก Password/Passphrase แล้วเปิด Username จาก Login draft ที่มี URL
    When เปลี่ยน algorithm แล้วปิด draft generator
    Then คืน root mode เดิม และไฟล์ settings ไม่มี website หรือ generated output
    And Sign out ลบเฉพาะตัวเลือกของบัญชีนั้น
```

## AC-item-password-history

Feature: ประวัติรหัสของรายการ · MVP: Local และ personal server · Latest: New

หลักฐาน: S-item-password-history, N-item-password-history; ผลทดสอบและข้อจำกัดดู VERIFICATION.md

```gherkin
@AC-item-password-history @FR-item-password-history
Feature: เก็บและเปิดดูค่าเก่าตามสิทธิ์ของรายการ
  Scenario: เปลี่ยนรหัสและ Hidden fields
    Given Login มี password เดิมและ Hidden fields ที่มีชื่อและค่าไม่ว่าง
    When เปลี่ยน password หรือเปลี่ยนหรือลบ Hidden fields แล้ว Save
    Then ประวัติเพิ่มค่าเดิมพร้อมวันที่ตามลำดับ source และเหลือสูงสุด 5 รายการ
    And passwordRevisionDate เปลี่ยนเมื่อ password เดิมไม่ว่างและเปลี่ยนเท่านั้น
  Scenario: ค่าเดิมไม่เปลี่ยน
    Given รายการมีประวัติแล้ว
    When เปลี่ยน favorite หรือ Save โดย password และ Hidden fields ไม่เปลี่ยน
    Then ไม่เพิ่มประวัติซ้ำ
  Scenario: บันทึกล้มเหลว
    Given local vault มีประวัติและเขียนไฟล์ไม่ได้
    When เปลี่ยน password แล้ว Save ล้มเหลว
    Then ประวัติใน session และไฟล์คลังเดิมไม่เปลี่ยน
  Scenario: เปิดดูและ Copy ตามสิทธิ์
    Given รายการมีประวัติและผ่าน viewPassword กับ reprompt
    When เปิด Password history
    Then แสดงค่าพร้อมวันที่ ปุ่ม Copy password และ Close โดยเลื่อนเนื้อหาได้
    And ตรวจสิทธิ์และตัวรายการอีกครั้งเมื่อ Copy
  Scenario: Lock และเปิดใหม่
    Given เปิด Password history ของรายการอยู่
    When Lock vault
    Then ปิด dialog ล้างรายการที่ผูกไว้และปฏิเสธการอ่านหรือ Copy ประวัติ
    And Unlock ใหม่ยังอ่านประวัติที่บันทึกสำเร็จไว้ได้
```

## AC-tools-import-browser-denied

Feature: นำเข้าคลัง · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-import _onLoadProfilesFromBrowser; สถานะ: เกณฑ์รับงาน; ต้องทดสอบ platform

```gherkin
@FR-tools-vault-import @AC-tools-import-browser-denied
Feature: นำเข้าคลัง
  Scenario: ไม่ได้รับ browser access
    Given เลือกนำเข้าจาก browser ที่ต้องขอสิทธิ์
    When ผู้ใช้ไม่ให้ browser access
    Then ไม่รายงานว่าการนำเข้าสำเร็จ
```

## AC-tools-export-result

Feature: ส่งออกคลัง · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-export; สถานะ: source completion; format/ไฟล์ต้องทดสอบจริง

```gherkin
@FR-tools-vault-export @AC-tools-export-result
Feature: ส่งออกคลัง
  Scenario: ส่งออกสำเร็จพร้อมข้อจำกัด
    Given Export form ส่งผลสำเร็จพร้อมจำนวน attachments ที่ข้าม
    When ทำ onSuccessfulExport
    Then ปิด dialog โดยยังสื่อข้อจำกัด skipped attachments ตาม UI
```

## AC-send-create-policy

Feature: แชร์ผ่าน Send · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-send addSend, disableSend; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-send-link-share @AC-send-create-policy
Feature: แชร์ผ่าน Send
  Scenario: สร้าง Send ที่อนุญาต
    Given policy อนุญาต Send ชนิดที่เลือก
    When เลือกสร้าง Send
    Then เปิด add form config ของชนิดนั้น
```

## AC-send-delete-cancel

Feature: แชร์ผ่าน Send · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-send onDeleteSend; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-send-link-share @AC-send-delete-cancel
Feature: แชร์ผ่าน Send
  Scenario: ยกเลิกการลบ Send
    Given มี Send อยู่
    When เลือก Delete แล้วไม่ยืนยัน
    Then ไม่เรียก sendApiService.delete
```

## AC-send-remove-auth

Feature: แชร์ผ่าน Send · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-send onRemoveAuth; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-send-link-share @AC-send-remove-auth
Feature: แชร์ผ่าน Send
  Scenario: ยืนยันถอด auth ของ Send
    Given มี Send ที่เปลี่ยน auth ได้
    When ยืนยัน remove auth
    Then เรียก removeAuth สำหรับ Send ที่เลือก
```

## AC-ssh-disabled-reject

Feature: SSH agent · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-ssh initListeners; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-ssh-request-authorize @AC-ssh-disabled-reject
Feature: SSH agent
  Scenario: รับ sign ขณะปิด agent
    Given SSH setting เป็น disabled
    When ได้รับ sign request
    Then ตอบ false โดยไม่เปิด flow อนุมัติ
```

## AC-ssh-native-approve-once

Feature: อนุมัติ SSH ใน native · MVP: GPUI · Latest: New

หลักฐาน: S-ssh-approval, N-agent, N-gpui; สถานะ: Windows OpenSSH local sign/verify ผ่านด้วยข้อมูลทิ้ง

```gherkin
@FR-ssh-request-authorize @AC-ssh-native-approve-once
Feature: อนุมัติกุญแจต่อ server จนกว่าจะล็อก
  Scenario: อนุมัติ key ของ vault ที่เปิดอยู่
    Given เปิด vault และเปิด SSH agent ใน Settings
    And key เป็น Ed25519 ที่ไม่อยู่ใน Trash และไม่ต้อง reprompt หรือซ่อน private value
    When OpenSSH ขอเซ็น payload
    Then focus หน้าต่างและแสดงชื่อ key, fingerprint, payload digest และ host binding
    And แสดงว่าระบุ requesting process ไม่ได้
    And หน้าต่างเดิมย่อไปมุมขวาล่างของจอ อยู่บนสุดและ focus อยู่ที่ปุ่ม Approve แต่ไม่รับการกดภายใน 500 ms แรก
    When กด Approve หรือ Enter ก่อนครบ 60 วินาที
    Then เซ็นหลังตรวจ vault generation ซ้ำ และหน้าต่างกลับไปขนาด ตำแหน่ง และสถานะเดิม
    And key เดิมกับ host key เดิมไม่ถามอีกจนกว่าจะ Lock สลับบัญชี หรือปิด agent
    And server อื่น หรือคำขอที่ไม่มี host binding ต้องถามใหม่
```

## AC-ssh-native-cancel

Feature: ยกเลิก SSH ใน native · MVP: GPUI · Latest: New

หลักฐาน: N-agent, N-gpui; สถานะ: Decline, timeout และ Lock ผ่านด้วย OpenSSH local signing

```gherkin
@FR-ssh-request-authorize @AC-ssh-native-cancel
Feature: คำขอที่ไม่อนุมัติไม่มีลายเซ็น
  Scenario Outline: ยกเลิกคำขอค้าง
    Given หน้าอนุมัติ SSH กำลังรอคำตอบ
    When <event>
    Then OpenSSH ได้ผลล้มเหลวโดยไม่สร้างลายเซ็น
    And กลับไปหน้าเดิมโดยไม่เก็บ grant

    Examples:
      | event |
      | กด Decline หรือ Escape |
      | ไม่ตอบจนเกิน 60 วินาที |
      | กด Ctrl+L เพื่อล็อก vault |
      | ปิดหน้าต่างแอป |
```

## AC-ssh-native-key-isolation

Feature: แยก key ตามสถานะ vault · MVP: GPUI · Latest: New

หลักฐาน: N-agent, N-gpui และ DesktopVault::agent_contents; สถานะ: core filtering และ Windows Lock/disable ผ่าน

```gherkin
@FR-ssh-request-authorize @AC-ssh-native-key-isolation
Feature: agent ใช้ได้เฉพาะ key ที่ได้รับสิทธิ์
  Scenario: ล้าง key ก่อนใช้ backend นอก UI
    Given เปิด agent และมี key ใน active vault
    When เริ่ม vault worker หรือ Lock
    Then ล้าง key และ pending approvals ก่อนเริ่มงาน
    And รับ key ใหม่เฉพาะจาก backend ที่กลับมาโดยไม่ถูก cancel
    And key ที่ต้อง reprompt ยังไม่ถูก export แม้ drawer เพิ่งยืนยันแล้ว
    And กด Turn off SSH agent ใน More options บนหน้า locked ได้เพื่อคืน endpoint
```

## AC-ssh-unlock-timeout

Feature: SSH agent · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-ssh initListeners; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-ssh-request-authorize @AC-ssh-unlock-timeout
Feature: SSH agent
  Scenario: ไม่ปลดล็อกทันเวลา
    Given sign request รอให้ active account Unlocked
    When รอเกิน SSH_VAULT_UNLOCK_REQUEST_TIMEOUT
    Then ตอบปฏิเสธ request
```

## AC-ssh-account-key-mismatch

Feature: SSH agent · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-ssh processSignRequest; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-ssh-request-authorize @AC-ssh-account-key-mismatch
Feature: SSH agent
  Scenario: key ไม่อยู่ในบัญชีปัจจุบัน
    Given agent ร้องขอ key ที่ไม่มีใน decrypted active vault
    When ตรวจ processSignRequest
    Then ตอบ false โดยไม่ sign
```

## AC-ssh-approval-reject

Feature: SSH agent · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-ssh processSignRequest; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-ssh-request-authorize @AC-ssh-approval-reject
Feature: SSH agent
  Scenario: ไม่อนุมัติ sign
    Given request ต้องแสดง approval dialog
    When ผู้ใช้ปฏิเสธ
    Then ตอบ false สำหรับ requestId นั้น
```

## AC-ssh-approval-reset

Feature: SSH agent · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-ssh account/status subscriptions; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-ssh-request-authorize @AC-ssh-approval-reset
Feature: SSH agent
  Scenario: ไม่จำ approval ข้ามขอบเขตบัญชี
    Given เคยอนุมัติ RememberUntilLock
    When บัญชีล็อกหรือเปลี่ยน active account
    Then เคลียร์ remembered sign authorization
```

## AC-passkey-create-cancel

Feature: สร้างและใช้ passkey · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-fido confirmNewCredential; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-passkey-ceremony-complete @AC-passkey-create-cancel
Feature: สร้างและใช้ passkey
  Scenario: ยกเลิกสร้าง passkey
    Given มี login ที่ match และกำลังรอยืนยัน new credential
    When ผู้ใช้ปฏิเสธหรือ request ถูก abort
    Then ไม่สร้างหรือ overwrite credential ที่ไม่ได้ยืนยัน
```

## AC-passkey-choose-timeout

Feature: สร้างและใช้ passkey · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-fido pickCredential; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-passkey-ceremony-complete @AC-passkey-choose-timeout
Feature: สร้างและใช้ passkey
  Scenario: เลือก passkey ไม่ทันเวลา
    Given แสดง /fido2-assertion และยังไม่ได้เลือก credential
    When ครบ timeout ของ picker
    Then คืนผลไม่มี cipher ที่เลือกและปิด UI
```

## AC-passkey-reprompt-unknown

Feature: สร้างและใช้ passkey · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-fido verifyUser; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-passkey-ceremony-complete @AC-passkey-reprompt-unknown
Feature: สร้างและใช้ passkey
  Scenario: พบ reprompt ที่ไม่รู้จัก
    Given cipher ระบุ reprompt type ที่ build ไม่รองรับ
    When ตรวจ verifyUser
    Then ปฏิเสธการใช้ credential แทนการถือว่าผ่าน verification
```

## AC-passkey-save-complete

Feature: สร้างและใช้ passkey · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-fido confirmNewCredential, createCipher; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-passkey-ceremony-complete @AC-passkey-save-complete
Feature: สร้างและใช้ passkey
  Scenario: บันทึก passkey ก่อนตอบสำเร็จ
    Given ผู้ใช้ผ่าน verification และยืนยันสร้าง credential
    When server บันทึก create/update สำเร็จ
    Then คืน cipherId ของ credential ที่บันทึกแล้ว
```

## AC-desktop-provider-settings

Feature: browser/autotype/OS settings · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-settings managePasskeyProvider; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-desktop-integration-settings @AC-desktop-provider-settings
Feature: browser/autotype/OS settings
  Scenario: จัดการ OS provider
    Given platform รายงานสถานะ credential provider
    When เลือก Manage passkey provider
    Then ใช้ requestEnableCredentialProvider หรือเปิด OS settings ตามสถานะ
```

## AC-session-lock-route

Feature: ล็อกออกจากระบบและปิดแอป · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-app lockVault/locked; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-session-end-safely @AC-session-lock-route
Feature: ล็อกออกจากระบบและปิดแอป
  Scenario: ล็อกบัญชีต้นแบบ
    Given บัญชี active ปลดล็อก
    When เลือก Lock vault
    Then เข้าสถานะ Locked และหน้า /lock พร้อมขอ clearPendingClipboard
```

## AC-session-logout-clean

Feature: ล็อกออกจากระบบและปิดแอป · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-app logOut; สถานะ: เกณฑ์ต้นแบบ; ไม่ใช่ลบ vault บน server

```gherkin
@FR-session-end-safely @AC-session-logout-clean
Feature: ล็อกออกจากระบบและปิดแอป
  Scenario: ออกจากบัญชีต้นแบบ
    Given มีบัญชีที่ Login อยู่
    When ทำ Logout สำเร็จ
    Then ล้าง cipher/folder/keys/token/account state ของบัญชีนั้นในเครื่อง
```

## AC-session-system-timeout

Feature: ล็อกออกจากระบบและปิดแอป · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-app checkForSystemTimeout; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-session-end-safely @AC-session-system-timeout
Feature: ล็อกออกจากระบบและปิดแอป
  Scenario: ทำตาม timeout action
    Given ตั้ง timeout OnSleep/OnLocked/OnIdle และไม่ได้ suppress
    When ได้รับ system event ที่ตรง setting
    Then ใช้ Lock หรือ Logout ตาม action ของแต่ละบัญชี
```

## AC-session-clipboard-quit

Feature: ล็อกออกจากระบบและปิดแอป · MVP: ต้นแบบ · Latest: New

หลักฐาน: S-clipboard before-quit; สถานะ: เกณฑ์ต้นแบบ

```gherkin
@FR-session-end-safely @AC-session-clipboard-quit
Feature: ล็อกออกจากระบบและปิดแอป
  Scenario: ไม่ล้าง clipboard ที่ผู้ใช้เปลี่ยนเอง
    Given แอปเคยคัดลอกค่าแต่ clipboard ปัจจุบันเปลี่ยนแล้ว
    When โปรแกรมกำลัง quit
    Then ไม่ล้าง clipboard ที่ไม่ตรงกับ lastSavedValue
```

## AC-native-session-explain

Feature: อธิบายจบ session ใน native · MVP: MVP1 · Latest: New

หลักฐาน: N-main server_login; สถานะ: MVP1 ตรวจข้อความและ build; ไม่ใช่ live account test

```gherkin
@FR-native-session-explain @AC-native-session-explain
Feature: อธิบายจบ session ใน native
  Scenario: อธิบายก่อน Sign in
    Given อยู่หน้า Server account
    When อ่านคำแนะนำใต้ฟอร์ม
    Then เห็นว่า Lock หรือ inactivity 5 นาทีเก็บ encrypted cache และใช้ Unlock saved vault ได้หลังเคย Login ออนไลน์สำเร็จ
```

## AC-native-session-finish

Feature: อธิบายจบ session ใน native · MVP: MVP1 · Latest: New

หลักฐาน: N-main lock และปุ่มบน header; สถานะ: MVP1 พฤติกรรมเดิม; ปรับข้อความ

```gherkin
@FR-native-session-explain @AC-native-session-finish
Feature: อธิบายจบ session ใน native
  Scenario: ปุ่มจบ session บอกผลจริง
    Given มี remote session ที่ปลดล็อกแล้ว
    When เลือก Lock vault
    Then ล้าง memory และแจ้งวิธี Unlock saved vault โดยไม่ลบ cache หรืออ้างว่า revoke server session
```

## AC-native-local-lock

Feature: อธิบายจบ session ใน native · MVP: MVP1 · Latest: New

หลักฐาน: N-main lock, open_vault; สถานะ: MVP1 ไม่เปลี่ยน local storage

```gherkin
@FR-native-session-explain @AC-native-local-lock
Feature: อธิบายจบ session ใน native
  Scenario: ปุ่มของ local vault ยังเป็น Lock
    Given เปิด local vault
    When เลือก Lock vault
    Then ซ่อนข้อมูลและให้ unlock จากไฟล์เดิมโดยไม่ลบ harbor.vault
```


## AC-native-monitor-remembered

Feature: เปิดหน้าต่าง native · MVP: Native · Latest: New

หลักฐาน: คำขอผู้ใช้, N-window, N-main, N-gpui; เพิ่มจากต้นแบบ

```gherkin
@FR-desktop-start-route @AC-native-monitor-remembered
Feature: เปิดหน้าต่าง native
  Scenario: เปิดบน monitor ที่ผู้ใช้ปิดแอปไว้
    Given ผู้ใช้ปิด GPUI บน monitor ที่เลือกไว้ ซึ่งอาจมีพิกัดติดลบ
    When เปิด Harbor Vault GPUI อีกครั้ง
    Then คืน monitor และ normal position/size ที่จำไว้
    And ไม่มีโค้ดบังคับเลือก monitor 2 ทั้ง GPUI และ egui reference
```

## AC-native-monitor-primary-fallback

Feature: เปิดหน้าต่าง native · MVP: Native · Latest: New

หลักฐาน: คำขอผู้ใช้, N-window, N-main, N-gpui; เพิ่มจากต้นแบบ

```gherkin
@FR-desktop-start-route @AC-native-monitor-primary-fallback
Feature: เปิดหน้าต่าง native
  Scenario: monitor เดิมไม่ได้เชื่อมต่อ
    Given monitor ที่จำไว้ไม่อยู่ในจอที่เชื่อมต่อ แต่มีจอหลัก
    When เปิด Harbor Vault GPUI
    Then หน้าต่างเปิดบนจอหลักในขนาดที่ fit แทนพิกัดนอกจอ
```

## AC-native-cache-unlock-local

Feature: Cached server unlock · MVP: native · Latest: New

หลักฐาน: N-cache, N-server, N-gpui, N-main; สถานะ: core fixture และ native form; live account ยังไม่ตรวจ

```gherkin
@FR-session-vault-unlock @AC-native-cache-unlock-local
Feature: ปลดล็อก server snapshot ในเครื่อง
  Scenario: เปิดสำเนาที่เคยยืนยันออนไลน์แล้วโดยไม่ใช้ network
    Given เคย Login และผ่าน challenge กับ sync สำเร็จจนบันทึก encrypted cache
    And Lock หรือออกจากแอปโดยเก็บ cache ไว้
    When เลือก server/email เดิมและ Unlock saved vault ด้วย master password ที่ถูกต้อง
    Then เปิดสำเนาล่าสุดโดยไม่เรียก prelogin หรือ token endpoint
    And แสดงว่าข้อมูลมาจาก cache และต้อง Sync เพื่อตรวจความเปลี่ยนแปลง
    And reprompt และ view/edit permissions ของ snapshot ยังมีผล
```

## AC-native-cache-reject-invalid

Feature: Account isolation · MVP: native · Latest: New

หลักฐาน: N-cache; สถานะ: core tests

```gherkin
@FR-session-vault-unlock @AC-native-cache-reject-invalid
Feature: ป้องกันการเปิด cache ผิดบัญชี
  Scenario: รหัสผิดหรือข้อมูลไม่ตรง
    Given มี cache ของบัญชีหนึ่งใน environment หนึ่ง
    When ใช้รหัสผิด เลือกบัญชี/region อื่น หรือแก้ metadata/ciphertext
    Then ไม่เปิดคลังและแสดง error
    And ไม่ fallback จาก Login ที่ถูกปฏิเสธไปเปิด cache อัตโนมัติ
```

## AC-native-cache-secret-storage

Feature: Encrypted persistence · MVP: native · Latest: New

หลักฐาน: N-cache; สถานะ: core tests และ source inspection

```gherkin
@FR-session-vault-unlock @AC-native-cache-secret-storage
Feature: เก็บ snapshot โดยไม่เขียน secret เป็น plaintext
  Scenario: บันทึกสำเนาหลัง auth สำเร็จ
    Given Login/challenge และ sync สำเร็จ
    When บันทึก account cache
    Then tokens account key และข้อมูลรายการอยู่ใน AES-256-GCM ciphertext
    And key แยก purpose และใช้ KDF settings เดียวกับบัญชี
    And header version endpoints email และ KDF ถูกผูกเป็น authenticated data
    And เขียน pending แบบ create-new และ rename หลัง flush โดยไม่เขียนทับ pending ค้าง
```

## AC-native-cache-sign-out

Feature: Lock และ Sign out · MVP: native · Latest: New

หลักฐาน: N-cache, N-main, N-gpui; สถานะ: core tests และ source inspection

```gherkin
@FR-session-end-safely @AC-native-cache-sign-out
Feature: ลบบัญชีที่บันทึกแยกจากการล็อก
  Scenario: Sign out เฉพาะบัญชี active
    Given ปลดล็อก server account และมี cache ของอีกบัญชีอยู่ด้วย
    When เลือก Sign out แล้วยืนยัน
    Then ลบ cache/pending ของบัญชี active และล้าง memory
    And ไม่ลบ cache อีกบัญชีหรือ local harbor.vault
    And ต้อง Login ออนไลน์ใหม่ก่อนมี cache ใหม่ โดยไม่อ้างว่า revoke token บน server
```

## AC-native-cache-online-required

Feature: Offline snapshot และ online writes · MVP: native · Latest: New

หลักฐาน: N-server; สถานะ: source inspection; refresh กับ server จริงยังไม่ตรวจ

```gherkin
@FR-vault-sync-refresh @AC-native-cache-online-required
Feature: กลับไปทำงานกับ server หลังเปิด cache
  Scenario: Sync หรือบันทึกรายการหลัง local unlock
    Given เปิดคลังจาก saved cache
    When เลือก Sync หรือบันทึกการเปลี่ยนแปลง
    Then refresh token ก่อน request แรกและเก็บ token ใหม่ใน encrypted cache
    And อัปเดต cache หลัง sync สำเร็จ
    And network/refresh/cache write failure ต้องแสดง error โดยไม่อ้างว่าเก็บงานสำเร็จ
    And ไม่มีการเข้าคิว offline write แบบเงียบ
```

## AC-native-folder-filter-tree

Feature: Nested My folders filter · MVP: native personal · Latest: New

หลักฐาน: S-folder-chip, S-folder-keyboard, N-gpui; สถานะ: source key-handler comparison และ native scene/focus/scroll ผ่าน; full Angular/pixels/OS ARIA ยังไม่รับรอง

```gherkin
@FR-vault-search-filter @AC-native-folder-filter-tree
Feature: เลือก subtree ผ่านเมนูโฟลเดอร์
  Scenario: แสดง partial และ toggle ทั้ง subtree
    Given มี Family/Kids/Toys และ Family/Pets พร้อม Work ที่เลือกไว้
    When Expand Family และ Kids แล้วเลือก Toys
    Then Family และ Kids แสดง partial โดย Work ยังถูกเลือก
    When คลิก Family ที่ partial
    Then เลือก Family และ descendants ทั้งหมดโดยเก็บ Work
    When คลิก Family ที่ selected ทั้งหมด
    Then ล้างเฉพาะ subtree ของ Family โดยเก็บ Work
    And ปุ่มพับ/ขยายไม่เปลี่ยน selection
  Scenario: ค้นหา option และนับตาม other filters
    Given ค้นหา Toys ในเมนู My folders
    Then แสดง Toys และ ancestors ที่ถูกบังคับเปิด โดยซ่อนแถวอื่น
    When คลิก Family ในผลค้นหา
    Then เลือกทั้ง subtree รวมถึงลูกที่ไม่แสดง
    And count ใช้ Search/category/exact folder route แต่ไม่ใช้ selection ของ My folders เอง
    And count รองรับ Archive และ Trash โดยไม่ตัดออกซ้ำ
  Scenario: Clear และ Lock
    When กด Clear selection
    Then ล้างเฉพาะ selection และคงเมนูไว้
    When กด Escape
    Then ปิดเมนูและคืน focus ให้ Search ของตาราง
    When กด Ctrl+L หรือเปลี่ยน route
    Then ล้าง option-search และ expansion; Lock ล้าง folder selection ด้วย
    And การกรองไม่เขียน vault และไม่เปลี่ยนสิทธิ์อ่าน credential
  Scenario: Roving tree keyboard และ scroll
    Given เปิด My folders และ focus อยู่ที่ option-search
    When กด Tab
    Then เข้าแถว active หรือแถวแรก โดย tree มีจุด Tab เดียวและยังไม่เลือกค่า
    When ใช้ ArrowUp/ArrowDown/Home/End
    Then ย้าย focus ภายในแถวที่มองเห็น ไม่ wrap และเลื่อนแถวเป้าหมายเข้าจอ
    When ใช้ ArrowRight/ArrowLeft
    Then ขยายหรือยุบแถว expandable หรือย้าย focus ไป direct child/parent ตามสถานะ
    When กด *
    Then ขยายเฉพาะ sibling ที่ expandable และยังไม่เปิด โดยคง focus และ selection เดิม
  Scenario: Selection key และ Clear focus
    Given focus อยู่ที่ parent/child/No folder
    When กด Enter หรือ Space
    Then ใช้ subtree toggle และ partial state เดียวกับคลิก โดยไม่ toggle ซ้ำ
    When ใช้ Clear selection ที่ footer
    Then ล้าง selection และคืน focus ให้ active row หรือ fallback ตามตำแหน่ง/แถวแรก
    And ถ้าไม่มีแถวเหลือให้คืน focus ที่ option-search
  Scenario: Search และ lifecycle ของ tree
    Given active row เดิมถูกย้ายหรือกรองออก
    Then ติดตาม ID ก่อน ตามด้วยตำแหน่งเดิมถ้ายังอยู่ หรือแถวแรก
    And ไม่ส่ง tree keys ไปเลือกค่าขณะ focus อยู่ในช่องค้นหา
    When ปิดเมนูแล้วเปิดใหม่
    Then option-search ว่างและ active row เริ่มใหม่ โดยคงค่าที่เลือกไว้
    When Lock vault
    Then ปิดเมนูและล้าง focus handles/search/selection ของบัญชีเดิม
```

## AC-native-folder-tree-drill

Feature: โครงต้นไม้และ folder drill-in · MVP: personal native · Latest: New

หลักฐาน: S-folder-tree, N-gpui; สถานะ: source-function comparison และ native fixture; ไม่ใช่ full source runtime/locale parity

```gherkin
@FR-vault-folder-manage @AC-native-folder-tree-drill
Feature: เปิดโฟลเดอร์ตาม tree โดยแยก total ออกจาก item scope
  Scenario: แสดง root และยอดรวมทั้ง subtree
    Given มี Family, Family/Kids, Family/Kids/Toys และ Family/Pets พร้อม active/Archive/Trash items
    When เปิด My folders
    Then แสดงเฉพาะ root และจำนวน direct child folders
    And item count รวม active items ทุก descendant โดยไม่รวม Archive/Trash
  Scenario: เปิด child card และย้อน breadcrumb
    Given เปิด Family และมี card Kids พร้อมยอดรวม Kids/Toys
    When เปิด Kids แล้ว Toys จากนั้นย้อน Kids ผ่าน breadcrumb
    Then แต่ละตารางแสดงเฉพาะ exact folder ID และ breadcrumb แสดงเฉพาะ ancestors
    And Search/chip ใช้ร่วมกับ scope; Collapse ซ่อนเฉพาะ cards
    And การนำทางและ Add child folder แล้ว Cancel ไม่เขียน vault
  Scenario Outline: โครงชื่อไม่สมบูรณ์
    Given มี <folders>
    When สร้าง tree และเปิดโฟลเดอร์
    Then ได้ผล <result>
    Examples:
      | folders | result |
      | parent หาย | รวม path ที่ขาดไว้บน node และไม่มี breadcrumb ancestor ปลอม |
      | ชื่อซ้ำคนละ ID | แยก rows/identity และ descendants อยู่กับ first matching sibling ตามลำดับ tree |
      | ชื่อว่าง | root แยกพร้อม — และไม่มี child |
      | ID ไม่อยู่ใน snapshot | unavailable และไม่ขยายเป็น All items |
  Scenario: เปลี่ยน lifecycle ขณะเปิด folder
    Given เปิด folder และไม่มี dirty draft
    When local rename สำเร็จ หรือยืนยัน Delete folder
    Then rename ติดตามชื่อใหม่ ส่วน Delete กลับ My folders
    And child paths/items/secret/lifecycle เดิมยังอยู่ และ Lock ล้าง folder route
    And dirty draft ต้องกัน child card และ breadcrumb navigation
```

## AC-native-folder-management

Feature: จัดการ personal folder · MVP: native · Latest: New

หลักฐาน: S-folder-manage, N-gpui; สถานะ: core/loopback HTTP และ native fixture; live server และ tree/drill-in parity ยังไม่ยืนยัน

```gherkin
@FR-vault-folder-manage @AC-native-folder-management
Feature: สร้าง แก้ไข และลบโฟลเดอร์
  Scenario: บันทึกโฟลเดอร์ว่างและ nested name
    Given ปลดล็อก personal vault และเปิด My folders
    When กด Add folder ระบุชื่อและ Nest folder under แล้ว Save
    Then โฟลเดอร์ยังอยู่หลัง Lock และเปิดใหม่แม้ไม่มีรายการ
    And ชื่อว่างหรือ leaf name ที่มี slash แสดง error โดยเก็บ draft
    And parent options ไม่รวมตัวเองและ descendants ของโฟลเดอร์ที่แก้ไข
    And ค้นหา parent ด้วยบางส่วนของชื่อเต็มแล้วเลือกด้วย Enter ได้ โดยไม่เปลี่ยน leaf draft
  Scenario: Rename ไม่เปลี่ยน descendants
    Given มี Work และ Work/Projects พร้อม active archived และ trashed items
    When เปลี่ยนชื่อ Work เป็น Office
    Then รายการที่อ้าง Work ยังคงอยู่ภายใต้ Office และ secret/lifecycle เดิม
    And Work/Projects ไม่เปลี่ยนชื่อโดยอัตโนมัติ
  Scenario Outline: ยืนยันการลบโฟลเดอร์
    Given เปิด Delete folder ซึ่งระบุชื่อเป้าหมาย
    When เลือก <action>
    Then ได้ผล <result>
    Examples:
      | action | result |
      | Cancel หรือ Escape | ไม่เขียนไฟล์หรือส่ง request |
      | Lock ก่อนยืนยัน | ปิด dialog ล้าง draft และไม่เริ่มลบ |
      | Delete folder | ลบเฉพาะโฟลเดอร์และย้ายรายการไป No folder โดยเก็บ items/secret/lifecycle |
  Scenario: Local failure และ remote uncertain result
    Given ยืนยัน Save หรือ Delete folder
    When local save ล้มเหลว หรือ server ปฏิเสธ หรือ sync ไม่ยืนยันผล
    Then แสดง error และไม่อ้างว่าสำเร็จ
    And local catalog/items/ไฟล์เดิมถูกเก็บไว้; server ให้ Sync ก่อน retry เมื่อไม่ทราบผล
    And ปิด action ซ้ำระหว่าง worker และ Lock ซ่อน session ได้โดยไม่อ้างว่าย้อน remote request
```

## AC-native-folder-filter

Feature: My folders · MVP: personal native vault · Latest: New

หลักฐาน: S-filter-folder, N-gpui; สถานะ: predicate/core และ native fixture; ยังไม่ใช่ live server หรือ nested tree parity

```gherkin
@FR-vault-search-filter @AC-native-folder-filter
Feature: กรองโฟลเดอร์โดยไม่แก้ vault
  Scenario Outline: ใช้ folder scope ร่วมกับตัวกรองเดิม
    Given ปลดล็อกคลัง personal และเปิด My folders
    When เลือก <selection>
    Then ตารางแสดง <result>
    And Search และ category ยังใช้ร่วมกันแบบ AND
    And encrypted vault และ account cache ไม่ถูกเขียน
    Examples:
      | selection | result |
      | ไม่มีตัวเลือก | ทุกรายการใน category ปัจจุบัน |
      | Work และ No folder | รายการใน subtree ของ Work หรือไม่มี folder |
      | folder ID A ที่ชื่อซ้ำกับ B | รายการใน subtree ของ A โดยไม่รวม B |
      | Work แล้วเอาลูกทุกตัวออก | เฉพาะ ID Work และแสดง parent เป็น partial |
      | empty หรือ unavailable folder | ไม่แสดงรายการอื่นทดแทน |
  Scenario: ปิดเมนูและล็อกอย่างปลอดภัย
    Given เลือกโฟลเดอร์และเปิดเมนู My folders
    When กด Clear selection แล้ว Escape
    Then Clear ล้างตัวเลือกทั้งหมดโดยคงเมนูไว้ และ Escape คืน focus ให้ Search
    When กด Ctrl+L ขณะเมนูเปิดหรือหลังปิดเมนู
    Then Lock vault ล้าง folder selection และซ่อนชื่อโฟลเดอร์
    And ไม่เปลี่ยนขอบเขต Empty trash หรือสิทธิ์อ่าน credential
```

## AC-native-item-reprompt-scope

Feature: Item reprompt · MVP: native personal vault · Latest: New

หลักฐาน: S-vault, S-reprompt, N-server, N-cache; สถานะ: core tests; ไม่ใช่ live policy test

```gherkin
@FR-vault-credential-read @AC-native-item-reprompt-scope
Feature: ยืนยันได้เฉพาะรายการที่เปิด
  Scenario: ตรวจ master password ก่อนใช้รายการที่ reprompt=1
    Given ปลดล็อกบัญชีที่มีรายการ A และ B ซึ่งกำหนด reprompt=1
    When ยืนยัน master password ที่ถูกต้องสำหรับ A
    Then เปิดรายละเอียด A ได้โดย B ยังถูก gate
    And เปลี่ยนรายการ ปิด drawer Sync Lock หรือเปิดจาก cache ใหม่ต้องล้าง grant เดิม
    And เก็บ grant ไว้ใน memory เท่านั้น
```

## AC-native-item-reprompt-cancel

Feature: ไม่รับผล verification ที่ยกเลิก · MVP: native · Latest: New

หลักฐาน: S-reprompt, N-server, N-gpui, N-main; สถานะ: core tests และ native worker guard

```gherkin
@FR-vault-credential-read @AC-native-item-reprompt-cancel
Feature: Verification failure และ cancellation
  Scenario Outline: ไม่เปิดค่าที่ถูกป้องกัน
    Given รายการยังไม่ได้รับ grant
    When <action>
    Then ไม่เผยหรือ copy ค่าที่ถูก gate
    And ผล worker ที่กลับมาหลัง cancel ไม่สร้าง grant ให้เปิดรายการได้

    Examples:
      | action |
      | ส่ง master password ผิด |
      | Cancel ก่อนส่ง verification |
      | Cancel verification ระหว่าง KDF ทำงาน |
      | เลือกรายการอื่นระหว่าง verification |
      | พบ reprompt type ที่ไม่รองรับ |
```

## AC-native-item-hidden-partial-edit

Feature: Hidden value และ edit permission · MVP: native personal vault · Latest: New

หลักฐาน: N-server prepare_save และ UI ทั้งสอง; สถานะ: core protocol tests; server write จริงยังไม่ตรวจ

```gherkin
@FR-vault-credential-save @AC-native-item-hidden-partial-edit
Feature: รักษาค่าที่ server ไม่ให้ดู
  Scenario: แก้ metadata โดยไม่แก้ hidden password
    Given รายการมี viewPassword=false และ edit=true
    And ผ่าน reprompt หากรายการกำหนดไว้
    When แก้ username หรือ metadata ที่มีสิทธิ์
    Then ไม่แสดงปุ่ม reveal/copy private value ที่ใช้งานได้
    And field-format ที่ไม่เปลี่ยน key คง ciphertext ของ private value และ unknown fields เดิม
    And organization blob conversion รักษาค่า private ที่รู้จักโดยไม่แสดงใน UI และแปลงผ่าน typed schema ตาม AC-vault-organization-keys
    And หาก edit=false ต้องปฏิเสธ Edit ก่อนส่ง HTTP
    And Trash/Delete และ Restore ใช้ permission ของตนเอง; legacy ที่ไม่มี permissions object ใช้ edit fallback
    And SSH agent ไม่ใช้ grant จาก drawer เพื่อข้าม reprompt
```

## AC-native-folder-assignment

Feature: Folder ID ใน item editor · MVP: native personal · Latest: New

หลักฐาน: S-folder-assignment, N-gpui, N-server; สถานะ: disposable core/loopback/cache และ native local/cached fixture; ยังไม่ตรวจ live server

```gherkin
@FR-vault-credential-save @AC-native-folder-assignment
Feature: เลือกโฟลเดอร์ในฟอร์มด้วย identity
  Scenario: เพิ่ม แก้ไข และ Clone โดยไม่สับสนชื่อซ้ำ
    Given บัญชีมีโฟลเดอร์ชื่อซ้ำแต่ ID ต่างกัน รวมถึงโฟลเดอร์ว่าง
    When เปิดฟอร์มรายการชนิดที่แก้ไขได้
    Then มี Folder selector ที่ค้นหาได้ พร้อม No folder และชื่อเต็ม
    And ชื่อซ้ำมี ID กำกับ และค่าที่ส่งใช้ ID ที่เลือกโดยตรง
    And เพิ่มจาก folder route มีโฟลเดอร์นั้นเป็นค่าเริ่มต้นโดยยังไม่ dirty
    And edit และ Clone ใช้ membership ของ source แทนชื่อหรือ route ใหม่
    And สลับ ID ที่ชื่อเหมือนกันต้องนับว่า dirty และเตือนก่อนทิ้งฟอร์ม
    And No folder ส่ง null; empty-name folder ยังส่ง ID ของตนได้
    And orphan folder ใช้ Keep current โดยคง raw folderId จนกว่าจะเลือกใหม่
    And stale ID ต้องถูกปฏิเสธก่อน HTTP โดย draft ไม่หาย
    And reprompt, hidden-value, edit/clone permission และ raw unknown fields ยังคงกติกาเดิม
```

## AC-native-folder-bulk-delete

Feature: เลือกหลายโฟลเดอร์ · MVP: native personal · Latest: New

หลักฐาน: S-folder-manage, S-folder-selection, N-gpui, N-server; สถานะ: disposable core/loopback/cache และ native fixture บน monitor 2; ยังไม่ตรวจ live server

```gherkin
@FR-vault-folder-manage @AC-native-folder-bulk-delete
Feature: ลบเฉพาะโฟลเดอร์ที่ยืนยัน
  Scenario: เลือกแถวและกรองโดยไม่ทำ selection หาย
    Given เปิดหน้า My folders และมี root rows หลายรายการ
    When เลือก Family และ Work แล้วค้นหา Family
    Then แถบล่างยังแสดง 2 selected และกล่องยืนยันแสดงชื่อทั้งสอง
    And Select all ใช้เฉพาะแถวที่ค้นพบโดยคง selection ที่ซ่อน
    And Clear visible เอาออกเฉพาะแถวที่เห็น; Clear selection เอาออกทั้งหมด
    And ปุ่ม header แสดง All หรือ Some ตามสถานะ selection ของแถวที่เห็น
    And ออกจากหน้า/Lock ล้าง selection และ snapshot ใหม่เอา ID ที่หายจาก root rows ออก
  Scenario: Cancel และการลบที่ยืนยันแล้ว
    Given เลือกหลาย root folders ที่มี active archived trashed items และ nested folders
    When Cancel หรือ Escape ในกล่องยืนยัน
    Then ไม่เปลี่ยนไฟล์และไม่ส่ง HTTP
    When ยืนยัน Delete
    Then ตรวจ unique ID และชื่อของทุก folder ก่อนเริ่ม write
    And local ใช้ atomic save เดียว; failure คง data/catalog และไฟล์เดิม
    And server หลายรายการส่ง DELETE /folders พร้อม ids ครั้งเดียว; รายการเดียวใช้ bodyless DELETE /folders/{id}
    And sync/cache ต้องยืนยันว่า folder IDs และ cipher folderId ที่อ้าง IDs เหล่านั้นหายครบก่อน success
    And contained items ไป No folder โดย secret และ lifecycle เดิมไม่เปลี่ยน
    And nested folders ที่ไม่ได้เลือกยังอยู่และไม่เกิด cipher update/delete request
    And failed/uncertain server result แสดง error และให้ sync ก่อน retry โดยไม่ส่งซ้ำอัตโนมัติ
```

## AC-native-folder-card-grid

Feature: Responsive child folders · MVP: native personal · Latest: New

หลักฐาน: S-folder-card-grid, S-folder-tree, N-gpui; สถานะ: 1,668 original-source formula cases และ native monitor-2 fixture; ไม่ใช่ full runtime/pixel/a11y parity

```gherkin
@FR-vault-folder-manage @AC-native-folder-card-grid
Feature: แสดงโฟลเดอร์ลูกตามพื้นที่จริง
  Scenario Outline: แสดงสามแถวก่อนเปิด overflow
    Given เปิด personal folder ที่มีโฟลเดอร์ลูกมากกว่า 9
    When grid มีพื้นที่วาง <columns> คอลัมน์ โดยใช้ 240px ต่อ track และ gap 12px
    Then แสดง <cards> การ์ดก่อนกด Show all
    And จำกัดสูงสุด 3 คอลัมน์ และคำนวณจาก grid ไม่ใช่ window width หรือจำนวนการ์ด
    And ชื่อยาวถูกจำกัดใน track พร้อม tooltip ชื่อเต็ม; มี icon/subtitle/count/chevron
    Examples:
      | columns | cards |
      | 1 | 3 |
      | 2 | 6 |
      | 3 | 9 |
  Scenario: เปิดและปิดรายการที่เหลือ
    Given มีโฟลเดอร์ลูกมากกว่าสามแถว
    When กด Show all
    Then append การ์ดที่เหลือใน grid เดียวและ focus การ์ดแรกที่เพิ่งแสดง
    And Enter หรือ Space เปิดโฟลเดอร์ผ่าน route/dirty guard เดิม
    And resize ยังเก็บ expanded state แต่เปลี่ยนชุด child IDs จะกลับเป็น collapsed
    And Show less คืน focus ไป trigger; ส่วนที่ซ่อนออกจาก Tab order
    And collapse ทั้ง section คืน focus ไปหัวข้อและไม่ทิ้ง draft
    And สกรอลล์หน้าเพื่อเข้าถึง Show less และ item table ที่ขนาดขั้นต่ำได้
    And native navigation/resize/Cancel/Lock ไม่เขียน vault
```

## AC-native-item-selection

Feature: เลือกหลายรายการ · MVP: native personal · Latest: New

หลักฐาน: S-item-batch, N-gpui; สถานะ: native 7/501-item fixtures เดิม และ keyboard/502-row virtual scene/500 cap ผ่าน legacy/V2 แต่ tree/global keyboard และ platform a11y ยังไม่ครบ

```gherkin
@FR-vault-search-filter @AC-native-item-selection
Feature: selection ของตารางแยกจาก drawer
  Scenario: เลือกหลายรายการแล้วค้นหา
    Given เลือก Alpha และ Beta ในตาราง
    When ค้นหา Alpha
    Then แสดง 2 selected แม้ Beta ถูกซ่อน และคำสั่งใช้ทั้งสอง IDs
    And Select all/clear visible ใช้เฉพาะแถวที่พบโดยคง hidden selection
    And Clear selection ล้างทั้งหมด; เปลี่ยน scope หรือ Lock ต้องล้าง selection
    And snapshot ใหม่คง IDs ที่ยังมีอยู่ และเอารายการที่หายหรือเลือกไม่ได้ออก
    And row checkbox ใช้ Tab/Space ได้ และถูกปิดระหว่าง editor/worker
  Scenario: เพดาน selection
    Given มีรายการที่เลือกได้ 501 รายการ
    When Select all
    Then เลือกเพียง 500 รายการโดยไม่มีการตัด IDs ตอน execute
    And รายการที่ 501 เลือกเพิ่มไม่ได้จนกว่าจะลด selection
    And เมื่อเต็ม 500 header toggle ล้างทั้งหมด รวม search-hidden rows ตาม source
    And unknown policy และ partial/restricted cipher เลือกไม่ได้
    And Space ที่ list cursor ใช้ permission และเพดาน 500 เดียวกับ checkbox
```

## AC-native-archive-batch

Feature: Archive หลายรายการ · MVP: native full personal/org · Latest: New

หลักฐาน: S-item-batch, N-server, N-gpui; สถานะ: core/loopback/cache/local rollback และ native local/cached verification; ยังไม่ตรวจ live server

```gherkin
@FR-vault-lifecycle-change @AC-native-archive-batch
Feature: Archive และ Unarchive ตาม snapshot ที่เลือก
  Scenario: Archive ที่มี reprompt
    Given เลือก full personal/org active items ที่มี current key/access และ entitlement
    When Archive และมีรายการที่ต้อง reprompt
    Then ขอ master password ใหม่ก่อนแสดงขั้นยืนยัน Archive
    And drawer grant เดิมไม่ข้ามขั้นนี้; รหัสผิดไม่เริ่ม HTTP และไม่เหลือ temporary grant
    And ขั้นยืนยันระบุ count/names รวมรายการที่ search ซ่อน
    And Cancel/Escape/Lock ก่อน execute ไม่เขียนไฟล์หรือส่ง mutation
  Scenario: Unarchive
    Given เลือกเฉพาะ archived items ที่ไม่อยู่ใน Trash แม้ premium หมดอายุ
    When Unarchive และผ่าน fresh reprompt หากต้องใช้
    Then execute โดยไม่ถาม Archive confirmation เพิ่ม และล้าง selection หลังสำเร็จ
  Scenario: preflight และผลบันทึกทั้งชุด
    Given มี unique IDs ไม่เกิน 500 ใน snapshot
    When ยืนยันคำสั่ง
    Then ตรวจ existence/current key/access/lifecycle และ entitlement อีกครั้งก่อน IO โดยไม่ต้อง edit/viewPassword สำหรับ user fields
    And unknown/stale/duplicate/mixed lifecycle/Trash targets ทำให้ไม่เริ่มทั้งชุด
    And local ใช้ atomic save เดียว; failure คง memory/catalog/ไฟล์เดิม
    And server ส่ง PUT /ciphers/archive หรือ /ciphers/unarchive พร้อม ids ครั้งเดียว
    And sync/cache ต้องยืนยันทุก ID และไม่มี per-item fallback/replay
    And fields/secret/folder/Trash เดิมคงอยู่; archived SSH/passkey ใช้งานไม่ได้
    And failed/uncertain result คง selection พร้อม error และให้ sync ก่อน retry
```

## AC-native-vault-virtual-rows

```gherkin
Feature: Hover ของตารางรายการ
Scenario: Hover ครบทั้งแถวรายการ
  Given แถวรายการสูง 56px และยังไม่ได้เปิดรายละเอียด
  When ชี้ Select ชื่อ Type หรือ My folder ของแถวนั้น
  Then พื้นหลัง #eef6ff ครอบคลุมเต็มความกว้างแถว และปุ่มชื่อไม่มีพื้นหลังเทาแยก
  And แถวข้างเคียงไม่ติดสีตาม
  When เลื่อนเมาส์ออกจากแถวที่ไม่ได้เปิดรายละเอียด
  Then พื้นหลังกลับเป็นสีปกติ
  And checkbox และการคลิกชื่อเปิดรายละเอียดยังทำงานเดิม
```

Feature: Native virtual item viewport · MVP: GPUI personal vault · Latest: Updated

หลักฐาน: S-vault-table-sizing, N-desktop; ดูผล native และข้อจำกัดใน [VERIFICATION](../VERIFICATION.md)

```gherkin
@AC-native-vault-virtual-rows @FR-native-design-align @FR-vault-search-filter
Feature: ตารางรายการแบบ virtual ตามต้นแบบ
  Scenario: รายการมากกว่า viewport และมี batch selection
    Given vault ทดสอบมี 501 รายการ และตารางใช้แถวคงที่ 56px
    When เปิดตารางและเลื่อนไปท้ายสุด
    Then สร้าง row controls เฉพาะช่วง viewport รวมแถววัดขนาดของ framework
    And รายการสุดท้ายยังเห็นและกดได้เหนือ count/batch footer
    And Name/Type/My folder ไม่ดันความสูงแถวหรือคอลัมน์ข้างเคียง
    When เลือกทั้งหมดแล้วค้นหารายการที่ 501
    Then count ใช้ผลกรองทั้งหมด และยังคง 500 selected ที่ถูกซ่อน
    And รายการที่ 501 เลือกเพิ่มไม่ได้จน clear selection
    And หลัง clear สามารถเลือกและเปิด drawer ของ ID ที่ถูกต้อง
  Scenario: กรองจากท้ายตารางและเปลี่ยน scope
    Given viewport อยู่ท้ายรายการ
    When ค้นหาได้หนึ่งรายการหรือไม่มีผลลัพธ์
    Then ไม่แสดงแถวค้างจากดัชนีเดิม และ empty state ไม่มี row measurement
    And route ใหม่เริ่มด้านบน; Lock ล้าง selection/scroll/session
    And dirty editor ยังกันการเปิด item อื่น และ Cancel confirmation ไม่เขียน vault
```

## AC-native-lifecycle-batch

Feature: Personal selected lifecycle actions · MVP: GPUI · Latest: Updated

หลักฐาน: S-item-batch-lifecycle; source และ native ใช้ flow ยืนยันร่วมกัน โดยผลตรวจอยู่ใน [VERIFICATION](../VERIFICATION.md)

```gherkin
@AC-native-lifecycle-batch @FR-vault-lifecycle-change
Feature: ย้าย Trash / Restore / ลบถาวรเฉพาะรายการที่เลือก
  Scenario: ย้ายเข้า Trash พร้อมรายการที่ Search ซ่อน
    Given เลือก personal active หรือ archived items ที่มี delete permission
    When Move to Trash และผ่าน fresh reprompt หากมี
    Then แสดง count/names ของ selected IDs ทั้งชุดก่อนยืนยัน
    And Cancel/Escape/Lock ไม่เริ่ม mutation; เปิดใหม่ต้องกรอกรหัสผ่านใหม่
    And Enter หลัง verify ไม่ยิง mutation ซ้ำ; dialog กลับมารับ Escape ได้
    When ยืนยัน
    Then เปลี่ยน trash flag ของ selected IDs เท่านั้น และคง archive/private fields
  Scenario: Restore จาก Trash
    Given เลือกเฉพาะ trashed items ที่มี restore permission
    When Restore และผ่าน fresh reprompt หากมี
    Then execute โดยไม่ถามยืนยันเพิ่ม และ archived items ยังเป็น archived
    And success ล้าง selection และปรับ SSH agent ตาม lifecycle
  Scenario: permanent Delete และผลไม่แน่นอน
    Given มี selected trashed IDs และ unselected Trash อีกหนึ่งรายการ
    When ผ่าน fresh reprompt และยืนยัน Permanently delete
    Then ตรวจ unique IDs ไม่เกิน 500, existence, known policy และ permission ก่อน IO
    And local ใช้ atomic commit เดียวพร้อม rollback เมื่อ save ล้มเหลว
    And server ใช้ bulk DELETE ids เดียวแล้ว sync/cache ยืนยันทุก ID หายไป
    And unselected Trash ยังอยู่; Empty trash คงใช้ whole-loaded-Trash snapshot แยกกัน
    And HTTP failure หรือ sync ไม่ครบต้องแสดง error และคง selection โดยไม่ replay
    And wrong password ไม่ใช้ drawer proof เดิมและไม่เริ่ม request
```

## AC-native-selected-folder-move

Feature: Personal/org Add to folder · MVP: GPUI · Latest: Updated

หลักฐาน: S-item-batch-move; ตรวจพฤติกรรมและข้อจำกัดใน [VERIFICATION](../VERIFICATION.md)

```gherkin
@AC-native-selected-folder-move @FR-vault-folder-manage
Feature: ย้าย folder membership ของรายการที่เลือก
  Scenario: fresh reprompt ก่อน searchable destination
    Given เลือก known/full personal/org items ที่ไม่อยู่ Trash รวมรายการที่ Search ซ่อน
    And selected archived item ยังย้ายได้แม้ premium หมดหรือ edit/private permission เป็น false
    When Add to folder
    Then ขอ fresh master password ก่อน selector ถ้ามี reprompt และไม่ใช้ drawer grant เดิม
    And selector แสดง No folder และ existing full folder names โดยชื่อซ้ำแยกตาม IDs
    And Cancel/Escape/Lock ก่อน Save ไม่เขียนไฟล์หรือส่ง mutation และเปิดใหม่ไม่คง password
  Scenario: บันทึกทั้งชุดและรักษาข้อมูลอื่น
    Given snapshot มี unique selected IDs ไม่เกิน 500 และ destination ยังอยู่
    When Save existing folder หรือ No folder
    Then เปลี่ยน membership เฉพาะ IDs ที่เลือก รวมรายการที่ถูกกรองซ่อน
    And ไม่เปลี่ยน private fields, archive/Trash flags, unselected items หรือ folder catalog
    And Keep/stale/missing/duplicate/over-cap/unknown policy/partial/Trash ปฏิเสธก่อน IO
    And local ใช้ atomic commit เดียวและ failure คืน memory/file เดิม
    And server ส่ง PUT /ciphers/move พร้อม ids/folderId ครั้งเดียวแล้ว sync/cache ตรวจทุก ID
    And HTTP failure หรือ sync ไม่ครบแสดง error คง selection และไม่มี replay/per-item fallback
```

## AC-native-generator-options

Feature: Personal Password / Passphrase · MVP: GPUI · Latest: Updated

หลักฐาน: S-generator-options และ EFF wordlist; ผลตรวจอยู่ใน [VERIFICATION](../VERIFICATION.md)

```gherkin
@AC-native-generator-options @FR-tools-credential-generate
Feature: สร้างค่าจาก options จริงโดยไม่สร้าง vault item
  Scenario: Password
    Given เปิด Generator ใน session ที่ปลดล็อก
    Then default เป็น 14 ตัว พร้อม upper/lower/digits และ minimum digit 1
    When เปลี่ยน classes/minimums/avoid ambiguous หรือ length
    Then regenerate จาก OS cryptographic RNG ตามชุดที่เลือกและจำนวนขั้นต่ำ
    And minimums ขยาย length เมื่อจำเป็น; ปิดทุก class คืน upper/lower
    And numeric commit อยู่ใน length 5–128 และ minimums 0–9
  Scenario: Passphrase
    Given เลือก Passphrase
    Then default มี 6 คำจาก EFF Long Wordlist ที่ bundle ครบ 7776 คำ
    When เปลี่ยน words 3–20, separator, Capitalize และ Include number
    Then regenerate ตาม options; separator ว่างหรือหนึ่งตัว; number ต่อท้ายหนึ่งคำเพียงหนึ่งหลัก
    And output ยาว wrap/scroll ได้ในหน้าต่างขั้นต่ำ
  Scenario: invalid input, Copy และ Lock
    Given มีค่าที่สร้างหรือ Copy ไว้
    When แก้ input เป็น intermediate invalid
    Then ล้าง output, owned clipboard และปิด Copy จนได้ค่าถูกต้อง
    When Copy ค่าที่ถูกต้องแล้ว Lock หรือ Switch accounts
    Then clipboard ที่แอปยังเป็นเจ้าของถูกล้างและ output/in-memory options กลับค่าเริ่มต้น
    And Unlock โหลด Password/Passphrase preferences ของบัญชีใหม่ตาม AC-generator-preferences
    And ไม่สร้าง vault item หรือ item password history และไฟล์ vault เดิม byte-identical
```

## AC-generator-preferences

Feature: จำตัวเลือก Password และ Passphrase · MVP: GPUI personal vault · Latest: New

หลักฐาน: S-generator-preferences, N-generator-preferences; สถานะ core/native แยกใน VERIFICATION.md

```gherkin
@AC-generator-preferences @FR-generator-preferences
Feature: จำตัวเลือกโดยไม่เก็บรหัสที่สร้าง
  Scenario: บัญชีเดิมหลัง Unlock
    Given บัญชี A มี Password length 32 และ Passphrase 9 คำพร้อม separator และ flags ที่ valid
    When Unlock บัญชี A และเปิด Generator
    Then โหลดตัวเลือกทั้งสองชนิดและโหมด Password/Passphrase ที่บันทึกล่าสุด
    And บัญชี B หรือ region อื่นของอีเมลเดียวกันไม่รับตัวเลือกของ A
    And ไฟล์ settings ไม่มี generated credential, website หรือ history โดย Username configuration อนุญาตตาม FR-generator-preferences
  Scenario: intermediate invalid และการบันทึกล้มเหลว
    Given มีตัวเลือกที่ save สำเร็จแล้ว
    When กรอกค่า invalid หรือไฟล์เดิม corrupt/oversize/duplicate หรือ pending ค้าง
    Then ไม่ overwrite ค่าที่ save สำเร็จหรือไฟล์ pending
    And invalid input ล้าง output/ปิด Copy; load/save failure มีข้อความแจ้ง
    And อีกโหมดใช้ค่าที่ save สำเร็จล่าสุด ไม่อ่านค่าฟอร์ม invalid ของโหมดแรก
  Scenario: Lock และ Sign out
    Given มีตัวเลือกแยกบัญชีและ generated output
    When Lock แล้ว Unlock หรือปิดแล้วเปิดแอปใหม่และ Unlock บัญชีเดิม
    Then output เดิมถูกล้างและตัวเลือก Password/Passphrase กลับมาตามที่ save
    When Sign out บัญชี A
    Then ลบตัวเลือกของ A เท่านั้นและไม่คืน session หลัง logout
    And ถ้า cleanup settings ไม่สำเร็จต้องแจ้งโดยไม่อ้างว่า logout ล้มเหลวหรือสำเร็จเงียบ
```

## AC-native-username-generator

Feature: Username Generator · MVP: GPUI · Latest: Updated

หลักฐาน: S-generator-username; ผล core/native และขอบเขตใน [VERIFICATION](../VERIFICATION.md)

```gherkin
@AC-native-username-generator @FR-tools-credential-generate
Feature: สร้าง username ตามตัวเลือกต้นแบบ
  Scenario: Random word
    Given เปิด Generator ของบัญชีที่ยังไม่เคยบันทึก Username options แล้วเลือก Username
    Then Type เริ่มที่ Random word และ Capitalize/Include number ปิด
    When เปิดตัวเลือกแล้ว Regenerate
    Then ใช้หนึ่งคำจาก EFF และ Capitalize เฉพาะอักษรแรกตามตัวเลือก
    And Include number ต่อท้ายเลขสุ่ม 4 หลักรวม leading zero ได้
  Scenario: Plus addressed email และ Catch-all email
    Given เปลี่ยน Type ด้วยเมาส์หรือคีย์บอร์ด
    When กรอก Email หรือ Domain name แล้วเปลี่ยน focus
    Then เก็บ input ทั้งค่าและสร้าง random suffix/local part 8 ตัวตาม source alphabet
    And Plus addressed email ต่อท้ายแท็กเดิม ไม่มี separator เพิ่ม
    And malformed email คืน input เดิมตาม source parser ไม่ถือเป็นการตรวจ mailbox
    And Catch-all domain ว่างหรือเพียง @ ให้ output ว่างและ Copy ใช้งานไม่ได้
    And domain ขึ้นต้น @ คง double-@ quirk ของ source ไม่แก้เงียบ ๆ
  Scenario: Clipboard และ session
    Given Copy ค่าที่สร้างแล้ว
    When เปลี่ยน Type/options/input หรือ Lock
    Then ล้าง clipboard เฉพาะเมื่อแอปยังเป็นเจ้าของ
    And Lock/unlock คืน Password default, Username Random word/flags ปิด และ email/domain ว่าง
    And vault byte-identical และไม่มี vault item/item password history/alias-service mutation
    And controls/output ยังใช้งานได้ในหน้าต่างขั้นต่ำบน monitor 2
```

## AC-native-login-generator-dialog

Feature: Login Generator dialog · MVP: GPUI · Latest: Updated

หลักฐาน: S-generator-editor; ผล runtime และขอบเขตใน [VERIFICATION](../VERIFICATION.md)

```gherkin
@AC-native-login-generator-dialog @FR-tools-credential-generate
Feature: ใช้ค่าจาก Generator ใน Login draft
  Scenario: เรียกจากช่องและยกเลิก
    Given เปิด New/Edit/Clone Login ที่สิทธิ์ปัจจุบันอนุญาต
    When Generate username หรือ Generate password
    Then dialog คง draft และเลือกเฉพาะ Username หรือ Password/Passphrase ตามช่อง
    When Cancel, Escape หรือกดปิด dialog
    Then ไม่เปลี่ยนค่าใดใน draft และคืน focus ช่องที่เรียก
    And ไม่เขียน vault หรือส่ง mutation
  Scenario: ใช้ค่าที่สร้างและบันทึก
    Given dialog สร้างค่า nonempty และไม่มี input error
    When Use this username/email/password/passphrase
    Then ตรวจ current permissions และ draft identity อีกครั้งก่อน patch เฉพาะช่องเป้าหมาย
    And password input ยัง masked; ชื่อ URL notes folder favorite และช่องอื่นคงเดิม
    And ปิด dialog คืน focus และล้าง output/owned clipboard; ยังไม่บันทึก vault
    When Save item สำเร็จแล้วเปิด vault ใหม่
    Then ค่า username/password ตรงกับค่าที่เลือก และรายการอื่นไม่เปลี่ยน
  Scenario: ข้อมูลไม่พร้อมหรือ session จบ
    Given output ว่างหรือ input invalid หรือสิทธิ์ไม่อนุญาต
    Then Use ใช้งานไม่ได้และไม่ patch draft
    When Lock ขณะเปิด dialog
    Then ปิด dialog ทิ้ง draft/output และล้าง owned clipboard
    And unlock ไม่คืน generator draft เดิม
    And บน monitor 2 ขนาดขั้นต่ำยัง scroll options และเข้าถึง Use/Cancel ได้
```

## AC-native-website-catchall-generator

Feature: Website name Catch-all · MVP: GPUI · Latest: Updated

หลักฐาน: S-generator-website; ผล differential/native และขอบเขตใน [VERIFICATION](../VERIFICATION.md)

```gherkin
@AC-native-website-catchall-generator @FR-tools-credential-generate
Feature: ใช้ URL ของ Login เพื่อสร้าง Catch-all
  Scenario: เลือก Website name
    Given Login draft มี URL และเปิด Generate username
    When เลือก Catch-all email แล้ว Website name และกรอก Domain name
    Then ใช้ hostname เต็มโดยไม่รวม userinfo/port/path/query/fragment ของ URL ที่ parse ได้
    And คง Unicode/subdomain ตามต้นแบบและไม่ใช้ random draw
    And hostname parse ไม่ได้ใช้ website input เดิมตาม source fallback
    And concatenate ตัด @ หน้า Domain name หนึ่งตัวโดยไม่ trim domain
    And Random ยังคงใช้ random local part แปดตัวและ leading-@ quirk เดิม
  Scenario: เปลี่ยน mode และ context
    Given เปิด Generator จาก Login คนละรายการหรือแก้ URL แล้วเปิดใหม่
    Then ใช้ URL แรกตามลำดับใน draft ที่ไม่ใช่ desktopapp:// และไม่ใช้ context จาก dialog เดิม
    And desktopapp:// URI ไม่เป็น website context
    When ใช้ Website name ใน standalone Generator หรือ Login ที่ URL ว่าง
    Then output ว่างและ Copy/Use ใช้ไม่ได้จนมี context และ domain
    And Random ยังสร้างได้เมื่อมี domain
  Scenario: Keyboard, Apply และ session
    Given Catch-all mode อยู่ใน dialog ขนาดขั้นต่ำบน monitor 2
    When Tab เข้ากลุ่มแล้ว Space/Enter หรือลูกศรเปลี่ยน radio
    Then แสดง focus และเลือก mode ตาม key โดยไม่ปิด dialog
    And scroll ไป Domain name ได้และ Use/Cancel ยังเข้าถึงได้
    When Use this email แล้ว Save item
    Then username ที่เปิดกลับมาตรงกับค่าที่เลือกและข้อมูลอื่นคงเดิม
    And Cancel/Lock ไม่บันทึก draft; Lock ล้าง output/owned clipboard และ reset mode/context
```

## AC-native-login-url-list

Feature: Login URL list · MVP: GPUI · Latest: Updated

หลักฐาน: S-login-uris, N-login-uris; ผล core/native และขอบเขตใน [VERIFICATION](../VERIFICATION.md)

```gherkin
@AC-native-login-url-list @FR-vault-credential-save @FR-vault-search-filter
Feature: เก็บและแก้ไข URL หลายรายการโดยรักษาข้อมูลแถวเดิม
  Scenario: legacy และ URL rows
    Given เปิด Login เก่าที่มีเฉพาะ primary URI หรือมี URL list อยู่แล้ว
    Then แสดง input อย่างน้อยหนึ่งแถวโดย legacy ที่ยังไม่แก้ไม่กลายเป็น dirty
    When Add website, Move up/down หรือ Remove
    Then focus/reveal แถวเป้าหมายและคง URL/match metadata ตามแถวที่ย้าย
    And แถวใหม่ใช้ match Default, unknown numeric match ไม่ถูกแปลงเป็นค่าอื่น
    And ไม่ลบ input สุดท้าย; ล้างค่าของแถวนั้นได้
  Scenario: Save, Search และ Generator
    Given มี URL หลายแถว รวม desktopapp:// และ Website
    When Save แล้วเปิดไฟล์กลับมา
    Then URL order, primary mirror และ metadata ถูกเก็บครบ; private fields/รายการอื่นไม่เปลี่ยน
    And Search พบจาก hostname ของ URL ที่ไม่ใช่รายการแรก ยกเว้นแถว Regular expression
    And Generator เลือก URL แรกที่ไม่ใช่ desktopapp:// ตามลำดับล่าสุดใน draft
    And Cancel/Discard/Lock ไม่เขียน draft; หน้าต่างขั้นต่ำยังใช้ row actions ได้
  Scenario: server และ cache
    Given โหลด encrypted URL rows ของ personal Login
    When เปลี่ยน URL หรือเรียงแถวแล้ว Save/Clone
    Then คง unknown row metadata จาก source index และคง match setting เดิม
    And checksum เป็น encrypted base64 SHA256 ของ URI; clone ใช้ item key ใหม่
    And duplicate/stale origin หรือ revision เปลี่ยนต้องปฏิเสธก่อน request
    And metadata-only edit ไม่เปลี่ยน hidden password; malformed match ไม่ถูกกลืนเป็น Default
    And cache เก่าที่ขาด URI list/revision อ่านจาก authenticated raw snapshot ในเครื่องได้
  Scenario: local format compatibility
    Given legacy v1 หรือ typed-URI data
    Then เปิดอ่านไม่ rewrite ไฟล์; legacy-only save ยังเป็น v1
    When บันทึก typed URI list
    Then ใช้ v2 และ authenticated version; new reader เปิดครบและ pre-feature writer ปฏิเสธ
    And แก้ header version ย้อนกลับหรือใส่ password ผิดเปิดไม่ได้
    And encoded vault เกินขีดจำกัดอ่าน 32 MiB ต้องปฏิเสธก่อน replace และ rollback memory/file
```

## AC-native-login-uri-match

| Field | Value |
|---|---|
| Requirement | FR-vault-credential-save |
| Source | S-login-uris, N-login-uris |

```gherkin
@AC-native-login-uri-match @FR-vault-credential-save
Feature: Match detection ใน Login URL แต่ละแถว
  Scenario: ตัวเลือกและค่าที่ไม่รู้จัก
    Given เปิด Login draft ที่แก้ได้และมีหลาย URL
    When Show match detection ของแถวหนึ่ง
    Then focus ไป select ที่มี Default, Base domain, Host, Exact, Never, Starts with, Regular expression ตามลำดับ
    And ค่าตรงกับ null, 0, 1, 3, 5, 2, 4 โดยไม่เปลี่ยน URL หรือแถวอื่น
    And match integer ที่ไม่รู้จักมี keep-current option และไม่ถูกแปลงเงียบ ๆ
    When Hide แล้วเปิดใหม่โดยไม่เปลี่ยนค่า
    Then draft ไม่ dirty จากการเปิดปิด UI และยังไม่เขียน vault
  Scenario: Advanced warning และการคืนค่า
    Given match เดิมเป็น Default, unknown หรือ advanced ที่ยืนยันแล้ว
    When เลือก Starts with หรือ Regular expression ที่ต่างจากค่าเดิมด้วย mouse หรือ keyboard
    Then แสดง Warning ความเสี่ยง credential พร้อม Continue, Cancel และ More about match detection
    And ยังไม่เปลี่ยนค่าที่ใช้สร้าง Item จนกด Continue
    When Cancel หรือ Escape
    Then select คืนค่าเดิมและ focus กลับ ไม่เปิด warning ซ้ำจากการคืนค่า
    When Continue
    Then เปลี่ยนเฉพาะ match ของแถวเดิมใน draft และไม่เขียนไฟล์
    And เลือก advanced ค่าเดิมซ้ำไม่แสดง warning
  Scenario: Save, reorder และ session
    Given เปลี่ยน match แล้ว Move แถวนั้น
    When Save item แล้วเปิด vault กลับ
    Then match อยู่กับ URL เดิมและ unknown metadata/private fields/แถวอื่นคงเดิม
    Given warning ยังเปิดอยู่
    When Lock vault
    Then warning และ pending selection หายพร้อม draft โดยไม่ Save
    And ยืนยันจาก dialog เก่าต้องไม่เปลี่ยนรายการหรือ session ใหม่
    And หน้าต่าง monitor 2 ขนาดปกติและขั้นต่ำเข้าถึง select และปุ่ม warning ได้
```

## AC-native-clipboard-delay

| Field | Value |
|---|---|
| Requirement | FR-settings-clipboard-delay |
| Source | S-settings, S-clipboard-delay, N-clipboard-delay |

```gherkin
@AC-native-clipboard-delay @FR-settings-clipboard-delay
Feature: Account preferences และ timed clipboard ownership
  Scenario: ตัวเลือกและ persistence
    Given เปิดบัญชีที่ยังไม่มี clipboard setting ในเครื่อง
    When ไป Settings → Account preferences
    Then Clear clipboard เริ่มที่ 5 minutes และมี Never, 10/20/30 seconds, 1/2/5 minutes ตามลำดับ
    When เปลี่ยนตัวเลือกแล้ว Lock หรือเปิดบัญชีเดิมกลับ
    Then ใช้ค่าที่บันทึกของบัญชีเดิม และอีกบัญชี/อีก server ไม่รับค่านั้น
    And ไม่เปลี่ยน vault bytes หรือ startup identity preferences
    And หน้าปกติ/ขั้นต่ำบน monitor 2 เข้าถึง select ได้
  Scenario: Expiry และ replacement
    Given ตั้ง 10 seconds แล้ว Copy จาก Login, structured field, SSH, TOTP, Notes หรือ Generator
    Then ก่อนครบเวลายัง paste ค่าได้ และครบเวลาให้ล้างเฉพาะ clipboard text ที่ยังตรงกับสำเนาของแอป
    When แอปอื่นแทน clipboard ก่อนครบเวลา
    Then เก็บข้อความใหม่ของแอปอื่นและทิ้ง ownership เดิมเมื่อหมดเวลา
    When Copy ซ้ำก่อนหมดเวลา
    Then เริ่ม deadline ใหม่ แม้ข้อความที่ Copy จะเหมือนเดิม
    And เปลี่ยน setting มีผลเฉพาะ Copy ถัดไป
  Scenario: Never และ failure
    Given ตั้ง Never แล้ว Copy
    Then ไม่ตั้ง expiry แต่ Lock/exit ยังล้างเฉพาะค่าที่แอปเป็นเจ้าของ
    Given settings เสีย/เกินขนาด/version ไม่รองรับ/มี account ซ้ำ หรือ pending write เดิม
    When เปลี่ยน setting
    Then แจ้ง error และคืน selection เดิมโดยไม่ทับไฟล์เดิม
    And เปิดบัญชีเมื่ออ่าน setting ไม่ได้ให้แจ้งเตือนและใช้ default 5 minutes
```

## AC-native-settings-dialog

| Field | Value |
|---|---|
| Requirement | FR-native-settings-dialog |
| Source | S-settings, N-gpui |

```gherkin
@AC-native-settings-dialog @FR-native-settings-dialog
Feature: Settings dialog ตาม Bitwarden Desktop
  Scenario: แท็บและ context เดิม
    Given unlock vault และเลือกรายการไว้โดยไม่มี unsaved draft
    When เปิด Settings
    Then dialog เริ่มแท็บ Security และมี Account preferences / App preferences ตามลำดับ
    And Security แสดง session, Account มี Clear clipboard, App มี SSH agent
    And ไม่แสดง setting ที่ยังไม่รองรับเป็น control ที่ใช้ได้
    When Close หรือ Escape
    Then กลับหน้าและรายการเดิมโดยไม่แก้ vault
    And เปิดใหม่เริ่ม Security และค่าที่บันทึกก่อนปิดยังอยู่
  Scenario: Keyboard และขนาดขั้นต่ำ
    Given Settings เปิดบน monitor 2 ที่ขนาดปกติหรือขั้นต่ำ
    When focus แท็บแล้วใช้ลูกศร Home End Space Enter
    Then เปลี่ยนแท็บตาม key มี focus visible และ Enter ไม่ปิด Settings
    When Tab ไป Clear clipboard แล้ว Enter เลือกค่า
    Then บันทึกแบบ immediate และแสดงผลใน dialog โดยไม่ปิด
    And Escape ขณะ dropdown เปิดปิด dropdown ก่อน; Escape ถัดไปปิด Settings
    And แท็บ/Close อยู่นอก bounded panel scroll และยังเข้าถึงได้
  Scenario: Guard และ session
    Given มี dirty draft หรือ dialog/operation อื่น
    When ขอเปิด Settings
    Then ไม่ทิ้ง draft หรือแทน dialog เดิม
    Given Settings เปิดอยู่
    When preference save fail
    Then คงค่าเดิมและแสดง error ภายใน dialog
    When SSH request เข้ามา
    Then ไม่เปิด approval ทับ Settings และ request ยังต้องผ่าน expiry/authorization ตามเดิม
    When Lock vault
    Then ปิด Settings และล้าง dialog state พร้อม session
  Scenario: Windows Allow screenshots และ confirmation
    Given ยังไม่มี capture setting และ Windows GPUI unlock แล้ว
    When เปิด App preferences
    Then Allow screenshots checked และ own window affinity เป็น WDA_NONE
    When uncheck Allow screenshots
    Then ใช้ WDA_EXCLUDEFROMCAPTURE ทันที และเปิด Can you still see this window? พร้อม OK
    And ยังไม่บันทึก preference จนกด OK หรือ Enter ภายใน 10 วินาที
    When ยืนยันแล้วปิดและเปิดแอปจาก build directory อื่นด้วย LOCALAPPDATA เดิม
    Then protection ยังคงอยู่และมีผลร่วมทุกบัญชี
  Scenario Outline: คืน capture preview ที่ไม่ยืนยัน
    Given กำลังรอ Can you still see this window? และยังไม่ persist
    When <cancel>
    Then คืนการอนุญาต capture และไม่บันทึก protection ที่ยังไม่ยืนยัน
    Examples:
      | cancel |
      | กด Escape |
      | ไม่ตอบภายใน 10 วินาที |
      | Lock vault |
      | ปิด Settings |
      | ปิด process แล้วเปิดใหม่ |
  Scenario: Capture save fail ไม่อ้างว่าจำค่าแล้ว
    Given preference ที่อนุญาต capture เดิมถูกเปิดแบบ deny-delete
    When เปิด protection และกด OK
    Then คืน own window affinity เป็น WDA_NONE และแสดง error
    And เก็บ primary/pending เดิมไว้และไม่อ้างว่าบันทึกสำเร็จ
    Given capture metadata invalid หรือมี pending ตั้งแต่ startup
    Then แจ้ง error และปิดใช้ control โดยไม่ทับไฟล์เดิม
```

## AC-native-minimize-copy

| Field | Value |
|---|---|
| Requirement | FR-settings-minimize-copy |
| Source | S-minimize-copy, N-clipboard-delay, N-gpui |

```gherkin
@AC-native-minimize-copy @FR-settings-minimize-copy
Feature: Minimize when copying to clipboard
  Scenario: Default และ persistence
    Given บัญชีใหม่หรือไฟล์ clipboard setting รุ่นก่อนที่ไม่มี minimizeOnCopy
    When เปิด Settings → Account preferences
    Then checkbox ไม่เลือกและไม่ rewrite settings จากการอ่าน
    When เปิด checkbox แล้วปิดเปิดแอปกลับ
    Then บัญชีเดิมจำค่าได้ แต่อีกบัญชี/server ไม่เปลี่ยนตาม
    And Clear clipboard delay เดิมคงอยู่; save delay ผ่าน API เก่าคง flag
    And เมื่อปิด flag serializer ไม่เพิ่ม false field ให้ไฟล์เก่า
  Scenario: Copy และ window state
    Given เปิด minimizeOnCopy และมีค่าที่ผ่าน permission/validation ให้ Copy
    When Copy จาก Login, structured field, SSH, TOTP, Notes หรือ Generator
    Then clipboard ได้ค่าก่อนหน้าต่าง minimize
    And restore แล้วอยู่หน้า/รายการเดิมโดยไม่ Lock หรือแก้ vault
    And owned clipboard หมดเวลาได้ขณะหน้าต่างยัง minimized
    When ปิด flag แล้ว Copy อีกครั้ง
    Then clipboard ได้ค่าโดยหน้าต่างไม่ minimize
    And rejected/disabled Copy หรือ clearing clipboard ไม่ทำให้ minimize
  Scenario: Failure และการตรวจรับ
    Given settings เสียหรือเขียนไม่ได้
    When เปลี่ยน checkbox
    Then แจ้ง error ภายใน Settings และคง checkbox/effective option/ไฟล์เดิม
    And unknown boolean value ต้องถูกปฏิเสธโดยไม่ overwrite
    And เปิด flag แล้ว reader รุ่นเก่าต้องปฏิเสธแทนการทิ้ง flag เงียบ ๆ
    And checkbox/hint เข้าถึงได้บน monitor 2 ที่ขนาดปกติ/ขั้นต่ำด้วย mouse และ keyboard
```

## AC-native-session-timeout

| Field | Value |
|---|---|
| Requirement | FR-native-session-timeout, FR-session-end-safely |
| Source | S-session-timeout, N-session-timeout |

```gherkin
@AC-native-session-timeout @FR-native-session-timeout @FR-session-end-safely
Feature: Session timeout
  Scenario: Presets, Custom และ persistence
    Given local vault ไม่มี session settings
    When เปิด Security
    Then default 5 minutes โดยไม่สร้างไฟล์จากการอ่าน และมี numeric source presets, Custom และตัวเลือก idle/sleep/system lock/restart/Never (OS events เฉพาะ Windows)
    When เลือก Custom
    Then เติม Hours/Minutes จากค่าที่ใช้อยู่และไม่บันทึกซ้ำเมื่อค่าไม่เปลี่ยน
    When กรอก 0 ชั่วโมง 7 นาที
    Then บันทึก 7 นาทีและเปิดแอปกลับแสดงค่าที่จำไว้โดยไม่ rewrite จากการอ่าน
    When กรอกค่าลบ/เศษ/ว่าง/นาทีเกิน 59/รวม 0/overflow
    Then แสดง error และยังใช้ค่าล่าสุดที่ valid
    And แก้กลับเป็นค่าเดิมที่ valid ล้าง error โดยไม่เขียนไฟล์ซ้ำ
  Scenario: Focus และ idle boundary
    Given ตั้ง timeout 1 minute และ view focused
    When idle นานกว่าหนึ่งนาที
    Then ยังไม่ auto-lock ตาม source focus rule
    When view เปลี่ยนเป็น inactive หลัง idle ครบเวลา
    Then Lock session และปิด Settings พร้อมล้างข้อมูลที่ต้องล้าง
    And ค่า 0 (Immediately) จาก settings เก่าใช้ idle boundary 0 เฉพาะ inactive view แต่ไม่เสนอให้เลือกใหม่
  Scenario: Scope และ failure
    Given session settings เสีย/เกินขนาด/มีบัญชีซ้ำ/pending write
    When อ่านหรือบันทึก
    Then ใช้ default พร้อมแจ้งเตือนเมื่ออ่านไม่ได้ หรือคงค่าเดิมเมื่อ save fail โดยไม่ overwrite
    And ไม่เปลี่ยน vault/clipboard/startup preference bytes จากการตั้ง timeout
    Given เปิด server account
    Then ใช้ค่าของบัญชีนั้นเอง โดยมี action Lock หรือ Log out และ organization maximum-timeout policy จำกัดตัวเลือก
    And ไม่ใช้ session setting ของ local vault กับ server
    And การเลือก Never หรือ Log out ต้องยืนยันก่อนบันทึก
    And select/custom fields/Close เข้าถึงได้บน monitor 2 ที่ขนาดปกติและขั้นต่ำ
```

## AC-native-auth-visibility

```gherkin
@AC-native-auth-visibility @FR-native-auth-visibility
Feature: Show and hide authentication passwords
  Scenario: Independent master and confirmation visibility
    Given หน้า local create vault เริ่มต้นด้วย master และ confirmation masked
    When กรอกค่าทดสอบแล้ว click eye ของ master
    Then แสดง master ค่าเดิมและเปลี่ยนเป็น eye-off
    And confirmation ยัง masked
    When กด eye ของ confirmation ด้วย keyboard
    Then แสดง confirmation โดยไม่เปลี่ยน master
    When กด eye แต่ละช่องอีกครั้ง
    Then ช่องนั้นกลับ masked โดยค่าและตำแหน่งแก้ไขยังใช้ได้
  Scenario: Credentials reset across authentication flows
    Given master แสดงอยู่ใน local หรือ server authentication
    When เปลี่ยน mode หรือเลือก saved account
    Then credential inputs ว่างและ visibility กลับ masked
    And server online และ cached-unlock ใช้ master eye control เดียวกัน
    When submit authentication
    Then busy input และ eye control disabled
    And input entity ถูกแทนที่ ล้าง credential/undo และ visibility
    And failure หรือ Lock ไม่เผย password เก่ากลับมา
  Scenario: Native layout and keyboard
    Given แอปอยู่ monitor 2 ขนาดปกติหรือขั้นต่ำ
    Then label/input/eye อยู่ครบโดย eye target อย่างน้อย 32px
    And Tab เข้าถึง eye ที่มี focus indicator และ Space/Enter toggle ได้
    And tooltip บอก Toggle visibility พร้อมชื่อช่องทั้งก่อนและหลัง toggle
    And ไม่มีการเก็บ credential ลง preference file
```


## AC-native-editor-visibility

```gherkin
@AC-native-editor-visibility @FR-native-editor-visibility
Feature: Independent visibility of item editor secrets
  Scenario: Source eye suffix in Login and structured editors
    Given Login มี password/TOTP หรือ Card/Identity มี sensitive fields
    When เปิด New/Edit/Clone ที่มีสิทธิ์
    Then แต่ละช่องเริ่ม masked พร้อม eye suffix 32px และ tooltip Toggle visibility พร้อมชื่อช่อง
    When click eye หรือ Tab แล้ว Space/Enter
    Then แสดง/ซ่อนเฉพาะช่องนั้นโดยค่าและสถานะ dirty ไม่เปลี่ยน
    And Password กับ TOTP หรือ Number กับ Security code แสดงแยกกัน
    And ช่อง non-sensitive ไม่มี eye
  Scenario: Scope and permission are checked on activation
    Given locked/busy หรือ source field ถูก server restrict
    Then input/eye ปิดและ event ที่ค้างไม่เปิดเผยค่า
    And Clone ใช้สิทธิ์ของรายการต้นทาง รวมกรณีต้นทางถูกลบหรือ Clone ไม่ได้
    And TOTP key ที่ยังไม่โหลดจาก server รุ่นเก่ายังคงปิดและไม่ถูกแก้ทับ
  Scenario: Reopen and persistence retain the original value
    Given แสดงค่าแล้ว Cancel/Lock หรือ Save โดยไม่ได้แก้ค่า
    When เปิด editor ใหม่
    Then แต่ละช่องกลับ masked และข้อมูลที่เก็บยังเหมือนเดิม
    And toggle อย่างเดียวแล้ว Cancel ไม่ถามให้ทิ้ง draft ที่ไม่เปลี่ยน
    And ขนาดปกติ/ขั้นต่ำบน monitor 2 เข้าถึง eye และ Save/Cancel ผ่าน scroll ได้
```


## AC-native-window-geometry

```gherkin
@AC-native-window-geometry @FR-native-window-geometry
Feature: Restore Windows position and size after close
  Scenario: Move is saved before close and shared across executable directories
    Given Windows GPUI ใช้ LOCALAPPDATA เดียวกันและมีจอ 2 เชื่อมต่อ
    When ย้ายไปจอ 2 และปรับขนาดแล้วหยุดอย่างน้อย 400 ms
    Then บันทึก monitor และ normal x/y/w/h โดยไม่ต้องปิดหน้าต่างก่อน
    When ปิดและเปิด build ใหม่จากอีกโฟลเดอร์
    Then คืน monitor/x/y/w/h เดิมจาก LOCALAPPDATA/Harbor Vault
    And ค่าที่เหมือนเดิมไม่เขียนไฟล์ซ้ำ
    And รับไฟล์ legacy ข้าง exe เฉพาะเมื่อ shared record ยังไม่มี โดยคงไฟล์ legacy
  Scenario: Accepted close persists geometry
    Given GPUI บน Windows ยังไม่มี window setting และใช้ OS default โดยไม่บังคับจอ
    When ย้ายและ resize หน้าต่างแล้วปิดตามปกติ
    Then เก็บ monitor identity/work-area origin, x/y/w/h และ maximized ในไฟล์แยกที่ไม่มีข้อมูล vault
    When เปิดแอปครั้งถัดไป
    Then ใช้ตำแหน่งและขนาดที่เก็บไว้ แม้ย้ายไปจอหลัก
    And ถ้า monitor เดิมถูกจัดตำแหน่งใหม่ คืนตำแหน่งสัมพัทธ์กับ work area เดิม
    And ไม่เขียนไฟล์ geometry ใหม่เพียงเพราะเปิดหรืออ่าน
  Scenario: Minimized and maximized close
    Given หน้าต่างถูกย่อหรือขยายเต็มจอ
    When ปิดและเปิดใหม่
    Then เก็บ normal bounds ไม่ใช่พิกัด minimized sentinel
    And เปิด maximized ตามสถานะเดิม แต่ไม่เปิดค้างแบบ minimized
  Scenario: Visibility, persistence failure and close guard
    Given ตำแหน่งเดิมอยู่นอกทุกจอหรือ titlebar เข้าถึงไม่ได้
    Then fit ขนาดและย้ายกลับจอหลัก
    Given shared หรือ legacy geometry เสีย/เกินขนาด/overflow
    Then ยังเปิดหน้าต่างและใช้งาน vault ได้ตาม auth เดิม โดยแสดง placement notice แยกจาก auth error
    And ไม่ overwrite ไฟล์เดิม แม้ geometry ที่จะ save เหมือนเดิม
    And Lock/Unlock ไม่ล้าง placement notice และ capture preference อ่านจาก sidecar ของตนเองได้
    Given LOCALAPPDATA หาย/relative หรือสร้าง directory ไม่ได้
    Then เปิดหน้าต่างพร้อม unavailable notice และไม่อ้างว่า restore/save ตำแหน่งสำเร็จ
    Given draft เปลี่ยนและ close ถูกปฏิเสธ
    Then ไม่ทิ้ง draft และ geometry ที่บันทึกจาก move/resize ยังคงอยู่
```

## AC-native-reprompt-dialog

```gherkin
@AC-native-reprompt-dialog @FR-native-reprompt-dialog @FR-vault-credential-read
Feature: Native master password confirmation dialog
  Scenario: Source dialog and independent keyboard controls
    Given personal server cache มี protected item ที่ยังไม่มี grant
    When เปิดรายการ
    Then เปิด dialog Master password confirmation พร้อม source description และ autofocus ช่อง Master password ที่ masked
    And private underlay ไม่แสดงรายละเอียดก่อนผ่าน proof
    When ใช้ Tab/Space/Enter ที่ปุ่ม eye
    Then toggle เฉพาะ mask โดยไม่เริ่ม proof
    When กด Enter ในช่องรหัสผ่านหรือกด OK
    Then ตรวจ required ก่อนเริ่ม worker
    And wrong password คง dialog/error พร้อม input ใหม่ที่ว่างและ masked
    And correct password ปิด dialog แล้วให้สิทธิ์เฉพาะ target เดิม
  Scenario: Cancel and lifecycle preserve authorization boundaries
    Given verification กำลังทำงาน
    Then input/eye/OK ปิด แต่ Cancel/Escape ยังใช้งานได้
    When ยกเลิกก่อน worker กลับมา
    Then ล้าง input/undo/visibility และไม่รับ grant ที่กลับมาช้า
    And เปิด protected item อีกครั้งต้องกรอกรหัสผ่านใหม่
    And เปลี่ยน item/Lock/cache reopen ไม่ใช้ grant ของรายการเก่า
    And hidden/read-only ไม่ถูกข้ามด้วย successful proof
    Given protected draft ที่เปลี่ยนและต้อง verify ใหม่
    When กด Cancel/Escape
    Then คง draft ที่ซ่อนและขอ Discard หรือ Keep โดยไม่ทิ้งข้อมูลเอง
  Scenario: Native layout and persistence
    Given หน้าต่างปกติหรือขั้นต่ำ
    Then field/eye/OK/Cancel/error อยู่ใน dialog ที่เข้าถึงได้
    And Settings/navigation/SSH dialog ไม่ซ้อนทับ reprompt
    And proof/cancel ไม่แก้ encrypted cache หรือเก็บ credential/grant ลง preference file
```

## วิธีตรวจรับ

| ขอบเขต | วิธี |
|---|---|
| MVP1 | ตรวจข้อความ native และ build พร้อม diagnostics เดิม |
| ต้นแบบ | ใช้ original runtime และบัญชี disposable แล้วบันทึกผลแต่ละ AC |
| Server Rust | ทดสอบทั้ง US/EU/self-hosted บน nonprod ตามบัญชีที่อนุญาต |
| OS integration | ตรวจเครื่องจริง; crypto diagnostics อย่างเดียวไม่พอ |
| การทำลายข้อมูล | Scenario ถาวรหรือ remote mutation ต้องมีข้อมูลทดสอบและสิทธิ์เฉพาะก่อนรัน |

## AC-generator-history

Feature: ประวัติค่าที่สร้าง · MVP: Native personal accounts · Latest: Updated

หลักฐาน: S-generator-history, N-generator-history; ขอบเขตที่ตรวจจริงอยู่ใน VERIFICATION.md

```gherkin
@AC-generator-history @FR-generator-history
Feature: Encrypted generated credential history
  Scenario: Track generated values without changing vault items
    Given เปิด Generator หรือ Generate ใน Login draft ของบัญชีที่ Unlock
    When สร้างค่าใหม่สำเร็จ
    Then เพิ่ม value/category/date และ optional algorithm ไว้หน้าสุดและเก็บไม่เกิน 200
    And exact duplicate ข้าม category ไม่เพิ่มหรือเปลี่ยนวันที่/ลำดับ
    And เปิด Unlock บนหน้า Vault อย่างเดียวไม่สร้าง history
    And Cancel draft ไม่แก้ vault item แต่ไม่ลบ generated history ที่บันทึกแล้ว
  Scenario: Account encryption and write failure
    Given history ใช้ authenticated encryption แยก purpose/account และ padding 2048 bytes
    Then public settings ไม่มี generated credential หรือ history
    When key ผิด ไฟล์เสีย หรือเขียนไฟล์ไม่ได้
    Then แจ้ง error โดยคงไฟล์เดิมและไม่เผย plaintext ใน error/Debug
    And generated output ที่ถูกต้องยังใช้งานได้แม้บันทึก history ไม่สำเร็จ
  Scenario: Read and copy current history
    Given เปิด Generator history ของบัญชีปัจจุบัน
    Then แสดงค่าที่ไม่ว่างด้วย colored monospace พร้อมวันที่และ Copy label ตาม algorithm/category
    And raw empty-value entry ไม่แสดงแถวแต่ยัง Clear ได้
    And stale account/epoch/row fingerprint หรือ Lock ห้าม Copy
  Scenario: Nested clear confirmation
    Given เปิด history ซ้อนบน draft generator และ history ไม่ว่าง
    When กด Clear history แล้ว Escape
    Then ยกเลิก confirmation และคง history พร้อมคืน focus ให้ history
    When กด Enter ขณะ focus อยู่ที่ Cancel
    Then ยกเลิกโดยไม่ล้าง history
    When กด Tab ไปที่ปุ่ม Clear history แล้วกด Enter
    Then เก็บ encrypted empty history และปิดเฉพาะ confirmation
    And Clear ของ empty history ใช้งานไม่ได้
    When กด Escape ที่ history
    Then กลับ draft generator โดยไม่ทิ้ง draft
  Scenario: Lock, restart and logout lifecycle
    Given มี encrypted history ของสองบัญชีหรือสอง region
    When Lock ขณะ draft/history/confirmation เปิดอยู่
    Then ปิดทุก dialog และ stale callbacks อ่าน/Copy/Clear ไม่ได้
    When Unlock หรือเปิด process ใหม่ด้วยบัญชีเดิม
    Then อ่าน history เดิมได้โดยไม่ rewrite เพียงเพราะอ่าน
    When Sign out
    Then ลบเฉพาะ history ของบัญชีปัจจุบันและไม่ลบอีกบัญชี
    And cleanup failure ต้องแจ้งหลัง session ถูก Lock แล้ว
```

## AC-export-csv

Feature: ส่งออก Bitwarden CSV · MVP: Native local vault · Latest: Updated

หลักฐาน: S-export-csv, N-export-csv; ผล source/core/native แยกใน VERIFICATION.md

```gherkin
@AC-export-csv @FR-export-csv @FR-tools-vault-export
Feature: Personal Bitwarden CSV export
  Scenario: Format choice and data loss notice
    Given เปิด Export vault ของ unlocked local vault
    Then เริ่มที่ Bitwarden (.json) และเลือก Bitwarden (.csv) ได้
    And CSV notice ระบุ Login/Note เท่านั้นและข้อมูลที่สูญหายก่อนส่งออก
    When เลือก CSV แล้วกด Export vault พร้อม master password
    Then ใช้นามสกุล csv และ freeze format เดิมตลอด picker/worker
    And ระหว่าง busy เปลี่ยน format หรือส่งงานซ้ำไม่ได้
  Scenario: Source rows and fields
    Given มี Login/Note/Card/Trash และ custom fields หลายชนิด
    When ส่งออก CSV สำเร็จ
    Then มีเฉพาะ personal Login/Note ที่ไม่อยู่ Trash ตามลำดับเดิม
    And header และ CRLF/quoting ตรง PapaParse 5.7.0 รวม comma/quote/newline/BOM/leading-trailing space
    And field value ที่ไม่มีค่าเป็นข้อความว่างและ Linked ไม่ resolve เป็นค่ารหัสผ่าน
    And login_uri join ด้วย comma, archivedDate เป็น UTC milliseconds และ favorite false ว่าง
    And รายงานจำนวน rows/folders ที่ส่งออกจริงและ vault byte-identical
  Scenario: Empty and omitted-only vaults
    Given ไม่มี Login/Note ที่ส่งออกได้
    When ส่งออก CSV
    Then สร้างไฟล์ว่างไม่มี header และรายงาน 0 items/0 folders
  Scenario: Authentication, cancellation and no overwrite
    Given locked/password ผิด/ยกเลิกก่อน commit
    Then ไม่สร้างไฟล์ส่งออกและไม่อ้างสำเร็จ
    Given ไฟล์ปลายทางมีอยู่แล้ว
    Then คง bytes เดิมและแจ้งให้เลือกชื่อใหม่
    And cancel หลังเริ่ม commit ถูกปฏิเสธและ close รอ worker ตาม transfer gate เดิม
    And IO write failure แจ้งว่าอาจเหลือ partial plaintext
  Scenario: Reopen and compatibility
    Given ส่งออกแล้ว Lock หรือปิด/เปิด backend ใหม่
    Then vault ไม่เปลี่ยนและ CSV เดิมยังสร้างซ้ำได้
    And เปิด Export dialog ใหม่กลับ JSON โดย JSON APIs และผลส่งออกเดิมไม่เปลี่ยน
```

## AC-import-csv

Feature: นำเข้า Bitwarden CSV · MVP: Native local vault · Latest: Updated

หลักฐาน: S-import-csv, N-import-csv; source/core/native และข้อแตกต่างใน VERIFICATION.md

```gherkin
@AC-import-csv @FR-import-csv @FR-tools-vault-import
Feature: Atomic personal CSV import
  Scenario: Choose format and file
    Given เปิด Import data ของ unlocked local vault
    Then เริ่มที่ Bitwarden (.json) และเลือก Bitwarden (.csv) ได้
    When ยืนยันการเลือก format
    Then ล้าง path เดิมและต้องเลือกไฟล์อีกครั้ง
    And picker result ของ format เก่าห้ามแทน path ปัจจุบัน
    When เริ่ม import CSV
    Then worker ใช้ format snapshot เดิมและ busy controls ปิด
  Scenario: Source parsing and mapping
    Given personal CSV ใช้ comma/tab/pipe/semicolon/record separator/unit separator
    Then sniff ตาม source ten-row score และรักษา quote escapes/newline/Unicode
    And aliases username/password/totp/uri ใช้เมื่อ primary empty string
    And name ที่ว่างเป็น --, favorite nonblank ที่ไม่ใช่ 0 เป็น true และ type note ไม่สน case
    And fields แยกด้วย delimiter : space ตัวสุดท้ายและเป็น Text; URI trim/http-prefix/1000 UTF-16 units
    And folder backslash/leading slash ถูก normalize พร้อม parents และ reuse ชื่อเดิม
  Scenario: Atomic validation and recoverable error
    Given มีข้อมูลเดิมและไฟล์ quote/width/UTF-8/date ผิดหรือ unsupported reprompt
    When Import
    Then คลังและรายการใน memory เดิมไม่เปลี่ยน และ error ไม่เผย secret จากไฟล์
    And pending save เดิมถูกเก็บไว้และ import ล้มเหลวทั้งชุด
    And เกิน 32 MiB/4096 columns/100000 items ต้องไม่ import บางส่วน
  Scenario: Additive import and restart
    Given CSV ถูกต้องและมี archived Login/Note กับ custom fields
    When import และนำเข้าไฟล์เดิมซ้ำ
    Then เพิ่มรายการด้วย IDs ใหม่ทุกครั้งโดยไม่แทนที่รายการเดิม
    And archive date/fields/folder ยังอยู่หลัง Lock และเปิด vault ใหม่
    And JSON import API เดิมยังใช้ได้
  Scenario: Cancel and session lifecycle
    Given picker หรือ worker ยังไม่เริ่ม commit
    When Cancel หรือ Lock
    Then ไม่รับผลที่กลับมาช้าและไม่ import เพิ่มภายหลัง
    And Lock ปิด transfer dialog และล้าง path/password
    Given commit เริ่มแล้ว
    Then Cancel/close ใช้ transfer gate เดิมและไม่อ้างว่า rollback การเขียนที่สำเร็จ
```

## AC-background-personal-sync

หลักฐาน: S-background-sync, N-background-sync; source/HTTPS-loopback/native scope ใน VERIFICATION.md

```gherkin
@AC-background-personal-sync @FR-vault-sync-refresh @FR-session-end-safely
Feature: Periodic personal server refresh without disrupting user activity
  Scenario: Desktop cadence and encrypted timestamp
    Given cached Unlock หรือ online Login สำเร็จ
    Then ไม่เริ่ม periodic request ก่อน check รอบ 5 นาที และ cached Unlock ไม่ต่อ network ทันที
    Given last successful Sync ยังไม่ถึง 6 ชั่วโมง
    Then ไม่เรียก revision API ในรอบนั้น
    When ถึง threshold 6 ชั่วโมง
    Then ตรวจ account revision ก่อน full Sync
    And manual Sync ยังคง forced แม้ timestamp ใหม่
    And cache เก่าไม่มี timestamp อ่านได้โดยไม่ rewrite และ full Sync เมื่อถึงรอบ
  Scenario: Revision, persistence and permissions
    Given revision เดิมหรือเก่ากว่า last_sync
    Then ไม่โหลด vault ซ้ำ และเลื่อน authenticated last_sync โดยไม่ล้าง item grant
    Given revision ใหม่
    Then โหลดและถอด snapshot ครบก่อนเปลี่ยน display และล้าง grant ตาม full Sync เดิม
    Given revision/network/decryption error หรือ pending cache write
    Then แจ้ง failure และไม่เลื่อน timestamp ที่ใช้หรือใน cache
    And failed read ไม่เปลี่ยน loaded snapshot; cache save failure คง encrypted cache เดิมและอาจมี decoded memory ใหม่เหมือน manual Sync
  Scenario: Quiet worker, draft and Lock
    Given editor, dialog, folder popover, SSH approval หรือ worker อื่นเปิดอยู่
    Then defer background Sync โดยไม่ทิ้ง draft หรือปิด UI นั้น
    When background worker เริ่มและจบ
    Then ไม่รีเซ็ต idle หรือเปิด Working toast และคง status เดิมแม้ selection ถูก reconcile
    When Lock ระหว่าง request
    Then ล้าง private UI ทันทีและไม่รับ late result เป็น unlocked session
    And encrypted snapshot ที่รับสำเร็จยังอ่านได้ผ่าน cached Unlock ครั้งถัดไป
  Scenario: Account deletion and failure
    Given revision API แจ้ง accountDeleted ด้วยค่าติดลบ
    Then Sign out เฉพาะ active account และล้าง private view
    And ไม่ลบ local vault หรือ cache ของบัญชีอื่น
    Given ลบ active cache ไม่สำเร็จ
    Then session ยังคง Locked และรายงาน error โดยไม่อ้างว่าลบไฟล์สำเร็จ
```

## AC-server-personal-export

หลักฐาน: S-server-export, N-server-export; SDK/source/core/native แยก scope ใน VERIFICATION.md

```gherkin
@AC-server-personal-export @FR-server-export
Feature: Export an authenticated personal server snapshot
  Scenario: Policy and legacy cache gates
    Given server snapshot เก่าที่ไม่มี policy หรือ policy payload ไม่สมบูรณ์
    When เปิด Export vault
    Then แสดงเหตุผลให้ Sync และปิด submit โดยไม่ถือว่าไม่มีข้อห้าม
    Given policy Disable personal vault export หรือ Organization data ownership มีผล
    Then backend และ form ปฏิเสธ export ก่อนสร้างไฟล์
    And normalization/membership/role/provider/restricted-type exemptions ตรง pinned SDK
  Scenario: Fresh authentication and complete content
    Given supported personal snapshot ทั้ง 8 ชนิดและ master password ถูกต้อง
    When ส่งออก JSON
    Then ถอด raw fields ด้วย account/per-cipher key โดยไม่ใช้ redacted UI snapshot
    And เก็บ item/folder IDs, dates, custom fields, URI match, passkeys และ password history ตาม source model
    And export ไม่ให้หรือล้าง item verification grant และไม่แก้ encrypted cache
    Given master ผิดหรือ item จำกัด sensitive access/unknown reprompt หรือข้อมูลเสีย/blob format ที่ไม่รองรับ
    Then ไม่สร้างไฟล์ใหม่และแจ้ง failure โดยไม่เผยค่า credential
  Scenario: Scope, restrictions and formats
    Given restricted type หรือ gated personal rows พร้อม org/Trash rows
    Then export ตัดรายการเหล่านั้นและแสดงจำนวน restricted/gated ที่ถูกตัดก่อนและหลังงาน
    When เลือก CSV
    Then ส่งออก Login/Note เท่านั้น พร้อม notice และ source bytes/CRLF/quoting
    When เลือก password-protected JSON
    Then ใช้ KDF ของบัญชีที่ authenticated พร้อม salt/IV/validation ใหม่ และ SDK เปิด payload ได้
    And read-only row ที่อนุญาต sensitive access ส่งออกได้ แต่ remote Import ยังปิด
  Scenario: Native worker and lifecycle
    Given master/file credentials ถูก capture ก่อน picker/worker
    When ช่องกรอกเปลี่ยนภายหลัง
    Then ใช้ค่าที่ capture และล้าง input/undo/visibility เมื่อจบ
    When Lock หรือ Cancel ก่อน commit
    Then ไม่รับ late picker/worker และไม่สร้างไฟล์ภายหลัง
    And no-overwrite, size และ commit gates ใช้ writer เดิม
```

## AC-transfer-protected-json

Feature: Password-protected JSON · MVP: Native local vault · Latest: Updated

หลักฐาน: S-transfer-protected, N-transfer-protected; ผล SDK/core/native และข้อจำกัดใน VERIFICATION.md

```gherkin
@AC-transfer-protected-json @FR-transfer-protected
Feature: Portable password-protected personal JSON
  Scenario: File password and confirmation before export
    Given เปิด Export vault และเลือก password-protected JSON
    Then แสดง File password/Confirm file password และ Master password แยกกัน
    And eye ของ file fields เปลี่ยน mask พร้อมกันโดยไม่เปลี่ยน master visibility หรือค่า
    When รหัสไฟล์ว่างหรือ confirmation ไม่ตรง
    Then ไม่เปิด save picker และไม่เริ่ม worker
    When submit ที่ถูกต้อง
    Then capture master/file password แยกใน zeroizing owners และล้าง inputs/undo/visibility
    And filename ใช้ bitwarden_encrypted_export และนามสกุล json
  Scenario: SDK-compatible protected export
    Given local vault และ master password ถูกต้อง
    When ส่งออกสำเร็จ
    Then envelope มี encrypted/passwordProtected true, salt 16 random bytes แบบ Base64 และ PBKDF2 600000
    And validation UUIDv4 กับ data ใช้ authenticated type-2 CBC คนละ IV และเปิดได้ด้วย pinned SDK
    And payload ตรง JSON export เดิม, vault bytes ไม่เปลี่ยน และไม่สร้าง plaintext temp file
  Scenario: Protected import and source KDF bounds
    Given password-protected PBKDF2 หรือ Argon2id export ของ personal vault
    When ใส่รหัสไฟล์ถูกต้อง
    Then ใช้ literal salt, source KDF bounds และ HKDF enc/mac ก่อนตรวจ validation/data
    And stage metadata ด้วย parser เดิมก่อนเพิ่ม fresh IDs และ one commit
    Given KDF ผิด/nonnumeric/out-of-bounds หรือ flags ผิด
    Then ไม่ derive ด้วย cost นอกขอบเขตและไม่ import บางส่วน
  Scenario: Wrong credentials and storage failures
    Given master password ผิด หรือ file password ผิด หรือ MAC validation/data ถูกแก้
    Then ไม่สร้าง export ใหม่หรือแก้คลังเดิม และ error ไม่เผยรหัส/ค่าที่ถอดรหัส
    Given pending ค้างหรือ export path มีอยู่แล้ว
    Then เก็บ bytes เดิมและรายงาน failure โดยไม่ overwrite
    And encoded/decrypted file เกิน 32 MiB ต้อง fail ก่อน commit
  Scenario: Snapshot, Cancel, Lock and reopen
    Given picker หรือ worker ใช้ protected format/passwords ที่ capture แล้ว
    When ช่องกรอกหรือ selection เปลี่ยนภายหลัง
    Then ไม่เปลี่ยนรหัส/format ของงานเดิม
    When Cancel หรือ Lock ก่อน commit
    Then ยกเลิก late picker/worker และล้าง master/file/confirm inputs พร้อม visibility
    And Unlock/backend reopen อ่านรายการที่ import สำเร็จไว้ได้และไม่คืนรหัสไฟล์
    And JSON/CSV APIs และ no-overwrite/cancel-after-commit gates เดิมยังคงทำงาน
```

## AC-native-login-continuation

Feature: Native new-device และ Authenticator · MVP: personal legacy crypto · Latest: Updated

หลักฐาน: src/login_challenge.rs, desktop.rs, gpui_preview.rs; source/HTTPS/native ใน VERIFICATION.md

```gherkin
@FR-auth-challenge-complete @AC-native-login-continuation
Feature: ยืนยันอุปกรณ์ใหม่ก่อนเปิดคลัง
  Scenario: ยืนยันรหัสอีเมลแล้วต่อ Authenticator
    Given HTTPS identity ส่ง new-device challenge หลัง password grant
    When Resend แล้วกรอกรหัสผิดก่อนกรอกรหัสถูก
    Then retry และ Resend ไม่ยืด deadline 5 นาทีและยังไม่มี account cache
    When server ขอ Authenticator ต่อและผู้ใช้กรอกรหัสถูก
    Then ส่ง proof เดิมพร้อม code และเปิดคลังหลัง token key Sync และ commit สำเร็จ
  Scenario: หมดอายุและยกเลิก
    Given pending challenge หรือ worker ที่ยังไม่ผ่าน commit gate
    When deadline หมดก่อนรับ token หรือเลือก Back Escape Lock
    Then ล้างช่องและ proof ไม่รับ late unlocked result และไม่เปลี่ยน cache เดิม
  Scenario: ได้ token ก่อนหมดอายุระหว่างรอ Sync
    Given server รับ code และส่ง token ก่อน deadline
    When Sync ยังไม่เสร็จและเลย verification deadline
    Then ไม่หมดอายุ challenge ระหว่าง Sync แต่ manual Cancel ก่อน commit ยังป้องกัน cache ได้
  Scenario: server ส่ง flow ที่ยังไม่รองรับ
    Given unsupported provider SSO ForcePasswordReset KeyConnector หรือ token type ที่ไม่รองรับ
    When login completion ประเมินผล
    Then ไม่เปิดคลังและไม่สร้าง authenticated cache
```

ขอบเขต: source/HTTPS fake/native method-render เท่านั้น; Email 2FA เพิ่มใน AC-native-email-twofactor; provider อื่น/SSO
และหน้าเปลี่ยน password ยังไม่รองรับ; physical keyboard/paste/pixels/a11y ยังไม่ยืนยัน.

## AC-native-email-twofactor

Feature: Email 2FA และเลือกวิธี native · MVP: personal password login · Latest: Updated

หลักฐาน: source DefaultTwoFactorService/Email component/request/API; HTTPS/core/native ใน VERIFICATION.md

```gherkin
@FR-auth-challenge-complete @AC-native-email-twofactor
Feature: Email 2FA ก่อนเปิดคลัง
  Scenario: ส่งรหัสอีเมลครั้งแรกแล้ว retry
    Given identity แจ้ง Email provider 1 พร้อม masked email
    When เปิดหน้า Email 2FA
    Then ส่งอีเมลอัตโนมัติครั้งเดียวด้วย password/device proof โดยไม่มี bearer และยังไม่มี cache
    When delivery ล้มเหลวหรือกรอกรหัสผิด
    Then คง challenge ให้ Resend หรือ retry โดยไม่ต่ออายุ deadline
    When กรอกรหัสถูก
    Then trim code ส่ง provider 1 และเปิดคลังหลัง token key Sync และ commit สำเร็จ
  Scenario: เลือกสลับ Authenticator กับ Email
    Given server แจ้งสองวิธีที่รองรับ
    Then default เป็น Authenticator และ modal เรียง Email ก่อน Authenticator app
    When เลือก Email แล้วสลับไปกลับ
    Then ล้าง code ทุกครั้งแต่ไม่ส่งอีเมลอัตโนมัติซ้ำและไม่ต่ออายุ deadline
    When Escape ใน modal
    Then ปิด modal โดยยังคง login challenge
  Scenario: ยกเลิกหรือหมดอายุระหว่างเลือกหรือส่งอีเมล
    Given method modal เปิดหรือ automatic send ยังรอผล
    When หมดอายุ challenge หรือเลือก Back หรือ Lock
    Then ปิด modal ล้าง code/method/hint/proof และ late reply ไม่เปิดคลังหรือเปลี่ยน cache เดิม
  Scenario: new-device ตามด้วย Email 2FA
    Given server ขอ new-device OTP ก่อน Email provider
    When ผู้ใช้ยืนยันทั้งสองขั้น
    Then เก็บ device OTP ใน memory เพื่อส่งร่วมขั้นถัดไปและเปิดคลังเมื่อครบ
```

Windows remember ดู AC-native-remember-device; provider อื่น/recovery/SSO และ physical keyboard/paste/pixel/a11y ยังไม่รับรอง.

## AC-native-yubikey-login

Feature: YubiKey OTP sign-in · MVP: personal password login · Latest: Updated

หลักฐาน: S-yubikey-login, N-yubikey-login; source/HTTPS/native ใน VERIFICATION.md

```gherkin
@FR-auth-challenge-complete @AC-native-yubikey-login
Feature: ยืนยันด้วย Yubico OTP security key
  Scenario: Login ด้วย provider 3
    Given identity แจ้ง YubiKey provider 3
    Then เปิดหน้า Two-step login พร้อม instruction และ Verification code แบบ masked/focused โดยไม่มี Resend
    When กรอก OTP แล้วกด Enter หรือ Continue
    Then trim รอบ code โดยไม่เปลี่ยน case และส่ง token request ครั้งเดียวด้วย provider 3
    And เปิดคลังหลัง token key Sync และ commit สำเร็จเท่านั้น
  Scenario: เลือกวิธีที่ server รองรับ
    Given server แจ้ง Authenticator Email และ YubiKey
    Then default เป็น YubiKey และ chooser เรียง Email Authenticator YubiKey
    When สลับวิธี
    Then ล้าง code/undo/focus ใหม่และ mask เฉพาะ YubiKey โดยไม่ต่ออายุ deadline
  Scenario: OTP ผิด หมดอายุ หรือยกเลิก
    Given pending YubiKey challenge หรือ worker ที่ยังไม่ผ่าน commit
    When code ว่างหรือผิด หมดอายุ หรือเลือก Cancel หรือ Lock
    Then ค่าว่างไม่ส่ง request รหัสผิดให้ retry และ expiry/Cancel ล้าง proof โดย late reply ไม่เปิดคลังหรือแก้ cache เดิม
  Scenario: new-device OTP ต่อ YubiKey และ cached Unlock
    Given server ขอ new-device OTP ก่อน YubiKey
    When ยืนยันครบทั้งสองขั้น
    Then คง device proof ใน memory ไปขั้น YubiKey และสร้าง cache หลัง authentication สำเร็จ
    When Lock แล้ว Unlock saved vault ด้วย master password
    Then ใช้ cache โดยไม่มี identity request
```

ขอบเขต: HTTPS fake และ native key dispatch/mask configuration; hardware YubiKey/OS input/NFC,
pixels/a11y, recovery/SSO ยังไม่รับรอง; WebAuthn เพิ่มภายหลัง (ตรวจด้วย software key เท่านั้น), Duo ไม่รองรับ; Windows remember ดู AC-native-remember-device.

## AC-native-remember-device

Feature: จำ 2FA บนอุปกรณ์ Windows · MVP: native personal password login · Latest: Updated

หลักฐาน: S-remember-device, N-remember-device; source/DPAPI/HTTPS/native restart ใน VERIFICATION.md

```gherkin
@FR-auth-remember-device @AC-native-remember-device
Feature: Remember two-step login
  Scenario: เลือกจำอุปกรณ์และ Login ใหม่หลัง Sign out
    Given Authenticator Email หรือ YubiKey challenge และ checkbox เริ่ม unchecked
    When เลือกจำอุปกรณ์แล้วส่ง OTP ถูก
    Then ส่ง remember=1 และเก็บ issued token แบบ DPAPI หลัง authentication และ commit เท่านั้น
    When Sign out แล้วเปิด process ใหม่เพื่อ Login ด้วย password
    Then คง remember proof และส่ง provider 5 remember=0 โดยยังไม่เปิดคลังก่อน server key และ Sync ผ่าน
  Scenario: token เก่าถูกปฏิเสธและ server ขออุปกรณ์ใหม่
    Given มี remember proof ของบัญชี/server/device นี้
    When server ส่ง nonempty 2FA providers
    Then ล้าง scoped proof และแสดงวิธีที่รองรับ
    When server ขอ new-device OTP แทน
    Then ยังต้องยืนยัน device และคง remember proof สำหรับคำขอถัดไป
  Scenario: retry และเปลี่ยนวิธี
    Given checkbox checked บน pending 2FA
    When code ผิด
    Then คง choice และ deadline เดิมโดยยังไม่มี remembered token ใหม่
    When เปลี่ยน method หรือ Lock หรือเปลี่ยน account/mode
    Then reset choice และไม่ใช้ remember checkbox บน new-device route
  Scenario: ผิด scope ไฟล์เสีย เขียนไม่สำเร็จ หรือ Cancel
    Given remembered proof ถูกสลับ account/server/device หรือเสียหาย
    Then ไม่ใช้ proof นั้นและรายงาน read error พร้อม online verification
    When remembered write ล้มเหลวหลัง authenticated cache commit
    Then คง authenticated success และแจ้ง save failure แยกโดยเก็บ previous/pending bytes
    When Cancel ก่อน commit หรือ key/Sync ไม่สำเร็จ
    Then ไม่บันทึก remembered proof หรือ authenticated cache ใหม่
```

server ตัดสินอายุ 30 วัน; DPAPI เป็น Windows-user-bound และไม่ใช่ portable vault data;
OS อื่น/live account/physical checkbox/pixel/a11y และ Miri ยังไม่รับรอง.

## AC-native-password-hint

Feature: Password hint native · MVP: server sign-in · Latest: Updated

```gherkin
@FR-auth-password-hint @AC-native-password-hint
Feature: ขอคำใบ้โดยไม่เปิดคลัง
  Scenario: ขอคำใบ้สำเร็จ
    Given เปิด Hint จาก server sign-in และ master/code ถูกล้าง
    When กรอก account email และกด Enter หรือ Request hint
    Then POST email-only ไม่มี bearer ไป environment เดิมเพียงครั้งเดียว
    And success รวม 204 กลับ Login พร้อมข้อความตาม source โดยไม่อ่าน response body หรือเปิดคลัง
  Scenario: ข้อมูลผิดหรือ server error
    Given ค่าว่างไม่มี @ หรือเกิน bounds/control guard
    Then แสดง validation และไม่ส่ง request
    When server ตอบ error หรือ transport failure
    Then คง form/email ให้ retry และไม่เปิดเผย error body
  Scenario: Cancel และผลที่ตอบกลับช้า
    Given Hint เปิดหรือ request กำลังรอ
    When Cancel Escape หรือ Lock
    Then กลับ sign-in คง entered email ใน memory และไม่รับ late success route
    And ไม่แก้ vault/cache/remember proof และไม่อ้างว่า undo email ที่ส่งแล้วได้
  Scenario: Single-line Enter และขอบเขต route
    Given email หรือ Authenticator input บนหน้า auth
    When กด Enter
    Then consume action หลัง PressEnter ไม่แทรก newline และส่งครั้งเดียว
    And ไม่เปิด server Hint จาก local vault หรือ unlocked view
```

## AC-native-2fa-recovery

Feature: Recovery handoff · MVP: source desktop behavior · Latest: Updated

```gherkin
@FR-auth-recovery-handoff @AC-native-2fa-recovery
Feature: ใช้ recovery code ผ่าน web vault
  Scenario: เปิด recovery ของ environment เดิม
    Given pending Authenticator Email หรือ YubiKey
    When เลือก Use your recovery code
    Then system browser รับ US/EU หรือ self-hosted base path + /#/recover-2fa โดยไม่มี credentials/query
    And challenge proof และ deadline คงเดิม
  Scenario: ปิด action ที่ไม่เหมาะสม
    Given busy new-device หรือ unlocked view หรือ URL ไม่ปลอดภัย
    When เรียก recovery action
    Then ไม่ launch URL และไม่เปลี่ยน authentication state
```

หลักฐาน: source/HTTPS/native key dispatch และ launch collector; ยังไม่ส่งอีเมลหรือเปิด browser จริง,
full Angular/router runtime, pixel/a11y และ finish signup ยังไม่รับรอง.

## AC-native-registration-service

Feature: Native registration service · Latest: New · ขอบเขต: service/crypto เท่านั้น

```gherkin
@FR-native-registration-service @AC-native-registration-service
Feature: บริการสมัครบัญชีกับ identity server
  Scenario: เริ่มสมัครและแยกผลจาก server
    Given email ผ่าน required/email ของ Angular และเลือก environment
    When ส่ง Start พร้อม name และ marketing consent
    Then POST identity/accounts/register/send-verification-email โดยไม่แนบ bearer หรือ cookie
    And คง email/name ตามที่กรอก ยกเว้น name ว่างเป็น null
    And null หรือ 204 เป็น CheckEmail ส่วน token เป็น context ผูก email/server ใน memory
  Scenario: ยืนยัน email link ก่อนตั้งรหัสผ่าน
    Given email และ verification token ที่ถูกต้อง
    When verification-email-clicked สำเร็จ
    Then ได้ Finish context ของ environment เดิม โดยไม่เปิด vault หรือเขียน cache
    And token หมดอายุหรือ HTTP error ไม่ถือว่ายืนยันสำเร็จ
  Scenario: ส่ง V2 keys ตาม SDK ต้นฉบับ
    Given Finish context และ password/hint ผ่านขอบเขตความยาว
    When Finish สร้าง key ด้วย Rust SDK
    Then ส่ง XAES account key ที่ถูก wrap, RSA key pair, ML-DSA44 และ signed security state version 2
    And ส่ง typed masterPasswordUnlock/masterPasswordAuthentication โดยไม่มี raw password หรือ legacy account-key fallback
    And source first-party hosts ใช้ Argon2id 6/32MiB/4 และ self-hosted/Gov ใช้ PBKDF2 600000
    And SDK ต้นฉบับเปิด key และตรวจลายเซ็นได้ แต่ปฏิเสธ password ผิดหรือ signature/security state ที่เปลี่ยน
  Scenario: ปฏิเสธข้อมูลและผลตอบกลับที่ใช้ไม่ได้
    Given URL ไม่ปลอดภัย หรือ input/response เกิน limit หรือ reply type ผิด
    When เรียก service
    Then แสดง error โดยไม่เปิดเผย response body และไม่ตาม redirect
    And Finish success ต้องมี typed JSON reply ที่อ่านได้
  Scenario: รักษา local state และขอบเขต UI
    Given มี vault เปิดอยู่หรือ pending login challenge
    When เรียก Desktop registration service
    Then ปฏิเสธก่อนส่ง request และคง vault เดิม
    And service success ไม่ authenticate หรือสร้าง local vault/cache
    And Create account ใช้ native Signup route และไม่เปิด browser แทน; OS deep link ยังต้องตรวจเพิ่ม
```

หลักฐาน: actual source API/finish-service methods, Angular 21.2.17 validator,
pinned SDK KDF/registration oracle และ fake HTTPS/native service probes ใน
`checks/registration-service-20261207`; ยังไม่ใช่ Signup UI/auto-login/live email/account.

## AC-native-password-prelogin

Feature: Password prelogin และ independent unlock · Latest: New · ขอบเขต: protocol/V1 keys/cache

```gherkin
@FR-native-password-prelogin @AC-native-password-prelogin
Feature: ใช้ derivation metadata ตรงกับ source ต่อหนึ่ง login attempt
  Scenario: เลือก salt ครั้งเดียวแล้ว derive ตาม source
    Given source flag snapshot ของ environment ที่เลือก
    When POST identity/accounts/prelogin/password ด้วย normalized email
    Then flag false ใช้ email salt ส่วน true ใช้ server salt โดย null/missing fallback email และ empty string คงค่า
    And derive trim/lowercase salt โดยไม่เปลี่ยน password
    And malformed/unsafe modern KDF ไม่ส่ง authentication proof
  Scenario: เปิด account key ด้วยชุด unlock ที่แยกจาก auth
    Given token มี MasterPasswordUnlock พร้อม Salt Kdf และ MasterKeyEncryptedUserKey
    When ชุดนี้ต่างจาก prelogin และ top-level Key หายไปหรือใช้ไม่ได้
    Then เปิด V1 account key ด้วยชุด nested และทำ Sync ได้
    And nested ผิดรูปแบบหรือ ciphertext ถูกแก้ไขต้อง fail โดยไม่ fallback Key
  Scenario: เปิด cache และ reprompt ด้วย authentication salt เดิม
    Given cache ที่ authenticated header.kdf เก็บ optional kdfSalt
    When Lock แล้ว Unlock และยืนยัน item ด้วย password เดิม
    Then derive จากชุด auth เดิมและเปิดข้อมูลได้ แม้ชุด user-key unlock ต่างกัน
    And password ผิดหรือ metadata ถูกแก้ไขไม่ overwrite bytes
    And salt spelling ที่ normalize เป็น key เดิมแต่ metadata ต่างก็ต้องถูกปฏิเสธ
  Scenario: Retry และ Cancel ไม่สลับ derivation source
    Given pending Authenticator หลัง config/prelogin ครั้งแรก
    When server ขอ challenge ซ้ำหรือปฏิเสธ code แล้วผู้ใช้ retry
    Then ใช้ proof/flag snapshot และ deadline เดิม โดยไม่ fetch config/prelogin ใหม่
    When Cancel ระหว่าง config request
    Then ไม่ส่ง password prelogin หรือ token proof และไม่เขียน authenticated cache
  Scenario: จำกัด compatibility และรักษาขอบเขต V2
    Given modern password-prelogin endpoint ไม่รองรับด้วย HTTP 404 หรือ 405
    When เริ่ม Login
    Then ใช้ flat API prelogin เดิมและ email derivation ได้
    And modern 500 หรือ reply ผิดรูปแบบไม่ fallback
    And config fetch failure log และใช้ source default แต่ selected flag ผิด type ปฏิเสธ
    And V2 account key ต้องตรวจ signed state แล้วผ่าน personal blob/Sync/cache pipeline ตาม AC-native-v2-blob-codec
```

หลักฐาน: source/SDK oracle, fake HTTPS/public Desktop/cache probes ใน
`checks/password-prelogin-20261207`; มี source SDK panic ที่ native ปฏิเสธอย่างปลอดภัย,
หลักฐาน personal V2 vault แยกใน AC-native-v2-blob-codec; Signup OS link delivery/live account และ full Angular/RxJS/visual/a11y parity ยังไม่ครบ.

## AC-vault-organization-keys

Feature: Organization key snapshot · MVP: Native organization vault · Latest: New

หลักฐาน: S-organization-keys; สถานะ: Org Sync, scoped codec/directory/cache, GPUI scopes และ cipher lifecycle/TOTP เชื่อมแล้ว; สร้างและ Clone รายการพร้อม Owner/Collections ผ่าน owned HTTPS/GPUI แล้ว; full org Archive/My folder ผ่าน owned integration แล้ว; ownership transfer/Collections ผ่าน owned integration สำหรับ full ciphers แล้ว; legacy keyless attachment file migration, PAM rows และ live server ยังไม่ครบ จึงยังไม่ผ่าน AC ทั้งข้อ

```gherkin
@FR-vault-folder-share @AC-vault-organization-keys
Feature: อ่าน organization keys โดยไม่ปะปนบัญชีหรือใช้ key เก่าเป็น fallback
  Scenario: Direct และ provider key chain
    Given บัญชี legacy หรือ V2 มี private-key state ของตนเองและ organization key ที่ผูกกับ UUID
    When Sync นำ direct key เข้า SDK หรือ unwrap provider key แล้วห่อ organization key ให้ user public key ตาม source
    Then ได้ organization key เดิมทั้ง AES และ XAES โดยไม่ส่ง key plaintext ออกนอก memory
    And item wrapping ใช้ organization slot ของรายการ ไม่ลอง user slot หรือองค์กรอื่นเมื่อผิด key
  Scenario: แยกความไม่พร้อมออกจาก membership ที่ว่าง
    Given private key หรือ provider keys ยังไม่พร้อม
    Then คงความต่างระหว่าง orgKeys null และ ready empty record ตาม source
    And provider-encrypted keys ที่ใช้ไม่ได้ไม่ถูกแปลงเป็น user key โดยเดาเอง
    Given SDK พร้อมและ orgKeys เป็น empty record หรือไม่มี key ขององค์กรเดิม
    When สร้าง decrypted views
    Then ตัดรายการองค์กรที่ไม่มี key ออกจาก views ตาม missing-key filter
    And ไม่เปิดหรือสร้างคำขอ Copy ใหม่จาก stale key ที่ยังอยู่ใน SDK store
  Scenario: SDK และ state persistence
    Given SDK organization-key conversion สำเร็จ
    When setOrgKeys ทำงาน
    Then SDK รับ keys ก่อนบันทึก encrypted organization-key state
    And provider entry ของ org ID ซ้ำทับ direct entry ตาม source
    Given conversion unavailable หรือ conversion fail
    Then source ยังเก็บ encrypted metadata โดยไม่อ้างว่า SDK พร้อม
    Given SDK initialization โยน error
    Then ไม่รายงานว่าบันทึก state สำเร็จและไม่เผย fresh context ที่ติดตั้ง keys ได้เพียงบางส่วน
  Scenario: Encrypted metadata cache compatibility
    Given cache เก่าที่ไม่มี organization metadata หรือ cache ใหม่ที่มี encrypted account/provider/organization keys
    When เปิดด้วย password หรือ shared account key
    Then อ่าน cache เก่าโดยไม่เขียนใหม่ และคืน metadata ใหม่จาก encrypted payload เท่านั้น
    And authenticated payload_version ต้องตรงกับการมี metadata โดยไม่เปลี่ยน cache role version 1/2/3
    And reader รุ่นเก่าปฏิเสธ header ใหม่ และ reader ปัจจุบันปฏิเสธ version อนาคต/marker ที่ถูกแก้/UUID ต่างบัญชี
    And failed write เก็บ cache/pending เดิม และ metadata ว่างหลัง Sync ไม่คืนองค์กรเก่าหลังเปิดใหม่
    And การมี encrypted metadata ไม่ถือว่า SDK key context พร้อมหรือมีสิทธิ์เปิดรายการองค์กร
  Scenario: Org-record cache แยกจาก metadata-only
    Given Snapshot มี raw organization records พร้อม encrypted key metadata
    When บันทึก cache ด้วย cryptographic role version 1, 2 หรือ 3
    Then authenticated payload_version เป็น 3 และ metadata-only reader รุ่นเดิมต้องปฏิเสธ
    And reader ใหม่ยังอ่าน payload เดิมที่ไม่มี marker หรือ marker 2 ได้
    And ปฏิเสธ org records ที่ไม่มี metadata หรือ authenticated marker 2 ที่ไม่ตรงกับ org records โดยไม่เขียนทับไฟล์เดิม
    And เมื่อไม่มี org records แล้ว payload metadata-only กลับใช้ marker 2 ได้
  Scenario: Field/blob wrapping scope และ ordinary edit
    Given User/Org scope ที่ตรวจแล้วกับ item key หรือ parent-key fallback
    When เปิดและ reseal Login, Secure note, Card, Identity, SSH key, Bank account, Driver license หรือ Passport
    Then ใช้ parent slot ที่ตรงกับ ownership โดยไม่ fallback ไป User หรือองค์กรอื่น
    And encryptedFor เป็น UUID ผู้ใช้ ส่วน encryptedByKeyId เป็น ID ของ parent key ของรายการ
    And personal blob edit รักษา item-key material, attachment wrapping และ unknown authenticated content เดิม
    And org blob edit แปลงเป็น fields ผ่าน typed content ตาม SDK และตัด unknown blob content ตามต้นแบบ
    And org blob ที่มี wrapped item key คง key material เดิม; parent fallback สร้าง AES item key ใหม่ 64 bytes และ rewrap attachment keys โดยคง plaintext attachment key
    And field conversion คง passkeys, custom fields และ password history พร้อมสร้าง URI checksum ใหม่
    And request ใช้ attachments2 ตาม CipherRequestModel ไม่ส่ง attachments array หรือ obsolete filename map
    And ปฏิเสธ owner change, unplanned rekey, partialData, namespace/version/schema ผิด หรือ blob เสีย โดยไม่ใช้ legacy fields เป็น fallback
    And field-format เดิมขององค์กรยังเป็น field-format และ edit ที่ไม่ให้สิทธิ์ชัดเจนต้องถูกปฏิเสธ
  Scenario: Validated membership มาก่อน cipher projection
    Given Sync ตรวจ identity และ fresh organization context สำเร็จ
    When องค์กรเดิมหายจาก membership และ cipher อื่นถอดรหัสไม่ผ่าน
    Then ลบ decrypted/raw views ขององค์กรที่ไม่มี key และบันทึก membership ก่อนสร้าง cipher failure view
    And เปิด password/shared cache ใหม่แล้วต้องไม่คืน key หรือข้อมูลขององค์กรที่ถูกถอน
    Given SDK initialization ของ fresh context ล้มเหลวกลาง batch
    Then คง context/metadata/cache เดิมโดยไม่เผย context บางส่วน
  Scenario: Organization directory และ collection permissions
    Given organizationsNew ที่มีอยู่หรือ fallback organizations กับ providerOrganizations
    When Sync สร้าง directory
    Then provider membership เพิ่ม isProviderUser โดยไม่ทับ direct metadata และ empty organizationsNew ต้อง override รายการเก่า
    And individual-vault collection policies ต้องเท่ากับต้นแบบสำหรับ owner/admin/custom/provider, manage, assigned และ readOnly
    And org ที่ไม่ตรงต้องถูกปฏิเสธตามลำดับ guards ของต้นแบบ โดย default collection ห้ามแก้ชื่อหรือลบ
    When เปิดชื่อ collection ด้วย Org key
    Then คืนชื่อหรือ error row โดยคง permissions, externalId และ hasEnabledAccessRule ไว้
    And defaultUserCollectionEmail ต้องแทนชื่อแม้ถอดรหัสล้มเหลว และค่าที่ไม่ว่างต้องปิด canEditName
  Scenario: Directory cache และ permission refresh
    Given cache ที่มี organization/collection directory และไม่มี cipher failure view
    When เขียนหรือเปิดด้วย cryptographic role 1, 2 หรือ 3
    Then ใช้ authenticated payload_version 4 และ reader รุ่น record-only ต้องปฏิเสธ
    And snapshot รุ่นไม่มี marker, 2 หรือ 3 ที่ไม่มี directory ยังอ่านได้ โดยไม่ถือว่า directory พร้อม
    And UUID directory ต้องตรงกับบัญชี และ authenticated marker ต้องตรงกับการมี directory
    Given directory เปลี่ยนแต่ cipher ถัดไปเสีย
    Then native คง directory/premium ใหม่ใน cache และ invalidate views ขององค์กรที่ directory เปลี่ยนก่อนสร้าง cipher failure view โดยไม่ล้างองค์กรอื่น
  Scenario: Org cipher lifecycle และ entitlements
    Given full org cipher ที่มี key, ผ่าน reprompt และมี server permissions
    Then Delete/Restore ใช้ permissions.delete/restore แยกจาก edit ทั้ง single และ batch โดยค่าที่ขาดห้ามใช้ personal fallback
    And partialData หรือ key ที่ไม่พร้อมต้องไม่ให้สิทธิ์ action หรือ TOTP
    And organizationUseTotp ให้สิทธิ์ TOTP โดยไม่ต้อง personal premium แต่ยังต้องผ่าน viewPassword/reprompt
    And premium (ชื่อบน API; ใช้ premiumPersonally แทนเมื่อ server ส่งมา) หรือ premiumFromOrganization รวมเป็น effective premium
    And full org Archive/Unarchive และ My folder ใช้ user-field endpoints โดยคง ciphertext/owner/collections แม้ edit/viewPassword=false
    And ownership transfer/collection assignment ผ่าน integration แยกแล้ว; legacy keyless file migration และ PAM-restricted rows ยังไม่ครบ
  Scenario: Org Sync และ vault scopes
    Given full org ciphers ทั้ง field/blob ที่ใช้กุญแจขององค์กรตนเอง
    When Sync สำเร็จและเลือก All vaults, My vault, องค์กร หรือ collection
    Then All vaults รวม active items, My vault มีเฉพาะ personal และ collection ต้องตรงทั้ง organizationId และ direct collectionIds โดยไม่รวม child collection อัตโนมัติ
    And Trash/Archive รวมทุก vault ตามต้นแบบ และ deleted item ที่ archived อยู่ด้วยต้องอยู่เฉพาะ Trash
    And ready empty org keys ต้องซ่อน org rows แต่ unavailable keys ต้องเป็น failure views ที่ไม่มี secret และใช้งานไม่ได้
    And directory ที่เปลี่ยน invalidate เฉพาะองค์กรที่เกี่ยวข้องก่อน projection; key ที่ถูกถอนต้องไม่กลับมาจาก password/shared cache
    When selected collection หายไปหรือองค์กรถูกถอน
    Then กลับไปองค์กรเดิมที่ยังมีสิทธิ์หรือ All vaults ตามลำดับ
    When Lock หรือเปลี่ยนบัญชี
    Then ล้าง scope directory, selection และรายการของบัญชีเดิม
    And ปุ่ม Add ใน org/collection scope ต้อง prefill ปลายทางนั้นและห้ามบันทึกเป็น personal โดยเงียบ
  Scenario: กติกาต้นแบบสำหรับ organization creation destinations
    Given ใช้ SDK 0.2.0-main.1277 และมีข้อมูล membership/policy ของบัญชีที่ตรวจแล้ว
    When เลือก Owner และ collections สำหรับรายการใหม่
    Then Owner ของ desktop ต้องเป็น direct member, enabled และ Confirmed โดย provider-only ไม่เป็นตัวเลือก
    And direct membership มาจาก organizationsNew/organizations list ของ Sync ไม่ใช่ raw isMember flag; provider overlap ยังคง direct membership
    And collection ต้อง assigned และไม่ readOnly แม้ manage เป็น true; เลือกอัตโนมัติเมื่อมีตัวเลือกเดียวและใช้ default/prefill ตามต้นแบบ
    And OrganizationDataOwnership policy 5 ที่มีผลต้องจำกัด personal ownership โดยใช้ role/status/provider exemptions ของ SDK
    And cache ที่ไม่มี facts สำหรับ creation ต้องเป็น unknown และห้ามถือว่ามีสิทธิ์โดยปริยาย
    And creation facts เดิมใช้ authenticated marker 6; restriction facts ใช้ marker 7 และ view facts ใช้ marker 8 โดย reader เก่าและ authenticated downgrade ต้องปฏิเสธ
    And เปลี่ยน Owner ต้องปิด Collections popover, คำนวณ selection ใหม่ และนับเป็น unsaved change
    And Save ที่ไม่มี collection, collection ซ้ำ/ต่างองค์กร/readOnly หรือ key ที่ถูกถอนต้องไม่ส่ง create request
    When สร้าง ciphertext และ request
    Then รายการองค์กรใหม่ใช้ field encryption และ fresh AES cipher key 64 bytes ที่ wrap ด้วย Org parent แม้ parent เป็น XAES
    And encryptedFor เป็น user UUID และ encryptedByKeyId เป็น parent key ID
    And collections ที่ไม่ว่างใช้ POST /ciphers/create กับ cipher และ collectionIds ส่วนไม่มี collections ใช้ POST /ciphers
    And Save ต้องตรวจ key, membership, policy และ selected collections ของบัญชีปัจจุบันใหม่ โดยไม่ใช้ UI snapshot เป็นสิทธิ์
  Scenario: Crypto failure และ revocation
    Given wrapped organization key มาจาก user อื่น ผูก provider ผิด หรือ ciphertext เสีย
    When ถอดรหัส
    Then ปฏิเสธโดยไม่ fallback ไป personal key และไม่ log plaintext/key material
    Given input เป็น empty record หรือ batch ล้มเหลวกลางทาง
    Then client ไม่ถือว่า installed SDK ล้าง keys หรือ rollback batch ให้เอง
    And ใช้ validated membership กับ staged context ตาม source ก่อนเผยข้อมูลหรือบันทึก cache
```

กติกา creation เชื่อม Session/Desktop/GPUI แล้ว; cache ownership marker 6 และ restriction facts marker 7:
owned HTTPS create 37 requests, Sync 38 requests และ SDK ต้นแบบถอดรหัส native ciphertext
36 รายการ ครบ 8 ชนิดองค์กรกับ personal ใน 4 crypto matrices; GPUI 27 frames ผ่าน
Owner/Collections, empty-selection/dirty guard, policy refresh, Save/Sync และ Lock
Org blob edit ผ่าน before/after 64 กรณีด้วย SDK ต้นแบบ และ HTTPS PUT/Sync/password-cache
reopen 64 ครั้งต่อประเภทการตรวจแล้ว; generic blob codec อีก 96 roundtrips ยังผ่าน
Clone เชื่อม Owner/Collections และ source/destination policy guards แล้ว; ยังไม่รับรอง live account, physical input, pixels/a11y ทุกหน้า หรือ legacy keyless attachment migration/PAM rows


```gherkin
@AC-vault-organization-keys @FR-vault-organization-keys
Feature: Restricted Item Types ในรายการ native
  Scenario: กฎต่อองค์กรและชนิดก่อนค้นหาและนับ
    Given policy type 15 ห้าม Card ขององค์กร A และองค์กร B ยังอนุญาต
    When เปิด All vaults หรือค้นหาใน list
    Then ซ่อน Card ส่วนตัวและของ A แต่คง Card ของ B รวมทั้ง type filter Card
    And Trash/Archive ใช้กฎเดียวกันโดยไม่จำกัด vault scope
    And failure views ยังแสดงตามต้นแบบโดยไม่มี secret ที่ใช้ไม่ได้
    And raw/encrypted records ไม่ถูกลบเพราะ presentation policy
    When ทุกองค์กรห้าม Card
    Then ไม่แสดง Card type filter; failure views ยังแสดงใน All vaults
  Scenario: Sync กฎระหว่างแก้ไข
    Given เปิด Card ของ A และแก้ชื่อโดยยังไม่ Save พร้อมเลือก batch และ cursor
    When Sync เพิ่มกฎซ่อน Card ของ A
    Then list/search/count ไม่รวม Card นั้น และ batch/cursor ไม่ชี้รายการที่ถูกซ่อน
    And detail/editor ที่เปิดอยู่คง draft ตามต้นแบบ; item actions ใช้ authorization เดิมของตัวเอง
    When ล้าง policy และ Sync
    Then รายการและ type filter กลับมาตามกฎใหม่โดยไม่มี notice เก่า
    When Lock
    Then ล้างรายการ draft และ view rules ของบัญชีเดิม
  Scenario: Policy Sync และ cache รุ่นเก่า
    Given policiesNew ไม่ว่าง
    Then ใช้แทน policies; หากว่างให้ fallback policies และทั้งคู่หายให้ล้าง policies
    And policy ID ซ้ำใช้ค่าล่าสุดโดยคงตำแหน่งแรก; allowance ของแต่ละ org ใช้ effective policy แรก
    When บันทึก view facts
    Then ใช้ authenticated marker 8 และ roles 1/2/3 เดิม; reader 7 และ authenticated downgrade ปฏิเสธ
    And cache 6/7 ยังอ่านข้อมูลเดิมพร้อม refresh notice โดยไม่เขียนทับ แต่ create/clone คง restriction/unknown guard
    And malformed view rules ซ่อน normal rows พร้อม notice โดยไม่ซ่อน failure views
```

Ownership transfer/Collections ผ่าน source SDK 48 กรณี/288 intercepted requests และ
original form/batch 29 กรณี; native 96 transfers/96 prototype decrypts, cache reopen
100 ครั้ง, HTTPS 111 PUT/12 POST/115 Sync และ GPUI 125 frames. Flow ด้านล่างผ่าน
owned integration สำหรับ full ciphers; legacy keyless attachment migration/PAM และ
live account/physical input/pixels/a11y ยังไม่รับรอง จึงยังไม่ผ่าน AC ทั้งข้อ:

```gherkin
@AC-vault-organization-keys @FR-vault-folder-share
Feature: โอนเจ้าของเข้าองค์กรและกำหนด Collections
  Scenario: โอน personal item โดยรักษาตัวตนและข้อมูล
    Given full personal cipher ผ่าน fresh reprompt และปลายทางเป็นองค์กร/collections ที่มีสิทธิ์ปัจจุบัน
    When Transfer and add
    Then คง ID, existing item-key material, attachments, FIDO และเนื้อหาเดิม โดย wrap key ด้วยองค์กรปลายทาง
    And ใช้ typed organization fields พร้อม encryptedFor/encryptedByKeyId และ revision concurrency
    And personal กลุ่มใช้ PUT /ciphers/share พร้อม ciphers และ collectionIds
    And source ที่เป็นองค์กรอยู่แล้วไม่ถูกโอนซ้ำ; mixed source หลายองค์กรหรือ archived/Trash targets ถูกปฏิเสธตาม source
  Scenario: กำหนด Collections และสูญเสียสิทธิ์หลังย้าย
    Given full org item ที่ผ่าน row หรือ batch permissions ตามต้นแบบ
    When ยืนยัน collections ที่ยังมีสิทธิ์
    Then single replacement ใช้ PUT /ciphers/{id}/shared-folders_v2 กับ sharedFolderIds และอ่าน cipher จาก response
    And เมื่อ response ไม่มี cipher ต้องไม่เก็บ stale read access ตาม original MissingField/deletion flow
    And bulk ใช้ POST /ciphers/bulk-shared-folders เพิ่ม selected collections แล้วลบ active collection เมื่อผู้ใช้เอาออก
    And HTTP failure ระหว่างหลาย operation ไม่อ้าง rollback ของ operation ที่ server รับไปแล้ว
    And default collection, assigned prefill และ edit-all override ต้องตรง source; Cancel/Lock ไม่ส่ง mutation
    And read-only active membership ที่ไม่มีสิทธิ์นำออกถูกเลือกค้างและปิดการแก้
  Scenario: Legacy attachment ไม่มี per-file key
    Given personal source มีหรือไม่มี wrapped item key และ attachment ไม่มี key ของตนเอง
    When ยืนยัน ownership transfer
    Then แจ้งว่าต้อง migrate legacy attachment ก่อน โดยไม่มี HTTP mutation หรือเปลี่ยน cache
```

หลักฐาน Fix encryption: owned 72 cases, prototype decrypt/cache reopen 20 ครั้ง,
HTTPS 346 requests และ GPUI 3 processes/102 frames. รับรองเฉพาะ authenticated
legacy-parent files; general management/auto-migration และ broad visual/live ยังไม่ครบ.

```gherkin
@AC-vault-organization-keys @FR-vault-attachment-fix
Feature: แก้ encryption ของ attachment เก่าก่อนโอนเข้าองค์กร
  Scenario: อัปเกรดต่อไฟล์และเปิด cache ใหม่
    Given full server item ที่ผ่าน current item reprompt/access และ attachment ไม่มี key แยก
    When กด Fix encryption
    Then ดาวน์โหลดผ่าน HTTPS โดยไม่ส่ง API bearer ไป file host และตรวจ authentication ก่อนสร้าง slot
    And ใช้ fresh file key และ metadata ที่เข้ารหัสพร้อม revision concurrency
    And ลบ old attachment หลัง upload ใหม่สำเร็จเท่านั้น แล้ว Sync ยืนยันก่อนแจ้งสำเร็จ
    And เปิด encrypted cache ใหม่แล้วเห็น attachment ใหม่ที่ถอดรหัสไฟล์ได้เหมือนเดิม
  Scenario: Partial failure และ Lock/close
    Given upload หรือ delete/cleanup/Sync ล้มเหลว
    Then ไม่อ้างว่าสำเร็จหรือ rollback และไม่ replay mutation อัตโนมัติ
    And download/MAC failure ไม่สร้าง slot และ upload failure ไม่ลบ old file
    Given กำลังทำงานก่อน commit
    When Lock
    Then ซ่อนข้อมูลและยกเลิกก่อนสร้าง slot
    Given เริ่ม mutation แล้ว
    Then close รอให้งานจบ ส่วน Lock ซ่อนข้อมูลทันทีและล้าง session หลัง worker จบ
```

หลักฐาน Upload storage prerequisite: source OrganizationService mapping 18 cases,
backend 156 cases และ password-v1/password-v2/shared cache 12 combinations ผ่านแล้ว.
Server create-slot/file bytes/cleanup/Sync ผ่าน 195 cases และ prototype decrypt 170
ไฟล์ตรงทุก byte พร้อม 170 distinct AES-64 keys; HTTPS 588 requests. Native Upload
ผ่าน 10 processes/503 frames และ prototype decrypt 6 ไฟล์; current-source Download
504 cases/4 processes, Fix 72/3 และ Delete 480/8 ผ่าน. Physical picker/pixels/a11y/live ยังไม่รับรอง.

```gherkin
@AC-vault-organization-keys @FR-vault-attachment-upload
Feature: ตรวจสิทธิ์พื้นที่สำหรับ Upload
  Scenario: personal และองค์กรใช้ entitlement ของเจ้าของ vault
    Given current item proof และ explicit edit ผ่าน โดย viewPassword/delete เป็น false
    Then personal ใช้ Premium จาก personal หรือ organization entitlement
    And org item ใช้ maxStorageGb ตาม Confirmed/provider mapping
    And Premium ผู้ใช้ไม่ทดแทนพื้นที่องค์กรที่ไม่มี
  Scenario: legacy cache และ authenticated version
    Given payload 8 ไม่มี attachment_storage
    When Unlock
    Then เปิด vault ได้โดยไม่ rewrite และต้อง Sync ก่อน Upload ขององค์กร
    When มีข้อมูลพื้นที่ใหม่
    Then เขียน payload 9 ซึ่ง predecessor ปฏิเสธ และห้าม authenticated downgrade เป็น 8
```

```gherkin
@AC-vault-organization-keys @FR-vault-attachment-upload
Feature: ส่งไฟล์ใหม่โดยคงข้อมูลรายการและไฟล์เดิม
  Scenario: เข้ารหัสแล้วอัปโหลดและเปิด cache ใหม่
    Given full personal/org item ผ่าน proof edit storage และชื่อไฟล์ไม่ซ้ำแบบตรงตัว
    When อ่าน selected regular file ภายใน 500 MiB และ upload ผ่าน Direct หรือ Azure
    Then ใช้ fresh AES-64 file key และ typed key wrapping ของ SDK รวม XAES parent
    And Direct ใช้ encrypted multipart filename; Azure ไม่ส่ง API bearer ไป file host
    And SAS ที่ใกล้หมดอายุต้อง renew ก่อน block และก่อน block-list
    And Sync ยืนยัน metadata ใหม่ก่อนสำเร็จโดยคง cipher ID/key/content และ sibling files
  Scenario: ผลลัพธ์ไม่ครบหรือ upload ล้มเหลว
    Given create/upload/cleanup/Sync ล้มเหลว หรือ response identity ไม่ตรง
    Then ไม่อ้างสำเร็จหรือ rollback และไม่ replay mutation
    And cleanup เฉพาะ new ID ที่ไม่ใช่ attachment เดิม
    And inaccessible response ต้องล้าง stale full views ก่อนและหลัง Sync
```

หลักฐาน Delete: source 6 component paths/24 permission combinations/140 SDK calls;
backend 480 cases/cache reopens และ HTTPS 624 requests ผ่านแล้ว. Native warning
confirmation/Enter/Escape/stale item-generation/account switch/Lock/real close ผ่าน
8 private-desktop processes/433 frames/12 HTTPS requests. Late action เรียก shared
production handler; physical/pixel/a11y/live และ broader attachment AC ยังไม่ครบ.

```gherkin
@AC-vault-organization-keys @BR-attachment-delete
Feature: ลบ attachment ต่อไฟล์ใน ordinary vault
  Scenario: ยืนยันลบและรักษาข้อมูลรายการ
    Given current item proof ผ่านและมี explicit edit กับ permissions.delete
    When ยืนยัน Delete attachment และ Sync ยืนยันว่า target file หายไป
    Then แจ้งสำเร็จโดยคง cipher ID/key/เนื้อหาและ sibling attachments
    And เปิด encrypted cache ใหม่แล้วไม่พบไฟล์ที่ลบ
  Scenario: ไฟล์ metadata เสียหรือซ่อนรหัสผ่าน
    Given attachment name/key ถอดรหัสไม่ได้ หรือ viewPassword เป็น false
    And current item proof กับ edit/delete permission ยังผ่าน
    Then Delete ยังใช้ได้โดยไม่อนุญาต Download/Fix ที่ขาด sensitive access
  Scenario: คำตอบไม่ยืนยันสิทธิ์หรือ ID
    Given DELETE ได้ missing หรือ partial cipher หรือ ID ไม่ตรง
    When Sync ยังคืน full item เก่า
    Then ล้าง full item และ cache ก่อนและหลัง Sync พร้อมแจ้ง unconfirmed error
  Scenario: ยกเลิกหรือยืนยันข้าม context
    Given กล่องยืนยันผูกกับ current account item file และ generation
    When Cancel หรือเปลี่ยน context หรือ Lock ก่อนยืนยัน
    Then ผลยืนยันเก่าต้องไม่ส่ง DELETE
```

หลักฐาน Download: source component 11 cases/SDK URL 100 calls; native backend
504 cases/24 crypto contexts, saved binary bytes/prototype decrypt/cache reopen
72 ครั้ง; HTTPS 511 GETs และ GPUI 4 processes/170 frames. รับรองผ่าน owned
picker adapter ไม่ใช่ actual OS dialog/physical input หรือ full visual/live acceptance.

```gherkin
@AC-vault-organization-keys @FR-vault-attachment-download
Feature: ดาวน์โหลด keyed attachment ไปยังไฟล์ใหม่
  Scenario: บันทึก bytes ที่ตรวจ authentication แล้ว
    Given full personal หรือ org item ผ่าน current item proof/view-password access และ attachment มี key แยก
    When กด Download และเลือกปลายทางใหม่
    Then ขอ URL ปัจจุบันก่อน โดย fallback URL ใน cache เฉพาะ API 404
    And ไม่ส่ง API bearer ไป file host ไม่ตาม redirect และต้องได้ HTTP 200
    And ตรวจ MAC และถอดรหัสครบก่อนสร้างไฟล์ โดยไฟล์ที่บันทึกตรงกับต้นฉบับทุก byte
    And ไม่มี cipher mutation หรือเปิดไฟล์ให้อัตโนมัติ และ authenticated cache payload ไม่เปลี่ยน
  Scenario: ยกเลิกและ stale picker
    Given picker ยังไม่ตอบหรือ file download ยังไม่เริ่ม write commit
    When Cancel หรือเปลี่ยน item/job/account หรือ Lock/close
    Then ผลเลือกไฟล์ที่กลับมาช้าไม่เริ่มงานใหม่ และไม่สร้าง plaintext file หลังยกเลิก
  Scenario: ไฟล์เดิมและ race
    Given ปลายทางมีไฟล์อยู่แล้วหรือถูกสร้างระหว่าง download
    When ยืนยันบันทึก
    Then create_new ปฏิเสธโดยคง bytes เดิม และแจ้งให้เลือกชื่อใหม่
    And bad MAC/206/unsafe URL/over-limit/denied access ไม่สร้างไฟล์ปลายทาง
```

```gherkin
@AC-vault-organization-keys @FR-vault-attachment-upload
Feature: Native attachment Upload
  Scenario: เลือกไฟล์แล้วกดยืนยัน
    Given full item ที่มี current proof/edit/storage แม้ไม่มี attachment เดิม
    When เลือก regular file ที่ขนาดและชื่อผ่าน
    Then แสดงชื่อ/ขนาดและไม่ส่งคำขอก่อน Submit
    And Enter เริ่มงาน แสดง consumed-byte progress และสำเร็จหลัง Sync เท่านั้น
  Scenario: Retry และผล picker เก่า
    Given Upload ล้มเหลว หรือมี picker/Submit generation เก่า
    When VerifyItem ใหม่แล้ว retry หรือเปลี่ยนหน้า/บัญชี/Lock/close
    Then retry ใน context เดิมเก็บไฟล์ แต่ context ใหม่ล้างไฟล์และทิ้งผลเก่า
  Scenario: Lock และปิดระหว่าง Upload
    Given Upload worker ยังทำงาน
    When Lock หรือ close ก่อน commit
    Then ยกเลิกโดยไม่สร้าง slot
    And หลัง commit Lock ซ่อนทันทีและ close ต้องรอ operation จบ
```

Ownership migration metadata — checkpoint
Owned source 36 / pinned SDK 80 / native metadata-cache 380 cases และ 12 cache modes ผ่าน.
ยังไม่ใช่ native transfer/Leave acceptance.

```gherkin
@AC-vault-organization-keys
Feature: อ่านนโยบายย้าย personal vault
  Scenario: เลือกองค์กรที่กำหนดนโยบาย
    Given Sync มีหลาย applicable policies ที่ enableIndividualItemsTransfer เป็น boolean true
    When อ่าน migration context
    Then เลือก revision millisecond เก่าสุดและคงลำดับเดิมเมื่อเท่ากัน
    And ตรวจ Confirmed หลังเลือก โดยไม่เลือกองค์กรลำดับถัดไปแทน
    And นับ personal รวม Trash/Archive; default collection ที่ขาดต้องไม่ถูกสร้างเอง
  Scenario: เปิด cache ก่อนมี migration facts
    Given cache marker 8 หรือ 9 ที่ยังไม่มี migration policy
    When เปิดและอ่าน migration context
    Then คง bytes เดิมและต้อง Sync ก่อนตัดสินว่าไม่ต้องย้าย
    And facts ใหม่ใช้ marker 10 โดย predecessor และ authenticated downgrade ต้องถูกปฏิเสธ
```

Ownership transfer backend — checkpoint
Owned Session/Desktop 172 cases/448 HTTPS requests, prototype 84 items/24 files ผ่าน.
Metadata/cache 380/12 และ ordinary Fix 72 cases/20 decrypts ผ่าน. ยังไม่ใช่ native UI acceptance.

```gherkin
@AC-vault-organization-keys
Feature: ย้าย personal items ตามนโยบายองค์กร
  Scenario: อัปเกรดไฟล์ก่อนย้ายทั้งหมด
    Given confirmation ผูก account UUID และ target/default collection ปัจจุบัน พร้อม proof ที่ต้องใช้
    When personal items มีหลาย legacy files รวม Trash/Archive
    Then อัปเกรดทุกไฟล์และ refetch ก่อน share; ใช้ commit boundary เดียวตลอด operation
    And ordinary Fix ไม่ได้สิทธิ์ข้าม Trash/Archive guard จาก migration
    And Sync ต้องยืนยัน owner/collection และคง lifecycle เดิมก่อนแจ้งสำเร็จ
  Scenario: งานล้มเหลวกลางทาง
    Given file upload/delete หรือ share/Sync ล้มเหลว หรือ response ไม่ยืนยันรายการ
    When คืนผลจาก worker
    Then file failure ต้องไม่ไป share และ share error ต้องพยายาม Sync โดยไม่ replay
    And missing/partial/wrong-ID/duplicate echo ต้องไม่คง full view ที่ยังไม่ยืนยัน
    And รายงาน committed changes ตามจริง และไม่ออกจากองค์กรแทนผู้ใช้
```

Ownership Leave backend — checkpoint
Owned Session/Desktop 96 cases/88 HTTPS และ transfer regression 172 cases/84 items/24 files ผ่าน.
Event source 19 cases ผ่าน; native confirmation และ acceptance queue มี checkpoint แยกด้านล่าง.

```gherkin
@AC-vault-organization-keys
Feature: ออกจากองค์กรที่บังคับย้ายคลัง
  Scenario: ตรวจ confirmation ก่อน revoke
    Given confirmation ผูกบัญชีและ enforcing organization/default/count ปัจจุบัน
    When เรียก Leave ด้วย operation ใหม่ที่ยังไม่ยกเลิก
    Then ส่ง PUT revoke-self เฉพาะองค์กรนั้นโดยไม่มี body และไม่ส่ง share/delete item
    And stale scope/cancelled/previously committed operation ต้องไม่ส่ง API
  Scenario: revoke สำเร็จแต่ Sync ยังไม่ยืนยัน
    Given revoke ตอบสำเร็จแล้ว Sync failed หรือคืน membership เดิม
    When worker คืน error พร้อมให้ Sync/review ก่อน retry
    Then org views/key metadata/runtime keys ต้องถูกล้างและไม่กลับมาหลังเปิด cache
    And personal items และข้อมูล/คีย์องค์กรอื่นยังอยู่
    And success ต้องรอ Sync ยืนยันว่าไม่มี access ขององค์กรเดิม
```

Ownership native dialogs — checkpoint
Historical checkpoint: 9 processes/248 frames/12 prototype items/17 HTTPS; ดู acceptance queue checkpoint ล่าสุดท้ายไฟล์.
Submission เรียก production handlers; ไม่ใช่ physical/keyboard-submit/pixels/a11y/live certification.

```gherkin
@AC-vault-organization-keys
Feature: ยืนยัน ownership migration ใน native
  Scenario: เปิดหลัง unlock และ Sync โดยไม่ทิ้ง draft
    Given server account มี enforcing policy และ default collection ปัจจุบัน
    When unlock/Sync สำเร็จขณะไม่มี editor/job/dialog อื่น
    Then เปิด transfer warning ตามต้นแบบพร้อม Accept transfer และ Decline and leave
    And dirty editor หรือ Settings ต้องเลื่อนการเปิดจนผู้ใช้จบงานเดิม
  Scenario: ออกจากองค์กรต้องยืนยันแยก
    When Decline and leave แล้ว Go back หรือ Escape
    Then Go back กลับ transfer และ Escape ไม่ปิด/ยืนยัน dialog
    And Leave ต้องผ่าน stage/generation/account/context ปัจจุบันเท่านั้น
  Scenario: Proof, retry และ lifecycle
    Given protected personal items หรือ worker ที่มี committed write
    When password ผิด งานล้มเหลว Lock หรือ close
    Then proof ที่ผิดไม่ส่ง API และล้างช่องรหัสก่อน retry
    And committed error ให้ Sync and review เพื่อรับ confirmation ใหม่
    And Lock ซ่อนทันที; close หลัง commit ต้องรอ worker จบ
```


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

## AC-note-markdown

```gherkin
Feature: Secure note แบบ Markdown
  Scenario: อ่านและแก้ไขเต็ม panel
    Given เปิด Secure note
    When ดูรายละเอียดหรือกด Edit
    Then แผงครอบพื้นที่รายการทั้งหมด และเนื้อหายาวเลื่อนได้ในช่อง note
    And หน้ารายละเอียดแสดง Markdown ส่วนหน้า Edit และปุ่ม Copy ใช้ข้อความต้นฉบับ
    And ลิงก์ที่ไม่ใช่ http, https หรือ mailto, รูปจากอินเทอร์เน็ต และ HTML แสดงเป็นข้อความ
    And note ที่ใหญ่กว่า 32 KiB แสดงเป็นข้อความธรรมดา
```
