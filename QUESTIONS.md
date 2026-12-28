# คำถามสำหรับตอบครั้งเดียว

ตอบต่อท้ายแต่ละข้อได้เลย ไม่ต้องใส่รหัสผ่าน private key recovery code หรือ token ในไฟล์นี้

## 1. เซิร์ฟเวอร์และบัญชี

- ต้องการใช้กับ Vaultwarden server ใด (URL และเวอร์ชันถ้าทราบ)?
- วิธีเข้าบัญชีที่ใช้จริงคือรหัสผ่าน + TOTP, SSO, อนุมัติจากอุปกรณ์อื่น หรืออะไร?
- มีบัญชีทดสอบ Bitwarden cloud และ SSO หรือไม่? ส่งข้อมูลลับผ่านช่องทางปลอดภัยแยกจากไฟล์นี้ (Vaultwarden ตรวจด้วย server local แบบใช้แล้วทิ้งแล้ว)

คำตอบ: ผู้ใช้ยืนยันว่าต้องเชื่อมต่อ server เดิมและ self-hosted ได้ โดยใช้ Rust native; เพิ่มตัวเลือก Bitwarden US/EU และ Vaultwarden HTTPS แล้ว ยังไม่มี URL หรือบัญชีทดสอบจริง

## 2. Passkey ที่ต้องการ

เข้าใจว่าแอปนี้ต้องเป็นผู้ให้บริการ passkey ของเว็บไซต์ เก็บกุญแจในคลัง และให้เว็บไซต์เรียกผ่าน Windows/macOS ได้ รวมถึงอาจใช้ passkey เข้าบัญชีคลังด้วย ต้องการทั้งสองอย่างหรืออย่างแรก?

คำตอบ:

## 3. ชื่อและการติดตั้ง

- ต้องการชื่อแอปอะไร? ตอนนี้ใช้ Harbor Vault เป็นชื่อชั่วคราวที่ไม่ใช้เครื่องหมายของต้นทาง
- มีบัญชี Apple Developer และทีมที่จะลงนาม Credential Provider extension หรือไม่?
- Windows ต้องการติดตั้งเป็น MSIX/Appx ผ่านทางใด และมีใบรับรองลงนามหรือไม่?
- Windows และ macOS เวอร์ชันต่ำสุดที่ใช้งานจริงคืออะไร?
- installer แบบ NSIS ต่อผู้ใช้ใช้ได้หรือต้องการแบบอื่น และอนุญาตให้ลงทะเบียน `bitwarden://` หรือไม่? (Duo ต้องใช้)

คำตอบ: ใช้ `bitwarden://` เท่านั้น และต้องเข้ากันได้กับ Bitwarden 100% (2026-12-28) ข้ออื่นยังไม่ตอบ

## 4. SSH agent

- ใช้ Windows OpenSSH, Git Bash, WSL, macOS Terminal หรือเครื่องมือใดบ้าง?
- ใช้ ssh -A / agent forwarding และ Git commit signing หรือไม่?
- ต้องการอนุมัติทุกครั้ง หรือจำการอนุมัติไว้จนล็อกคลัง?

คำตอบ:

## 5. แพลตฟอร์มทดสอบ

- มี Mac สำหรับทดสอบ extension และเว็บไซต์จริงหรือไม่?

คำตอบ:

# สถานะปัจจุบัน (2026-12-23)

ยังไม่ใช่แอปที่เทียบเท่า desktop ต้นทางทั้งหมด รายละเอียดและข้อจำกัดการตรวจอยู่ใน
[VERIFICATION.md](VERIFICATION.md#desktop-parity-follow-up--2026-12-23)
และ [ความสามารถและช่องว่าง](docs/3-functional-requirements.md)

ทำแล้ว:
- native GPUI (egui เป็น reference), คลัง local เข้ารหัส และบัญชี Bitwarden/Vaultwarden หลายบัญชี
- organizations/collections, attachments, TOTP, Send, import/export, SSH agent (Ed25519/RSA/ECDSA)
- password/SSO/device login, two-step รวม WebAuthn, session timeout, PIN/Windows Hello unlock, push

ยังต้องทำ:
- **Passkey ของเว็บไซต์ยังไม่อยู่ในตัวติดตั้ง**: บน Windows สร้างและใช้ passkey ได้ผ่านแพ็กเกจทดสอบเท่านั้น ([installer/passkey-dev.ps1](installer/passkey-dev.ps1)) การแจกจริงต้องมีแพ็กเกจที่ลงนาม ส่วน macOS ยังไม่มี signed extension/IPC
- passkey ถือว่าการปลดล็อกคลังคือการยืนยันตัวผู้ใช้ จึงขอแค่กด Approve; ถาม Windows Hello เฉพาะรายการที่เปิด master password reprompt ทดสอบแล้วกับ local vault, Vaultwarden 1.38.0 และสร้าง/เข้าเว็บจริงผ่าน Windows ใน local vault
- legacy PEM SSH key และ peer-process identity; ทดสอบ Duo, login ด้วย passkey และ import ตรงจาก 1Password/LastPass/Keeper กับของจริง
- ใบรับรอง code signing ของ Windows; มี updater ผ่าน GitHub Releases และ installer แบบไม่ลงนามแล้ว ([installer/build.ps1](installer/build.ps1)) (tray บน Windows มีแล้ว; autotype และ global shortcut ของมันอยู่หลัง flag ที่ต้นแบบปิดไว้ จึงเลื่อน)
- OS secure memory และ security review
- ตรวจกับ Bitwarden cloud, SSO จริง และ official clients; ทดสอบ macOS จริงและเทียบ runtime ต้นทาง
- import ตรงจากเบราว์เซอร์ในเครื่องแบบต้นแบบ: ต้องใช้ helper สิทธิ์สูง รอเจ้าของตัดสินใจ

ยังไม่ควรย้ายข้อมูลจริงทั้งหมดเข้ารุ่นนี้ เก็บสำรองข้อมูลเดิมไว้ก่อน

Windows OpenSSH: บันทึกรอบแรกพบ named-pipe Access is denied (os error 5); รอบหลังบันทึกว่า local list/sign/verify ผ่าน (ดู docs/3 และ VERIFICATION.md)
