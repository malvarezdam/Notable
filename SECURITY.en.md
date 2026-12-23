# Security

[Español](SECURITY.md) · **English**

## Reporting a vulnerability

**Do not open a public issue.** Use GitHub's private report:
[Security → Report a vulnerability](https://github.com/malvarezdam/Notable/security/advisories/new).
Say what you found, how to reproduce it and what someone could do with it. You will get a reply as
soon as possible, and a fix will be published before the problem is made public.

## Supported versions

Only the latest version published in [Releases](https://github.com/malvarezdam/Notable/releases)
gets security fixes.

## How data is protected

- Grades are stored in a SQLite database on the device itself.
- Sync (optional) uses [Supabase](https://supabase.com) over HTTPS. Every row has an owner, and the
  RLS rules in [`supabase/schema.sql`](supabase/schema.sql) prevent a user from reading or changing
  another user's data; without signing in, the table cannot be accessed.
- The project URL and the *publishable* key in the code are **public on purpose** (they ship inside
  the app anyone can download); they are not a vulnerability. The Supabase secret key and the
  database password are never in the repository.
- Account passwords are handled by Supabase Auth; the app does not store them, only the session
  (tokens) in the device's local database.
- APKs are signed with a key kept outside the repository (GitHub Actions secrets).
