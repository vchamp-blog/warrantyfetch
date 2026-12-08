# Changelog

All notable changes to WarrantyFetch are documented here. This project follows [Semantic Versioning](https://semver.org/).

## [1.0.1] - 2026-12-08

### Fixed

- Light mode: the File, Settings and Help menu labels were unreadable while hovered or open. They now use a dark highlight that matches the header. Dark mode is unchanged.

## [1.0.0] - 2026-12-06

### Added

- Warranty lookups through Dell's Asset Entitlements API (v5), using OAuth 2.0 client-credentials authentication.
- Multi-tag input with flexible delimiters (comma, semicolon, tab, space, pipe, new line), automatic de-duplication and validation.
- TXT/CSV/TSV import through a button, the File menu, or drag and drop, with UTF-8 and UTF-16 support.
- Results table with Service Tag, Model, Status (color-coded), Start Date, End Date (`YYYY/MM/DD`), Days Left and Service Level. Sorting, text filtering (including service-level codes and descriptions), per-row removal, Refresh All and Clear All.
- Service-level breakdown: expand any device (or use Expand All / Collapse All) to see every entitlement with its code, description, category, rank and own start and end dates.
- Service-level hierarchy that picks the primary level shown on the main row: the highest-ranked active level wins, back-to-back terms of the same level are joined into one continuous term, and ties go to the latest end date. See [docs/SERVICE_LEVELS.md](docs/SERVICE_LEVELS.md).
- Dell dates are converted from UTC to US Central time, so start and end dates match what Dell shows on its support site.
- Summary widgets for Active, Expiring Soon (0 to 90 days) and Expired, with click-to-filter.
- Raw API response viewer for each device, with copy and save as JSON.
- Export menu: results CSV, service-levels CSV (one row per entitlement) and a formatted text report with a service-levels section. CSV exports are protected against formula injection.
- Clarity-inspired dark theme (default) and light theme, with the choice remembered.
- Settings for the Dell API Client ID and Shared Secret, stored in the OS secure credential store, with Paste buttons, Test Connection and Remove Stored.
- Optional debug logging with automatic redaction of secrets and tokens.
- About dialog with version, author and attribution.
- Native builds for macOS (Apple Silicon), Windows x64 and Linux x86_64 (glibc 2.28+).

[1.0.1]: https://github.com/vchamp-blog/warrantyfetch/releases/tag/v1.0.1
[1.0.0]: https://github.com/vchamp-blog/warrantyfetch/releases/tag/v1.0.0
