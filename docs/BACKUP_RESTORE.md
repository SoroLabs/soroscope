# Backup and Restore Procedure

## Persistent Data Locations
- Registry, fee, and job state stored in the configured SQLite/data directory (`SOROSCOPE_DATA_DIR`, default `./data`).

## Backup & Restore
Use `scripts/backup-restore.sh`:
```sh
./scripts/backup-restore.sh backup /var/backups/soroscope
./scripts/backup-restore.sh restore /var/backups/soroscope/soroscope-backup.tar.gz /tmp/soroscope-restore
```

## RPO / RTO Expectations
- **RPO**: <= 1 hour (hourly automated snapshots).
- **RTO**: <= 15 minutes for clean-environment restore and health-check verification.