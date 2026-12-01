-- Capability grants: which principal may act on which scopes. `*` = one segment, trailing `**` = the rest.
CREATE TABLE grants (
  principal     TEXT NOT NULL,
  scope_pattern TEXT NOT NULL,
  created_at    TEXT NOT NULL,
  PRIMARY KEY (principal, scope_pattern)
);
