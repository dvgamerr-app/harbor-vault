[← กลับ index](0-index.md)

# คุณภาพระบบและเกณฑ์ตรวจ

Feature: การรับงาน · MVP: MVP1 / เป้าหมาย parity · Latest: New

| Key | หมวด | เกณฑ์วัดผล | ระดับ/สถานะ |
|---|---|---|---|
| NFR-clipboard-preference-safety | Clipboard/storage | settings ≤64 KiB, version/typed delay/canonical identity/unique accounts; atomic pending write; expiry ล้างเฉพาะ owned exact text | core deterministic boundary/invalid/pending/isolation probes; GPUI native expiry/replacement ผ่าน; บน Windows ค่าที่ copy ไม่เข้า clipboard history และ cloud sync |
| NFR-remember-device-storage | Security/storage | DPAPI UI forbidden, token ≤16 KiB/file ≤64 KiB, typed/versioned envelope, no plaintext prefs/cache/logs, zeroizing native buffers และ atomic pending writes | Windows DPAPI roundtrip/binding/malformed/failure ผ่าน; source email-only record ต่างโดยเจตนาเพื่อ native environment isolation; Miri unavailable บน toolchain นี้ |
| NFR-sso-locked-storage | Security/storage | DPAPI แยก auth-only purpose/account/server/device, file ≤256 KiB/protected plaintext ≤128 KiB; server expiry + explicit refresh, metadata-only catalog ≤1024 entries; ไม่มี password/raw key/callback/OTP/remembered proof; cache format เดิมไม่เปลี่ยน | 21 cross-process และ 4 native flows จาก seeded grant; old DPAPI compatible; restore refresh เพิ่มใน N-sso-refresh; memory locked refresh มี 25 Desktop/7 GPUI/6 source-error cases ผ่าน; injected deadline ไม่ใช่ real idle/sleep-resume proof; other OS/live account/physical/a11y ยังขาด |
| NFR-build-native-pass | Build | cargo fmt --check, clippy --all-targets --all-features -- -D warnings, test และ build ต้อง exit 0 | ตรวจในรอบนี้ |
| NFR-build-reconstruction-check | Build | rebuild_check ต้องรายงาน build/screenshot โดยบอกส่วน incomplete ตรงตามผล | ตรวจในรอบนี้ |
| NFR-docs-source-trace | ความตรวจสอบได้ | ทุก FR มี source และทุก AC มี FR tag | ตรวจด้วย throwaway Bun assertion |
| NFR-docs-link-resolve | เอกสาร | relative file links ทุกลิงก์ต้องมีปลายทางและ index ต้องรวมทุกหน้า | ตรวจด้วย throwaway Bun assertion |
| NFR-session-no-secrets | ความลับ | lock ต้องไม่เหลือรายการ/รหัส generator ในหน้าจอ และ SSH sign ต้องไม่ผ่าน | implementation เดิมมี self-check บางส่วน |
| NFR-session-background-responsive | การตอบสนอง | worker server ทำงานโดย UI ยังวาดและมี cancel ได้ | ยังต้องตรวจ live server |
| NFR-passkey-cancel-bound | เวลา | source กำหนดเลือก credential 60 วินาทีและรอ unlock สูงสุด 5 นาที | S-fido; ไม่ใช้เป็น timeout ทั้งแอป |
| NFR-platform-parity-evidence | ความเข้ากันได้ | รับรอง OS เฉพาะ platform/provider ที่ทดสอบ list/sign และ ceremony จริง | Windows OpenSSH local list/sign/verify ผ่าน; remote SSH, Unix และ OS passkey ยังไม่ผ่าน |
| NFR-data-no-migration | ข้อมูล | เพิ่ม harbor.accounts แบบ versioned โดยไม่แก้รูปแบบหรือทับ harbor.vault | ไม่มี migration ของข้อมูลเดิม |
| NFR-runtime-no-false-parity | การสื่อสาร | build ผ่านไม่ใช้แทนหลักฐาน live account หรือ parity ต้นแบบ | มีข้อจำกัดในเอกสาร |
| NFR-native-design-consistent | หน้าจอ | ทุกหน้าที่มีอยู่ใช้ token และ Inter จาก N-design; ไม่มี palette สีเขียวเดิม | เทียบรายการหน้าใน 9-design.md |
| NFR-native-keyboard-controls | การเข้าถึง | ปุ่ม GPUI เป็น focusable Button; Tab/Enter ใช้งานได้และ focus มองเห็น; target ≥24px | ตรวจ native runtime; ไม่ใช้ผล axe แทน |
| NFR-cache-authenticated-storage | Cache | ไม่มี token/account key/item plaintext บนดิสก์; metadata tamper และรหัสผิดต้องเปิดไม่ได้ | core fixtures; AES-GCM และ domain-separated key |
| NFR-cache-resource-bounds | Cache | file ≤96 MiB, plaintext ≤64 MiB และ KDF cost ตาม N-server | ตรวจ input ก่อนถอดรหัส/derive |
| NFR-native-layout-bounds | Layout | GPUI/egui ขั้นต่ำ 1180×680; เนื้อหายาวเลื่อนอ่านได้โดยไม่บัง action | ตรวจภาพและฟอร์มจริง |
| NFR-native-virtual-item-rows | ตารางใหญ่ | 501 รายการต้องสร้างแถวเฉพาะ viewport/measurement และเลื่อนไปแถวสุดท้ายเหนือ batch footer ได้; ความสูง 56px | owned native fixture ผ่านช่วงไม่เกิน 11 แถว; general latency และ full keyboard/a11y ยังไม่รับรอง |
| NFR-local-uri-format-compatibility | Local vault | v1 อ่านได้โดยไม่ rewrite; typed URI ใช้ v2 หรือ v3 เมื่อมี custom fields + authenticated version; writer เก่าปฏิเสธ และ write/read cap 32 MiB ตรงกัน | format/downgrade/oversize rollback probes และ native old/new reader; KDF ไม่เปลี่ยน |
