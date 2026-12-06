# MEM-013 · Never run a database on an rclone mount

- Date: 2026-12-05.
- `rclone mount` (FUSE) cannot rewrite part of an object, so a small change re-uploads the whole file.
- `fsync` and file locks are not real.
- Reads that miss the cache take 10–100+ ms.
- SQLite, Postgres, MDBX and RocksDB can be corrupted or become very slow on such a mount.
  - Keep them on local disk.
  - Back them up to R2: Litestream for SQLite, WAL-G or pgBackRest for Postgres.
- Use the mount only for files that are read often and rarely changed (`--vfs-cache-mode full`, `--vfs-cache-max-size`).
- JuiceFS (metadata in a database, data in chunks on S3) is closer to POSIX than rclone. It still does not replace local disk for a live database.
- Related: ADR-016.
