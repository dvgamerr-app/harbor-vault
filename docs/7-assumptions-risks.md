[← กลับ index](0-index.md)

# สมมติฐาน ความเสี่ยง และลำดับพัฒนาต่อ

| Native authentication | สถานะ/ขอบเขต |
|---|---|
| Native IPC identity | production Main/Renderer backend ใช้ pinned Noise SDK ผ่าน current-user-only pipe; source ผูก first connection announcement ไม่เชื่อ payload/originalSource แต่ announcement ไม่ใช่ OS/browser identity attestation และ Noise NN ไม่ authenticate active MITM; account permission/TDE trust และ GPUI lifecycle เชื่อมแล้ว; Windows manifest/registration code และ GPUI worker เชื่อมแล้ว; source/core/fake-registry/manifest-launched encrypted Discover ผ่าน แต่ native registry IO และ installed-browser delivery ยังไม่รับรอง; ตรวจ owner ก่อนและก่อนเขียน แต่ไม่ใช่ atomic coordination กับ installer อื่น |
| Protected account context | Windows เก็บ UUID/URL/mode/flag หลัง authenticated profile ของ SSO หรือ Sync/cache commit ด้วย DPAPI binding แยก server/email/device โดยไม่มี password/token/key; cache header หรือ cached unlock สร้าง proof นี้ไม่ได้; อ่าน settings/barrier/TDE proof ใหม่ทุกครั้ง flag ที่เก็บเป็น snapshot ตอน authenticate แต่ runtime ใช้ config ใหม่แยกต่างหาก พร้อม account generation/peer apply/GPUI แล้ว |
| Native shared driver | SDK driver ใช้ bounded queue และ per-account generation/live gate ก่อน production Desktop/cache apply; runtime แยก config/error และ worker สูงสุด 5; สองบัญชีต่าง server/UUID ผ่าน original WASM/proxy จริงทั้ง legacy/V2 พร้อม 8 single-account regressions; GPUI retained-session wiring และ inactive Locked→Unlock ยังขาด; callback timestamp แบบ void ล้มเหลวจะหยุด host และคง Storage ไว้ ถ้า persist remote Lock ไม่ผ่าน vault ยังไม่ถูก Lock จึงต้องแสดง failure ให้ตรงสภาพจริง |
| Shared Lock ordering | pause/resume ส่ง Lock timestamp เดิมซ้ำแล้ว apply ได้; inactive timeout ผ่าน 38 owned processes; restart ระหว่าง held Lock จำลองปัญหาได้จริง 4 legacy/V2 cases รวม 12 processes: quiet rebind รายงาน Locked แต่ Desktop ยังเปิด และการประกาศ key เดิมเป็น manual Unlock ทำให้ browser รับ Unlock ใหม่; แก้แล้ว (2026-12-23): persisted Lock ถูก relock หลัง restart/rebind; ไม่ใช่ proof ของ GPUI handler หรือ race ทุกแบบ |
| Inactive timeout | GPUI timer ล้าง inactive session ได้ขณะ worker ยืม Desktop และประกาศ Lock แยกบัญชีโดยคง live config; original WASM 10 cases + single-account 8 + isolated GPUI 2 ผ่าน รวม 38 processes; fixture ปรับ age/retained binding เฉพาะการทดสอบ ไม่ใช่ proof ของ full switcher หรือ remote timeout policy; storage failure หลัง expiry ห้ามอ้างว่า vault ไม่เปลี่ยน |
| Account peer lifetime | runtime เก็บ SDK peer แยกบัญชีสูงสุด 5 พร้อม retired eligibility barrier ป้องกัน catalog เก่าสร้าง peer กลับหลัง logout; unbind/pause คง recorded state แต่ถอนสิทธิ์ และ sign_out fence IO เฉพาะบัญชีก่อนลบ context; 26 GPUI + 10 core cases ผ่าน โดย SDK 79 files/dependencies คงเดิม ส่วน generic restart reattachment ยังไม่ครบ |
| Retained navigation | Manual Switch/Add เก็บ keys/idle/suppression โดยไม่มี Unlock ใหม่ พร้อม MRU/status/max-five ที่ผ่าน 14 native cases และ guard Delete/Archive/unsaved edit/Settings/password hint ผ่านอีก 10 native cases; สถานะ auth/modal อื่น, ภาพ/a11yทุกหน้า และ automatic SSO composition ยังไม่พิสูจน์ครบ |
| Background shared receipt | Desktop แยก selected route จาก session และ startup IO; cache/SSO grant เบื้องหลังไม่เปลี่ยน foreground/reprompt/startup หรือกิน pending SSO บัญชีอื่น; original WASM/proxy ผ่าน 8 legacy/V2 cases รวม no-master Connector และ gate เปลี่ยนระหว่างค้าง Sync; initial Connector auto-unlock ข้ามเฉพาะ fixture seed ไม่ใช่ proof ของ automatic UI; expiry-interleaving/late identity-write failure และ GPUI หลายบัญชียังไม่พิสูจน์ |
| Standard device request | push เป็นเพียง trigger ต้อง refetch ด้วย secret code และตรวจ immutable request/key/device/time กับ authenticated profile/private state ก่อนเปิดข้อมูล; private RSA/code ไม่ลง disk; ไม่รับรอง unsigned sender authenticity เกิน source SDK |
| Device/shared cache | primary v2 ใช้ original user key derive payload key และ master wrapping; v1 อัปเกรดหลัง password/data restore สำเร็จพร้อม exact encrypted backup ไม่มี eager migration; shared-accounts v3 แยก HMAC domain และ UUID-bound AAD ไม่เก็บ raw key ซ้ำ; ไม่มี master password จะไม่มี password cache แต่ backend เปิด shared snapshot ได้เมื่อ caller ผ่าน permission/trust; signed security version มาก่อน timestamp; SDK/GPUI snapshot dispatch เชื่อมแล้ว; first-login bootstrap ของ standard SSO master-password account ผ่าน owned runtime/GPUI แล้ว Connector/TDE bootstrap ฝั่ง backend ผ่าน 12 encrypted/4 direct permission cases เพิ่มแล้ว แต่ automatic UI composition และ inactive-account parity ยังไม่รับรอง และ reader เก่าที่ไม่มี v2 อ่านไม่ได้ |
| Windows trusted device | SDK device key แยกจาก user key/offline cache/remembered 2FA; DPAPI ผูก account/server/subject/device และคงข้าม Lock/logout; server รับ trust แล้วแต่ storage ล้มเหลวต้องรายงานและ retry local package ใน memory; ไม่อ้างว่าปิดโปรเซสแล้ว retry package เดิมได้; admin proof เป็น one-time record แยก ไม่ใช้ TTL ของ type 0; JIT/shared unlock และ OS อื่นยังขาด |
| Password policy/change | identity/2FA → restricted form → rewrap key เดิม → logout ผ่าน fake HTTPS/SDK; ไม่มี live account/pixel/a11y/cross-platform locale proof จึงไม่รับรองทั้ง Feature |
| Password-change transport ambiguity | ถ้าไม่รับ response จะไม่อ้างว่าสำเร็จ; ข้อความให้ลอง login ด้วยรหัสใหม่ก่อน retry; หลังรับ HTTP success retry ได้เฉพาะ cleanup และไม่ส่ง update ซ้ำ |
| Cache normalization | cache เดิมไม่มี discriminator ใช้ Rust normalization เดิม; cache ใหม่ใช้ authenticated ecmascript discriminator; unknown/tampered metadata ปฏิเสธ ไม่มี silent fallback หรือ eager rewrite |
| Invitation scope | actual Desktop DI เป็น Noop สำหรับ invite; direct/open acceptance เป็น web-only ใน source นี้ ส่วน organization vault/SSO/policy-change บน Desktop ยังอยู่ใน scope |
| Signup CLI proof | CLI arguments อาจอ่านได้ผ่าน local process inspection; parser/Debug/error ไม่ log proof แต่ไม่อ้างว่าซ่อน argv; masked in-app entry เป็นอีกทางเลือก |
| หลักฐาน | source classifier/model, HTTPS fake account, GPUI worker/render และ Windows DPAPI/native restart ผ่าน |
| ยังไม่รับรอง | live account/email, full Angular/Rx runtime, physical keyboard/paste/pointer/pixels/a11y; Miri ใช้ไม่ได้บน Windows toolchain นี้ |
| ยังไม่ครบ | secure store บน OS อื่น, provider อื่น/Signup OS link delivery, SSO TDE JIT/packaged callback/automatic discovery, optional account/settings password/KDF flows; live/native visual ยังไม่รับรอง |
| SSO auth-only state | Windows validated auth-only grant เก็บใน DPAPI purpose/account/server/device scoped record; close/relaunch ตรวจ expiry/profile ก่อน locked route; ไม่มี items/raw key/password/OTP/PKCE ใน record; restore/Unlock refresh และ failed-profile retry guard มีแล้ว; per-base FileLock กัน concurrent backend อยู่เดิม; packaged second-instance focus/URI/other OS ยังขาด; deletion failure รายงานและไม่อ้างว่าลบสำเร็จ |
| SSO refresh failure | rotated token เก็บก่อน profile IO และคงใน memory เมื่อ disk save fail; failed profile flag กัน retry bypass; ถ้า checkpoint write ล้มเหลวต้องแจ้ง แม้ retry/Unlock ใน process เดิมยังใช้ new token ได้ การ close/restart อาจต้อง SSO ใหม่เมื่อ server หมุนค่าเก่าแล้ว; ไม่อ้างว่า old token ยังใช้ได้หรือ replay ปลอดภัย |
| Connector retained grant | เพิ่ม encrypted PrivateKey ใน token whitelist และ hydrate จาก authenticated profile เมื่อ record เก่าไม่มี; ไม่เพิ่ม plaintext secret หรือเปลี่ยน envelope/cache version; SDK account verification ยังบังคับและ Sign out ล้าง record; ถ้าไม่มี encrypted metadata ต้อง SSO ใหม่ |
| SSO callback | native dev ใช้ loopback 8065–8070; จองทุก resolved loopback address และข้าม connection ที่ยังไม่เป็น HTTP request; bound header/code/state และ I/O timeout เข้มกว่า Node default; packaged protocol และ live IdP ยังไม่รับรอง |
| Auth help | HTTPS fake ไม่ส่งอีเมลจริง; recovery launch collector ไม่เปิด browser จริง; full-router remembered-email rehydration ยังไม่ตรวจ |
| Hardware | YubiKey hardware/OS input/NFC ยังไม่ทดสอบ |
| Mandatory routes | enforced reset เข้า restricted password-change; enrolled Key Connector เปิดด้วย typed SSO proof เท่านั้น ส่วน password/device proof ยังปฏิเสธ connector; new-account enrollment และ existing-master migration เป็น restricted native routes แล้ว; fresh key ห่อ user key เดิม, durable barrier กัน old-cache read ระหว่าง commit, error logout; JIT อื่นยังขาด |


Feature: ขอบเขตการรับรอง · MVP: MVP1 · Latest: New

| Key | ประเภท | รายละเอียด | Owner | ต้องการภายใน | สถานะ | วิธีจัดการ |
|---|---|---|---|---|---|---|
| AS-source-desktop-baseline | สมมติฐาน | source ที่ให้เป็นฐานสำหรับ flow | ผู้ดูแลต้นแบบ | รอบนี้ | ใช้ชั่วคราว | ยืนยันรุ่นและ flags ก่อน parity |
| RSK-source-runtime-difference | ความเสี่ยง | route ที่มีใน source อาจถูกปิดด้วย flag หรือ policy | ผู้พัฒนา | ก่อน UAT | Open | แยก source-observed จาก runtime-tested |
| RSK-remote-compatibility | ความเสี่ยง | crypto self-check ไม่รับรอง server login/refresh/CRUD | ผู้พัฒนา | ก่อนใช้บัญชีจริง | Open | ทดสอบ nonprod แบบ end-to-end |
| RSK-native-security-parity | ความเสี่ยง | protected SSH reprompt และ OS adapters บางส่วนยังขาด; screen lock/sleep timeout มีแล้วแต่ยังไม่ได้ตรวจกับ event จริง | ผู้พัฒนา | ก่อนใช้ข้อมูลสำคัญ | Open | ใช้ข้อมูลทดสอบและทำตาม BDD |
| RSK-remote-cancel-inflight | ความเสี่ยง | การ cancel/lock ไม่ย้อน remote write ที่ส่งออกไปแล้ว | ผู้พัฒนา | ก่อนแก้ worker | Open | sync ก่อน retry เมื่อไม่ทราบผล |
| DEP-platform-packaging | พึ่งพา | Windows provider/macOS extension ต้อง package และสิทธิ์จริง | ผู้ดูแลเครื่อง | ก่อน OS UAT | Open | ไม่จำลองว่าลงทะเบียนสำเร็จ |
| DEP-nonprod-fixtures | พึ่งพา | ต้องมีบัญชีและรายการทดสอบที่ลบหรือแก้ได้ | ผู้ดูแลบัญชี | ก่อน remote UAT | Open | ไม่ใช้บัญชี production |

## ลำดับแก้ Rust ต่อจาก BDD

| ลำดับ | ขอบเขต | เกณฑ์ก่อนรับงาน | สถานะ |
|---|---|---|---|
| ตอนนี้ | ข้อความปุ่ม/สถานะและคำแนะนำ server session | AC-native-session-explain และ AC-native-session-finish | มีใน native; ผลตรวจอยู่ใน VERIFICATION.md |
| ตอนนี้ | Login/Lock/explicit cached unlock/Sign out ของ server | encrypted cache, account isolation และ challenge gate | core/UI, picker และ remembered locked routing มีแล้ว; live account/SSO/TDE ยังขาด |
| ถัดไป | สิทธิ์, reprompt และ unsaved drafts | AC-vault-reprompt-denied, AC-vault-draft-cancel | ทั้งสอง UI มี reprompt และ permission gate; GPUI มี draft guard; egui navigation guard ยังขาด |
| ถัดไป | structured fields, folder/org scopes, lifecycle ที่ยังขาด | ทดสอบตาม FR-vault-* กับ nonprod | typed fields, Login TOTP, personal lifecycle และ GPUI folder CRUD/tree/drill-in/nested chip มีแล้ว; folder bulk/card overflow/full keyboard, archive bulk และ org scopes ยังขาด |
| ตอนนี้/ถัดไป | background sync/offline queue และหลายบัญชี | account isolation, failed sync และ idle/Lock lifecycle | periodic revision sync เชื่อมแล้วด้วย source/core/native probes; push notification ผ่าน live local Vaultwarden; offline write queue ไม่มีในต้นแบบ; source account ordering/หลาย unlocked session ยังขาด; Bitwarden cloud ไม่รับรอง |
| หลังจากนั้น | Send, import/export, generator ที่เหลือ | ใช้แต่ละ AC และ policy จริง | local JSON/CSV/password-protected JSON import/export และ personal generator/options/history มีแล้ว; Send, account-restricted/ZIP/server import, forwarders และ org generator policy มีแล้ว; ยังไม่ตรวจกับ official clients/services จริง |
| ตาม platform | SSH transports, OS passkey, browser/autotype | ต้องมีเครื่อง/provider จริงและทดสอบ ceremony | GPUI Windows OpenSSH local list/sign/verify ผ่าน; remote, Unix, OS passkey และ browser/autotype ยังขาด |

## ผลกระทบและย้อนกลับ

| จุด | เดิม → ใหม่ | ผลกระทบ | ย้อนกลับ |
|---|---|---|---|
| app/docs | ไม่มี BDD → มี baseline และเกณฑ์รับงาน | ไม่เปลี่ยนข้อมูลผู้ใช้ | ลบเฉพาะไฟล์ที่สร้างในรอบนี้ |
| authenticated_account.rs / device_seal.rs / SSO / UI | memory-only validated grant → DPAPI locked-account checkpoint + metadata discovery/profile revalidation | เพิ่ม harbor.authenticated-accounts; ไม่เปลี่ยน vault/cache/preferences/remembered-2FA format | ไบนารีเดิมไม่ discover auth-only records; เก็บ ciphertext ไว้ ไม่ย้อน format หรือลบข้อมูลผู้ใช้ |
| server_cache.rs / server.rs / UI | server memory-only → explicit encrypted cached unlock และ Sign out | เพิ่ม harbor.accounts; ไม่มี migration ของ harbor.vault | คืน caller เดิมและเก็บ cache ไว้จน manual Sign out ที่ยืนยัน หรือ server accountDeleted ตาม revision protocol |
| README / PLAN | งาน server เดิม → ลิงก์ BDD และขอบเขตรอบนี้ | ใช้อ่านก่อนเริ่มฟีเจอร์ต่อ | คืนเฉพาะส่วนที่เพิ่ม |
| Git | ไม่มี checkout ที่ใช้งานได้ตามข้อมูลเดิม | ไม่มี commit/branch ที่อ้างเป็น rollback | ไม่แตะ .git และไม่ commit |

VFO1 partialData checkpoint

| Known implementation gap | Evidence | Next requirement |
|---|---|---|
| Native legacy list ข้าม partialData; ยังไม่มี VFO1 restricted-list/access-request flow | original vault-list-ciphers selector แยก legacy กับ includingRestricted ตาม VFO1; owned source 2 branches และ native omission ยืนยันแล้ว | ต้อง port metadata/gating ของ restricted rows และ access-request ก่อนอ้าง parity ของ VFO1; ไม่ใช่ข้อผิดพลาดใน protocol projection |

| ขอบเขต 2026-12-23 | สถานะ | เหตุผล (ต้นแบบ bitwarden-clients `51b9d34dd2`) |
|---|---|---|
| PAM / access request | นอก scope | desktop app ไม่มี UI |
| Manual key rotation | นอก scope | desktop app ไม่มี |
| V1 → V2 auto-upgrade | เลื่อน | อยู่หลัง flag `force-upgrade-v2-encryption` ที่ปิดเป็นค่าเริ่มต้น |
| Autotype และ global shortcut | เลื่อน | อยู่หลัง flag `windows-desktop-autotype` ที่ปิดเป็นค่าเริ่มต้น; shortcut มีเฉพาะของ autotype |
| Item Share | ตัดออก | คำสั่งผู้ใช้ |
