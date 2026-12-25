-- Only in-flight deliveries are kept. Clearing a channel invalidates its buttons.
CREATE TABLE IF NOT EXISTS channels (
    name TEXT PRIMARY KEY CHECK(name IN ('telegram','whatsapp','webhook','ntfy')),
    binding TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS deliveries (
    request TEXT NOT NULL REFERENCES approvals(id),
    channel TEXT NOT NULL REFERENCES channels(name) ON DELETE CASCADE,
    nonce TEXT NOT NULL UNIQUE,
    message TEXT,
    state TEXT NOT NULL CHECK(state IN ('queued','sent','failed')),
    PRIMARY KEY(request,channel)
);
CREATE TRIGGER IF NOT EXISTS close_deliveries
AFTER UPDATE OF state ON approvals WHEN NEW.state != 'pending'
BEGIN
    DELETE FROM deliveries WHERE request=NEW.id;
END;

CREATE TABLE IF NOT EXISTS received_commands (
    fingerprint TEXT PRIMARY KEY,
    received INTEGER NOT NULL
);
