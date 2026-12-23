# Privacy

[Español](PRIVACY.md) · **English**

Notable is made so that your grades are yours.

## Without an account (default)

- Everything is saved **only on your device**: in a local database in the app and in the browser's
  storage in the web version.
- The app **sends nothing** to the internet: no grades, no usage statistics, no advertising. There
  are no trackers.

## With an account (optional)

If you create an account to sync between devices:

- The following is stored in [Supabase](https://supabase.com) (server in São Paulo, Brazil): your
  **email**, your password (encrypted by Supabase; the app never stores it) and **what you write in
  the app** (names of courses and assessments, grades, weights and settings).
- Only you can see that data: the database rules prevent other users from reading it. Whoever
  administers the Supabase project does have technical access to the database; it is used for nothing
  other than syncing.
- Supabase may send you emails about the account (for example, to confirm your email).
- Information travels encrypted (HTTPS).

## Deleting your data

- **On the device:** uninstall the app (or clear its data from the system settings). In the web
  version, clear the site data in your browser.
- **In the account:** signing out deletes nothing from the server. To delete your account and
  everything synced, ask by opening an issue or through the private report in
  [SECURITY.en.md](SECURITY.en.md) (do not write personal data in public).

## Changes

If this changes, it will be announced in [CHANGELOG.md](CHANGELOG.md) and in the release notes.
