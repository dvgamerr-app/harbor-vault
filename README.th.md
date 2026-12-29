<div align="center">

<img src="assets/app/icon.svg" width="72" alt="โลโก้ Harbor Vault" />

# Harbor Vault

**แอป Windows แบบ native สำหรับบัญชี Bitwarden หรือ Vaultwarden เขียนด้วย Rust**

รวมรหัสผ่าน รหัสยืนยัน และ SSH key ไว้ในโปรแกรมเดียว ไม่ใช้ Electron หรือ WebView
และมีคลังแบบออฟไลน์แยกต่างหากสำหรับคนที่ไม่อยากมีบัญชี

[![Stars](https://img.shields.io/github/stars/dvgamerr-app/harbor-vault?style=for-the-badge&color=175ddc)](https://github.com/dvgamerr-app/harbor-vault/stargazers)
[![Release](https://img.shields.io/github/v/release/dvgamerr-app/harbor-vault?style=for-the-badge&color=175ddc)](https://github.com/dvgamerr-app/harbor-vault/releases)
[![Licence](https://img.shields.io/badge/licence-GPL--3.0-175ddc?style=for-the-badge)](LICENSE)
[![Platform](https://img.shields.io/badge/windows-x64-175ddc?style=for-the-badge)](docs/install.md)

[เว็บไซต์](https://dvgamerr.app/harbor-vault/) · [เริ่มใช้งาน](#เริ่มใช้งาน) · [คู่มือติดตั้ง](docs/install.md) · [English](README.md)

<img src="docs/screenshots/vault.png" width="270" alt="รายการในคลังพร้อมรายละเอียดของ login" />
<img src="docs/screenshots/ssh-approval.png" width="270" alt="หน้าขออนุมัติการเข้า SSH" />
<img src="docs/screenshots/generator.png" width="270" alt="หน้าสร้างรหัสผ่าน" />

**⭐ ถ้าอยากให้มี client แบบ native สำหรับคลังของคุณ กด star ให้หน่อย คนอื่นจะได้หาเจอง่ายขึ้น**

</div>

> [!WARNING]
> Harbor Vault ยังอยู่ในช่วงแรก และยังไม่เคยผ่านการตรวจความปลอดภัยจากคนนอก ควรสำรองข้อมูลและเก็บ client
> ทางการของ Bitwarden ไว้ด้วย ดู[สิ่งที่ทดสอบแล้ว](#สิ่งที่ทดสอบแล้ว)

## ทำไมต้อง Harbor Vault

- **เป็นแอป native จริง** หน้าจอวาดด้วย GPU ผ่าน [GPUI](https://www.gpui.rs/) ไม่ใช่เบราว์เซอร์ในหน้าต่าง
- **ใช้ server เดิมได้** เข้าบัญชี Bitwarden US, EU หรือ Vaultwarden ของคุณเองผ่าน HTTPS
- **หรือไม่ใช้ server เลย** คลังในเครื่องเป็นไฟล์เข้ารหัสไฟล์เดียว
- **SSH key อยู่ในคลัง** `ssh` และ `git` จะขอให้ Harbor Vault เซ็น โดยคุณเลือกเองว่าจะอนุญาต server ไหน

## ความสามารถ

|     | ความสามารถ             | รายละเอียด                                                                                           |
| :-: | :--------------------- | :-------------------------------------------------------------------------------------------------- |
| 🔑  | **เก็บได้หลายประเภท**    | Login, บัตร, ข้อมูลส่วนตัว, โน้ตแบบ Markdown และ SSH key พร้อมช่องกำหนดเอง โฟลเดอร์ รายการโปรด และ archive |
| ⏱️  | **รหัสยืนยัน**           | แสดงอยู่ข้างรหัสผ่าน คำนวณได้โดยไม่ต้องต่อเน็ต และตั้งค่าจากภาพ QR ได้ |
| 🖥️  | **SSH agent**          | รองรับ Ed25519, RSA และ ECDSA ผ่าน OpenSSH ของ Windows คำขอหมดอายุใน 60 วินาที                              |
| 🎲  | **Generator**          | รหัสผ่าน 5–128 ตัว, passphrase 3–20 คำ, username และประวัติ                                               |
| ⌨️  | **ใช้คีย์บอร์ดได้**        | พิมพ์ค้นหา กด Enter เปิดรายการแรก แล้วกด Ctrl+P คัดลอกรหัสผ่าน กด F1 ดูปุ่มลัดทั้งหมด และเปิดใช้ Ctrl+Alt+H เพื่อเรียกแอปจากโปรแกรมอื่นได้ |
| 🩺  | **ตรวจรหัสผ่าน**         | หารหัสที่อ่อนและใช้ซ้ำในเครื่อง และเมื่อสั่ง จะตรวจกับ Have I Been Pwned โดยไม่ส่งรหัสผ่านออกไป |
| 📦  | **Import และ export**  | Import จาก Bitwarden และรูปแบบอื่นอีกกว่า 60 แบบ เช่น Chrome, KeePass, 1Password หรือเข้าสู่ระบบ 1Password, LastPass, Keeper เพื่อดึงข้อมูลตรง; export เป็น `.json`, `.csv`, `.json` แบบมีรหัส และ `.zip` พร้อมไฟล์แนบ                                       |
| ✉️  | **Send**               | ส่งข้อความหรือไฟล์ด้วยลิงก์จากบัญชี server                                                                      |
| 👥  | **Organizations**      | ใช้ collection, สิทธิ์ และ policy จาก server                                                               |
| 📴  | **เปิดแบบออฟไลน์**       | ดูข้อมูลที่ sync ล่าสุดได้โดยไม่ต้องต่อเน็ต แต่การแก้ไขต้องต่อเน็ต                                                    |
| 💾  | **สำรองอัตโนมัติ**        | คลังในเครื่องมีสำเนาที่เข้ารหัสวันละหนึ่งไฟล์ ย้อนหลัง 14 วัน ในโฟลเดอร์ที่เลือกเอง |
| 🔒  | **ระวังให้ตั้งแต่แรก**      | ล็อกเมื่อไม่ได้ใช้เครื่องครบ 5 นาที ล้างค่าที่ copy ใน 5 นาที และไม่ให้เข้าประวัติ clipboard                                   |

<details>
<summary><b>ภาพหน้าจอเพิ่มเติม</b></summary>

<br />

![คลัง](docs/screenshots/vault.png)
![เพิ่ม login](docs/screenshots/add-login.png)
![Import data](docs/screenshots/settings.png)
![ปลดล็อก](docs/screenshots/unlock.png)

ข้อมูลในภาพเป็นข้อมูลสมมติ

</details>

## เริ่มใช้งาน

1. ดาวน์โหลด `harbor-vault-<version>-setup.exe` จาก [release ล่าสุด](https://github.com/dvgamerr-app/harbor-vault/releases/latest)
2. เปิดไฟล์เพื่อติดตั้ง ไม่ต้องใช้สิทธิ์ admin ตัวติดตั้งยังไม่มี code signing ถ้า SmartScreen เตือนให้กด
   **More info** แล้วกด **Run anyway**
3. เลือก **Local vault** แล้วตั้ง master password อย่างน้อย 12 ตัว หรือเลือก **Server account** เพื่อเข้าบัญชีเดิม

> [!IMPORTANT]
> master password กู้คืนไม่ได้ คลังในเครื่องอยู่ที่ `%LOCALAPPDATA%\Programs\Harbor Vault\harbor.vault`
> แอปเก็บสำเนารายวันไว้ข้างไฟล์นี้ ควรเลือกโฟลเดอร์ในไดรฟ์อื่นที่ **Settings → Security** เผื่อไดรฟ์นี้เสีย

หรือ build เองด้วย Rust 1.95 ขึ้นไปและ MSVC build tools:

```powershell
git clone https://github.com/dvgamerr-app/harbor-vault.git
cd harbor-vault
cargo run --bin harbor-vault
```

การอัปเดต สำรองข้อมูล และปัญหาที่พบบ่อยอยู่ใน[คู่มือติดตั้ง](docs/install.md)

## ใช้กับ SSH

เพิ่ม SSH key ในคลัง เปิด SSH agent ใน **Settings** แล้วตรวจว่า Windows เห็น key:

```powershell
ssh-add -L
```

หลังจากนั้น `ssh` และ `git` ผ่าน SSH จะขอ Harbor Vault ให้คุณกด **Approve** หรือ **Decline**
เลือกใน **Settings** ได้ว่าจะถามทุกครั้ง ไม่ถาม หรือถามครั้งเดียวต่อ key และ server จนกว่าคลังจะล็อก
ใช้ agent forwarding (`ssh -A`) ได้ และหน้าขออนุมัติจะบอกเมื่อคำขอมาจาก agent ที่ส่งต่อ

## สิ่งที่ทดสอบแล้ว

| ส่วน                                              | สถานะ                                        |
| :----------------------------------------------- | :------------------------------------------- |
| คลังในเครื่อง, generator, SSH agent กับ OpenSSH ของ Windows | ทดสอบบน Windows 11 แล้ว                    |
| Sign-in, sync, แก้ไขรายการ และ organization         | ทดสอบกับ Vaultwarden 1.38.0 ในเครื่องแล้ว         |
| Bitwarden cloud, SSO, Windows Hello              | มีโค้ดแล้ว แต่ยังไม่ได้ทดสอบกับบริการหรือเครื่องจริง       |
| Duo, เข้าสู่ระบบด้วย passkey (Windows)              | มีโค้ดแล้ว แต่ยังไม่ได้ทดสอบกับ Duo หรือ passkey จริง   |
| Import จากโปรแกรมอื่น                              | ตรวจกับข้อมูลทดสอบ ยังไม่ได้ลองไฟล์จากโปรแกรมจริง       |
| ดึงข้อมูลตรงจาก 1Password, LastPass, Keeper | ตรวจกับข้อมูลตัวอย่างและเซิร์ฟเวอร์จำลอง ยังไม่ได้ลองกับบัญชีจริง |
| Website passkey                                  | ยังไม่อยู่ในตัวติดตั้ง มีเฉพาะแพ็กเกจทดสอบบน Windows     |
| macOS และ Linux                                  | ยังไม่รองรับ และยังไม่เคยรันบนระบบเหล่านี้             |

## เอกสาร

- [ติดตั้ง อัปเดต สำรองข้อมูล และออกรุ่น](docs/install.md) (อังกฤษ)
- [Requirement และดีไซน์](docs/0-index.md)
- [บันทึกการตรวจ](VERIFICATION.md) และ[บันทึกการพัฒนา](docs/development-log.md)

## สนับสนุนโปรเจกต์

- ⭐ [กด star](https://github.com/dvgamerr-app/harbor-vault/stargazers)
- 🐛 [แจ้งปัญหา](https://github.com/dvgamerr-app/harbor-vault/issues) อย่าแปะรหัสผ่าน key หรือไฟล์ export จริง
- 💙 [Sponsor](https://github.com/sponsors/dvgamerr)

## สัญญาอนุญาต

[GPL-3.0](LICENSE) บางส่วน port มาจาก client ของ Bitwarden ที่เป็น GPL-3.0 ดู [licenses](licenses)
Harbor Vault เป็นโปรเจกต์อิสระ ไม่ได้เกี่ยวข้องหรือได้รับการรับรองจาก Bitwarden, Inc. หรือโปรเจกต์ Vaultwarden
