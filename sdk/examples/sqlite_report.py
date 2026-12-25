"""Read an owner-selected view in a trusted reporting database."""

import argparse
import json
import re
import sqlite3
from pathlib import Path


def report(path, view):
    if not path.is_absolute() or path.resolve(strict=True).is_relative_to(Path.cwd()):
        raise ValueError("Choose a reporting database outside the checkout")
    if not re.fullmatch(r"[a-zA-Z][a-zA-Z0-9_]{0,47}", view):
        raise ValueError("Invalid view")
    database = sqlite3.connect(
        path.resolve().as_uri() + "?mode=ro", uri=True, timeout=2
    )
    try:
        database.execute("PRAGMA trusted_schema=OFF")
        database.execute("PRAGMA query_only=ON")
        database.setlimit(sqlite3.SQLITE_LIMIT_LENGTH, 65536)
        if not database.execute(
            "SELECT 1 FROM sqlite_schema WHERE name=? AND type='view'", (view,)
        ).fetchone():
            raise ValueError("Only an existing view may be read")
        database.row_factory = sqlite3.Row
        rows = database.execute(f'SELECT * FROM "{view}" LIMIT 101').fetchall()
        return {"rows": [dict(row) for row in rows[:100]], "truncated": len(rows) > 100}
    finally:
        database.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("database", type=Path)
    parser.add_argument("view")
    args = parser.parse_args()
    text = json.dumps(report(args.database, args.view))
    if len(text.encode()) >= 96 * 1024:
        raise ValueError("Report too large")
    print(text)
