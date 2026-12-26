# Check a Waveline download

These results cover the two files on the [v1.5.1 release page](https://github.com/saakedev/waveline/releases/tag/v1.5.1). For another version, compare your file with the digest on its own release page.

| v1.5.1 file | Bytes | SHA-256 vs. GitHub | Microsoft Defender |
| --- | ---: | --- | --- |
| [Waveline-Setup.exe](https://github.com/saakedev/waveline/releases/download/v1.5.1/Waveline-Setup.exe) | 14,387,712 | Match | No threats reported |
| [Waveline.dmg](https://github.com/saakedev/waveline/releases/download/v1.5.1/Waveline.dmg) | 13,576,959 | Match | No threats reported |

**What this proves.** A matching checksum means your copy matches the published file byte for byte. A scan reports what that scanner detected at that time. Neither verifies the publisher’s identity or guarantees the software is safe.

The Windows file has no Authenticode signature. The Mac app has no Apple Developer ID notarization. Your operating system may block the download. If you prefer, [try Waveline in a browser](https://wavelineapp.com/) without installing anything.

For the previous downloads, see the [v1.5 verification notes](https://github.com/saakedev/waveline/blob/6a967e0103e0b81f68ea3caab5796999d0530cbb/docs/VERIFY.md).

## Windows

Open PowerShell in the folder containing the installer. These commands only inspect the file.

```powershell
Get-FileHash -LiteralPath .\Waveline-Setup.exe -Algorithm SHA256
(Get-AuthenticodeSignature -LiteralPath .\Waveline-Setup.exe).Status
```

Expected SHA-256 for `Waveline-Setup.exe` in v1.5.1

```text
76bd1b254130bfa74d761549984e603524bad3f565fca30a7f35d49312b6782d
```

Expected signature status for v1.5.1 is `NotSigned`. You can also compare with the [published checksum file](https://github.com/saakedev/waveline/releases/download/v1.5.1/Waveline-Setup.exe.sha256).

## Mac

In Terminal, go to the folder containing the disk image and run

```sh
shasum -a 256 Waveline.dmg
```

Expected SHA-256 for `Waveline.dmg` in v1.5.1

```text
c2b40954efa74720478f5ad7e1cd8247c3b66bf97fa2346612cee52d7c79f442
```

Compare all 64 characters, ignoring letter case. **If the numbers differ, stop before opening the file.** Check the release version, download a fresh copy from GitHub and [report a persistent mismatch privately](../SECURITY.md#report-a-security-issue).

## How the checks ran

The maintainer downloaded both v1.5.1 assets from GitHub and compared each size and SHA-256 with [GitHub’s release metadata](https://api.github.com/repos/saakedev/waveline/releases/tags/v1.5.1). The Windows checksum file also matched. Both downloads had the same hashes before and after the scan.

- **Time** · 26 December 2026, 00:52 UTC (Windows) and 00:54 UTC (Mac)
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

[Source at v1.5.1](https://github.com/saakedev/waveline/tree/5cd30bfb515a69d2d9c2af3793fed8f239876397) · [CI run](https://github.com/saakedev/waveline/actions/runs/51873100207) · [Release build](https://github.com/saakedev/waveline/actions/runs/51873100132) · [Release workflow](../.github/workflows/release.yml)

[Back to Waveline](../README.md) · [Privacy and security](../SECURITY.md)
