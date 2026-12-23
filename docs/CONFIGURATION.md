# Setup you have to do yourself

[Español](CONFIGURACION.md) · **English**

These are the steps for the project owner (you), because they need your accounts.
Everything is free. **You do not need to do it all now**: each part says which phase of
[PLAN.md](../PLAN.md) needs it.

---

## Part 1 — Before Phase 0

### 1.1 Take the project out of OneDrive (highly recommended)
If the folder is inside OneDrive: Rust generates thousands of files in `target/` (several GB), and
OneDrive will try to upload them, lock files during the build and fill your space. With Git + GitHub
you already have a backup, so you do not need OneDrive for this.

1. Create a folder outside OneDrive, for example `C:\dev\Notable`.
2. Move `PLAN.md`, `CLAUDE.md`, `docs/` and `supabase/` there (you can delete `target/`).
3. Open a new Claude session in that folder.

### 1.2 Tools (already checked)
Rust 1.97, Git, GitHub CLI (`gh`), Java 22 and Node 24 are already installed. Just confirm that your
`gh` session works:

```bash
gh auth status
```

If it says you are not signed in: `gh auth login` and follow the steps (GitHub.com → HTTPS → browser).

---

## Part 2 — Supabase (before Phase 8, but you can do it whenever you like)

### 2.1 Create the account and the project
1. Go to <https://supabase.com> → **Start your project** → sign in **with GitHub** (free, no card).
2. **New project**:
   - **Organization:** the personal one it creates for you (*Free* plan).
   - **Name:** `notable`
   - **Database Password:** press *Generate a password* and **save it in your password manager**. Do
     not share it with anyone, not even Claude: the app does not need it.
   - **Region:** *South America (São Paulo)*, the closest to Chile.
3. **Create new project** and wait 1–2 minutes.

### 2.2 Create the table
1. In the left menu: **SQL Editor** → **New query**.
2. Open [`supabase/schema.sql`](../supabase/schema.sql), copy **all** of it and paste it.
3. **Run**. It should say *Success. No rows returned*.
4. Check in **Table Editor** that the `items` table exists and says **RLS enabled**.

### 2.3 Turn on email sign-in
1. **Authentication** → **Sign In / Providers** → **Email**: it must be **on** (it is by default).
2. **Confirm email**:
   - On (default): each new account must confirm its email. Supabase's free email has a very low limit
     (a few per hour); it is enough for personal use.
   - If it bothers you, you can turn it off. For a personal app that is acceptable.
3. **Authentication** → **URL Configuration** → **Site URL**: set
   `https://malvarezdam.github.io/Notable/` (the default is `localhost:3000`, and the confirmation
   link ends in an error).
4. **Password recovery:** the app asks for a code, so the message in **Authentication** → **Emails**
   → **Reset password** must show it. There is only one template for all users, so it helps to write it
   in both languages:
   ```html
   <h2>Recuperar tu contraseña de Notable / Reset your Notable password</h2>
   <p>Escribe este código en la app / Enter this code in the app: <strong>{{ .Token }}</strong></p>
   ```

### 2.4 Values for the app
1. Go to **Project Settings** → **API Keys** (or **Data API**, depending on the panel version).
2. Copy these two values:
   - **Project URL** (something like `https://abcdxyz.supabase.co`)
   - **Publishable key** (starts with `sb_publishable_…`) or, if your panel shows it that way, the
     **anon public key**.
3. Give them to Claude when we reach Phase 8. **They can go in the public repository**: security comes
   from the table's RLS rules, not from keeping these keys secret.

> ⚠️ **Never** copy or share the **secret key** / **service_role key** or the database password. Those
> do give full access and must not appear in the code.

### 2.5 What to know about the free plan
- If nobody uses the project for **7 days**, Supabase **pauses** it. Your data is not lost. To bring it
  back: go to supabase.com → `notable` project → **Restore project**. While it is paused, the app keeps
  working with what is saved on the device and syncs once you restore it.
- Limits (approx.): 500 MB of database and 50,000 monthly active users. One person's grades take a few
  KB.

---

## Part 3 — Android (before Phase 9)

1. Install **Android Studio**: <https://developer.android.com/studio>.
2. Open Android Studio → **More Actions** → **SDK Manager**:
   - **SDK Platforms** tab: tick the latest Android version.
   - **SDK Tools** tab: tick **Android SDK Build-Tools**, **NDK (Side by side)**, **Android SDK
     Command-line Tools** and **Android SDK Platform-Tools** → **Apply**.
3. Environment variables (Start → "Edit environment variables for your account"):
   - `ANDROID_HOME` = `C:\Users\Victus\AppData\Local\Android\Sdk`
   - `NDK_HOME` = `%ANDROID_HOME%\ndk\<the installed version>` (look at the folder name)
   - `JAVA_HOME` = `C:\Program Files\Android\Android Studio\jbr`
4. Close and reopen the terminal (and Claude) so they pick up the variables.
5. Claude installs the Rust targets for Android in Phase 9.
6. (Only if you will connect the phone by cable) On your phone: **Settings → About phone** → tap
   "Build number" 7 times → in **Developer options** turn on **USB debugging**.

### 3.1 Install the APK without a cable
The signed APK is at
`app/src-tauri/gen/android/app/build/outputs/apk/arm64/release/app-arm64-release.apk`
(most phones are arm64).
1. Send it to the phone however you like: Google Drive, WhatsApp to yourself, email or a USB drive.
2. Open it on the phone. Android will ask you to allow "install unknown apps" for the app you opened it
   from (Drive, WhatsApp…): allow it only for this.
3. To update, install the new APK on top: your grades are kept.

### 3.2 The signing key (back it up!)
Claude generated it in `C:\Users\Victus\.android-keys\`:
- `notable-release.jks`: the key.
- `notable-keystore.properties`: its password and alias.

**Back up that whole folder** (password manager, USB drive, personal cloud). Android only accepts
updates signed with the same key: if it is lost, you would have to uninstall the app (losing whatever
is not synced) to install a new version. Never upload it to the repository. Gradle reads it from that
folder, or from the file named by the `NOTABLE_KEYSTORE_PROPERTIES` environment variable (that is how
the Phase 10 workflow uses it).

---

## Part 4 — Publishing (Phase 10)
The workflows are already in `.github/workflows/`:
- `ci.yml`: formatting, clippy and tests on every push to `main`.
- `release.yml`: when a `v*` tag is pushed, builds the portable Windows `.exe` (no installer) and the
  Android `.apk` files, and publishes them in **Releases**.

### 4.1 Secrets to sign the APK
On GitHub → `Notable` repo → **Settings → Secrets and variables → Actions → New repository secret**,
create these three (without them the APK is unsigned and cannot be installed):

| Name | Value |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | the file `C:\Users\Victus\.android-keys\notable-release.jks` in base64 (see below) |
| `ANDROID_KEYSTORE_PASSWORD` | the value of `storePassword` in `notable-keystore.properties` |
| `ANDROID_KEY_ALIAS` | `notable` |

To get the base64 (it copies the result to the clipboard), in PowerShell:
```powershell
[Convert]::ToBase64String([IO.File]::ReadAllBytes("$env:USERPROFILE\.android-keys\notable-release.jks")) | Set-Clipboard
```

### 4.2 Publish a version
1. Raise the version number in `app/src-tauri/tauri.conf.json` (`"version"`) and in `Cargo.toml`
   (`[workspace.package] version`), and commit.
2. Create and push the tag: `git tag v1.1.0` and `git push origin v1.1.0`.
3. The **Actions** tab shows the progress (~20 min). When it finishes, the version appears in
   **Releases** with all its files.
