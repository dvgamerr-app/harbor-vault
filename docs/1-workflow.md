[← กลับ index](0-index.md)

# ลำดับการทำงาน

## WF-native-signup

```mermaid
flowchart TD
  start[Start และ server gate] --> reply{ผลเริ่มสมัคร}
  reply -->|null| email[CheckEmail]
  reply -->|proof| password[Password form]
  email --> verify{ตรวจ bound link}
  verify -->|ผ่าน| password
  verify -->|หมดอายุ| expired[Expired]
  expired --> start
  password --> assess{Strength และ optional breach}
  assess -->|เสี่ยง| warning[Warning dialog]
  warning -->|No| password
  warning -->|Yes| finish[Finish]
  assess -->|ผ่าน| finish
  finish --> created[Created]
  created --> login{Controlled Login}
  login -->|ผ่าน| vault[Sync และ cache]
  login -->|challenge| code[Native verification]
  code --> login
  login -->|ผิดพลาด| signin[Go to login]
```

## WF-native-login-verification

```mermaid
flowchart TD
  password[Password grant] --> challenge{ผล identity}
  challenge -->|อุปกรณ์ใหม่| device[New-device OTP]
  device --> challenge
  challenge -->|2FA| method[Authenticator Email หรือ YubiKey ตาม server]
  method --> choose[Select another method modal]
  choose --> method
  method -->|Email ครั้งแรก| send[ส่งรหัสอัตโนมัติ]
  send --> code[กรอกรหัสหรือ Resend]
  method -->|Authenticator หรือ YubiKey| code
  code -->|optional remember choice| challenge
  challenge -->|token ก่อน deadline| sync[หยุด verification timer และ Sync]
  sync --> commit[ผ่าน cancel gate แล้วเขียน cache]
  commit --> save[บันทึก DPAPI proof ถ้า server ส่งกลับ]
  save -->|สำเร็จหรือแสดง save warning| vault[เปิดคลัง]
  remembered[DPAPI proof ที่จำไว้] -->|password grant provider 5| challenge
```

| กติกา native | ขอบเขต |
|---|---|
| Proof/deadline | derived master/hash/code อยู่ memory; 5 นาทีจาก challenge แรก; retry/Resend/เลือกวิธีไม่ต่ออายุ |
| Email 2FA | แยกจาก new-device OTP; ส่งครั้งแรกอัตโนมัติ, สลับกลับไม่ส่งซ้ำ, delivery error คงหน้าให้ retry |
| ยกเลิก | Back/Escape/Lock/close ป้องกัน late unlocked result; ก่อน commit ไม่เขียน cache, หลัง commit อาจจบ cache โดย UI ยัง Lock |
| Remember device | checkbox 30 วัน, server ตัดสิน expiry; Windows DPAPI แยกบัญชี/server/device คงหลัง Sign out, ใช้ provider 5; 2FA challenge ล้าง proof เดิม |
| Required password change | identity/2FA policy หรือ admin reset → ตรวจ grant/key → Sync เฉพาะ profile/policy → native form → warnings/policy/current proof → POST password หรือ PUT update-temp-password → logout; ไม่เปิด vault ระหว่างนี้ |
| SSO แบบ development | Use single sign-on → browser/PKCE → localhost callback 8065–8070 → authorization_code/OTP → authenticated profile → master-password proof → Session/Sync/cache; Cancel/expiry ปิด listener; validated grant บน Windows เก็บ DPAPI ก่อน master proof; close/relaunch refresh เมื่อเหลือ <5 นาทีหรือหมดอายุ แล้วตรวจ profile ก่อน locked route; invalid_grant sign out/cache cleanup เฉพาะบัญชี; Cancel/Lock ลบ scoped grant; master proof/Sync/cache สำเร็จจึงเปิด items และลบ grant; ถ้าค้างหน้าจน token หมดอายุ ให้ refresh/revalidate ก่อน Unlock; profile failure คง pending guard จนตรวจผ่าน |
| ยังไม่รองรับ | provider อื่น/Signup OS link delivery และ remember store บน OS อื่น; SSO TDE/Key Connector/JIT/packaged callback และ automatic discovery ยังขาด; token type ที่ไม่รองรับปฏิเสธ |
| Legacy | connect/Login และ cached Unlock สำเร็จตามเดิม |


## WF-desktop-start-route

Feature: วงจร Desktop · MVP: ต้นแบบ · Latest: New

```mermaid
flowchart TD
  open_app[เปิดแอป] --> init_services[เตรียม storage และหน้าต่าง]
  init_services --> auth_state{สถานะบัญชี}
  auth_state -->|LoggedOut| login[หน้า Login]
  auth_state -->|Locked| unlock[หน้า Unlock]
  auth_state -->|TDE ยังไม่เคยถอดรหัส| decrypt[ตัวเลือกถอดรหัส]
  auth_state -->|Unlocked| vault[คลัง]
  login --> vault
  unlock --> vault
  decrypt --> vault
```

| Actor | Trigger | จุดจบ | หลักฐาน |
|---|---|---|---|
| ผู้ใช้ / ระบบ autostart | เปิดโปรแกรม | หน้าที่ตรงกับบัญชี active | S-entry, S-main, S-routes, S-redirect |

autostart อาจอยู่ใน tray เมื่อเปิด runInBackground; การกลับมาทาง reload ใช้ resolveActiveAccount แทน root redirect (S-app)

ข้อกำหนด native ล่าสุดจากผู้ใช้: เอาการบังคับเปิดจอ 2 ออกทั้ง GPUI และ egui
บน Windows GPUI จำ monitor ตำแหน่ง x/y และขนาด w/h หลังหยุดย้าย/resize 400 ms และเมื่อยอมรับการปิดหน้าต่าง
ใช้ LOCALAPPDATA/Harbor Vault ร่วมทุก build เพื่อไม่แยกตำแหน่งตามโฟลเดอร์ exe
แล้วคืนค่าเมื่อเปิดครั้งถัดไป รวมถึงสถานะขยายเต็มจอ โดยจำ normal bounds ขณะย่อหน้าต่าง
หากจอเดิมหายไปหรือตำแหน่งอยู่นอกพื้นที่ใช้งานให้กลับจอหลัก; เปิดครั้งแรกใช้ตำแหน่งจาก OS
egui reference ยังไม่มีการจำตำแหน่งและขนาด

## WF-auth-account-login

Feature: เข้าบัญชี · MVP: ต้นแบบ · Latest: New

```mermaid
flowchart TD
  environment[เลือก region หรือ self-hosted] --> email[กรอกอีเมล]
  email --> method{วิธีที่บัญชีรองรับ}
  method -->|รหัสผ่าน| password[กรอก master password]
  method -->|SSO หรืออุปกรณ์| external_auth[ยืนยันกับผู้ให้บริการ]
  password --> challenge{ต้องยืนยันเพิ่มหรือไม่}
  external_auth --> challenge
  challenge -->|2FA หรืออุปกรณ์ใหม่| verification[ยืนยันให้ครบ]
  challenge -->|ครบแล้ว| decrypt[เตรียมกุญแจถอดรหัส]
  verification --> decrypt
  decrypt --> vault[คลังพร้อมใช้งาน]
```

| Actor | Trigger | จุดจบ | ทางผิดพลาด |
|---|---|---|---|
| เจ้าของบัญชี | เริ่ม Login | เปิดคลังหรือเข้าสู่ขั้นตอนเปลี่ยนรหัสตาม policy | ข้อมูลผิดแสดง error; challenge ที่ยังไม่ผ่านไม่ถือว่าเข้าใช้คลังสำเร็จ |

S-login, S-routes; SignUp/FinishSignUp และ PasswordHint เป็นเส้นทางประกอบ ไม่ใช่การกู้ plaintext ของ vault

## WF-vault-credential-use

Feature: จัดการคลัง · MVP: ต้นแบบ · Latest: New

```mermaid
flowchart TD
  vault[คลังที่ปลดล็อก] --> find[ค้นหาและกรอง]
  find --> action{เลือกงาน}
  action -->|ดูหรือคัดลอก| verify[ตรวจสิทธิ์และ reprompt]
  action -->|เพิ่มหรือแก้ไข| editor[แบบฟอร์มตามชนิด]
  verify --> consume[แสดงหรือส่ง clipboard]
  editor --> save{บันทึกสำเร็จ}
  save -->|ใช่| refreshed[รายการปรับปรุง]
  save -->|ไม่ใช่| failure[แจ้งข้อผิดพลาด]
  consume --> vault
  refreshed --> vault
```

| Actor | Trigger | จุดจบ | หลักฐาน |
|---|---|---|---|
| เจ้าของ / สมาชิกองค์กร | เลือกรายการหรือ New item | รายการที่ใช้หรือบันทึกแล้ว | S-vault, S-cipher |
| ผู้ใช้ | Trash / Restore / Archive | รายการอยู่ในกลุ่มใหม่ตามสิทธิ์ | S-vault |
| เจ้าของ personal vault | GPUI Empty trash | ยืนยัน count ของ loaded Trash ทั้งหมดรวมที่ search ซ่อน; password proof หากต้อง reprompt; ตรวจทุก ID ก่อน bulk request/atomic local save; Cancel/Lock ไม่เริ่ม | S-bulk-delete-dialog, S-bulk-delete-api, N-desktop |

## WF-tools-share-transfer

Feature: เครื่องมือ · MVP: ต้นแบบ · Latest: New

```mermaid
flowchart TD
  tools[เปิดเครื่องมือ] --> tool{เลือก}
  tool -->|Generator| generated[สร้างและนำค่าไปใช้]
  tool -->|Import| source[เลือกแหล่งและปลายทาง]
  source --> imported[นำเข้าสำเร็จหรือแจ้ง error]
  tool -->|Export| export_options[เลือกตัวเลือกและยืนยัน]
  export_options --> exported[ส่งออกหรือยกเลิก]
  tool -->|Send| send_form[สร้างหรือแก้ Send ตาม policy]
  send_form --> shared[คัดลอกลิงก์หรือจัดการ Send]
```

| Actor | Trigger | จุดจบ | หลักฐาน |
|---|---|---|---|
| เจ้าของบัญชี | เปิดเมนูเครื่องมือ | ผลลัพธ์ของเครื่องมือหรือปิดโดยไม่ทำรายการ | S-generator, S-import, S-export, S-send |

## WF-integration-credential-request

Feature: SSH และ passkey · MVP: ต้นแบบ · Latest: New

```mermaid
flowchart TD
  request[SSH หรือ OS ขอ credential] --> enabled{เปิด integration และรองรับ}
  enabled -->|ไม่| refused[ตอบปฏิเสธ]
  enabled -->|ใช่| unlock[รอปลดล็อกหากจำเป็น]
  unlock --> match[เลือกรายการของบัญชี active]
  match --> authorize{ตรวจสิทธิ์และยืนยัน}
  authorize -->|ยอมรับ| result[sign หรือบันทึก credential แล้วตอบ]
  authorize -->|ปฏิเสธหรือ timeout| refused
  result --> complete[ปิด ceremony]
  refused --> complete
```

| Actor | Trigger | จุดจบ | หลักฐาน |
|---|---|---|---|
| โปรแกรม SSH | list/sign ผ่าน agent | รายการ public keys หรือลายเซ็น/ปฏิเสธ | S-ssh |
| OS credential provider | สร้างหรือใช้ passkey | credential/assertion หรือการยกเลิก | S-fido |

## WF-session-complete

Feature: จบการใช้งาน · MVP: ต้นแบบ · Latest: New

```mermaid
flowchart TD
  unlocked[ปลดล็อกแล้ว] --> finish{การจบงาน}
  finish -->|Lock หรือ timeout แบบ Lock| locked[ล็อกและซ่อนความลับ]
  locked --> reauth[ปลดล็อกด้วยวิธีที่ตั้งไว้]
  reauth --> unlocked
  finish -->|Logout หรือ timeout แบบ Logout| logged_out[ล้างข้อมูลบัญชีในเครื่องและ token]
  logged_out --> login[Login ใหม่]
  finish -->|ปิดหน้าต่าง| background{ตั้งให้ทำงานเบื้องหลัง}
  background -->|ใช่| tray[ยังทำงานใน tray]
  background -->|ไม่| quit[ออกจากโปรแกรม]
```

| Actor | Trigger | จุดจบ | ข้อยกเว้น |
|---|---|---|---|
| ผู้ใช้ / ระบบ | Lock, Logout, timeout, ปิดแอป | Locked, LoggedOut หรือยังอยู่ใน background | timeout เป็นค่าตั้ง/นโยบาย ไม่ใช่ค่าคงที่เดียวของต้นแบบ |
| Rust native | Lock บัญชี server | ล้าง memory และให้เลือก Unlock saved vault หรือ Login ออนไลน์ | cache หลัง auth/sync สำเร็จเท่านั้น; ไม่ revoke session ที่ server |

S-app, S-settings, S-power, S-window; ปิดหน้าต่างไม่ใช่หลักฐานว่าออกจากบัญชีแล้ว
บน macOS บาง build ยังทำงานต่อเมื่อปิดทุกหน้าต่างจนกว่าจะ Quit; ต้องทดสอบร่วมกับ tray setting ของ platform

## WF-native-cache-unlock

Feature: Server cache · MVP: native master password · Latest: New

```mermaid
flowchart TD
  auth[Login และ challenge ออนไลน์สำเร็จ] --> sync[Sync สำเร็จ]
  sync --> cache[บันทึก encrypted account cache]
  cache --> lock[Lock ล้าง memory]
  lock --> choice{เลือก action}
  choice -->|Unlock saved vault| derive[เลือก server/email และตรวจ master password ในเครื่อง]
  derive -->|ผ่าน| saved[แสดงสำเนาล่าสุดที่บันทึก]
  derive -->|ไม่ผ่าน| error[แสดง error โดยไม่เปิดคลัง]
  saved --> online[Sync หรือแก้ไขผ่าน server เมื่อมีเครือข่าย]
  online --> refresh[Refresh token ก่อน request หลังเปิดจาก cache]
  refresh --> cache
  saved --> logout[ยืนยัน Sign out]
  logout --> forget[ลบ cache บัญชี active และล้าง memory]
```

## WF-background-personal-sync

| ผู้ใช้/ระบบ | จุดเริ่ม | อ้างอิง |
|---|---|---|
| unlocked personal server account | timer check 5 นาที | S-background-sync, N-background-sync |

```mermaid
flowchart TD
  tick[check ทุก 5 นาที] --> safe{unlocked remote และไม่มี draft/dialog/worker}
  safe -->|ไม่พร้อม| defer[รอ state พร้อม]
  safe -->|พร้อม| age{last_sync ห่างอย่างน้อย 6 ชั่วโมง}
  age -->|ยังไม่ถึง| tick
  age -->|ถึงหรือไม่มีค่า| worker[quiet background worker ไม่ reset idle]
  worker --> last{มี last_sync ที่ไม่ใช่ 0}
  last -->|ไม่มี| full[full Sync และ decode]
  last -->|มี| revision[GET account revision]
  revision -->|ค่าติดลบ| logout[scoped Sign out และ Lock แม้ cleanup fail]
  revision -->|ค่าเดิม| stamp[save authenticated timestamp]
  revision -->|ค่าใหม่| full
  full --> stamp
  stamp --> result[refresh UI โดยคง status และ idle]
  worker -->|Lock ระหว่างรอ| hidden[ซ่อนข้อมูลและปฏิเสธ late unlocked result]
  revision -->|failure| error[แจ้ง error และ retry รอบถัดไป]
  full -->|failure| error
  stamp -->|failure| error
  error --> tick
  result --> tick
```

## WF-server-personal-export

| ผู้ใช้ | จุดเริ่ม | อ้างอิง |
|---|---|---|
| personal server account | Export vault หลัง Unlock | S-server-export, N-server-export |

```mermaid
flowchart TD
  open[เปิด Export vault] --> policy{policy verified และอนุญาต}
  policy -->|Unknown/Invalid/Denied| stop[แสดงเหตุผลหรือให้ Sync]
  policy -->|อนุญาต| form[เลือก format และกรอก master/file password]
  form --> proof{ยืนยัน master ใหม่จาก account KDF}
  proof -->|ผิด| stop
  proof -->|ผ่าน| raw[ถอด full raw snapshot ด้วย per-cipher key]
  raw --> scope[ตัด org/Trash/gated/restricted และแจ้ง count]
  scope --> format{รูปแบบ}
  format -->|CSV| csv[Login/Note source columns]
  format -->|JSON| json[8 ชนิดและ IDs จริง]
  format -->|Protected| protect[JSON encrypted ด้วย account KDF และ file password]
  csv --> gate{commit gate}
  json --> gate
  protect --> gate
  gate -->|ยกเลิก/Lock| cancel[ยกเลิกก่อนสร้างไฟล์]
  gate -->|ผ่าน| save[create_new และ sync; ไม่ทับไฟล์เดิม]
```

## WF-transfer-protected-json

Feature: Password-protected JSON · MVP: Native local vault · Latest: Updated

| ผู้ทำ | เริ่มเมื่อ | หลักฐาน |
|---|---|---|
| เจ้าของ local vault | เลือก password-protected JSON ใน Import/Export | S-transfer-protected, N-transfer-protected |

```mermaid
flowchart TD
  start[เลือก password-protected JSON] --> mode{Import หรือ Export}
  mode -->|Import| read[เลือกไฟล์และกรอกรหัสไฟล์]
  read --> bounds[ตรวจ envelope และ KDF bounds]
  bounds --> auth[derive key และ authenticate validation/data]
  auth --> stage[ตรวจ metadata และเพิ่ม fresh IDs ใน staging]
  stage --> importgate{commit gate ยังไม่ถูกยกเลิก}
  importgate -->|ผ่าน| save[บันทึกคลังทั้งชุดครั้งเดียว]
  mode -->|Export| confirm[กรอกรหัสไฟล์และ confirmation]
  confirm --> picker[เลือกชื่อไฟล์ใหม่]
  picker --> master[ตรวจ master password ของ session ปัจจุบัน]
  master --> encrypt[encrypt JSON ด้วย salt/IV/UUID ใหม่]
  encrypt --> exportgate{commit gate ยังไม่ถูกยกเลิก}
  exportgate -->|ผ่าน| write[create_new และ sync encrypted file]
  bounds -->|ผิด| error[แสดง error และคงข้อมูลเดิม]
  auth -->|ผิด| error
  stage -->|ผิด| error
  master -->|ผิด| error
  importgate -->|ยกเลิก| cancel[ทิ้ง staging และ password captures]
  exportgate -->|ยกเลิก| cancel
```

## WF-native-auth-help

Feature: Password hint และ recovery handoff · MVP: native server sign-in · Latest: Updated

```mermaid
flowchart TD
  login[Server sign-in] --> hint[Request password hint]
  hint --> email[Account email และ environment]
  email --> send[POST password-hint ไม่มี bearer]
  send -->|success| back[Login พร้อมข้อความส่งคำใบ้]
  send -->|error| email
  hint -->|Cancel หรือ Escape| login
  send -->|Cancel ระหว่างรอ| abandon[Login และไม่รับ late success]
  factor[Pending 2FA] --> recover[Use your recovery code]
  recover --> browser[System browser ไป web vault recover-2fa]
  recover --> pending[คง challenge และ deadline]
```

| Actor/ผลข้างเคียง | ขอบเขต |
|---|---|
| ผู้ใช้ที่ยังไม่เปิดคลัง | Hint ไม่อ่าน password และไม่แก้ vault/cache/remember proof; native กลับพร้อม email ที่กรอกใน memory |
| Browser handoff | ไม่แนบ email/password/token และไม่รับรองว่ากู้คืนบัญชีเสร็จ; Cancel ไม่ undo email request ที่ server รับแล้ว |

## Registration service ที่มีใน Rust

```mermaid
flowchart LR
  start[Start: email/name/consent] --> identity[Identity send-verification-email]
  identity -->|null / 204| check[CheckEmail result]
  identity -->|token| context[Memory context: server/email/token]
  link[Verified email link] --> clicked[Identity verification-email-clicked]
  clicked --> context
  context --> keys[SDK V2 keys + source KDF]
  keys --> finish[Identity register/finish]
  finish --> created[Remote account created]
  created -. งานที่ยังขาด .-> login[Modern-account Login/Sync และ GPUI routes]
```

| สถานะ | ขอบเขต |
|---|---|
| มี service แล้ว | native HTTPS, token ใน memory, V2 keys, ไม่มี local authentication/cache write |
| ยังต้องทำ | OS email deep link, organization policy/invite และ live/native visual; personal cards/worker/auto-login มีแล้วตาม WF-native-signup |

## Password derivation ต่อหนึ่ง attempt

```mermaid
flowchart LR
  config[Config snapshot] --> flag{SDK salt flag}
  prelogin[Identity password prelogin] --> flag
  flag -->|false| email[Normalized email salt]
  flag -->|true| server[Server salt หรือ email fallback]
  email --> auth[Auth master + server proof]
  server --> auth
  auth --> token[Token หรือ challenge retry ด้วย proof เดิม]
  token --> unlock[Independent nested unlock KDF/salt]
  unlock --> key{Supported account key}
  key -->|V1| sync[Sync แล้ว authenticated cache commit]
  key -->|V2 ยังขาด signed-state/blob| error[Fail โดยไม่ Sync/cache]
  sync --> cache[Cache unlock/reprompt ด้วย auth metadata เดิม]
```
