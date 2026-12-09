# คำถามสำหรับตอบครั้งเดียว

ตอบต่อท้ายแต่ละข้อได้เลย ไม่ต้องใส่รหัสผ่าน private key recovery code หรือ token ในไฟล์นี้

## 1. เซิร์ฟเวอร์และบัญชี

- ต้องการใช้กับ Vaultwarden server ใด (URL และเวอร์ชันถ้าทราบ)?
- ต้องรองรับ Bitwarden cloud ด้วยไหม?
- วิธีเข้าบัญชีที่ใช้จริงคือรหัสผ่าน + TOTP, SSO, อนุมัติจากอุปกรณ์อื่น หรืออะไร?
- มีเซิร์ฟเวอร์ทดสอบกับบัญชีทิ้งได้หรือไม่? ส่งข้อมูลลับผ่านช่องทางปลอดภัยแยกจากไฟล์นี้

คำตอบ: ผู้ใช้ยืนยันว่าต้องเชื่อมต่อ server เดิมและ self-hosted ได้ โดยใช้ Rust native; เพิ่มตัวเลือก Bitwarden US/EU และ Vaultwarden HTTPS แล้ว ยังไม่มี URL หรือบัญชีทดสอบจริง

## 2. Passkey ที่ต้องการ

เข้าใจว่าแอปนี้ต้องเป็นผู้ให้บริการ passkey ของเว็บไซต์ เก็บกุญแจในคลัง และให้เว็บไซต์เรียกผ่าน Windows/macOS ได้ รวมถึงอาจใช้ passkey เข้าบัญชีคลังด้วย ต้องการทั้งสองอย่างหรืออย่างแรก?

คำตอบ:

## 3. ชื่อและการติดตั้ง

- ต้องการชื่อแอปอะไร? ตอนนี้ใช้ Harbor Vault เป็นชื่อชั่วคราวที่ไม่ใช้เครื่องหมายของต้นทาง
- มีบัญชี Apple Developer และทีมที่จะลงนาม Credential Provider extension หรือไม่?
- Windows ต้องการติดตั้งเป็น MSIX/Appx ผ่านทางใด และมีใบรับรองลงนามหรือไม่?
- Windows และ macOS เวอร์ชันต่ำสุดที่ใช้งานจริงคืออะไร?

คำตอบ:

## 4. SSH agent

- ใช้ Windows OpenSSH, Git Bash, WSL, macOS Terminal หรือเครื่องมือใดบ้าง?
- กุญแจที่มีอยู่เป็น Ed25519, RSA หรือ ECDSA?
- ใช้ ssh -A / agent forwarding และ Git commit signing หรือไม่?
- ต้องการอนุมัติทุกครั้ง หรือจำการอนุมัติไว้จนล็อกคลัง?

คำตอบ:

## 5. การย้ายข้อมูลและแพลตฟอร์มทดสอบ

- มีข้อมูลเดิมในเซิร์ฟเวอร์ที่จะ sync โดยตรง หรือจำเป็นต้อง import ไฟล์ด้วย?
- มี Mac สำหรับทดสอบ extension และเว็บไซต์จริงหรือไม่?
- ต้องการหน้าตาใกล้ต้นทาง หรือยอมรับหน้าตาใหม่แบบ native นี้?

คำตอบ:

# สถานะปัจจุบัน

นี่เป็นการเริ่มสร้างตามคำขอ “อะไรทำได้ก็ทำไปก่อน” ยังไม่ใช่แอปที่เทียบเท่า desktop ต้นทางทั้งหมด

ทำแล้ว:
- หน้าต่าง Rust/egui ที่ build เป็น executable ได้
- คลังข้อมูล local เข้ารหัส AES-256-GCM ใช้ PBKDF2-HMAC-SHA256 600,000 รอบ
- เพิ่ม/แก้ไขข้อมูล login, note, card, identity และ SSH key; ค้นหา favorite ย้ายถังขยะ/คืนค่า
- เก็บ card และ identity เป็นชื่อกับข้อมูลลับ/โน้ต ยังไม่ใช่ structured fields ครบแบบต้นทาง
- สร้างรหัสผ่าน สร้าง/นำเข้า Ed25519 OpenSSH key แบบไม่เข้ารหัส
- SSH agent มี Windows named pipe และ Unix socket ขออนุมัติทีละครั้งก่อนเซ็น
- ล็อกคลังแล้วเอากุญแจออกจาก agent; ตรวจซ้ำหลังอนุมัติ ป้องกันการเซ็นหลังล็อก
- ตรวจ session binding ของ host แบบ Ed25519/RSA-SHA2/ECDSA P-256/P-384; ปฏิเสธ forwarding และ host certificate
- Rust passkey core: ES256, COSE public key, attestation none, ตรวจ RP/exclusion, assertion DER และ counter ตามต้นทาง; เรียกตรวจได้ใน self-check เท่านั้น

ยังต้องทำ:
- **Passkey ของเว็บไซต์บน Windows/macOS ยังใช้ไม่ได้**: ยังไม่มี Windows COM authenticator adapter/แพ็กเกจลงทะเบียน และ macOS signed extension/IPC
- ไม่มี OS user verification/Windows Hello/Touch ID; core ไม่อ้างว่าผ่าน UV และไม่อ้างว่า sync แล้ว
- ตรวจความเข้ากันได้กับบัญชี Bitwarden/Vaultwarden จริง (เพิ่ม password/TOTP login, PBKDF2/Argon2id, token refresh, personal vault sync และ login/note/Ed25519 editing แล้ว)
- SSH user key แบบ RSA/ECDSA, encrypted private-key import, forwarding, peer-process identity และการจำอนุมัติ
- SSO/2FA นอกเหนือ TOTP, บัญชีหลายบัญชี, organizations/collections, shared folders, attachment, TOTP, Send, import/export, tray, global shortcuts, updater และ installers
- clipboard timeout, OS screen-lock/suspend integration, OS secure memory และ security review
- ทดสอบ macOS จริงและเทียบ runtime ต้นทาง; target ที่ให้มาเป็น installer source ไม่มี original executable ให้รัน

ยังไม่ควรย้ายข้อมูลจริงทั้งหมดเข้ารุ่นนี้ เก็บสำรองข้อมูลเดิมไว้ก่อน


Windows transport verification: named-pipe client connection returned Access is denied (os error 5) in this environment. Actual Windows OpenSSH compatibility remains unverified. See VERIFICATION.md; the OS diagnostic is retained as --self-test --self-test-pipe.
