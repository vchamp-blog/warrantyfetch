# Service Levels

[← Back to README](../README.md)

Dell returns one or more **entitlements** for each asset. Each entitlement is a term of coverage with a service level code, a description, a type (`INITIAL` or `EXTENDED`), and start and end dates. This page explains how WarrantyFetch interprets them.

## Contents

- [Summary row vs. expanded rows](#summary-row-vs-expanded-rows)
- [Service level hierarchy](#service-level-hierarchy)
- [Choosing the primary service level](#choosing-the-primary-service-level)
- [Continuous terms (initial + extension)](#continuous-terms-initial--extension)
- [How dates are calculated](#how-dates-are-calculated)
- [Worked example](#worked-example)
- [Service level code reference](#service-level-code-reference)

---

## Summary row vs. expanded rows

| View | What it shows |
|---|---|
| **Summary row** (collapsed) | Only the **primary** service level: the highest-ranked level that is still active (or, if nothing is active, the highest-ranked level overall), as one continuous term. The Status, Start Date, End Date, Days Left and the summary widgets all use this term. |
| **Expanded rows** (click ⏵ or **⊞ Expand All**) | **Every** entitlement term Dell returned, shown separately, in hierarchy order, with its own code, type, status, dates and days left. Exact duplicates (identical code, type and dates) are shown once. |

Hover over the Service Level cell in a summary row to see the primary level's code, category and rank, and the individual terms it was built from.

---

## Service level hierarchy

When choosing the primary service level, WarrantyFetch ranks codes from highest to lowest:

| Order | Codes | Category |
|---:|---|---|
| 1 | `PQ`, `P+`, `PY` | Support Tier / Client Support Tier, rank 1 (ProSupport Plus) |
| 2 | `PROSUPIT` | Support Tier, rank 2 (ProSupport) |
| 3 | `SV` | Legacy Support Tier |
| 4 | `S9` | Response SLA, rank 1 (4 Hour 7x24) |
| 5 | `ND`, `NBD` | Response SLA, rank 2 (Next Business Day) |
| 6 | `CB` | Response SLA, rank 3 (Collect and Return) |
| 7 | `POW` | Limited Hardware Support |
| 8 | `PHONESUPP` | Limited Technical Support |
| 9 | `ON` | Diagnostic Service |
| 10 | `KK`, `CC` | Supplemental Service |
| 11 | `ZL` | Storage Entitlement |
| 12 | `PJ` | Deployment Service |
| 13 | Any code not in the reference table | — |
| 14 | `PR`, `KD`, `D`, `DL` | Unverified |
| 15 | `N/A` | Placeholder |

In short: **support tiers outrank response SLAs**, which outrank limited, diagnostic, supplemental and other services.

---

## Choosing the primary service level

1. Terms are first combined into [continuous terms](#continuous-terms-initial--extension) per code.
2. Among the continuous terms that are **still active today**, the highest-ranked one is the primary level.
3. If **no** term is active, the highest-ranked term overall is used, so expired devices still show their best former coverage.
4. If two codes rank the same (for example `P+` and `PQ`), the one that **ends latest** wins.

Because of rule 2, a device whose ProSupport Plus has lapsed but which still has an active 4 Hour Onsite (`S9`) term shows `S9` as its primary level. That reflects the support you can actually call on today.

---

## Continuous terms (initial + extension)

Dell often sells coverage as an initial term plus an extension, for example a 3-year `INITIAL` term followed by a 2-year `EXTENDED` term of the same service level. The API returns these as two separate entitlements.

WarrantyFetch treats terms of the **same code** as one continuous term when they overlap or follow each other with no gap (the next term starts on or before the day after the previous one ends):

- **Summary row:** shown as one term, from the earliest start date to the latest end date. The type shows as `INITIAL + EXTENDED`.
- **Expanded rows:** each term is still shown on its own row.

---

## How dates are calculated

Dell stores coverage boundaries as **midnight US Central time**, expressed in UTC:

| Raw API value | Meaning | Shown as |
|---|---|---|
| `"startDate": "2026-12-02T06:00:00Z"` | 2026-12-02 00:00 CST | **2026/12/02** |
| `"endDate": "2029-12-03T05:59:59.000001Z"` | 2029-12-02 23:59:59 CST | **2029/12/02** |

WarrantyFetch converts every timestamp to the **America/Chicago** time zone (including daylight saving time) before taking the date. This matches the dates Dell shows on its support site. Reading the raw UTC date instead would make every end date appear one day late.

**Days Left** counts from today, in your computer's local time zone, to the end date.

---

## Worked example

API response for a PowerEdge R760 (trimmed; the service tag and dates are fictional):

```json
"entitlements": [
  { "serviceLevelCode": "S9", "entitlementType": "INITIAL",  "startDate": "2025-12-02T06:00:00Z", "endDate": "2028-12-03T05:59:59.000001Z" },
  { "serviceLevelCode": "ON", "entitlementType": "INITIAL",  "startDate": "2025-12-02T06:00:00Z", "endDate": "2030-12-03T05:59:59.000001Z" },
  { "serviceLevelCode": "P+", "entitlementType": "INITIAL",  "startDate": "2025-12-02T06:00:00Z", "endDate": "2030-12-03T05:59:59.000001Z" },
  { "serviceLevelCode": "S9", "entitlementType": "EXTENDED", "startDate": "2028-12-03T06:00:00Z", "endDate": "2030-12-03T05:59:59.000001Z" }
]
```

**Summary row:**

| Service Tag | Model | Status | Start Date | End Date | Service Level |
|---|---|---|---|---|---|
| 1A2B3C4 `4` | POWEREDGE R760 | 🟢 Active | 2025/12/02 | 2030/12/02 | ProSupport Plus Onsite with Technical Support |

**Expanded rows:**

| Code | Type | Start Date | End Date | Service Level |
|---|---|---|---|---|
| `P+` | INITIAL | 2025/12/02 | 2030/12/02 | ProSupport Plus Onsite with Technical Support |
| `S9` | INITIAL | 2025/12/02 | 2028/12/02 | 4 Hour 7x24 Onsite Support |
| `S9` | EXTENDED | 2028/12/03 | 2030/12/02 | 4 Hour 7x24 Onsite Support |
| `ON` | INITIAL | 2025/12/02 | 2030/12/02 | Onsite Diagnosis Service |

If this device had only the two `S9` terms, its summary row would show `S9` from 2025/12/02 to 2030/12/02, the combined term.

---

## Service level code reference

Dell's own `serviceLevelDescription` is always shown when the API provides one. This table is used when it's missing, and for the category and rank shown in tooltips.

| Code | Description | Category | Rank |
|---|---|---|---:|
| `PQ` | 4 Hour ProSupport Plus Mission Critical | Support Tier | 1 |
| `P+` | ProSupport Plus Onsite with Technical Support | Support Tier | 1 |
| `PROSUPIT` | ProSupport Technical Support 7x24 | Support Tier | 2 |
| `SV` | Silver Premium Support | Legacy Support Tier | N/A |
| `PY` | ProSupport Plus for PCs and Tablets | Client Support Tier | 1 |
| `S9` | 4 Hour 7x24 Onsite Support | Response SLA | 1 |
| `ND` | Next Business Day Onsite Service | Response SLA | 2 |
| `NBD` | Next Business Day Onsite Support | Response SLA | 2 |
| `CB` | Collect and Return | Response SLA | 3 |
| `POW` | Parts Only Warranty | Limited Hardware Support | N/A |
| `PHONESUPP` | Limited Technical Phone Support | Limited Technical Support | N/A |
| `ON` | Onsite Diagnosis Service | Diagnostic Service | N/A |
| `KK` | Keep Your Hard Drive Service | Supplemental Service | N/A |
| `CC` | Accidental Damage Protection | Supplemental Service | N/A |
| `ZL` | Storage Center Core Base | Storage Entitlement | N/A |
| `PJ` | ProDeploy Basic Client | Deployment Service | N/A |
| `PR` | Unknown | Unverified | N/A |
| `KD` | Unknown | Unverified | N/A |
| `D` | Unknown | Unverified | N/A |
| `DL` | Unknown | Unverified | N/A |
| `N/A` | No Valid Warranties Found | Placeholder | N/A |

Codes are based on observed API responses and community research. Dell doesn't publish an official list. If you find a code that isn't listed, please [open an issue](https://github.com/vchamp-blog/warrantyfetch/issues) with the code and its description.
