# An account whose data has no key is not a dead end

"Couldn't open this account. The key that protects your local data is missing." had one button, Retry, which
can only help a user who puts the key back. It also showed when there was no data to protect.

## What was wrong

- `AccountPaths::database_exists` was true for any `tdlib` folder that was not empty. TDLib keeps stickers,
  thumbnails and profile photos in that folder too, unencrypted. Reported on Windows after reinstalling
  v0.1.0-beta.1: the folder held one cached sticker, no `db.sqlite`, no `td.binlog` and no key, and every
  start asked for the key. What had removed the rest is not known. No uninstaller deletes account data.
- With a real database and no key (a reinstalled system, a copied profile, a lost keychain item; on Windows a
  key file that DPAPI no longer opens), nothing in the app led to a new sign-in.

## What it does now

- A database exists only when one of TDLib's database files does: a name with `.sqlite` or `.binlog`, which
  covers the test servers' names, SQLite's side files and an unfinished binlog rewrite. Any of them alone
  counts, so a new key is still never made over a database.
- For `KeyMissing`, `KeyUnreadable` and `WrongKey` the card also offers "Sign in again". It asks first, says
  what is lost, then deletes that account's folder and key and connects afresh. Other accounts and the
  passcode stay. The other failures (a locked keychain, a disk or library problem) do not offer it: their
  data may still open.
- The deletion is the one accounts already use (`deleting.rs`): recorded in `accounts.json` first, run once no
  client has the folder open, finished by the next start after a quit. If it fails, Retry tries it again.

The data is deleted, not set aside: without the key nothing can read it, and a user who may still find the
key can cancel and leave it in place.

## Limits

The old session is not ended on the server, since that needs the key. It stays in Active Sessions on the user's
other devices, as after the lock screen's log out.
