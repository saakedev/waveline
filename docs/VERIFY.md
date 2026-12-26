# Check a Waveline download

These results cover the two files on the [v1.5 release page](https://github.com/saakedev/waveline/releases/tag/v1.5). For another version, compare your file with the digest on its own release page.

| v1.5 file | Bytes | SHA-256 vs. GitHub | Microsoft Defender |
| --- | ---: | --- | --- |
| [Waveline-Setup.exe](https://github.com/saakedev/waveline/releases/download/v1.5/Waveline-Setup.exe) | 14,388,736 | Match | No threats reported |
| [Waveline.dmg](https://github.com/saakedev/waveline/releases/download/v1.5/Waveline.dmg) | 13,573,915 | Match | No threats reported |

**What this proves.** A matching checksum means your copy matches the published file byte for byte. A scan reports what that scanner detected at that time. Neither verifies the publisher’s identity or guarantees the software is safe.

The Windows file has no Authenticode signature. The Mac app has no Apple Developer ID notarization. Your operating system may block the download. If you prefer, [try Waveline in a browser](https://wavelineapp.com/) without installing anything.

## Windows

Open PowerShell in the folder containing the installer. These commands only inspect the file.

```powershell
Get-FileHash -LiteralPath .\Waveline-Setup.exe -Algorithm SHA256
(Get-AuthenticodeSignature -LiteralPath .\Waveline-Setup.exe).Status
```

Expected SHA-256 for `Waveline-Setup.exe` in v1.5

```text
9b320b35865452f006dcd82636e0aca590b44c75dd8da204a29d3f208c55cebe
```

Expected signature status for v1.5 is `NotSigned`. You can also compare with the [published checksum file](https://github.com/saakedev/waveline/releases/download/v1.5/Waveline-Setup.exe.sha256).

## Mac

In Terminal, go to the folder containing the disk image and run

```sh
shasum -a 256 Waveline.dmg
```

Expected SHA-256 for `Waveline.dmg` in v1.5

```text
bfeaad150e68d5946e1040ebf2a3ab2f8e1d51fcfd5c77fb40672777808b79e7
```

Compare all 64 characters, ignoring letter case. **If the numbers differ, stop before opening the file.** Check the release version, download a fresh copy from GitHub and [report a persistent mismatch privately](../SECURITY.md#report-a-security-issue).

## How the checks ran

The maintainer downloaded both v1.5 assets from GitHub and compared each size and SHA-256 with [GitHub’s release metadata](https://api.github.com/repos/saakedev/waveline/releases/tags/v1.5). The Windows checksum file also matched. Both downloads had the same hashes before and after the scan.

- **Time** · 25 December 2026, 23:50 UTC
- **Scanner** · Microsoft Defender Antivirus 4.18.26110.10, engine 1.1.26110.10, security intelligence 1.467.168.0
- **Scope** · Two individual custom file scans on Windows. Both returned exit code 0 and explicitly reported no threats. The DMG was scanned as a file. Its contents were never mounted or executed by this check.
- **Limits** · This was a maintainer-run scan with one engine. There is no independent code audit or multi-engine score attached to these results.

<details>
<summary>Repeat the scan on Windows</summary>

With Microsoft Defender enabled, run the following in PowerShell from the folder containing both downloads. The installed version and results may change.

```powershell
Get-MpComputerStatus | Select-Object AMEngineVersion, AntivirusSignatureVersion
$scanner = Join-Path $env:ProgramData 'Microsoft\Windows Defender\Platform\CurrentVersion\MpCmdRun.exe'
foreach ($name in 'Waveline-Setup.exe', 'Waveline.dmg') {
    $file = (Resolve-Path -LiteralPath $name -ErrorAction Stop).Path
    & $scanner -Scan -ScanType 3 -File $file -DisableRemediation -CpuThrottling
    if ($LASTEXITCODE -ne 0) { throw "Check the scan result for $name" }
}
```

Read the result for each file. [Microsoft’s command reference](https://learn.microsoft.com/en-us/defender-endpoint/command-line-arguments-microsoft-defender-antivirus) explains custom scans and scanner locations.

</details>

## Follow the build

[Source at v1.5](https://github.com/saakedev/waveline/tree/e5ffd0b8e4c2591c1d15e7bce7e4ea5a79024439) · [CI run](https://github.com/saakedev/waveline/actions/runs/51853053893) · [Release build](https://github.com/saakedev/waveline/actions/runs/51853053951) · [Release workflow](../.github/workflows/release.yml)

[Back to Waveline](../README.md) · [Privacy and security](../SECURITY.md)
