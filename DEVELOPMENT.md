# Development

คู่มือสำหรับพัฒนา/build/release SIRU Multi-Launcher

## Tech stack

- **Tauri 2** + Rust
- **Vanilla HTML/JS** (`src/index.html`)
- **Tailwind CSS 3** (build local)
- **Firebase** Anonymous Auth + Realtime Database (presence)
- **GitHub Actions** (build + sign + release)

## Requirements

- Windows 10/11 64-bit
- [Bun](https://bun.sh/) 1.x
- Rust stable + Cargo
- Tauri CLI (ติดตั้งผ่าน `@tauri-apps/cli` ใน `node_modules`)
- WebView2 Runtime

## Commands

```bash
bun install
bun run dev        # build CSS แล้วเปิด tauri dev
bun run css:build  # build Tailwind ไปที่ src/app.css
bun run css:watch  # watch class changes
bun run build      # tauri build (จะพยายามเซ็น updater)
```

> ถ้าแก้ class ใน `src/index.html` ต้องรัน `bun run css:build` หรือเปิด `bun run css:watch` เสมอ

## โครงสร้าง

| Path | รายละเอียด |
|---|---|
| `src/index.html` | UI + logic ทั้งหมด (inline JS) |
| `src/app.css` | Tailwind output (generated) |
| `src/fonts.css` + `src/fonts/` | ฟอนต์ Kanit self-host |
| `styles/input.css` | Tailwind entry + custom CSS |
| `tailwind.config.js` | Tailwind content config |
| `src/firebase-config.js` | Firebase presence |
| `src-tauri/src/main.rs` | Rust commands ทั้งหมด |
| `src-tauri/tauri.conf.json` | CSP, updater, window config |
| `scripts/build-signed.ps1` | build + sign ด้วย key ที่กำหนด |
| `scripts/sign-bundles.ps1` | เซ็น installer ที่ build แล้ว + สร้าง `latest.json` |

## Signing / Updater

- เวอร์ชัน 3.0.0 ใช้ signing key ใหม่ (pubkey `01C79EF12403B2C4`)
- Private key + password **อยู่นอก repository**:
  ```
  %USERPROFILE%\.tauri\siru-multi-launcher-keys\
  ```
- `tauri.conf.json` เก็บเฉพาะ public key:
  ```json
  "plugins": {
    "updater": {
      "pubkey": "<public key>",
      "endpoints": [
        "https://github.com/Shirou-Dev/SIRU-Multi-Launcher/releases/latest/download/latest.json"
      ]
    }
  }
  ```
- ผู้ใช้เวอร์ชัน ≤ 2.0.7 ต้องติดตั้งใหม่ manual (key เปลี่ยน)

### Local signed build

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\build-signed.ps1
```

หรือเซ็น installer ที่มีอยู่แล้ว:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\sign-bundles.ps1
```

ผลลัพธ์อยู่ที่ `src-tauri/target/release/bundle/`:
- `msi/*.msi` + `.sig`
- `nsis/*-setup.exe` + `.sig`
- `latest.json`

### Build แบบไม่เซ็นชั่วคราว

ตั้ง `"createUpdaterArtifacts": false` ใน `tauri.conf.json` แล้ว `bun run build`
(อย่าลืมเปิดกลับเป็น `true` ก่อน release)

## GitHub Actions

Workflow: `.github/workflows/release.yml`

Secrets ที่ต้องตั้งใน GitHub:

| Secret | ค่า |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | เนื้อหา private key (ไม่ใช่ path) |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | รหัสผ่านของ private key |

Trigger:
- push tag `v*`
- หรือ `workflow_dispatch`

Workflow จะ:
1. ติดตั้ง Bun + Rust
2. `bun install --frozen-lockfile`
3. build CSS
4. `tauri-action` build MSI/NSIS + เซ็น + สร้าง GitHub Release
5. upload `latest.json` ( prefer NSIS )

> workflow เดิม `update-latest.yml` ใช้ `WEB_REPO_TOKEN` สำหรับ sync ข้อมูล release ไปเว็บ — ไม่เกี่ยวกับ release workflow นี้

## Release checklist

1. เปลี่ยน version ให้ตรงกันทั้ง 3 ไฟล์:
   - `package.json`
   - `src-tauri/Cargo.toml`
   - `src-tauri/tauri.conf.json`
2. ถ้าแก้ class → `bun run css:build`
3. ทดสอบ:
   ```bash
   cargo test --release --manifest-path src-tauri/Cargo.toml
   cargo clippy --release --no-deps --manifest-path src-tauri/Cargo.toml -- -D warnings
   bun install --frozen-lockfile
   ```
4. Commit + push
5. สร้าง tag:
   ```bash
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```
6. ตรวจ GitHub Release:
   - MSI/NSIS + `.sig`
   - `latest.json` version ตรง
   - signature key ID = `01C79EF12403B2C4`

## Security notes

- CSP เปิดใน `tauri.conf.json`; inline script ถูก hash โดย Tauri
- ข้อมูลจากเซิร์ฟเวอร์/backup/changelog ถูก escape ก่อนแสดง
- IP/host ถูก validate ก่อนใช้ (กัน command injection)
- ไม่มี inline event handler (ใช้ event delegation)
- Private keys/passwords ต้องไม่อยู่ใน repo

## Known limitations

- Steam/Discord cache มี TTL; ชื่อ/รูปอาจอัปเดตช้าไม่เกิน TTL
- Firebase presence อ่านทั้ง node `/presence` — ถ้าผู้ใช้เยอะควรเปลี่ยนเป็น counter/Cloud Function
- ไอคอน animated ขนาดใหญ่ (>300KB) อาจไม่ถูกเก็บลง localStorage ถ้า quota เต็ม (ยังแสดงในรอบนั้น)
- Windows SmartScreen อาจเตือนเพราะยังไม่มี commercial code-signing certificate
