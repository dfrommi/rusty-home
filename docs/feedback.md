# Resident feedback

`POST /api/feedback` accepts JSON on the same HTTP server as [energy readings](energy-meter.md). It requires no authentication. Restrict network access to trusted clients. Anyone who can reach the endpoint can append observations. There is no HTTP read endpoint.

```json
{
  "sender": "Alex",
  "text": "The heating started 10 minutes ago, but I was already comfortable."
}
```

`sender` and `text` are required and cannot be blank. Set a distinct, consistent sender label in each person’s shortcut. The server trims surrounding whitespace from the label but does not verify identity. It preserves the original feedback text.

Each successful POST appends a row to SQLite `feedback` and returns `204 No Content`. Retrying can create duplicates. `recorded_at_us` is the server receipt time in Unix microseconds. These notes do not trigger automation.

`scripts/export_sqlite_to_parquet.sh` writes `feedback.parquet` with `id`, `recorded_at` (`TIMESTAMPTZ`), `sender` and `text`. Snapshots without a feedback table produce an empty file with the same schema.

During analysis, interpret relative times such as “10 minutes ago” against `recorded_at`. Treat the inferred time as approximate when comparing feedback with sensor history.

Source: `app/src/frontends/feedback.rs`.
