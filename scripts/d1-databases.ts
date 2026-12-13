// Which D1 database each domain's migrations go to. Every domain keeps its tables in
// fnchain-core, except the ones listed here, which have a database of their own. None does today:
// the only one, fnchain-status, went with the status probe (DEC-074).
// scripts/dev.ts and scripts/deploy.ts both apply migrations through this map.

export const CORE_DB = 'fnchain-core';

const OWN: Record<string, string> = {};

/** The database for the migrations in packages/<pkg>/migrations. */
export const databaseOf = (pkg: string): string => OWN[pkg] ?? CORE_DB;
