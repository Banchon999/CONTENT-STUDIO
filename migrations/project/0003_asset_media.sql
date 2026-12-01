-- Probed media metadata (MediaInfo as JSON), one row per asset.
CREATE TABLE asset_media (
  asset_id  TEXT PRIMARY KEY REFERENCES assets(id) ON DELETE CASCADE,
  info_json TEXT NOT NULL
);
