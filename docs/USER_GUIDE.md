# User Guide

[← Back to README](../README.md)

## Contents

1. [Getting Dell API credentials](#1-getting-dell-api-credentials)
2. [The main window](#2-the-main-window)
3. [Configuring credentials](#3-configuring-credentials)
4. [Looking up service tags](#4-looking-up-service-tags)
5. [Importing tags from a file](#5-importing-tags-from-a-file)
6. [Reading the results](#6-reading-the-results) (summary and service-level rows)
7. [Summary widgets](#7-summary-widgets)
8. [Sorting, filtering and managing results](#8-sorting-filtering-and-managing-results)
9. [Viewing the raw API response](#9-viewing-the-raw-api-response)
10. [Exporting results](#10-exporting-results)
11. [Dark and light mode](#11-dark-and-light-mode)
12. [Diagnostics and debug logging](#12-diagnostics-and-debug-logging)
13. [About WarrantyFetch](#13-about-warrantyfetch)
14. [Keyboard shortcuts](#14-keyboard-shortcuts)
15. [File locations](#15-file-locations)

---

## 1. Getting Dell API credentials

WarrantyFetch uses Dell's official warranty API, which needs a **Client ID** (also called the *API key*) and a **Shared Secret** (*client secret*). Dell issues these at no cost to customers and partners through **Dell TechDirect**.

1. Sign in to [Dell TechDirect](https://tdm.dell.com) with your organization's account. Register your company first if it isn't already registered.
2. Go to **Services → APIs** and request access to the **Warranty API** (Asset Entitlements).
3. Once Dell approves the request (usually within a few business days), open **APIs → My APIs → Manage Keys**.
4. Generate a key for the **Production** environment. Copy the **Client ID** and the **Shared Secret**.

> [!TIP]
> Treat the Shared Secret like a password. Paste it straight into WarrantyFetch rather than saving it in a text file or an email.

> [!NOTE]
> Dell's portal layout changes from time to time. If the menu names above don't match, look for the API section of TechDirect or contact your Dell account team.

---

## 2. The main window

![Main window](images/main-dark.png)

| Area | Purpose |
|---|---|
| **Header bar** | App name, **File / Settings / Help** menus, API status indicator, and the dark/light toggle |
| **Summary widgets** | Counts of **Active**, **Expiring Soon** and **Expired** devices |
| **Service Tags** | Input box, **🔍 Look Up** and **📂 Import File…** buttons, and a live count of valid tags |
| **Results** | Every device looked up this session, with filter, export and management buttons |
| **Status bar** | Progress messages, the result of the last action, and the number of results this session |

The **API status indicator** in the header shows **• API configured** in green once credentials are saved, or **• API not configured** in amber. Click it to open Settings.

---

## 3. Configuring credentials

![Settings dialog](images/settings.png)

1. Open **Settings → ⚙ API credentials…**, or click the API status indicator.
2. Enter your **Client ID** and **Shared Secret**. Either:
   - copy each value in TechDirect and click the **📋 Paste** button next to the field, or
   - click in the field and press <kbd>⌘</kbd>+<kbd>V</kbd> (macOS) or <kbd>Ctrl</kbd>+<kbd>V</kbd> (Windows/Linux).

   Leading and trailing spaces and line breaks are removed automatically.
3. Click **Test Connection**. A green *"Connection successful"* message confirms that Dell accepted the credentials.
4. Click **Save**.

| Control | What it does |
|---|---|
| **👁 / 🙈** | Show or hide the Shared Secret while you type |
| **Test Connection** | Requests an authentication token from Dell without saving anything |
| **Remove Stored** | Permanently deletes the saved credentials from your system's credential store |
| **Cancel** | Closes the dialog without saving credential changes |

**Changing credentials later.** Once a secret is saved, the Shared Secret field shows *"•••••••• stored (leave blank to keep)"*. The stored secret is never shown again. To keep it, leave the field blank. To replace it, paste a new value.

**Where credentials are stored:**

| Platform | Store |
|---|---|
| macOS | Keychain (item `com.warrantyfetch.app`) |
| Windows | Credential Manager → Generic Credentials |
| Linux | Secret Service (GNOME Keyring / KWallet) |

> [!NOTE]
> **macOS:** the first time WarrantyFetch saves or reads credentials, macOS asks whether WarrantyFetch may access the item `com.warrantyfetch.app`. Enter your password and choose **Always Allow**.

---

## 4. Looking up service tags

1. Click in the **Service Tags** box.
2. Type or paste one or more service tags. You can separate them with any of the following, mixed freely:

   | Separator | Example |
   |---|---|
   | Comma | `7XK2Q93, 4BJ8LM2` |
   | Semicolon | `7XK2Q93;4BJ8LM2` |
   | Space | `7XK2Q93 4BJ8LM2` |
   | Tab | pasted from a spreadsheet column or row |
   | New line | one tag per line |
   | Pipe | `7XK2Q93 \| 4BJ8LM2` |

3. Check the hint under the buttons, for example **"12 valid tag(s) ready"**.
4. Click **🔍 Look Up**, or press <kbd>Ctrl</kbd>/<kbd>⌘</kbd>+<kbd>Enter</kbd>.

While the lookup runs, the status bar shows a spinner. Results appear in the table as soon as Dell responds.

**How input is cleaned up:**

- Tags are converted to upper case (`7xk2q93` becomes `7XK2Q93`).
- Duplicates are removed, keeping the first occurrence.
- Only values of **5 to 7 letters and digits** are treated as tags. Anything else, such as hostnames, IP addresses or notes, is skipped.
- Common header words such as `Service Tag`, `Serial`, `Asset` and `Hostname` are ignored.
- There is no limit on how many tags you can enter. WarrantyFetch sends them to Dell in batches of 100.

**Looking up a tag again** replaces its existing row with fresh data rather than adding a duplicate.

---

## 5. Importing tags from a file

You can load tags from a file in three ways:

- Click **📂 Import File…** next to the Service Tags box.
- Choose **File → 📂 Import tags from file…**.
- **Drag and drop** a file anywhere onto the WarrantyFetch window.

**Supported files:** `.txt`, `.csv`, `.tsv` and `.list`. Any plain-text file works through the *All files* filter.

| Supported | Details |
|---|---|
| Delimiters | Commas, semicolons, tabs, spaces, pipes and new lines, in any combination |
| Encodings | UTF-8 (with or without BOM), UTF-16 LE/BE, which is what Excel's *Unicode Text* export and Windows PowerShell 5.1 `Out-File` produce |
| Layouts | A single column, a single row, or a multi-column export. Non-tag columns are ignored |
| Size | Up to 10 MB |

Imported tags are added to the Service Tags box so you can review them first. Click **🔍 Look Up** to run the query. The status bar reports how many tags were loaded and how many values were ignored.

**Example CSV** exported from an inventory system:

```csv
Hostname,Service Tag,Location
esx-prod-01.corp.local,7XK2Q93,DC1
esx-prod-02.corp.local,4BJ8LM2,DC1
```

WarrantyFetch picks out `7XK2Q93` and `4BJ8LM2` and ignores everything else.

> [!TIP]
> **PowerShell 7:** to produce an import file from vCenter with VMware PowerCLI:
> ```powershell
> Get-VMHost | Get-View | ForEach-Object { $_.Hardware.SystemInfo.SerialNumber } |
>     Set-Content -Path ./tags.txt
> ```

---

## 6. Reading the results

![Results with service levels expanded](images/main-dark.png)

Each device has a **summary row**, which can be expanded to show **one row per service level**.

### Summary row

| Column | Meaning |
|---|---|
| **⏵ / ⏷** | Expand or collapse the device's service levels |
| **Service Tag** | The tag that was queried. The badge shows how many service-level terms the device has |
| **Model** | Dell product line (for example *POWEREDGE R760*) |
| **Status** | 🟢 **Active**: the primary coverage hasn't ended yet. 🔴 **Expired**: it has ended. ⚪ **Unknown**: Dell returned no usable dates |
| **Start Date / End Date** | The term of the device's **primary service level**, in `YYYY/MM/DD`. Back-to-back terms (initial plus extension) are combined into one continuous term |
| **Days Left** | Days from today until the End Date. **Amber** means 90 days or fewer, **red** means expired (negative) |
| **Service Level** | The device's **primary service level**: the highest-ranked level it has (see below) |
| **{ }** | Shows the raw API response (see [section 9](#9-viewing-the-raw-api-response)) |
| **✖** | Removes this device from the results |

**Primary service level.** Devices usually have several entitlements, for example ProSupport Plus, 4 Hour 7x24 Onsite, Onsite Diagnosis and Keep Your Hard Drive. The summary row shows only the highest-ranked one that is **still active**, using the hierarchy in [Service Levels](SERVICE_LEVELS.md): ProSupport Plus outranks ProSupport, support tiers outrank response SLAs, and so on. If nothing is active, the highest-ranked expired level is shown.

Hover over the **Service Level** cell to see the primary level's code, category and rank, the individual terms it was combined from, plus the **ship date**, **country** and **time of the query**.

### Expanded service-level rows

Click **⏵** next to a tag to expand it, or **⊞ Expand All** above the table to expand every device (the button then becomes **⊟ Collapse All**).

| Column | Meaning |
|---|---|
| **Code** | Dell's service level code, for example `P+`, `S9`, `ON`. Hover it to see its description, category and rank |
| **Type** | `INITIAL` (original purchase) or `EXTENDED` (extension or renewal) |
| **Status** | Active or Expired for **this** term |
| **Start Date / End Date** | This term's dates |
| **Days Left** | Days remaining on this term |
| **Service Level** | Dell's description of the service |

Every term is shown separately, so an initial 3-year term and a 2-year extension appear as two rows. Rows are listed in hierarchy order (highest level first), then by start date. Exact duplicates are shown once.

**Dates** are converted from Dell's timestamps to the US Central calendar date, which is how Dell defines coverage boundaries. See [How dates are calculated](SERVICE_LEVELS.md#how-dates-are-calculated).

**Rows with no data.** The Service Level column shows a short explanation in italics:

| Message | Meaning |
|---|---|
| *Invalid service tag* | Dell doesn't recognize the tag. Check it for typos |
| *No record returned by Dell* | The tag was sent but Dell returned nothing for it |
| *No entitlements found* | Dell knows the device but has no warranty entitlements on record |

---

## 7. Summary widgets

Widgets count each device once, using its summary-row (primary service level) End Date.

| Widget | Counts devices whose End Date is… |
|---|---|
| 🟢 **ACTIVE** | more than 90 days away |
| 🟠 **EXPIRING SOON** | between today and 90 days from today |
| 🔴 **EXPIRED** | in the past |

The three counts don't overlap, so together they add up to the number of devices with warranty data. A device that's expiring soon still shows **Active** in the Status column, because it's still covered, but it's counted under **Expiring Soon** in the widgets.

**Click a widget** to filter the table to just those devices. Click it again, or click the **Filter: … ✖** chip in the Results header, to clear the filter.

The counts update automatically as you add, remove or refresh results, and they stay accurate if the app is left open past midnight.

---

## 8. Sorting, filtering and managing results

| Action | How |
|---|---|
| **Sort** | Click any column header. Click again to reverse the order. ⏶ / ⏷ shows the current sort |
| **Filter by text** | Type in the **🔎 Filter** box. Matches the service tag, model, service level description, or any service level code the device has (for example, `KK` finds every device with Keep Your Hard Drive) |
| **Expand / collapse** | Click **⏵ / ⏷** on a row, or **⊞ Expand All / ⊟ Collapse All** |
| **Filter by status** | Click a summary widget |
| **Resize columns** | Drag the divider between column headers |
| **Remove one result** | Click **✖** at the end of the row |
| **Refresh all** | Click **🔄 Refresh All** to look up every tag in the table again |
| **Clear all** | Click **🗑 Clear All**, then confirm |

**Session behavior:** results stay for as long as WarrantyFetch is open. They aren't saved to disk. When you close the app they're discarded, so **export** anything you want to keep.

---

## 9. Viewing the raw API response

![API response viewer](images/api-response.png)

Click **{ }** on any row to see the exact JSON object that Dell returned for that device. This includes fields that WarrantyFetch doesn't show in the table, such as `shipDate`, `productCode`, `countryCode`, `orderBuid`, and every entitlement with its `entitlementType`, `serviceLevelCode` and `itemNumber`.

| Button | Action |
|---|---|
| **📋 Copy** | Copies the JSON to the clipboard |
| **💾 Save JSON…** | Saves it to a `.json` file |
| **Close** | Closes the viewer (or press <kbd>Esc</kbd>) |

You can also select part of the text and copy it with <kbd>Ctrl</kbd>/<kbd>⌘</kbd>+<kbd>C</kbd>.

The **{ }** button is greyed out for rows where Dell returned no data.

---

## 10. Exporting results

Use the **💾 Export ⏷** menu above the table, or the **File** menu:

| Export | Menu item | Contents |
|---|---|---|
| **Results (CSV)** | File → 💾 Export results to CSV… | One row per device (summary values) |
| **Service levels (CSV)** | File → 💾 Export service levels to CSV… | One row per service-level term per device |
| **Report (TXT)** | File → 📝 Export results to text… | A readable report: a summary table, then a service-level section for each device |

**What's exported:** the devices currently shown, in the current order. If a filter is active, only the filtered devices are exported. Exports always include every service level, whether or not rows are expanded.

### Results CSV

Opens directly in Excel, Numbers, LibreOffice or Google Sheets. Columns:

`Service Tag, Model, Status, Start Date, End Date, Days Remaining, Service Level, Ship Date, Country, Notes`

### Service levels CSV

Columns:

`Service Tag, Model, Service Level Code, Service Level, Entitlement Type, Status, Start Date, End Date, Days Remaining`

This is ideal for pivot tables, for example to find every server whose 4 Hour Onsite (`S9`) coverage ends this year.

> [!NOTE]
> As a safety measure, any value that starts with `=`, `+`, `-` or `@` is prefixed with an apostrophe so spreadsheets can't interpret it as a formula. Negative numbers, such as Days Remaining, are left unchanged.

### Text report (`.txt`)

A fixed-width report that's easy to read in any text editor or paste into a ticket or email:

```text
WarrantyFetch 1.0.0 - Dell Warranty Report
Generated: 2026/12/06 09:14:22 -06:00
Devices:   1

Service Tag  Model           Status  Start Date  End Date    Days Remaining  Service Level                                  Ship Date   Country  Notes
-----------  --------------  ------  ----------  ----------  --------------  ---------------------------------------------  ----------  -------  -----
1A2B3C4      POWEREDGE R760  Active  2025/12/02  2030/12/02  1457            ProSupport Plus Onsite with Technical Support  2025/12/02  US

SERVICE LEVELS
==============

1A2B3C4  POWEREDGE R760
  Code  Service Level                                  Type      Status   Start       End         Days
  P+    ProSupport Plus Onsite with Technical Support  INITIAL   Active   2025/12/02  2030/12/02  1457
  S9    4 Hour 7x24 Onsite Support                     INITIAL   Active   2025/12/02  2028/12/02  727
  S9    4 Hour 7x24 Onsite Support                     EXTENDED  Active   2028/12/03  2030/12/02  1457
  ON    Onsite Diagnosis Service                       INITIAL   Active   2025/12/02  2030/12/02  1457
```

File names default to `warrantyfetch-warranty-YYYYMMDD-HHMM.csv` / `.txt` and `warrantyfetch-service-levels-YYYYMMDD-HHMM.csv`.

---

## 11. Dark and light mode

WarrantyFetch opens in a dark theme inspired by the VMware Clarity design system. Use the toggle switch at the top right of the header to switch between **🌙 Dark** and **☀ Light**. Your choice is remembered the next time you open the app.

![Light mode](images/main-light.png)

---

## 12. Diagnostics and debug logging

WarrantyFetch always writes a log file covering startup, lookups, errors and exports. For troubleshooting, you can turn on **debug logging** for much more detail.

1. Open **Settings → ⚙ API credentials…**.
2. Under **Diagnostics**, tick **Enable debug logging**. The change applies immediately and is remembered between sessions.
3. Reproduce the problem.
4. Click **Open folder** (also available under **Help → 📄 Open log folder**) to find `warrantyfetch.log`.

**With debug logging on, the log also records:**

- every request URL, including the service tags queried
- request headers
- response status, headers and timing in milliseconds
- full response bodies

**What's always redacted**, whether debug logging is on or off:

| Item | Appears in the log as |
|---|---|
| Client Secret | `[REDACTED]` |
| OAuth access token (and any `*token` field) | `[REDACTED]` |
| `Authorization`, `Cookie`, `Set-Cookie` headers | `[REDACTED]` |
| Client ID | Partly masked, for example `l7xx************cd` |

> [!TIP]
> Turn debug logging off when you're done. Logs rotate automatically at 5 MB (one previous file, `warrantyfetch.log.1`, is kept), but verbose logs grow quickly when you run large lookups.

See [Troubleshooting](TROUBLESHOOTING.md) for how to read common log entries.

---

## 13. About WarrantyFetch

**Help → ℹ About WarrantyFetch** shows the version number, the author, a link to the [project repository](https://github.com/vchamp-blog/warrantyfetch), attribution, and the location of the log file.

![About dialog](images/about.png)

---

## 14. Keyboard shortcuts

| Shortcut | Action |
|---|---|
| <kbd>Ctrl</kbd>/<kbd>⌘</kbd> + <kbd>Enter</kbd> | Run the lookup (while the Service Tags box is focused) |
| <kbd>Ctrl</kbd>/<kbd>⌘</kbd> + <kbd>V</kbd> | Paste into any text field |
| <kbd>Ctrl</kbd>/<kbd>⌘</kbd> + <kbd>C</kbd> | Copy selected text (the API viewer and most fields) |
| <kbd>Ctrl</kbd>/<kbd>⌘</kbd> + <kbd>A</kbd> | Select all in a text field |
| <kbd>Esc</kbd> | Close the open dialog |
| <kbd>⌘</kbd> + <kbd>Q</kbd> | Quit (macOS) |

> [!NOTE]
> For security, you can't copy text *out* of the Shared Secret field.

---

## 15. File locations

| Item | macOS | Windows | Linux |
|---|---|---|---|
| Log file | `~/Library/Application Support/com.WarrantyFetch.WarrantyFetch/logs/warrantyfetch.log` | `%LOCALAPPDATA%\WarrantyFetch\WarrantyFetch\data\logs\warrantyfetch.log` | `~/.local/share/warrantyfetch/logs/warrantyfetch.log` |
| Preferences (theme, debug logging) | `~/Library/Application Support/com.WarrantyFetch.WarrantyFetch/preferences.json` | `%APPDATA%\WarrantyFetch\WarrantyFetch\config\preferences.json` | `~/.config/warrantyfetch/preferences.json` |
| API credentials | Keychain: `com.warrantyfetch.app` | Credential Manager: Generic Credential containing `com.warrantyfetch.app` | Secret Service: `com.warrantyfetch.app` |

`preferences.json` never contains credentials.
